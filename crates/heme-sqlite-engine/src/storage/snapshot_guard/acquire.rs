use crate::*;

/// Acquire the rollback main lock starting from idle (.None). When an exclusive
/// ask contends with a shared holder, briefly probe under a shared lock to see
/// whether a peer switched the database to WAL mode so the caller can join it.
pub fn acquire_rollback_from_idle(
    p: &mut Pager,
    main: FileRef,
    want_exclusive: bool,
    deadline: u64,
) -> Result<(), Error> {
    let mut wait = GUARD_WAIT_MIN_NS;
    loop {
        match guard_try_main_lock(main.raw, want_exclusive)? {
            MainLockTry::Acquired => {
                p.main_lock = if want_exclusive {
                    MainLock::Exclusive
                } else {
                    MainLock::Shared
                };
                p.read_lock_held = !want_exclusive;
                return Ok(());
            }
            MainLockTry::Busy => {}
            MainLockTry::Lost => {
                poison_lost_main(p);
                return Err(Error::Io);
            }
        }
        if want_exclusive {
            match guard_try_main_lock(main.raw, false)? {
                MainLockTry::Acquired => {
                    if guard_probe_main_is_wal(p, main) {
                        p.main_lock = MainLock::Shared;
                        p.read_lock_held = true;
                        return Ok(());
                    }
                    if !guard_unlock_main(main.raw) {
                        poison_lost_main(p);
                        return Err(Error::Io);
                    }
                }
                MainLockTry::Busy => {}
                MainLockTry::Lost => {
                    poison_lost_main(p);
                    return Err(Error::Io);
                }
            }
        }
        if deadline == 0 {
            return Err(Error::Busy);
        }
        let now = now_ns();
        if now >= deadline {
            return Err(Error::Busy);
        }
        let nap = (deadline - now).min(wait);
        guard_backoff_sleep(nap);
        wait = (wait * 2).min(GUARD_WAIT_MAX_NS);
    }
}

pub fn upgrade_rollback_main_only(p: &mut Pager, deadline: u64) -> Result<(), Error> {
    if matches!(p.main_lock, MainLock::Exclusive) {
        return Ok(());
    }
    let Some(main) = p.files.main else {
        return Err(Error::Io);
    };
    let mut wait = GUARD_WAIT_MIN_NS;
    loop {
        match guard_try_upgrade_main_exclusive(main.raw)? {
            MainUpgrade::Upgraded => {
                p.main_lock = MainLock::Exclusive;
                p.read_lock_held = false;
                return Ok(());
            }
            MainUpgrade::Busy => {}
            MainUpgrade::Lost => {
                p.phase = Phase::Poisoned;
                p.lock_exclusive_mode = false;
                p.main_lock = MainLock::None;
                p.read_lock_held = false;
                let _ = guard_unlock_main(main.raw);
                return Err(Error::Io);
            }
        }
        if deadline == 0 {
            return Err(Error::Busy);
        }
        let now = now_ns();
        if now >= deadline {
            return Err(Error::Busy);
        }
        let nap = (deadline - now).min(wait);
        guard_backoff_sleep(nap);
        wait = (wait * 2).min(GUARD_WAIT_MAX_NS);
    }
}

pub fn upgrade_rollback_write_lock(p: &mut Pager) -> Result<(), Error> {
    {
        let deadline = guard_deadline(p);
        upgrade_rollback_main_only(p, deadline)
    }?;
    if let Err(e) = check_lease_names(p) {
        downgrade_rollback_to_shared(p);
        return Err(e);
    };
    Ok(())
}

pub fn downgrade_rollback_to_shared(p: &mut Pager) {
    if !matches!(p.main_lock, MainLock::Exclusive) {
        return;
    }
    let Some(main) = p.files.main else {
        p.phase = Phase::Poisoned;
        return;
    };
    let ok = match guard_try_downgrade_main_shared(main.raw) {
        Ok(v) => v,
        Err(e) => {
            let _ = e;
            false
        }
    };
    if ok {
        p.main_lock = MainLock::Shared;
        p.read_lock_held = true;
    } else {
        p.phase = Phase::Poisoned;
        release_rollback_main_lock(p, true);
    }
}

pub fn release_rollback_main_lock(p: &mut Pager, force: bool) {
    if force || matches!(p.phase, Phase::Poisoned) {
        p.lock_exclusive_mode = false;
    }
    if matches!(p.main_lock, MainLock::None) {
        return;
    }
    if !is_rollback_dynamic(p) {
        return;
    }
    if !force && p.lock_exclusive_mode && matches!(p.main_lock, MainLock::Exclusive) {
        p.read_lock_held = false;
        return;
    }
    let Some(main) = p.files.main else {
        p.main_lock = MainLock::None;
        p.read_lock_held = false;
        return;
    };
    if guard_unlock_main(main.raw) {
        p.main_lock = MainLock::None;
        p.read_lock_held = false;
    } else {
        p.phase = Phase::Poisoned;
    }
}

pub fn release_read_lock(p: &mut Pager) {
    if is_rollback_dynamic(p) {
        if matches!(p.main_lock, MainLock::Shared) && p.read_lock_held {
            release_rollback_main_lock(p, false);
        }
        return;
    }
    if !p.read_lock_held {
        return;
    }
    let Some(shm) = p.files.shm else {
        p.phase = Phase::Poisoned;
        return;
    };
    let Guard::Live(pin) = p.lease.guard else {
        return;
    };
    if guard_unlock_try(shm.raw, GUARD_WAL_READ_LOCK + read_lock_index(pin.slot), 1) {
        p.read_lock_held = false;
    } else {
        p.phase = Phase::Poisoned;
    }
}

pub fn release_tx_locks(p: &mut Pager) {
    p.tx_snap = None;
    release_wal_write_lock(p);
    release_read_lock(p);
    if is_rollback_dynamic(p) && matches!(p.main_lock, MainLock::Exclusive) {
        {
            let force = matches!(p.phase, Phase::Poisoned);
            release_rollback_main_lock(p, force)
        };
    } else if matches!(p.phase, Phase::Poisoned) {
        p.lock_exclusive_mode = false;
        if matches!(p.lease.access, Access::Exclusive) && matches!(p.lease.guard, Guard::IdleLocked)
        {
            release_exclusive_guard(p);
        }
    }
}

pub fn release_pager_locks(p: &mut Pager) {
    release_tx_locks(p);
    release_read_lock(p);
    if is_rollback_dynamic(p) && !matches!(p.main_lock, MainLock::None) {
        release_rollback_main_lock(p, true);
    }
}

pub fn arm_deferred_snapshot(p: &mut Pager) -> Result<(), Error> {
    if !matches!(p.lease.access, Access::SharedWriter) {
        p.tx_snap = None;
        return Ok(());
    }
    match p.wal_token {
        Some(tok) => {
            {
                p.tx_snap = Some(tok);
            };
            Ok(())
        }
        None => Err(Error::Busy),
    }
}

/// Upgrade a deferred WAL read snapshot to a write transaction. The live
/// header must still be the one the read snapshot pinned; a newer commit
/// fails Busy and leaves the transaction open for rollback.
pub fn ensure_deferred_write_lock(p: &mut Pager) -> Result<(), Error> {
    if !matches!(p.lease.access, Access::SharedWriter) {
        return Ok(());
    }
    if p.tx_write_lock {
        return Ok(());
    }
    let expected = p.tx_snap;
    acquire_wal_write_lock(p)?;
    let cur = match sample_published(p) {
        Ok(Some(v)) => v,
        Ok(None) => {
            release_wal_write_lock(p);
            return Err(Error::Busy);
        }
        Err(e) => {
            release_wal_write_lock(p);
            return Err(e);
        }
    };
    match expected {
        Some(exp) => {
            if cur != exp {
                release_wal_write_lock(p);
                p.err_ext = EXT_BUSY_SNAPSHOT;
                return Err(Error::Busy);
            }
        }
        None => {}
    }
    if p.files.wal.is_none()
        && let Err(e) = adopt_live_wal_sidecar(p)
    {
        release_wal_write_lock(p);
        return Err(e);
    }
    // A write transaction holds the WAL write lock, not a read-mark slot.
    release_read_lock(p);
    p.tx_snap = None;
    Ok(())
}

/// Try to take an exclusive -shm byte-range lock without blocking.
pub fn try_shm_lock(p: &Pager, start: u64, len: u64) -> Result<bool, Error> {
    let Some(shm) = p.files.shm else {
        return Ok(false);
    };
    guard_try_slot(shm.raw, FlockMode::RangeExclusive { start, len })
}

pub fn read_shm_u32(p: &mut Pager, at: u64) -> Result<u32, Error> {
    let Some(shm) = p.files.shm else {
        return Err(Error::Busy);
    };
    match rw_pin(p, shm) {
        Some(pin) => {
            let fits = word_fits(at, pin.len());
            let word = if fits { pin.load_u32_le(at) } else { 0 };
            drop(pin);
            if fits {
                return Ok(word);
            }
        }
        None => {}
    }
    let none = no_shm_maps();
    let mut none_scope = Scoped::new(none, drop_shm_maps);
    let none = &mut *none_scope;
    read_shm_u32_in(p, at, none)
}

pub fn read_shm_u32_in(p: &mut Pager, at: u64, maps: &[ShmMap]) -> Result<u32, Error> {
    let Some(shm) = p.files.shm else {
        return Err(Error::Busy);
    };
    let live = if shm_map_fits(maps, p) {
        maps
    } else {
        &maps[..0]
    };
    let fd = Fd(shm.raw);
    guard_word(fd, live, at, &mut p.io.confirm)
}

pub fn write_shm_u32(p: &Pager, at: u64, value: u32) -> Result<(), Error> {
    let Some(shm) = p.files.shm else {
        return Err(Error::Busy);
    };
    let mut b = Bytes::with_capacity(4);
    b.extend_from_slice(&value.to_le_bytes());
    guard_write(shm.raw, at, &b)
}

/// A pin on the writable map of this pager's index file, when one is still open.
pub fn rw_pin(p: &Pager, shm: FileRef) -> Option<SharedRwPin> {
    let Some(rw) = &p.io.shm_rw else {
        return None;
    };
    if rw.id != shm.id
        || !matches!(p.lease.guard, Guard::Live(_))
        || matches!(p.phase, Phase::Poisoned)
    {
        return None;
    }
    rw.handle.try_pin()
}

/// The 136-byte index prefix through a pinned map: both header copies must agree.
pub fn pin_read_index(pin: &SharedRwPin, bytes: &mut Bytes) -> Result<GuardIndex, Error> {
    if bytes.len() as u64 != GUARD_SHM_PREFIX {
        bytes.resize(GUARD_SHM_PREFIX as usize, 0);
    }
    let dst = &mut bytes[..GUARD_SHM_PREFIX as usize];
    if pin.copy_out(0, dst) != GUARD_SHM_PREFIX {
        return Err(Error::Busy);
    }
    inspect_guard_index(bytes)
}

/// One 48-byte header copy, 8-byte word by word through the pinned map (callers pass 8-aligned offsets 0 and 48).
pub fn pin_store_header(pin: &SharedRwPin, at: u64, hdr: &[u8]) -> Result<(), Error> {
    if hdr.len() < 48 {
        return Err(Error::Corrupt);
    }
    let mut w = 0u64;
    while w < 48 {
        if !pin.store_u64_le(at + w, load_u64_le(hdr, w)) {
            return Err(Error::Corrupt);
        }
        w += 8;
    }
    Ok(())
}

pub const EMPTY_FRONTIER: Frontier = Frontier {
    frames: 0,
    pages: 0,
    sum: Pair { a: 0, b: 0 },
};

/// Encode one 48-byte WAL-index header copy and its trailing `wal_cksum` into `dst`.
pub fn write_wal_index_hdr(
    change: u32,
    big: bool,
    sz_page: u16,
    committed: Frontier,
    salt1: u32,
    salt2: u32,
    dst: &mut Bytes,
) {
    dst.clear();
    dst.extend_from_slice(&WAL_VERSION.to_le_bytes());
    dst.extend_from_slice(&0u32.to_le_bytes());
    dst.extend_from_slice(&change.to_le_bytes());
    dst.push(1);
    dst.push(if big { 1 } else { 0 });
    dst.extend_from_slice(&sz_page.to_le_bytes());
    dst.extend_from_slice(&committed.frames.to_le_bytes());
    dst.extend_from_slice(&committed.pages.to_le_bytes());
    dst.extend_from_slice(&committed.sum.a.to_le_bytes());
    dst.extend_from_slice(&committed.sum.b.to_le_bytes());
    dst.extend_from_slice(&salt1.to_be_bytes());
    dst.extend_from_slice(&salt2.to_be_bytes());
    let (x, y) = wal_cksum(dst, 0, 0, false);
    dst.extend_from_slice(&x.to_le_bytes());
    dst.extend_from_slice(&y.to_le_bytes());
}

/// The 48-byte header that publishes `committed` after `prev` (walIndexWriteHdr).
pub fn index_header(prev: Published, gen_: Generation, committed: Frontier, hdr: &mut Bytes) {
    let size = gen_.header.page_size;
    let stored = ((size & 0xff00) | (size >> 16)) as u16;
    write_wal_index_hdr(
        prev.change.wrapping_add(1),
        gen_.header.big_endian,
        stored,
        committed,
        gen_.header.salt1,
        gen_.header.salt2,
        hdr,
    );
}

/// Publish the committed frames' page numbers and hash slots, then both header
/// copies. Through the live writable map this is SQLite's own order (aPgno and
/// aHash, header copy 1, barrier, header copy 0) with no descriptor I/O, and it
/// answers the writer-locked pin of the header it wrote, as
/// refresh_writer_locked would. Without that map, or when a region lies past
/// it, the descriptor path below publishes. None asks the caller to take a
/// read mark itself.
pub fn publish_index_frames_after(
    p: &mut Pager,
    start: u32,
    gen_: Generation,
    committed: Frontier,
    frame_pages: &[u32],
    prev_hint: Option<Published>,
) -> Result<Option<LivePin>, Error> {
    let Some(shm) = p.files.shm else {
        return Err(Error::Busy);
    };
    if !p.files.shm_rw {
        return Err(Error::Busy);
    }
    match rw_pin(p, shm) {
        Some(pin) => {
            let done = publish_pinned(p, &pin, start, gen_, committed, frame_pages, prev_hint);
            drop(pin);
            match done {
                Ok(PinnedPublish::Published(live)) => return Ok(live),
                Ok(PinnedPublish::Unmapped) => {}
                Err(e) => return Err(e),
            }
        }
        None => {}
    }
    publish_index_fd(p, shm, start, gen_, committed, frame_pages)?;
    Ok(None)
}

/// What publish_pinned did: nothing (the descriptor path must publish), or
/// published, with the writer-locked pin when it may stand in for a read mark.
#[derive(Clone, Copy, Debug)]
pub enum PinnedPublish {
    Unmapped,
    Published(Option<LivePin>),
}

/// The mapped half of publish_index_frames_after; Unmapped before any store when the
/// map does not cover every region the frames land in.
pub fn publish_pinned(
    p: &mut Pager,
    pin: &SharedRwPin,
    start: u32,
    gen_: Generation,
    committed: Frontier,
    frame_pages: &[u32],
    prev_hint: Option<Published>,
) -> Result<PinnedPublish, Error> {
    if frame_pages.is_empty() {
        return Ok(PinnedPublish::Unmapped);
    }
    let top = shm_region(start as u64 + frame_pages.len() as u64);
    if (top + 1) * GUARD_SHM_REGION > pin.len() {
        return Ok(PinnedPublish::Unmapped);
    }
    // Region zero always backs a valid index; a later region must still be in
    // the file, so a recovery that shrank it never faults through the map.
    if top > 0 && (top + 1) * GUARD_SHM_REGION > slot_len(p.files.shm)? {
        return Ok(PinnedPublish::Unmapped);
    }
    let prev = match prev_hint {
        Some(hint) => {
            if hint.end != start
                || pin.load_u32_le(16) != start
                || pin.load_u32_le(64) != start
                || pin.load_u32_le(8) != hint.change
                || pin.load_u32_le(56) != hint.change
            {
                return Err(Error::Busy);
            }
            hint
        }
        None => {
            let p0 = pin_read_index(pin, &mut p.io.index)?.published;
            if p0.end != start {
                return Err(Error::Busy);
            }
            p0
        }
    };
    let mut current: Option<u64> = None;
    let mut i = 0u64;
    while i < frame_pages.len() as u64 {
        let frame = start as u64 + i + 1;
        let reg = shm_region(frame);
        if current != Some(reg) {
            shm_pin_prepare(pin, reg, frame)?;
            current = Some(reg);
        }
        shm_pin_append(pin, reg, frame, frame_pages[i as usize])?;
        i += 1;
    }
    index_header(prev, gen_, committed, &mut p.io.confirm);
    pin.fence_seq_cst();
    pin_store_header(pin, 48, &p.io.confirm)?;
    pin.fence_seq_cst();
    pin_store_header(pin, 0, &p.io.confirm)?;
    // Header copy 0 is the commit point: the transaction is visible in the WAL
    // index now (durable once the log is synced), so nothing below may fail it
    // back into abort_sealed. Under the write lock the header matches what we
    // just stored; read backfill before attempted (acquire) so a concurrent
    // passive checkpoint advancing both never yields backfill > attempted.
    let backfill = pin.load_u32_le(GUARD_SHM_BACKFILL);
    let attempted = pin.load_u32_le(GUARD_SHM_ATTEMPTED);
    if backfill > attempted || attempted > committed.frames {
        return Ok(PinnedPublish::Published(None));
    }
    let published = Published {
        change: prev.change.wrapping_add(1),
        end: committed.frames,
        pages: committed.pages,
        size: gen_.header.page_size,
        big: gen_.header.big_endian,
        salt1: gen_.header.salt1,
        salt2: gen_.header.salt2,
        sum1: committed.sum.a,
        sum2: committed.sum.b,
    };
    // A stock read-only reader needs some positive read mark at or below
    // mxFrame; after an empty recovery or reset none exists until a writer
    // takes one. This one leaves one through the map, else the caller re-pins.
    if !pin_mark_usable(pin, published.end) && !pin_claim_mark(p, pin, published.end) {
        return Ok(PinnedPublish::Published(None));
    }
    let slot = if published.end == 0 {
        ReadSlot::Zero
    } else {
        ReadSlot::Positive(1, published.end)
    };
    Ok(PinnedPublish::Published(Some(LivePin {
        published,
        slot,
        backfill,
        attempted,
    })))
}

/// walTryBeginRead's claim under the write lock, which bars any restart: a
/// free slot taken exclusively takes `end` through the map and is released.
/// A held read lock of this connection is never touched.
pub fn pin_claim_mark(p: &Pager, pin: &SharedRwPin, end: u32) -> bool {
    if p.read_lock_held || !p.tx_write_lock {
        return false;
    }
    let Some(shm) = p.files.shm else {
        return false;
    };
    for i in 1..GUARD_SHM_READERS {
        let start = GUARD_WAL_READ_LOCK + i;
        // Past the commit point a lock error only skips the slot.
        let Ok(true) = guard_try_slot(shm.raw, FlockMode::RangeExclusive { start, len: 1 }) else {
            continue;
        };
        let stored = pin.store_u32_le(GUARD_SHM_MARKS + i * 4, end);
        guard_unlock_raw(shm.raw, start, 1);
        return stored;
    }
    false
}

/// Whether aReadMark[1..4] holds a used mark at or below `end`.
pub fn pin_mark_usable(pin: &SharedRwPin, end: u32) -> bool {
    for i in 1..GUARD_SHM_READERS {
        let n = pin.load_u32_le(GUARD_SHM_MARKS + i * 4);
        if n != GUARD_MARK_UNUSED && n <= end {
            return true;
        }
    }
    false
}

pub fn publish_index_fd(
    p: &mut Pager,
    shm: FileRef,
    start: u32,
    gen_: Generation,
    committed: Frontier,
    frame_pages: &[u32],
) -> Result<(), Error> {
    let raw = shm.raw;
    let mut before = Bytes::new();
    let prev = match fd_io(raw, |fd| {
        let none = no_shm_maps();
        let mut none_scope = Scoped::new(none, drop_shm_maps);
        let none = &mut *none_scope;
        match guard_read_index(fd, none, &mut before) {
            Ok(idx) => Ok(idx.published),
            Err(e) => Err(e),
        }
    }) {
        Ok(v) => v,
        Err(e) => return Err(e),
    };
    if prev.end != start {
        return Err(Error::Busy);
    }
    let shm_len = slot_len(p.files.shm)?;
    let mut buf = vec![0; GUARD_SHM_REGION as usize];
    let mut part = Bytes::new();
    let mut current: Option<u64> = None;
    let mut i = 0u64;
    while i < frame_pages.len() as u64 {
        let frame = start as u64 + i + 1;
        let reg = shm_region(frame);
        match current {
            Some(cur) => {
                if cur != reg {
                    guard_flush_index_region(raw, cur, &buf)?;
                    current = None;
                }
            }
            None => {}
        }
        if current.is_none() {
            buf.clear();
            buf.resize(GUARD_SHM_REGION as usize, 0);
            if (reg + 1) * GUARD_SHM_REGION <= shm_len {
                if reg == 0 {
                    match fd_io(raw, |fd| {
                        guard_read_fd(
                            fd,
                            GUARD_SHM_PREFIX,
                            GUARD_SHM_REGION - GUARD_SHM_PREFIX,
                            &mut part,
                        )
                    }) {
                        Ok(_) => {}
                        Err(e) => return Err(e),
                    }
                    copy_bytes(
                        &mut buf,
                        GUARD_SHM_PREFIX,
                        &part,
                        0,
                        GUARD_SHM_REGION - GUARD_SHM_PREFIX,
                    );
                } else {
                    match fd_io(raw, |fd| {
                        guard_read_fd(fd, reg * GUARD_SHM_REGION, GUARD_SHM_REGION, &mut buf)
                    }) {
                        Ok(_) => {}
                        Err(e) => return Err(e),
                    }
                }
            }
            shm_region_prepare(&mut buf, reg, frame)?;
            current = Some(reg);
        }
        shm_append_prepared(&mut buf, reg, frame, frame_pages[i as usize])?;
        i += 1;
    }
    if let Some(cur) = current {
        guard_flush_index_region(raw, cur, &buf)?;
    }
    index_header(prev, gen_, committed, &mut p.io.confirm);
    guard_write_index_header(raw, &p.io.confirm)
}

pub fn reset_index_empty(p: &mut Pager, change: u32) -> Result<(), Error> {
    let Some(shm) = p.files.shm else {
        return Err(Error::Busy);
    };
    if !p.files.shm_rw {
        return Err(Error::Busy);
    }
    let raw = shm.raw;
    let shm_len = slot_len(p.files.shm)?;
    let regions: u64 = if shm_len < GUARD_SHM_REGION || shm_len % GUARD_SHM_REGION != 0 {
        1
    } else {
        shm_len / GUARD_SHM_REGION
    };
    let zero = vec![0; GUARD_SHM_REGION as usize];
    for r in 0..regions {
        guard_write(raw, r * GUARD_SHM_REGION, &zero)?;
    }
    let mut hdr = Bytes::with_capacity(48);
    write_wal_index_hdr(change, false, 0, EMPTY_FRONTIER, 0, 0, &mut hdr);
    let mut tail = Bytes::with_capacity(40);
    tail.extend_from_slice(&0u32.to_le_bytes());
    tail.extend_from_slice(&0u32.to_le_bytes());
    tail.extend_from_slice(&GUARD_MARK_UNUSED.to_le_bytes());
    tail.extend_from_slice(&GUARD_MARK_UNUSED.to_le_bytes());
    tail.extend_from_slice(&GUARD_MARK_UNUSED.to_le_bytes());
    tail.extend_from_slice(&GUARD_MARK_UNUSED.to_le_bytes());
    tail.extend_from_slice(&0u32.to_le_bytes());
    tail.extend_from_slice(&0u32.to_le_bytes());
    tail.extend_from_slice(&0u32.to_le_bytes());
    tail.extend_from_slice(&0u32.to_le_bytes());
    guard_write(raw, 96, &tail)?;
    guard_write_index_header(raw, &hdr)
}

/// SQLite walRestartHdr: reset the published header to mxFrame 0, bump the
/// first salt and reset the checkpoint block while preserving the lock bytes.
/// Caller holds the checkpoint/write/read exclusion locks.
pub fn reset_index_truncate(p: &mut Pager) -> Result<Published, Error> {
    let Some(shm) = p.files.shm else {
        return Err(Error::Busy);
    };
    if !p.files.shm_rw {
        return Err(Error::Busy);
    }
    let raw = shm.raw;
    let old = match sample_published(p)? {
        Some(pub_) => pub_,
        None => return Err(Error::Busy),
    };
    let salt1 = old.salt1.wrapping_add(1);
    let salt2 = old.salt2.wrapping_add(1);
    let change = old.change.wrapping_add(1);
    let mut hdr = Bytes::with_capacity(48);
    write_wal_index_hdr(change, old.big, 0, EMPTY_FRONTIER, salt1, salt2, &mut hdr);
    // Arm poisoning and local token invalidation before the first SHM write:
    // any failure between the zero-frame header and checkpoint reset leaves the
    // shared index half-published, so this pager must never trust its old pin.
    let before_phase = p.phase;
    p.phase = Phase::Poisoned;
    p.wal_token = None;
    let wrote = 'try_1: {
        match guard_write_index_header(raw, &hdr) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        // nBackfill, aReadMark[0..4] (offsets 96..120); leave lock bytes 120..128.
        let mut ckpt = Bytes::with_capacity(24);
        ckpt.extend_from_slice(&0u32.to_le_bytes());
        ckpt.extend_from_slice(&0u32.to_le_bytes());
        ckpt.extend_from_slice(&GUARD_MARK_UNUSED.to_le_bytes());
        ckpt.extend_from_slice(&GUARD_MARK_UNUSED.to_le_bytes());
        ckpt.extend_from_slice(&GUARD_MARK_UNUSED.to_le_bytes());
        ckpt.extend_from_slice(&GUARD_MARK_UNUSED.to_le_bytes());
        match guard_write(raw, GUARD_SHM_BACKFILL, &ckpt) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        let mut tail = Bytes::with_capacity(8);
        tail.extend_from_slice(&0u32.to_le_bytes());
        tail.extend_from_slice(&0u32.to_le_bytes());
        match guard_write(raw, GUARD_SHM_ATTEMPTED, &tail) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(true)
    };
    if let Err(e) = wrote {
        return Err(e);
    }
    let pubd = Published {
        change,
        end: 0,
        pages: 0,
        size: 0,
        big: old.big,
        salt1,
        salt2,
        sum1: 0,
        sum2: 0,
    };
    p.phase = before_phase;
    p.wal_token = Some(pubd);
    match p.lease.guard {
        Guard::Live(_) => {
            p.lease.guard = Guard::Live(LivePin {
                published: pubd,
                slot: ReadSlot::Zero,
                backfill: 0,
                attempted: 0,
            });
        }
        _ => {}
    }
    p.read_lock_held = false;
    Ok(pubd)
}

pub fn reset_index_for_generation(p: &mut Pager) -> Result<(), Error> {
    if !matches!(p.lease.access, Access::SharedWriter) || !matches!(p.lease.guard, Guard::Live(_)) {
        return Ok(());
    }
    let cur = match sample_published(p)? {
        Some(pub_) => pub_,
        None => return Err(Error::Busy),
    };
    if cur.end == 0 {
        return Ok(());
    }
    let change = cur.change.wrapping_add(1);
    let before_phase = p.phase;
    p.phase = Phase::Poisoned;
    p.wal_token = None;
    reset_index_empty(p, change)?;
    let pubd = Published {
        change,
        end: 0,
        pages: 0,
        size: 0,
        big: false,
        salt1: 0,
        salt2: 0,
        sum1: 0,
        sum2: 0,
    };
    p.phase = before_phase;
    p.wal_token = Some(pubd);
    p.lease.guard = Guard::Live(LivePin {
        published: pubd,
        slot: ReadSlot::Zero,
        backfill: 0,
        attempted: 0,
    });
    p.read_lock_held = false;
    Ok(())
}

pub fn guard_restore_main_shared_raw(raw: i32) -> bool {
    let mut ok = true;
    if !matches!(target_os(), Os::MacOs) {
        let whole_ok = match guard_try_slot(raw, FlockMode::SharedNonBlocking) {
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
    let range_ok = match guard_try_slot(
        raw,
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
    ok && range_ok
}

pub fn guard_restore_main_shared(main: FileRef) -> bool {
    guard_restore_main_shared_raw(main.raw)
}

pub fn guard_restore_or_poison(p: &mut Pager, main: FileRef) -> bool {
    if guard_restore_main_shared(main) {
        return true;
    }
    p.phase = Phase::Poisoned;
    p.lock_exclusive_mode = false;
    let _ = guard_unlock_main(main.raw);
    false
}

pub fn upgrade_shared_writer(p: &mut Pager) -> Result<(), Error> {
    {
        let deadline = guard_deadline(p);
        upgrade_shared_writer_until(p, deadline)
    }
}

/// Move `p` into the idle-locked exclusive WAL state once both the exclusive
/// main lock and the full `-shm` lock span (`WRITE..=DMS`) are held.
pub fn enter_idle_locked(p: &mut Pager) {
    p.lease.access = Access::Exclusive;
    p.lease.guard = Guard::IdleLocked;
    p.idle_append = None;
    p.wal_token = None;
    p.tx_snap = None;
    p.tx_write_lock = false;
    p.read_lock_held = false;
    p.main_lock = MainLock::None;
}

/// Upgrade a live shared WAL writer's main lock and `-shm` lock span
/// (`WRITE..=DMS`) to exclusive without changing `p.lease` yet, so callers that
/// refresh before leaving `.SharedWriter` (such as `wal_close`) can skip I/O on
/// contended closes. On contention or failure before both locks are held,
/// restores the shared main lock or poisons `p`.
pub fn lock_shared_writer_exclusive_until(p: &mut Pager, deadline: u64) -> Result<(), Error> {
    let Guard::Live(_) = p.lease.guard else {
        return Err(Error::Busy);
    };
    let Some(main) = p.files.main else {
        return Err(Error::Busy);
    };
    let Some(shm) = p.files.shm else {
        return Err(Error::Busy);
    };
    release_read_lock(p);
    if matches!(p.phase, Phase::Poisoned) || p.read_lock_held {
        return Err(Error::Io);
    }
    let mut wait = GUARD_WAIT_MIN_NS;
    loop {
        match guard_try_upgrade_main_exclusive(main.raw)? {
            MainUpgrade::Upgraded => break,
            MainUpgrade::Busy => {}
            MainUpgrade::Lost => {
                p.phase = Phase::Poisoned;
                p.lock_exclusive_mode = false;
                let _ = guard_unlock_main(main.raw);
                return Err(Error::Io);
            }
        }
        if deadline == 0 {
            return Err(Error::Busy);
        }
        let now = now_ns();
        if now >= deadline {
            return Err(Error::Busy);
        }
        let nap = (deadline - now).min(wait);
        guard_backoff_sleep(nap);
        wait = (wait * 2).min(GUARD_WAIT_MAX_NS);
    }
    let span = GUARD_SQLITE_SHM_DMS - GUARD_WAL_WRITE_LOCK;
    let upgraded_shm = match guard_wait_for_slot(
        p,
        shm.raw,
        FlockMode::RangeExclusive {
            start: GUARD_WAL_WRITE_LOCK,
            len: span + 1,
        },
        deadline,
    ) {
        Ok(v) => v,
        Err(e) => {
            let _ = guard_restore_or_poison(p, main);
            return Err(e);
        }
    };
    if !upgraded_shm {
        if !guard_restore_or_poison(p, main) {
            return Err(Error::Io);
        }
        return Err(Error::Busy);
    };
    Ok(())
}

pub fn upgrade_shared_writer_until(p: &mut Pager, deadline: u64) -> Result<(), Error> {
    if !matches!(p.lease.access, Access::SharedWriter) {
        return Ok(());
    }
    lock_shared_writer_exclusive_until(p, deadline)?;
    enter_idle_locked(p);
    Ok(())
}

/// Best-effort release of an exclusive guard after a failed WAL->DELETE
/// transition so another connection is never left blocked behind a poisoned
/// or partially transitioned handle.
pub fn release_exclusive_guard(p: &mut Pager) {
    let mut released = true;
    if matches!(p.lease.access, Access::Exclusive) {
        if matches!(p.lease.guard, Guard::IdleLocked)
            && let Some(shm) = p.files.shm
        {
            let span: u64 = GUARD_SQLITE_SHM_DMS - GUARD_WAL_WRITE_LOCK;
            if !guard_unlock_try(shm.raw, GUARD_WAL_WRITE_LOCK, span + 1) {
                released = false;
            }
        }
        if let Some(main) = p.files.main {
            if !guard_unlock_main(main.raw) {
                released = false;
            }
            if released {
                p.lease.guard = Guard::Watch;
                p.idle_append = None;
                p.main_lock = MainLock::None;
            }
        }
    }
    if released {
        p.tx_write_lock = false;
        p.read_lock_held = false;
        p.tx_snap = None;
    } else {
        p.phase = Phase::Poisoned;
    }
}

/// The exclusive half every WAL handback shares: under the exclusive main
/// lock, create or reopen the index, hold its whole lock span exclusively and
/// rebuild it from the log. Answers the index descriptor.
pub fn claim_wal_index(p: &mut Pager) -> Result<i32, Error> {
    if matches!(p.phase, Phase::Poisoned) {
        return Err(Error::Io);
    }
    if !matches!(p.snap.base, Base::Wal(_)) || !matches!(p.phase, Phase::Snapshot) {
        return Err(Error::Busy);
    }
    if in_transaction(p) {
        return Err(Error::Transaction);
    }
    if !shared_wal_supported() {
        return Err(Error::Unsupported);
    }
    if p.files.main.is_none() || is_virtual(p) {
        return Err(Error::Busy);
    }
    if !matches!(journal_mode(header(p)), MainMode::Wal) {
        return Err(Error::Busy);
    }
    if !matches!(p.lease.guard, Guard::IdleLocked)
        && !matches!(p.lease.guard, Guard::Watch)
        && !matches!(p.lease.guard, Guard::Private)
    {
        return Err(Error::Busy);
    }
    let size = p.pool.geometry.size;
    if !page_size_valid(size) {
        return Err(Error::Corrupt);
    }
    let was_idle = matches!(p.lease.guard, Guard::IdleLocked);
    // Recovery rewrites the index headers, and the hold this claim ends or
    // keeps starts over.
    p.idle_append = None;
    let mut created = false;
    if p.files.shm.is_none() {
        let (opened, is_new) = match guard_create_shm(&p.files.shm_name, ShmCreate::Required)? {
            ShmOpen::Created(file) => (file, true),
            ShmOpen::Adopted(file) => (file, false),
            ShmOpen::Unavailable => return Err(Error::Busy),
        };
        if let Err(e) = guard_shm_distinct(&p.files, opened.id) {
            let mut slot: Option<FileRef> = Some(opened);
            close_slot(&mut slot);
            return Err(e);
        }
        p.files.shm = Some(opened);
        p.files.made_shm = is_new;
        p.files.shm_rw = true;
        created = is_new;
    }
    if !p.files.shm_rw {
        return Err(Error::Busy);
    }
    let Some(shm) = p.files.shm else {
        return Err(Error::Busy);
    };
    let raw = shm.raw;
    let span: u64 = GUARD_SQLITE_SHM_DMS - GUARD_WAL_WRITE_LOCK;
    if !was_idle
        && !guard_try_slot(
            raw,
            FlockMode::RangeExclusive {
                start: GUARD_WAL_WRITE_LOCK,
                len: span + 1,
            },
        )?
    {
        return Err(Error::Busy);
    }
    let recovered = 'try_2: {
        match guard_verify_names(&p.files, LinkPolicy::Single) {
            Ok(v) => v,
            Err(e) => break 'try_2 Err(e),
        };
        match guard_recover(p, shm, size) {
            Ok(v) => v,
            Err(e) => break 'try_2 Err(e),
        };
        Ok(true)
    };
    if let Err(e) = recovered {
        // Unlink a freshly created index only while still holding both the
        // exclusive main lock and the full exclusive -shm span (WRITE..=DMS).
        if created
            && !was_idle
            && matches!(p.lease.access, Access::Exclusive)
            && matches!(p.main_lock, MainLock::Exclusive)
        {
            let main_ok = match p.files.main {
                Some(main) => {
                    matches!(p.lease.scope, LeaseScope::PrivateVolume)
                        || check_name(&p.files.path, main, LinkPolicy::AllowAliases).is_ok()
                }
                None => false,
            };
            if main_ok {
                let verified = guard_verify_slot(raw, &p.files.shm_name, LinkPolicy::Single);
                let made = match verified {
                    Ok(st) => Some(st),
                    Err(_) => None,
                };
                cleanup_created_file(&p.files.shm_name, made, LinkPolicy::Single);
            }
        }
        if !was_idle {
            guard_unlock_raw(raw, GUARD_WAL_WRITE_LOCK, span + 1);
        }
        if created {
            close_slot(&mut p.files.shm);
            p.files.shm = None;
            p.files.made_shm = false;
            p.files.shm_rw = false;
        }
        return Err(e);
    }
    p.files.recovered = true;
    Ok(raw)
}

/// PRAGMA journal_mode=WAL under locking_mode=EXCLUSIVE: keep the exclusive
/// main lock already held, claim the index and stay exclusive (the state
/// upgrade_shared_writer reaches), so no peer ever slips in between.
pub fn keep_wal_exclusive(p: &mut Pager) -> Result<(), Error> {
    if !matches!(p.lease.access, Access::Exclusive) {
        return Err(Error::Busy);
    }
    let _ = claim_wal_index(p)?;
    enter_idle_locked(p);
    Ok(())
}

pub fn downgrade_wal_writer(p: &mut Pager) -> Result<(), Error> {
    if !matches!(p.lease.access, Access::Exclusive) {
        return Ok(());
    }
    // Never report a successful downgrade unless the shared WAL lease was
    // actually restored; failed mode transitions depend on this to poison and
    // release the exclusive guard instead of stranding it.
    let raw = claim_wal_index(p)?;
    let Some(main) = p.files.main else {
        return Err(Error::Io);
    };
    let span: u64 = GUARD_SQLITE_SHM_DMS - GUARD_WAL_WRITE_LOCK;
    // Release the write span first, convert the exclusive DMS to shared, take
    // a read mark, then downgrade main last. An idle WAL connection keeps only
    // the shared DMS and main range, never a recovery or read lock.
    guard_unlock(raw, GUARD_WAL_WRITE_LOCK, span)?;
    if !guard_try_slot(
        raw,
        FlockMode::RangeShared {
            start: GUARD_SQLITE_SHM_DMS,
            len: 1,
        },
    )? {
        return Err(Error::Busy);
    }
    let Some(shm) = p.files.shm else {
        return Err(Error::Io);
    };
    check_name(&p.files.shm_name, shm, LinkPolicy::Single)?;
    let pin_holder = fd_io(raw, |fd| {
        pin_live(
            fd,
            IndexRights::ReadWrite,
            &Some(p.files.shm_name.to_string()),
        )
    });
    let pin = match pin_holder {
        Ok(v) => v,
        Err(e) => return Err(e),
    };
    let main_ok = if !matches!(target_os(), Os::MacOs) {
        guard_try_slot(main.raw, FlockMode::SharedNonBlocking)?
    } else {
        true
    };
    if !main_ok {
        guard_unlock_raw(raw, GUARD_WAL_READ_LOCK + read_lock_index(pin.slot), 1);
        guard_unlock_raw(raw, GUARD_SQLITE_SHM_DMS, 1);
        return Err(Error::Busy);
    }
    if !guard_try_slot(
        main.raw,
        FlockMode::RangeShared {
            start: GUARD_LOCK_START,
            len: GUARD_LOCK_LEN,
        },
    )? {
        guard_unlock_raw(raw, GUARD_WAL_READ_LOCK + read_lock_index(pin.slot), 1);
        guard_unlock_raw(raw, GUARD_SQLITE_SHM_DMS, 1);
        return Err(Error::Busy);
    }
    p.lease.access = Access::SharedWriter;
    p.lease.guard = Guard::Live(pin);
    p.read_lock_held = true;
    p.main_lock = MainLock::None;
    p.tx_snap = None;
    p.tx_write_lock = false;
    // Recovery may index frames the local snapshot never saw (a RESTART keeps
    // the log's bytes while clearing its frontier), so the next refresh must
    // reload rather than trust an unchanged token.
    p.wal_token = None;
    Ok(())
}
