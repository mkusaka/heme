use crate::*;

/// True when `p` is a named live WAL lease with no `-wal` descriptor attached yet,
/// so a peer-created `-wal` beside `main` and `-shm` may be adopted.
pub fn can_adopt_live_wal(p: &Pager) -> bool {
    p.files.wal.is_none()
        && matches!(p.lease.scope, LeaseScope::Named)
        && matches!(p.snap.base, Base::Wal(_))
        && matches!(p.lease.guard, Guard::Live(_))
}

/// Mark a WAL base `.Inherited` / `.Unknown` whenever a previously missing `-wal`
/// is adopted or `adopt` / `write_generation` fails before a pending
/// parent-directory drain completes, so the next write or checkpoint drains
/// both the inode and parent directory.
pub fn mark_wal_inherited(p: &mut Pager, log: WalState) {
    let mut back = log;
    back.handoff = Handoff::Inherited;
    back.stable = Durability::Unknown;
    p.snap.base = Base::Wal(back);
}

/// Install a newly adopted `-wal` descriptor and invalidate any prior `.Adopted`
/// / `.Empty` evidence recorded while `p.files.wal` was `.None`.
pub fn attach_wal(p: &mut Pager, wal: FileRef) {
    p.files.wal = Some(wal);
    if let Base::Wal(log) = p.snap.base {
        mark_wal_inherited(p, log);
    }
}

/// Confirm `main` and any held `-shm` path still resolve to the descriptors
/// pinned by this lease, failing `Busy` on mismatch or missing `main`. A
/// mutation or attachment grant also requires a single link on the index.
pub fn check_main_and_shm_names(p: &Pager, links: LinkPolicy) -> Result<(), Error> {
    let Some(main) = p.files.main else {
        return Err(Error::Busy);
    };
    check_name(&p.files.path, main, LinkPolicy::AllowAliases)?;
    if let Some(shm) = p.files.shm {
        check_name(&p.files.shm_name, shm, links)?;
    };
    Ok(())
}

/// Adopt a `-wal` file created by a peer after this shared WAL lease opened
/// (such as a read-only `sqlite3` reader opening `-wal` with `O_RDWR | O_CREAT`
/// without advancing the published `-shm` header). No-op once `p.files.wal` is
/// attached; extracts the sampled `file_id()` before `check_main_and_shm_names`
/// (preserving `Io`-over-`Busy` precedence), confirms the candidate is distinct
/// from `main`, `-shm`, and `-journal`, opens via `guard_open_existing` (staged
/// with `errdefer close_slot`), re-verifies `check_main_and_shm_names` before
/// attaching (rejecting a single directory swap at open even when only a
/// read-only `-wal` is hard-linked across directories). A writable WAL is
/// rechecked after those sibling names before `attach_wal` resets its state
/// to `.Inherited` / `.Unknown`.
pub fn adopt_live_wal_sidecar(p: &mut Pager) -> Result<(), Error> {
    if !can_adopt_live_wal(p) {
        return Ok(());
    }
    let Some(w) = regular_stat(&p.files.wal_name)? else {
        return Ok(());
    };
    let Some(id) = w.file_id() else {
        return Err(Error::Io);
    };
    check_main_and_shm_names(p, LinkPolicy::Single)?;
    let Some(main) = p.files.main else {
        return Err(Error::Busy);
    };
    if id == main.id {
        return Err(Error::Io);
    }
    if let Some(shm) = p.files.shm
        && id == shm.id
    {
        return Err(Error::Io);
    }
    if let Some(j) = p.files.journal
        && id == j.id
    {
        return Err(Error::Io);
    }
    let how = if matches!(p.lease.access, Access::Reader) {
        OpenHow::Read
    } else {
        OpenHow::ReadWrite
    };
    let opened = guard_open_existing(&p.files.wal_name, how, w, input_links(p.lease.access))?;
    let mut staged: Option<FileRef> = Some(opened);
    let result: Result<_, Error> = (|| {
        check_main_and_shm_names(p, LinkPolicy::Single)?;
        if writer_access(p.lease.access) {
            check_name(&p.files.wal_name, opened, LinkPolicy::Single)?;
        }
        attach_wal(p, opened);
        Ok(())
    })();
    if result.is_err() {
        close_slot(&mut staged);
    }
    result
}

/// Discard the old snapshot, reopen it through open_base under the caller's
/// index locks and pin, and advance the snapshot/schema epochs.
pub fn reload_snapshot(p: &mut Pager, access: Access) -> Result<(), Error> {
    if matches!(p.phase, Phase::Poisoned) {
        return Err(Error::Io);
    }
    match p.snap.base {
        Base::Wal(log) => match log.map {
            PageLookup::Indexed(d) => {
                let mut gone = d;
                drop_dir(&mut p.work, &mut gone)?;
            }
            PageLookup::Replay(_) => {}
        },
        Base::Recovered(r) => match r.map {
            PageLookup::Indexed(d) => {
                let mut gone = d;
                drop_dir(&mut p.work, &mut gone)?;
            }
            PageLookup::Replay(_) => {}
        },
        _ => {}
    }
    p.io.shm.clear();
    p.io.read.clear();
    p.io.batch.clear();
    p.io.fork.clear();
    p.io.proof_run = None;
    p.snap.head = virtual_head();
    p.snap.base = Base::Virtual;
    p.snap.main_bytes = 0;
    memo_reset_all(p);
    set_phase(p, Phase::Opening)?;
    open_base(p)?;
    if matches!(p.snap.base, Base::Virtual) {
        let vh = p.snap.head.header;
        p.pool = pool_for(
            geometry(vh.page_size, vh.reserved)?,
            p.cache_size,
            p.lease.access,
        )?;
    }
    set_phase(p, Phase::Snapshot)?;
    p.snap.id = tick(&mut p.clock)?;
    p.snap.main_epoch = tick(&mut p.clock)?;
    p.schema_epoch = tick(&mut p.clock)?;
    if writer_access(access) {
        p.proof = Proof::Needed;
    };
    Ok(())
}

pub fn sidecars_distinct(
    main: Stat,
    journal: Option<Stat>,
    wal: Option<Stat>,
    shm: Option<Stat>,
) -> Result<(), Error> {
    if let Some(j) = journal
        && (!has_file_identity(j) || same_regular_file(j, main))
    {
        return Err(Error::Io);
    }
    if let Some(w) = wal
        && (!has_file_identity(w) || same_regular_file(w, main))
    {
        return Err(Error::Io);
    }
    if let Some(s) = shm
        && (!has_file_identity(s) || same_regular_file(s, main))
    {
        return Err(Error::Io);
    }
    if let Some(j) = journal
        && let Some(w) = wal
        && same_regular_file(j, w)
    {
        return Err(Error::Io);
    }
    if let Some(j) = journal
        && let Some(s) = shm
        && same_regular_file(j, s)
    {
        return Err(Error::Io);
    }
    if let Some(w) = wal
        && let Some(s) = shm
        && same_regular_file(w, s)
    {
        return Err(Error::Io);
    };
    Ok(())
}

#[derive(Debug)]
pub struct RollbackReload {
    pub journal: Option<Stat>,
    pub wal: Option<Stat>,
    pub shm: Option<Stat>,
    pub is_now_wal: bool,
}

#[derive(Debug)]
pub enum RollbackProbe {
    Unchanged,
    Reload(RollbackReload),
}

pub fn probe_rollback_locked(
    p: &mut Pager,
    main: FileRef,
    want_exclusive: bool,
) -> Result<RollbackProbe, Error> {
    let Some(cur_st) = regular_stat(&p.files.path)? else {
        return Err(Error::Busy);
    };
    if !has_file_identity(cur_st) {
        return Err(Error::Io);
    }
    if cur_st.file_id() != Some(main.id) {
        return Err(Error::Busy);
    }
    let journal = regular_stat(&p.files.journal_name)?;
    let mut has_hdr = false;
    if matches!(p.lease.guard, Guard::Private)
        && matches!(p.snap.base, Base::Main)
        && p.files.journal.is_none()
        && p.files.wal.is_none()
        && p.files.shm.is_none()
        && journal.is_none()
        && cur_st.len == p.snap.main_bytes
        && cur_st.len >= DB_HEADER_LEN
    {
        p.io.proof_run = None;
        read_slot(main, 0, DB_HEADER_LEN, &mut p.io.read)?;
        has_hdr = true;
        let raw_match = p.io.head_raw.len() as u64 == DB_HEADER_LEN
            && p.io.head_raw_snap == p.snap.id
            && p.io.head_raw_mut == p.mutation
            && p.io.head_raw_len == cur_st.len
            && p.io.read == p.io.head_raw;
        let unchanged = if raw_match {
            true
        } else {
            let sampled = decode_head(&p.io.read, cur_st.len)?;
            if sampled == p.snap.head {
                p.io.head_raw.clear();
                p.io.head_raw.extend_from_slice(&p.io.read);
                p.io.head_raw_snap = p.snap.id;
                p.io.head_raw_mut = p.mutation;
                p.io.head_raw_len = cur_st.len;
                true
            } else {
                false
            }
        };
        if unchanged {
            if want_exclusive && !matches!(p.main_lock, MainLock::Exclusive) {
                return Err(Error::Busy);
            }
            if regular_stat(&p.files.wal_name)?.is_some() {
                return Err(Error::Busy);
            }
            if regular_stat(&p.files.shm_name)?.is_some() {
                return Err(Error::Busy);
            }
            return Ok(RollbackProbe::Unchanged);
        }
    }
    let wal = regular_stat(&p.files.wal_name)?;
    let shm = regular_stat(&p.files.shm_name)?;
    sidecars_distinct(cur_st, journal, wal, shm)?;
    if cur_st.len == 0
        && p.snap.main_bytes == 0
        && matches!(p.snap.base, Base::Virtual)
        && p.files.journal.is_none()
        && p.files.wal.is_none()
        && p.files.shm.is_none()
        && journal.is_none()
        && wal.is_none()
        && shm.is_none()
    {
        if want_exclusive && !matches!(p.main_lock, MainLock::Exclusive) {
            return Err(Error::Busy);
        }
        return Ok(RollbackProbe::Unchanged);
    }
    if !has_hdr && cur_st.len >= DB_HEADER_LEN {
        p.io.proof_run = None;
        read_slot(main, 0, DB_HEADER_LEN, &mut p.io.read)?;
        has_hdr = true;
    }
    let hot_journal = match journal {
        Some(j) => j.len != 0,
        None => false,
    };
    let is_now_wal = !hot_journal
        && has_hdr
        && p.io.read.len() as u64 >= DB_HEADER_LEN
        && (&p.io.read)[18] == 2
        && (&p.io.read)[19] == 2;
    if !is_now_wal {
        if want_exclusive && !matches!(p.main_lock, MainLock::Exclusive) {
            return Err(Error::Busy);
        }
        if let Some(w) = wal {
            match p.files.wal {
                None => return Err(Error::Busy),
                Some(prev) => {
                    if w.file_id() != Some(prev.id) {
                        return Err(Error::Busy);
                    }
                }
            }
        }
        if shm.is_some() {
            return Err(Error::Busy);
        }
    }
    Ok(RollbackProbe::Reload(RollbackReload {
        journal,
        wal,
        shm,
        is_now_wal,
    }))
}

/// Acquire the rollback-mode main lock (or upgrade Shared -> Exclusive) and,
/// when newly acquired from idle, prove main's identity and check whether a
/// peer committed, left a hot journal, or switched the database to WAL mode.
/// Returns true when the snapshot or journal mode was reloaded.
pub fn refresh_rollback_pager(p: &mut Pager, want_exclusive: bool) -> Result<bool, Error> {
    if matches!(p.phase, Phase::Poisoned) {
        return Err(Error::Io);
    }
    if !is_rollback_dynamic(p) {
        return Ok(false);
    }
    let Some(main) = p.files.main else {
        return Ok(false);
    };
    if matches!(p.main_lock, MainLock::Exclusive) {
        return Ok(false);
    }
    if matches!(p.main_lock, MainLock::Shared) {
        if !want_exclusive {
            return Ok(false);
        }
        upgrade_rollback_write_lock(p)?;
        return Ok(false);
    }
    if in_transaction(p) || p.edits.live.is_some() || p.edits.heads.count != 0 {
        return Err(Error::Transaction);
    }
    let deadline = guard_deadline(p);
    acquire_rollback_from_idle(p, main, want_exclusive, deadline)?;
    let probed = probe_rollback_locked(p, main, want_exclusive);
    let info = match &probed {
        Ok(RollbackProbe::Unchanged) => return Ok(false),
        Ok(RollbackProbe::Reload(r)) => r,
        Err(e) => {
            release_rollback_main_lock(p, true);
            return Err(*e);
        }
    };
    let next_access = if info.is_now_wal && writer_access(p.lease.access) {
        Access::SharedWriter
    } else {
        p.lease.access
    };
    let how = if matches!(next_access, Access::Reader) {
        OpenHow::Read
    } else {
        OpenHow::ReadWrite
    };
    let mut new_journal: Option<FileRef> = None;
    let mut new_wal: Option<FileRef> = None;
    let opened = 'try_1: {
        if let Some(j) = info.journal {
            new_journal = Some(
                match guard_open_existing(&p.files.journal_name, how, j, input_links(next_access)) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                },
            );
        }
        if let Some(w) = info.wal {
            new_wal = Some(
                match guard_open_existing(&p.files.wal_name, how, w, input_links(next_access)) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                },
            );
        }
        Ok(true)
    };
    if let Err(e) = opened {
        close_slot(&mut new_journal);
        close_slot(&mut new_wal);
        release_rollback_main_lock(p, true);
        return Err(e);
    }
    let had_shm = p.files.shm.is_some();
    let mut old_journal = p.files.journal;
    let mut old_wal = p.files.wal;
    let old_recovered = p.files.recovered;
    p.files.journal = new_journal;
    p.files.wal = new_wal;
    let mut wal_guard: Guard = Guard::Watch;
    let mut wal_watch_excl = false;
    if info.is_now_wal {
        if matches!(p.main_lock, MainLock::Exclusive) {
            let down = guard_try_downgrade_main_shared(main.raw);
            let down_err = match down {
                Ok(true) => None,
                Ok(false) => Some(Error::Busy),
                Err(e) => Some(e),
            };
            if let Some(e) = down_err {
                close_slot(&mut p.files.journal);
                close_slot(&mut p.files.wal);
                p.files.journal = old_journal;
                p.files.wal = old_wal;
                p.phase = Phase::Poisoned;
                release_rollback_main_lock(p, true);
                return Err(e);
            }
            p.main_lock = MainLock::Shared;
            p.read_lock_held = true;
        }
        let old_guard = p.lease.guard;
        let old_access = p.lease.access;
        let old_made_shm = p.files.made_shm;
        let old_shm_rw = p.files.shm_rw;
        let old_main_lock = p.main_lock;
        let old_read_lock = p.read_lock_held;
        let mut wait = GUARD_WAIT_MIN_NS;
        let mut cur_shm = info.shm;
        let mut watch_excl = false;
        let pinned_res: Result<Guard, Error> = 'try_2: {
            let got: Guard;
            loop {
                p.lease.guard = Guard::Watch;
                p.lease.access = next_access;
                p.read_lock_held = false;
                p.files.recovered = false;
                if !had_shm {
                    p.files.made_shm = false;
                    p.files.shm_rw = false;
                }
                let step: Result<Guard, Error> = 'try_3: {
                    if let Some(s) = cur_shm {
                        match guard_shm_stat_distinct(&p.files, s) {
                            Ok(v) => v,
                            Err(e) => break 'try_3 Err(e),
                        };
                        p.lease.guard = match guard_pin_shm(&mut p.files, s, next_access) {
                            Ok(v) => v,
                            Err(e) => break 'try_3 Err(e),
                        };
                    }
                    match attach_index(p) {
                        Ok(v) => v,
                        Err(e) => break 'try_3 Err(e),
                    };
                    if matches!(next_access, Access::SharedWriter)
                        && !matches!(p.lease.guard, Guard::Live(_))
                    {
                        break 'try_3 Err(Error::Busy);
                    }
                    if matches!(p.lease.guard, Guard::Watch) {
                        // A reader unable to create the index stays in Watch. Verify no
                        // index appeared and hold the exclusive main range inside the
                        // retry loop until reload_snapshot finishes.
                        if (match regular_stat(&p.files.shm_name) {
                            Ok(v) => v,
                            Err(e) => break 'try_3 Err(e),
                        })
                        .is_some()
                        {
                            break 'try_3 Err(Error::Busy);
                        }
                        if !matches!(target_os(), Os::Windows)
                            && !matches!(p.main_lock, MainLock::Exclusive)
                        {
                            if !(match guard_try_slot(
                                main.raw,
                                FlockMode::RangeExclusive {
                                    start: GUARD_LOCK_START,
                                    len: GUARD_LOCK_LEN,
                                },
                            ) {
                                Ok(v) => v,
                                Err(e) => break 'try_3 Err(e),
                            }) {
                                break 'try_3 Err(Error::Busy);
                            }
                            watch_excl = true;
                            match regular_stat(&p.files.shm_name) {
                                Ok(None) => {}
                                Ok(Some(_)) => {
                                    let down_ok = match guard_try_slot(
                                        main.raw,
                                        FlockMode::RangeShared {
                                            start: GUARD_LOCK_START,
                                            len: GUARD_LOCK_LEN,
                                        },
                                    ) {
                                        Ok(v) => v,
                                        Err(e) => {
                                            let _ = e;
                                            false
                                        }
                                    };
                                    if !down_ok {
                                        break 'try_3 Err(Error::Io);
                                    }
                                    watch_excl = false;
                                    break 'try_3 Err(Error::Busy);
                                }
                                Err(e) => {
                                    let down_ok = match guard_try_slot(
                                        main.raw,
                                        FlockMode::RangeShared {
                                            start: GUARD_LOCK_START,
                                            len: GUARD_LOCK_LEN,
                                        },
                                    ) {
                                        Ok(v) => v,
                                        Err(e2) => {
                                            let _ = e2;
                                            false
                                        }
                                    };
                                    if down_ok {
                                        watch_excl = false;
                                    }
                                    break 'try_3 Err(e);
                                }
                            }
                        }
                    }
                    Ok(p.lease.guard)
                };
                match step {
                    Ok(g) => {
                        got = g;
                        break;
                    }
                    Err(Error::Busy) => {
                        if !had_shm {
                            close_slot(&mut p.files.shm);
                            p.files.made_shm = false;
                            p.files.shm_rw = false;
                        }
                        p.files.recovered = false;
                        p.lease.guard = Guard::Watch;
                        p.read_lock_held = false;
                        if deadline == 0 {
                            break 'try_2 Err(Error::Busy);
                        }
                        let now = now_ns();
                        if now >= deadline {
                            break 'try_2 Err(Error::Busy);
                        }
                        let nap = (deadline - now).min(wait);
                        guard_backoff_sleep(nap);
                        wait = (wait * 2).min(GUARD_WAIT_MAX_NS);
                        cur_shm = match regular_stat(&p.files.shm_name) {
                            Ok(v) => v,
                            Err(e) => break 'try_2 Err(e),
                        };
                        if let Some(next_s) = cur_shm {
                            match guard_shm_stat_distinct(&p.files, next_s) {
                                Ok(v) => v,
                                Err(e) => break 'try_2 Err(e),
                            };
                        }
                    }
                    Err(e) => break 'try_2 Err(e),
                }
            }
            Ok(got)
        };
        match pinned_res {
            Ok(g) => {
                wal_guard = g;
                wal_watch_excl = watch_excl;
            }
            Err(e) => {
                if !had_shm {
                    close_slot(&mut p.files.shm);
                    p.files.made_shm = old_made_shm;
                    p.files.shm_rw = old_shm_rw;
                }
                close_slot(&mut p.files.journal);
                close_slot(&mut p.files.wal);
                p.files.journal = old_journal;
                p.files.wal = old_wal;
                p.files.recovered = old_recovered;
                p.lease.guard = old_guard;
                p.lease.access = old_access;
                p.main_lock = if watch_excl {
                    MainLock::Exclusive
                } else {
                    old_main_lock
                };
                p.read_lock_held = if watch_excl { false } else { old_read_lock };
                release_rollback_main_lock(p, watch_excl);
                return Err(e);
            }
        }
    }
    close_slot(&mut old_journal);
    close_slot(&mut old_wal);
    let loaded = 'try_4: {
        if info.is_now_wal {
            p.lease.guard = wal_guard;
            p.lease.access = next_access;
            p.main_lock = if wal_watch_excl {
                MainLock::Exclusive
            } else {
                MainLock::None
            };
            p.read_lock_held = matches!(p.lease.guard, Guard::Live(_));
            match reload_snapshot(p, next_access) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            match check_lease_names(p) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            if wal_watch_excl {
                if !(match guard_try_slot(
                    main.raw,
                    FlockMode::RangeShared {
                        start: GUARD_LOCK_START,
                        len: GUARD_LOCK_LEN,
                    },
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                }) {
                    break 'try_4 Err(Error::Io);
                }
                p.main_lock = MainLock::None;
            }
            if matches!(next_access, Access::SharedWriter)
                && !matches!(p.lease.guard, Guard::Live(_))
            {
                break 'try_4 Err(Error::Busy);
            }
            p.wal_token = match p.lease.guard {
                Guard::Live(pin) => Some(pin.published),
                _ => None,
            };
            p.read_lock_held = matches!(p.lease.guard, Guard::Live(_));
        } else {
            p.lease.guard = Guard::Watch;
            match {
                let access = p.lease.access;
                reload_snapshot(p, access)
            } {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
        }
        Ok(true)
    };
    if let Err(e) = loaded {
        p.wal_token = None;
        p.phase = Phase::Poisoned;
        p.lock_exclusive_mode = false;
        release_tx_locks(p);
        if !had_shm && p.files.shm.is_some() {
            close_slot(&mut p.files.shm);
            p.files.made_shm = false;
            p.files.shm_rw = false;
        }
        if let Some(m) = p.files.main {
            let _ = guard_unlock_main(m.raw);
        }
        p.main_lock = MainLock::None;
        p.read_lock_held = false;
        return Err(e);
    }
    Ok(true)
}

pub fn poison_refresh(p: &mut Pager) {
    p.wal_token = None;
    p.phase = Phase::Poisoned;
    release_tx_locks(p);
}

/// Adopt a peer-created `-wal` before `reload_snapshot` on a live pin when
/// `p.files.wal` is still `.None`, sharing `adopt_live_wal_sidecar` for
/// sampling, identity verification, and attachment. Runs `check_main_and_shm_names`
/// before and (when `-wal` remains absent) after `adopt_live_wal_sidecar`
/// outside the poison wrapper so swaps to a directory with or without `-wal`
/// fail `Busy` without poisoning and transient `Io` on those read-only checks
/// matches prior behavior without poisoning `p`; a swap before `open` fails
/// `Busy` in `guard_open_existing` (or in the post-open `check_main_and_shm_names`
/// check when only a read-only `-wal` is hard-linked across directories). Non-`Busy` errors
/// returned by `adopt_live_wal_sidecar` (such as `Io`) still poison `p`.
pub fn adopt_live_wal_for_refresh(p: &mut Pager) -> Result<(), Error> {
    if p.files.wal.is_some() {
        return Ok(());
    }
    check_main_and_shm_names(p, LinkPolicy::AllowAliases)?;
    if let Err(e) = adopt_live_wal_sidecar(p) {
        if !matches!(e, Error::Busy) {
            poison_refresh(p);
        }
        return Err(e);
    }
    if p.files.wal.is_none() {
        check_main_and_shm_names(p, LinkPolicy::AllowAliases)?;
    };
    Ok(())
}

/// Reload the committed snapshot from the shared WAL index after another
/// connection publishes, sampling the index through `maps` when it is a live
/// view of it. Always acquires a transaction/statement read-mark slot first;
/// an unchanged header keeps that mark until the statement ends.
pub fn refresh_pager_in(p: &mut Pager, maps: &[ShmMap]) -> Result<bool, Error> {
    if matches!(p.phase, Phase::Poisoned) {
        return Err(Error::Io);
    }
    if in_transaction(p) || p.edits.live.is_some() || p.edits.heads.count != 0 {
        return Err(Error::Transaction);
    }
    let access = p.lease.access;
    if !(matches!(access, Access::Reader) || matches!(access, Access::SharedWriter)) {
        return Ok(false);
    }
    if !matches!(p.lease.guard, Guard::Live(_)) {
        return Ok(false);
    }
    let old_token = p.wal_token;
    // Pin a live read mark at the current header. A missing/torn header makes
    // this retry and then fail closed Busy; it is never mistaken for unchanged.
    {
        let deadline = guard_deadline(p);
        repin_live_in(p, deadline, maps)
    }?;
    let new_token = match p.lease.guard {
        Guard::Live(pin) => pin.published,
        _ => return Err(Error::Busy),
    };
    match old_token {
        Some(tok) => {
            if tok == new_token {
                return Ok(false);
            }
        }
        None => {}
    }
    adopt_live_wal_for_refresh(p)?;
    let loaded = 'try_5: {
        match reload_snapshot(p, access) {
            Ok(v) => v,
            Err(e) => break 'try_5 Err(e),
        };
        Ok(true)
    };
    if let Err(e) = loaded {
        poison_refresh(p);
        return Err(e);
    }
    p.wal_token = Some(new_token);
    Ok(true)
}

/// Refresh under GUARD_WAL_WRITE_LOCK before planning a write transaction.
/// The caller already owns the write lock, so no read-mark slot is held by the
/// writer; the index header and WAL prefix cannot be reset while it is held.
pub fn refresh_writer_locked(p: &mut Pager) -> Result<bool, Error> {
    let none = no_shm_maps();
    let mut none_scope = Scoped::new(none, drop_shm_maps);
    let none = &mut *none_scope;
    refresh_writer_locked_in(p, none)
}

/// `refresh_writer_locked`, sampling the index through `maps` when it is a live view of it.
pub fn refresh_writer_locked_in(p: &mut Pager, maps: &[ShmMap]) -> Result<bool, Error> {
    if matches!(p.phase, Phase::Poisoned) {
        return Err(Error::Io);
    }
    if in_transaction(p) || p.edits.live.is_some() || p.edits.heads.count != 0 {
        return Err(Error::Transaction);
    }
    if !matches!(p.lease.access, Access::SharedWriter) {
        return Ok(false);
    }
    // A write transaction holds only the write lock, not a read mark.
    release_read_lock(p);
    if matches!(p.phase, Phase::Poisoned) {
        return Err(Error::Io);
    }
    let old_token = p.wal_token;
    let Some(cur) = sample_published_mapped(p, maps)? else {
        return Err(Error::Busy);
    };
    if let Some(tok) = old_token
        && tok == cur
    {
        if p.files.wal.is_none() {
            adopt_live_wal_sidecar(p)?;
        }
        return Ok(false);
    }
    if !matches!(p.lease.guard, Guard::Live(_)) {
        return Err(Error::Busy);
    }
    adopt_live_wal_for_refresh(p)?;
    let loaded = 'try_6: {
        let backfill = match read_shm_u32_in(p, GUARD_SHM_BACKFILL, maps) {
            Ok(v) => v,
            Err(e) => break 'try_6 Err(e),
        };
        let attempted = match read_shm_u32_in(p, GUARD_SHM_ATTEMPTED, maps) {
            Ok(v) => v,
            Err(e) => break 'try_6 Err(e),
        };
        let slot = if cur.end == 0 {
            ReadSlot::Zero
        } else {
            ReadSlot::Positive(1, cur.end)
        };
        p.lease.guard = Guard::Live(LivePin {
            published: cur,
            slot,
            backfill,
            attempted,
        });
        p.read_lock_held = false;
        match reload_snapshot(p, Access::SharedWriter) {
            Ok(v) => v,
            Err(e) => break 'try_6 Err(e),
        };
        Ok(true)
    };
    if let Err(e) = loaded {
        poison_refresh(p);
        return Err(e);
    }
    p.wal_token = Some(cur);
    Ok(true)
}

pub fn acquire(path: &str, access: Access, scratch: &str) -> Result<Pager, Error> {
    acquire_in(path, access, scratch, false)
}

pub fn acquire_in(
    path: &str,
    access: Access,
    scratch: &str,
    shared_open: bool,
) -> Result<Pager, Error> {
    let p = opening_pager(path, access, scratch)?;
    let mut p = Scoped::new(p, Pager::close);
    let (guard, held) = pin_files_in(&mut p.files, access, shared_open)?;
    p.lease.guard = guard;
    p.main_lock = held;
    if matches!(p.lease.guard, Guard::Live(_)) {
        p.read_lock_held = true;
    }
    finish_open(&mut p)?;
    if shared_open
        && matches!(p.lease.access, Access::Exclusive)
        && matches!(p.snap.base, Base::Wal(_))
        && !matches!(p.lease.guard, Guard::Live(_))
        && matches!(p.main_lock, MainLock::Shared)
    {
        upgrade_rollback_main_only(&mut p, 0)?;
    }
    Ok(p.release())
}

/// Enable per-statement/transaction rollback lock release for a session on POSIX
/// targets where OFD byte-range upgrades/downgrades are atomic on one descriptor.
pub fn enable_rollback_dynamic(p: &mut Pager) {
    if matches!(p.lease.scope, LeaseScope::Named) && rollback_dynamic_supported() {
        p.rollback_dynamic = true;
        if is_rollback_dynamic(p) && matches!(p.main_lock, MainLock::Shared) {
            p.read_lock_held = true;
        }
    }
}

impl Pager {
    pub fn open(path: &str) -> Result<Pager, Error> {
        let p = acquire(path, Access::Reader, "")?;
        // Direct open requires an existing name. A script may explicitly
        // acquire a virtual snapshot instead.
        if matches!(p.lease.guard, Guard::Absent) {
            Pager::close(p);
            return Err(Error::Io);
        }
        Ok(p)
    }
}

pub fn release_pager(mut p: Pager) {
    release_pager_locks(&mut p);
    close_workspace(p.work);
    retire_index(&p.files);
    close_files(p.files);
}

impl Pager {
    pub fn close(self) {
        release_pager(self);
    }
}

pub fn undo_offset(p: &mut Pager, id: PageId) -> Result<Option<u64>, Error> {
    let Base::Recovered(r) = p.snap.base else {
        return Err(Error::Corrupt);
    };
    match r.map {
        PageLookup::Replay(_) => replay_undo(p, id),
        PageLookup::Indexed(d) => match lookup_entry(&mut p.work, d, id)? {
            Some(Entry::UndoOffset(at)) => Ok(Some(at)),
            None => Ok(None),
            _ => Err(Error::Corrupt),
        },
    }
}

pub fn visible_count(p: &Pager, at: VisibilityAt) -> u64 {
    if matches!(at, VisibilityAt::Committed) {
        extent_pages(p.snap.head)
    } else {
        page_count(p)
    }
}

pub fn resolve_tag(p: &mut Pager, id: PageId, at: VisibilityAt) -> Result<Tag, Error> {
    if matches!(p.phase, Phase::Opening)
        || matches!(p.phase, Phase::Poisoned)
        || (matches!(p.phase, Phase::Editing) && p.edits.live.is_none())
    {
        return Err(Error::Corrupt);
    }
    let pg = id.raw as u64;
    let _ = page_id(p.pool.geometry, pg, visible_count(p, at))?;
    if matches!(at, VisibilityAt::Current) && p.edits.heads.count != 0 {
        let d = p.edits.heads;
        if let Some(entry) = lookup_entry(&mut p.work, d, id)? {
            let Entry::Head(v) = entry else {
                return Err(Error::Corrupt);
            };
            if v.raw == 0 {
                return Err(Error::Corrupt);
            }
            return Ok(Tag {
                page: id,
                version: VersionKey::Private(v),
            });
        }
    }
    if pg > extent_pages(p.snap.head) {
        return Err(Error::Corrupt);
    }
    match p.snap.base {
        Base::Virtual => {
            return Ok(Tag {
                page: id,
                version: VersionKey::Virtual(p.snap.id),
            });
        }
        Base::Recovered(_) => {
            if let Some(off) = undo_offset(p, id)? {
                return Ok(Tag {
                    page: id,
                    version: VersionKey::Hot(p.snap.id, off),
                });
            }
        }
        Base::Wal(log) => {
            if log.committed.frames != 0
                && let Some(f) = committed_frame(p, id)?
            {
                if f.raw == 0 || f.raw > log.committed.frames {
                    return Err(Error::Corrupt);
                }
                let Some(gen_) = log.generation else {
                    return Err(Error::Corrupt);
                };
                return Ok(Tag {
                    page: id,
                    version: VersionKey::Wal(gen_.id, f),
                });
            }
        }
        Base::Main => {}
    }
    if pg > p.snap.main_bytes / p.pool.geometry.size {
        return Err(Error::Truncated);
    }
    Ok(Tag {
        page: id,
        version: VersionKey::Main(p.snap.main_epoch),
    })
}

pub fn source_of(p: &mut Pager, id: PageId, at: VisibilityAt) -> Result<PageSource, Error> {
    match resolve_tag(p, id, at)?.version {
        VersionKey::Virtual(_) => Ok(PageSource::Virtual),
        VersionKey::Main(_) => Ok(PageSource::Main),
        VersionKey::Hot(_, off) => Ok(PageSource::Hot(off)),
        VersionKey::Wal(_, f) => Ok(PageSource::Log(f)),
        VersionKey::Private(v) => Ok(PageSource::Private(v)),
    }
}

/// A resident page costs no name check: the read lease is checked at every
/// physical read (check_read_lease), the names at admission close, before every
/// publication or sidecar edit, and by watch_lease at each top-level
/// statement. A poisoned pager still serves nothing.
pub fn resolve(p: &mut Pager, id: PageId, at: VisibilityAt) -> Result<PageSource, Error> {
    if matches!(p.phase, Phase::Poisoned) {
        return Err(Error::Io);
    }
    source_of(p, id, at)
}

/// The top-level statement and query boundary. A Private, IdleLocked or
/// Live guard holds its kernel locks on the open descriptors for the whole
/// lease. A Watch guard can also hold the exclusive main lock on Windows.
pub fn watch_lease(p: &Pager) -> Result<(), Error> {
    if matches!(p.phase, Phase::Poisoned) {
        return Err(Error::Io);
    }
    match p.lease.guard {
        Guard::Watch => {
            // An idle dynamic rollback pager (e.g. empty file or prior hot journal)
            // re-validates and reloads its sidecars under the lock on entry.
            if is_rollback_dynamic(p) && matches!(p.main_lock, MainLock::None) {
                return Ok(());
            }
            if !windows_wal_statement_pinned(p) {
                check_lease(p)?;
            };
            Ok(())
        }
        Guard::Absent => check_lease(p),
        _ => Ok(()),
    }
}

#[inline]
pub fn tag_for(p: &Pager, id: PageId, src: PageSource) -> Result<Tag, Error> {
    let version = match src {
        PageSource::Main => VersionKey::Main(p.snap.main_epoch),
        PageSource::Virtual => VersionKey::Virtual(p.snap.id),
        PageSource::Private(v) => VersionKey::Private(v),
        PageSource::Hot(offset) => VersionKey::Hot(p.snap.id, offset),
        PageSource::Log(frame) => {
            let Base::Wal(log) = p.snap.base else {
                return Err(Error::Corrupt);
            };
            let Some(gen_) = log.generation else {
                return Err(Error::Corrupt);
            };
            VersionKey::Wal(gen_.id, frame)
        }
    };
    Ok(Tag { page: id, version })
}

#[inline]
pub fn requested(p: &mut Pager, id: PageId, source: PageSource) -> Result<Tag, Error> {
    count_request(p)?;
    tag_for(p, id, source)
}

/// Slow path after a memo miss: resolves once straight to `Tag` and
/// records committed landings under `gen` when `gen != 0`, or editing
/// landings when `record_edit` is true.
pub fn fetch_miss_mode(
    p: &mut Pager,
    id: PageId,
    at: VisibilityAt,
    hint: ReadHint,
    gen_: u64,
    record_edit: bool,
) -> Result<Ticket, Error> {
    if matches!(p.phase, Phase::Poisoned) {
        return Err(Error::Io);
    }
    let tag = resolve_tag(p, id, at)?;
    count_request(p)?;
    let hit = match resident(&p.pool, tag) {
        Some(h) => {
            touch_frame(&mut p.pool, h.slot, hint);
            h
        }
        None => fill_resolved(p, tag, at, hint)?,
    };
    if record_edit {
        edit_memo_note(p, hit);
    } else if gen_ != 0 {
        memo_note(p, gen_, hit);
    }
    Ok(hit)
}

/// Slow path after a `memo_frame` miss (keeps the 5-arg signature for `exec.blood`).
pub fn fetch_miss(
    p: &mut Pager,
    id: PageId,
    at: VisibilityAt,
    hint: ReadHint,
    gen_: u64,
) -> Result<Ticket, Error> {
    fetch_miss_mode(p, id, at, hint, gen_, false)
}

#[inline]
pub fn fetch(p: &mut Pager, id: PageId, at: VisibilityAt, hint: ReadHint) -> Result<Ticket, Error> {
    let mut gen_ = 0u64;
    let mut record_edit = false;
    if matches!(at, VisibilityAt::Current) {
        if p.edits.heads.count != 0 {
            if p.fast_paths && matches!(p.phase, Phase::Editing) {
                if let Some(hit) = edit_memo_fetch(p, id.raw, hint)? {
                    return Ok(hit);
                }
                record_edit = true;
            }
        } else {
            gen_ = memo_gen(p);
            if let Some(hit) = memo_fetch(p, id.raw, gen_, hint)? {
                return Ok(hit);
            }
        }
    }
    fetch_miss_mode(p, id, at, hint, gen_, record_edit)
}

// ---- seek memo -------------------------------------------------------------
/// Everything source_of reads for a page with no private version. While two
/// keys are equal every page resolves to the same committed origin, and a
/// committed frame's bytes never change, so a remembered landing stays exact.
/// `base == 0` means no key is cached.
#[derive(Clone, Copy, Debug)]
pub struct OriginKey {
    pub snap: Epoch,
    pub main: Epoch,
    pub main_bytes: u64,
    pub extent: u64,
    pub visible: u64,
    pub base: u8,
    pub log: Epoch,
    pub frames: u32,
    pub pages: u32,
    pub shared: bool,
}

/// A page's frame under one memo generation. The incarnation names exactly
/// one assignment of the slot: eviction, reuse or a fork retires it.
#[derive(Clone, Copy, Debug)]
pub struct PageMemo {
    pub gen_: u64,
    pub page: u32,
    pub slot: u32,
    pub incarnation: Epoch,
}

/// The last leaf a rowid seek landed on, with the key interval every
/// divider on its path sends to it. Same pages, same descent.
#[derive(Clone, Copy, Debug)]
pub struct LeafMemo {
    pub gen_: u64,
    pub root: u32,
    pub page: u32,
    pub slot: u32,
    pub incarnation: Epoch,
    pub low: i64,
    pub high: i64,
}

#[derive(Debug)]
pub struct SeekMemo {
    pub key: OriginKey,
    // Zero is never current: a slot written under generation zero never hits.
    // Committed (`memo_gen`) and editing (`edit_gen`) generations are drawn
    // from this single strictly increasing counter so they never collide.
    pub gen_: u64,
    // Current-level page-to-frame generation valid only in `Phase.Editing`
    // for snapshot `edit_snap`. Every `set_head` clears the affected slot and
    // rollback/release/extent-change/begin/seal/clear/reset zero `edit_gen`.
    pub edit_gen: u64,
    pub edit_snap: Epoch,
    pub pages: Vec<PageMemo>,
    pub leaf: LeafMemo,
}

/// Direct-mapped page slots for a pool of `ceiling` frames: a power of two
/// from 16 to 1,024, so a small pool keeps a small memo.
pub fn memo_slots(ceiling: u32) -> u64 {
    let mut n = 16u64;
    while n < ceiling as u64 && n < 1024 {
        n *= 2;
    }
    n
}

#[inline]
pub fn next_memo_gen(m: &mut SeekMemo) -> u64 {
    if m.gen_ == u64::MAX {
        return 0;
    }
    m.gen_ += 1;
    m.gen_
}

/// What a speculative seek may change before its caller refuses the answer.
#[derive(Clone, Copy, Debug)]
pub struct SeekMark {
    pub requests: u64,
    pub leaf: LeafMemo,
}

#[inline]
pub fn seek_mark(p: &Pager) -> SeekMark {
    SeekMark {
        requests: p.requests,
        leaf: p.memo.leaf,
    }
}

/// Undo a refused seek, so the retry pays and remembers what it reads.
#[inline]
pub fn seek_undo(p: &mut Pager, m: SeekMark) {
    p.requests = m.requests;
    p.memo.leaf = m.leaf;
}

#[inline]
pub fn origin_key_eq(a: OriginKey, b: OriginKey) -> bool {
    a.snap.raw == b.snap.raw
        && a.main.raw == b.main.raw
        && a.main_bytes == b.main_bytes
        && a.extent == b.extent
        && a.visible == b.visible
        && a.base == b.base
        && a.log.raw == b.log.raw
        && a.frames == b.frames
        && a.pages == b.pages
        && a.shared == b.shared
}

#[inline]
pub fn origin_key(p: &Pager) -> Option<OriginKey> {
    if p.edits.heads.count != 0
        || matches!(p.phase, Phase::Opening)
        || matches!(p.phase, Phase::Poisoned)
    {
        return None;
    }
    if matches!(p.phase, Phase::Editing) && p.edits.live.is_none() {
        return None;
    }
    let mut key = OriginKey {
        snap: p.snap.id,
        main: p.snap.main_epoch,
        main_bytes: p.snap.main_bytes,
        extent: extent_pages(p.snap.head),
        visible: page_count(p),
        base: 0,
        log: Epoch { raw: 0 },
        frames: 0,
        pages: 0,
        shared: false,
    };
    match p.snap.base {
        Base::Virtual => {
            key.base = 1;
        }
        Base::Main => {
            key.base = 2;
        }
        Base::Recovered(_) => {
            key.base = 3;
        }
        Base::Wal(w) => {
            key.base = 4;
            if let Some(g) = w.generation {
                key.log = g.id;
            }
            key.frames = w.committed.frames;
            key.pages = w.committed.pages;
            key.shared = w.shared.is_some();
        }
    }
    Some(key)
}

/// Matches `origin_key_eq` for `.Main` and `.Wal` keys written whole by `origin_key`
/// (which zeroes `log`, `frames`, `pages`, and `shared` for `.Main`). Returns `false`
/// for unhandled bases (`0`, `1` `.Virtual`, `3` `.Recovered`) or any mismatch.
#[inline(always)]
pub fn memo_key_matches(p: &Pager, extent: u64, visible: u64) -> bool {
    let k = p.memo.key;
    if k.snap.raw != p.snap.id.raw
        || k.main.raw != p.snap.main_epoch.raw
        || k.main_bytes != p.snap.main_bytes
    {
        return false;
    }
    if k.extent != extent || k.visible != visible {
        return false;
    }
    if k.base == 2 && matches!(p.snap.base, Base::Main) {
        return true;
    }
    if k.base == 4
        && let Base::Wal(w) = p.snap.base
    {
        let log = match w.generation {
            Some(g) => g.id.raw,
            None => 0,
        };
        return k.log.raw == log
            && k.frames == w.committed.frames
            && k.pages == w.committed.pages
            && k.shared == w.shared.is_some();
    }
    false
}

pub fn memo_gen_slow(p: &mut Pager) -> u64 {
    if p.edits.heads.count == 0
        && matches!(p.phase, Phase::Editing)
        && let Some(live) = p.edits.live
        && {
            let extent = extent_pages(p.snap.head);
            memo_key_matches(p, extent, extent_pages(live))
        }
    {
        return p.memo.gen_;
    }
    let Some(key) = origin_key(p) else {
        return 0;
    };
    if p.memo.key.base == 0 || !origin_key_eq(p.memo.key, key) {
        let g = next_memo_gen(&mut p.memo);
        if g == 0 {
            p.memo.key.base = 0;
            return 0;
        }
        p.memo.key = key;
        return g;
    }
    p.memo.gen_
}

/// The current memo generation, or zero while a private version or an
/// unsettled phase makes resolution depend on more than the snapshot.
#[inline]
pub fn memo_gen(p: &mut Pager) -> u64 {
    if p.edits.heads.count == 0 && matches!(p.phase, Phase::Snapshot) && p.edits.live.is_none() {
        let extent = extent_pages(p.snap.head);
        if memo_key_matches(p, extent, extent) {
            return p.memo.gen_;
        }
    }
    memo_gen_slow(p)
}

#[inline]
pub fn memo_ticket(pool: &BufferPool, slot: u32, page: u32, incarnation: Epoch) -> Option<Ticket> {
    if slot as u64 >= pool.frames.len() as u64 {
        return None;
    }
    let Some(f) = pool.frames[slot as usize] else {
        return None;
    };
    if f.incarnation.raw != incarnation.raw
        || f.tag.page.raw != page
        || matches!(f.tag.version, VersionKey::Private(_))
    {
        return None;
    }
    Some(ticket_for(FrameId { raw: slot }, f))
}

#[inline]
pub fn memo_frame(p: &Pager, page: u32, gen_: u64) -> Option<Ticket> {
    let n = p.memo.pages.len() as u64;
    if gen_ == 0 || n == 0 {
        return None;
    }
    let m = p.memo.pages[(page as u64 & (n - 1)) as usize];
    if m.gen_ != gen_ || m.page != page {
        return None;
    }
    memo_ticket(&p.pool, m.slot, page, m.incarnation)
}

#[inline]
pub fn memo_fetch(
    p: &mut Pager,
    page: u32,
    gen_: u64,
    hint: ReadHint,
) -> Result<Option<Ticket>, Error> {
    let n = p.memo.pages.len() as u64;
    if gen_ == 0 || n == 0 {
        return Ok(None);
    }
    let m = p.memo.pages[(page as u64 & (n - 1)) as usize];
    if m.gen_ != gen_ || m.page != page {
        return Ok(None);
    }
    let slot = m.slot as u64;
    if slot >= p.pool.frames.len() as u64 {
        return Ok(None);
    }
    let Some(f) = p.pool.frames[slot as usize] else {
        return Ok(None);
    };
    if f.incarnation.raw != m.incarnation.raw
        || f.tag.page.raw != page
        || matches!(f.tag.version, VersionKey::Private(_))
    {
        return Ok(None);
    }
    count_request(p)?;
    if frame_needs_touch(f.heat, hint) {
        touch_frame_slow(&mut p.pool, FrameId { raw: m.slot }, hint);
    }
    Ok(Some(ticket_for(FrameId { raw: m.slot }, f)))
}

#[inline]
pub fn edit_memo_fetch(p: &mut Pager, page: u32, hint: ReadHint) -> Result<Option<Ticket>, Error> {
    let gen_ = p.memo.edit_gen;
    let n = p.memo.pages.len() as u64;
    if gen_ == 0 || n == 0 || p.memo.edit_snap.raw != p.snap.id.raw {
        return Ok(None);
    }
    let m = p.memo.pages[(page as u64 & (n - 1)) as usize];
    if m.gen_ != gen_ || m.page != page {
        return Ok(None);
    }
    let Some(live) = p.edits.live else {
        return Ok(None);
    };
    if page == 0 || page as u64 > extent_pages(live) {
        return Ok(None);
    }
    let slot = m.slot as u64;
    if slot >= p.pool.frames.len() as u64 {
        return Ok(None);
    }
    let Some(f) = p.pool.frames[slot as usize] else {
        return Ok(None);
    };
    if f.incarnation.raw != m.incarnation.raw || f.tag.page.raw != page {
        return Ok(None);
    }
    count_request(p)?;
    if frame_needs_touch(f.heat, hint) {
        touch_frame_slow(&mut p.pool, FrameId { raw: m.slot }, hint);
    }
    Ok(Some(ticket_for(FrameId { raw: m.slot }, f)))
}

pub fn ensure_memo_pages(p: &mut Pager) {
    if p.memo.pages.is_empty() {
        p.memo.pages = vec![
            PageMemo {
                gen_: 0,
                page: 0,
                slot: 0,
                incarnation: Epoch { raw: 0 }
            };
            memo_slots(p.pool.ceiling) as usize
        ];
    }
}

pub fn memo_note(p: &mut Pager, gen_: u64, t: Ticket) {
    if gen_ == 0 || matches!(t.tag.version, VersionKey::Private(_)) {
        return;
    }
    ensure_memo_pages(p);
    let n = p.memo.pages.len() as u64;
    let page = t.tag.page.raw;
    p.memo.pages[(page as u64 & (n - 1)) as usize] = PageMemo {
        gen_,
        page,
        slot: t.slot.raw,
        incarnation: t.incarnation,
    };
}

pub fn edit_memo_note(p: &mut Pager, t: Ticket) {
    if !p.fast_paths || !matches!(p.phase, Phase::Editing) || p.edits.live.is_none() {
        return;
    }
    if p.memo.edit_gen == 0 || p.memo.edit_snap.raw != p.snap.id.raw {
        let g = next_memo_gen(&mut p.memo);
        p.memo.key.base = 0;
        p.memo.edit_gen = g;
        p.memo.edit_snap = p.snap.id;
        if g == 0 {
            return;
        }
    }
    ensure_memo_pages(p);
    let n = p.memo.pages.len() as u64;
    let page = t.tag.page.raw;
    p.memo.pages[(page as u64 & (n - 1)) as usize] = PageMemo {
        gen_: p.memo.edit_gen,
        page,
        slot: t.slot.raw,
        incarnation: t.incarnation,
    };
}

#[inline]
pub fn edit_memo_drop(p: &mut Pager, page: u32) {
    let n = p.memo.pages.len() as u64;
    if n == 0 || p.memo.edit_gen == 0 {
        return;
    }
    p.memo.pages[(page as u64 & (n - 1)) as usize].gen_ = 0;
}

#[inline]
pub fn edit_memo_reset(p: &mut Pager) {
    p.memo.edit_gen = 0;
}

pub fn memo_reset_all(p: &mut Pager) {
    p.memo.edit_gen = 0;
    p.memo.key.base = 0;
    if !p.memo.pages.is_empty() {
        p.memo.pages = Vec::new();
    }
}

pub fn memo_after_resize(p: &mut Pager, shrank: bool) {
    p.memo.edit_gen = 0;
    if shrank {
        p.memo.key.base = 0;
        if p.memo.pages.len() as u64 > memo_slots(p.pool.ceiling) {
            p.memo.pages = Vec::new();
        }
    }
}

pub fn note_leaf(p: &mut Pager, gen_: u64, root: u32, t: Ticket, bounds: RowRange) {
    if gen_ == 0 || matches!(t.tag.version, VersionKey::Private(_)) {
        return;
    }
    p.memo.leaf = LeafMemo {
        gen_,
        root,
        page: t.tag.page.raw,
        slot: t.slot.raw,
        incarnation: t.incarnation,
        low: bounds.lo,
        high: bounds.hi,
    };
}

#[inline]
pub fn leaf_memo(p: &Pager, gen_: u64, root: u32, target: i64) -> Option<Ticket> {
    let m = p.memo.leaf;
    if gen_ == 0 || m.gen_ != gen_ || m.root != root || target < m.low || target > m.high {
        return None;
    }
    memo_ticket(&p.pool, m.slot, m.page, m.incarnation)
}

#[inline]
pub fn page_view(p: &Pager, hit: Ticket) -> Result<&[u8], Error> {
    if matches!(p.phase, Phase::Opening) || matches!(p.phase, Phase::Poisoned) {
        return Err(Error::Corrupt);
    }
    frame_view(&p.pool, hit)
}

pub fn page_into(p: &mut Pager, pgno: u32, out: &mut Bytes) -> Result<u64, Error> {
    out.clear();
    scan_into(p, PageId { raw: pgno }, out)?;
    if pgno == 1
        && let Some(head) = p.edits.live
    {
        encode_head(head, out)?;
    }
    Ok(usable(p))
}

/// A page-count budget is accepted only before the first request.
pub fn limit_frames(p: &mut Pager, count: u64) -> Result<(), Error> {
    if !matches!(p.phase, Phase::Snapshot) || p.requests != 0 || !p.pool.frames.is_empty() {
        return Err(Error::Transaction);
    }
    if count < 4 || count > 32768 {
        return Err(Error::ResourceLimit);
    }
    let g = p.pool.geometry;
    p.pool = pool_new(g, count * g.size)?;
    memo_reset_all(p);
    Ok(())
}

/// Admission certifies these two cardinalities before releasing the claim
/// vectors. The certificate is valid only for this exact, unedited snapshot.
/// A terminal lock page may occupy a group by itself, but owns no bit.
pub fn proof_totals(p: &Pager) -> (u64, u64) {
    if matches!(p.snap.head.extent, Extent::Virtual) {
        return (0, 0);
    }
    let n = extent_pages(p.snap.head);
    let gap = lock_page(p.pool.geometry);
    let claims = if n >= gap { n - 1 } else { n };
    let last = if n == gap { n - 1 } else { n };
    (
        claims,
        ((last + 32767) / 32768).min(p.work.limits.claim_blocks as u64),
    )
}

/// Sole proof completion seam. Check the observed edge count and actual
/// hot block allocation; neither SQL nor the probe retains the bitset.
pub fn close_admission(p: &mut Pager, a: &mut Admission) -> Result<(), Error> {
    if !proof_ready(p) {
        return Err(Error::Corrupt);
    }
    let (claims, blocks) = proof_totals(p);
    if a.claims.count != claims || p.work.bits.blocks.len() as u64 != blocks {
        return Err(Error::Corrupt);
    }
    p.io.proof_run = None;
    finish_claims(&mut p.work, &mut a.claims)?;
    check_lease(p)?;
    p.proof = Proof::Closed(p.lease.id, p.snap.id);
    p.observed.closed += 1;
    p.observed.claims += claims;
    Ok(())
}

pub fn admission_counts(p: &Pager) -> Result<(u64, u64, u64, u64), Error> {
    let Proof::Closed(lease, snap) = p.proof else {
        return Err(Error::Corrupt);
    };
    if lease != p.lease.id || snap != p.snap.id || !matches!(p.phase, Phase::Snapshot) {
        return Err(Error::Corrupt);
    }
    let (claims, blocks) = proof_totals(p);
    let mut leaves = 0u64;
    for i in 0..p.pool.frames.len() as u64 {
        if let Some(f) = p.pool.frames[i as usize] {
            let page = page_view(p, ticket_for(FrameId::of(i), f))?;
            let kind = page[page_header_off(f.tag.page.raw) as usize];
            if kind == PAGE_LEAF_TABLE || kind == PAGE_LEAF_INDEX {
                leaves += 1;
            }
        }
    }
    let windows =
        (p.pool.frames.len() as u64 * p.pool.geometry.size + WINDOW_BYTES - 1) / WINDOW_BYTES;
    Ok((windows, leaves, blocks, claims))
}

pub fn empty_evidence() -> Evidence {
    Evidence {
        coverage: Vec::new(),
        committed: Vec::new(),
        current: ClassWork::Same,
        trusted: false,
    }
}
