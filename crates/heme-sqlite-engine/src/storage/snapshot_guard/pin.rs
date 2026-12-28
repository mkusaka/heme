use crate::*;

/// Sample nBackfill under the slot lock BEFORE the final header check: a newer
/// checkpointer may already have skipped pages whose frames lie past our end.
pub fn guard_pin_sample(
    fd: Fd,
    writable: bool,
    maps: &[ShmMap],
    before: &mut Bytes,
    after: &mut Bytes,
    keep: Option<u32>,
    name: &Option<Str>,
) -> Result<SlotPin, Error> {
    let idx = guard_read_index(fd, maps, before)?;
    let mark = match guard_take_slot(fd, maps, before, idx.published.end, writable, keep, name)? {
        SlotTake::Taken(m) => m,
        SlotTake::Miss => return Err(Error::Busy),
        SlotTake::Lost => return Ok(SlotPin::Lost),
    };
    let done = 'try_1: {
        let backfill: u32 = match guard_word(fd, maps, GUARD_SHM_BACKFILL, after) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        let attempted: u32 = match guard_word(fd, maps, GUARD_SHM_ATTEMPTED, after) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        match guard_read_prefix(fd, maps, after) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        let av = after;
        // `after[0..48]` matching the already-validated `before[0..48]` proves
        // all header fields and the checksum are identical, so only the
        // post-header words and slot mark need re-checking.
        if !(before[..48] == av[..48]) {
            break 'try_1 Err(Error::Busy);
        }
        let confirmed_backfill = match inspect_index_tail(av, idx.published.end) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        if load_u32_le(av, GUARD_SHM_MARKS + mark.slot * 4) != mark.frame
            || mark.frame < backfill
            || idx.backfill > backfill
            || backfill > confirmed_backfill
            || backfill > attempted
            || attempted > idx.published.end
        {
            break 'try_1 Err(Error::Busy);
        }
        let slot = if mark.slot == 0 {
            ReadSlot::Zero
        } else {
            ReadSlot::Positive(mark.slot as u32, mark.frame)
        };
        Ok(LivePin {
            published: idx.published,
            slot,
            backfill,
            attempted,
        })
    };
    match done {
        Ok(pin) => Ok(SlotPin::Pinned(pin)),
        Err(e) => {
            // `guard_take_slot` returns `.Taken` only with a shared lock held,
            // so a matching kept slot is already shared and needs no downgrade.
            let kept_same = matches!(keep, Some(kept) if kept as u64 == mark.slot);
            if !kept_same && !guard_abandon_slot(fd, mark.slot, keep) {
                return Ok(SlotPin::Lost);
            }
            Err(e)
        }
    }
}

/// Acquire a missing or crashed index and rebuild it from the log under the
/// exclusive DMS and all eight index locks, then leave it live with a shared
/// DMS and read mark. A racing creator's live index is joined instead.
pub fn attach_recover_shm(
    p: &mut Pager,
    shm: FileRef,
    size: u64,
    owns_locks: bool,
) -> Result<(), Error> {
    let raw = shm.raw;
    let span: u64 = GUARD_SQLITE_SHM_DMS - GUARD_WAL_WRITE_LOCK;
    if !owns_locks {
        if !guard_try_slot(
            raw,
            FlockMode::RangeExclusive {
                start: GUARD_SQLITE_SHM_DMS,
                len: 1,
            },
        )? {
            return Err(Error::Busy);
        }
        if !guard_try_slot(
            raw,
            FlockMode::RangeExclusive {
                start: GUARD_WAL_WRITE_LOCK,
                len: span,
            },
        )? {
            guard_unlock_raw(raw, GUARD_SQLITE_SHM_DMS, 1);
            return Err(Error::Busy);
        }
    }
    let prepared = 'try_2: {
        match guard_verify_names(&p.files, input_links(p.lease.access)) {
            Ok(v) => v,
            Err(e) => break 'try_2 Err(e),
        };
        match guard_recover(p, shm, size) {
            Ok(v) => v,
            Err(e) => break 'try_2 Err(e),
        };
        Ok(true)
    };
    if let Err(e) = prepared {
        guard_unlock_raw(raw, GUARD_WAL_WRITE_LOCK, span);
        guard_unlock_raw(raw, GUARD_SQLITE_SHM_DMS, 1);
        return Err(e);
    }
    p.files.recovered = true;
    // Release the write/recovery span first, then downgrade the exclusive DMS
    // to shared so another opener can join us while we pin a read mark.
    guard_unlock(raw, GUARD_WAL_WRITE_LOCK, span)?;
    if !guard_try_slot(
        raw,
        FlockMode::RangeShared {
            start: GUARD_SQLITE_SHM_DMS,
            len: 1,
        },
    )? {
        guard_unlock_raw(raw, GUARD_SQLITE_SHM_DMS, 1);
        return Err(Error::Busy);
    }
    check_name(&p.files.shm_name, shm, LinkPolicy::Single)?;
    let pin = match fd_io(raw, |fd| {
        pin_live(
            fd,
            IndexRights::ReadWrite,
            &Some(p.files.shm_name.to_text()),
        )
    }) {
        Ok(value) => value,
        Err(e) => return Err(e),
    };
    p.lease.guard = Guard::Live(pin);
    p.read_lock_held = true;
    p.shm_needs_sole_owner = None;
    Ok(())
}

/// A reader of a WAL database joins the SQLite 3.55.0 index protocol
/// (unixOpenSharedMemory, unixLockSharedMemory, walIndexRecover). A missing
/// index is created; a missing or idle one is rebuilt by the first opener under
/// the exclusive DMS and all eight index locks, then shared; a live one is
/// joined. Every path ends in a live read mark. A directory that cannot hold an
/// index keeps the unlocked watch and creates nothing.
pub fn attach_index(p: &mut Pager) -> Result<(), Error> {
    let shared_writer = matches!(p.lease.access, Access::SharedWriter);
    if !(matches!(p.lease.access, Access::Reader) || shared_writer) || !shared_wal_supported() {
        if shared_writer {
            return Err(Error::Busy);
        }
        return Ok(());
    }
    let idle = matches!(p.lease.guard, Guard::IdleLocked);
    if !idle && !matches!(p.lease.guard, Guard::Watch) {
        if matches!(p.lease.guard, Guard::Live(_)) {
            p.shm_needs_sole_owner = None;
        }
        return Ok(());
    }
    let Some(main) = p.files.main else {
        if shared_writer {
            return Err(Error::Busy);
        }
        return Ok(());
    };
    if p.files.journal.is_some() && slot_len(p.files.journal)? != 0 {
        if shared_writer {
            return Err(Error::Busy);
        }
        return Ok(());
    }
    let main_st = slot_stat(main)?;
    if main_st.len < DB_HEADER_LEN {
        if shared_writer {
            return Err(Error::Busy);
        }
        return Ok(());
    }
    read_slot(main, 0, DB_HEADER_LEN, &mut p.io.read)?;
    let head = &p.io.read;
    if head[18] != 2 || head[19] != 2 {
        if shared_writer {
            return Err(Error::Busy);
        }
        return Ok(());
    }
    let raw_size = be16(head, 16)? as u64;
    let size = if raw_size == 1 {
        MAX_PAGE_SIZE
    } else {
        raw_size
    };
    if !page_size_valid(size) {
        if shared_writer {
            return Err(Error::Busy);
        }
        return Ok(());
    }
    if idle {
        if !p.files.shm_rw {
            return Err(Error::Busy);
        }
        let Some(shm) = p.files.shm else {
            return Err(Error::Io);
        };
        // guard_pin_shm already holds the exclusive DMS and write span.
        let span: u64 = GUARD_SQLITE_SHM_DMS - GUARD_WAL_WRITE_LOCK;
        // Always prove main is alone before recovering an idle index, including
        // when adopting a pre-existing non-empty file or retrying after a refusal.
        p.shm_needs_sole_owner = Some(shm.id);
        if let Err(e) = guard_prove_main_alone(shm, main, span) {
            p.lease.guard = Guard::Watch;
            return Err(e);
        }
        attach_recover_shm(p, shm, size, true)?;
        return Ok(());
    }
    if p.files.shm.is_some() {
        return Err(Error::Busy);
    }
    let create_mode = if shared_writer {
        ShmCreate::Required
    } else {
        ShmCreate::Optional
    };
    let file_mode = sidecar_mode_of(main_st.mode);
    let shm_made = match guard_create_shm(&p.files.shm_name, create_mode, file_mode) {
        Ok(v) => v,
        Err(Error::Io) => {
            if shared_writer && p.files.wal.is_none() {
                // A failed shared-writer open on a missing WAL identity leaves
                // the empty log probe the caller's error names. Close the probe
                // immediately and never unlink a racing creator's index.
                let probe = match fs::open_mode_os(&p.files.wal_name, OpenHow::CreateNew, file_mode)
                {
                    Ok(v) => v,
                    Err(e) => {
                        if matches!(e.kind, IoKind::Exists) {
                            return Err(Error::Io);
                        }
                        let _ = e;
                        return Err(Error::Io);
                    }
                };
                close_quiet(probe);
            }
            return Err(Error::Io);
        }
        Err(e) => return Err(e),
    };
    let (shm, created) = match shm_made {
        ShmOpen::Created(file) => (file, true),
        ShmOpen::Adopted(file) => (file, false),
        ShmOpen::Unavailable => {
            if shared_writer {
                return Err(Error::Busy);
            }
            return Ok(());
        }
    };
    if let Err(e) = guard_shm_distinct(&p.files, shm.id) {
        let mut slot: Option<FileRef> = Some(shm);
        close_slot(&mut slot);
        return Err(e);
    }
    p.files.shm = Some(shm);
    p.files.made_shm = created;
    p.files.shm_rw = true;
    if created {
        p.shm_needs_sole_owner = Some(shm.id);
    }
    let raw = shm.raw;
    let span: u64 = GUARD_SQLITE_SHM_DMS - GUARD_WAL_WRITE_LOCK;
    match guard_join_shm_dms(
        &p.files,
        raw,
        ShmIdentity::FileId(shm.id),
        input_links(p.lease.access),
    )? {
        ShmJoin::FirstOwner => guard_attach_first_index(p, shm, main, size, span),
        ShmJoin::Live(pin) => {
            // A peer initialized the index first, so treat it as adopted.
            p.files.made_shm = false;
            p.lease.guard = Guard::Live(pin);
            p.read_lock_held = true;
            p.shm_needs_sole_owner = None;
            Ok(())
        }
    }
}

/// Prove no other process holds a shared lock on the main range by upgrading
/// our own shared range to exclusive and downgrading again (no GETLK probe).
pub fn guard_main_alone(raw: i32) -> Result<bool, Error> {
    let took = guard_try_slot(
        raw,
        FlockMode::RangeExclusive {
            start: GUARD_LOCK_START,
            len: GUARD_LOCK_LEN,
        },
    )?;
    if !took {
        return Ok(false);
    }
    if !guard_try_slot(
        raw,
        FlockMode::RangeShared {
            start: GUARD_LOCK_START,
            len: GUARD_LOCK_LEN,
        },
    )? {
        return Err(Error::Busy);
    }
    Ok(true)
}

/// Whether a caller requires a writable WAL index or may fall back to Watch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShmCreate {
    Optional,
    Required,
}

/// Outcome of creating or opening an unlocked WAL index file.
#[derive(Clone, Copy, Debug)]
pub enum ShmOpen {
    /// Created by this call and still empty when reopened read-write.
    Created(FileRef),
    /// Created by a peer, or created here and already populated before reopen.
    Adopted(FileRef),
    /// An optional reader could not create or open the index for writing.
    Unavailable,
}

/// Claim a missing index name exclusively so this lease knows it made it, or
/// open the one a racing opener made. Never unlinks a created name: once
/// visible, a peer holding a shared main lock may already have opened and
/// populated the same inode, so that case is returned as Adopted to join via
/// the DMS lock. A reader may continue without an index only when its
/// subsequent namespace check still finds the name absent.
pub fn guard_create_shm(name: &str, mode: ShmCreate, file_mode: u32) -> Result<ShmOpen, Error> {
    match fs::open_mode_os(name, OpenHow::CreateNew, file_mode) {
        Ok(fd) => {
            return Ok(match finish_claimed_file(name, fd, LinkPolicy::Single)? {
                ClaimedFile::Empty(file) => ShmOpen::Created(file),
                ClaimedFile::Populated(file) => ShmOpen::Adopted(file),
            });
        }
        Err(e) => {
            if !matches!(e.kind, IoKind::Exists) {
                if matches!(mode, ShmCreate::Optional) {
                    return Ok(ShmOpen::Unavailable);
                }
                return Err(io_to_err(&e));
            }
        }
    }
    let Some(st) = regular_stat(name)? else {
        return Err(Error::Busy);
    };
    let access = if matches!(mode, ShmCreate::Required) {
        Access::SharedWriter
    } else {
        Access::Reader
    };
    let (held, writable) = guard_open_shm(name, st, access)?;
    if !writable {
        let mut slot: Option<FileRef> = Some(held);
        close_slot(&mut slot);
        return Ok(ShmOpen::Unavailable);
    }
    Ok(ShmOpen::Adopted(held))
}

pub fn guard_unlock(raw: i32, start: u64, len: u64) -> Result<(), Error> {
    match fd_io(raw, |fd| {
        fs::lock(fd, FlockMode::RangeUnlock { start, len })
    }) {
        Ok(_) => Ok(()),
        Err(e) => Err(guard_lock_error(&e)),
    }
}

pub fn guard_write(raw: i32, at: u64, bytes: &[u8]) -> Result<(), Error> {
    match fd_io(raw, |fd| guard_write_exact(fd, at, bytes)) {
        Ok(_) => Ok(()),
        Err(e) => Err(e),
    }
}

/// Region zero cedes bytes [0..136) to the two headers and checkpoint block;
/// frame publication must never overwrite that prefix.
pub fn guard_flush_index_region(raw: i32, reg: u64, buf: &Bytes) -> Result<(), Error> {
    if reg == 0 {
        guard_write(
            raw,
            GUARD_SHM_PREFIX,
            &buf[GUARD_SHM_PREFIX as usize..GUARD_SHM_REGION as usize],
        )?;
        return Ok(());
    }
    guard_write(raw, reg * GUARD_SHM_REGION, buf)
}

/// Publication order: copy 1 at offset 48 first, then copy 0 at offset 0.
pub fn guard_write_index_header(raw: i32, hdr: &[u8]) -> Result<(), Error> {
    guard_write(raw, 48, hdr)?;
    guard_write(raw, 0, hdr)
}

pub fn guard_truncate(raw: i32, len: u64) -> Result<(), Error> {
    match fd_io(raw, |fd| fs::truncate(fd, len)) {
        Ok(_) => Ok(()),
        Err(e) => Err(io_to_err(&e)),
    }
}

/// walIndexRecover under the exclusive DMS and all eight index locks: truncate,
/// one checked pass over the log hashing committed frames region by region,
/// then the checkpoint block and both header copies last. A log Blood refuses
/// fails here exactly as the unlocked scan would have refused it.
pub fn guard_recover(p: &mut Pager, shm: FileRef, size: u64) -> Result<(), Error> {
    guard_shm_distinct(&p.files, shm.id)?;
    check_name(&p.files.shm_name, shm, LinkPolicy::Single)?;
    let raw = shm.raw;
    guard_truncate(raw, 0)?;
    let mut part = vec![0; GUARD_SHM_REGION as usize];
    let mut at_region = 0u64;
    let length = slot_len(p.files.wal)?;
    let mut salt1 = 0u32;
    let mut salt2 = 0u32;
    let mut big = false;
    let mut committed = EMPTY_FRONTIER;
    let header = if length >= WAL_HEADER_LEN {
        let Some(wal) = p.files.wal else {
            return Err(Error::Io);
        };
        read_slot(wal, 0, WAL_HEADER_LEN, &mut p.io.batch)?;
        let parsed = parse_wal_header(&p.io.batch);
        match parsed {
            Ok(value) => Some(value),
            Err(e) => {
                // Match scan_wal / SQLite walIndexRecover: treat a torn or zeroed
                // header (bare 32-byte or multi-page zero-extended) as an empty
                // log, while leaving an unsupported format version to fail closed.
                if matches!(e, Error::InvalidHeader) || matches!(e, Error::Corrupt) {
                    None
                } else {
                    return Err(e);
                }
            }
        }
    } else {
        None
    };
    if let Some(h) = header {
        let Some(wal) = p.files.wal else {
            return Err(Error::Io);
        };
        if h.page_size != size {
            return Err(Error::Corrupt);
        }
        if length > WAL_HEADER_LEN {
            // Stock ignores a bare 32-byte header (nSize > WAL_HDRSIZE).
            salt1 = h.salt1;
            salt2 = h.salt2;
            big = h.big_endian;
            committed.sum = Pair {
                a: h.cksum1,
                b: h.cksum2,
            };
        }
        let stride = wal_stride(h)?;
        let per_batch = wal_batch(h)?;
        let mut r = wal_start(h);
        let mut pending: Vec<u32> = Vec::new();
        let mut at = WAL_HEADER_LEN;
        let mut torn = false;
        while !torn && stride <= length - at {
            let count = ((length - at) / stride).min(per_batch);
            read_slot(wal, at, count * stride, &mut p.io.batch)?;
            for k in 0..count {
                let off = k * stride;
                let Some(f) =
                    check_frame(&mut r, &p.io.batch[off as usize..(off + stride) as usize])?
                else {
                    torn = true;
                    break;
                };
                if pending.len() as u64 >= PENDING_LIMIT {
                    return Err(Error::ResourceLimit);
                }
                pending.push(f.page.raw);
                if f.pages == 0 {
                    continue;
                }
                let base = r.checked as u64 - pending.len() as u64;
                for i in 0..pending.len() as u64 {
                    let frame = base + i + 1;
                    let want = shm_region(frame);
                    if want != at_region {
                        guard_write(raw, at_region * GUARD_SHM_REGION, &part)?;
                        part.clear();
                        part.resize(GUARD_SHM_REGION as usize, 0);
                        at_region = want;
                    }
                    shm_append_prepared(&mut part, want, frame, pending[i as usize])?;
                }
                pending.clear();
            }
            at += count * stride;
        }
        if r.committed.frames != 0 {
            committed = r.committed;
        }
    }
    guard_write(raw, at_region * GUARD_SHM_REGION, &part)?;
    let frames = committed.frames;
    let mut head = Bytes::with_capacity(GUARD_SHM_PREFIX as usize);
    // szPage is set only by a commit; 65536 is stored as 1.
    let stored: u64 = if frames == 0 {
        0
    } else {
        (size & 0xff00) | (size >> 16)
    };
    write_wal_index_hdr(0, big, stored as u16, committed, salt1, salt2, &mut head);
    let mut copy = Bytes::new();
    copy.push_bytes(&head);
    head.push_bytes(&copy);
    // nBackfill, five read marks, eight lock bytes, nBackfillAttempted, unused.
    head.push_bytes(&0u32.to_le_bytes());
    head.push_bytes(&0u32.to_le_bytes());
    head.push_bytes(
        &(if frames == 0 {
            GUARD_MARK_UNUSED
        } else {
            frames
        })
        .to_le_bytes(),
    );
    for _ in 2..GUARD_SHM_READERS {
        head.push_bytes(&GUARD_MARK_UNUSED.to_le_bytes());
    }
    head.resize(GUARD_SHM_ATTEMPTED as usize, 0);
    head.push_bytes(&frames.to_le_bytes());
    head.push_bytes(&0u32.to_le_bytes());
    if head.len() as u64 != GUARD_SHM_PREFIX {
        return Err(Error::Corrupt);
    }
    guard_write(raw, 96, &head[96..GUARD_SHM_PREFIX as usize])?;
    guard_write_index_header(raw, &head[..48])
}

/// The opener that made the index name removes it again when no other
/// connection can be attached, under SQLite's own rule for deleting an index:
/// an exclusive main range bars every SQLite and Blood opener (both lock main
/// before they touch the index), and the exclusive DMS and index locks prove
/// nobody kept it. A reader's main descriptor is read-only, so a second
/// writable description of the same file takes the exclusive range that the
/// shared one gives up. Anything else leaves the index, as stock does.
pub fn retire_index(f: &Files) {
    if !f.made_shm {
        return;
    }
    let _ = guard_retire(f).ok();
}

pub fn guard_retire(f: &Files) -> Result<(), Error> {
    let Some(shm) = f.shm else {
        return Ok(());
    };
    let Some(main) = f.main else {
        return Ok(());
    };
    if !guard_try_slot(
        shm.raw,
        FlockMode::RangeExclusive {
            start: GUARD_WAL_WRITE_LOCK,
            len: GUARD_SQLITE_SHM_DMS - GUARD_WAL_WRITE_LOCK + 1,
        },
    )? {
        return Ok(());
    }
    // A main this process cannot write keeps its index.
    let fd = fs::open(&f.path, OpenHow::ReadWrite).map_err(|e| io_to_err(&e))?;
    let _fd_guard = Scoped::new(fd, close_quiet);
    let got = verify_locked_path(&f.path, fd, LinkPolicy::AllowAliases)?;
    if got.file_id() != Some(main.id) {
        return Ok(());
    }
    guard_unlock(main.raw, GUARD_LOCK_START, GUARD_LOCK_LEN)?;
    if !guard_try_lock(
        fd,
        FlockMode::RangeExclusive {
            start: GUARD_LOCK_START,
            len: GUARD_LOCK_LEN,
        },
    )? {
        return Ok(());
    }
    check_name(&f.shm_name, shm, LinkPolicy::Single)?;
    fs::remove(&f.shm_name).map_err(|e| io_to_err(&e))?;
    Ok(())
}

// ---- Live index map: header reads without descriptor I/O ---------------------
/// A live `MAP_SHARED` view of one WAL index file, tagged with the file it maps.
/// Only a host mapping qualifies: a virtual `Fs` snapshot would go stale under
/// another connection's commit, so those keep reading the descriptor. As with
/// SQLite and [[std.SharedReadMap]], a hostile external truncation raises `SIGBUS`.
/// A writable index descriptor maps once, read-write over whole regions: reads
/// go through that map too, and the pager reaches it through the weak [[ShmRw]]
/// handle it is given. Otherwise the view is read-only. The private variants
/// keep a borrowed map from exposing the writable mapping's handle.
#[derive(Debug)]
pub enum ShmMap {
    ReadOnly { id: FileId, map: SharedReadMap },
    ReadWrite { id: FileId, map: SharedReadWriteMap },
}

/// The pager's weak reference to the writable map [[ShmMap]] owns: a closed map
/// stops pinning, so a stale handle only sends the caller back to descriptor I/O.
#[derive(Clone, Debug)]
pub struct ShmRw {
    pub id: FileId,
    pub handle: SharedRwHandle,
}

/// Map the index a live pin holds. Under the shared DMS nobody truncates or
/// rebuilds it, so the mapped prefix stays backed for the whole pin.
pub fn shm_map_open(p: &mut Pager) -> Option<ShmMap> {
    p.io.shm_rw = None;
    if !matches!(p.lease.guard, Guard::Live(_)) || matches!(p.phase, Phase::Poisoned) {
        return None;
    }
    let Some(shm) = p.files.shm else {
        return None;
    };
    if shm.raw < 0 {
        return None;
    }
    // A new writable mapping is optional; a moved or unlinked pinned lease
    // can keep using its descriptor without granting a new mapping.
    if p.files.shm_rw && check_name(&p.files.shm_name, shm, LinkPolicy::Single).is_err() {
        return None;
    }
    let fd = Fd { raw: shm.raw };
    let rw = if p.files.shm_rw {
        shm_rw_map(fd)
    } else {
        SharedReadWriteMap::empty()
    };
    if rw.is_live() {
        p.io.shm_rw = Some(ShmRw {
            id: shm.id,
            handle: rw.handle(),
        });
        return Some(ShmMap::ReadWrite {
            id: shm.id,
            map: rw,
        });
    }
    let _ = close_map(rw).ok();
    match map_shm_ro(fd) {
        Ok(m) => {
            if m.is_live() && m.len() >= GUARD_SHM_PREFIX {
                return Some(ShmMap::ReadOnly { id: shm.id, map: m });
            }
            let _ = close_map(m).ok();
            None
        }
        Err(_) => None,
    }
}

impl ShmMap {
    /// The mapped length: the writable map when there is one, else the read-only one.
    pub fn len(&self) -> u64 {
        match self {
            ShmMap::ReadOnly { map, .. } => map.len(),
            ShmMap::ReadWrite { map, .. } => map.len(),
        }
    }
}

impl ShmMap {
    /// Reads the little-endian index word at byte `at`, or `0` outside the map. At an aligned address
    /// this uses one acquire atomic word load; otherwise four acquire atomic byte loads may tear
    /// under concurrent modification.
    pub fn load_u32_le(&self, at: u64) -> u32 {
        match self {
            ShmMap::ReadOnly { map, .. } => map.load_u32_le(at),
            ShmMap::ReadWrite { map, .. } => map.load_u32_le(at),
        }
    }
}

/// Copies `dst.len()` bytes at `at` from `m` into `dst` via the owner-side
/// `copy_out` (ascending acquire loads, no pin), returning `dst.len()` or `0`
/// when outside the map.
#[inline]
pub fn shm_map_copy_out(m: &ShmMap, at: u64, dst: &mut [u8]) -> u64 {
    match m {
        ShmMap::ReadOnly { map, .. } => map.copy_out(at, dst),
        ShmMap::ReadWrite { map, .. } => map.copy_out(at, dst),
    }
}

/// A read-write map of the index's whole regions, or the empty map when the
/// descriptor is virtual or the host refuses (descriptor I/O stays correct).
pub fn shm_rw_map(fd: Fd) -> SharedReadWriteMap {
    match map_shm_rw(fd) {
        Ok(m) => {
            if m.len() >= GUARD_SHM_REGION && m.len() % GUARD_SHM_REGION == 0 {
                return m;
            }
            let _ = close_map(m).ok();
            SharedReadWriteMap::empty()
        }
        Err(_) => SharedReadWriteMap::empty(),
    }
}

impl ShmMap {
    pub fn close(self) {
        match self {
            ShmMap::ReadOnly { map, .. } => {
                let _ = close_map(map).ok();
            }
            ShmMap::ReadWrite { map, .. } => {
                let _ = close_map(map).ok();
            }
        }
    }
}

/// An empty map list, for a caller with no live view of the index.
pub fn no_shm_maps() -> Vec<ShmMap> {
    Vec::new()
}

pub fn drop_shm_maps(maps: Vec<ShmMap>) {
    for m in maps {
        ShmMap::close(m);
    }
}

/// Whether `maps` holds a live view of the very index this pager's pin holds.
pub fn shm_map_fits(maps: &[ShmMap], p: &Pager) -> bool {
    if maps.is_empty()
        || !matches!(p.lease.guard, Guard::Live(_))
        || matches!(p.phase, Phase::Poisoned)
    {
        return false;
    }
    let Some(shm) = p.files.shm else {
        return false;
    };
    match &maps[0] {
        ShmMap::ReadOnly { id, .. } | ShmMap::ReadWrite { id, .. } => *id == shm.id,
    }
}

/// Whether a writable map reaches the index region the committed log ends in.
/// A log grown past it is remapped (sync_shm_map), so later commits publish
/// through the map instead of the descriptor.
pub fn shm_map_covers(maps: &[ShmMap], p: &Pager) -> bool {
    if maps.is_empty() || !matches!(maps[0], ShmMap::ReadWrite { .. }) {
        return true;
    }
    let Base::Wal(log) = p.snap.base else {
        return true;
    };
    (shm_region(log.committed.frames as u64) + 1) * GUARD_SHM_REGION <= maps[0].len()
}

// ---- WAL concurrency: busy waits, transaction locks and index publication ---
pub const GUARD_WAIT_MIN_NS: u64 = 500_000;

pub const GUARD_WAIT_MAX_NS: u64 = 10_000_000;

pub fn guard_backoff_sleep(ns: u64) {
    if ns != 0 {
        heme_rt::sys::clock::sleep(heme_rt::Duration { ns: ns as i64 });
    }
}

pub fn guard_wait_for_slot(
    _p: &mut Pager,
    raw: i32,
    mode: FlockMode,
    deadline: u64,
) -> Result<bool, Error> {
    let mut wait = GUARD_WAIT_MIN_NS;
    loop {
        if guard_try_slot(raw, mode)? {
            return Ok(true);
        }
        if deadline == 0 {
            return Ok(false);
        }
        let now = now_ns();
        if now >= deadline {
            return Ok(false);
        }
        let nap = (deadline - now).min(wait);
        guard_backoff_sleep(nap);
        wait = (wait * 2).min(GUARD_WAIT_MAX_NS);
    }
}

pub fn guard_unlock_try(raw: i32, start: u64, len: u64) -> bool {
    match 'try_3: {
        match guard_unlock(raw, start, len) {
            Ok(v) => v,
            Err(e) => break 'try_3 Err(e),
        };
        Ok(true)
    } {
        Ok(v) => v,
        Err(e) => {
            let _ = e;
            false
        }
    }
}

pub fn guard_unlock_raw(raw: i32, start: u64, len: u64) {
    let _ = guard_unlock_try(raw, start, len);
}

pub fn read_lock_index(slot: ReadSlot) -> u64 {
    match slot {
        ReadSlot::Zero => 0,
        ReadSlot::Positive(index, _) => index as u64,
    }
}

/// A shared writer's names must still be its descriptors before it plans or
/// publishes an edit. Reads under a live pin need no lookup (see check_lease).
pub fn verify_writer_names(p: &Pager) -> Result<(), Error> {
    if !matches!(p.lease.access, Access::SharedWriter) {
        return Ok(());
    }
    if descriptor_pinned_wal(p) {
        return Ok(());
    }
    // A peer that opened before the first WAL existed sees the new -wal name
    // here; refresh_pager_in adopts it on the next statement boundary.
    guard_verify_names_mode(&p.files, true, LinkPolicy::Single)?;
    let Some(shm) = p.files.shm else {
        return Err(Error::Busy);
    };
    check_name(&p.files.shm_name, shm, LinkPolicy::Single)
}

/// Sample the published header through an already-pinned writable map.
pub fn sample_published_pin(
    pin: &SharedRwPin,
    bytes: &mut Bytes,
) -> Result<Option<Published>, Error> {
    let read = pin_read_index(pin, bytes);
    match read {
        Ok(idx) => Ok(Some(idx.published)),
        Err(Error::Busy) => Ok(None),
        Err(e) => Err(e),
    }
}

/// Sample the published header, returning `.None` when no live index is pinned
/// or a concurrent header update produces `Error.Busy`, and propagating
/// genuine I/O failures (such as `EIO`).
pub fn sample_published(p: &mut Pager) -> Result<Option<Published>, Error> {
    if !matches!(p.lease.guard, Guard::Live(_)) {
        return Ok(None);
    }
    let Some(shm) = p.files.shm else {
        return Ok(None);
    };
    match rw_pin(p, shm) {
        Some(pin) => {
            let res = sample_published_pin(&pin, &mut p.io.index);
            drop(pin);
            match res {
                Ok(v) => return Ok(v),
                Err(e) => return Err(e),
            }
        }
        None => {}
    }
    let none = no_shm_maps();
    let mut none_scope = Scoped::new(none, drop_shm_maps);
    let none = &mut *none_scope;
    sample_published_in(p, none)
}

/// Sample the published header through `maps` when it is a live view of this
/// pager's index, else through the pager's own writable map, else the descriptor,
/// propagating non-`Busy` errors. Returns `.None` without a live index pin.
pub fn sample_published_mapped(p: &mut Pager, maps: &[ShmMap]) -> Result<Option<Published>, Error> {
    if !matches!(p.lease.guard, Guard::Live(_)) {
        return Ok(None);
    }
    if shm_map_fits(maps, p) {
        if matches!(maps[0], ShmMap::ReadWrite { .. })
            && let Some(shm) = p.files.shm
        {
            match rw_pin(p, shm) {
                Some(pin) => {
                    let res = sample_published_pin(&pin, &mut p.io.index);
                    drop(pin);
                    match res {
                        Ok(v) => return Ok(v),
                        Err(e) => return Err(e),
                    }
                }
                None => {}
            }
        }
        return sample_published_in(p, maps);
    }
    sample_published(p)
}

/// Sample the published header through `maps` when it is a live view of this
/// pager's index, else through the descriptor, into the pager's index scratch,
/// propagating non-`Busy` errors. Returns `.None` without a live index pin.
pub fn sample_published_in(p: &mut Pager, maps: &[ShmMap]) -> Result<Option<Published>, Error> {
    if !matches!(p.lease.guard, Guard::Live(_)) {
        return Ok(None);
    }
    let Some(shm) = p.files.shm else {
        return Ok(None);
    };
    let live = if shm_map_fits(maps, p) {
        maps
    } else {
        &maps[..0]
    };
    let fd = Fd { raw: shm.raw };
    match guard_read_index(fd, live, &mut p.io.index) {
        Ok(idx) => Ok(Some(idx.published)),
        Err(Error::Busy) => Ok(None),
        Err(e) => Err(e),
    }
}

/// Validate the live index frontier under the caller's write lock and return
/// the sampled header so the subsequent publish can avoid re-reading it.
pub fn validate_shm_frontier_pub(
    p: &mut Pager,
    start: u32,
    salt1: u32,
    salt2: u32,
) -> Result<Published, Error> {
    let Some(prev) = sample_published(p)? else {
        return Err(Error::Busy);
    };
    if prev.end != start {
        return Err(Error::Busy);
    }
    if start > 0 && (prev.salt1 != salt1 || prev.salt2 != salt2) {
        return Err(Error::Busy);
    }
    Ok(prev)
}

/// Validate the live index frontier under the caller's write lock before any
/// WAL bytes are written or truncated.
pub fn validate_shm_frontier(
    p: &mut Pager,
    start: u32,
    salt1: u32,
    salt2: u32,
) -> Result<(), Error> {
    if !matches!(p.lease.access, Access::SharedWriter) {
        return Ok(());
    }
    let _ = validate_shm_frontier_pub(p, start, salt1, salt2)?;
    Ok(())
}

pub fn guard_deadline(p: &Pager) -> u64 {
    // No timeout: every wait gives up at its first refusal, with no clock read.
    if p.busy_timeout_ms <= 0 {
        return 0;
    }
    let now = now_ns();
    let ms = p.busy_timeout_ms as u64;
    if ms > (u64::MAX - now) / 1_000_000 {
        return u64::MAX;
    }
    now + ms * 1_000_000
}

pub fn repin_live(p: &mut Pager) -> Result<(), Error> {
    {
        let deadline = guard_deadline(p);
        repin_live_until(p, deadline)
    }
}

pub fn repin_live_until(p: &mut Pager, deadline: u64) -> Result<(), Error> {
    let none = no_shm_maps();
    let mut none_scope = Scoped::new(none, drop_shm_maps);
    let none = &mut *none_scope;
    repin_live_in(p, deadline, none)
}

/// Re-pin through `maps` when it is a live view of this pager's index (no
/// header reads hit the descriptor), else through the descriptor.
pub fn repin_live_in(p: &mut Pager, deadline: u64, maps: &[ShmMap]) -> Result<(), Error> {
    if matches!(p.phase, Phase::Poisoned) {
        return Err(Error::Io);
    }
    let Guard::Live(old) = p.lease.guard else {
        return Err(Error::Corrupt);
    };
    let Some(shm) = p.files.shm else {
        return Err(Error::Busy);
    };
    let raw = shm.raw;
    let rights = if p.files.shm_rw {
        IndexRights::ReadWrite
    } else {
        IndexRights::ReadOnly
    };
    let old_idx = read_lock_index(old.slot) as u32;
    let has_old = p.read_lock_held;
    let keep = if has_old { Some(old_idx) } else { None };
    let live = if shm_map_fits(maps, p) {
        maps
    } else {
        &maps[..0]
    };
    let mut backoff = GUARD_WAIT_MIN_NS;
    loop {
        let fd = Fd { raw };
        let got = guard_pin_live_keep(
            fd,
            rights,
            keep,
            live,
            &mut p.io.index,
            &mut p.io.confirm,
            &None,
        );
        let _ = fd.raw;
        match got {
            Ok(SlotPin::Pinned(pin)) => {
                let new_idx = read_lock_index(pin.slot) as u32;
                if has_old
                    && old_idx != new_idx
                    && !guard_unlock_try(raw, GUARD_WAL_READ_LOCK + old_idx as u64, 1)
                {
                    p.lease.guard = Guard::Live(pin);
                    p.read_lock_held = true;
                    p.phase = Phase::Poisoned;
                    return Err(Error::Io);
                }
                p.lease.guard = Guard::Live(pin);
                p.read_lock_held = true;
                return Ok(());
            }
            Ok(SlotPin::Lost) => {
                p.phase = Phase::Poisoned;
                return Err(Error::Io);
            }
            Err(e) => {
                if !matches!(e, Error::Busy) {
                    return Err(e);
                }
                let at = now_ns();
                if at >= deadline {
                    return Err(Error::Busy);
                }
                let nap = (deadline - at).min(backoff);
                guard_backoff_sleep(nap);
                backoff = (backoff * 2).min(GUARD_WAIT_MAX_NS);
            }
        }
    }
}

pub fn acquire_shm_lock_until(
    p: &mut Pager,
    start: u64,
    len: u64,
    deadline: u64,
) -> Result<(), Error> {
    let Some(shm) = p.files.shm else {
        return Err(Error::Busy);
    };
    if !guard_wait_for_slot(
        p,
        shm.raw,
        FlockMode::RangeExclusive { start, len },
        deadline,
    )? {
        return Err(Error::Busy);
    };
    Ok(())
}

pub fn release_shm_lock(p: &mut Pager, start: u64, len: u64) {
    let Some(shm) = p.files.shm else {
        return;
    };
    if !guard_unlock_try(shm.raw, start, len) {
        p.phase = Phase::Poisoned;
    }
}

/// A shared writer proves its names once it holds the write lock, before any
/// statement plans an edit: a renamed or replaced database, log or index
/// refuses here and the lock is handed back.
pub fn acquire_wal_write_lock_until(p: &mut Pager, deadline: u64) -> Result<(), Error> {
    if !writer_access(p.lease.access) {
        return Err(Error::Transaction);
    }
    if matches!(p.lease.access, Access::Exclusive) || p.tx_write_lock {
        return Ok(());
    }
    acquire_shm_lock_until(p, GUARD_WAL_WRITE_LOCK, 1, deadline)?;
    prove_wal_write_lock(p)
}

/// An uncontended shared writer takes the write lock in one try and proves
/// its names under it. Answers false, holding nothing, when a peer has it.
pub fn try_wal_write_lock(p: &mut Pager) -> Result<bool, Error> {
    if !writer_access(p.lease.access) {
        return Err(Error::Transaction);
    }
    if !matches!(p.lease.access, Access::SharedWriter) {
        return Ok(false);
    }
    if p.tx_write_lock {
        return Ok(true);
    }
    let Some(shm) = p.files.shm else {
        return Ok(false);
    };
    if !guard_try_slot(
        shm.raw,
        FlockMode::RangeExclusive {
            start: GUARD_WAL_WRITE_LOCK,
            len: 1,
        },
    )? {
        return Ok(false);
    }
    prove_wal_write_lock(p)?;
    Ok(true)
}

pub fn prove_wal_write_lock(p: &mut Pager) -> Result<(), Error> {
    p.tx_write_lock = true;
    if let Err(e) = verify_writer_names(p) {
        release_wal_write_lock(p);
        return Err(e);
    };
    Ok(())
}

pub fn acquire_wal_write_lock(p: &mut Pager) -> Result<(), Error> {
    {
        let deadline = guard_deadline(p);
        acquire_wal_write_lock_until(p, deadline)
    }
}

pub fn release_wal_write_lock(p: &mut Pager) {
    if !p.tx_write_lock {
        return;
    }
    let Some(shm) = p.files.shm else {
        p.phase = Phase::Poisoned;
        return;
    };
    if guard_unlock_try(shm.raw, GUARD_WAL_WRITE_LOCK, 1) {
        p.tx_write_lock = false;
    } else {
        p.phase = Phase::Poisoned;
    }
}

pub fn guard_probe_main_is_wal(p: &mut Pager, main: FileRef) -> bool {
    p.io.proof_run = None;
    let ok = match 'try_4: {
        match read_slot(main, 0, 20, &mut p.io.read) {
            Ok(v) => v,
            Err(e) => break 'try_4 Err(e),
        };
        Ok(true)
    } {
        Ok(v) => v,
        Err(e) => {
            let _ = e;
            false
        }
    };
    if !ok || p.io.read.len() < 20 {
        return false;
    }
    let b = &p.io.read;
    b[18] == 2 && b[19] == 2
}

/// Close main immediately when an advisory main unlock fails so the kernel
/// releases any remaining OFD or whole-file lock before Pager.close.
pub fn poison_lost_main(p: &mut Pager) {
    p.phase = Phase::Poisoned;
    p.lock_exclusive_mode = false;
    close_slot(&mut p.files.main);
    p.main_lock = MainLock::None;
    p.read_lock_held = false;
}
