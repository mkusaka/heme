pub mod checkpoint;
pub use checkpoint::*;

use crate::*;

// Leaf: adoption, generation and frame batches, checkpoint and mode
// transitions. Every operation below is a locked contract.
//
// The log is never materialized: this leaf reads the payload it installs and
// the frame headers it must validate, and appends whole strides at the
// committed frontier only. Both paths reach the disk through the pager's
// locked seam (fd_io / write_exact / read_slot / slot_len) and the spine's
// stable / sync_parent, so no descriptor is re-derived here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogUse {
    Append,
    Keep,
    Retire,
}

#[derive(Clone, Copy, Debug)]
pub struct CheckpointResult {
    pub log: i64,
    pub installed: i64,
}

/// Whole strides staged per WAL write: bounded, independent of the batch.
pub const WW_BATCH_FRAMES: u64 = 64;

/// Salt mixer for a generation with no known prior header. A deterministic
/// seed is allowed because the truncation barrier, not the salt, is what makes
/// a repeated generation safe.
pub const WW_SALT_MIX: u64 = 0x9E37_79B9_7F4A_7C15;

// ---- coordinates, names and byte spans -------------------------------------
pub fn ww_log(p: &Pager) -> Result<WalState, Error> {
    let Base::Wal(log) = p.snap.base else {
        return Err(Error::Corrupt);
    };
    Ok(log)
}

pub fn ww_wal_path(p: &Pager) -> String {
    format!("{}-wal", p.files.path)
}

#[derive(Clone, Copy, Debug)]
pub enum WalOrigin {
    Created,
    Adopted,
}

/// Verify lease names, tolerating a newly appearing `-wal` on a named live
/// shared-WAL writer that has not yet attached `p.files.wal`.
pub fn check_lease_names_allow_new_wal(p: &Pager) -> Result<(), Error> {
    if matches!(p.phase, Phase::Poisoned) {
        return Err(Error::Io);
    }
    if matches!(p.lease.access, Access::SharedWriter) && can_adopt_live_wal(p) {
        if p.files.main.is_none() {
            return Err(Error::Io);
        }
        verify_writer_names(p)?;
        return Ok(());
    }
    check_lease_names(p)
}

#[derive(Clone, Copy, Debug)]
pub enum ParentVerify {
    Full,
    Pinned,
}

/// Drain the parent directory of `p.files.wal` and, on named leases, confirm
/// the directory still holds this database's WAL alongside its pinned siblings:
/// `.Full` (when the lease was not already `descriptor_pinned_wal` on entry)
/// delegates to `check_main_and_shm_names` to verify `main` and any held `-shm`,
/// while `.Pinned` skips `main` and requires `-shm` (failing `Busy` if absent).
/// That rejects directory swaps even when `-wal` is hard-linked to the
/// replacement directory, while preserving the descriptor-pinned-WAL
/// `main`-rename contract under `.Pinned`. Both mutable sidecars must still
/// show one link when the named parent-drain proof is granted.
pub fn sync_wal_parent(p: &Pager, verify: ParentVerify) -> Result<(), Error> {
    let Some(wal) = p.files.wal else {
        return Ok(());
    };
    sync_parent(&p.files.wal_name)?;
    if matches!(p.lease.scope, LeaseScope::Named) {
        match verify {
            ParentVerify::Full => check_main_and_shm_names(p, LinkPolicy::Single)?,
            ParentVerify::Pinned => {
                let Some(shm) = p.files.shm else {
                    return Err(Error::Busy);
                };
                check_name(&p.files.shm_name, shm, LinkPolicy::Single)?;
            }
        }
        check_name(&p.files.wal_name, wal, LinkPolicy::Single)?;
    };
    Ok(())
}

/// Create `-wal` exclusively, or adopt an existing distinct regular `-wal`
/// that a shared-WAL peer created concurrently while this writer held
/// `GUARD_WAL_WRITE_LOCK` (typically an empty 0-byte file opened with
/// `O_CREAT`; any residual tail bytes are drained in `adopt` and truncated to
/// zero in `write_generation` whenever `slot_len != 0`). On the created
/// path, stages the descriptor with `errdefer close_slot`, re-verifies
/// `check_main_and_shm_names`, and then confirms
/// `check_name(p.files.wal_name, created, .Single)` so neither a one-way swap nor a
/// swap-and-restore before `check_main_and_shm_names` (nor a concurrent
/// unlink/replace) can bind or write into another directory's `-wal`. Assigns
/// `p.files.wal` on both paths and returns whether it was created or adopted.
pub fn ww_create_or_adopt_wal(p: &mut Pager) -> Result<WalOrigin, Error> {
    match create_exclusive_file(&p.files.wal_name, LinkPolicy::Single) {
        Ok(created) => {
            let mut staged: Option<FileRef> = Some(created);
            let result: Result<_, Error> = (|| {
                if matches!(p.lease.scope, LeaseScope::Named) {
                    check_main_and_shm_names(p, LinkPolicy::Single)?;
                    check_name(&p.files.wal_name, created, LinkPolicy::Single)?;
                }
                p.files.wal = staged;
                Ok(WalOrigin::Created)
            })();
            if result.is_err() {
                close_slot(&mut staged);
            }
            result
        }
        Err(Error::Busy) => {
            if matches!(p.lease.access, Access::SharedWriter) && can_adopt_live_wal(p) {
                adopt_live_wal_sidecar(p)?;
                if p.files.wal.is_some() {
                    return Ok(WalOrigin::Adopted);
                }
            }
            Err(Error::Busy)
        }
        Err(e) => Err(e),
    }
}

pub fn ww_mix(seed: u64) -> u32 {
    ((seed ^ (seed >> 32)).wrapping_mul(WW_SALT_MIX) & 0xffff_ffff) as u32
}

/// The physical end of the committed prefix: one header plus whole strides.
pub fn ww_committed_end(log: WalState) -> Result<u64, Error> {
    if log.committed.frames == 0 {
        return Ok(WAL_HEADER_LEN);
    }
    let Some(gen_) = log.generation else {
        return Err(Error::Corrupt);
    };
    let stride = wal_stride(gen_.header)?;
    let frames = log.committed.frames as u64;
    if frames > (MAX_FILE_LEN - WAL_HEADER_LEN) / stride {
        return Err(Error::ResourceLimit);
    }
    Ok(WAL_HEADER_LEN + frames * stride)
}

// ---- the pager's locked descriptor seam ------------------------------------
pub fn ww_write_raw(raw: i32, at: u64, src: &[u8]) -> Result<(), Error> {
    if raw < 0 {
        return Err(Error::Io);
    }
    match fd_io(raw, |fd| write_exact(fd, at, src)) {
        Ok(_) => Ok(()),
        Err(e) => Err(e),
    }
}

pub fn ww_truncate_fd(fd: Fd, len: u64) -> Result<(), Error> {
    fs::truncate(fd, len).map_err(|e| io_to_err(&e))?;
    Ok(())
}

pub fn ww_truncate_raw(raw: i32, len: u64) -> Result<(), Error> {
    if raw < 0 {
        return Err(Error::Io);
    }
    match fd_io(raw, |fd| ww_truncate_fd(fd, len)) {
        Ok(_) => Ok(()),
        Err(e) => Err(e),
    }
}

/// One durable drain of one descriptor: the spine's sole stability seam.
pub fn ww_stable(raw: i32) -> Result<(), Error> {
    if raw < 0 {
        return Err(Error::Io);
    }
    match fd_io(raw, |fd| stable(fd)) {
        Ok(_) => Ok(()),
        Err(e) => Err(e),
    }
}

pub fn ww_write(p: &Pager, at: u64, src: &[u8]) -> Result<(), Error> {
    let Some(wal) = p.files.wal else {
        return Err(Error::Io);
    };
    ww_write_raw(wal.raw, at, src)
}

pub fn ww_cut(p: &Pager, len: u64) -> Result<(), Error> {
    let Some(wal) = p.files.wal else {
        return Err(Error::Io);
    };
    ww_truncate_raw(wal.raw, len)
}

pub fn ww_stable_main(p: &Pager) -> Result<(), Error> {
    let Some(main) = p.files.main else {
        return Err(Error::Io);
    };
    ww_stable(main.raw)
}

pub fn ww_stable_wal(p: &Pager) -> Result<(), Error> {
    let Some(wal) = p.files.wal else {
        return Err(Error::Io);
    };
    ww_stable(wal.raw)
}

pub fn ww_ordered(fd: Fd) -> Result<(), Error> {
    fs::sync(fd, SyncMode::Ordered).map_err(|e| io_to_err(&e))?;
    Ok(())
}

/// The commit drain. PRAGMA fullfsync defaults to OFF: drains with an ordered
/// flush (fdatasync on Linux, F_BARRIERFSYNC or fsync fallback on Darwin),
/// returning false so checkpoints still call ww_stable_wal before writing main.
/// ON uses ww_stable_wal (fsync on Linux, F_FULLFSYNC on Darwin) and returns true.
pub fn ww_commit_drain(p: &Pager, fullfsync: bool) -> Result<bool, Error> {
    if fullfsync {
        ww_stable_wal(p)?;
        return Ok(true);
    }
    let Some(wal) = p.files.wal else {
        return Err(Error::Io);
    };
    match fd_io(wal.raw, |fd| ww_ordered(fd)) {
        Ok(_) => Ok(false),
        Err(e) => Err(e),
    }
}

pub fn ww_resize_main(p: &Pager, len: u64) -> Result<(), Error> {
    let Some(main) = p.files.main else {
        return Err(Error::Io);
    };
    ww_truncate_raw(main.raw, len)
}

// ---- the private frame directory -------------------------------------------
pub fn ww_drop_dir(p: &mut Pager, d: Directory) -> Result<(), Error> {
    let mut gone = d;
    drop_dir(&mut p.work, &mut gone)
}

pub fn ww_drop_map(p: &mut Pager, map: PageLookup) -> Result<(), Error> {
    match map {
        PageLookup::Indexed(d) => ww_drop_dir(p, d),
        PageLookup::Replay(_) => Ok(()),
    }
}

// ---- adoption --------------------------------------------------------------
/// Take over an inherited log for use: drains and trims per the WAL order table.
pub fn adopt(p: &mut Pager, use_log: LogUse) -> Result<(), Error> {
    let base = ww_log(p)?;
    let pinned = descriptor_pinned_wal(p);
    // An adopted log changes no files here, and every caller checks its lease
    // before it writes (publish, checkpoint_run, or the checkpoint's own
    // verify_writer_names); a handoff or retirement proves every name.
    if (matches!(base.handoff, Handoff::Inherited) && !pinned) || matches!(use_log, LogUse::Retire)
    {
        if matches!(use_log, LogUse::Retire) {
            check_lease_names(p)?;
        } else {
            check_lease_names_allow_new_wal(p)?;
        }
    }
    if matches!(base.handoff, Handoff::Inherited) {
        // A foreign checkpointer may have left other pages volatile, so main
        // is drained before an inherited log's commits are built upon. An
        // empty log has nothing whose order main must precede (stock SQLite).
        if base.committed.frames != 0 {
            ww_stable_main(p)?;
        }
        let mut end = 0u64;
        if base.committed.frames != 0 {
            end = ww_committed_end(base)?;
        }
        // Re-check for a peer-created -wal on Keep (Append reaches ww_create_or_adopt_wal).
        if matches!(use_log, LogUse::Keep)
            && matches!(p.lease.access, Access::SharedWriter)
            && p.files.wal.is_none()
        {
            adopt_live_wal_sidecar(p)?;
        }
        let mut drained_empty = false;
        if p.files.wal.is_some() {
            let have = slot_len(p.files.wal)?;
            if base.committed.frames != 0 {
                // Never append at physical EOF by inference: the prefix must cover
                // every committed stride, and a torn suffix is trimmed to that end.
                if have < end {
                    return Err(Error::Truncated);
                }
                if have > end {
                    ww_cut(p, end)?;
                }
            }
            // The prefix is drained even at exact EOF.
            ww_stable_wal(p)?;
            drained_empty = have == 0;
        } else if matches!(use_log, LogUse::Append) {
            // Bind the missing name before the parent drain. Checkpoints
            // still drain absence and must never create a log.
            match ww_create_or_adopt_wal(p)? {
                WalOrigin::Created => {
                    drained_empty = true;
                }
                WalOrigin::Adopted => {
                    let have = slot_len(p.files.wal)?;
                    ww_stable_wal(p)?;
                    drained_empty = have == 0;
                }
            }
        }
        // Drain the parent directory whenever this adoption holds a WAL name
        // for Append or Keep: stat cannot prove directory-entry durability for
        // an existing file (such as a 0-byte remnant left after an earlier
        // sync_parent EIO), and Keep flips handoff to Adopted. Retire unlinks
        // the file and drains the parent in ww_retire_log.
        if !matches!(use_log, LogUse::Retire) {
            let verify = if pinned {
                ParentVerify::Pinned
            } else {
                ParentVerify::Full
            };
            if let Err(e) = sync_wal_parent(p, verify) {
                mark_wal_inherited(p, base);
                return Err(e);
            }
            let mut adopted = base;
            adopted.handoff = Handoff::Adopted;
            // The drain covers the committed prefix on this handle and generation;
            // mark .Empty only when exclusively created empty or drained at 0 bytes.
            match adopted.generation {
                Some(gen_) => {
                    adopted.stable = Durability::Through(gen_.id, adopted.committed.frames);
                }
                None => {
                    adopted.stable = if drained_empty {
                        Durability::Empty
                    } else {
                        Durability::Unknown
                    };
                }
            }
            p.snap.base = Base::Wal(adopted);
        }
    }
    if matches!(use_log, LogUse::Retire) {
        ww_retire_log(p)?;
    };
    Ok(())
}

/// Verified unlink of the adopted name and any idle index, then one parent
/// drain; the log's evidence is gone and the snapshot resumes as an ordinary
/// main-file base under a private guard (no index outlives WAL mode).
pub fn ww_retire_log(p: &mut Pager) -> Result<(), Error> {
    let name = ww_wal_path(p);
    let index = format!("{}-shm", p.files.path);
    let held = p.files.wal;
    let shm = p.files.shm;
    if shm.is_some() && !matches!(p.lease.guard, Guard::IdleLocked) {
        return Err(Error::Busy);
    }
    // Verify both sidecars before anything moves, checking `main` and the first
    // unlink target last (and re-checking `main` and `-shm` after removing `-wal`)
    // so directory swaps between checks cannot delete a replacement file. From
    // the first unlink on, a failure leaves names and slots disagreeing, so the
    // pager is close-only.
    let named = !matches!(p.lease.scope, LeaseScope::PrivateVolume);
    if let Some(f) = shm {
        if held.is_none()
            && named
            && let Some(main) = p.files.main
        {
            check_name(&p.files.path, main, LinkPolicy::AllowAliases)?;
        }
        check_name(&index, f, LinkPolicy::Single)?;
    }
    if let Some(wal) = held {
        if named && let Some(main) = p.files.main {
            check_name(&p.files.path, main, LinkPolicy::AllowAliases)?;
        }
        check_name(&name, wal, LinkPolicy::Single)?;
    }
    let result: Result<_, Error> = (|| {
        if held.is_some() {
            fs::remove(&name).map_err(|e| io_to_err(&e))?;
        }
        if let Some(f) = shm {
            if held.is_some() {
                if named && let Some(main) = p.files.main {
                    check_name(&p.files.path, main, LinkPolicy::AllowAliases)?;
                }
                check_name(&index, f, LinkPolicy::Single)?;
            }
            fs::remove(&index).map_err(|e| io_to_err(&e))?;
        }
        if held.is_some() || shm.is_some() {
            sync_parent(&name)?;
        }
        close_slot(&mut p.files.wal);
        if shm.is_some() {
            close_slot(&mut p.files.shm);
            p.files.made_shm = false;
            p.files.shm_rw = false;
            p.lease.guard = Guard::Private;
            p.idle_append = None;
        }
        p.snap.base = Base::Main;
        p.snap.main_epoch = tick(&mut p.clock)?;
        p.snap.main_bytes = slot_len(p.files.main)?;
        Ok(())
    })();
    if result.is_err() {
        p.phase = Phase::Poisoned;
    }
    result
}

/// A peer can publish nBackfill without syncing main, even after adoption.
/// Drain it before retiring the WAL and invalidate cached reads of old pages.
pub fn stabilize_backfill(p: &mut Pager) -> Result<(), Error> {
    ww_stable_main(p)?;
    p.snap.main_bytes = slot_len(p.files.main)?;
    p.snap.main_epoch = tick(&mut p.clock)?;
    Ok(())
}

/// An idle stock index held under the exclusive lock must not advertise a
/// stale header once this writer publishes or checkpoints (P11):
/// both 48-byte copies are zeroed so stock rebuilds from the log.
pub fn ww_invalidate_idle(p: &mut Pager) -> Result<(), Error> {
    if matches!(p.lease.guard, Guard::IdleLocked) {
        invalidate_idle(p)?;
    };
    Ok(())
}

// ---- generation ------------------------------------------------------------
/// Shared writers must hold tx_write_lock to fix the committed frontier.
/// True requires a fresh header; false keeps the current generation for append.
pub fn prepare_generation(p: &mut Pager, log: WalState, deadline: u64) -> Result<bool, Error> {
    if !matches!(p.lease.access, Access::SharedWriter) {
        return Ok(matches!(log.restart, Restart::NextAppend)
            || log.generation.is_none()
            || log.committed.frames == 0);
    }
    if !p.tx_write_lock {
        return Err(Error::Transaction);
    }
    if log.committed.frames != 0 {
        if read_shm_u32(p, GUARD_SHM_BACKFILL)? != log.committed.frames {
            return Ok(false);
        }
        return try_reset_backfilled(p, WalReset::Restart);
    }
    acquire_shm_lock_until(p, GUARD_WAL_READ_LOCK + 1, GUARD_SHM_READERS - 1, deadline)?;
    let result: Result<_, Error> = (|| {
        reset_index_for_generation(p)?;
        validate_shm_frontier(p, 0, 0, 0)?;
        Ok(true)
    })();
    release_shm_lock(p, GUARD_WAL_READ_LOCK + 1, GUARD_SHM_READERS - 1);
    result
}

pub fn begin_generation(p: &mut Pager) -> Result<(), Error> {
    check_lease(p)?;
    let cold = {
        let log = ww_log(p)?;
        let deadline = guard_deadline(p);
        prepare_generation(p, log, deadline)
    }?;
    if matches!(p.phase, Phase::Poisoned) {
        return Err(Error::Io);
    }
    if !cold {
        return Err(Error::Busy);
    }
    let _ = write_generation(p, HeaderDrain::Drain)?;
    Ok(())
}

#[derive(Clone, Copy, Debug)]
pub enum HeaderDrain {
    Drain,
    Defer,
}

/// The shared index, if present, already publishes zero frames. Drain the
/// truncation before writing any part of the next generation.
pub fn write_generation(p: &mut Pager, header: HeaderDrain) -> Result<Option<u64>, Error> {
    let mut log = ww_log(p)?;
    check_lease(p)?;
    let size = p.pool.geometry.size;
    if !page_size_valid(size) || size > 0xffff_ffff {
        return Err(Error::Corrupt);
    }
    let gen_id = tick(&mut p.clock)?;
    let index = if matches!(p.lease.guard, Guard::IdleLocked) {
        Some(zero_idle_index(p, None)?)
    } else {
        None
    };
    let old = log.generation;
    // Sequence and first salt wrap from a known header; a fresh log seeds them,
    // and a missing prior log seeds the first generation too.
    let big = match old {
        Some(gen_) => gen_.header.big_endian,
        None => false,
    };
    let seq = match old {
        Some(gen_) => gen_.header.checkpoint_seq.wrapping_add(1),
        None => 1,
    };
    let (_, seed) = fs::temp_seed("bsqlite-wal");
    let salt1 = match old {
        Some(gen_) => gen_.header.salt1.wrapping_add(1),
        None => ww_mix(seed ^ 0x2545_f491),
    };
    let salt2 = ww_mix(seed.wrapping_add(seq as u64).wrapping_add(0x5bd1_e995));
    let magic = if big { WAL_MAGIC_BIG } else { WAL_MAGIC_NATIVE };
    let mut raw = vec![0; WAL_HEADER_LEN as usize];
    store_u32_le(&mut raw, 0, magic.swap_bytes());
    store_u32_le(&mut raw, 4, WAL_VERSION.swap_bytes());
    store_u32_le(&mut raw, 8, (size as u32).swap_bytes());
    store_u32_le(&mut raw, 12, seq.swap_bytes());
    store_u32_le(&mut raw, 16, salt1.swap_bytes());
    store_u32_le(&mut raw, 20, salt2.swap_bytes());
    let sums = wal_cksum(&raw[..24], 0, 0, big);
    store_u32_le(&mut raw, 24, sums.0.swap_bytes());
    store_u32_le(&mut raw, 28, sums.1.swap_bytes());
    let hdr = WalHeader {
        page_size: size,
        checkpoint_seq: seq,
        salt1,
        salt2,
        cksum1: sums.0,
        cksum2: sums.1,
        big_endian: big,
    };
    let verify = if descriptor_pinned_wal(p) {
        ParentVerify::Pinned
    } else {
        ParentVerify::Full
    };
    let mut attached: Option<WalOrigin> = None;
    let mut need_parent_sync = false;
    if p.files.wal.is_none() {
        let origin = ww_create_or_adopt_wal(p)?;
        if matches!(origin, WalOrigin::Adopted) {
            log = ww_log(p)?;
        }
        attached = Some(origin);
        need_parent_sync = true;
    } else if matches!(log.handoff, Handoff::Inherited) {
        need_parent_sync = true;
    }
    if need_parent_sync
        && matches!(header, HeaderDrain::Defer)
        && let Err(e) = sync_wal_parent(p, verify)
    {
        mark_wal_inherited(p, log);
        return Err(e);
    }
    let mut touched_wal = false;
    let wrote = 'try_1: {
        // Only the adopted handle proves a stable zero: either an exclusive
        // creation (verified empty by create_exclusive_file), or a drained
        // empty inode. Never infer it just from stat.
        if !matches!(attached, Some(WalOrigin::Created)) {
            let have = match slot_len(p.files.wal) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            if have != 0 {
                touched_wal = true;
                match ww_cut(p, 0) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                match ww_stable_wal(p) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
            } else if !(matches!(log.handoff, Handoff::Adopted)
                && matches!(log.stable, Durability::Empty))
            {
                match ww_stable_wal(p) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
            }
        }
        touched_wal = true;
        match ww_write(p, 0, &raw) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        // Drain the header before the parent directory so the new directory
        // entry and 32-byte header flush in one journal commit while both are
        // still durable before any frame is written.
        if matches!(header, HeaderDrain::Drain) {
            match ww_stable_wal(p) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
        }
        if need_parent_sync && matches!(header, HeaderDrain::Drain) {
            match sync_wal_parent(p, verify) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
        }
        Ok(true)
    };
    if let Err(e) = wrote {
        if need_parent_sync {
            mark_wal_inherited(p, log);
        } else if touched_wal {
            let mut back = log;
            back.stable = Durability::Unknown;
            p.snap.base = Base::Wal(back);
        }
        return Err(e);
    }
    // Publish the new on-disk generation before dropping the old frame map:
    // the 32-byte header is already written, so a drop failure cannot leave
    // stale durability or generation state (or a half-freed map) installed.
    let old_map = log.map;
    let mut next = log;
    next.generation = Some(Generation {
        id: gen_id,
        header: hdr,
    });
    next.committed = Frontier {
        frames: 0,
        pages: 0,
        sum: Pair { a: 0, b: 0 },
    };
    next.map = PageLookup::Indexed(empty_directory(DirectoryKind::Frames));
    next.shared = None;
    next.handoff = Handoff::Adopted;
    next.stable = match header {
        HeaderDrain::Drain => Durability::Through(gen_id, 0),
        HeaderDrain::Defer => Durability::Unknown,
    };
    next.installed = Install::Unknown;
    next.restart = Restart::Continuing;
    p.snap.base = Base::Wal(next);
    let result: Result<_, Error> = (|| {
        ww_drop_map(p, old_map)?;
        Ok(index)
    })();
    if result.is_err() {
        ww_poison_wal(p);
    }
    result
}

// ---- frames ----------------------------------------------------------------
/// Append one complete frame to dst, continuing the checksum from prior.
pub fn append_frame(
    dst: &mut Bytes,
    g: Generation,
    prior: Pair,
    id: PageId,
    pages: u32,
    data: &[u8],
) -> Result<Pair, Error> {
    let h = g.header;
    let size = h.page_size;
    if id.raw == 0 || id.raw > FRAME_LIMIT || pages > FRAME_LIMIT {
        return Err(Error::Corrupt);
    }
    if !page_size_valid(size) || data.len() as u64 != size {
        return Err(Error::Corrupt);
    }
    if id.raw as u64 == (lock_page(Geometry { size, usable: size })) {
        return Err(Error::Corrupt);
    }
    dst.reserve((WAL_FRAME_HEADER_LEN + size) as usize);
    let id_be = id.raw.swap_bytes();
    let pages_be = pages.swap_bytes();
    dst.extend_from_slice(&id_be.to_le_bytes());
    dst.extend_from_slice(&pages_be.to_le_bytes());
    dst.extend_from_slice(&h.salt1.swap_bytes().to_le_bytes());
    dst.extend_from_slice(&h.salt2.swap_bytes().to_le_bytes());
    // Header words [0..8) then the whole page, in the generation's word order;
    // the stored pair is big-endian either way.
    let w0 = if h.big_endian { id.raw } else { id_be };
    let w1 = if h.big_endian { pages } else { pages_be };
    let h1 = prior.a.wrapping_add(w0).wrapping_add(prior.b);
    let h2 = prior.b.wrapping_add(w1).wrapping_add(h1);
    let all = wal_cksum(data, h1, h2, h.big_endian);
    let sum = Pair { a: all.0, b: all.1 };
    dst.extend_from_slice(&sum.a.swap_bytes().to_le_bytes());
    dst.extend_from_slice(&sum.b.swap_bytes().to_le_bytes());
    dst.extend_from_slice(data);
    Ok(sum)
}

/// Append the sealed batch at the committed frontier and meet the sync
/// policy. On success the WAL base holds the new frontier and map.
pub fn append_log(p: &mut Pager, batch: &Sealed, config: Settings) -> Result<Frontier, Error> {
    let sync = config.sync;
    check_batch(p, batch)?;
    let size = p.pool.geometry.size;
    if !page_size_valid(size) {
        return Err(Error::Corrupt);
    }
    let changed = batch.changed;
    let total = extent_pages(batch.to);
    if changed == 0 || changed > FRAME_LIMIT as u64 {
        return Err(Error::Corrupt);
    }
    if total == 0 || total > MAX_DB_PAGES || total > FRAME_LIMIT as u64 {
        return Err(Error::Corrupt);
    }
    let deadline = guard_deadline(p);
    let mut acquired = false;
    if matches!(p.lease.access, Access::SharedWriter) && !p.tx_write_lock {
        acquire_wal_write_lock_until(p, deadline)?;
        acquired = true;
    }
    let result: Result<_, Error> = (|| {
        let mut pre = ww_log(p)?;
        let shared = matches!(p.lease.access, Access::SharedWriter);
        // Validate the live index frontier under the write lock before adopt or
        // generation may write or truncate any WAL bytes.
        let prev_pub = if shared {
            let start_check = pre.committed.frames;
            let salt1: u32 = if start_check > 0 {
                match pre.generation {
                    Some(pregen) => pregen.header.salt1,
                    None => return Err(Error::Corrupt),
                }
            } else {
                0
            };
            let salt2: u32 = if start_check > 0 {
                match pre.generation {
                    Some(pregen) => pregen.header.salt2,
                    None => return Err(Error::Corrupt),
                }
            } else {
                0
            };
            Some(validate_shm_frontier_pub(p, start_check, salt1, salt2)?)
        } else {
            None
        };
        if shared && p.files.wal.is_none() {
            adopt_live_wal_sidecar(p)?;
            if p.files.wal.is_some() {
                pre = ww_log(p)?;
            }
        }
        // FULL and EXTRA run the trailing commit drain after writing the frames,
        // so defer the header flush to that drain; NORMAL/OFF keep draining it here.
        let header = if matches!(sync, SyncPolicy::Full | SyncPolicy::Extra) {
            HeaderDrain::Defer
        } else {
            HeaderDrain::Drain
        };
        if matches!(pre.handoff, Handoff::Inherited) {
            // When draining a brand-new generation header, let write_generation
            // create the log so header sync and parent dir sync share one journal flush.
            let use_log = if matches!(header, HeaderDrain::Drain)
                && p.files.wal.is_none()
                && pre.committed.frames == 0
            {
                LogUse::Keep
            } else {
                LogUse::Append
            };
            adopt(p, use_log)?;
        }
        let opened = ww_log(p)?;
        // A peer can finish backfill without changing our cached WAL header.
        // Recheck before appending: empty and safely reusable logs start at frame 1.
        let cold = prepare_generation(p, opened, deadline)?;
        if matches!(p.phase, Phase::Poisoned) {
            return Err(Error::Io);
        }
        // This hold's last append ended at this very frontier: the log ends there
        // and the index it held is zero at that length (IdleAppend).
        let mut zeroed: Option<u64> = None;
        if !cold
            && let Some(held) = p.idle_append
            && let Some(g) = opened.generation
            && held.gen_ == g.id
            && held.frames == opened.committed.frames
        {
            zeroed = Some(held.index);
        }
        p.idle_append = None;
        let index = if cold {
            write_generation(p, header)?
        } else if matches!(p.lease.guard, Guard::IdleLocked) {
            Some(zero_idle_index(p, zeroed)?)
        } else {
            None
        };
        if matches!(p.phase, Phase::Poisoned) {
            return Err(Error::Io);
        }
        let log = ww_log(p)?;
        let Some(gen_) = log.generation else {
            return Err(Error::Corrupt);
        };
        let stride = wal_stride(gen_.header)?;
        if stride != WAL_FRAME_HEADER_LEN + size {
            return Err(Error::Corrupt);
        }
        let start = log.committed.frames as u64;
        if start + changed > MAX_WAL_PAGES {
            return Err(Error::ResourceLimit);
        }
        let end = WAL_HEADER_LEN + (start + changed) * stride;
        if end > MAX_FILE_LEN {
            return Err(Error::ResourceLimit);
        }
        // The chain continues from the last COMMITTING frame and its checksum, never
        // from a checked uncommitted suffix: P08 overwrites that suffix instead.
        let prior = if start == 0 {
            Pair {
                a: gen_.header.cksum1,
                b: gen_.header.cksum2,
            }
        } else {
            log.committed.sum
        };
        let indexed = match log.map {
            PageLookup::Indexed(_) => true,
            PageLookup::Replay(_) => false,
        };
        let mut dir = match log.map {
            PageLookup::Indexed(d) => d,
            PageLookup::Replay(_) => empty_directory(DirectoryKind::Frames),
        };
        let off = WAL_HEADER_LEN + start * stride;
        let mut frames = start;
        let mut staged = 0u64;
        let mut written = 0u64;
        let mut last = prior;
        // The staging buffer and page list live on the pager between commits: no
        // allocation per commit once they have grown. A failure simply drops them.
        let mut buf = std::mem::take(&mut p.io.wal_buf);
        buf.clear();
        buf.reserve((changed.min(WW_BATCH_FRAMES) * stride) as usize);
        let mut frame_pages = if shared {
            let mut fp = std::mem::take(&mut p.io.frame_pages);
            fp.clear();
            fp.reserve(changed as usize);
            fp
        } else {
            Vec::new()
        };
        let mut it = dirty_scan(p, batch)?;
        loop {
            let Some(page) = next_dirty(p, batch, &mut it)? else {
                break;
            };
            let t = fetch(p, page, VisibilityAt::Current, ReadHint::Seek)?;
            // Nothing can evict the just-fetched frame before this borrow.
            let bytes = slot_bytes(&p.pool, t.slot);
            if bytes.len() as u64 != size {
                return Err(Error::Corrupt);
            }
            // Only the last frame names the commit size (walFrames); the rest are 0.
            let carry = if frames + 1 == start + changed {
                total as u32
            } else {
                0
            };
            last = append_frame(&mut buf, gen_, last, page, carry, bytes)?;
            if shared {
                frame_pages.push(page.raw);
            }
            frames += 1;
            staged += 1;
            // A hit, not a new key, when a page was already committed.
            if indexed {
                set_entry(
                    &mut p.work,
                    &mut dir,
                    page,
                    Some(Entry::Frame(WalFrame { raw: frames as u32 })),
                )?;
            }
            if staged == WW_BATCH_FRAMES {
                ww_write(p, off + written * stride, &buf)?;
                written += staged;
                staged = 0;
                buf.clear();
            }
        }
        if frames != start + changed {
            return Err(Error::Corrupt);
        }
        if !buf.is_empty() {
            ww_write(p, off + written * stride, &buf)?;
            written += staged;
            buf.clear();
        }
        let _ = std::mem::replace(&mut p.io.wal_buf, buf);
        if written != changed {
            return Err(Error::Corrupt);
        }
        // Inherited logs are trimmed in adopt and new generations truncate to zero;
        // only the first warm commit of a newly entered IdleLocked hold needs to
        // trim a tail left past the adopted frontier while shared.
        if !cold && matches!(p.lease.guard, Guard::IdleLocked) && zeroed.is_none() {
            let have = slot_len(p.files.wal)?;
            if have > end {
                ww_cut(p, end)?;
            }
        }
        // One commit drain after the last frame. Under FULL/EXTRA, a fresh
        // generation's header rides on this drain too.
        // synchronous=OFF skips the drain like NORMAL; a later checkpoint still
        // drains the log before main changes.
        let mut drained = false;
        if !matches!(sync, SyncPolicy::Normal | SyncPolicy::Off) {
            drained = ww_commit_drain(p, config.fullfsync)?;
        }
        let committed = Frontier {
            frames: frames as u32,
            pages: total as u32,
            sum: last,
        };
        // Replay keeps an upper bound on distinct keys for reachable_pages.
        let prior_keys = match log.map {
            PageLookup::Indexed(_) => 0u64,
            PageLookup::Replay(k) => k,
        };
        let map = if indexed {
            PageLookup::Indexed(dir)
        } else {
            PageLookup::Replay((prior_keys + changed).min(total))
        };
        let mut next = log;
        next.committed = committed;
        next.map = map;
        next.shared = None;
        next.handoff = Handoff::Adopted;
        next.restart = Restart::Continuing;
        next.stable = if drained {
            Durability::Through(gen_.id, committed.frames)
        } else {
            Durability::Unknown
        };
        if shared {
            let prev_hint = if cold { None } else { prev_pub };
            let mapped = publish_index_frames_after(
                p,
                start as u32,
                gen_,
                committed,
                &frame_pages,
                prev_hint,
            )?;
            // Under the caller's write lock, the writer keeps the writer-locked pin
            // of the header it just wrote (refresh_writer_locked's state), instead of
            // taking a read mark only to hand it back at the statement boundary.
            let mut kept = false;
            if let Some(live) = mapped
                && !acquired
                && !p.read_lock_held
                && matches!(p.lease.guard, Guard::Live(_))
            {
                p.lease.guard = Guard::Live(live);
                p.wal_token = Some(live.published);
                kept = true;
            }
            // The commit is visible in the WAL index once the header copies are
            // published, and durable once the log is synced. A local re-pin is best
            // effort for transient Busy or non-poisoning errors, but a fault that
            // poisoned the pager (such as a stranded slot lock) must propagate so
            // no successor is installed and the connection stays close-only.
            let refreshed = if kept {
                true
            } else {
                match 'try_2: {
                    match repin_live_until(p, deadline) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    };
                    Ok(true)
                } {
                    Ok(v) => v,
                    Err(e) => {
                        if matches!(p.phase, Phase::Poisoned) {
                            return Err(e);
                        }
                        false
                    }
                }
            };
            if matches!(p.phase, Phase::Poisoned) {
                return Err(Error::Io);
            }
            if refreshed {
                match p.lease.guard {
                    Guard::Live(pin) => {
                        p.wal_token = Some(pin.published);
                    }
                    _ => {
                        p.wal_token = None;
                    }
                }
            } else {
                // Post-commit best effort: the commit is already published, so
                // discard sampling errors rather than aborting or poisoning.
                match sample_published(p) {
                    Ok(Some(pub_)) => {
                        p.wal_token = Some(pub_);
                    }
                    Ok(None) => {}
                    Err(_) => {}
                }
            }
        }
        if shared {
            let _ = std::mem::replace(&mut p.io.frame_pages, frame_pages);
        }
        p.snap.base = Base::Wal(next);
        if let Some(len) = index {
            p.idle_append = Some(IdleAppend {
                gen_: gen_.id,
                frames: committed.frames,
                index: len,
            });
        }
        Ok(committed)
    })();
    if acquired {
        release_wal_write_lock(p);
    }
    result
}

// ---- checkpoint ------------------------------------------------------------
/// Install one committed frame's page into main at its own address.
pub fn ww_copy_frame(
    wal: FileRef,
    main: i32,
    g: Geometry,
    page: PageId,
    f: WalFrame,
    buf: &mut Bytes,
) -> Result<(), Error> {
    let at = frame_offset(g, f)?;
    if at > MAX_FILE_LEN - WAL_FRAME_HEADER_LEN - g.size {
        return Err(Error::ResourceLimit);
    }
    read_slot(wal, at + WAL_FRAME_HEADER_LEN, g.size, buf)?;
    if buf.len() as u64 != g.size {
        return Err(Error::Truncated);
    }
    let off = (page.raw as u64 - 1) * g.size;
    ww_write_raw(main, off, buf)
}
