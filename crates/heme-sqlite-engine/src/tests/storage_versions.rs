use super::*;

// Spine witnesses for private versions. Bodies spill to a real
// unlinked scratch file, so these run on SystemFs in a temporary directory.
pub fn vt_pager(path: &str, dir: &str, frames: u64) -> Result<Pager, Error> {
    let mut p = opening_pager(path, Access::Exclusive, dir)?;
    let mut p = Scoped::new(p, Pager::close);
    p.files.main = Some(test_slot(path)?);
    p.files.main_rw = true;
    p.lease.guard = Guard::Private;
    p.main_lock = MainLock::Exclusive;
    finish_open(&mut p)?;
    limit_frames(&mut p, frames)?;
    p.proof = Proof::Closed(p.lease.id, p.snap.id);
    Ok(p.release())
}

pub fn vt_put(p: &mut Pager, n: u32, at: u32, bytes: &[u8]) -> Result<(), Error> {
    let permit = permit_page(p, pg(n), WriteCause::Existing)?;
    let w = writable(p, permit)?;
    patch_page(p, w, Patch::Replace(at, bytes))
}

pub fn vt_has(p: &mut Pager, n: u32, at: VisibilityAt, want: &[u8]) -> Result<bool, Error> {
    let t = fetch(p, pg(n), at, ReadHint::Seek)?;
    Ok(&page_view(p, t)?[8..8 + want.len()] == want)
}

pub fn vt_head(p: &mut Pager, n: u32) -> Result<VersionId, Error> {
    let Some(v) = head_of(p, pg(n))? else {
        return Err(Error::Corrupt);
    };
    Ok(v)
}

pub fn vt_spilled(p: &mut Pager, v: VersionId) -> Result<Option<BodyId>, Error> {
    match get_version(&mut p.work, v)?.body {
        Body::Spilled(b) => Ok(Some(b)),
        Body::Resident(_) => Ok(None),
    }
}

/// Fill all four frames with clean, nonadjacent committed pages.
pub fn vt_flush(p: &mut Pager) -> Result<(), Error> {
    for &n in [14u32, 17, 20, 23, 26].iter() {
        let _ = fetch(p, pg(n), VisibilityAt::Committed, ReadHint::Seek)?;
    }
    Ok(())
}

/// Consume a seal that must be empty; a real batch is aborted and reported.
pub fn vt_noop(p: &mut Pager) -> Result<bool, Error> {
    match seal(p)? {
        Some(batch) => {
            abort_sealed(p, batch);
            Ok(false)
        }
        None => Ok(true),
    }
}

pub fn vt_untouched(path: &str, original: &[u8]) -> Result<bool, Error> {
    let now = fs::read(path).map_err(|_| Error::Io)?;
    let journal = fs::exists(&Str::from(format!("{path}-journal"))).map_err(|_| Error::Io)?;
    let wal = fs::exists(&Str::from(format!("{path}-wal"))).map_err(|_| Error::Io)?;
    Ok(&now == original && !journal && !wal)
}

#[test]
fn versions_cold_records_round_trip_prior_next_spilled_bodies_and_free_spares_slot_0_is_never_a_version()
-> TestResult {
    let tmp = TempDir::with_prefix("w1b-cold")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let w = workspace_new(ScratchPolicy::Directory(tmp.path().to_text()));
    let mut w_scope = Scoped::new(w, close_workspace);
    let w = &mut *w_scope;
    w.limits = WorkLimits {
        flat_keys: 8,
        hot_versions: 2,
        claim_blocks: 4,
        meta_tiles: 4,
    };
    let mut store = VersionStore {
        tail: None,
        used: 0,
        recycled: None,
    };
    let mut ids: Vec<VersionId> = Vec::new();
    for i in 0u64..700 {
        let n = VersionNode {
            page: pg((i + 2) as u32),
            owner: LevelId {
                raw: (i % 7) as u32,
            },
            prior: if i == 0 {
                None
            } else {
                Some(ids[(i - 1) as usize])
            },
            next: None,
            body: Body::Resident(None),
            proven_changed: false,
        };
        ids.push(add_version(w, &mut store, n)?);
    }
    assert!(ids[0].raw == 1 && ids[1].raw == 2 && ids[2].raw == 4 && w.nodes.len() == 2);
    assert!(ids[128].raw == 130 && ids[129].raw == 132);
    let mut deep = get_version(w, ids[200])?;
    assert!(deep.page == pg(202) && deep.owner.raw == 4 && deep.prior == Some(ids[199]));
    deep.body = Body::Spilled(BodyId {
        raw: 0x7fff_ffff_ffff_fffe,
    });
    deep.next = Some(ids[3]);
    put_version(w, ids[200], deep)?;
    let again = get_version(w, ids[200])?;
    assert!(again.next == Some(ids[3]) && matches!(again.body, Body::Spilled(_)));
    recycle_version(w, &mut store, ids[200])?;
    assert!(store.recycled == Some(ids[200]));
    assert!(
        (match 'try_1: {
            let _ = match get_version(w, ids[200]) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Corrupt),
        })
    );
    let reborn = add_version(
        w,
        &mut store,
        VersionNode {
            page: pg(9),
            owner: LevelId { raw: 0 },
            prior: None,
            next: None,
            body: Body::Resident(None),
            proven_changed: false,
        },
    )?;
    assert!(reborn == ids[200] && matches!(store.recycled, None));
    let Body::Resident(spare) = get_version(w, reborn)?.body else {
        return Err(Error::Corrupt.into());
    };
    assert!(
        spare
            == (Some(BodyId {
                raw: 0x7fff_ffff_ffff_fffe
            }))
    );
    assert!(
        (match 'try_2: {
            let _ = match get_version(w, VersionId { raw: 3 }) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Corrupt),
        })
    );
    assert!(w.io.tile_writes > 0 && w.io.tile_reads > 0);
    vs_drop_tiles(w, &mut store)?;
    assert!(matches!(store.tail, None));
    Ok(())
}

#[test]
fn versions_hot_fork_reuse_and_rollback_leave_the_committed_snapshot_and_every_durable_name_untouched()
-> TestResult {
    let tmp = TempDir::with_prefix("w1b-fork")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let original = numbered_pages(30)?;
    fs::write(&Str::from(format!("{dir}/db")), &original)?;
    let p = vt_pager(&Str::from(format!("{dir}/db")), dir, 4)?;
    let mut p_scope = Scoped::new(p, Pager::close);
    let p = &mut *p_scope;
    begin(p, Transaction::Explicit)?;
    assert!(matches!(p.phase, Phase::Editing) && current_head(p) == p.snap.head);
    vt_put(p, 3, 8, b"AAAA")?;
    vt_put(p, 3, 12, b"BBBB")?;
    assert!(p.work.nodes.len() == 1 && p.edits.heads.count == 1);
    assert!(
        vt_has(p, 3, VisibilityAt::Current, b"AAAABBBB")?
            && vt_has(p, 3, VisibilityAt::Committed, b"\x00\x00\x00\x00")?
    );
    assert!(
        matches!(
            resolve(p, pg(3), VisibilityAt::Current)?,
            PageSource::Private(_)
        ) && matches!(
            resolve(p, pg(3), VisibilityAt::Committed)?,
            PageSource::Main
        )
    );
    abort(p)?;
    assert!(
        matches!(p.phase, Phase::Snapshot)
            && matches!(p.edits.live, None)
            && p.edits.heads.count == 0
    );
    assert!(p.work.nodes.is_empty() && p.work.body_high == 0 && p.edits.levels.is_empty());
    assert!(vt_has(p, 3, VisibilityAt::Current, b"\x00\x00\x00\x00")?);
    assert!(vt_untouched(&Str::from(format!("{dir}/db")), &original)?);
    Ok(())
}

#[test]
fn versions_spill_keeps_the_sole_private_body_in_the_private_file_and_faults_it_back_verified()
-> TestResult {
    let tmp = TempDir::with_prefix("w1b-spill")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let original = numbered_pages(30)?;
    fs::write(&Str::from(format!("{dir}/db")), &original)?;
    let p = vt_pager(&Str::from(format!("{dir}/db")), dir, 4)?;
    let mut p_scope = Scoped::new(p, Pager::close);
    let p = &mut *p_scope;
    begin(p, Transaction::Explicit)?;
    for n in 2u64..10 {
        let mut mark = vec![0; 4];
        store_u32_le(&mut mark, 0, ((n * 1111) as u32).swap_bytes());
        vt_put(p, n as u32, 8, &mark)?;
    }
    assert!(p.work.io.body_writes >= 4 && p.pool.frames.len() == 4);
    assert!(
        (if let Some(f) = p.work.bodies
            && let Some(m) = p.files.main
            && f.id != m.id
        {
            true
        } else {
            false
        })
    );
    for &n in [9u64, 2, 5, 3, 8].iter() {
        let t = fetch(p, pg(n as u32), VisibilityAt::Current, ReadHint::Seek)?;
        assert!(
            be32(page_view(p, t)?, 8)? == (n * 1111) as u32
                && be32(page_view(p, t)?, 0)? == n as u32
        );
    }
    assert!(p.work.io.body_reads >= 4);
    assert!(vt_untouched(&Str::from(format!("{dir}/db")), &original)?);
    abort(p)?;
    assert!(vt_untouched(&Str::from(format!("{dir}/db")), &original)?);
    Ok(())
}

pub fn vt_restart(p: &mut Pager) -> Result<(), Error> {
    abort(p)?;
    begin(p, Transaction::Explicit)
}

#[test]
fn p03_stale_read_tickets_write_tickets_and_permits_never_revive_after_rollback_to_release_or_a_no_op_seal()
-> TestResult {
    let tmp = TempDir::with_prefix("w1b-stale")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    fs::write(&Str::from(format!("{dir}/db")), &numbered_pages(30)?)?;
    let p = vt_pager(&Str::from(format!("{dir}/db")), dir, 8)?;
    let mut p_scope = Scoped::new(p, Pager::close);
    let p = &mut *p_scope;
    begin(p, Transaction::Explicit)?;
    let a = push_mark(p, LevelName::Named(Str::lit("a")))?;
    vt_put(p, 2, 8, b"1111")?;
    let old = fetch(p, pg(2), VisibilityAt::Current, ReadHint::Seek)?;
    let v = vt_head(p, 2)?;
    rollback_to(p, a)?;
    assert!(stale_ticket(p, old) && matches!(head_of(p, pg(2))?, None));
    vt_put(p, 2, 8, b"2222")?;
    let fresh = fetch(p, pg(2), VisibilityAt::Current, ReadHint::Seek)?;
    assert!(vt_head(p, 2)? == v && fresh.tag == old.tag && stale_ticket(p, old));
    let permit = permit_page(p, pg(4), WriteCause::Existing)?;
    let bumped = vt_put(p, 5, 8, b"5555");
    let refused = match 'try_3: {
        let w = match writable(p, permit) {
            Ok(v) => v,
            Err(e) => break 'try_3 Err(e),
        };
        abort_write(p, w);
        Ok(false)
    } {
        Ok(v) => v,
        Err(e) => matches!(e, Error::Corrupt),
    };
    assert!(matches!(bumped, Ok(_)) && refused && matches!(p.phase, Phase::Editing));
    let b = push_mark(p, LevelName::Named(Str::lit("b")))?;
    vt_put(p, 2, 8, b"3333")?;
    let child = fetch(p, pg(2), VisibilityAt::Current, ReadHint::Seek)?;
    assert!(matches!(release_to(p, b)?, ReleaseAction::Continue));
    assert!(stale_ticket(p, child) && vt_has(p, 2, VisibilityAt::Current, b"3333")?);
    abort(p)?;
    assert!(stale_ticket(p, fresh));
    begin(p, Transaction::Auto)?;
    assert!(vt_noop(p)?);
    assert!(matches!(p.phase, Phase::Snapshot) && p.edits.levels.is_empty());
    begin(p, Transaction::Explicit)?;
    let held = {
        let permit = permit_page(p, pg(6), WriteCause::Existing)?;
        writable(p, permit)
    }?;
    let ready = vt_restart(p);
    let refused = match 'try_4: {
        match patch_page(p, held, Patch::Replace(8, b"9999")) {
            Ok(v) => v,
            Err(e) => break 'try_4 Err(e),
        };
        Ok(false)
    } {
        Ok(v) => v,
        Err(e) => matches!(e, Error::Corrupt),
    };
    assert!(matches!(ready, Ok(_)) && refused && matches!(p.phase, Phase::Poisoned));
    assert!(
        (match 'try_5: {
            let _ = match fetch(p, pg(6), VisibilityAt::Current, ReadHint::Seek) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Io),
        })
    );
    Ok(())
}

#[test]
fn p03_release_moves_a_spilled_child_into_its_spilled_parent_with_zero_body_i_o_and_the_same_locator()
-> TestResult {
    let tmp = TempDir::with_prefix("w1b-release")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let original = numbered_pages(30)?;
    for &hot in [8u32, 1].iter() {
        fs::write(&Str::from(format!("{dir}/db")), &numbered_pages(30)?)?;
        let p = vt_pager(&Str::from(format!("{dir}/db")), dir, 4)?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        p.work.limits = WorkLimits {
            flat_keys: 8,
            hot_versions: hot,
            claim_blocks: 4,
            meta_tiles: 4,
        };
        begin(p, Transaction::Explicit)?;
        vt_put(p, 2, 8, b"2222")?;
        let v1 = vt_head(p, 2)?;
        vt_flush(p)?;
        let Some(b1) = vt_spilled(p, v1)? else {
            return Err(Error::Corrupt.into());
        };
        let mark = push_mark(p, LevelName::Named(Str::lit("b")))?;
        vt_put(p, 2, 8, b"5555")?;
        let v2 = vt_head(p, 2)?;
        assert!(v2 != v1 && (hot == 8 || v2.raw > 1));
        vt_flush(p)?;
        let Some(big) = vt_spilled(p, v2)? else {
            return Err(Error::Corrupt.into());
        };
        assert!(vt_spilled(p, v1)? == Some(b1) && big != b1);
        let before = p.work.io;
        let bytes = p.bytes_read;
        assert!(matches!(release_to(p, mark)?, ReleaseAction::Continue));
        assert!(
            p.work.io.body_reads == before.body_reads
                && p.work.io.body_writes == before.body_writes
        );
        assert_eq!(p.bytes_read, bytes);
        if hot == 8 {
            assert!(p.work.io == before);
        }
        assert!(vt_head(p, 2)? == v1 && vt_spilled(p, v1)? == Some(big));
        let parent = get_version(&mut p.work, v1)?;
        assert!(matches!(parent.prior, None) && parent.owner.raw == 0 && p.edits.levels.len() == 1);
        assert!(p.edits.store.recycled == Some(v2));
        let Version::Free(_, spare) = vs_read(&mut p.work, v2)? else {
            return Err(Error::Corrupt.into());
        };
        assert!(spare == Some(b1));
        assert!(vt_has(p, 2, VisibilityAt::Current, b"5555")?);
        assert_eq!(p.work.io.body_reads, before.body_reads + 1);
        abort(p)?;
        assert!(vt_has(p, 2, VisibilityAt::Current, b"\x00\x00\x00\x00")?);
        assert!(vt_untouched(&Str::from(format!("{dir}/db")), &original)?);
    }
    Ok(())
}

#[test]
fn p03_a_damaged_private_body_envelope_fails_io_and_is_never_replaced_by_an_older_or_committed_page()
-> TestResult {
    let tmp = TempDir::with_prefix("w1b-damage")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    fs::write(&Str::from(format!("{dir}/db")), &numbered_pages(30)?)?;
    let p = vt_pager(&Str::from(format!("{dir}/db")), dir, 4)?;
    let mut p_scope = Scoped::new(p, Pager::close);
    let p = &mut *p_scope;
    begin(p, Transaction::Explicit)?;
    vt_put(p, 2, 8, b"2222")?;
    vt_flush(p)?;
    let v = vt_head(p, 2)?;
    let Some(body) = vt_spilled(p, v)? else {
        return Err(Error::Corrupt.into());
    };
    let file = ws_need(&p.work, ScratchRole::Bodies)?;
    ws_write(file, (body.raw - 1) * (32 + 512) + 16, b"\x03\x00\x00\x00")?;
    assert!(
        (match 'try_6: {
            let _ = match fetch(p, pg(2), VisibilityAt::Current, ReadHint::Seek) {
                Ok(v) => v,
                Err(e) => break 'try_6 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Io),
        })
    );
    assert!(matches!(p.phase, Phase::Poisoned));
    Ok(())
}

#[test]
fn p04_nested_rollback_to_restores_live_by_value_extent_and_pages_release_retargets_the_outer_mark()
-> TestResult {
    let tmp = TempDir::with_prefix("w1b-nested")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let original = numbered_pages(12)?;
    fs::write(&Str::from(format!("{dir}/db")), &original)?;
    let p = vt_pager(&Str::from(format!("{dir}/db")), dir, 4)?;
    let mut p_scope = Scoped::new(p, Pager::close);
    let p = &mut *p_scope;
    let committed = p.snap.head;
    begin(p, Transaction::Explicit)?;
    vt_put(p, 2, 8, b"a111")?;
    let a = push_mark(p, LevelName::Named(Str::lit("a")))?;
    let at_a = current_head(p);
    vt_put(p, 2, 8, b"a222")?;
    let grow = {
        let permit = permit_page(p, pg(13), WriteCause::Extend)?;
        writable(p, permit)
    }?;
    patch_page(p, grow, Patch::Replace(8, b"ix13"))?;
    let mut h = header(p);
    h.schema_cookie += 1;
    edit_header(p, h)?;
    let inner = push_mark(p, LevelName::Named(Str::lit("A")))?;
    let at_inner = current_head(p);
    vt_put(p, 3, 8, b"A333")?;
    let mut h8 = header(p);
    h8.user_version = 8;
    edit_header(p, h8)?;
    assert!(page_count(p) == 13 && header(p).user_version == 8 && reachable_pages(p) == 13);
    // SAVEPOINT a ... SAVEPOINT A: ROLLBACK TO a names the latest, inner A.
    assert!(mark_named(p, "a")? == inner && mark_named(p, "A")? == inner);
    {
        let level = mark_named(p, "a")?;
        rollback_to(p, level)
    }?;
    assert!(
        current_head(p) == at_inner && header(p).user_version == 0 && header(p).schema_cookie == 1
    );
    assert!(page_count(p) == 13 && p.edits.levels.len() == 3);
    assert!(
        vt_has(p, 3, VisibilityAt::Current, b"\x00\x00\x00\x00")?
            && vt_has(p, 2, VisibilityAt::Current, b"a222")?
    );
    assert!(vt_has(p, 13, VisibilityAt::Current, b"ix13")?);
    assert!(matches!(release_to(p, inner)?, ReleaseAction::Continue) && p.edits.levels.len() == 2);
    assert!(mark_named(p, "A")? == a);
    rollback_to(p, a)?;
    assert!(current_head(p) == at_a && page_count(p) == 12 && header(p).schema_cookie == 0);
    assert!(vt_has(p, 2, VisibilityAt::Current, b"a111")?);
    assert!(
        (match 'try_7: {
            let _ = match fetch(p, pg(13), VisibilityAt::Current, ReadHint::Seek) {
                Ok(v) => v,
                Err(e) => break 'try_7 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Corrupt),
        })
    );
    vt_put(p, 2, 8, b"a333")?;
    rollback_to(p, a)?;
    assert!(vt_has(p, 2, VisibilityAt::Current, b"a111")? && p.edits.levels.len() == 2);
    assert!(matches!(release_to(p, a)?, ReleaseAction::Continue));
    assert!(vt_has(p, 2, VisibilityAt::Current, b"a111")? && p.edits.heads.count == 1);
    abort(p)?;
    assert!(
        current_head(p) == committed && vt_untouched(&Str::from(format!("{dir}/db")), &original)?
    );
    Ok(())
}

#[test]
fn p04_marks_latest_name_wins_64_named_marks_cost_no_version_the_65th_and_invalid_controls_refuse()
-> TestResult {
    let tmp = TempDir::with_prefix("w1b-marks")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    fs::write(&Str::from(format!("{dir}/db")), &numbered_pages(12)?)?;
    let p = vt_pager(&Str::from(format!("{dir}/db")), dir, 4)?;
    let mut p_scope = Scoped::new(p, Pager::close);
    let p = &mut *p_scope;
    assert!(
        (match 'try_8: {
            match push_mark(p, LevelName::Named(Str::lit("x"))) {
                Ok(v) => v,
                Err(e) => break 'try_8 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Transaction),
        })
    );
    assert!(
        (match 'try_9: {
            match rollback_to(p, LevelId { raw: 0 }) {
                Ok(v) => v,
                Err(e) => break 'try_9 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Transaction),
        })
    );
    begin(p, Transaction::Explicit)?;
    assert!(
        (match 'try_10: {
            match begin(p, Transaction::Explicit) {
                Ok(v) => v,
                Err(e) => break 'try_10 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Transaction),
        })
    );
    let x = push_mark(p, LevelName::Named(Str::lit("x")))?;
    let upper = push_mark(p, LevelName::Named(Str::lit("X")))?;
    assert!(mark_named(p, "x")? == upper && upper != x);
    assert!(
        (match 'try_11: {
            let _ = match mark_named(p, "y") {
                Ok(v) => v,
                Err(e) => break 'try_11 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Transaction),
        })
    );
    assert!(
        (match 'try_12: {
            let _ = match release_to(p, LevelId { raw: 0 }) {
                Ok(v) => v,
                Err(e) => break 'try_12 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Transaction),
        })
    );
    for i in 2u64..64 {
        let _ = push_mark(p, LevelName::Named(Str::from(format!("m{i}"))))?;
    }
    assert!(p.edits.levels.len() == 65 && p.work.nodes.is_empty() && p.edits.heads.count == 0);
    assert!(
        (match 'try_13: {
            let _ = match push_mark(p, LevelName::Named(Str::lit("over"))) {
                Ok(v) => v,
                Err(e) => break 'try_13 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::ResourceLimit),
        })
    );
    let _ = push_mark(p, LevelName::Statement)?;
    abort(p)?;
    begin(p, Transaction::OuterSavepoint)?;
    let outer = push_mark(p, LevelName::Named(Str::lit("outer")))?;
    let inside = push_mark(p, LevelName::Named(Str::lit("inside")))?;
    assert!(matches!(release_to(p, inside)?, ReleaseAction::Continue));
    assert!(matches!(release_to(p, outer)?, ReleaseAction::Commit));
    Ok(())
}

pub fn vt_header_only(p: &mut Pager, batch: &Sealed) -> Result<bool, Error> {
    if !matches!(p.phase, Phase::Sealed)
        || sealed_changed(batch) != 1
        || sealed_from(batch) != p.snap.head
    {
        return Ok(false);
    }
    let to = sealed_to(batch);
    if to.header.user_version != 9
        || to.header.change_counter != p.snap.head.header.change_counter + 1
    {
        return Ok(false);
    }
    let mut scan = dirty_scan(p, batch)?;
    if next_dirty(p, batch, &mut scan)? != Some(pg(1))
        || matches!(next_dirty(p, batch, &mut scan)?, Some(_))
    {
        return Ok(false);
    }
    let t = fetch(p, pg(1), VisibilityAt::Current, ReadHint::Seek)?;
    let one = page_view(p, t)?;
    Ok(be32(one, 60)? == 9
        && be32(one, 96)? == 3_055_000
        && be32(one, 24)? == be32(one, 92)?
        && be32(one, 28)? == 12)
}

#[test]
fn p04_seal_no_edit_and_a_byte_identical_dirty_page_emit_nothing_a_header_only_change_emits_exactly_page_1()
-> TestResult {
    let tmp = TempDir::with_prefix("w1b-seal")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let original = numbered_pages(12)?;
    fs::write(&Str::from(format!("{dir}/db")), &original)?;
    let p = vt_pager(&Str::from(format!("{dir}/db")), dir, 4)?;
    let mut p_scope = Scoped::new(p, Pager::close);
    let p = &mut *p_scope;
    begin(p, Transaction::Auto)?;
    assert!(vt_noop(p)?);
    begin(p, Transaction::Auto)?;
    vt_put(p, 4, 0, b"\x00\x00\x00\x04")?;
    assert_eq!(p.edits.heads.count, 1);
    assert!(vt_noop(p)?);
    assert!(
        matches!(p.phase, Phase::Snapshot)
            && p.work.nodes.is_empty()
            && vt_untouched(&Str::from(format!("{dir}/db")), &original)?
    );
    begin(p, Transaction::Auto)?;
    let mut h = header(p);
    h.user_version = 9;
    edit_header(p, h)?;
    let batch = match seal(p)? {
        Some(b) => b,
        None => return Err(Error::Corrupt.into()),
    };
    let ok = vt_header_only(p, &batch);
    abort_sealed(p, batch);
    assert!(ok == Ok(true));
    assert!(
        matches!(p.phase, Phase::Poisoned)
            && vt_untouched(&Str::from(format!("{dir}/db")), &original)?
    );
    Ok(())
}

pub fn vt_ordered(p: &mut Pager, batch: &Sealed) -> Result<bool, Error> {
    let to = sealed_to(batch);
    if sealed_changed(batch) != 5 || to.extent != Extent::Stored(11) || to.header.page_count != 11 {
        return Ok(false);
    }
    let mut scan = dirty_scan(p, batch)?;
    let mut got: Vec<u32> = Vec::new();
    loop {
        let Some(id) = next_dirty(p, batch, &mut scan)? else {
            break;
        };
        got.push(id.raw);
    }
    Ok(got.len() == 5
        && got[0] == 3
        && got[1] == 5
        && got[2] == 9
        && got[3] == 11
        && got[4] == 1
        && vt_has(p, 11, VisibilityAt::Current, b"new!")?)
}

#[test]
fn seal_orders_the_dirty_set_page_1_last_drops_versions_above_a_shrunk_extent_and_extends_with_zero_pages()
-> TestResult {
    let tmp = TempDir::with_prefix("w1b-order")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let original = numbered_pages(12)?;
    fs::write(&Str::from(format!("{dir}/db")), &original)?;
    let p = vt_pager(&Str::from(format!("{dir}/db")), dir, 4)?;
    let mut p_scope = Scoped::new(p, Pager::close);
    let p = &mut *p_scope;
    begin(p, Transaction::Explicit)?;
    for &n in [9u32, 3, 11, 5, 12].iter() {
        vt_put(p, n, 8, b"dddd")?;
    }
    set_extent(p, 10)?;
    assert_eq!(page_count(p), 10);
    assert!(
        (match 'try_14: {
            let bad = match permit_page(p, pg(12), WriteCause::Existing) {
                Ok(v) => v,
                Err(e) => break 'try_14 Err(e),
            };
            abort_permit(p, bad);
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Corrupt),
        })
    );
    let w = {
        let permit = permit_page(p, pg(11), WriteCause::Extend)?;
        writable(p, permit)
    }?;
    patch_page(p, w, Patch::Replace(8, b"new!"))?;
    let fresh = fetch(p, pg(11), VisibilityAt::Current, ReadHint::Seek)?;
    let zeros = vec![0; 512];
    assert!(
        &page_view(p, fresh)?[12..512] == &zeros[12..512]
            && &page_view(p, fresh)?[..8] == &zeros[..8]
    );
    let batch = match seal(p)? {
        Some(b) => b,
        None => return Err(Error::Corrupt.into()),
    };
    let ok = vt_ordered(p, &batch);
    abort_sealed(p, batch);
    assert!(ok == Ok(true));
    assert!(vt_untouched(&Str::from(format!("{dir}/db")), &original)?);
    Ok(())
}

pub fn vt_genesis_batch(p: &mut Pager, batch: &Sealed) -> Result<bool, Error> {
    if sealed_changed(batch) != 1 || sealed_to(batch).extent != Extent::Stored(1) {
        return Ok(false);
    }
    let mut buf = Bytes::new();
    let n = page_into(p, 1, &mut buf)?;
    let absent = 'try_15: {
        Ok(!(match fs::exists("/new") {
            Ok(v) => v,
            Err(e) => break 'try_15 Err(e),
        }))
    }
    .map_err(|_| Error::Io)?;
    Ok(n == 512 && parse_header(&buf)?.page_count == 1 && absent)
}

#[test]
fn a_virtual_genesis_materializes_only_through_a_persistent_seal_and_never_by_geometry_alone()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let p = opening_pager("/new", Access::Exclusive, "/")?;
        let mut p_scope = Scoped::new(p, Pager::close);
        let p = &mut *p_scope;
        finish_open(p)?;
        virtual_geometry(p, 512, 0)?;
        assert!(page_size(p) == 512 && !fs::exists("/new")?);
        begin(p, Transaction::Explicit)?;
        assert!(vt_noop(p)?);
        begin(p, Transaction::Explicit)?;
        assert!(
            (match 'try_16: {
                match virtual_geometry(p, 1024, 0) {
                    Ok(v) => v,
                    Err(e) => break 'try_16 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(e) => matches!(e, Error::Transaction),
            })
        );
        let w = {
            let permit = permit_page(p, pg(1), WriteCause::FirstPage)?;
            writable(p, permit)
        }?;
        patch_page(p, w, Patch::Fill(400, 4, 0))?;
        assert!(page_count(p) == 1 && matches!(p.edits.live, Some(_)));
        let batch = match seal(p)? {
            Some(b) => b,
            None => return Err(Error::Corrupt.into()),
        };
        let ok = vt_genesis_batch(p, &batch);
        abort_sealed(p, batch);
        assert!(ok == Ok(true));
        Ok(())
    }
}

pub fn vt_swap(dir: &str, original: &[u8]) -> Result<(), Error> {
    'try_17: {
        match fs::rename(
            &Str::from(format!("{dir}/db")),
            &Str::from(format!("{dir}/moved")),
        ) {
            Ok(v) => v,
            Err(e) => break 'try_17 Err(e),
        };
        match fs::write(&Str::from(format!("{dir}/db")), &test_bytes(original)) {
            Ok(v) => v,
            Err(e) => break 'try_17 Err(e),
        }
        Ok(())
    }
    .map_err(|_| Error::Io)?;
    Ok(())
}

#[test]
fn publish_rechecks_the_lease_first_and_a_replaced_main_name_poisons_with_the_files_unchanged()
-> TestResult {
    let tmp = TempDir::with_prefix("w1b-publish")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let original = numbered_pages(12)?;
    fs::write(&Str::from(format!("{dir}/db")), &original)?;
    let p = vt_pager(&Str::from(format!("{dir}/db")), dir, 4)?;
    let mut p_scope = Scoped::new(p, Pager::close);
    let p = &mut *p_scope;
    begin(p, Transaction::Auto)?;
    vt_put(p, 4, 8, b"pppp")?;
    let batch = match seal(p)? {
        Some(b) => b,
        None => return Err(Error::Corrupt.into()),
    };
    let swapped = vt_swap(dir, &original);
    let refused = match 'try_18: {
        match publish(
            p,
            batch,
            Settings {
                sync: SyncPolicy::Default,
                threshold: 1000,
                fullfsync: false,
                exclusive: false,
                temp_store: 0,
            },
        ) {
            Ok(v) => v,
            Err(e) => break 'try_18 Err(e),
        };
        Ok(false)
    } {
        Ok(v) => v,
        Err(e) => matches!(e, Error::Busy),
    };
    assert!(matches!(swapped, Ok(_)) && refused);
    assert!(matches!(p.phase, Phase::Poisoned));
    assert!(
        (match 'try_19: {
            let _ = match fetch(p, pg(4), VisibilityAt::Current, ReadHint::Seek) {
                Ok(v) => v,
                Err(e) => break 'try_19 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(e) => matches!(e, Error::Io),
        })
    );
    assert!(
        vt_untouched(&Str::from(format!("{dir}/db")), &original)?
            && vt_untouched(&Str::from(format!("{dir}/moved")), &original)?
    );
    Ok(())
}

#[test]
fn p03_repeated_child_save_edit_and_release_keeps_one_root_version_and_bounded_slots() -> TestResult
{
    let tmp = TempDir::with_prefix("w1b-cycle")?;
    let mut tmp_scope = Scoped::new(tmp, TempDir::close_quiet);
    let tmp = &mut *tmp_scope;
    let dir = tmp.path();
    let original = numbered_pages(30)?;
    fs::write(&Str::from(format!("{dir}/db")), &original)?;
    let p = vt_pager(&Str::from(format!("{dir}/db")), dir, 4)?;
    let mut p_scope = Scoped::new(p, Pager::close);
    let p = &mut *p_scope;
    begin(p, Transaction::Explicit)?;
    for n in 2u64..19 {
        vt_put(p, n as u32, 8, b"2222")?;
    }
    let roots = p.work.nodes.len() as u64;
    assert_eq!(roots, 17);
    for i in 0u64..250 {
        let m = push_mark(p, LevelName::Named(Str::lit("c")))?;
        vt_put(
            p,
            2,
            8,
            if i % 2 == 0 {
                &b"5556"[..]
            } else {
                &b"5555"[..]
            },
        )?;
        if i % 50 == 0 {
            vt_flush(p)?;
        }
        assert!(matches!(release_to(p, m)?, ReleaseAction::Continue));
        assert!(
            p.edits.levels.len() == 1
                && p.edits.heads.count == 17
                && (p.work.nodes.len() as u64) <= roots + 1
        );
    }
    assert!(
        vt_has(p, 2, VisibilityAt::Current, b"5555")?
            && vt_has(p, 18, VisibilityAt::Current, b"2222")?
    );
    assert!(p.work.body_high <= roots + 1);
    abort(p)?;
    assert!(vt_untouched(&Str::from(format!("{dir}/db")), &original)?);
    Ok(())
}

// ---- shared page-level helpers for the leaf acceptance suites ---------------
/// Attach every existing name the way pin_files would leave them, under a
/// private guard. The leaf tests run the real bootstrap, scan_hot and WAL scan.
pub fn lp_open(path: &str, scratch: &str, frames: u64) -> Result<Pager, Error> {
    let mut p = opening_pager(path, Access::Exclusive, scratch)?;
    let mut p = Scoped::new(p, Pager::close);
    p.files.main = Some(test_slot(path)?);
    p.files.main_rw = true;
    if fs::exists(&format!("{path}-wal")).map_err(|_| Error::Io)? {
        p.files.wal = Some(test_slot(&format!("{path}-wal"))?);
    }
    if fs::exists(&Str::from(format!("{path}-journal"))).map_err(|_| Error::Io)? {
        p.files.journal = Some(test_slot(&Str::from(format!("{path}-journal")))?);
    }
    p.lease.guard = Guard::Private;
    p.main_lock = MainLock::Exclusive;
    finish_open(&mut p)?;
    limit_frames(&mut p, frames)?;
    p.proof = Proof::Closed(p.lease.id, p.snap.id);
    Ok(p.release())
}

/// One auto transaction writing bytes into page n at offset at, published with cfg.
pub fn lp_commit(p: &mut Pager, n: u32, at: u32, bytes: &[u8], cfg: Settings) -> Result<(), Error> {
    begin(p, Transaction::Auto)?;
    vt_put(p, n, at, bytes)?;
    match seal(p)? {
        Some(batch) => publish(p, batch, cfg),
        None => Err(Error::Corrupt),
    }
}

pub fn lp_is(p: &mut Pager, n: u32, at: u64, want: &[u8]) -> Result<bool, Error> {
    let t = fetch(p, pg(n), VisibilityAt::Current, ReadHint::Seek)?;
    Ok(&page_view(p, t)?[at as usize..(at + want.len() as u64) as usize] == want)
}

pub fn lp_read(path: &str) -> Result<Vec<u8>, Error> {
    Ok(fs::read(path).map_err(|_| Error::Io)?)
}

pub fn lp_exists(path: &str) -> Result<bool, Error> {
    Ok(fs::exists(path).map_err(|_| Error::Io)?)
}

pub fn lp_seed(path: &str, bytes: &[u8]) -> Result<(), Error> {
    fs::write(path, &test_bytes(bytes)).map_err(|_| Error::Io)?;
    Ok(())
}

/// numbered_pages at any geometry: page 1 an empty table leaf, page n > 1
/// starts with BE32 n.
pub fn lp_pages(size: u64, n: u64) -> Result<Vec<u8>, Error> {
    let mut h = virtual_head();
    h.header.page_size = size;
    h.header.page_count = n;
    let mut b = vec![0; (n * size) as usize];
    encode_head(h, &mut b)?;
    b[100] = PAGE_LEAF_TABLE;
    if size != 65536 {
        store_u16_le(&mut b, 105, (size as u16).swap_bytes());
    }
    for i in 1..n {
        store_u32_le(&mut b, i * size, ((i + 1) as u32).swap_bytes());
    }
    Ok(b)
}

/// Trace lines from index from, keeping only events on the named paths.
pub fn lp_events(from: u64, names: &[Str]) -> Result<Vec<Str>, Error> {
    let all = trace_lines()?;
    let mut out: Vec<Str> = Vec::new();
    for i in from..all.len() as u64 {
        let line = &all[i as usize];
        for name in names.iter() {
            if *line == Str::from(format!("sync {name}"))
                || *line == Str::from(format!("remove {name}"))
                || line.starts_with(&format!("write {name} "))
                || line.starts_with(&format!("trunc {name} "))
                || line.starts_with("EIO ")
            {
                out.push(line.to_text());
                break;
            }
        }
    }
    Ok(out)
}

pub fn lp_count(lines: &[Str], want: &str) -> u64 {
    let mut n = 0u64;
    for line in lines.iter() {
        if line == want {
            n += 1;
        }
    }
    n
}

/// A pattern ending in a space is a prefix ("write /db " is any write of
/// /db); otherwise it must equal the whole line, so "sync /db" never matches
/// "sync /db-wal" and "sync /" names only the root directory drain.
pub fn lp_match(line: &str, pat: &str) -> bool {
    if pat.ends_with(" ") {
        return line.starts_with(pat);
    }
    line == pat
}

pub fn lp_first(lines: &[Str], pat: &str) -> u64 {
    for i in 0..lines.len() as u64 {
        if lp_match(&lines[i as usize], pat) {
            return i;
        }
    }
    lines.len() as u64
}

pub fn lp_last(lines: &[Str], pat: &str) -> u64 {
    let mut at = lines.len() as u64;
    for i in 0..lines.len() as u64 {
        if lp_match(&lines[i as usize], pat) {
            at = i;
        }
    }
    at
}

#[test]
fn trace_disk_logs_durable_effects_by_opened_path_and_counts_faults_from_the_request() -> TestResult
{
    {
        let _layer_0 = provide_disk(TraceDisk::provide());

        {
            let _layer_0 = heme_rt::sys::SimFs::provide();

            let fd = fs::open("/f", OpenHow::CreateNew)?;
            let _fd_guard = Scoped::new(fd, close_quiet);
            write_exact(fd, 0, b"abc")?;
            fs::sync(fd, SyncMode::Stable)?;
            {
                let got = disk::faults(SimFsFaults {
                    eio_at: 2,
                    space: 0,
                    eintr_mask: 0,
                    read_eio_at: 0,
                    meta_eio_at: 0,
                    short_write_at: 0,
                    drop_dirty_on_sync_eio: false,
                    ordered_volatile: false,
                    subsector_tear: false,
                });
                got
            };
            write_exact(fd, 3, b"d")?;
            assert!(
                (match 'try_20: {
                    match fs::sync(fd, SyncMode::Stable) {
                        Ok(v) => v,
                        Err(e) => break 'try_20 Err(e),
                    };
                    Ok(false)
                } {
                    Ok(v) => v,
                    Err(e) => matches!(e.kind, IoKind::Other(_)),
                })
            );
            sync_parent("/f")?;
            let lines = trace_lines()?;
            assert!(lines.len() == 5 && lines[0] == "write /f 0 3" && lines[1] == "sync /f");
            assert!(
                lines[2] == "write /f 3 1" && lines[3] == "EIO sync /f" && lines[4] == "sync /"
            );
            let only = lp_events(0, &[Str::lit("/f")])?;
            assert!(only.len() == 4 && lp_count(&only, "sync /f") == 1);
            Ok(())
        }
    }
}

#[test]
fn a_header_only_change_on_a_virtual_database_materializes_page_1_and_publishes_a_one_page_file()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let mut p = acquire("/new", Access::Exclusive, "/")?;
        let published = 'try_21: {
            match begin(&mut p, Transaction::Auto) {
                Ok(v) => v,
                Err(e) => break 'try_21 Err(e),
            };
            let mut h = header(&p);
            h.user_version = 7;
            match edit_header(&mut p, h) {
                Ok(v) => v,
                Err(e) => break 'try_21 Err(e),
            };
            match match seal(&mut p) {
                Ok(v) => v,
                Err(e) => break 'try_21 Err(e),
            } {
                Some(batch) => match publish(
                    &mut p,
                    batch,
                    Settings {
                        sync: SyncPolicy::Default,
                        threshold: 1000,
                        fullfsync: false,
                        exclusive: false,
                        temp_store: 0,
                    },
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_21 Err(e),
                },
                None => break 'try_21 Err(Error::Corrupt),
            }
            Ok(())
        };
        let pages = page_count(&p);
        let real = !is_virtual(&p);
        // The creator holds main's lock like any exclusive owner: a second
        // exclusive pager waits for it.
        let second = acquire("/new", Access::Exclusive, "/");
        let refused = matches!(second, Err(Error::Busy));
        if let Ok(other) = second {
            Pager::close(other);
        }
        Pager::close(p);
        assert!(matches!(published, Ok(_)) && pages == 1 && real && refused);
        let main = lp_read("/new")?;
        assert!(main.len() == 4096 && !lp_exists("/new-journal")?);
        let got = parse_header(&main)?;
        assert!(
            got.user_version == 7
                && got.page_count == 1
                && got.change_counter == 1
                && main[100] == PAGE_LEAF_TABLE
        );
        assert_eq!(be32(&main, 92)?, 1);
        let q = acquire("/new", Access::Exclusive, "/")?;
        let mut q_scope = Scoped::new(q, Pager::close);
        let q = &mut *q_scope;
        assert!(header(q).user_version == 7 && page_count(q) == 1);
        Ok(())
    }
}
