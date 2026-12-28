pub mod acquire;
pub mod pin;
pub use acquire::*;
pub use pin::*;

use crate::*;

/// SQLite advisory byte-range lock offsets (os_unix.c / os_win.c): the main
/// database's PENDING_BYTE..SHARED_LAST span and the -shm lock bytes.
pub const GUARD_LOCK_START: u64 = 0x4000_0000;

pub const GUARD_LOCK_LEN: u64 = 512;

/// Only Linux and macOS can coordinate writers through SQLite's shared WAL index.
pub fn shared_wal_supported() -> bool {
    matches!(target_os(), Os::Linux | Os::MacOs)
}

/// The 32 KiB WAL shared-memory index: two 48-byte header copies, nBackfill,
/// five read marks, the eight lock bytes and nBackfillAttempted (prefix 136).
pub const GUARD_SHM_REGION: u64 = 32_768;

pub const GUARD_SHM_MARKS: u64 = 100;

pub const GUARD_SHM_READERS: u64 = 5;

pub const GUARD_WAL_WRITE_LOCK: u64 = GUARD_SHM_MARKS + 4 * GUARD_SHM_READERS;

pub const GUARD_WAL_CKPT_LOCK: u64 = GUARD_WAL_WRITE_LOCK + 1;

pub const GUARD_WAL_RECOVER_LOCK: u64 = GUARD_WAL_WRITE_LOCK + 2;

pub const GUARD_WAL_READ_LOCK: u64 = GUARD_WAL_RECOVER_LOCK + 1;

pub const GUARD_SQLITE_SHM_DMS: u64 = GUARD_WAL_READ_LOCK + GUARD_SHM_READERS;

pub const GUARD_SHM_BACKFILL: u64 = GUARD_SHM_MARKS - 4;

pub const GUARD_SHM_ATTEMPTED: u64 = GUARD_SQLITE_SHM_DMS;

pub const GUARD_SHM_PREFIX: u64 = GUARD_SQLITE_SHM_DMS + 8;

pub const GUARD_MARK_UNUSED: u32 = 0xffff_ffff;

/// Adopt the main and sidecar slots into f as they are acquired. The caller
/// always closes f, including any partially populated error path.
pub fn pin_files_in(
    f: &mut Files,
    access: Access,
    shared_open: bool,
) -> Result<(Guard, MainLock), Error> {
    let path = &f.path.clone();
    let main_st = regular_stat(path)?;
    if main_st.is_none() {
        return Ok((guard_pin_absent(f, path, access)?, MainLock::None));
    }
    let Some(pre) = main_st else {
        return Err(Error::Io);
    };
    let how = if matches!(access, Access::Reader) {
        OpenHow::Read
    } else {
        OpenHow::ReadWrite
    };
    let (main, main_rw) = guard_open_main(path, access, pre)?;
    f.main = Some(main);
    f.main_rw = main_rw;
    let lock_exclusive = matches!(access, Access::Exclusive) && !shared_open;
    match guard_try_main_lock(main.raw, lock_exclusive)? {
        MainLockTry::Acquired => {}
        MainLockTry::Busy => return Err(Error::Busy),
        MainLockTry::Lost => return Err(Error::Io),
    }
    let mut held = if lock_exclusive {
        MainLock::Exclusive
    } else {
        MainLock::Shared
    };
    let post = guard_verify_slot(main.raw, path, LinkPolicy::AllowAliases)?;
    if !same_regular_file(post, pre) {
        return Err(Error::Busy);
    }
    let journal = regular_stat(&f.journal_name)?;
    let wal = regular_stat(&f.wal_name)?;
    let shm = regular_stat(&f.shm_name)?;
    // An exclusive writer never opens an index it could not invalidate in
    // place, so that refusal comes before any judgment of the file's identity.
    // A shared writer or reader recovers any unowned crashed index from the
    // WAL under the exclusive DMS lock.
    if matches!(access, Access::Exclusive)
        && let Some(s) = shm
        && (s.len != 0 && s.len % GUARD_SHM_REGION != 0)
    {
        return Err(Error::Busy);
    }
    sidecars_distinct(pre, journal, wal, shm)?;
    if let Some(j) = journal {
        f.journal = Some(guard_open_existing(
            &f.journal_name,
            how,
            j,
            input_links(access),
        )?);
    }
    if let Some(w) = wal {
        f.wal = Some(guard_open_existing(
            &f.wal_name,
            how,
            w,
            input_links(access),
        )?);
    }
    if let Some(s) = shm {
        if matches!(access, Access::Exclusive) && !lock_exclusive {
            match guard_try_upgrade_main_exclusive(main.raw)? {
                MainUpgrade::Upgraded => {
                    held = MainLock::Exclusive;
                }
                MainUpgrade::Busy => return Err(Error::Busy),
                MainUpgrade::Lost => return Err(Error::Io),
            }
        }
        return Ok((guard_pin_shm(f, s, access)?, held));
    }
    Ok((Guard::Watch, held))
}

/// Called under the main lock, after the size sample, before any WAL scan.
pub fn settle_guard(p: &mut Pager, h: DbHeader, wal_bytes: u64) -> Result<(), Error> {
    if !matches!(p.lease.guard, Guard::Watch) {
        return Ok(());
    }
    if h.write_version == 1 && h.read_version == 1 && wal_bytes == 0 {
        // Under SHARED on main a rollback database cannot switch modes, and
        // there is no overlay to scan: this pin owns the whole file.
        p.lease.guard = Guard::Private;
        return Ok(());
    }
    if matches!(target_os(), Os::Windows) {
        return Ok(());
    }
    // Already holding the exclusive main lock proves sole ownership; calling
    // guard_main_alone would silently downgrade RangeExclusive to RangeShared.
    if matches!(p.main_lock, MainLock::Exclusive) {
        return Ok(());
    }
    let Some(main) = p.files.main else {
        return Err(Error::Io);
    };
    // A shared main owner may be using a missing or differently named index.
    // Only a standalone WAL can be scanned without a read mark: briefly
    // upgrade the shared main range to exclusive (proving no other owner) and
    // downgrade it again without an unlocked window.
    if !guard_main_alone(main.raw)? {
        return Err(Error::Busy);
    };
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IndexRights {
    ReadOnly,
    ReadWrite,
}

#[inline]
pub fn inspect_index(bytes: &[u8]) -> Result<Published, Error> {
    Ok(inspect_guard_index(bytes)?.published)
}

/// Validate the post-header words (`nBackfill`, `nBackfillAttempted`, and
/// `aReadMark[0] == 0`) of a `GUARD_SHM_PREFIX`-byte snapshot against `frame`,
/// returning `nBackfill`. Caller guarantees `bytes.len() >= GUARD_SHM_PREFIX`.
#[inline(always)]
pub fn inspect_index_tail(bytes: &[u8], frame: u32) -> Result<u32, Error> {
    let backfill = load_u32_le(bytes, GUARD_SHM_BACKFILL);
    let attempted = load_u32_le(bytes, GUARD_SHM_ATTEMPTED);
    if backfill > attempted || attempted > frame || load_u32_le(bytes, GUARD_SHM_MARKS) != 0 {
        return Err(Error::Busy);
    }
    Ok(backfill)
}

/// Validate and decode a `GUARD_SHM_PREFIX`-byte snapshot whose two 48-byte
/// header copies have already been verified equal by the caller. The leading
/// length check is defensive; current callers already guarantee it.
#[inline]
pub fn inspect_index_matched(bytes: &[u8]) -> Result<GuardIndex, Error> {
    if (bytes.len() as u64) < GUARD_SHM_PREFIX {
        return Err(Error::Busy);
    }
    if bytes[12] != 1 || bytes[13] > 1 {
        return Err(Error::Busy);
    }
    if load_u32_le(bytes, 0) != WAL_VERSION {
        return Err(Error::Busy);
    }
    let (x, y) = wal_cksum(&bytes[..40], 0, 0, false);
    if x != load_u32_le(bytes, 40) || y != load_u32_le(bytes, 44) {
        return Err(Error::Busy);
    }
    let frame = load_u32_le(bytes, 16);
    let pages = load_u32_le(bytes, 20);
    let raw_size = load_u16_le(bytes, 14) as u64;
    let size = if raw_size == 1 {
        MAX_PAGE_SIZE
    } else {
        raw_size
    };
    let backfill = inspect_index_tail(bytes, frame)?;
    // Recovery can leave szPage and nPage zero; a restart may instead retain
    // the preceding transaction's page size and count. Like SQLite's
    // walIndexTryHdr, aReadMark[1..4] are not range-checked here: a mark past
    // mxFrame is ignored by slot selection and checkpointing, and overwritten
    // when the slot is next claimed under its exclusive lock.
    if frame == GUARD_MARK_UNUSED
        || pages == 0xffff_ffff
        || (frame != 0 && pages == 0)
        || ((frame != 0 || size != 0) && !page_size_valid(size))
    {
        return Err(Error::Busy);
    }
    let published = Published {
        change: load_u32_le(bytes, 8),
        end: frame,
        pages,
        size,
        big: bytes[13] == 1,
        salt1: load_u32_be(bytes, 32),
        salt2: load_u32_be(bytes, 36),
        sum1: load_u32_le(bytes, 24),
        sum2: load_u32_le(bytes, 28),
    };
    Ok(GuardIndex {
        published,
        backfill,
    })
}

pub fn inspect_guard_index(bytes: &[u8]) -> Result<GuardIndex, Error> {
    if (bytes.len() as u64) < GUARD_SHM_PREFIX {
        return Err(Error::Busy);
    }
    // Both copied 48-byte headers must be initialized and identical; the
    // native checksum covers the first 40 bytes (never the two checksum words).
    // Read ordering against concurrent writers is enforced when sampling the
    // live index (see `guard_read_prefix`).
    if !(bytes[..48] == bytes[48..96]) {
        return Err(Error::Busy);
    }
    inspect_index_matched(bytes)
}

pub fn pin_live(fd: Fd, rights: IndexRights, name: &Option<Str>) -> Result<LivePin, Error> {
    let mut before = Bytes::new();
    let mut after = Bytes::new();
    let none = no_shm_maps();
    let mut none_scope = Scoped::new(none, drop_shm_maps);
    let none = &mut *none_scope;
    match guard_pin_live_keep(fd, rights, None, none, &mut before, &mut after, name)? {
        SlotPin::Pinned(pin) => Ok(pin),
        SlotPin::Lost => Err(Error::Io),
    }
}

/// Pin a live read mark while preserving an already-held physical slot lock
/// (if any). On retry only a provisional slot acquired by this attempt is
/// released; the caller's old slot lock stays intact until repin succeeds.
/// Answers `.Lost` without retrying when abandoning a provisional or upgraded
/// slot fails, leaving its lock held. `maps` holds at most one live view of
/// this very index (see [[ShmMap]]).
pub fn guard_pin_live_keep(
    fd: Fd,
    rights: IndexRights,
    keep: Option<u32>,
    maps: &[ShmMap],
    before: &mut Bytes,
    after: &mut Bytes,
    name: &Option<Str>,
) -> Result<SlotPin, Error> {
    let writable = matches!(rights, IndexRights::ReadWrite);
    // A commit can separate the two header copies at any read. Retry only the
    // sampling window, never a query.
    for _ in 0u64..16 {
        let sampled = guard_pin_sample(fd, writable, maps, before, after, keep, name);
        match sampled {
            Ok(SlotPin::Pinned(pin)) => return Ok(SlotPin::Pinned(pin)),
            Ok(SlotPin::Lost) => return Ok(SlotPin::Lost),
            Err(e) => {
                if !matches!(e, Error::Busy) {
                    return Err(e);
                }
            }
        }
    }
    Err(Error::Busy)
}

pub fn validate_pin(pin: LivePin, log: Rolling) -> Result<(), Error> {
    let pub_ = pin.published;
    if pub_.end == GUARD_MARK_UNUSED || pub_.pages == GUARD_MARK_UNUSED {
        return Err(Error::Busy);
    }
    if pin.backfill > pin.attempted || pin.attempted > pub_.end {
        return Err(Error::Busy);
    }
    if log.checked != pub_.end || log.committed.frames != pub_.end {
        return Err(Error::Busy);
    }
    match pin.slot {
        ReadSlot::Zero => {
            if pub_.end != 0 {
                return Err(Error::Busy);
            }
            return Ok(());
        }
        ReadSlot::Positive(slot, mark) => {
            if slot == 0 || slot >= GUARD_SHM_READERS as u32 {
                return Err(Error::Busy);
            }
            if mark == 0 || mark < pin.backfill || mark > pub_.end {
                return Err(Error::Busy);
            }
        }
    }
    // An older shared mark protects checkpoint progress. The actual snapshot
    // must still end on the exact published frame, never a valid later tail.
    let h = log.header;
    if h.page_size != pub_.size
        || h.big_endian != pub_.big
        || h.salt1 != pub_.salt1
        || h.salt2 != pub_.salt2
        || pub_.pages == 0
        || log.committed.pages != pub_.pages
        || log.sum != log.committed.sum
        || log.sum.a != pub_.sum1
        || log.sum.b != pub_.sum2
    {
        return Err(Error::Busy);
    };
    Ok(())
}

/// Whether both header copies of the held index already read zero.
pub fn idle_headers_zero(p: &mut Pager) -> Result<bool, Error> {
    let Some(shm) = p.files.shm else {
        return Ok(false);
    };
    let fd = Fd { raw: shm.raw };
    p.io.index.clear();
    match guard_append_fd(fd, 0, 96, &mut p.io.index) {
        Ok(_) => {}
        Err(Error::Busy) => return Ok(false),
        Err(e) => return Err(e),
    }
    let mut at = 0u64;
    while at < 96 {
        if le32(&p.io.index, at)? != 0 {
            return Ok(false);
        }
        at += 4;
    }
    Ok(true)
}

pub fn invalidate_idle(p: &mut Pager) -> Result<(), Error> {
    let _ = zero_idle_index(p, None)?;
    Ok(())
}

/// Answers the held index length; `zeroed` is the length at which this
/// hold's last append left both copies zero (IdleAppend).
pub fn zero_idle_index(p: &mut Pager, zeroed: Option<u64>) -> Result<u64, Error> {
    if !matches!(p.lease.guard, Guard::IdleLocked) {
        return Err(Error::Busy);
    }
    if !matches!(p.lease.access, Access::Exclusive) {
        return Err(Error::Busy);
    }
    let Some(shm) = p.files.shm else {
        return Err(Error::Busy);
    };
    // Cleared or not, the held index must still be one whole-region file: a
    // zero prefix of a truncated one is no index.
    let held = match fd_io(shm.raw, |fd| fs::stat_fd(fd)) {
        Ok(st) => st,
        Err(e) => return Err(io_to_err(&e)),
    };
    if held.file_id() != Some(shm.id) || held.len == 0 || held.len % GUARD_SHM_REGION != 0 {
        return Err(Error::Busy);
    }
    let pinned = descriptor_pinned_wal(p);
    // A pinned file was admitted with one link. Zero can mean it has since
    // been unlinked; preserve that descriptor-only lease, but never clear
    // an index with a known additional name. Named proofs still require one.
    if held.nlink != 1 && !(pinned && held.nlink == 0) {
        return Err(Error::Io);
    }
    // A commit after the first finds both copies already zero: no read when
    // this hold left them so at this length, otherwise one read, no write.
    if let Some(len) = zeroed
        && len == held.len
    {
        return Ok(held.len);
    }
    if idle_headers_zero(p)? {
        return Ok(held.len);
    }
    // A descriptor-pinned lease clears the index it holds, as stock SQLite
    // does; any other proves the names first.
    if !pinned {
        guard_verify_names(&p.files, LinkPolicy::Single)?;
        let got = guard_verify_slot(shm.raw, &p.files.shm_name, LinkPolicy::Single)?;
        if got.file_id() != Some(shm.id) || got.len == 0 || got.len % GUARD_SHM_REGION != 0 {
            return Err(Error::Busy);
        }
    }
    // Copy 1 at offset 48 goes first, then copy 0 at offset 0; nBackfill, the
    // marks and the locks stay. Reuse the index buffer idle_headers_zero sized.
    p.io.index.clear();
    p.io.index.resize(48, 0);
    let fd = Fd { raw: shm.raw };
    guard_write_exact(fd, 48, &p.io.index)?;
    guard_write_exact(fd, 0, &p.io.index)?;
    Ok(held.len)
}

/// Recheck the entire sampled namespace under the index locks before a
/// mark write or idle invalidation. A different sidecar needs a fresh pin.
pub fn guard_verify_names_mode(
    f: &Files,
    allow_new_wal: bool,
    links: LinkPolicy,
) -> Result<(), Error> {
    let Some(main) = f.main else {
        return Err(Error::Busy);
    };
    check_name(&f.path, main, LinkPolicy::AllowAliases)?;
    if !allow_new_wal || f.wal.is_some() {
        check_slot(&f.wal_name, f.wal, links)?;
    }
    check_slot(&f.journal_name, f.journal, links)
}

pub fn guard_verify_names(f: &Files, links: LinkPolicy) -> Result<(), Error> {
    guard_verify_names_mode(f, false, links)
}

pub fn guard_lock_error(err: &IoError) -> Error {
    let eopnotsupp: i32 = if matches!(target_os(), Os::MacOs) {
        102
    } else {
        libc::ENOTSUP
    };
    match err.kind {
        IoKind::Denied | IoKind::WouldBlock => Error::Busy,
        IoKind::Other(code) => {
            if code == libc::EBUSY {
                Error::Busy
            } else if code == libc::ENOSYS || code == libc::ENOTSUP || code == eopnotsupp {
                Error::Unsupported
            } else {
                io_to_err(err)
            }
        }
        _ => io_to_err(err),
    }
}

/// Only contention is retryable; an unsupported GETLK is not evidence that a
/// live SQLite owner initialized the index.
pub fn guard_try_lock(fd: Fd, mode: FlockMode) -> Result<bool, Error> {
    if let Err(e) = fs::lock(fd, mode) {
        let err = guard_lock_error(&e);
        if matches!(err, Error::Busy) {
            return Ok(false);
        }
        return Err(err);
    }
    Ok(true)
}

pub fn guard_try_slot(raw: i32, mode: FlockMode) -> Result<bool, Error> {
    match fd_io(raw, |fd| guard_try_lock(fd, mode)) {
        Ok(value) => Ok(value),
        Err(e) => Err(e),
    }
}

pub fn guard_verify_slot(raw: i32, name: &str, links: LinkPolicy) -> Result<Stat, Error> {
    match fd_io(raw, |fd| verify_locked_path(name, fd, links)) {
        Ok(value) => Ok(value),
        Err(e) => Err(e),
    }
}

/// A reader opens the main file read-write when the filesystem allows it so
/// its shared main lock can be upgraded to exclusive for the alone probe; a
/// read-only or full filesystem falls back to a read descriptor.
pub fn guard_open_main(name: &str, access: Access, pre: Stat) -> Result<(FileRef, bool), Error> {
    if !matches!(access, Access::Reader) {
        return Ok((
            guard_open_existing(name, OpenHow::ReadWrite, pre, LinkPolicy::AllowAliases)?,
            true,
        ));
    }
    let writable = match 'try_1: {
        Ok(Some(
            match guard_open_existing(name, OpenHow::ReadWrite, pre, LinkPolicy::AllowAliases) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            },
        ))
    } {
        Ok(v) => v,
        Err(Error::Io | Error::Full) => None,
        Err(e) => return Err(e),
    };
    if let Some(held) = writable {
        return Ok((held, true));
    }
    Ok((
        guard_open_existing(name, OpenHow::Read, pre, LinkPolicy::AllowAliases)?,
        false,
    ))
}

/// Open a sampled name, prove the pre-open, pinned and post-open identities
/// agree, then adopt the descriptor exactly once. Mutable sidecars must be
/// singly linked; main and read-only WAL/journal inputs may have aliases.
pub fn guard_open_existing(
    name: &str,
    how: OpenHow,
    pre: Stat,
    links: LinkPolicy,
) -> Result<FileRef, Error> {
    if !has_file_identity(pre) {
        return Err(Error::Io);
    }
    if matches!(links, LinkPolicy::Single) && pre.nlink != 1 {
        return Err(Error::Io);
    }
    let fd = match fs::open(name, how) {
        Ok(v) => v,
        Err(e) => {
            if matches!(e.kind, IoKind::NotFound) {
                return Err(Error::Busy);
            }
            return Err(io_to_err(&e));
        }
    };
    guard_adopt_existing(name, fd, pre, links)
}

/// Keep open failures separate from the identity and link proof: a reader
/// may decline an unavailable SHM handle, never a failed proof.
pub fn guard_adopt_existing(
    name: &str,
    fd: Fd,
    pre: Stat,
    links: LinkPolicy,
) -> Result<FileRef, Error> {
    let result: Result<_, Error> = (|| {
        let got = verify_locked_path(name, fd, links)?;
        if !same_regular_file(got, pre) {
            return Err(Error::Busy);
        }
        let Some(id) = got.file_id() else {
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MainLockTry {
    Acquired,
    Busy,
    Lost,
}

/// Darwin interlocks flock and OFD byte ranges in one vnode table, so the main
/// range alone blocks foreign whole-file owners there without self-conflicting.
/// Every other target still needs the whole-file ask.
pub fn guard_try_main_lock(raw: i32, exclusive: bool) -> Result<MainLockTry, Error> {
    let range = if exclusive {
        FlockMode::RangeExclusive {
            start: GUARD_LOCK_START,
            len: GUARD_LOCK_LEN,
        }
    } else {
        FlockMode::RangeShared {
            start: GUARD_LOCK_START,
            len: GUARD_LOCK_LEN,
        }
    };
    if !guard_try_slot(raw, range)? {
        return Ok(MainLockTry::Busy);
    }
    if !matches!(target_os(), Os::MacOs) {
        let whole = if exclusive {
            FlockMode::ExclusiveNonBlocking
        } else {
            FlockMode::SharedNonBlocking
        };
        let ok = match guard_try_slot(raw, whole) {
            Ok(v) => v,
            Err(e) => {
                if !guard_unlock_try(raw, GUARD_LOCK_START, GUARD_LOCK_LEN) {
                    return Ok(MainLockTry::Lost);
                }
                return Err(e);
            }
        };
        if !ok {
            if !guard_unlock_try(raw, GUARD_LOCK_START, GUARD_LOCK_LEN) {
                return Ok(MainLockTry::Lost);
            }
            return Ok(MainLockTry::Busy);
        }
    }
    Ok(MainLockTry::Acquired)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MainUpgrade {
    Upgraded,
    Busy,
    Lost,
}

pub fn guard_try_upgrade_main_exclusive(raw: i32) -> Result<MainUpgrade, Error> {
    if !guard_try_slot(
        raw,
        FlockMode::RangeExclusive {
            start: GUARD_LOCK_START,
            len: GUARD_LOCK_LEN,
        },
    )? {
        return Ok(MainUpgrade::Busy);
    }
    if !matches!(target_os(), Os::MacOs) {
        let ok = match guard_try_slot(raw, FlockMode::ExclusiveNonBlocking) {
            Ok(v) => v,
            Err(e) => {
                if !guard_restore_main_shared_raw(raw) {
                    return Ok(MainUpgrade::Lost);
                }
                return Err(e);
            }
        };
        if !ok {
            if !guard_restore_main_shared_raw(raw) {
                return Ok(MainUpgrade::Lost);
            }
            return Ok(MainUpgrade::Busy);
        }
    }
    Ok(MainUpgrade::Upgraded)
}

pub fn guard_try_downgrade_main_shared(raw: i32) -> Result<bool, Error> {
    if !matches!(target_os(), Os::MacOs) && !guard_try_slot(raw, FlockMode::SharedNonBlocking)? {
        return Ok(false);
    }
    guard_try_slot(
        raw,
        FlockMode::RangeShared {
            start: GUARD_LOCK_START,
            len: GUARD_LOCK_LEN,
        },
    )
}

pub fn guard_unlock_main(raw: i32) -> bool {
    let mut ok = true;
    if !matches!(target_os(), Os::MacOs) {
        let whole_ok = match guard_try_slot(raw, FlockMode::Unlock) {
            Ok(v) => v,
            Err(e) => {
                let _ = e;
                false
            }
        };
        if !whole_ok {
            ok = false;
        }
    }
    if !guard_unlock_try(raw, GUARD_LOCK_START, GUARD_LOCK_LEN) {
        ok = false;
    }
    ok
}

/// A missing database never gains a descriptor: only a real commit or a real
/// persistent mode change may create it. Sidecar precedence is SHM, journal, WAL.
pub fn guard_pin_absent(f: &mut Files, path: &str, access: Access) -> Result<Guard, Error> {
    if matches!(access, Access::SharedWriter) {
        return Err(Error::Busy);
    }
    if regular_stat(&f.shm_name)?.is_some() {
        return Err(Error::Busy);
    }
    let journal = regular_stat(&f.journal_name)?;
    let wal = regular_stat(&f.wal_name)?;
    // A creator appearing during the sidecar checks owns those bytes.
    if regular_stat(path)?.is_some() {
        return Err(Error::Busy);
    }
    if let Some(j) = journal
        && j.len != 0
    {
        return Err(Error::Unsupported);
    }
    if let Some(w) = wal
        && w.len != 0
    {
        return Err(Error::Corrupt);
    }
    if let Some(j) = journal
        && !has_file_identity(j)
    {
        return Err(Error::Io);
    }
    if let Some(w) = wal
        && !has_file_identity(w)
    {
        return Err(Error::Io);
    }
    if let Some(j) = journal
        && let Some(w) = wal
        && same_regular_file(j, w)
    {
        return Err(Error::Io);
    }
    let how = if matches!(access, Access::Reader) {
        OpenHow::Read
    } else {
        OpenHow::ReadWrite
    };
    if let Some(j) = journal {
        f.journal = Some(guard_open_existing(
            &f.journal_name,
            how,
            j,
            input_links(access),
        )?);
    }
    if let Some(w) = wal {
        f.wal = Some(guard_open_existing(
            &f.wal_name,
            how,
            w,
            input_links(access),
        )?);
    }
    Ok(Guard::Absent)
}

/// Adopt the index slot and prove whether an owner already keeps it live.
/// Claim an offline index while holding both GUARD_WAL_RECOVER_LOCK and an
/// exclusive DMS. Takes the write/recover span, verifies the pinned file
/// identity and leaves both locks held for attach_recover_shm; any failure
/// unlocks everything acquired here (including the recover lock).
pub fn guard_unlock_with_dms(raw: i32, start: u64, len: u64) {
    guard_unlock_raw(raw, start, len);
    guard_unlock_raw(raw, GUARD_SQLITE_SHM_DMS, 1);
}

pub fn guard_take_write_span(raw: i32, span: u64) -> Result<(), Error> {
    let result: Result<_, Error> = (|| {
        if !guard_try_slot(
            raw,
            FlockMode::RangeExclusive {
                start: GUARD_WAL_WRITE_LOCK,
                len: span,
            },
        )? {
            return Err(Error::Busy);
        };
        Ok(())
    })();
    if result.is_err() {
        guard_unlock_with_dms(raw, GUARD_WAL_RECOVER_LOCK, 1);
    }
    result
}

pub fn guard_claim_offline_index(
    raw: i32,
    name: &str,
    pre: Stat,
    span: u64,
) -> Result<Guard, Error> {
    guard_take_write_span(raw, span)?;
    let result: Result<_, Error> = (|| {
        let verified = guard_verify_slot(raw, name, LinkPolicy::Single)?;
        if !same_regular_file(verified, pre) || verified.len != pre.len {
            return Err(Error::Busy);
        }
        Ok(Guard::IdleLocked)
    })();
    if result.is_err() {
        guard_unlock_with_dms(raw, GUARD_WAL_WRITE_LOCK, span);
    }
    result
}

/// Enter first-owner recovery while holding GUARD_WAL_RECOVER_LOCK and an
/// exclusive DMS. Takes the write/recover span and proves main is alone;
/// failures release all locks, success hands them to attach_recover_shm.
pub fn guard_attach_first_index(
    p: &mut Pager,
    shm: FileRef,
    main: FileRef,
    size: u64,
    span: u64,
) -> Result<(), Error> {
    guard_take_write_span(shm.raw, span)?;
    p.shm_needs_sole_owner = Some(shm.id);
    guard_prove_main_alone(shm, main, span)?;
    attach_recover_shm(p, shm, size, true)
}

/// Prove no other owner holds a shared lock on main while already holding the
/// index write span and exclusive DMS. Failures release both index locks.
pub fn guard_prove_main_alone(shm: FileRef, main: FileRef, span: u64) -> Result<(), Error> {
    // A live SQLite connection holds the DMS whenever it holds main, so a
    // shared main owner without it may be using a missing or differently
    // named index: never build a second one beside it.
    let result: Result<_, Error> = (|| {
        if !guard_main_alone(main.raw)? {
            return Err(Error::Busy);
        };
        Ok(())
    })();
    if result.is_err() {
        guard_unlock_with_dms(shm.raw, GUARD_WAL_WRITE_LOCK, span);
    }
    result
}

/// Fail closed if an index candidate shares a device/inode identity with any
/// already-open database, WAL or rollback journal descriptor.
pub fn guard_shm_distinct(f: &Files, id: FileId) -> Result<(), Error> {
    if let Some(m) = f.main
        && m.id == id
    {
        return Err(Error::Io);
    }
    if let Some(w) = f.wal
        && w.id == id
    {
        return Err(Error::Io);
    }
    if let Some(j) = f.journal
        && j.id == id
    {
        return Err(Error::Io);
    };
    Ok(())
}

pub fn guard_shm_stat_distinct(f: &Files, st: Stat) -> Result<(), Error> {
    let Some(id) = st.file_id() else {
        return Err(Error::Io);
    };
    if !matches!(st.kind, FileKind::File) || st.nlink != 1 {
        return Err(Error::Io);
    }
    guard_shm_distinct(f, id)
}

/// An idle index holds an exclusive offline lock through the DMS and is never
/// trusted as a source; a live index joins the shared DMS and pins a real read
/// mark. Serializing first-owner detection and join under WAL_RECOVER_LOCK
/// keeps provisional openers from mutually validating a crashed index.
pub fn guard_pin_shm(f: &mut Files, pre: Stat, access: Access) -> Result<Guard, Error> {
    if matches!(target_os(), Os::Windows) && !matches!(access, Access::Exclusive) {
        return Err(Error::Busy);
    }
    if matches!(access, Access::Exclusive) && pre.len != 0 && pre.len % GUARD_SHM_REGION != 0 {
        return Err(Error::Busy);
    }
    guard_shm_stat_distinct(f, pre)?;
    let (shm, writable) = guard_open_shm(&f.shm_name, pre, access)?;
    f.shm = Some(shm);
    f.shm_rw = writable;
    let raw = shm.raw;
    let span: u64 = GUARD_SQLITE_SHM_DMS - GUARD_WAL_WRITE_LOCK;
    if matches!(access, Access::Exclusive) {
        // Never advertise a live participant from a new DMS owner, and never
        // write the index while a real owner has it live.
        if !guard_try_slot(
            raw,
            FlockMode::RangeExclusive {
                start: GUARD_WAL_WRITE_LOCK,
                len: span + 1,
            },
        )? {
            return Err(Error::Busy);
        }
        let got = guard_verify_slot(raw, &f.shm_name, LinkPolicy::Single)?;
        if !same_regular_file(got, pre) {
            return Err(Error::Busy);
        }
        if got.len != pre.len {
            return Err(Error::Busy);
        }
        return Ok(Guard::IdleLocked);
    }
    // A read-only index cannot serialize recovery or install a read mark.
    if !writable {
        return Err(Error::Busy);
    }
    match guard_join_shm_dms(f, raw, ShmIdentity::Stat(pre), input_links(access))? {
        ShmJoin::FirstOwner => guard_claim_offline_index(raw, &f.shm_name, pre, span),
        ShmJoin::Live(pin) => Ok(Guard::Live(pin)),
    }
}

#[derive(Clone, Copy, Debug)]
pub enum ShmIdentity {
    Stat(Stat),
    FileId(FileId),
}

#[derive(Clone, Copy, Debug)]
pub enum ShmJoin {
    /// Caller owns `GUARD_WAL_RECOVER_LOCK` and exclusive `GUARD_SQLITE_SHM_DMS`.
    FirstOwner,
    /// Joined shared `GUARD_SQLITE_SHM_DMS`, released `GUARD_WAL_RECOVER_LOCK`,
    /// and pinned a live read mark.
    Live(LivePin),
}

/// Serialize first-owner detection and live join under `WAL_RECOVER_LOCK` so
/// provisional openers never mutually validate a crashed index.
pub fn guard_join_shm_dms(
    f: &Files,
    raw: i32,
    expected: ShmIdentity,
    links: LinkPolicy,
) -> Result<ShmJoin, Error> {
    if !guard_try_slot(
        raw,
        FlockMode::RangeExclusive {
            start: GUARD_WAL_RECOVER_LOCK,
            len: 1,
        },
    )? {
        return Err(Error::Busy);
    }
    let mut recover_held = true;
    let result: Result<_, Error> = (|| {
        if guard_try_slot(
            raw,
            FlockMode::RangeExclusive {
                start: GUARD_SQLITE_SHM_DMS,
                len: 1,
            },
        )? {
            recover_held = false;
            return Ok(ShmJoin::FirstOwner);
        }
        if !guard_try_slot(
            raw,
            FlockMode::RangeShared {
                start: GUARD_SQLITE_SHM_DMS,
                len: 1,
            },
        )? {
            return Err(Error::Busy);
        }
        // Once shared DMS is held, upgrade our own OFD lock: success proves the
        // exclusive owner vanished (recover the crash remnant); Busy proves a live
        // shared owner. WAL_RECOVER_LOCK excludes every provisional opener, so the
        // only possible competing shared holder is a live already-recovered owner.
        if guard_try_slot(
            raw,
            FlockMode::RangeExclusive {
                start: GUARD_SQLITE_SHM_DMS,
                len: 1,
            },
        )? {
            recover_held = false;
            return Ok(ShmJoin::FirstOwner);
        }
        guard_unlock_raw(raw, GUARD_WAL_RECOVER_LOCK, 1);
        recover_held = false;
        guard_verify_names(f, links)?;
        let got = guard_verify_slot(raw, &f.shm_name, LinkPolicy::Single)?;
        match expected {
            ShmIdentity::Stat(pre) => {
                if !same_regular_file(got, pre) {
                    return Err(Error::Busy);
                }
            }
            ShmIdentity::FileId(id) => {
                if got.file_id() != Some(id) {
                    return Err(Error::Busy);
                }
            }
        }
        if got.len == 0 || got.len % GUARD_SHM_REGION != 0 {
            return Err(Error::Busy);
        }
        let pin = match fd_io(raw, |fd| {
            pin_live(fd, IndexRights::ReadWrite, &Some(f.shm_name.to_text()))
        }) {
            Ok(value) => value,
            Err(e) => return Err(e),
        };
        Ok(ShmJoin::Live(pin))
    })();
    if recover_held {
        guard_unlock_raw(raw, GUARD_WAL_RECOVER_LOCK, 1);
    }
    result
}

/// Even a reader needs a writable index for the recovery lock and read marks.
/// Fall back to a read-only probe only on an open error, never on a failed
/// identity or link proof. A caller cannot join using the probe.
pub fn guard_open_shm(name: &str, pre: Stat, access: Access) -> Result<(FileRef, bool), Error> {
    if !matches!(access, Access::Reader) {
        return Ok((
            guard_open_existing(name, OpenHow::ReadWrite, pre, LinkPolicy::Single)?,
            true,
        ));
    }
    if !has_file_identity(pre) || pre.nlink != 1 {
        return Err(Error::Io);
    }
    match fs::open(name, OpenHow::ReadWrite) {
        Ok(fd) => Ok((
            guard_adopt_existing(name, fd, pre, LinkPolicy::Single)?,
            true,
        )),
        Err(e) => {
            if matches!(e.kind, IoKind::NotFound) {
                return Err(Error::Busy);
            }
            let ro = fs::open(name, OpenHow::Read).map_err(|_| Error::Busy)?;
            Ok((
                guard_adopt_existing(name, ro, pre, LinkPolicy::Single)?,
                false,
            ))
        }
    }
}

pub const GUARD_EINTR_LIMIT: u64 = 128;

pub fn guard_is_eintr(err: &IoError) -> bool {
    match err.kind {
        IoKind::Other(code) => code == libc::EINTR,
        _ => false,
    }
}

/// Write all of `src` at `offset` on an fd-backed index, looping across short
/// writes and retrying `EINTR` (for layers such as `SimFs` that surface it
/// directly; `SystemFs` retries `EINTR` internally).
pub fn guard_write_exact(fd: Fd, offset: u64, src: &[u8]) -> Result<(), Error> {
    if offset > MAX_FILE_LEN || src.len() as u64 > MAX_FILE_LEN - offset {
        return Err(Error::ResourceLimit);
    }
    let mut done = 0u64;
    let mut retries = 0u64;
    while done < src.len() as u64 {
        let rest = &src[done as usize..src.len()];
        let step = fs::write_at(fd, offset + done, rest);
        match &step {
            Ok(n) => {
                if *n == 0 || *n > rest.len() as u64 {
                    return Err(Error::Io);
                }
                done += *n;
                retries = 0;
            }
            Err(e) => {
                if guard_is_eintr(e) && retries < GUARD_EINTR_LIMIT {
                    retries += 1;
                } else {
                    return Err(io_to_err(e));
                }
            }
        }
    }
    Ok(())
}

pub fn guard_write_u32(fd: Fd, at: u64, value: u32) -> Result<(), Error> {
    let mut b = Bytes::with_capacity(4);
    b.push_bytes(&value.to_le_bytes());
    guard_write_exact(fd, at, &b)
}

/// Best-effort restoration of a read-mark slot while the caller still holds
/// its exclusive range lock, so a partial write never leaves a torn word.
pub fn guard_restore_mark(fd: Fd, slot: u64, value: u32) {
    let _ = 'try_2: {
        match guard_write_u32(fd, GUARD_SHM_MARKS + slot * 4, value) {
            Ok(v) => v,
            Err(e) => break 'try_2 Err(e),
        };
        Ok(true)
    }
    .ok();
}

/// Read a shared-memory extent; a short index is contention, not a torn file.
pub fn guard_read_fd(fd: Fd, at: u64, n: u64, dst: &mut Bytes) -> Result<(), Error> {
    dst.clear();
    guard_append_fd(fd, at, n, dst)
}

#[derive(Clone, Copy, Debug)]
pub struct GuardIndex {
    pub published: Published,
    pub backfill: u32,
}

/// Append exactly `n` index bytes at `at` to `dst`; a short index is contention,
/// while `EINTR` is retried and genuine read errors propagate as `Error.Io`.
pub fn guard_append_fd(fd: Fd, at: u64, n: u64, dst: &mut Bytes) -> Result<(), Error> {
    if at > MAX_FILE_LEN || n > MAX_FILE_LEN - at {
        return Err(Error::ResourceLimit);
    }
    let base = dst.len() as u64;
    let mut retries = 0u64;
    while dst.len() as u64 - base < n {
        let done = dst.len() as u64 - base;
        let step = fs::read_at(fd, at + done, n - done, dst);
        match &step {
            Ok(got) => {
                if *got == 0 {
                    return Err(Error::Busy);
                }
                if *got > n - done || dst.len() as u64 - base - done != *got {
                    return Err(Error::Io);
                }
                retries = 0;
            }
            Err(e) => {
                if guard_is_eintr(e) && retries < GUARD_EINTR_LIMIT {
                    if dst.len() as u64 > base + done {
                        dst.resize((base + done) as usize, 0);
                    }
                    retries += 1;
                } else {
                    return Err(io_to_err(e));
                }
            }
        }
    }
    Ok(())
}

/// Whether a 4-byte word at `at` lies inside a `len`-byte map, without overflow.
pub fn word_fits(at: u64, len: u64) -> bool {
    at <= len && 4 <= len - at
}

/// The index word at `at`: one acquire load from a live map, else one read.
pub fn guard_word(fd: Fd, maps: &[ShmMap], at: u64, scratch: &mut Bytes) -> Result<u32, Error> {
    if !maps.is_empty() && word_fits(at, maps[0].len()) {
        return Ok(maps[0].load_u32_le(at));
    }
    guard_read_fd(fd, at, 4, scratch)?;
    le32(scratch, 0)
}

/// Read the `GUARD_SHM_PREFIX`-byte WAL-index prefix into `bytes`, failing
/// `.Busy` when the two 48-byte header copies do not match (or defensively if
/// a map is shorter than `GUARD_SHM_PREFIX`). On success,
/// `bytes.len() == GUARD_SHM_PREFIX` and `bytes[0..48]` equals `bytes[48..96]`.
pub fn guard_read_prefix(fd: Fd, maps: &[ShmMap], bytes: &mut Bytes) -> Result<(), Error> {
    // Writers publish offset 48 before offset 0; readers sample offset 0 before
    // offset 48 (ascending acquire loads on a live map, or two 48-byte reads on
    // a descriptor) so a torn update fails as Busy.
    if !maps.is_empty() {
        // Size the scratch once; a reused buffer keeps its prefix initialized.
        // No caller reads `bytes` after an error, so a Busy return need not restore it.
        if bytes.len() as u64 != GUARD_SHM_PREFIX {
            bytes.resize(GUARD_SHM_PREFIX as usize, 0);
        }
        let out = &mut bytes[..GUARD_SHM_PREFIX as usize];
        if shm_map_copy_out(&maps[0], 0, out) != GUARD_SHM_PREFIX {
            return Err(Error::Busy);
        }
        if !(out[..48] == out[48..96]) {
            return Err(Error::Busy);
        };
        Ok(())
    } else {
        bytes.clear();
        guard_append_fd(fd, 0, 48, bytes)?;
        guard_append_fd(fd, 48, 48, bytes)?;
        if !(bytes[..48] == bytes[48..96]) {
            return Err(Error::Busy);
        }
        guard_append_fd(fd, 96, GUARD_SHM_PREFIX - 96, bytes)
    }
}

pub fn guard_read_index(fd: Fd, maps: &[ShmMap], bytes: &mut Bytes) -> Result<GuardIndex, Error> {
    guard_read_prefix(fd, maps, bytes)?;
    inspect_index_matched(bytes)
}

#[derive(Clone, Copy, Debug)]
pub struct GuardMark {
    pub slot: u64,
    pub frame: u32,
}

#[derive(Clone, Copy, Debug)]
pub enum SlotTake {
    Taken(GuardMark),
    Miss,
    Lost,
}

#[derive(Clone, Copy, Debug)]
pub enum SlotPin {
    Pinned(LivePin),
    Lost,
}

/// Restore a slot lock after abandoning a failed claim: an upgraded old slot
/// goes back to a shared lock; a newly claimed slot is unlocked completely.
/// Answers false when the downgrade or unlock fails, leaving the lock held.
pub fn guard_abandon_slot(fd: Fd, slot: u64, keep: Option<u32>) -> bool {
    if let Some(kept) = keep
        && kept as u64 == slot
    {
        let restored = guard_try_lock(
            fd,
            FlockMode::RangeShared {
                start: GUARD_WAL_READ_LOCK + slot,
                len: 1,
            },
        );
        match restored {
            Ok(ok) => ok,
            Err(_) => false,
        }
    } else {
        let unlocked = fs::lock(
            fd,
            FlockMode::RangeUnlock {
                start: GUARD_WAL_READ_LOCK + slot,
                len: 1,
            },
        );
        unlocked.is_ok()
    }
}

/// Prefer an exact shared mark. A writable reader claims a free slot under its
/// exclusive lock, rechecks the header, writes the mark and downgrades without
/// an unlocked interval. With every positive slot held, share the newest
/// suitable older mark (a stricter backfill limit, not a lower snapshot end).
pub fn guard_take_slot(
    fd: Fd,
    maps: &[ShmMap],
    b: &[u8],
    frame: u32,
    writable: bool,
    keep: Option<u32>,
    name: &Option<Str>,
) -> Result<SlotTake, Error> {
    let first: u64 = if frame == 0 { 0 } else { 1 };
    let limit: u64 = if frame == 0 { 1 } else { GUARD_SHM_READERS };
    for i in first..limit {
        let n: u32 = le32(b, GUARD_SHM_MARKS + i * 4)?;
        if n == frame
            && guard_try_lock(
                fd,
                FlockMode::RangeShared {
                    start: GUARD_WAL_READ_LOCK + i,
                    len: 1,
                },
            )?
        {
            return Ok(SlotTake::Taken(GuardMark { slot: i, frame }));
        }
    }
    if frame == 0 || !writable {
        return Ok(SlotTake::Miss);
    }
    for i in 1..GUARD_SHM_READERS {
        let start: u64 = GUARD_WAL_READ_LOCK + i;
        if !guard_try_lock(fd, FlockMode::RangeExclusive { start, len: 1 })? {
            continue;
        }
        // A restart may have raced the first read. Never install a mark from a
        // different generation; the exclusive slot now bars reset.
        let mut current = Bytes::new();
        let read = guard_read_index(fd, maps, &mut current);
        if let Err(e) = read {
            if !guard_abandon_slot(fd, i, keep) {
                return Ok(SlotTake::Lost);
            }
            return Err(e);
        }
        let Ok(end) = read else {
            if !guard_abandon_slot(fd, i, keep) {
                return Ok(SlotTake::Lost);
            }
            return Err(Error::Busy);
        };
        if end.published.end != frame || !(b[..48] == current[..48]) {
            if !guard_abandon_slot(fd, i, keep) {
                return Ok(SlotTake::Lost);
            }
            return Ok(SlotTake::Miss);
        }
        let prev_mark = le32(&current, GUARD_SHM_MARKS + i * 4)?;
        let restore: u32 = if let Some(kept) = keep
            && kept as u64 == i
            && prev_mark <= end.published.end
        {
            prev_mark
        } else {
            GUARD_MARK_UNUSED
        };
        // At named admission the exclusive slot lock grants a new write.
        // A later repin of an admitted descriptor may outlive its old name.
        if let Some(path) = name
            && let Err(e) = verify_locked_path(path, fd, LinkPolicy::Single)
        {
            if !guard_abandon_slot(fd, i, keep) {
                return Ok(SlotTake::Lost);
            }
            return Err(e);
        }
        let wrote = 'try_3: {
            match guard_write_u32(fd, GUARD_SHM_MARKS + i * 4, end.published.end) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            Ok(true)
        };
        if let Err(e) = wrote {
            guard_restore_mark(fd, i, restore);
            if !guard_abandon_slot(fd, i, keep) {
                return Ok(SlotTake::Lost);
            }
            return Err(e);
        }
        let down = guard_try_lock(fd, FlockMode::RangeShared { start, len: 1 });
        match down {
            Ok(true) => {}
            Ok(false) => {
                guard_restore_mark(fd, i, restore);
                if !guard_abandon_slot(fd, i, keep) {
                    return Ok(SlotTake::Lost);
                }
                return Err(Error::Busy);
            }
            Err(e) => {
                guard_restore_mark(fd, i, restore);
                if !guard_abandon_slot(fd, i, keep) {
                    return Ok(SlotTake::Lost);
                }
                return Err(e);
            }
        }
        return Ok(SlotTake::Taken(GuardMark { slot: i, frame }));
    }
    // An exclusive claimant may still be holding the newest sampled
    // older slot. Try each eligible mark in descending order, not just
    // the first candidate. Sampling will recheck the selected word.
    let mut tried = 0u64;
    for _ in 1..GUARD_SHM_READERS {
        let mut best = GuardMark { slot: 0, frame: 0 };
        for i in 1..GUARD_SHM_READERS {
            if tried & (1 << i) != 0 {
                continue;
            }
            let n = le32(b, GUARD_SHM_MARKS + i * 4)?;
            if n < frame && n > best.frame {
                best = GuardMark { slot: i, frame: n };
            }
        }
        if best.slot == 0 {
            return Ok(SlotTake::Miss);
        }
        if guard_try_lock(
            fd,
            FlockMode::RangeShared {
                start: GUARD_WAL_READ_LOCK + best.slot,
                len: 1,
            },
        )? {
            return Ok(SlotTake::Taken(best));
        }
        tried |= 1 << best.slot;
    }
    Ok(SlotTake::Miss)
}
