use super::*;

// The guard leaf tests acquire actual locks. Here MemFs supplies an already
// isolated file description; the real bootstrap, resolver, reads and teardown
// still execute, even before there is a lock implementation.
pub fn test_bytes(data: &[u8]) -> Vec<u8> {
    let mut bytes: Vec<u8> = Vec::new();
    bytes.extend_from_slice(data);
    bytes
}

pub fn test_slot(name: &str) -> Result<FileRef, Error> {
    let fd = fs::open(name, OpenHow::ReadWrite).map_err(|_| Error::Io)?;
    let result: Result<_, Error> = (|| {
        let st = verify_locked_path(name, fd, LinkPolicy::AllowAliases)?;
        let Some(id) = st.file_id() else {
            return Err(Error::Io);
        };
        Ok(FileRef {
            id,
            raw: adopt_fd(fd),
            reader: -1,
        })
    })();
    if result.is_err() {
        close_quiet(fd);
    }
    result
}

pub fn test_pager(name: &str, frames: u64) -> Result<Pager, Error> {
    let mut p = opening_pager(name, Access::Exclusive, "/")?;
    let mut p = Scoped::new(p, Pager::close);
    p.files.main = Some(test_slot(name)?);
    p.lease.guard = Guard::Private;
    finish_open(&mut p)?;
    limit_frames(&mut p, frames)?;
    Ok(p.release())
}

pub fn numbered_pages(n: u64) -> Result<Vec<u8>, Error> {
    let mut h = virtual_head();
    h.header.page_size = 512;
    h.header.page_count = n;
    let mut b = vec![0; (n * 512) as usize];
    encode_head(h, &mut b)?;
    b[100] = PAGE_LEAF_TABLE;
    b[105] = 2;
    for i in 1..n {
        store_u32_le(&mut b, i * 512, ((i + 1) as u32).swap_bytes());
    }
    Ok(b)
}

pub fn pg(n: u32) -> PageId {
    PageId { raw: n }
}

pub fn stale_ticket(p: &Pager, t: Ticket) -> bool {
    match 'try_1: {
        match require_current(&p.pool, t) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(false)
    } {
        Ok(v) => v,
        Err(e) => matches!(e, Error::Corrupt),
    }
}

#[test]
fn pool_tag_hash_discriminates_every_version_coordinate_and_page_id() -> TestResult {
    let a = Epoch { raw: 2 };
    let h0 = tag_hash(Tag {
        page: pg(2),
        version: VersionKey::Virtual(a),
    });
    let h1 = tag_hash(Tag {
        page: pg(2),
        version: VersionKey::Main(Epoch { raw: 3 }),
    });
    let h2 = tag_hash(Tag {
        page: pg(2),
        version: VersionKey::Hot(a, 536),
    });
    let h3 = tag_hash(Tag {
        page: pg(2),
        version: VersionKey::Wal(Epoch { raw: 66 }, WalFrame { raw: 3 }),
    });
    let h4 = tag_hash(Tag {
        page: pg(2),
        version: VersionKey::Private(VersionId { raw: 4294967337 }),
    });
    let h5 = tag_hash(Tag {
        page: pg(3),
        version: VersionKey::Main(Epoch { raw: 3 }),
    });
    let h6 = tag_hash(Tag {
        page: pg(2),
        version: VersionKey::Wal(Epoch { raw: 66 }, WalFrame { raw: 4 }),
    });
    assert!(h0 != h1 && h0 != h2 && h0 != h3 && h0 != h4 && h1 != h2 && h1 != h3 && h1 != h4);
    assert!(h2 != h3 && h2 != h4 && h3 != h4 && h1 != h5 && h3 != h6);
    Ok(())
}

#[test]
fn pager_real_retained_schema_and_seek_callers_use_full_pages_including_the_reserved_trailer()
-> TestResult {
    {
        let _fs = MemRoot::new();
        fs::write("/db", &test_bytes(&FIXTURE_BASIC))?;
        let p = test_pager("/db", 4)?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        assert!(p.pool.slabs.is_empty() && p.pool.buckets.is_empty());
        assert!(page_count(p) == 13 && reachable_pages(p) == 13 && usable(p) == 500);
        let mut buf = Bytes::new();
        assert_eq!(page_into(p, 1, &mut buf)?, 500);
        assert!(buf.len() == 512 && &buf == &FIXTURE_BASIC[..512]);
        assert!(p.requests == 1 && p.bytes_read == 512);
        assert_eq!(page_into(p, 1, &mut buf)?, 500);
        assert!(p.requests == 2 && p.bytes_read == 512);
        for &n in [0u32, 14].iter() {
            assert!(
                (match 'try_12: {
                    let _ = match page_into(p, n, &mut buf) {
                        Ok(v) => v,
                        Err(e) => break 'try_12 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(e) => matches!(e, Error::Truncated),
                })
            );
            assert_eq!(buf.len() as u64, 0);
        }
        let schema = load_schema(p)?;
        assert!(schema.tables.len() == 3 && schema.indexes.len() == 1);
        let root = schema.tables[0].root;
        assert!(matches!(seek_cell(p, root, 1, &mut buf)?, Some(_)));
        assert!(buf.len() == 512 && p.pool.frames.len() == 4);
        Ok(())
    }
}

#[test]
fn pager_virtual_schema_and_header_only_edits_do_not_materialize_or_rewrite_the_committed_frame()
-> TestResult {
    {
        let _fs = MemRoot::new();
        let p = opening_pager("/empty", Access::Exclusive, "")?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        finish_open(p)?;
        assert!(matches!(p.snap.head.extent, Extent::Virtual) && page_count(p) == 1);
        let hit = fetch(p, pg(1), VisibilityAt::Committed, ReadHint::Seek)?;
        assert!(page_view(p, hit)?[100] == PAGE_LEAF_TABLE && p.bytes_read == 0);
        let mut live = p.snap.head;
        live.header.user_version = 9;
        live.header.page_count = 3;
        live.extent = Extent::Stored(3);
        p.edits.live = Some(live);
        p.phase = Phase::Editing;
        assert!(header(p).user_version == 9 && page_count(p) == 3 && reachable_pages(p) == 3);
        let mut b = Bytes::new();
        assert_eq!(page_into(p, 1, &mut b)?, 4096);
        assert!(parse_header(&b)?.user_version == 9 && parse_header(&b)?.page_count == 3);
        assert_eq!(parse_header(page_view(p, hit)?)?.user_version, 0);
        assert!(!fs::exists("/empty")?);
        Ok(())
    }
}

#[test]
fn pager_empty_heads_and_zero_frame_frontier_bypass_even_poisoned_directory_coordinates()
-> TestResult {
    {
        let _fs = MemRoot::new();
        fs::write("/plain", &numbered_pages(12)?)?;
        let p = test_pager("/plain", 4)?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        let bad = DirMode::Tiled(BlockId { raw: u64::MAX });
        p.edits.heads.mode = bad;
        let mut log = empty_log();
        log.map = PageLookup::Indexed(Directory {
            kind: DirectoryKind::Frames,
            mode: bad,
            count: 0,
        });
        p.snap.base = Base::Wal(log);
        assert!(matches!(
            resolve(p, pg(5), VisibilityAt::Current)?,
            PageSource::Main
        ));
        p.edits.heads.count = 1;
        assert!(matches!(
            resolve(p, pg(5), VisibilityAt::Committed)?,
            PageSource::Main
        ));
        p.edits.heads.count = 0;
        assert!(wal_pages(p) == 0 && reachable_pages(p) == 12);
        assert!(p.work.meta.bytes.is_empty() && matches!(p.work.meta_file, None));
        let h = fetch(p, pg(5), VisibilityAt::Current, ReadHint::Seek)?;
        assert_eq!(be32(page_view(p, h)?, 0)?, 5);
        Ok(())
    }
}

#[test]
fn p03_backward_shift_deletion_crosses_bucket_zero_and_a_recycled_slot_never_revives_a_ticket()
-> TestResult {
    {
        let _fs = MemRoot::new();
        fs::write("/tags", &numbered_pages(200)?)?;
        let p = test_pager("/tags", 4)?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        let probe = fetch(p, pg(2), VisibilityAt::Current, ReadHint::Seek)?;
        let ver = probe.tag.version;
        evict(p, probe.slot)?;
        let mut ids: Vec<u32> = Vec::new();
        for n in 2u32..201 {
            if (tag_hash(Tag {
                page: pg(n),
                version: ver,
            }) & 15)
                == 15
            {
                ids.push(n);
            }
        }
        assert!(ids.len() >= 4);
        let p0 = ids[0];
        let p1 = ids[1];
        let p2 = ids[2];
        let p3 = ids[3];
        let a = fetch(p, pg(p0), VisibilityAt::Current, ReadHint::Seek)?;
        let b = fetch(p, pg(p1), VisibilityAt::Current, ReadHint::Seek)?;
        let c = fetch(p, pg(p2), VisibilityAt::Current, ReadHint::Seek)?;
        assert_eq!(p.pool.buckets.len() as u64, 16);
        assert!(
            (tag_hash(a.tag) & 15) == 15
                && (tag_hash(b.tag) & 15) == 15
                && (tag_hash(c.tag) & 15) == 15
        );
        assert!(p.pool.buckets[15].frame == a.slot && p.pool.buckets[0].frame == b.slot);
        evict(p, b.slot)?;
        assert!(stale_ticket(p, b) && matches!(resident(&p.pool, c.tag), Some(_)));
        let d = fetch(p, pg(p3), VisibilityAt::Current, ReadHint::Seek)?;
        assert!(d.slot == b.slot && stale_ticket(p, b));
        evict(p, a.slot)?;
        let again = fetch(p, pg(p0), VisibilityAt::Current, ReadHint::Seek)?;
        assert!(again.slot == a.slot && again.tag == a.tag && stale_ticket(p, a));
        assert_eq!(be32(page_view(p, c)?, 0)?, p2);
        let bytes = p.bytes_read;
        let hit = fetch(p, pg(p2), VisibilityAt::Current, ReadHint::Seek)?;
        assert!(
            hit.slot == c.slot && p.bytes_read == bytes && matches!(resident(&p.pool, b.tag), None)
        );
        let mut bad = hit;
        bad.content = a.content;
        assert!(stale_ticket(p, bad));
        bad = hit;
        bad.incarnation = a.incarnation;
        assert!(stale_ticket(p, bad));
        bad = hit;
        bad.tag = a.tag;
        assert!(stale_ticket(p, bad));
        bad = hit;
        bad.slot = FrameId { raw: 4 };
        assert!(stale_ticket(p, bad));
        Ok(())
    }
}

#[test]
fn pool_clock_favors_a_protected_branch_and_a_twice_touched_point_over_a_single_scan() -> TestResult
{
    {
        let _fs = MemRoot::new();
        fs::write("/clock", &numbered_pages(32)?)?;
        let p = test_pager("/clock", 4)?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        let a = fetch(p, pg(2), VisibilityAt::Current, ReadHint::Branch)?;
        let b = fetch(p, pg(6), VisibilityAt::Current, ReadHint::Seek)?;
        let _ = fetch(p, pg(6), VisibilityAt::Current, ReadHint::Seek)?;
        let stream = fetch(p, pg(10), VisibilityAt::Current, ReadHint::Scan)?;
        let _ = fetch(p, pg(14), VisibilityAt::Current, ReadHint::Seek)?;
        let _ = fetch(p, pg(18), VisibilityAt::Current, ReadHint::Seek)?;
        assert!(stale_ticket(p, stream) && !stale_ticket(p, a) && !stale_ticket(p, b));
        assert!(
            p.pool.frames.len() == 4 && p.pool.slabs.len() == 4 && p.pool.slabs[0].len() == 512
        );
        assert_eq!(p.pool.recent.len() as u64, 8);
        Ok(())
    }
}

#[test]
fn p03_clean_forks_keep_the_old_frame_below_capacity_and_retag_only_at_full_occupancy() -> TestResult
{
    {
        let _fs = MemRoot::new();
        fs::write("/fork", &numbered_pages(20)?)?;
        let p = test_pager("/fork", 4)?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        let old = fetch(p, pg(2), VisibilityAt::Current, ReadHint::Seek)?;
        let v = VersionId { raw: 1 };
        assert!(
            (match 'try_13: {
                let _ = match fork_frame(p, old, v) {
                    Ok(v) => v,
                    Err(e) => break 'try_13 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => matches!(e, Error::Corrupt),
            })
        );
        p.phase = Phase::Editing;
        p.edits.live = Some(p.snap.head);
        p.proof = Proof::Closed(p.lease.id, p.snap.id);
        let copy = fork_frame(p, old, v)?;
        assert!(copy.slot != old.slot && page_view(p, copy)? == page_view(p, old)?);
        let ops: Vec<Op> = vec![Op::Copy(0, 0, 4), Op::Shift(1, 0, 4), Op::Fill(5, 2, 42)];
        patch_page(
            p,
            WriteTicket {
                frame: copy,
                version: v,
            },
            Patch::Program(&ops, b"abcd"),
        )?;
        assert!(stale_ticket(p, copy) && be32(page_view(p, old)?, 0)? == 2);
        let Some(updated) = resident(&p.pool, copy.tag) else {
            return Err(Error::Corrupt.into());
        };
        assert!(&page_view(p, updated)?[..7] == b"aabcd**");
        assert!(updated.incarnation == copy.incarnation && updated.content != copy.content);
        invalidate(&mut p.pool, copy.tag);
        let bytes = p.bytes_read;
        let base = fetch(p, pg(2), VisibilityAt::Committed, ReadHint::Seek)?;
        assert!(p.bytes_read == bytes && base.slot == old.slot);
        for &n in [6u32, 10, 14].iter() {
            let _ = fetch(p, pg(n), VisibilityAt::Committed, ReadHint::Seek)?;
        }
        let stolen = fork_frame(p, base, v)?;
        assert!(stolen.slot == base.slot && stale_ticket(p, base) && stale_ticket(p, updated));
        assert_eq!(be32(page_view(p, stolen)?, 0)?, 2);
        assert!(p.pool.slabs.len() == 4 && p.io.fork.len() == 512);
        Ok(())
    }
}

#[test]
fn pool_validates_every_patch_before_the_first_store_including_header_and_reserved_bytes()
-> TestResult {
    {
        let _fs = MemRoot::new();
        fs::write("/patch", &test_bytes(&FIXTURE_BASIC))?;
        let p = test_pager("/patch", 4)?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        let src = fetch(p, pg(1), VisibilityAt::Current, ReadHint::Seek)?;
        p.phase = Phase::Editing;
        p.edits.live = Some(p.snap.head);
        p.proof = Proof::Closed(p.lease.id, p.snap.id);
        let v = VersionId { raw: 1 };
        let t = fork_frame(p, src, v)?;
        let bad: Vec<Op> = vec![Op::Fill(100, 5, 0), Op::Fill(499, 2, 99)];
        assert!(
            (match 'try_14: {
                match patch_page(
                    p,
                    WriteTicket {
                        frame: t,
                        version: v,
                    },
                    Patch::Program(&bad, b""),
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_14 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => matches!(e, Error::Corrupt),
            })
        );
        assert!(matches!(p.phase, Phase::Poisoned));
        assert!(frame_view(&p.pool, t)? == &FIXTURE_BASIC[..512]);
        assert!(
            (match 'try_15: {
                match check_op(Op::Shift(100, 99, 4), 0, 100, 500) {
                    Ok(v) => v,
                    Err(e) => break 'try_15 Err(e),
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
fn pager_adjacent_misses_grow_1_4_16_64_and_clip_at_256_kib_and_at_eof() -> TestResult {
    {
        let _fs = MemRoot::new();
        fs::write("/seq", &numbered_pages(1120)?)?;
        let p = test_pager("/seq", 1024)?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        for i in 1u64..1121 {
            let t = fetch(p, pg(i as u32), VisibilityAt::Current, ReadHint::Scan)?;
            if i > 1 {
                assert_eq!(be32(page_view(p, t)?, 0)?, i as u32);
            }
            if i == 1 {
                assert_eq!(p.bytes_read, 512);
            }
            if i == 2 {
                assert_eq!(p.bytes_read, 5 * 512);
            }
            if i == 6 {
                assert_eq!(p.bytes_read, 21 * 512);
            }
            if i == 22 {
                assert_eq!(p.bytes_read, 85 * 512);
            }
            // 64 KiB of frames first, then 256 KiB windows.
            if i == 86 {
                assert!(p.bytes_read == 341 * 512 && p.pool.frames.len() == 640);
            }
            if i == 342 {
                assert!(p.bytes_read == 853 * 512 && p.io.read.len() as u64 == WINDOW_BYTES);
                assert!(p.pool.frames.len() == 1024 && p.pool.buckets.len() == 4096);
            }
        }
        assert!(p.requests == 1120 && p.bytes_read == 1120 * 512);
        assert!(p.pool.frames.len() == 1024 && p.pool.slabs.len() == 1024);
        Ok(())
    }
}

#[test]
fn pager_reverse_and_interleaved_forward_chains_keep_the_requested_end_and_obey_the_32_kib_cap()
-> TestResult {
    {
        let _fs = MemRoot::new();
        fs::write("/chain", &numbered_pages(220)?)?;
        let p = test_pager("/chain", 128)?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        for i in 0u64..24 {
            let id = pg((220 - 2 * i) as u32);
            let t = fetch(p, id, VisibilityAt::Current, ReadHint::Chain(-2, 100000))?;
            assert_eq!(be32(page_view(p, t)?, 0)?, id.raw);
            assert!(p.io.read.len() <= 32768);
            if i == 1 {
                assert_eq!(p.bytes_read, 5 * 512);
            }
            if i == 3 {
                assert_eq!(p.bytes_read, 21 * 512);
            }
        }
        assert_eq!(p.bytes_read, 85 * 512);
        for i in 0u64..16 {
            let id = pg((2 + 2 * i) as u32);
            let t = fetch(p, id, VisibilityAt::Current, ReadHint::Chain(2, 100000))?;
            assert_eq!(be32(page_view(p, t)?, 0)?, id.raw);
            assert!(p.io.read.len() <= 32768);
        }
        assert_eq!(p.bytes_read, 170 * 512);
        let _ = fetch(p, pg(120), VisibilityAt::Current, ReadHint::Seek)?;
        let _ = fetch(p, pg(119), VisibilityAt::Current, ReadHint::Chain(-1, 16))?;
        assert!(p.bytes_read == 172 * 512 && matches!(p.io.proof_run, None));
        Ok(())
    }
}

#[test]
fn pager_proof_lends_one_256_kib_run_with_no_leaf_frames_and_invalidates_on_any_other_read()
-> TestResult {
    {
        let _fs = MemRoot::new();
        fs::write("/proof", &numbered_pages(520)?)?;
        let p = test_pager("/proof", 4)?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        p.proof = Proof::Checking;
        let first = proof_page(p, pg(1))?;
        assert!(
            matches!(first, ProofPage::Window(..)) && proof_view(p, first)?[100] == PAGE_LEAF_TABLE
        );
        let last = proof_page(p, pg(512))?;
        assert!(matches!(last, ProofPage::Window(..)) && be32(proof_view(p, last)?, 0)? == 512);
        assert!(
            p.bytes_read == WINDOW_BYTES
                && p.io.read.len() as u64 == WINDOW_BYTES
                && p.requests == 2
        );
        assert!(p.pool.slabs.is_empty() && p.pool.frames.is_empty() && p.pool.recent.is_empty());
        let tail = proof_page(p, pg(513))?;
        assert_eq!(be32(proof_view(p, tail)?, 0)?, 513);
        assert!(p.bytes_read == 520 * 512 && p.pool.slabs.is_empty());
        assert!(
            (match 'try_16: {
                let _ = match proof_view(p, last) {
                    Ok(v) => v,
                    Err(e) => break 'try_16 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => matches!(e, Error::Corrupt),
            })
        );
        let _ = fetch(p, pg(2), VisibilityAt::Committed, ReadHint::Branch)?;
        assert!(matches!(p.io.proof_run, None));
        assert!(
            (match 'try_17: {
                let _ = match proof_view(p, tail) {
                    Ok(v) => v,
                    Err(e) => break 'try_17 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => matches!(e, Error::Corrupt),
            })
        );
        let pooled = proof_page(p, pg(2))?;
        assert!(matches!(pooled, ProofPage::Pooled(_)) && be32(proof_view(p, pooled)?, 0)? == 2);
        assert!(p.pool.frames.len() == 4 && p.pool.slabs.len() == 4);
        p.proof = Proof::Needed;
        assert!(
            (match 'try_18: {
                let _ = match proof_view(p, pooled) {
                    Ok(v) => v,
                    Err(e) => break 'try_18 Err(e),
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
fn a_watched_proof_validates_its_lease_before_refilling_or_certifying_a_borrowed_run() -> TestResult
{
    {
        let _fs = MemRoot::new();
        fs::write("/stream", &numbered_pages(513)?)?;
        let p = test_pager("/stream", 4)?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        p.lease.guard = Guard::Watch;
        p.proof = Proof::Checking;
        let _ = proof_page(p, pg(1))?;
        fs::write("/stream-shm", &[])?;
        let last = proof_page(p, pg(512))?;
        assert_eq!(be32(proof_view(p, last)?, 0)?, 512);
        assert!(
            (match 'try_19: {
                let _ = match proof_page(p, pg(513)) {
                    Ok(v) => v,
                    Err(e) => break 'try_19 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => matches!(e, Error::Busy),
            })
        );
        assert!(matches!(p.io.proof_run, None) && p.bytes_read == WINDOW_BYTES);
        fs::write("/final", &numbered_pages(1)?)?;
        let q = test_pager("/final", 4)?;
        let mut q_scope = Scoped::new(q, Pager::close);
        let q = &mut *q_scope;
        q.lease.guard = Guard::Watch;
        q.proof = Proof::Checking;
        let mut a = Admission {
            claims: Claims { count: 0 },
        };
        prove_edge(q, &mut a, pg(1), OwnerEdge::Root(TreeId { raw: 0 }))?;
        let _ = proof_page(q, pg(1))?;
        fs::write("/final-shm", &[])?;
        assert!(
            (match 'try_20: {
                match close_admission(q, &mut a) {
                    Ok(v) => v,
                    Err(e) => break 'try_20 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => matches!(e, Error::Busy),
            })
        );
        assert!(!matches!(q.proof, Proof::Closed(..)));
        Ok(())
    }
}

#[test]
fn pager_lease_checks_run_at_refills_and_statement_edges_never_on_a_resident_hit() -> TestResult {
    {
        let _fs = MemRoot::new();
        fs::write("/watched", &numbered_pages(4)?)?;
        let p = test_pager("/watched", 4)?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        p.lease.guard = Guard::Watch;
        let _ = fetch(p, pg(2), VisibilityAt::Current, ReadHint::Seek)?;
        let read = p.bytes_read;
        // A new -shm: a resident hit does no I/O and stays valid, while the
        // next physical refill and the statement boundary both refuse.
        fs::write("/watched-shm", &[])?;
        let _ = fetch(p, pg(2), VisibilityAt::Current, ReadHint::Seek)?;
        assert_eq!(p.bytes_read, read);
        assert!(
            (match 'try_21: {
                match watch_lease(p) {
                    Ok(v) => v,
                    Err(e) => break 'try_21 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => matches!(e, Error::Busy),
            })
        );
        assert!(
            (match 'try_22: {
                let _ = match fetch(p, pg(3), VisibilityAt::Current, ReadHint::Seek) {
                    Ok(v) => v,
                    Err(e) => break 'try_22 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => matches!(e, Error::Busy),
            })
        );
        fs::remove("/watched-shm")?;
        watch_lease(p)?;
        // A replaced name: the same split between resident hits and edges.
        fs::rename("/watched", "/before")?;
        fs::write("/watched", &numbered_pages(4)?)?;
        let _ = fetch(p, pg(2), VisibilityAt::Current, ReadHint::Seek)?;
        assert!(
            (match 'try_23: {
                match watch_lease(p) {
                    Ok(v) => v,
                    Err(e) => break 'try_23 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => matches!(e, Error::Busy),
            })
        );
        assert!(
            (match 'try_24: {
                match check_lease(p) {
                    Ok(v) => v,
                    Err(e) => break 'try_24 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => matches!(e, Error::Busy),
            })
        );
        assert!(
            (match 'try_25: {
                let _ = match fetch(p, pg(4), VisibilityAt::Current, ReadHint::Seek) {
                    Ok(v) => v,
                    Err(e) => break 'try_25 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => matches!(e, Error::Busy),
            })
        );
        // A held guard keeps its descriptor locks, so the statement edge
        // relies on them; refills still validate the names.
        p.lease.guard = Guard::Private;
        watch_lease(p)?;
        assert!(
            (match 'try_26: {
                let _ = match fetch(p, pg(4), VisibilityAt::Current, ReadHint::Seek) {
                    Ok(v) => v,
                    Err(e) => break 'try_26 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => matches!(e, Error::Busy),
            })
        );
        Ok(())
    }
}

#[test]
fn pager_failed_read_never_installs_partial_data_and_a_trusted_high_count_cannot_trigger_allocation()
-> TestResult {
    {
        let _fs = MemRoot::new();
        fs::write("/short", &numbered_pages(8)?)?;
        let p = test_pager("/short", 4)?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        let h = fetch(p, pg(2), VisibilityAt::Current, ReadHint::Scan)?;
        let fd = fs::open("/short", OpenHow::ReadWrite)?;
        let _fd_guard = Scoped::new(fd, close_quiet);
        fs::truncate(fd, 2 * 512 + 19)?;
        assert!(
            (match 'try_27: {
                let _ = match fetch(p, pg(3), VisibilityAt::Current, ReadHint::Scan) {
                    Ok(v) => v,
                    Err(e) => break 'try_27 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => matches!(e, Error::Truncated),
            })
        );
        assert!(matches!(
            resident(
                &p.pool,
                Tag {
                    page: pg(3),
                    version: h.tag.version
                }
            ),
            None
        ));
        assert_eq!(be32(page_view(p, h)?, 0)?, 2);
        let mut buf = Bytes::new();
        assert!(
            (match 'try_28: {
                match read_exact(fd, MAX_FILE_LEN, 2, &mut buf) {
                    Ok(v) => v,
                    Err(e) => break 'try_28 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => matches!(e, Error::ResourceLimit),
            })
        );
        assert!(
            (match 'try_29: {
                match write_exact(fd, MAX_FILE_LEN, b"ab") {
                    Ok(v) => v,
                    Err(e) => break 'try_29 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => matches!(e, Error::ResourceLimit),
            })
        );
        write_exact(fd, 28, b"\xff\xff\xff\xfe")?;
        fs::truncate(fd, 1024)?;
        assert!(
            (match 'try_30: {
                let q = match test_pager("/short", 4) {
                    Ok(v) => v,
                    Err(e) => break 'try_30 Err(e),
                };
                Pager::close(q);
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => matches!(e, Error::Truncated),
            })
        );
        Ok(())
    }
}

#[test]
fn pager_a_real_sparse_extent_past_1_gib_stops_a_sequential_refill_at_the_lock_page() -> TestResult
{
    let tmp = TempDir::with_prefix("w1-sparse")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let path = format!("{dir}/sparse");
    let fd = fs::open(&path, OpenHow::CreateNew)?;
    let _fd_guard = Scoped::new(fd, close_quiet);
    let mut h = virtual_head();
    h.header.page_count = 262177;
    let mut b = Bytes::new();
    make_virtual_page(h, &mut b)?;
    write_exact(fd, 0, &b)?;
    // Only two small extents on disk; no input-sized allocation in the judge.
    write_exact(fd, 262177 * 4096 - 4, b"tail")?;
    let p = test_pager(&path, 4)?;
    let mut p_scope = Scoped::new(p, Pager::close);
    let p = &mut *p_scope;
    assert!(page_count(p) == 262177 && p.pool.frames.is_empty());
    let _ = fetch(p, pg(262143), VisibilityAt::Current, ReadHint::Scan)?;
    let _ = fetch(p, pg(262144), VisibilityAt::Current, ReadHint::Scan)?;
    assert!(p.bytes_read == 8192 && p.io.read.len() == 4096);
    assert!(
        (match 'try_31: {
            let _ = match fetch(p, pg(262145), VisibilityAt::Current, ReadHint::Scan) {
                Ok(v) => v,
                Err(e) => break 'try_31 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Corrupt),
        })
    );
    assert_eq!(p.bytes_read, 8192);
    let last = fetch(p, pg(262177), VisibilityAt::Committed, ReadHint::Seek)?;
    assert!(&page_view(p, last)?[4092..4096] == b"tail");
    assert!(p.pool.frames.len() == 4 && p.pool.slabs.len() == 4 && p.bytes_read == 12288);
    p.proof = Proof::Checking;
    let proof = proof_page(p, pg(262142))?;
    assert!(matches!(proof, ProofPage::Window(..)) && p.io.read.len() as u64 == 3 * 4096);
    let (claims, blocks) = proof_totals(p);
    assert!(claims == 262176 && blocks == 9);
    Ok(())
}

#[test]
fn pager_proof_skips_distant_free_ranges_and_grows_a_reverse_window_only_after_adjacency()
-> TestResult {
    {
        let _fs = MemRoot::new();
        fs::write("/jumps", &numbered_pages(1200)?)?;
        let p = test_pager("/jumps", 4)?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        p.proof = Proof::Checking;
        let _ = proof_page(p, pg(1))?;
        let isolated = proof_page(p, pg(900))?;
        assert_eq!(be32(proof_view(p, isolated)?, 0)?, 900);
        assert_eq!(p.bytes_read, WINDOW_BYTES + 512);
        let back = proof_page(p, pg(899))?;
        assert_eq!(be32(proof_view(p, back)?, 0)?, 899);
        let end = proof_page(p, pg(896))?;
        assert_eq!(be32(proof_view(p, end)?, 0)?, 896);
        assert!(p.bytes_read == WINDOW_BYTES + 5 * 512 && p.pool.frames.is_empty());
        assert!(
            (match 'try_32: {
                let _ = match proof_view(p, isolated) {
                    Ok(v) => v,
                    Err(e) => break 'try_32 Err(e),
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
fn cursor_copies_fill_spare_pool_slots_without_exceeding_ceiling_or_retaining_stale_bytes_after_a_seek()
-> TestResult {
    {
        let _fs = MemRoot::new();
        fs::write("/cursor", &numbered_pages(1120)?)?;
        let p = test_pager("/cursor", 1024)?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        let mut b = Bytes::new();
        for i in 1u64..1121 {
            let _ = page_into(p, i as u32, &mut b)?;
            if i > 1 {
                assert_eq!(be32(&b, 0)?, i as u32);
            }
        }
        assert!(p.requests == 1120 && p.bytes_read == 1120 * 512);
        assert!(
            p.pool.slabs.len() == 1024
                && p.pool.free == 0
                && (p.io.read.len() as u64) <= WINDOW_BYTES
        );
        // First 1024 pages filled spare slots with Stream heat; tail 1025..1120 stayed on the window.
        let _ = fetch(p, pg(5), VisibilityAt::Current, ReadHint::Seek)?;
        assert_eq!(p.bytes_read, 1120 * 512);
        // A miss-driven seek retires proof_run; page_into must still read 1119 cleanly.
        let _ = fetch(p, pg(1100), VisibilityAt::Current, ReadHint::Seek)?;
        let _ = page_into(p, 1119, &mut b)?;
        assert_eq!(be32(&b, 0)?, 1119);
        Ok(())
    }
}

#[test]
fn scan_page_spares_a_full_warm_pool_on_one_shot_scans_and_admits_repeating_small_ranges()
-> TestResult {
    {
        let _fs = MemRoot::new();
        fs::write("/scan-resist", &numbered_pages(80)?)?;
        let p = test_pager("/scan-resist", 4)?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        let b1 = fetch(p, pg(2), VisibilityAt::Current, ReadHint::Branch)?;
        let b2 = fetch(p, pg(3), VisibilityAt::Current, ReadHint::Branch)?;
        let r1 = fetch(p, pg(4), VisibilityAt::Current, ReadHint::Seek)?;
        let _ = fetch(p, pg(4), VisibilityAt::Current, ReadHint::Seek)?;
        let r2 = fetch(p, pg(5), VisibilityAt::Current, ReadHint::Seek)?;
        let _ = fetch(p, pg(5), VisibilityAt::Current, ReadHint::Seek)?;
        // One-shot sequential scan past the full pool must not evict any warm frame.
        let mut buf = Bytes::new();
        for i in 10u64..75 {
            let _ = page_into(p, i as u32, &mut buf)?;
            assert_eq!(be32(&buf, 0)?, i as u32);
        }
        assert!(
            !stale_ticket(p, b1)
                && !stale_ticket(p, b2)
                && !stale_ticket(p, r1)
                && !stale_ticket(p, r2)
        );
        // A second-touch range inside a pool filled with Stream frames is admitted and reused.
        let q = test_pager("/scan-resist", 8)?;
        let mut q_scope = Scoped::new(q, Pager::close);
        let q = &mut *q_scope;
        for i in 1u64..9 {
            let _ = page_into(q, i as u32, &mut buf)?;
        }
        assert!(q.pool.frames.len() == 8 && q.pool.free == 0);
        let _ = page_into(q, 40, &mut buf)?;
        let _ = page_into(q, 41, &mut buf)?;
        let _ = page_into(q, 40, &mut buf)?;
        let _ = page_into(q, 41, &mut buf)?;
        let reads = q.bytes_read;
        for _ in 0u64..8 {
            let _ = page_into(q, 40, &mut buf)?;
            assert_eq!(be32(&buf, 0)?, 40);
            let _ = page_into(q, 41, &mut buf)?;
            assert_eq!(be32(&buf, 0)?, 41);
        }
        assert_eq!(q.bytes_read, reads);
        Ok(())
    }
}

#[test]
fn scan_page_caches_cold_pool_wal_between_scans_preserves_snapshot_isolation_and_respects_cache_size_0()
-> TestResult {
    {
        let _fs = MemRoot::new();
        let _ = write_test_script(
            "PRAGMA page_size=4096; PRAGMA journal_mode=WAL; PRAGMA wal_autocheckpoint=0; CREATE TABLE t(id INTEGER PRIMARY KEY, v INT, pad TEXT);",
        )?;
        {
            let w = Database::open_writer("/db", "")?;
            let mut w_scope = Scoped::new(w, Database::close);
            let w = &mut *w_scope;
            let mut sql =
                "PRAGMA journal_mode=WAL; PRAGMA wal_autocheckpoint=0; BEGIN;".to_string();
            for i in 1..2001i64 {
                sql.push_str(&format!(
                    " INSERT INTO t VALUES({i}, {}, 'pppppppppppppppppppppppppppppppp');",
                    i * 5
                ));
            }
            sql.push_str(" COMMIT;");
            let _ = w.exec(&sql)?;
            let _ = w.exec("UPDATE t SET v = v + 11 WHERE id = 42;")?;
        }
        let r = Database::open("/db")?;
        let mut r_scope = Scoped::new(r, Database::close);
        let r = &mut *r_scope;
        let _ = r.exec("BEGIN;")?;
        // Cold-pool WAL BETWEEN aggregate and row scans populate the pool on first touch.
        let want_sum = (100 + 299) * 200 / 2 * 5;
        assert!(
            connection_int(r, "SELECT SUM(v) FROM t WHERE id BETWEEN 100 AND 299")? == want_sum
        );
        let want_wal_sum = (1 + 100) * 100 / 2 * 5 + 11;
        assert!(
            connection_int(r, "SELECT SUM(v) FROM t WHERE id BETWEEN 1 AND 100")? == want_wal_sum
        );
        let _ = r.query("SELECT id, v FROM t WHERE id BETWEEN 500 AND 700")?;
        let used = r.session.pager.pool.frames.len() as u64 - r.session.pager.pool.free;
        assert!(used > 0);
        let reads_warm = r.session.pager.bytes_read;
        for _ in 0u64..10 {
            assert!(
                connection_int(r, "SELECT SUM(v) FROM t WHERE id BETWEEN 100 AND 299")? == want_sum
            );
            assert!(
                connection_int(r, "SELECT SUM(v) FROM t WHERE id BETWEEN 1 AND 100")?
                    == want_wal_sum
            );
            let rows = r.query("SELECT id, v FROM t WHERE id BETWEEN 500 AND 700")?;
            assert_eq!(rows.rows.len() as u64, 201);
        }
        assert_eq!(r.session.pager.bytes_read, reads_warm);
        // Peer WAL commit must not leak into the reader's frozen snapshot, then becomes visible after COMMIT.
        {
            let w2 = Database::open_writer("/db", "")?;
            let mut w2_scope = Scoped::new(w2, Database::close);
            let w2 = &mut *w2_scope;
            let _ =
                w2.exec("PRAGMA wal_autocheckpoint=0; UPDATE t SET v = v + 100 WHERE id = 150;")?;
        }
        assert!(
            connection_int(r, "SELECT SUM(v) FROM t WHERE id BETWEEN 100 AND 299")? == want_sum
        );
        assert_eq!(r.session.pager.bytes_read, reads_warm);
        let _ = r.exec("COMMIT;")?;
        assert_eq!(
            connection_int(r, "SELECT SUM(v) FROM t WHERE id BETWEEN 100 AND 299")?,
            want_sum + 100
        );
        // cache_size=0 clamps to MIN_CACHE_FRAMES (10); scanning stays bounded and never spills private frames.
        let _ = r.exec("PRAGMA cache_size = 0;")?;
        assert_eq!(r.session.pager.pool.ceiling, 10);
        assert_eq!(
            connection_int(r, "SELECT SUM(v) FROM t")?,
            (1 + 2000) * 2000 / 2 * 5 + 111
        );
        assert!(r.session.pager.pool.frames.len() <= 10);
        // During an editing transaction with a tiny pool, scanning unedited pages never forces dirty-page spills.
        let w3 = Database::open_writer("/db", "")?;
        let mut w3_scope = Scoped::new(w3, Database::close);
        let w3 = &mut *w3_scope;
        let _ = w3.exec("PRAGMA cache_size = 10; BEGIN; UPDATE t SET v = v + 1 WHERE id IN (1, 200, 400, 600, 800);")?;
        let spills_before = private_io(&w3.session.pager).body_writes;
        for _ in 0u64..3 {
            let _ = w3.query("SELECT id, v FROM t WHERE id BETWEEN 1000 AND 2000")?;
        }
        assert_eq!(private_io(&w3.session.pager).body_writes, spills_before);
        assert!(w3.session.pager.pool.frames.len() <= 10);
        assert_eq!(
            connection_int(w3, "SELECT SUM(v) FROM t WHERE id = 200")?,
            200 * 5 + 1
        );
        let _ = w3.exec("ROLLBACK;")?;
        Ok(())
    }
}

#[test]
fn a_single_page_miss_reads_into_its_own_frame_a_point_seek_never_speculates_and_a_short_read_leaves_the_frame_vacant()
-> TestResult {
    {
        let _fs = MemRoot::new();
        fs::write("/one", &numbered_pages(64)?)?;
        let p = test_pager("/one", 8)?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        for &n in [5u32, 6, 7, 9].iter() {
            let t = fetch(p, pg(n), VisibilityAt::Current, ReadHint::Seek)?;
            assert_eq!(be32(page_view(p, t)?, 0)?, n);
        }
        assert!(p.bytes_read == 4 * 512 && p.io.read.is_empty());
        assert!(p.pool.frames.len() == 8 && p.pool.slabs.len() == 8 && p.pool.recent.len() == 8);
        let fd = fs::open("/one", OpenHow::ReadWrite)?;
        let _fd_guard = Scoped::new(fd, close_quiet);
        fs::truncate(fd, 20 * 512 + 7)?;
        for &n in [21u32, 30].iter() {
            assert!(
                (match 'try_33: {
                    let _ = match fetch(p, pg(n), VisibilityAt::Current, ReadHint::Seek) {
                        Ok(v) => v,
                        Err(e) => break 'try_33 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(e) => matches!(e, Error::Truncated),
                })
            );
            assert!(matches!(
                resident(
                    &p.pool,
                    Tag {
                        page: pg(n),
                        version: VersionKey::Main(p.snap.main_epoch)
                    }
                ),
                None
            ));
        }
        let mut held = 0u64;
        for i in 0..p.pool.frames.len() as u64 {
            assert_eq!(p.pool.slabs[i as usize].len() as u64, 512);
            if matches!(p.pool.frames[i as usize], Some(_)) {
                held += 1;
            }
        }
        assert!(held == 4 && p.bytes_read == 4 * 512);
        let again = fetch(p, pg(6), VisibilityAt::Current, ReadHint::Seek)?;
        assert!(be32(page_view(p, again)?, 0)? == 6 && p.bytes_read == 4 * 512);
        Ok(())
    }
}

#[test]
fn resize_pool_evicts_frames_past_a_lower_ceiling_keeps_survivors_current_and_grows_again()
-> TestResult {
    {
        let _fs = MemRoot::new();
        fs::write("/size", &numbered_pages(64)?)?;
        let p = test_pager("/size", 16)?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        let mut held: Vec<Ticket> = Vec::new();
        for n in 2..18u32 {
            held.push(fetch(p, pg(n), VisibilityAt::Current, ReadHint::Seek)?);
        }
        assert_eq!(p.pool.frames.len() as u64, 16);
        resize_pool(p, 6)?;
        assert!(p.pool.ceiling == 6 && p.pool.frames.len() == 6 && p.pool.slabs.len() == 6);
        assert!(p.pool.recent.len() == 8 && p.pool.hand < 6);
        for &t in held.iter() {
            if t.slot.raw < 6 {
                assert_eq!(be32(page_view(p, t)?, 0)?, t.tag.page.raw);
            } else {
                assert!(stale_ticket(p, t) && matches!(resident(&p.pool, t.tag), None));
            }
        }
        for n in 30..50u32 {
            let t = fetch(p, pg(n), VisibilityAt::Current, ReadHint::Seek)?;
            assert!(be32(page_view(p, t)?, 0)? == n && p.pool.frames.len() == 6);
        }
        resize_pool(p, 40)?;
        for n in 2..42u32 {
            let _ = fetch(p, pg(n), VisibilityAt::Current, ReadHint::Seek)?;
        }
        assert!(p.pool.frames.len() == 40 && p.pool.recent.len() == 32);
        assert!(
            (match 'try_34: {
                match resize_pool(p, 3) {
                    Ok(v) => v,
                    Err(e) => break 'try_34 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => matches!(e, Error::ResourceLimit),
            })
        );
        p.phase = Phase::Poisoned;
        assert!(
            (match 'try_35: {
                match resize_pool(p, 8) {
                    Ok(v) => v,
                    Err(e) => break 'try_35 Err(e),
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
fn the_proof_bitmap_tracks_many_pages_without_collisions_and_keeps_overflow_bounded() -> TestResult
{
    {
        let _fs = MemRoot::new();
        fs::write("/grow", &numbered_pages(400)?)?;
        let p = test_pager("/grow", 16)?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        let layout = SeekLayout {
            header: PageLayout {
                kind: PAGE_LEAF_TABLE,
                first: 8,
                count: 0,
                content: 512,
            },
            low: 0,
            high: 0,
        };
        let e = p.snap.main_epoch;
        // Fresh pool allocates neither bitmaps nor cache for page 0 or >= PROVEN_MAX_PAGES.
        let mut fresh = pool_new(geometry(4096, 0)?, 16 * 4096)?;
        for &bad_pg in [0u32, PROVEN_MAX_PAGES as u32, 100_000_000u32, u32::MAX].iter() {
            let tm = Tag {
                page: pg(bad_pg),
                version: VersionKey::Main(e),
            };
            let tw = Tag {
                page: pg(bad_pg),
                version: VersionKey::Wal(e, WalFrame { raw: 4 }),
            };
            remember_layout(&mut fresh, tm, layout);
            remember_layout(&mut fresh, tw, layout);
            assert_eq!(fresh.proven_main.block_gen.len() as u64, 0);
            assert_eq!(fresh.proven_wal.block_gen.len() as u64, 0);
            assert_eq!(fresh.proven.len() as u64, 0);
            assert!(matches!(proven_layout(&fresh, tm), None) && !proven_page(&fresh, tm));
            assert!(matches!(proven_layout(&fresh, tw), None) && !proven_page(&fresh, tw));
        }
        // Page 0 is never proven or cached (for both Main and WAL).
        let zero = Tag {
            page: pg(0),
            version: VersionKey::Main(e),
        };
        let zero_wal = Tag {
            page: pg(0),
            version: VersionKey::Wal(e, WalFrame { raw: 4 }),
        };
        remember_layout(&mut p.pool, zero, layout);
        remember_layout(&mut p.pool, zero_wal, layout);
        assert!(!proven_page(&p.pool, zero) && !proven_bits_has(&p.pool.proven_main, e.raw, 0));
        assert!(matches!(proven_layout(&p.pool, zero), None));
        assert!(!proven_page(&p.pool, zero_wal) && !proven_bits_has(&p.pool.proven_wal, e.raw, 4));
        assert!(matches!(proven_layout(&p.pool, zero_wal), None));
        assert_eq!(p.pool.proven.len() as u64, 0);
        // 20,000 pages far exceed 4 * frames (64) and PROVEN_OVERFLOW_SLOTS (256), yet all stay proven.
        for n in 1..20_001u32 {
            remember_layout(
                &mut p.pool,
                Tag {
                    page: pg(n),
                    version: VersionKey::Main(e),
                },
                layout,
            );
        }
        assert_eq!(p.pool.proven.len() as u64, PROVEN_OVERFLOW_SLOTS);
        assert_eq!(p.pool.proven_main.block_gen.len() as u64, 64);
        for n in 1..20_001u32 {
            assert!(proven_page(
                &p.pool,
                Tag {
                    page: pg(n),
                    version: VersionKey::Main(e)
                }
            ));
        }
        assert!(!proven_page(
            &p.pool,
            Tag {
                page: pg(20_001),
                version: VersionKey::Main(e)
            }
        ));
        // Private tags never enter either the bitmap or the write-through cache.
        let priv_tag = Tag {
            page: pg(9),
            version: VersionKey::Private(VersionId { raw: 3 }),
        };
        remember_layout(&mut p.pool, priv_tag, layout);
        assert!(
            !proven_page(&p.pool, priv_tag) && matches!(proven_layout(&p.pool, priv_tag), None)
        );
        // Huge page numbers at or past PROVEN_MAX_PAGES do not grow the bitmap or enter the cache.
        let valid_255 = Tag {
            page: pg(255),
            version: VersionKey::Main(e),
        };
        remember_layout(&mut p.pool, valid_255, layout);
        let huge_a = Tag {
            page: pg(PROVEN_MAX_PAGES as u32),
            version: VersionKey::Main(e),
        };
        let huge_b = Tag {
            page: pg(100_000_000),
            version: VersionKey::Main(e),
        };
        let huge_c = Tag {
            page: pg(u32::MAX),
            version: VersionKey::Main(e),
        };
        remember_layout(&mut p.pool, huge_a, layout);
        remember_layout(&mut p.pool, huge_b, layout);
        remember_layout(&mut p.pool, huge_c, layout);
        assert_eq!(p.pool.proven_main.block_gen.len() as u64, 64);
        assert!(
            !proven_page(&p.pool, huge_a)
                && !proven_page(&p.pool, huge_b)
                && !proven_page(&p.pool, huge_c)
        );
        assert!(
            matches!(proven_layout(&p.pool, huge_a), None)
                && matches!(proven_layout(&p.pool, huge_b), None)
                && matches!(proven_layout(&p.pool, huge_c), None)
        );
        assert!(proven_layout(&p.pool, valid_255) == Some(layout));
        // Highest valid bitmap page PROVEN_MAX_PAGES - 1 still works cleanly.
        let edge = Tag {
            page: pg((PROVEN_MAX_PAGES - 1) as u32),
            version: VersionKey::Main(e),
        };
        remember_layout(&mut p.pool, edge, layout);
        assert!(proven_page(&p.pool, edge) && proven_layout(&p.pool, edge) == Some(layout));
        Ok(())
    }
}

#[test]
fn the_proof_bitmap_forgets_single_pages_clears_in_o_1_and_survives_u32_gen_wrap() -> TestResult {
    let mut pool = pool_new(geometry(4096, 0)?, 16 * 4096)?;
    let layout = SeekLayout {
        header: PageLayout {
            kind: PAGE_LEAF_TABLE,
            first: 8,
            count: 0,
            content: 4096,
        },
        low: 0,
        high: 0,
    };
    let e1 = Epoch { raw: 7 };
    let e2 = Epoch { raw: 8 };
    let e0 = Epoch { raw: 0 };
    for &n in [10u32, 63, 64, 65, 511, 512, 513].iter() {
        remember_layout(
            &mut pool,
            Tag {
                page: pg(n),
                version: VersionKey::Main(e1),
            },
            layout,
        );
    }
    // Forgetting one page clears only that bit and leaves word and block neighbors intact.
    forget_proven(
        &mut pool,
        Tag {
            page: pg(64),
            version: VersionKey::Main(e1),
        },
    );
    assert!(!proven_page(
        &pool,
        Tag {
            page: pg(64),
            version: VersionKey::Main(e1)
        }
    ));
    for &n in [10u32, 63, 65, 511, 512, 513].iter() {
        assert!(proven_page(
            &pool,
            Tag {
                page: pg(n),
                version: VersionKey::Main(e1)
            }
        ));
    }
    // clear_proven drops all pages without resurrecting sibling bits on re-insert (same owner).
    let prev_blocks = pool.proven_main.block_gen.len() as u64;
    clear_proven(&mut pool);
    assert_eq!(pool.proven_main.block_gen.len() as u64, prev_blocks);
    for &n in [10u32, 63, 65, 511, 512, 513].iter() {
        assert!(!proven_page(
            &pool,
            Tag {
                page: pg(n),
                version: VersionKey::Main(e1)
            }
        ));
    }
    remember_layout(
        &mut pool,
        Tag {
            page: pg(65),
            version: VersionKey::Main(e1),
        },
        layout,
    );
    assert!(proven_page(
        &pool,
        Tag {
            page: pg(65),
            version: VersionKey::Main(e1)
        }
    ));
    assert!(!proven_page(
        &pool,
        Tag {
            page: pg(63),
            version: VersionKey::Main(e1)
        }
    ));
    assert!(!proven_page(
        &pool,
        Tag {
            page: pg(10),
            version: VersionKey::Main(e1)
        }
    ));
    // Switching owner clears prior owner's block without resurrecting siblings; owner 0 works too.
    remember_layout(
        &mut pool,
        Tag {
            page: pg(65),
            version: VersionKey::Main(e2),
        },
        layout,
    );
    assert!(proven_page(
        &pool,
        Tag {
            page: pg(65),
            version: VersionKey::Main(e2)
        }
    ));
    assert!(!proven_page(
        &pool,
        Tag {
            page: pg(65),
            version: VersionKey::Main(e1)
        }
    ));
    remember_layout(
        &mut pool,
        Tag {
            page: pg(3),
            version: VersionKey::Main(e0),
        },
        layout,
    );
    assert!(proven_page(
        &pool,
        Tag {
            page: pg(3),
            version: VersionKey::Main(e0)
        }
    ));
    // Force gen wrap from u32.MAX -> 1: stale block_gen == 1 and u32.MAX bits must not resurrect.
    pool.proven_main.block_gen[0] = 1;
    pool.proven_main.bits[0] = u64::MAX;
    pool.proven_main.block_gen[1] = u32::MAX;
    pool.proven_main.bits[8] = u64::MAX;
    pool.proven_main.gen_ = u32::MAX;
    pool.proven_main.owner = 99;
    pool.proven_main.active = true;
    remember_layout(
        &mut pool,
        Tag {
            page: pg(5),
            version: VersionKey::Main(Epoch { raw: 100 }),
        },
        layout,
    );
    assert_eq!(pool.proven_main.gen_, 1);
    assert!(proven_page(
        &pool,
        Tag {
            page: pg(5),
            version: VersionKey::Main(Epoch { raw: 100 })
        }
    ));
    assert!(!proven_page(
        &pool,
        Tag {
            page: pg(4),
            version: VersionKey::Main(Epoch { raw: 100 })
        }
    ));
    assert!(!proven_page(
        &pool,
        Tag {
            page: pg(6),
            version: VersionKey::Main(Epoch { raw: 100 })
        }
    ));
    assert!(!proven_page(
        &pool,
        Tag {
            page: pg(512),
            version: VersionKey::Main(Epoch { raw: 100 })
        }
    ));
    // WAL frames are tracked per generation, excluding page 1.
    let w1 = Tag {
        page: pg(2),
        version: VersionKey::Wal(e1, WalFrame { raw: 4 }),
    };
    let w1_p1 = Tag {
        page: pg(1),
        version: VersionKey::Wal(e1, WalFrame { raw: 5 }),
    };
    let w2 = Tag {
        page: pg(2),
        version: VersionKey::Wal(e2, WalFrame { raw: 4 }),
    };
    remember_layout(&mut pool, w1, layout);
    remember_layout(&mut pool, w1_p1, layout);
    assert!(
        proven_page(&pool, w1)
            && !proven_page(&pool, w1_p1)
            && proven_layout(&pool, w1_p1) == Some(layout)
    );
    // WAL tags with page 0 or >= PROVEN_MAX_PAGES cannot be remembered, hit, or forget a valid frame.
    let w1_p0 = Tag {
        page: pg(0),
        version: VersionKey::Wal(e1, WalFrame { raw: 4 }),
    };
    let w1_huge = Tag {
        page: pg(PROVEN_MAX_PAGES as u32),
        version: VersionKey::Wal(e1, WalFrame { raw: 4 }),
    };
    let w1_max = Tag {
        page: pg(u32::MAX),
        version: VersionKey::Wal(e1, WalFrame { raw: 4 }),
    };
    let w1_new0 = Tag {
        page: pg(0),
        version: VersionKey::Wal(e1, WalFrame { raw: 6 }),
    };
    let w1_newh = Tag {
        page: pg(PROVEN_MAX_PAGES as u32),
        version: VersionKey::Wal(e1, WalFrame { raw: 7 }),
    };
    remember_layout(&mut pool, w1_p0, layout);
    remember_layout(&mut pool, w1_huge, layout);
    remember_layout(&mut pool, w1_max, layout);
    remember_layout(&mut pool, w1_new0, layout);
    remember_layout(&mut pool, w1_newh, layout);
    assert!(!proven_page(&pool, w1_p0) && matches!(proven_layout(&pool, w1_p0), None));
    assert!(!proven_page(&pool, w1_huge) && matches!(proven_layout(&pool, w1_huge), None));
    assert!(!proven_page(&pool, w1_max) && matches!(proven_layout(&pool, w1_max), None));
    assert!(
        !proven_page(&pool, w1_new0)
            && matches!(proven_layout(&pool, w1_new0), None)
            && !proven_bits_has(&pool.proven_wal, e1.raw, 6)
    );
    assert!(
        !proven_page(&pool, w1_newh)
            && matches!(proven_layout(&pool, w1_newh), None)
            && !proven_bits_has(&pool.proven_wal, e1.raw, 7)
    );
    forget_proven(&mut pool, w1_p0);
    forget_proven(&mut pool, w1_huge);
    forget_proven(&mut pool, w1_max);
    assert!(proven_page(&pool, w1));
    remember_layout(&mut pool, w2, layout);
    assert!(proven_page(&pool, w2) && !proven_page(&pool, w1));
    Ok(())
}

#[test]
fn read_proven_seek_layout_rejects_mismatches_and_re_verifies_after_forget_or_new_epoch()
-> TestResult {
    {
        let _fs = MemRoot::new();
        fs::write("/db", &seek_image()?)?;
        let p = test_pager("/db", 4)?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        let Some(hit) = seek_borrowed_rowid(p, 2, 1)? else {
            return Err(Error::Corrupt.into());
        };
        let g = p.pool.geometry;
        let bytes = page_view(p, hit.ticket)?;
        let parsed = read_proven_seek_layout(bytes, pg(2), g)?;
        assert!(
            parsed.header.kind == PAGE_LEAF_TABLE
                && parsed.header.count == 2
                && parsed.low == 1
                && parsed.high == 2
        );
        // Invalid page numbers (0, u32.MAX, and the pending-byte lock page) fail Corrupt.
        assert!(matches!(
            read_proven_seek_layout(bytes, pg(0), g),
            Err(Error::Corrupt)
        ));
        assert!(matches!(
            read_proven_seek_layout(bytes, pg(u32::MAX), g),
            Err(Error::Corrupt)
        ));
        assert!(matches!(
            read_proven_seek_layout(bytes, pg(2_097_153), g),
            Err(Error::Corrupt)
        ));
        let g4k = geometry(4096, 0)?;
        let mut buf4k: Vec<u8> = Vec::new();
        for _ in 0u64..4096 {
            buf4k.push(0);
        }
        buf4k[0] = PAGE_LEAF_TABLE;
        buf4k[5] = 0x10;
        let _ = read_proven_seek_layout(&buf4k, pg(262_144), g4k)?;
        assert!(matches!(
            read_proven_seek_layout(&buf4k, pg(262_145), g4k),
            Err(Error::Corrupt)
        ));
        let _ = read_proven_seek_layout(&buf4k, pg(262_146), g4k)?;
        assert!(matches!(
            read_proven_seek_layout(&buf4k, pg(0), g4k),
            Err(Error::Corrupt)
        ));
        assert!(matches!(
            read_proven_seek_layout(&buf4k, pg(u32::MAX), g4k),
            Err(Error::Corrupt)
        ));
        // Kind mismatch (index leaf) and smaller usable geometry fail Corrupt.
        let mut bad_kind = test_bytes(bytes);
        bad_kind[0] = PAGE_LEAF_INDEX;
        assert!(matches!(
            read_proven_seek_layout(&bad_kind, pg(2), g),
            Err(Error::Corrupt)
        ));
        let bad_usable = geometry(512, 32)?;
        let mut past_usable = test_bytes(bytes);
        past_usable[5] = 0x01;
        past_usable[6] = 0xf0;
        assert!(matches!(
            read_proven_seek_layout(&past_usable, pg(2), bad_usable),
            Err(Error::Corrupt)
        ));
        let short_page = &bytes[..400];
        assert!(matches!(
            read_proven_seek_layout(short_page, pg(2), g),
            Err(Error::Corrupt)
        ));
        let wrong_size = geometry(4096, 0)?;
        assert!(matches!(
            read_proven_seek_layout(bytes, pg(2), wrong_size),
            Err(Error::Corrupt)
        ));
        // Reversed endpoints fail Corrupt.
        let mut rev = test_bytes(bytes);
        let p0_hi = rev[8];
        let p0_lo = rev[9];
        rev[8] = rev[10];
        rev[9] = rev[11];
        rev[10] = p0_hi;
        rev[11] = p0_lo;
        assert!(matches!(
            read_proven_seek_layout(&rev, pg(2), g),
            Err(Error::Corrupt)
        ));
        // Corrupting the file on disk and bumping main_epoch or forgetting forces re-verification.
        let tag = hit.ticket.tag;
        evict(p, hit.ticket.slot)?;
        forget_proven(&mut p.pool, tag);
        assert!(matches!(proven_layout(&p.pool, tag), None) && !proven_page(&p.pool, tag));
        if true {
            let fd = fs::open("/db", OpenHow::ReadWrite)?;
            let _fd_guard = Scoped::new(fd, close_quiet);
            write_exact(fd, 1017, b"\x03")?;
        }
        assert!(matches!(seek_borrowed_rowid(p, 2, 1), Err(Error::Corrupt)));
        Ok(())
    }
}

#[test]
fn tiny_cache_size_with_heavy_eviction_savepoint_rollback_and_integrity_check() -> TestResult {
    {
        let _fs = MemRoot::new();
        let mut script = "CREATE TABLE t(k INTEGER PRIMARY KEY, v INT, pad TEXT); INSERT INTO t VALUES(1, 10, '0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef');".to_string();
        for _ in 0u64..11 {
            script = format!("{script} INSERT INTO t(v, pad) SELECT v + 1, pad FROM t;");
        }
        if true {
            let w = Database::open_writer("/tiny_evict", "")?;
            let mut w_scope = Scoped::new(w, Database::close);
            let w = &mut *w_scope;
            let _ = w.exec(&format!("BEGIN; {script} COMMIT;"))?;
            let _ = w.exec("PRAGMA cache_size = -64;")?;
            for i in 1..400i64 {
                let id = ((i * 97) % 2048) + 1;
                assert_eq!(pl_int(w, &format!("SELECT k FROM t WHERE k = {id}"))?, id);
            }
            let v777 = pl_int(w, "SELECT v FROM t WHERE k = 777")?;
            let _ = w.exec("BEGIN; SAVEPOINT s1; UPDATE t SET v = -999 WHERE k % 13 = 0; ROLLBACK TO s1; RELEASE s1; UPDATE t SET v = v + 100 WHERE k = 777; COMMIT;")?;
            assert!(pl_text_eq(w, "PRAGMA integrity_check", "ok")?);
            assert_eq!(pl_int(w, "SELECT count(*) FROM t WHERE v = -999")?, 0);
            assert_eq!(pl_int(w, "SELECT v FROM t WHERE k = 777")?, v777 + 100);
        }
        let r = Database::open("/tiny_evict")?;
        let mut r_scope = Scoped::new(r, Database::close);
        let r = &mut *r_scope;
        let _ = r.exec("PRAGMA cache_size = -40;")?;
        assert_eq!(pl_int(r, "SELECT count(*) FROM t")?, 2048);
        assert!(pl_text_eq(r, "PRAGMA integrity_check", "ok")?);
        for i in 1..300i64 {
            let id = ((i * 53) % 2048) + 1;
            assert_eq!(pl_int(r, &format!("SELECT k FROM t WHERE k = {id}"))?, id);
        }
        assert!(!r.session.pager.pool.proven_main.block_gen.is_empty());
        Ok(())
    }
}

pub fn ring_frame(page: u32) -> Option<Frame> {
    let stamp = Epoch { raw: page as u64 };
    Some(Frame {
        tag: Tag {
            page: pg(page),
            version: VersionKey::Main(Epoch { raw: 1 }),
        },
        incarnation: stamp,
        content: stamp,
        heat: Heat::Stream,
        layout: LayoutProof::Unchecked,
        memory_dirty: false,
        layout_local: false,
    })
}

pub fn ring_branch(pool: &BufferPool, i: u64) -> bool {
    matches!(pool.frames[i as usize], Some(f) if matches!(f.heat, Heat::Branch))
}

#[test]
fn a_branch_marked_again_keeps_only_its_newest_ring_entry_so_an_older_expiry_spares_it()
-> TestResult {
    // 32 KiB pages: at most two frames hold Branch heat.
    let mut pool = pool_new(geometry(32768, 0)?, 4 * 32768)?;
    for k in 0u64..4 {
        pool.frames.push(ring_frame((k + 2) as u32));
    }
    touch_frame(&mut pool, FrameId { raw: 0 }, ReadHint::Branch);
    touch_frame(&mut pool, FrameId { raw: 1 }, ReadHint::Branch);
    // The clock demotes slot 1, and a descent marks it again.
    let Some(f) = pool.frames[1] else {
        return Err(Error::Corrupt.into());
    };
    let mut demoted = f;
    demoted.heat = Heat::Referenced;
    pool.frames[1] = Some(demoted);
    touch_frame(&mut pool, FrameId { raw: 1 }, ReadHint::Branch);
    assert!(ring_branch(&pool, 1) && !ring_branch(&pool, 0));
    // Slot 2's mark expires slot 1's stale entry, which demotes nothing.
    touch_frame(&mut pool, FrameId { raw: 2 }, ReadHint::Branch);
    assert!(ring_branch(&pool, 1) && ring_branch(&pool, 2));
    // Slot 3's mark expires slot 1's newest entry, now the oldest.
    touch_frame(&mut pool, FrameId { raw: 3 }, ReadHint::Branch);
    assert!(!ring_branch(&pool, 1) && ring_branch(&pool, 2) && ring_branch(&pool, 3));
    Ok(())
}

pub fn pl_int(db: &mut Database, sql: &str) -> Result<i64, Error> {
    let r = db.query(sql)?;
    let Some(cell) = r.cell(0, 0) else {
        return Err(Error::Corrupt);
    };
    match cell {
        OwnedVal::Int(v) => Ok(*v),
        _ => Err(Error::Corrupt),
    }
}

pub fn pl_text_eq(db: &mut Database, sql: &str, want: &str) -> Result<bool, Error> {
    let mut st = db.prepare(sql)?;
    let got = 'try_36: {
        if (match st.step(db) {
            Ok(v) => v,
            Err(e) => break 'try_36 Err(e),
        }) != StepResult::Row
        {
            break 'try_36 Err(Error::Corrupt);
        }
        let w = want.as_bytes();
        let ok = match (match st.column(0) {
            Ok(v) => v,
            Err(e) => break 'try_36 Err(e),
        })
        .clone()
        {
            OwnedVal::Text(b) => &b == w,
            _ => false,
        };
        Ok(ok)
    };
    let fin = pl_finish(st, db);
    if let Err(e) = fin {
        return Err(e);
    }
    match got {
        Ok(v) => Ok(v),
        Err(e) => Err(e),
    }
}

pub fn pl_step_int(st: &mut Statement, db: &mut Database) -> Result<i64, Error> {
    if st.step(db)? != StepResult::Row {
        return Err(Error::Corrupt);
    }
    let v = match st.column(0)?.clone() {
        OwnedVal::Int(n) => n,
        _ => return Err(Error::Corrupt),
    };
    st.reset(db)?;
    Ok(v)
}

pub fn pl_finish(st: Statement, db: &mut Database) -> Result<(), Error> {
    match Statement::finish(st, db) {
        StatementEnd::Closed => Ok(()),
        StatementEnd::Failed(e) => Err(e),
        StatementEnd::WrongOwner(still) => {
            release_statement(still);
            Err(Error::Usage)
        }
    }
}

#[test]
fn delete_mode_releases_shared_lock_between_autocommit_statements_and_refreshes_cache() -> TestResult
{
    if target_os() as u8 == 2 || target_os() as u8 == 3 {
        return Ok(());
    }
    {
        let tmp = TempDir::with_prefix("bsq-pl-ac")?;
        let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
        let tmp = &mut *tmp_scope;
        let dir = tmp.path();
        let path = format!("{dir}/db");
        let a = Database::open_writer(&path, dir)?;
        let mut a_scope = Scoped::new(a, Database::close);
        let a = &mut *a_scope;
        let _ =
            a.exec("CREATE TABLE t(k INTEGER PRIMARY KEY, v INT); INSERT INTO t VALUES(1, 10);")?;
        assert!(pl_text_eq(a, "PRAGMA journal_mode", "delete")?);
        assert!(
            matches!(a.session.pager.main_lock, MainLock::None) && !a.session.pager.read_lock_held
        );
        // Second RW connection and RO connection can open while A is idle.
        let b = Database::open_writer(&path, dir)?;
        let mut b_scope = Scoped::new(b, Database::close);
        let b = &mut *b_scope;
        let ro = Database::open(&path)?;
        let mut ro_scope = Scoped::new(ro, Database::close);
        let ro = &mut *ro_scope;
        // Warm caches and prepared statements on both A and RO.
        let mut st_a = a.prepare("SELECT sum(v) FROM t")?;
        let st_ro_res = ro.prepare("SELECT sum(v) FROM t");
        let mut st_ro = match st_ro_res {
            Ok(s) => s,
            Err(e) => {
                pl_finish(st_a, a)?;
                return Err(e.into());
            }
        };
        let ran = 'try_37: {
            assert_eq!(
                match pl_step_int(&mut st_a, a) {
                    Ok(v) => v,
                    Err(e) => break 'try_37 Err(e),
                },
                10
            );
            assert_eq!(
                match pl_step_int(&mut st_ro, ro) {
                    Ok(v) => v,
                    Err(e) => break 'try_37 Err(e),
                },
                10
            );
            assert!(
                matches!(a.session.pager.main_lock, MainLock::None)
                    && !a.session.pager.read_lock_held
            );
            assert!(
                matches!(ro.session.pager.main_lock, MainLock::None)
                    && !ro.session.pager.read_lock_held
            );
            // B writes and commits while A and RO stay open (autocommit idle).
            let _ = match b.exec("INSERT INTO t VALUES(2, 25); UPDATE t SET v = 15 WHERE k = 1;") {
                Ok(v) => v,
                Err(e) => break 'try_37 Err(e),
            };
            assert!(matches!(b.session.pager.main_lock, MainLock::None));
            // Both A and RO observe B's committed rows without stale cache.
            assert_eq!(
                match pl_step_int(&mut st_a, a) {
                    Ok(v) => v,
                    Err(e) => break 'try_37 Err(e),
                },
                40
            );
            assert_eq!(
                match pl_step_int(&mut st_ro, ro) {
                    Ok(v) => v,
                    Err(e) => break 'try_37 Err(e),
                },
                40
            );
            // Parked reader holds shared lock until reset, then B commits cleanly.
            assert!(
                (match st_ro.step(ro) {
                    Ok(v) => v,
                    Err(e) => break 'try_37 Err(e),
                }) == StepResult::Row
            );
            assert!(
                matches!(ro.session.pager.main_lock, MainLock::Shared)
                    && ro.session.pager.read_lock_held
            );
            assert!(matches!(
                b.exec("INSERT INTO t VALUES(3, 5)"),
                Err(Error::Busy)
            ));
            match st_ro.reset(ro) {
                Ok(v) => v,
                Err(e) => break 'try_37 Err(e),
            };
            assert!(
                matches!(ro.session.pager.main_lock, MainLock::None)
                    && !ro.session.pager.read_lock_held
            );
            let _ = match b.exec("INSERT INTO t VALUES(3, 5)") {
                Ok(v) => v,
                Err(e) => break 'try_37 Err(e),
            };
            assert_eq!(
                match pl_step_int(&mut st_a, a) {
                    Ok(v) => v,
                    Err(e) => break 'try_37 Err(e),
                },
                45
            );
            assert_eq!(
                match pl_step_int(&mut st_ro, ro) {
                    Ok(v) => v,
                    Err(e) => break 'try_37 Err(e),
                },
                45
            );
            Ok(true)
        };
        let fa = pl_finish(st_a, a);
        pl_finish(st_ro, ro)?;
        if let Err(e) = fa {
            return Err(e.into());
        }
        if let Err(e) = ran {
            return Err(e.into());
        };
        Ok(())
    }
}

#[test]
fn delete_mode_active_read_transaction_blocks_writers_until_commit_or_rollback() -> TestResult {
    if target_os() as u8 == 2 || target_os() as u8 == 3 {
        return Ok(());
    }
    {
        let tmp = TempDir::with_prefix("bsq-pl-tx")?;
        let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
        let tmp = &mut *tmp_scope;
        let dir = tmp.path();
        let path = format!("{dir}/db");
        let a = Database::open_writer(&path, dir)?;
        let mut a_scope = Scoped::new(a, Database::close);
        let a = &mut *a_scope;
        let _ =
            a.exec("CREATE TABLE t(k INTEGER PRIMARY KEY, v INT); INSERT INTO t VALUES(1, 100);")?;
        let b = Database::open_writer(&path, dir)?;
        let mut b_scope = Scoped::new(b, Database::close);
        let b = &mut *b_scope;
        let ro = Database::open(&path)?;
        let mut ro_scope = Scoped::new(ro, Database::close);
        let ro = &mut *ro_scope;
        // RW A starts deferred read tx: RO can still read, B cannot write.
        let _ = a.exec("BEGIN;")?;
        assert_eq!(pl_int(a, "SELECT v FROM t WHERE k=1")?, 100);
        assert!(matches!(a.session.pager.main_lock, MainLock::Shared));
        assert_eq!(pl_int(ro, "SELECT v FROM t WHERE k=1")?, 100);
        assert!(matches!(
            b.exec("INSERT INTO t VALUES(2, 200)"),
            Err(Error::Busy)
        ));
        assert!(matches!(b.exec("BEGIN IMMEDIATE"), Err(Error::Busy)));
        assert!(matches!(b.session.pager.main_lock, MainLock::None));
        // busy_timeout waits before returning Busy while A holds the read tx.
        Database::set_busy_timeout(b, Duration { ns: 25 * 1_000_000 });
        let t0 = now_ns();
        assert!(matches!(
            b.exec("INSERT INTO t VALUES(2, 200)"),
            Err(Error::Busy)
        ));
        assert!(now_ns() - t0 >= 10_000_000);
        Database::set_busy_timeout(b, Duration { ns: 0 * 1_000_000 });
        assert!(matches!(b.session.pager.main_lock, MainLock::None));
        let _ = a.exec("COMMIT;")?;
        assert!(matches!(a.session.pager.main_lock, MainLock::None));
        let _ = b.exec("INSERT INTO t VALUES(2, 200)")?;
        assert_eq!(pl_int(a, "SELECT count(*) FROM t")?, 2);
        // RO starts deferred read tx: B gets Busy until RO rolls back.
        let _ = ro.exec("BEGIN;")?;
        assert_eq!(pl_int(ro, "SELECT count(*) FROM t")?, 2);
        assert!(matches!(
            b.exec("INSERT INTO t VALUES(3, 300)"),
            Err(Error::Busy)
        ));
        let _ = ro.exec("ROLLBACK;")?;
        assert!(matches!(ro.session.pager.main_lock, MainLock::None));
        let _ = b.exec("INSERT INTO t VALUES(3, 300)")?;
        assert_eq!(pl_int(ro, "SELECT count(*) FROM t")?, 3);
        Ok(())
    }
}

#[test]
fn delete_mode_deferred_write_upgrade_contention_rollback_and_wal_mode_switch() -> TestResult {
    if target_os() as u8 == 2 || target_os() as u8 == 3 {
        return Ok(());
    }
    {
        let tmp = TempDir::with_prefix("bsq-pl-up")?;
        let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
        let tmp = &mut *tmp_scope;
        let dir = tmp.path();
        let path = format!("{dir}/db");
        let a = Database::open_writer(&path, dir)?;
        let mut a_scope = Scoped::new(a, Database::close);
        let a = &mut *a_scope;
        let _ =
            a.exec("CREATE TABLE t(k INTEGER PRIMARY KEY, v INT); INSERT INTO t VALUES(1, 1);")?;
        let b = Database::open_writer(&path, dir)?;
        let mut b_scope = Scoped::new(b, Database::close);
        let b = &mut *b_scope;
        let ro = Database::open(&path)?;
        let mut ro_scope = Scoped::new(ro, Database::close);
        let ro = &mut *ro_scope;
        // Upgrade under contention fails Busy without dropping A's transaction.
        let _ = ro.exec("BEGIN;")?;
        assert_eq!(pl_int(ro, "SELECT v FROM t WHERE k=1")?, 1);
        let _ = a.exec("BEGIN;")?;
        assert_eq!(pl_int(a, "SELECT v FROM t WHERE k=1")?, 1);
        assert!(matches!(a.session.pager.main_lock, MainLock::Shared));
        let mut ins = a.prepare("INSERT INTO t VALUES(?1, ?2)")?;
        let cont = 'try_38: {
            match ins.bind(1, &OwnedVal::Int(2)) {
                Ok(v) => v,
                Err(e) => break 'try_38 Err(e),
            };
            match ins.bind(2, &OwnedVal::Int(20)) {
                Ok(v) => v,
                Err(e) => break 'try_38 Err(e),
            };
            assert!(matches!(ins.step(a), Err(Error::Busy)));
            assert!(matches!(ins.reset(a), Err(Error::Busy)));
            assert!(
                in_transaction(&a.session.pager)
                    && matches!(a.session.pager.main_lock, MainLock::Shared)
            );
            let _ = match ro.exec("COMMIT;") {
                Ok(v) => v,
                Err(e) => break 'try_38 Err(e),
            };
            // Once RO finishes, upgrade succeeds with no lock gap and fast_dml stays safe.
            assert!(
                (match ins.step(a) {
                    Ok(v) => v,
                    Err(e) => break 'try_38 Err(e),
                }) == StepResult::Done
            );
            assert!(matches!(a.session.pager.main_lock, MainLock::Exclusive));
            match ins.reset(a) {
                Ok(v) => v,
                Err(e) => break 'try_38 Err(e),
            };
            match ins.bind(1, &OwnedVal::Int(3)) {
                Ok(v) => v,
                Err(e) => break 'try_38 Err(e),
            };
            match ins.bind(2, &OwnedVal::Int(30)) {
                Ok(v) => v,
                Err(e) => break 'try_38 Err(e),
            };
            assert!(
                (match ins.step(a) {
                    Ok(v) => v,
                    Err(e) => break 'try_38 Err(e),
                }) == StepResult::Done
            );
            Ok(true)
        };
        pl_finish(ins, a)?;
        if let Err(e) = cont {
            return Err(e.into());
        }
        let _ = a.exec("COMMIT;")?;
        assert!(matches!(a.session.pager.main_lock, MainLock::None));
        assert_eq!(pl_int(b, "SELECT sum(v) FROM t")?, 51);
        // Rollback after partial write releases exclusive lock and discards rows.
        let _ = a.exec("BEGIN; INSERT INTO t VALUES(4, 400);")?;
        assert!(matches!(a.session.pager.main_lock, MainLock::Exclusive));
        assert!(matches!(
            b.query("SELECT count(*) FROM t"),
            Err(Error::Busy)
        ));
        let _ = a.exec("ROLLBACK;")?;
        assert!(matches!(a.session.pager.main_lock, MainLock::None));
        assert_eq!(pl_int(b, "SELECT count(*) FROM t")?, 3);
        // WAL mode switch by B while A and RO are idle.
        assert!(pl_text_eq(b, "PRAGMA journal_mode=WAL", "wal")?);
        let _ = b.exec("INSERT INTO t VALUES(5, 50);")?;
        assert_eq!(pl_int(ro, "SELECT sum(v) FROM t")?, 101);
        assert!(matches!(ro.session.pager.lease.guard, Guard::Live(_)));
        let _ = a.exec("INSERT INTO t VALUES(6, 60);")?;
        assert!(
            matches!(a.session.pager.lease.access, Access::SharedWriter)
                && matches!(a.session.pager.lease.guard, Guard::Live(_))
        );
        assert_eq!(pl_int(b, "SELECT sum(v) FROM t")?, 161);
        Ok(())
    }
}

pub fn replacement_untouched() -> Result<bool, IoError> {
    Ok(fs::stat("/db")?.len == 0 && !fs::exists("/db-journal")?)
}

#[test]
fn delete_mode_detects_replaced_file_while_idle_and_honors_locking_mode_exclusive() -> TestResult {
    if target_os() as u8 == 2 || target_os() as u8 == 3 {
        return Ok(());
    }
    {
        let tmp = TempDir::with_prefix("bsq-pl-ex")?;
        let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
        let tmp = &mut *tmp_scope;
        let dir = tmp.path();
        let path = format!("{dir}/db");
        let a = Database::open_writer(&path, dir)?;
        let mut a_scope = Scoped::new(a, Database::close);
        let a = &mut *a_scope;
        let _ =
            a.exec("CREATE TABLE t(k INTEGER PRIMARY KEY, v INT); INSERT INTO t VALUES(1, 7);")?;
        let ro = Database::open(&path)?;
        let mut ro_scope = Scoped::new(ro, Database::close);
        let ro = &mut *ro_scope;
        // Replaced file between statements refuses Busy without touching replacement or poisoning.
        fs::rename(&path, &format!("{dir}/old"))?;
        fs::write(&path, &[])?;
        assert!(matches!(a.query("SELECT v FROM t"), Err(Error::Busy)));
        assert!(matches!(ro.query("SELECT v FROM t"), Err(Error::Busy)));
        assert!(
            !matches!(a.session.pager.phase, Phase::Poisoned)
                && !matches!(ro.session.pager.phase, Phase::Poisoned)
        );
        assert_eq!(fs::stat(&path)?.len, 0);
        fs::remove(&path)?;
        fs::rename(&format!("{dir}/old"), &path)?;
        assert_eq!(pl_int(a, "SELECT v FROM t")?, 7);
        assert_eq!(pl_int(ro, "SELECT v FROM t")?, 7);
        // PRAGMA locking_mode=EXCLUSIVE retains lock until NORMAL (or close).
        assert!(pl_text_eq(a, "PRAGMA locking_mode=EXCLUSIVE", "exclusive")?);
        assert!(
            matches!(a.session.pager.main_lock, MainLock::Exclusive)
                && a.session.pager.lock_exclusive_mode
        );
        assert!(matches!(ro.query("SELECT v FROM t"), Err(Error::Busy)));
        assert_eq!(pl_int(a, "SELECT v FROM t")?, 7);
        assert!(matches!(a.session.pager.main_lock, MainLock::Exclusive));
        assert!(pl_text_eq(a, "PRAGMA locking_mode=NORMAL", "normal")?);
        assert!(
            matches!(a.session.pager.main_lock, MainLock::None)
                && !a.session.pager.lock_exclusive_mode
        );
        assert_eq!(pl_int(ro, "SELECT v FROM t")?, 7);
        // locking_mode=EXCLUSIVE set before CREATE TABLE on an absent DB retains lock after create.
        let p2 = format!("{dir}/newdb");
        let c = Database::open_writer(&p2, dir)?;
        let mut c_scope = Scoped::new(c, Database::close);
        let c = &mut *c_scope;
        assert!(pl_text_eq(c, "PRAGMA locking_mode=EXCLUSIVE", "exclusive")?);
        let _ = c.exec("CREATE TABLE u(x INT); INSERT INTO u VALUES(9);")?;
        assert!(matches!(c.session.pager.main_lock, MainLock::Exclusive));
        assert!(
            (match 'try_40: {
                let ro_new = match Database::open(&p2) {
                    Ok(v) => v,
                    Err(e) => break 'try_40 Err(e),
                };
                Database::close(ro_new);
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => matches!(e, Error::Busy),
            })
        );
        assert!(pl_text_eq(c, "PRAGMA locking_mode=NORMAL", "normal")?);
        assert!(matches!(c.session.pager.main_lock, MainLock::None));
        let ro_new = Database::open(&p2)?;
        let mut ro_new_scope = Scoped::new(ro_new, Database::close);
        let ro_new = &mut *ro_new_scope;
        assert_eq!(pl_int(ro_new, "SELECT x FROM u")?, 9);
        Ok(())
    }
}

#[derive(Debug)]
pub struct PlFsState {
    pub stat_calls: u64,
    pub fail_stat_at: u64,
    pub fail_shm_create: bool,
    pub fail_whole_lock: bool,
    pub fail_range_unlock: bool,
    pub fail_recover_lock: u64,
    pub recover_attempts: u64,
    pub swap_shm: String,
    pub swap_target: String,
    pub dms_link: Option<(String, String)>,
    pub track_reads: bool,
    pub unlocked: bool,
    pub reads_after_unlock: u64,
    pub fail_shm_truncate: bool,
    pub shm_create_race: String,
}

#[test]
fn delete_mode_parked_locking_mode_normal_refreshes_prepare_and_unlocked_check_read_lease_proves_name()
-> TestResult {
    if !rollback_dynamic_supported() {
        return Ok(());
    }
    {
        let tmp = TempDir::with_prefix("bsq-pl-pk")?;
        let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
        let tmp = &mut *tmp_scope;
        let dir = tmp.path();
        let path = format!("{dir}/db");
        let a = Database::open_writer(&path, dir)?;
        let mut a_scope = Scoped::new(a, Database::close);
        let a = &mut *a_scope;
        let _ =
            a.exec("CREATE TABLE t(k INTEGER PRIMARY KEY, v INT); INSERT INTO t VALUES(1, 1);")?;
        let b = Database::open_writer(&path, dir)?;
        let mut b_scope = Scoped::new(b, Database::close);
        let b = &mut *b_scope;
        // Direct check_read_lease does not skip verification while main_lock is .None.
        assert!(matches!(a.session.pager.main_lock, MainLock::None));
        fs::rename(&path, &format!("{dir}/old"))?;
        fs::write(&path, &[])?;
        assert!(matches!(
            check_read_lease(&a.session.pager),
            Err(Error::Busy)
        ));
        fs::remove(&path)?;
        fs::rename(&format!("{dir}/old"), &path)?;
        // Park PRAGMA locking_mode=NORMAL on .Row ("normal"), leaving active_writer != 0 and main_lock .None.
        assert!(pl_text_eq(a, "PRAGMA locking_mode=EXCLUSIVE", "exclusive")?);
        let mut st_norm = a.prepare("PRAGMA locking_mode=NORMAL")?;
        let ok_norm = 'try_42: {
            assert!(
                (match st_norm.step(a) {
                    Ok(v) => v,
                    Err(e) => break 'try_42 Err(e),
                }) == StepResult::Row
            );
            assert!(
                a.active_writer != 0
                    && a.active_readers == 0
                    && matches!(a.session.pager.main_lock, MainLock::None)
            );
            // Peer creates a new table; both prepare() and prepare_owned_next() lock and refresh instead of reading stale catalog.
            let _ = match b.exec("CREATE TABLE t2(x INT); INSERT INTO t2 VALUES(42);") {
                Ok(v) => v,
                Err(e) => break 'try_42 Err(e),
            };
            let mut st2 = match a.prepare("SELECT x FROM t2") {
                Ok(v) => v,
                Err(e) => break 'try_42 Err(e),
            };
            let res_t2 = 'try_43: {
                assert!(matches!(a.session.pager.main_lock, MainLock::None));
                let _ = match b.exec("CREATE TABLE t3(y INT); INSERT INTO t3 VALUES(7);") {
                    Ok(v) => v,
                    Err(e) => break 'try_43 Err(e),
                };
                let mut tail = 0u64;
                let st3_opt =
                    match prepare_owned_next(a, "SELECT y FROM t3;".to_string(), &mut tail) {
                        Ok(v) => v,
                        Err(e) => break 'try_43 Err(e),
                    };
                match st3_opt {
                    None => break 'try_43 Err(Error::Corrupt),
                    Some(mut st3) => {
                        let res_t3 = 'try_44: {
                            assert!(matches!(a.session.pager.main_lock, MainLock::None));
                            // While peer holds an exclusive lock, prepare() refuses Busy instead of reading unlocked.
                            let _ = match b.exec("BEGIN EXCLUSIVE") {
                                Ok(v) => v,
                                Err(e) => break 'try_44 Err(e),
                            };
                            let tried = a.prepare("SELECT x FROM t2");
                            let blocked = match tried {
                                Ok(st_bad) => {
                                    match pl_finish(st_bad, a) {
                                        Ok(v) => v,
                                        Err(e) => break 'try_44 Err(e),
                                    };
                                    false
                                }
                                Err(Error::Busy) => true,
                                Err(e) => break 'try_44 Err(e),
                            };
                            let _ = match b.exec("ROLLBACK") {
                                Ok(v) => v,
                                Err(e) => break 'try_44 Err(e),
                            };
                            assert!(blocked);
                            assert_eq!(
                                match pl_step_int(&mut st2, a) {
                                    Ok(v) => v,
                                    Err(e) => break 'try_44 Err(e),
                                },
                                42
                            );
                            assert_eq!(
                                match pl_step_int(&mut st3, a) {
                                    Ok(v) => v,
                                    Err(e) => break 'try_44 Err(e),
                                },
                                7
                            );
                            Ok(())
                        };
                        match pl_finish(st3, a) {
                            Ok(v) => v,
                            Err(e) => break 'try_43 Err(e),
                        };
                        if let Err(e) = res_t3 {
                            break 'try_43 Err(e);
                        }
                    }
                }
                Ok(())
            };
            match pl_finish(st2, a) {
                Ok(v) => v,
                Err(e) => break 'try_42 Err(e),
            };
            if let Err(e) = res_t2 {
                break 'try_42 Err(e);
            }
            Ok(())
        };
        pl_finish(st_norm, a)?;
        if let Err(e) = ok_norm {
            return Err(e.into());
        }
        assert!(a.active_writer == 0 && matches!(a.session.pager.main_lock, MainLock::None));
        Ok(())
    }
}

#[test]
fn delete_mode_orphan_wal_does_not_downgrade_exclusive_range_and_exclusive_open_holds_lock()
-> TestResult {
    if !rollback_dynamic_supported() {
        return Ok(());
    }
    {
        let tmp = TempDir::with_prefix("bsq-pl-ow")?;
        let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
        let tmp = &mut *tmp_scope;
        let dir = tmp.path();
        let path = format!("{dir}/db");
        let a = Database::open_writer(&path, dir)?;
        let mut a_scope = Scoped::new(a, Database::close);
        let a = &mut *a_scope;
        let _ = a.exec("CREATE TABLE t(x INT); INSERT INTO t VALUES(1);")?;
        let mut b = Database::open_writer(&path, dir)?;
        let bu = b.exec("UPDATE t SET x = 2;");
        Database::close(b);
        if let Err(e) = bu {
            return Err(e.into());
        }
        // Place a non-empty orphan -wal beside a (1,1) main header with no -shm.
        let wal_path = format!("{path}-wal");
        let mut junk: Vec<u8> = Vec::new();
        for _ in 0u64..64 {
            junk.push(0);
        }
        fs::write(&wal_path, &junk)?;
        assert!(matches!(
            refresh_rollback_pager(&mut a.session.pager, true),
            Err(Error::Busy)
        ));
        assert!(matches!(a.session.pager.main_lock, MainLock::None));
        // settle_guard must not call guard_main_alone and downgrade RangeExclusive when main_lock is .Exclusive.
        let w = acquire_in(&path, Access::Exclusive, dir, false)?;
        let mut w_scope = Scoped::new(w, Pager::close);
        let w = &mut *w_scope;
        assert!(matches!(w.main_lock, MainLock::Exclusive));
        let probe_fd = fs::open(&path, OpenHow::Read)?;
        let _probe_fd_guard = Scoped::new(probe_fd, close_quiet);
        let probe_raw = probe_fd.0;
        assert!(!guard_try_slot(
            probe_raw,
            FlockMode::RangeShared {
                start: GUARD_LOCK_START,
                len: GUARD_LOCK_LEN
            }
        )?);
        w.lease.guard = Guard::Watch;
        {
            let h = header(w);
            settle_guard(w, h, 64)
        }?;
        assert!(matches!(w.main_lock, MainLock::Exclusive));
        assert!(!guard_try_slot(
            probe_raw,
            FlockMode::RangeShared {
                start: GUARD_LOCK_START,
                len: GUARD_LOCK_LEN
            }
        )?);
        fs::remove(&wal_path)?;
        Ok(())
    }
}

#[test]
fn delete_mode_poisoned_locking_mode_exclusive_releases_lock_before_close_and_mutating_pragmas_take_exclusive()
-> TestResult {
    if !rollback_dynamic_supported() {
        return Ok(());
    }
    assert!(control_needs_exclusive_start(&Control::Vacuum));
    assert!(control_needs_exclusive_start(&Control::Reindex(None)));
    assert!(control_needs_exclusive_start(&Control::Begin(
        BeginMode::Immediate
    )));
    assert!(control_needs_exclusive_start(&Control::Begin(
        BeginMode::Exclusive
    )));
    assert!(!control_needs_exclusive_start(&Control::Begin(
        BeginMode::Deferred
    )));
    assert!(control_needs_exclusive_start(&Control::Pragma(
        PragmaOp::SetJournalMode(MainMode::Wal)
    )));
    assert!(control_needs_exclusive_start(&Control::Pragma(
        PragmaOp::SetLockingMode(true)
    )));
    assert!(!control_needs_exclusive_start(&Control::Pragma(
        PragmaOp::SetLockingMode(false)
    )));
    assert!(control_needs_exclusive_start(&Control::Pragma(
        PragmaOp::SetUserVersion(1)
    )));
    assert!(control_needs_exclusive_start(&Control::Pragma(
        PragmaOp::SetApplicationId(1)
    )));
    assert!(!control_needs_exclusive_start(&Control::Pragma(
        PragmaOp::UserVersion
    )));
    {
        let tmp = TempDir::with_prefix("bsq-pl-pe")?;
        let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
        let tmp = &mut *tmp_scope;
        let dir = tmp.path();
        let path = format!("{dir}/db");
        let a = Database::open_writer(&path, dir)?;
        let mut a_scope = Scoped::new(a, Database::close);
        let a = &mut *a_scope;
        let _ = a.exec("CREATE TABLE t(x INT); INSERT INTO t VALUES(1);")?;
        let ro = Database::open(&path)?;
        let mut ro_scope = Scoped::new(ro, Database::close);
        let ro = &mut *ro_scope;
        // Poisoning while locking_mode=EXCLUSIVE must drop the OS lock without waiting for close.
        assert!(pl_text_eq(a, "PRAGMA locking_mode=EXCLUSIVE", "exclusive")?);
        assert!(
            matches!(a.session.pager.main_lock, MainLock::Exclusive)
                && a.session.pager.lock_exclusive_mode
        );
        assert!(matches!(ro.query("SELECT x FROM t"), Err(Error::Busy)));
        a.session.pager.phase = Phase::Poisoned;
        release_tx_locks(&mut a.session.pager);
        assert!(
            matches!(a.session.pager.main_lock, MainLock::None)
                && !a.session.pager.lock_exclusive_mode
        );
        assert_eq!(pl_int(ro, "SELECT x FROM t")?, 1);
        let b = Database::open_writer(&path, dir)?;
        let mut b_scope = Scoped::new(b, Database::close);
        let b = &mut *b_scope;
        // Prepared mutating PRAGMA user_version refuses Busy while a peer holds a read tx, then succeeds once idle.
        let _ = ro.exec("BEGIN")?;
        assert_eq!(pl_int(ro, "SELECT x FROM t")?, 1);
        let mut st_uv = b.prepare("PRAGMA user_version = 19")?;
        let r_uv = 'try_45: {
            assert!(matches!(st_uv.step(b), Err(Error::Busy)));
            assert!(matches!(b.session.pager.main_lock, MainLock::None));
            let _ = st_uv.reset(b);
            let _ = match ro.exec("COMMIT") {
                Ok(v) => v,
                Err(e) => break 'try_45 Err(e),
            };
            assert!(
                (match st_uv.step(b) {
                    Ok(v) => v,
                    Err(e) => break 'try_45 Err(e),
                }) == StepResult::Done
            );
            assert!(matches!(b.session.pager.main_lock, MainLock::None));
            Ok(())
        };
        pl_finish(st_uv, b)?;
        if let Err(e) = r_uv {
            return Err(e.into());
        }
        let mut st_get = b.prepare("PRAGMA user_version")?;
        let r_get = pl_step_int(&mut st_get, b);
        pl_finish(st_get, b)?;
        let uv = match r_get {
            Ok(v) => v,
            Err(e) => return Err(e.into()),
        };
        assert_eq!(uv, 19);
        Ok(())
    }
}

#[test]
fn orphan_wal_or_shm_rejected_on_shared_rollback_refresh_without_poisoning() -> TestResult {
    if !rollback_dynamic_supported() {
        return Ok(());
    }
    {
        let tmp = TempDir::with_prefix("bsq-pl-owr")?;
        let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
        let tmp = &mut *tmp_scope;
        let dir = tmp.path();
        let db_path = format!("{dir}/db");
        let wal_path = format!("{db_path}-wal");
        let shm_path = format!("{db_path}-shm");
        let a = Database::open_writer(&db_path, dir)?;
        let mut a_scope = Scoped::new(a, Database::close);
        let a = &mut *a_scope;
        let _ = a.exec("CREATE TABLE t(x INT); INSERT INTO t VALUES(11);")?;
        let ro = Database::open(&db_path)?;
        let mut ro_scope = Scoped::new(ro, Database::close);
        let ro = &mut *ro_scope;
        assert_eq!(pl_int(ro, "SELECT x FROM t")?, 11);
        // Place a non-empty -wal beside an unchanged (1,1) header.
        let mut junk: Vec<u8> = Vec::new();
        for _ in 0u64..64 {
            junk.push(1);
        }
        fs::write(&wal_path, &junk)?;
        assert!(matches!(
            refresh_rollback_pager(&mut a.session.pager, false),
            Err(Error::Busy)
        ));
        assert!(matches!(ro.query("SELECT x FROM t"), Err(Error::Busy)));
        assert!(
            !matches!(a.session.pager.phase, Phase::Poisoned)
                && !matches!(ro.session.pager.phase, Phase::Poisoned)
        );
        assert!(
            matches!(a.session.pager.main_lock, MainLock::None)
                && matches!(ro.session.pager.main_lock, MainLock::None)
        );
        fs::remove(&wal_path)?;
        // Place an orphan -shm beside an unchanged (1,1) header.
        fs::write(&shm_path, &junk)?;
        assert!(matches!(
            refresh_rollback_pager(&mut a.session.pager, false),
            Err(Error::Busy)
        ));
        assert!(matches!(ro.query("SELECT x FROM t"), Err(Error::Busy)));
        assert!(
            !matches!(a.session.pager.phase, Phase::Poisoned)
                && !matches!(ro.session.pager.phase, Phase::Poisoned)
        );
        fs::remove(&shm_path)?;
        // Once removed, shared reads succeed again.
        assert_eq!(pl_int(a, "SELECT x FROM t")?, 11);
        assert_eq!(pl_int(ro, "SELECT x FROM t")?, 11);
        Ok(())
    }
}

#[test]
fn idle_watch_writer_follows_peer_journal_retirement_and_empty_main_wal_switch() -> TestResult {
    if !rollback_dynamic_supported() {
        return Ok(());
    }
    {
        let tmp = TempDir::with_prefix("bsq-pl-iw")?;
        let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
        let tmp = &mut *tmp_scope;
        let dir = tmp.path();
        // 1. Writer opened on an existing zero-length main stays .Watch and follows WAL switch.
        let db_empty = format!("{dir}/empty.db");
        fs::write(&db_empty, &[])?;
        let w_one = Database::open_writer(&db_empty, dir)?;
        let mut w_one_scope = Scoped::new(w_one, Database::close);
        let w_one = &mut *w_one_scope;
        assert!(
            matches!(w_one.session.pager.lease.guard, Guard::Watch)
                && matches!(w_one.session.pager.main_lock, MainLock::None)
        );
        let peer = Database::open_writer(&db_empty, dir)?;
        let mut peer_scope = Scoped::new(peer, Database::close);
        let peer = &mut *peer_scope;
        let _ =
            peer.exec("PRAGMA journal_mode=WAL; CREATE TABLE k(v INT); INSERT INTO k VALUES(55);")?;
        assert_eq!(pl_int(w_one, "SELECT v FROM k")?, 55);
        assert!(matches!(w_one.session.pager.lease.guard, Guard::Live(_)));
        assert!(!w_one.shm.is_empty());
        // 2. Direct stream adopts peer WAL and populates the shared index map too.
        let db_str = format!("{dir}/stream.db");
        let s_one = Database::open_writer(&db_str, dir)?;
        let mut s_one_scope = Scoped::new(s_one, Database::close);
        let s_one = &mut *s_one_scope;
        let _ = s_one.exec("CREATE TABLE q(v INT); INSERT INTO q VALUES(3);")?;
        let s_two = Database::open_writer(&db_str, dir)?;
        let mut s_two_scope = Scoped::new(s_two, Database::close);
        let s_two = &mut *s_two_scope;
        let _ = s_two.exec("PRAGMA journal_mode=WAL; INSERT INTO q VALUES(4);")?;
        let sink = fs::open(&format!("{dir}/out.tsv"), OpenHow::CreateNew)?;
        let _sink_guard = Scoped::new(sink, close_quiet);
        let out = s_one.write_tsv("SELECT sum(v) FROM q", false, sink.0)?;
        assert_eq!(out.rows, 1);
        assert!(!s_one.shm.is_empty());
    }
    // 3. Idle .Watch writer after loading a hot journal follows peer retirement via check_lease.
    {
        let _fs = MemRoot::new();
        let original = numbered_pages(12)?;
        lp_seed("/db", &original)?;
        let w = acquire("/db", Access::Exclusive, "/")?;
        let mut w_scope = Scoped::new(w, Pager::close);
        let w = &mut *w_scope;
        enable_rollback_dynamic(w);
        w.main_lock = MainLock::None;
        w.read_lock_held = false;
        let mut jw = lp_open("/db", "/", 4)?;
        let touch: Vec<u32> = vec![2, 11];
        let batch = uj_seal_pages(&mut jw, &touch)?;
        let armed = arm_undo(&mut jw, &batch, SyncPolicy::Default);
        abort_sealed(&mut jw, batch);
        Pager::close(jw);
        assert!(matches!(armed, Ok(_)));
        uj_damage("/db", 12 * 512 - 1)?;
        assert!(refresh_rollback_pager(w, false)?);
        assert!(matches!(w.snap.base, Base::Recovered(_)) && matches!(w.lease.guard, Guard::Watch));
        release_tx_locks(w);
        assert!(matches!(w.main_lock, MainLock::None));
        // Peer recovers and deletes the hot journal while w is idle.
        let mut rec = acquire("/db", Access::Exclusive, "/")?;
        restore_hot(&mut rec)?;
        Pager::close(rec);
        assert!(!fs::exists("/db-journal")?);
        // check_lease and check_read_lease must defer obsolete sidecar check for idle .Watch.
        check_lease(w)?;
        check_read_lease(w)?;
        assert!(refresh_rollback_pager(w, false)?);
        assert!(matches!(w.snap.base, Base::Main) && matches!(w.lease.guard, Guard::Private));
        release_tx_locks(w);
        Ok(())
    }
}

#[test]
fn parked_locking_mode_normal_refreshes_prepare_across_delete_to_wal_transition() -> TestResult {
    if !rollback_dynamic_supported() {
        return Ok(());
    }
    {
        let tmp = TempDir::with_prefix("bsq-pl-pw")?;
        let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
        let tmp = &mut *tmp_scope;
        let dir = tmp.path();
        let db_path = format!("{dir}/db");
        let a = Database::open_writer(&db_path, dir)?;
        let mut a_scope = Scoped::new(a, Database::close);
        let a = &mut *a_scope;
        let _ = a.exec("CREATE TABLE t_a(x INT); INSERT INTO t_a VALUES(1);")?;
        let b = Database::open_writer(&db_path, dir)?;
        let mut b_scope = Scoped::new(b, Database::close);
        let b = &mut *b_scope;
        assert!(pl_text_eq(a, "PRAGMA locking_mode=EXCLUSIVE", "exclusive")?);
        let mut st_norm = a.prepare("PRAGMA locking_mode=NORMAL")?;
        let run = 'try_46: {
            assert!(
                (match st_norm.step(a) {
                    Ok(v) => v,
                    Err(e) => break 'try_46 Err(e),
                }) == StepResult::Row
            );
            assert!(
                a.active_writer != 0
                    && a.active_readers == 0
                    && matches!(a.session.pager.main_lock, MainLock::None)
            );
            // Peer switches to WAL; first prepare adopts WAL and releases its temporary read mark.
            let _ = match b.exec("PRAGMA journal_mode=WAL; INSERT INTO t_a VALUES(2);") {
                Ok(v) => v,
                Err(e) => break 'try_46 Err(e),
            };
            let st_first = match a.prepare("SELECT count(*) FROM t_a") {
                Ok(v) => v,
                Err(e) => break 'try_46 Err(e),
            };
            match pl_finish(st_first, a) {
                Ok(v) => v,
                Err(e) => break 'try_46 Err(e),
            };
            assert!(
                matches!(a.session.pager.lease.guard, Guard::Live(_))
                    && !a.session.pager.read_lock_held
            );
            // Peer creates new tables while no read mark is held; both prepare() and
            // prepare_owned_next() must refresh under a temporary WAL read mark and release it.
            let _ = match b.exec("CREATE TABLE t_b(y INT); INSERT INTO t_b VALUES(88);") {
                Ok(v) => v,
                Err(e) => break 'try_46 Err(e),
            };
            let mut st_second = match a.prepare("SELECT y FROM t_b") {
                Ok(v) => v,
                Err(e) => break 'try_46 Err(e),
            };
            let res_second = 'try_47: {
                assert!(!a.session.pager.read_lock_held);
                let _ = match b.exec("CREATE TABLE t_c(z INT); INSERT INTO t_c VALUES(99);") {
                    Ok(v) => v,
                    Err(e) => break 'try_47 Err(e),
                };
                let mut tail = 0u64;
                let st_third_opt =
                    match prepare_owned_next(a, "SELECT z FROM t_c;".to_string(), &mut tail) {
                        Ok(v) => v,
                        Err(e) => break 'try_47 Err(e),
                    };
                match st_third_opt {
                    None => break 'try_47 Err(Error::Corrupt),
                    Some(mut st_third) => {
                        let res_third = 'try_48: {
                            assert!(!a.session.pager.read_lock_held);
                            assert_eq!(
                                match pl_step_int(&mut st_second, a) {
                                    Ok(v) => v,
                                    Err(e) => break 'try_48 Err(e),
                                },
                                88
                            );
                            assert!(a.session.pager.read_lock_held);
                            assert_eq!(
                                match pl_step_int(&mut st_third, a) {
                                    Ok(v) => v,
                                    Err(e) => break 'try_48 Err(e),
                                },
                                99
                            );
                            Ok(())
                        };
                        match pl_finish(st_third, a) {
                            Ok(v) => v,
                            Err(e) => break 'try_47 Err(e),
                        };
                        if let Err(e) = res_third {
                            break 'try_47 Err(e);
                        }
                    }
                }
                Ok(())
            };
            match pl_finish(st_second, a) {
                Ok(v) => v,
                Err(e) => break 'try_46 Err(e),
            };
            if let Err(e) = res_second {
                break 'try_46 Err(e);
            }
            Ok(())
        };
        pl_finish(st_norm, a)?;
        if let Err(e) = run {
            return Err(e.into());
        }
        assert!(a.active_writer == 0 && !a.session.pager.read_lock_held);
        Ok(())
    }
}

#[test]
fn first_owner_sole_main_check_stays_enforced_across_retries_after_empty_shm_creation() -> TestResult
{
    if !rollback_dynamic_supported() {
        return Ok(());
    }
    {
        let tmp = TempDir::with_prefix("bsq-pl-so")?;
        let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
        let tmp = &mut *tmp_scope;
        let dir = tmp.path();
        let db_path = format!("{dir}/db");
        let shm_path = format!("{db_path}-shm");
        let a = Database::open_writer(&db_path, dir)?;
        let mut a_scope = Scoped::new(a, Database::close);
        let a = &mut *a_scope;
        let _ = a.exec("CREATE TABLE t(x INT); INSERT INTO t VALUES(1);")?;
        let mut b = Database::open_writer(&db_path, dir)?;
        let br = b.exec("PRAGMA journal_mode=WAL; INSERT INTO t VALUES(2);");
        Database::close(b);
        if let Err(e) = br {
            return Err(e.into());
        }
        let _ = fs::remove(&shm_path);
        assert!(!fs::exists(&shm_path)?);
        // Simulate a peer retaining a renamed index by holding a shared main range lock.
        {
            let peer = fs::open(&db_path, OpenHow::Read)?;
            let _peer_guard = Scoped::new(peer, close_quiet);
            assert!(guard_try_slot(
                peer.0,
                FlockMode::RangeShared {
                    start: GUARD_LOCK_START,
                    len: GUARD_LOCK_LEN
                }
            )?);
            a.set_busy_timeout(Duration { ns: 20 * 1_000_000 });
            let first = refresh_rollback_pager(&mut a.session.pager, false);
            assert!(matches!(first, Err(Error::Busy)));
            assert!(!matches!(a.session.pager.phase, Phase::Poisoned));
            assert!(matches!(a.session.pager.files.shm, None));
            assert!(matches!(a.session.pager.main_lock, MainLock::None));
            assert!(fs::exists(&shm_path)?);
            assert_eq!(fs::stat(&shm_path)?.len, 0);
            // A subsequent refresh after the deadline must still refuse recovery while peer holds main.
            a.set_busy_timeout(Duration { ns: 0 * 1_000_000 });
            let second = refresh_rollback_pager(&mut a.session.pager, false);
            assert!(matches!(second, Err(Error::Busy)));
            assert!(!matches!(a.session.pager.phase, Phase::Poisoned));
            assert!(matches!(a.session.pager.files.shm, None));
            assert_eq!(fs::stat(&shm_path)?.len, 0);
            // A fresh opener must also refuse to recover the uninitialized empty index while peer holds main.
            let fresh = Database::open_writer(&db_path, dir);
            let blocked = match fresh {
                Ok(bad) => {
                    Database::close(bad);
                    false
                }
                Err(Error::Busy) => true,
                Err(e) => return Err(e.into()),
            };
            assert!(blocked);
            assert_eq!(fs::stat(&shm_path)?.len, 0);
        }
        // Once the peer releases main, recovery succeeds and clears the pending check.
        assert_eq!(pl_int(a, "SELECT count(*) FROM t")?, 2);
        assert!(matches!(a.session.pager.lease.guard, Guard::Live(_)));
        assert!(matches!(a.session.pager.shm_needs_sole_owner, None));
        Ok(())
    }
}

#[test]
fn directly_opened_wal_refreshes_prepare_while_wal_checkpoint_is_parked() -> TestResult {
    if !rollback_dynamic_supported() {
        return Ok(());
    }
    {
        let tmp = TempDir::with_prefix("bsq-pl-wc")?;
        let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
        let tmp = &mut *tmp_scope;
        let dir = tmp.path();
        let db_path = format!("{dir}/db");
        let mut init = Database::open_writer(&db_path, dir)?;
        let ir =
            init.exec("PRAGMA journal_mode=WAL; CREATE TABLE t1(x INT); INSERT INTO t1 VALUES(1);");
        Database::close(init);
        if let Err(e) = ir {
            return Err(e.into());
        }
        let a = Database::open_writer(&db_path, dir)?;
        let mut a_scope = Scoped::new(a, Database::close);
        let a = &mut *a_scope;
        let b = Database::open_writer(&db_path, dir)?;
        let mut b_scope = Scoped::new(b, Database::close);
        let b = &mut *b_scope;
        assert!(pl_text_eq(a, "PRAGMA locking_mode=NORMAL", "normal")?);
        assert!(
            matches!(a.session.pager.lease.guard, Guard::Live(_))
                && matches!(a.session.pager.main_lock, MainLock::Shared)
                && !a.session.pager.read_lock_held
        );
        let mut st_ckpt = a.prepare("PRAGMA wal_checkpoint(PASSIVE)")?;
        let run = 'try_49: {
            assert!(
                (match st_ckpt.step(a) {
                    Ok(v) => v,
                    Err(e) => break 'try_49 Err(e),
                }) == StepResult::Row
            );
            assert!(a.active_writer != 0 && a.active_readers == 0);
            assert!(
                matches!(a.session.pager.main_lock, MainLock::Shared)
                    && !a.session.pager.read_lock_held
                    && !a.session.pager.tx_write_lock
            );
            let _ = match b.exec("CREATE TABLE t2(x INT); INSERT INTO t2 VALUES(42);") {
                Ok(v) => v,
                Err(e) => break 'try_49 Err(e),
            };
            let mut st_one = match prepare_owned_with(a, "SELECT * FROM t2".to_string(), false) {
                Ok(v) => v,
                Err(e) => break 'try_49 Err(e),
            };
            let res_one = 'try_50: {
                assert!(!a.session.pager.read_lock_held);
                let mut tail = 0u64;
                match match prepare_owned_next_in(
                    a,
                    "SELECT * FROM t2;".to_string(),
                    &mut tail,
                    PrepareMode::Normal,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_50 Err(e),
                } {
                    None => break 'try_50 Err(Error::Corrupt),
                    Some(mut st_two) => {
                        let res_two = 'try_51: {
                            assert!(!a.session.pager.read_lock_held);
                            let _ = match b
                                .exec("CREATE TABLE t3(x INT); INSERT INTO t3 VALUES(43);")
                            {
                                Ok(v) => v,
                                Err(e) => break 'try_51 Err(e),
                            };
                            let mut tail2 = 0u64;
                            match match prepare_owned_next_in(
                                a,
                                "SELECT * FROM t3;".to_string(),
                                &mut tail2,
                                PrepareMode::Normal,
                            ) {
                                Ok(v) => v,
                                Err(e) => break 'try_51 Err(e),
                            } {
                                None => break 'try_51 Err(Error::Corrupt),
                                Some(mut st_three) => {
                                    let res_three = 'try_52: {
                                        assert!(!a.session.pager.read_lock_held);
                                        assert_eq!(
                                            match pl_step_int(&mut st_one, a) {
                                                Ok(v) => v,
                                                Err(e) => break 'try_52 Err(e),
                                            },
                                            42
                                        );
                                        assert!(a.session.pager.read_lock_held);
                                        assert_eq!(
                                            match pl_step_int(&mut st_two, a) {
                                                Ok(v) => v,
                                                Err(e) => break 'try_52 Err(e),
                                            },
                                            42
                                        );
                                        assert_eq!(
                                            match pl_step_int(&mut st_three, a) {
                                                Ok(v) => v,
                                                Err(e) => break 'try_52 Err(e),
                                            },
                                            43
                                        );
                                        Ok(())
                                    };
                                    match pl_finish(st_three, a) {
                                        Ok(v) => v,
                                        Err(e) => break 'try_51 Err(e),
                                    };
                                    if let Err(e) = res_three {
                                        break 'try_51 Err(e);
                                    }
                                }
                            }
                            Ok(())
                        };
                        match pl_finish(st_two, a) {
                            Ok(v) => v,
                            Err(e) => break 'try_50 Err(e),
                        };
                        if let Err(e) = res_two {
                            break 'try_50 Err(e);
                        }
                    }
                }
                Ok(())
            };
            match pl_finish(st_one, a) {
                Ok(v) => v,
                Err(e) => break 'try_49 Err(e),
            };
            if let Err(e) = res_one {
                break 'try_49 Err(e);
            }
            Ok(())
        };
        pl_finish(st_ckpt, a)?;
        if let Err(e) = run {
            return Err(e.into());
        }
        assert!(a.active_writer == 0 && !a.session.pager.read_lock_held);
        Ok(())
    }
}

#[test]
fn write_table_reports_without_option_offset_without_subtracting_across_comments() -> TestResult {
    assert!(matches!(
        write_table("CREATE TABLE t(a) WITHOUT /* c */ ROWID"),
        Err(Error::Sql(18))
    ));
    assert!(matches!(
        write_table("CREATE TABLE t(a) STRICT, WITHOUT   /* c */ ROWID"),
        Err(Error::Sql(26))
    ));
    assert!(matches!(
        write_table("CREATE TABLE t(a) WITHOUT ROWID, STRICT"),
        Err(Error::Sql(18))
    ));
    assert!(matches!(
        write_table("CREATE TABLE t(a PRIMARY KEY) WITHOUT /* c */ BOGUS"),
        Err(Error::Sql(46))
    ));
    assert!(matches!(
        write_table("CREATE TABLE t(a) WITHOUT"),
        Err(Error::Sql(25))
    ));
    Ok(())
}
