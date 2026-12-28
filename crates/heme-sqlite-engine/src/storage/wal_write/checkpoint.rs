use crate::*;

/// Copy the newest committed version of each page whose frame lies in
/// (n_backfill, mx_safe] into main, with page 1 installed last. A full checkpoint
/// uses the resident map; a partial one scans the bounded frame range. Publishes
/// GUARD_SHM_ATTEMPTED after validating the target frame range and before
/// copying the first frame.
pub fn ww_backfill_safe(
    p: &mut Pager,
    log: WalState,
    gen_: Generation,
    n_backfill: u32,
    mx_safe: u32,
    buf: &mut Bytes,
) -> Result<(), Error> {
    let Some(wal) = p.files.wal else {
        return Err(Error::Io);
    };
    let Some(main) = p.files.main else {
        return Err(Error::Io);
    };
    let g = p.pool.geometry;
    let n = log.committed.pages as u64;
    if mx_safe > log.committed.frames {
        return Err(Error::Corrupt);
    }
    if mx_safe == log.committed.frames {
        write_shm_u32(p, GUARD_SHM_ATTEMPTED, mx_safe)?;
        match log.map {
            PageLookup::Indexed(d) => {
                let mut it = scan_dir(d);
                loop {
                    let Some((page, entry)) = next_entry(&mut p.work, d, &mut it)? else {
                        break;
                    };
                    let Entry::Frame(f) = entry else {
                        return Err(Error::Corrupt);
                    };
                    if page.raw == 1 || page.raw as u64 > n || f.raw <= n_backfill {
                        continue;
                    }
                    ww_copy_frame(wal, main.raw, g, page, f, buf)?;
                }
            }
            PageLookup::Replay(_) => {
                let gap = lock_page(g);
                for addr in 1..(n + 1) {
                    if addr == gap || addr == 1 {
                        continue;
                    }
                    let page = PageId { raw: addr as u32 };
                    match committed_frame(p, page)? {
                        Some(f) => {
                            if f.raw > n_backfill {
                                ww_copy_frame(wal, main.raw, g, page, f, buf)?;
                            }
                        }
                        None => {}
                    }
                }
            }
        }
        match committed_frame(p, PageId { raw: 1 })? {
            Some(f) => {
                if f.raw > n_backfill {
                    ww_copy_frame(wal, main.raw, g, PageId { raw: 1 }, f, buf)?;
                }
            }
            None => {}
        }
        return Ok(());
    }
    let mut latest = SecureMap::with_key(p.hash_key);
    let start = n_backfill as u64 + 1;
    let hi = mx_safe as u64;
    let mut frame = start;
    let mut hi_pages: u64 = 0;
    while frame <= hi {
        let fh = frame_head(p, gen_.header, frame as u32)?;
        latest.insert(fh.page.raw, frame as u32);
        if frame == hi {
            hi_pages = fh.pages as u64;
        }
        if latest.len() > MAX_WAL_PAGES {
            return Err(Error::ResourceLimit);
        }
        frame += 1;
    }
    if hi_pages == 0 {
        return Err(Error::Corrupt);
    }
    write_shm_u32(p, GUARD_SHM_ATTEMPTED, mx_safe)?;
    let keys = &latest.keys;
    let vals = &latest.values;
    let mut one: Option<u32> = None;
    for i in 0..keys.len() as u64 {
        let page = keys[i as usize];
        let fr = vals[i as usize];
        if page == 1 {
            one = Some(fr);
            continue;
        }
        if page as u64 > hi_pages {
            continue;
        }
        ww_copy_frame(
            wal,
            main.raw,
            g,
            PageId { raw: page },
            WalFrame { raw: fr },
            buf,
        )?;
    }
    match one {
        Some(fr) => ww_copy_frame(
            wal,
            main.raw,
            g,
            PageId { raw: 1 },
            WalFrame { raw: fr },
            buf,
        ),
        None => Ok(()),
    }
}

/// P10: a log with no committed frame keeps its own tail, reports zeros and
/// never creates a name. TRUNCATE empties an existing log and drains it; a
/// failing TRUNCATE poisons the WAL.
pub fn ww_empty_checkpoint(p: &mut Pager, log: WalState, mode: Checkpoint) -> Result<(), Error> {
    if matches!(mode, Checkpoint::Truncate) {
        let result: Result<_, Error> = (|| {
            if p.files.wal.is_some() {
                let have = slot_len(p.files.wal)?;
                if have != 0 {
                    ww_cut(p, 0)?;
                    ww_stable_wal(p)?;
                }
            }
            ww_drop_map(p, log.map)?;
            let mut next = log;
            next.committed = Frontier {
                frames: 0,
                pages: 0,
                sum: Pair { a: 0, b: 0 },
            };
            next.map = PageLookup::Indexed(empty_directory(DirectoryKind::Frames));
            next.stable = Durability::Empty;
            next.restart = Restart::NextAppend;
            p.snap.base = Base::Wal(next);
            Ok(())
        })();
        if result.is_err() {
            ww_poison_wal(p);
        }
        return result;
    }
    if matches!(mode, Checkpoint::Restart) {
        let mut next = log;
        next.restart = Restart::NextAppend;
        p.snap.base = Base::Wal(next);
    };
    Ok(())
}

pub fn checkpoint_run(p: &mut Pager, mode: Checkpoint) -> Result<CheckpointResult, Error> {
    let outside = match p.snap.base {
        Base::Wal(_) => false,
        Base::Main => true,
        Base::Virtual => true,
        Base::Recovered(_) => true,
    };
    if outside {
        return Ok(CheckpointResult {
            log: -1,
            installed: -1,
        });
    }
    if !matches!(p.phase, Phase::Snapshot) || in_transaction(p) {
        return Err(Error::Transaction);
    }
    if !writer_access(p.lease.access) {
        return Err(Error::Transaction);
    }
    check_lease(p)?;
    adopt(p, LogUse::Keep)?;
    let log = ww_log(p)?;
    let frames = log.committed.frames;
    if frames != 0 || matches!(mode, Checkpoint::Truncate) {
        ww_invalidate_idle(p)?;
    }
    if frames == 0 {
        ww_empty_checkpoint(p, log, mode)?;
        return Ok(CheckpointResult {
            log: 0,
            installed: 0,
        });
    }
    let g = p.pool.geometry;
    let n = log.committed.pages as u64;
    if n == 0 || n > MAX_DB_PAGES || n > FRAME_LIMIT as u64 {
        return Err(Error::Corrupt);
    }
    let Some(gen_) = log.generation else {
        return Err(Error::Corrupt);
    };
    check_extent(p)?;
    let Some(wal) = p.files.wal else {
        return Err(Error::Io);
    };
    let Some(main) = p.files.main else {
        return Err(Error::Io);
    };
    // The log must be durable through this frontier before main changes:
    // NORMAL commits may have left their frames volatile.
    let mut log = log;
    if log.stable != Durability::Through(gen_.id, frames) {
        ww_stable_wal_or_poison(p)?;
        log.stable = Durability::Through(gen_.id, frames);
    }
    let want = n * g.size;
    let already_installed = log.installed == Install::Through(gen_.id, frames)
        && matches!(log.restart, Restart::NextAppend);
    if !already_installed {
        // Never leave a restartable or installed mark live while rewriting main:
        // if backfill fails before main drains, the next commit must keep -wal.
        if matches!(log.restart, Restart::NextAppend) || !matches!(log.installed, Install::Unknown)
        {
            let mut pending = log;
            pending.installed = Install::Unknown;
            pending.restart = Restart::Continuing;
            p.snap.base = Base::Wal(pending);
        }
        // The newest committed version of every address in ascending order, with
        // the effective page 1 last and no clean gap read.
        let mut buf = Bytes::new();
        match log.map {
            PageLookup::Indexed(d) => {
                let mut it = scan_dir(d);
                loop {
                    let Some((page, entry)) = next_entry(&mut p.work, d, &mut it)? else {
                        break;
                    };
                    let Entry::Frame(f) = entry else {
                        return Err(Error::Corrupt);
                    };
                    // Page 1 installs last, and a shrunk extent excludes high frames.
                    if page.raw == 1 || page.raw as u64 > n {
                        continue;
                    }
                    ww_copy_frame(wal, main.raw, g, page, f, &mut buf)?;
                }
            }
            PageLookup::Replay(_) => {
                let gap = lock_page(g);
                for addr in 1..(n + 1) {
                    if addr == gap || addr == 1 {
                        continue;
                    }
                    let page = PageId { raw: addr as u32 };
                    // A page with no committed frame is already current in main.
                    match committed_frame(p, page)? {
                        Some(f) => ww_copy_frame(wal, main.raw, g, page, f, &mut buf)?,
                        None => {}
                    }
                }
            }
        }
        match committed_frame(p, PageId { raw: 1 })? {
            Some(f) => ww_copy_frame(wal, main.raw, g, PageId { raw: 1 }, f, &mut buf)?,
            None => {}
        }
        if slot_len(p.files.main)? != want {
            ww_resize_main(p, want)?;
        }
        ww_stable_main(p)?;
    }
    // Until main is drained, -wal stays intact and serves every modified page;
    // only failures while advancing snapshot metadata or retiring -wal poison.
    let result: Result<_, Error> = (|| {
        if !already_installed {
            p.snap.main_bytes = want;
            p.snap.main_epoch = tick(&mut p.clock)?;
        }
        let mut next = log;
        next.installed = Install::Through(gen_.id, frames);
        next.restart = Restart::NextAppend;
        if matches!(mode, Checkpoint::Truncate) {
            // Installation is finished and drained; the log retires to a drained zero.
            ww_cut(p, 0)?;
            ww_stable_wal(p)?;
            ww_drop_map(p, log.map)?;
            next.committed = Frontier {
                frames: 0,
                pages: 0,
                sum: Pair { a: 0, b: 0 },
            };
            next.map = PageLookup::Indexed(empty_directory(DirectoryKind::Frames));
            next.stable = Durability::Empty;
            p.snap.base = Base::Wal(next);
            return Ok(CheckpointResult {
                log: 0,
                installed: 0,
            });
        }
        p.snap.base = Base::Wal(next);
        Ok(CheckpointResult {
            log: frames as u64 as i64,
            installed: frames as u64 as i64,
        })
    })();
    if result.is_err() {
        p.phase = Phase::Poisoned;
    }
    result
}

pub fn passive_index_current(p: &mut Pager, gen_: Generation, frames: u32) -> Result<bool, Error> {
    let Some(pub_) = sample_published(p)? else {
        return Ok(false);
    };
    Ok(pub_.salt1 == gen_.header.salt1 && pub_.salt2 == gen_.header.salt2 && pub_.end == frames)
}

pub fn ww_acquire_reader_locks(
    p: &mut Pager,
    lock0_held: &mut bool,
    span_held: &mut bool,
    deadline: u64,
) -> Result<(), Error> {
    if !*lock0_held {
        acquire_shm_lock_until(p, GUARD_WAL_READ_LOCK, 1, deadline)?;
        *lock0_held = true;
    }
    if !*span_held {
        acquire_shm_lock_until(p, GUARD_WAL_READ_LOCK + 1, GUARD_SHM_READERS - 1, deadline)?;
        *span_held = true;
    };
    Ok(())
}

pub fn ww_release_checkpoint_locks(
    p: &mut Pager,
    ckpt_held: bool,
    write_held: bool,
    lock0_held: bool,
    span_held: bool,
) {
    if span_held {
        release_shm_lock(p, GUARD_WAL_READ_LOCK + 1, GUARD_SHM_READERS - 1);
    }
    if lock0_held {
        release_shm_lock(p, GUARD_WAL_READ_LOCK, 1);
    }
    if write_held {
        release_shm_lock(p, GUARD_WAL_WRITE_LOCK, 1);
    }
    if ckpt_held {
        release_shm_lock(p, GUARD_WAL_CKPT_LOCK, 1);
    }
}

pub fn ww_poison_wal(p: &mut Pager) {
    p.phase = Phase::Poisoned;
    p.wal_token = None;
}

/// Drain already-published WAL frames before rewriting main, poisoning the
/// local pager on failure so a consumed writeback error is never retried.
pub fn ww_stable_wal_or_poison(p: &mut Pager) -> Result<(), Error> {
    if let Err(e) = ww_stable_wal(p) {
        ww_poison_wal(p);
        return Err(e);
    };
    Ok(())
}

pub fn ww_write_shm_mark(p: &Pager, slot: u64, mark: u32) -> Result<(), Error> {
    if let Err(e) = 'try_1: {
        match write_shm_u32(p, GUARD_SHM_MARKS + slot * 4, mark) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(true)
    } {
        let _ = 'try_2: {
            match write_shm_u32(p, GUARD_SHM_MARKS + slot * 4, GUARD_MARK_UNUSED) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            Ok(true)
        }
        .ok();
        return Err(e);
    };
    Ok(())
}

#[derive(Clone, Copy, Debug)]
pub enum WalReset {
    Restart,
    Truncate,
}

pub fn ww_reset_wal_after_ckpt(
    p: &mut Pager,
    next: &mut WalState,
    reset: WalReset,
) -> Result<(), Error> {
    let _ = reset_index_truncate(p)?;
    let cleaned = 'try_3: {
        if matches!(reset, WalReset::Truncate) {
            match ww_cut(p, 0) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            match ww_stable_wal(p) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
        }
        match ww_drop_map(p, next.map) {
            Ok(v) => v,
            Err(e) => break 'try_3 Err(e),
        };
        Ok(true)
    };
    if let Err(e) = cleaned {
        ww_poison_wal(p);
        return Err(e);
    }
    next.committed = Frontier {
        frames: 0,
        pages: 0,
        sum: Pair { a: 0, b: 0 },
    };
    next.map = PageLookup::Indexed(empty_directory(DirectoryKind::Frames));
    // Only .Truncate cut and drained -wal to zero; .Restart leaves old frames on disk.
    next.stable = if matches!(reset, WalReset::Truncate) {
        Durability::Empty
    } else {
        Durability::Unknown
    };
    next.restart = Restart::NextAppend;
    p.snap.base = Base::Wal(*next);
    Ok(())
}

/// PASSIVE is non-blocking on the checkpoint lock and reclaims read marks one
/// try-lock at a time; FULL/RESTART/TRUNCATE hold CKPT+WRITE and the read locks
/// across backfill, n_backfill update and truncation/reset.
pub fn checkpoint_shared_until(
    p: &mut Pager,
    mode: Checkpoint,
    deadline: u64,
) -> Result<CheckpointResult, Error> {
    let passive = matches!(mode, Checkpoint::Passive);
    release_read_lock(p);
    let mut ckpt_held = false;
    let mut write_held = false;
    let mut lock0_held = false;
    let mut span_held = false;
    let result: Result<_, Error> = (|| {
        if passive {
            if !try_shm_lock(p, GUARD_WAL_CKPT_LOCK, 1)? {
                let logn: i64 = match p.snap.base {
                    Base::Wal(w) => w.committed.frames as u64 as i64,
                    _ => -1,
                };
                let installed = read_shm_u32(p, GUARD_SHM_BACKFILL)?;
                return Ok(CheckpointResult {
                    log: logn,
                    installed: installed as u64 as i64,
                });
            }
            ckpt_held = true;
        } else {
            if p.tx_write_lock {
                if !try_shm_lock(p, GUARD_WAL_CKPT_LOCK, 1)? {
                    return Err(Error::Busy);
                }
            } else {
                acquire_shm_lock_until(p, GUARD_WAL_CKPT_LOCK, 1, deadline)?;
            }
            ckpt_held = true;
            if !p.tx_write_lock {
                acquire_shm_lock_until(p, GUARD_WAL_WRITE_LOCK, 1, deadline)?;
                write_held = true;
            }
        }
        // A checkpoint writes main and resets the log: once excluded, prove the
        // names are still ours, and again after every wait for readers.
        verify_writer_names(p)?;
        let _changed = refresh_writer_locked(p)?;
        adopt(p, LogUse::Keep)?;
        let log = ww_log(p)?;
        let frames = log.committed.frames;
        if frames == 0 {
            if matches!(mode, Checkpoint::Truncate) {
                ww_acquire_reader_locks(p, &mut lock0_held, &mut span_held, deadline)?;
                verify_writer_names(p)?;
                let _ = reset_index_truncate(p)?;
                ww_empty_checkpoint(p, log, mode)?;
                return Ok(CheckpointResult {
                    log: 0,
                    installed: 0,
                });
            }
            ww_empty_checkpoint(p, log, mode)?;
            return Ok(CheckpointResult {
                log: frames as u64 as i64,
                installed: frames as u64 as i64,
            });
        }
        let g = p.pool.geometry;
        let n = log.committed.pages as u64;
        if n == 0 || n > MAX_DB_PAGES || n > FRAME_LIMIT as u64 {
            return Err(Error::Corrupt);
        }
        let Some(gen_) = log.generation else {
            return Err(Error::Corrupt);
        };
        check_extent(p)?;
        let Some(_main) = p.files.main else {
            return Err(Error::Io);
        };
        if p.files.wal.is_none() {
            return Err(Error::Io);
        }
        // The log must be durable through this frontier before main changes:
        // NORMAL commits may have left their frames volatile.
        if log.stable != Durability::Through(gen_.id, frames) {
            ww_stable_wal_or_poison(p)?;
        }
        if !passive {
            ww_acquire_reader_locks(p, &mut lock0_held, &mut span_held, deadline)?;
            verify_writer_names(p)?;
        }
        let n_backfill = read_shm_u32(p, GUARD_SHM_BACKFILL)?;
        let mut mx_safe = frames;
        if passive {
            // Acquire reader slot 0 and prove the live generation/frontier still
            // matches the sampled WAL BEFORE writing aReadMark[1..4]. A writer may
            // have restarted the WAL to a shorter generation after our refresh.
            if !try_shm_lock(p, GUARD_WAL_READ_LOCK, 1)? {
                return Ok(CheckpointResult {
                    log: frames as u64 as i64,
                    installed: n_backfill as u64 as i64,
                });
            }
            lock0_held = true;
            if !passive_index_current(p, gen_, frames)? {
                return Ok(CheckpointResult {
                    log: frames as u64 as i64,
                    installed: n_backfill as u64 as i64,
                });
            }
            let mut safe = frames;
            for i in 1..GUARD_SHM_READERS {
                let y = read_shm_u32(p, GUARD_SHM_MARKS + i * 4)?;
                if safe > y {
                    if try_shm_lock(p, GUARD_WAL_READ_LOCK + i, 1)? {
                        let mark: u32 = if i == 1 { safe } else { GUARD_MARK_UNUSED };
                        let wrote = 'try_4: {
                            match ww_write_shm_mark(p, i, mark) {
                                Ok(v) => v,
                                Err(e) => break 'try_4 Err(e),
                            };
                            Ok(true)
                        };
                        release_shm_lock(p, GUARD_WAL_READ_LOCK + i, 1);
                        if let Err(e) = wrote {
                            return Err(e);
                        }
                        if matches!(p.phase, Phase::Poisoned) {
                            return Err(Error::Io);
                        }
                    } else {
                        safe = y;
                    }
                }
            }
            mx_safe = safe;
        } else {
            // Holding read locks 1..4 exclusively excludes every reader; reclaim
            // idle marks exactly as SQLite's walCheckpoint mark loop does.
            for i in 1..GUARD_SHM_READERS {
                let y = read_shm_u32(p, GUARD_SHM_MARKS + i * 4)?;
                if mx_safe > y {
                    ww_write_shm_mark(p, i, if i == 1 { mx_safe } else { GUARD_MARK_UNUSED })?;
                }
            }
        }
        if mx_safe > n_backfill {
            if passive && !passive_index_current(p, gen_, frames)? {
                return Ok(CheckpointResult {
                    log: frames as u64 as i64,
                    installed: n_backfill as u64 as i64,
                });
            }
            // ww_backfill_safe publishes GUARD_SHM_ATTEMPTED after validating the
            // target frame range and before copying the first frame; publish
            // n_backfill only after main is durable.
            let mut buf = Bytes::new();
            ww_backfill_safe(p, log, gen_, n_backfill, mx_safe, &mut buf)?;
            if mx_safe == frames {
                if passive && !passive_index_current(p, gen_, frames)? {
                    return Ok(CheckpointResult {
                        log: frames as u64 as i64,
                        installed: n_backfill as u64 as i64,
                    });
                }
                let want = n * g.size;
                if slot_len(p.files.main)? != want {
                    ww_resize_main(p, want)?;
                }
            }
            stabilize_backfill(p)?;
            write_shm_u32(p, GUARD_SHM_BACKFILL, mx_safe)?;
            if passive {
                return Ok(CheckpointResult {
                    log: frames as u64 as i64,
                    installed: mx_safe as u64 as i64,
                });
            }
            if mx_safe < frames {
                return Err(Error::Busy);
            }
        } else {
            if passive {
                return Ok(CheckpointResult {
                    log: frames as u64 as i64,
                    installed: n_backfill as u64 as i64,
                });
            }
            if mx_safe < frames {
                return Err(Error::Busy);
            }
        }
        let mut next = log;
        next.installed = Install::Through(gen_.id, frames);
        if matches!(mode, Checkpoint::Restart | Checkpoint::Truncate) {
            // SQLite RESTART resets the shared header (mxFrame 0, new salt) while preserving
            // WAL bytes; TRUNCATE additionally cuts and drains the WAL file to 0 bytes.
            let reset = if matches!(mode, Checkpoint::Truncate) {
                WalReset::Truncate
            } else {
                WalReset::Restart
            };
            ww_acquire_reader_locks(p, &mut lock0_held, &mut span_held, deadline)?;
            if mx_safe <= n_backfill {
                stabilize_backfill(p)?;
            }
            ww_reset_wal_after_ckpt(p, &mut next, reset)?;
            if matches!(reset, WalReset::Truncate) {
                return Ok(CheckpointResult {
                    log: 0,
                    installed: 0,
                });
            }
            return Ok(CheckpointResult {
                log: frames as u64 as i64,
                installed: mx_safe as u64 as i64,
            });
        }
        p.snap.base = Base::Wal(next);
        Ok(CheckpointResult {
            log: frames as u64 as i64,
            installed: mx_safe as u64 as i64,
        })
    })();
    ww_release_checkpoint_locks(p, ckpt_held, write_held, lock0_held, span_held);
    result
}

pub fn checkpoint_until(
    p: &mut Pager,
    mode: Checkpoint,
    deadline: u64,
) -> Result<CheckpointResult, Error> {
    let outside = match p.snap.base {
        Base::Wal(_) => false,
        Base::Main => true,
        Base::Virtual => true,
        Base::Recovered(_) => true,
    };
    if outside {
        return Ok(CheckpointResult {
            log: -1,
            installed: -1,
        });
    }
    if !matches!(p.phase, Phase::Snapshot) || in_transaction(p) {
        return Err(Error::Transaction);
    }
    if !writer_access(p.lease.access) {
        return Err(Error::Transaction);
    }
    check_lease(p)?;
    if matches!(p.lease.access, Access::SharedWriter) {
        return checkpoint_shared_until(p, mode, deadline);
    }
    let result = checkpoint_run(p, mode);
    match result {
        Ok(value) => Ok(value),
        Err(e) => Err(e),
    }
}

/// Serialize a checkpoint against writers/checkpointers and keep a WAL writer's
/// shared index header consistent after a truncation.
pub fn checkpoint(p: &mut Pager, mode: Checkpoint) -> Result<CheckpointResult, Error> {
    {
        let deadline = guard_deadline(p);
        checkpoint_until(p, mode, deadline)
    }
}

/// After a PASSIVE auto-checkpoint completed, try to truncate the already fully
/// backfilled WAL without waiting for any lock. Returns false on contention.
pub fn try_truncate_after_passive(p: &mut Pager) -> Result<bool, Error> {
    if !matches!(p.lease.access, Access::SharedWriter) || in_transaction(p) {
        return Ok(false);
    }
    release_read_lock(p);
    try_reset_backfilled(p, WalReset::Truncate)
}

/// Never wait for a checkpointer while holding WRITE. Even a reader at
/// mxFrame can still fetch WAL pages; slot zero only reads main.
pub fn try_reset_backfilled(p: &mut Pager, reset: WalReset) -> Result<bool, Error> {
    if matches!(p.phase, Phase::Poisoned) || p.read_lock_held {
        return Ok(false);
    }
    let mut ckpt_held = false;
    let mut write_held = false;
    let mut lock0_held = false;
    let mut span_held = false;
    let result: Result<_, Error> = (|| {
        if !try_shm_lock(p, GUARD_WAL_CKPT_LOCK, 1)? {
            return Ok(false);
        }
        ckpt_held = true;
        if !p.tx_write_lock {
            if !try_shm_lock(p, GUARD_WAL_WRITE_LOCK, 1)? {
                return Ok(false);
            }
            write_held = true;
        }
        if matches!(reset, WalReset::Truncate) {
            if !try_shm_lock(p, GUARD_WAL_READ_LOCK, 1)? {
                return Ok(false);
            }
            lock0_held = true;
        }
        if !try_shm_lock(p, GUARD_WAL_READ_LOCK + 1, GUARD_SHM_READERS - 1)? {
            return Ok(false);
        }
        span_held = true;
        // Once excluded, prove the names are still ours before resetting or truncating.
        verify_writer_names(p)?;
        let Some(cur) = sample_published(p)? else {
            return Ok(false);
        };
        let log = ww_log(p)?;
        if log.committed.frames == 0 || cur.end != log.committed.frames {
            return Ok(false);
        }
        let Some(gen_) = log.generation else {
            return Ok(false);
        };
        if cur.salt1 != gen_.header.salt1 || cur.salt2 != gen_.header.salt2 {
            return Ok(false);
        }
        let backfill = read_shm_u32(p, GUARD_SHM_BACKFILL)?;
        if backfill != cur.end {
            return Ok(false);
        }
        stabilize_backfill(p)?;
        let mut next = log;
        ww_reset_wal_after_ckpt(p, &mut next, reset)?;
        Ok(true)
    })();
    ww_release_checkpoint_locks(p, ckpt_held, write_held, lock0_held, span_held);
    result
}

/// SQLite `walClose` protocol on clean session close: when a writable
/// connection closes a named WAL database and no other connection (including a
/// read-only one) has it open, proved via non-blocking exclusive locks on main
/// and any `-shm` lock span, checkpoint committed frames into main, drain main,
/// and retire `-wal` and `-shm` while still holding the exclusive main lock.
/// Contention leaves both sidecars intact. A failure after acquiring exclusion
/// poisons `p` and leaves `-wal` intact (unless `ww_retire_log` already unlinked
/// it); if this connection created `-shm` (`made_shm`), `Pager.close` may still
/// unlink that connection's own unowned `-shm` via `retire_index`.
pub fn wal_close(p: &mut Pager) {
    if !matches!(p.phase, Phase::Snapshot) || in_transaction(p) {
        return;
    }
    if !matches!(p.lease.scope, LeaseScope::Named) || is_virtual(p) {
        return;
    }
    if !writer_access(p.lease.access) {
        return;
    }
    if !matches!(p.snap.base, Base::Wal(_)) {
        return;
    }
    let _ = wal_close_inner(p).ok();
}

pub fn wal_close_inner(p: &mut Pager) -> Result<(), Error> {
    if p.files.main.is_none() {
        return Ok(());
    }
    let mut upgraded = false;
    if matches!(p.lease.access, Access::SharedWriter) {
        release_tx_locks(p);
        if matches!(p.phase, Phase::Poisoned) || p.read_lock_held || p.tx_write_lock {
            return Ok(());
        }
        lock_shared_writer_exclusive_until(p, 0)?;
        upgraded = true;
    } else if !(matches!(p.lease.access, Access::Exclusive)
        && (matches!(p.lease.guard, Guard::IdleLocked)
            || (matches!(p.lease.guard, Guard::Watch | Guard::Private)
                && matches!(p.main_lock, MainLock::Exclusive)
                && p.files.shm.is_none())))
    {
        return Ok(());
    }
    let result: Result<_, Error> = (|| {
        if upgraded {
            // Verify names and refresh under exclusion before leaving SharedWriter
            // so contended closes skip I/O and peer commits are never dropped.
            check_main_and_shm_names(p, LinkPolicy::Single)?;
            let _ = refresh_writer_locked(p)?;
            if !matches!(p.snap.base, Base::Wal(_)) {
                return Err(Error::Busy);
            }
            enter_idle_locked(p);
        }
        check_lease_names(p)?;
        if p.files.wal.is_none() && p.files.shm.is_none() {
            return Ok(());
        }
        let _ = checkpoint_run(p, Checkpoint::Full)?;
        ww_retire_log(p)
    })();
    if result.is_err() {
        p.phase = Phase::Poisoned;
    }
    result
}

/// Auto-checkpoint runs a non-blocking PASSIVE (never sleeping or waiting on
/// busy_timeout). When the only participant is this connection, the fully
/// backfilled WAL is truncated without blocking so callers observe an empty log.
/// The commit is already published and installed, so non-poisoning `Busy` and
/// `Full` errors are ignored and retried later; poisoning errors (preserving
/// their typed `Error`) and all other errors such as `Io`, `Corrupt`, or
/// `Truncated` are propagated.
pub fn auto_checkpoint_after_commit(p: &mut Pager, cfg: Settings) -> Result<(), Error> {
    if !matches!(p.snap.base, Base::Wal(_)) || cfg.threshold == 0 || wal_pages(p) < cfg.threshold {
        return Ok(());
    }
    // An exclusive WAL owner has no reader to wait for: truncate outright.
    let mode = if matches!(p.lease.access, Access::Exclusive) {
        Checkpoint::Truncate
    } else {
        Checkpoint::Passive
    };
    let tried = {
        let deadline = guard_deadline(p);
        checkpoint_until(p, mode, deadline)
    };
    match tried {
        Ok(done) => {
            if done.log > 0
                && done.log == done.installed
                && let Err(e) = try_truncate_after_passive(p)
                && (matches!(p.phase, Phase::Poisoned) || !matches!(e, Error::Busy | Error::Full))
            {
                return Err(e);
            }
        }
        Err(e) => {
            if matches!(p.phase, Phase::Poisoned) || !matches!(e, Error::Busy | Error::Full) {
                return Err(e);
            }
        }
    }
    if matches!(p.phase, Phase::Poisoned) {
        return Err(Error::Io);
    };
    Ok(())
}

// ---- mode transitions ------------------------------------------------------
/// Rewrite both header version bytes through one real transaction, so the
/// rollback publisher owns the page-1 change and its journal.
pub fn ww_set_versions(p: &mut Pager, version: u8, cfg: Settings) -> Result<(), Error> {
    begin(p, Transaction::Auto)?;
    let mut h = header(p);
    h.write_version = version;
    h.read_version = version;
    edit_header(p, h)?;
    match seal(p)? {
        Some(batch) => publish(p, batch, cfg),
        None => Err(Error::Corrupt),
    }
}

/// DELETE to WAL: stabilize main, the log name and the parent, then the
/// header publication. An absent log is probed with our own O_EXCL empty file
/// that is drained, verified and removed again (P10, INTERFACE 1051), so no
/// log exists until the first actual commit; an inherited empty log stays
/// pinned, and an unexpected nonempty one is never silently removed.
pub fn ww_enable_wal(p: &mut Pager, cfg: Settings) -> Result<(), Error> {
    let name = ww_wal_path(p);
    // Refuse inherited data before creating any name.
    if slot_len(p.files.wal)? != 0 {
        return Err(Error::Corrupt);
    }
    // Hold the exclusive main lock across the probe and page 1 publication.
    // Otherwise a peer can adopt the empty probe and commit before unlink.
    uj_ensure_main(p)?;
    ww_stable_main(p)?;
    if p.files.wal.is_none() {
        ww_probe_wal(&name, sidecar_mode(p.files.main)?)?;
    } else {
        ww_stable_wal(p)?;
    }
    sync_parent(&name)?;
    // Rollback publication drains the empty log before arming (uj_settle_sidecars).
    ww_set_versions(p, 2, cfg)?;
    // With the probe gone this is the state a fresh open of a WAL-mode main
    // without a log reaches; a pinned empty log is already ours and stable.
    let mut next = empty_log();
    if p.files.wal.is_some() {
        next.handoff = Handoff::Adopted;
        next.stable = Durability::Empty;
    }
    p.snap.base = Base::Wal(next);
    Ok(())
}

/// Prove the log name can be drained without leaving one: create it fresh,
/// drain it, check it is still our empty file, then remove it.
pub fn ww_probe_wal(name: &str, mode: u32) -> Result<(), Error> {
    let fd = match fs::open_mode_os(name, OpenHow::CreateNew, mode) {
        Ok(v) => v,
        Err(e) => {
            if matches!(e.kind, IoKind::Exists) {
                return Err(Error::Busy);
            }
            return Err(io_to_err(&e));
        }
    };
    let _fd_guard = Scoped::new(fd, close_quiet);
    let drained = stable(fd);
    if verify_locked_path(name, fd, LinkPolicy::Single)?.len != 0 {
        return Err(Error::Busy);
    }
    fs::remove(name).map_err(|e| io_to_err(&e))?;
    if let Err(e) = drained {
        return Err(e);
    };
    Ok(())
}

pub fn ww_restore_after_mode_switch(p: &mut Pager, upgraded: bool, owned_write: bool) {
    if upgraded {
        // The exclusive upgrade may have been partial. Restore the shared WAL lease when
        // intact; otherwise release exclusive locks so no peer stays blocked behind failure.
        let restored = 'try_5: {
            match downgrade_wal_writer(p) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            Ok(true)
        }
        .is_ok();
        if !restored {
            p.phase = Phase::Poisoned;
            release_exclusive_guard(p);
        }
    } else if owned_write {
        release_wal_write_lock(p);
    }
}

pub fn change_mode(p: &mut Pager, to: MainMode, config: &mut Settings) -> Result<(), Error> {
    {
        let deadline = guard_deadline(p);
        change_mode_until(p, to, config, deadline)
    }
}

pub fn change_mode_until(
    p: &mut Pager,
    to: MainMode,
    config: &mut Settings,
    deadline: u64,
) -> Result<(), Error> {
    if matches!(p.phase, Phase::Poisoned) {
        return Err(Error::Io);
    }
    if !matches!(p.phase, Phase::Snapshot) || in_transaction(p) {
        return Err(Error::Transaction);
    }
    if !writer_access(p.lease.access) {
        return Err(Error::Transaction);
    }
    // Only an admitted snapshot or the virtual genesis may move sidecars or
    // rewrite the header; refuse before any file or snapshot state changes.
    if !vs_proven(p) && !vs_genesis(p) {
        return Err(Error::Transaction);
    }
    if matches!(p.lease.access, Access::SharedWriter) && p.files.wal.is_none() {
        adopt_live_wal_sidecar(p)?;
    }
    check_lease_names_allow_new_wal(p)?;
    if journal_mode(header(p)) == to {
        return Ok(());
    }
    let mut upgraded = false;
    let mut owned_write = false;
    if matches!(to, MainMode::Rollback) && matches!(p.lease.access, Access::SharedWriter) {
        if !p.tx_write_lock {
            acquire_wal_write_lock_until(p, deadline)?;
            owned_write = true;
        }
        // Refresh the snapshot under the write lock before upgrading to the
        // exclusive guard and truncating the WAL.
        let refreshed = 'try_6: {
            let _ = match refresh_writer_locked(p) {
                Ok(v) => v,
                Err(e) => break 'try_6 Err(e),
            };
            if !vs_proven(p) && !vs_genesis(p) {
                break 'try_6 Err(Error::Transaction);
            }
            Ok(true)
        };
        if let Err(e) = refreshed {
            if owned_write {
                release_tx_locks(p);
            }
            return Err(e);
        }
        let up = 'try_7: {
            match upgrade_shared_writer_until(p, deadline) {
                Ok(v) => v,
                Err(e) => break 'try_7 Err(e),
            };
            Ok(true)
        };
        if let Err(e) = up {
            if owned_write {
                release_tx_locks(p);
            }
            return Err(e);
        }
        upgraded = true;
    }
    let switched = 'try_8: {
        // Resolve a hot journal before any sidecar is created or any header
        // rewritten (INTERFACE 1051); a virtual genesis retires its leftover.
        if matches!(p.snap.base, Base::Recovered(_))
            || (matches!(p.snap.base, Base::Virtual) && p.files.journal.is_some())
        {
            match restore_hot(p) {
                Ok(v) => v,
                Err(e) => break 'try_8 Err(e),
            };
        }
        Ok(if journal_mode(header(p)) == to {
            false
        } else {
            if matches!(to, MainMode::Wal) {
                match ww_enable_wal(p, *config) {
                    Ok(v) => v,
                    Err(e) => break 'try_8 Err(e),
                };
                // Without a shared index the writer keeps its exclusive main lock.
                if shared_wal_supported() {
                    if config.exclusive {
                        match keep_wal_exclusive(p) {
                            Ok(v) => v,
                            Err(e) => break 'try_8 Err(e),
                        };
                    } else {
                        match downgrade_wal_writer(p) {
                            Ok(v) => v,
                            Err(e) => break 'try_8 Err(e),
                        };
                    }
                }
            } else {
                // WAL to DELETE: finish and drain a truncating checkpoint, verify and
                // unlink the prior log with its parent, then let rollback publication
                // set 1/1. Locks stay held across the whole transition.
                let _ = match checkpoint_until(p, Checkpoint::Truncate, deadline) {
                    Ok(v) => v,
                    Err(e) => break 'try_8 Err(e),
                };
                // Retirement unlinks the log and rebases the snapshot before 1/1 is
                // published: a failure anywhere in between leaves the pager close-only.
                let retired = 'try_9: {
                    match adopt(p, LogUse::Retire) {
                        Ok(v) => v,
                        Err(e) => break 'try_9 Err(e),
                    };
                    match ww_set_versions(p, 1, *config) {
                        Ok(v) => v,
                        Err(e) => break 'try_9 Err(e),
                    };
                    Ok(true)
                };
                if let Err(e) = retired {
                    p.phase = Phase::Poisoned;
                    break 'try_8 Err(e);
                }
            }
            true
        })
    };
    match switched {
        Err(e) => {
            ww_restore_after_mode_switch(p, upgraded, owned_write);
            Err(e)
        }
        Ok(false) => {
            ww_restore_after_mode_switch(p, upgraded, owned_write);
            Ok(())
        }
        Ok(true) => Ok(()),
    }
}
