use crate::*;

/// Remember a slot that now holds a private frame, so the transaction's
/// teardown visits only these. Past twice the pool's size (spill churn), the
/// list is rebuilt from the frames that still hold private tags: amortized O(1).
pub fn note_private(pool: &mut BufferPool, slot: FrameId) {
    if pool.private_slots.len() as u64 >= 2 * pool.frames.len() as u64 + 16 {
        pool.private_slots.clear();
        for i in 0..pool.frames.len() as u64 {
            if let Some(f) = pool.frames[i as usize]
                && matches!(f.tag.version, VersionKey::Private(_))
            {
                pool.private_slots.push(i as u32);
            }
        }
    }
    pool.private_slots.push(slot.raw);
}

pub fn load_bytes(
    pool: &mut BufferPool,
    slot: FrameId,
    tag: Tag,
    stamp: Epoch,
    data: &[u8],
) -> Result<Ticket, Error> {
    if data.len() as u64 != pool.geometry.size {
        return Err(Error::Corrupt);
    }
    copy_bytes(
        &mut pool.slabs[slot.raw as usize],
        0,
        data,
        0,
        data.len() as u64,
    );
    assign_frame(pool, slot, tag, stamp)
}

/// Lower or raise the frame ceiling in place. Frames at or past a lower
/// ceiling are evicted (a private version spills first), so every
/// surviving ticket stays valid and no dirty page is lost.
pub fn resize_pool(p: &mut Pager, frames: u64) -> Result<(), Error> {
    if matches!(p.phase, Phase::Poisoned) {
        return Err(Error::Io);
    }
    if frames < 4 || frames > 32768 {
        return Err(Error::ResourceLimit);
    }
    let have = p.pool.frames.len() as u64;
    if frames < have {
        for i in frames..have {
            evict(p, FrameId::of(i))?;
        }
        p.pool.free -= have - frames;
        p.pool.frames.truncate(frames as usize);
        p.pool.slabs.truncate(frames as usize);
        if p.pool.hand as u64 >= frames {
            p.pool.hand = 0;
        }
    }
    p.pool.ceiling = frames as u32;
    if !p.pool.recent.is_empty() {
        reset_ghosts(&mut p.pool);
    }
    memo_after_resize(p, frames < have);
    Ok(())
}

pub fn require_edit(p: &Pager) -> Result<(), Error> {
    let Proof::Closed(lease, snap) = p.proof else {
        return Err(Error::Corrupt);
    };
    if !matches!(p.phase, Phase::Editing)
        || p.edits.live.is_none()
        || lease != p.lease.id
        || snap != p.snap.id
    {
        return Err(Error::Corrupt);
    };
    Ok(())
}

/// The source borrow ends before eviction. Only a clean tag with durable
/// backing may be stolen at capacity. A private predecessor must spill.
pub fn fork_frame(p: &mut Pager, from: Ticket, version: VersionId) -> Result<Ticket, Error> {
    require_edit(p)?;
    require_current(&p.pool, from)?;
    let tag = Tag {
        page: from.tag.page,
        version: VersionKey::Private(version),
    };
    if version.raw == 0 || resident(&p.pool, tag).is_some() {
        return Err(Error::Corrupt);
    }
    let stamp = tick(&mut p.clock)?;
    if !matches!(from.tag.version, VersionKey::Private(_))
        && p.pool.frames.len() as u64 == p.pool.ceiling as u64
        && vacancy(&p.pool).is_none()
    {
        if matches!(p.lease.scope, LeaseScope::PrivateVolume) && p.pool.memory_dirty_count != 0 {
            match p.pool.frames[from.slot.raw as usize] {
                Some(sf) => {
                    if sf.memory_dirty {
                        flush_memory_frame(p, from.slot)?;
                    }
                }
                None => {}
            }
        }
        invalidate(&mut p.pool, from.tag);
        return assign_frame(&mut p.pool, from.slot, tag, stamp);
    }
    // One copy: the page goes to the fork buffer before eviction can touch
    // its source, then that buffer becomes the reserved frame's slab.
    p.io.fork.clear();
    p.io.fork.extend_from_slice(frame_view(&p.pool, from)?);
    let slot = reserve_frame(p)?;
    std::mem::swap(&mut p.pool.slabs[slot.raw as usize], &mut p.io.fork);
    assign_frame(&mut p.pool, slot, tag, stamp)
}

pub fn fault_private(p: &mut Pager, tag: Tag, v: VersionId) -> Result<Ticket, Error> {
    let mut node = get_version(&mut p.work, v)?;
    if node.page != tag.page {
        return Err(Error::Corrupt);
    }
    let Body::Spilled(body) = node.body else {
        return Err(Error::Corrupt);
    };
    p.io.proof_run = None;
    {
        let size = p.pool.geometry.size;
        read_body(&mut p.work, body, tag.page, size, &mut p.io.read)
    }?;
    let slot = reserve_frame(p)?;
    let stamp = tick(&mut p.clock)?;
    let hit = load_bytes(&mut p.pool, slot, tag, stamp, &p.io.read)?;
    node.body = Body::Resident(Some(body));
    put_version(&mut p.work, v, node)?;
    Ok(hit)
}

// A contiguous physical read can include inter-frame headers, but never
// more than one origin. Resolve every prospective member before extending.
#[derive(Clone, Copy, Debug)]
pub struct Lookahead {
    pub direction: i32,
    pub pages: u64,
}

pub fn lookahead(pool: &BufferPool, id: PageId, hint: ReadHint) -> Lookahead {
    let single = Lookahead {
        direction: 0,
        pages: 1,
    };
    // A point lookup never speculates: a neighbour would evict a live leaf.
    if matches!(hint, ReadHint::Branch)
        || matches!(hint, ReadHint::ProofStream)
        || matches!(hint, ReadHint::Seek)
    {
        return single;
    }
    let (edge, old, width) = match pool.prior {
        ReadRun::Start => return single,
        ReadRun::Last(last) => (last, 0i32, 1u32),
        ReadRun::Run(last, dir, count) => (last, dir, count),
    };
    let gap = id.raw as i64 - edge.raw as i64;
    if gap == 0 || gap < -2 || gap > 2 {
        return single;
    }
    let mut dir = gap as i32;
    if old != 0 && (old < 0) != (dir < 0) {
        return single;
    }
    let mut limit = WINDOW_BYTES / pool.geometry.size;
    if let ReadHint::Chain(step, wanted) = hint {
        if wanted == 0 || (step != 0 && (step < 0) != (dir < 0)) {
            return single;
        }
        if step == 2 || step == -2 {
            dir = step;
        }
        let links = 1 + (wanted - 1) / (pool.geometry.usable - 4);
        limit = limit.min(if dir == 2 || dir == -2 {
            2 * links - 1
        } else {
            links
        });
    }
    if dir == 2 || dir == -2 {
        limit = limit.min(CHAIN_WINDOW_BYTES / pool.geometry.size);
    }
    let n = (pool.ceiling as u64).min(limit.min(width as u64 * 4));
    Lookahead {
        direction: dir,
        pages: n.max(1),
    }
}

pub fn source_stride(g: Geometry, tag: Tag) -> u64 {
    match tag.version {
        VersionKey::Hot(_, _) => g.size + 8,
        VersionKey::Wal(_, _) => g.size + WAL_FRAME_HEADER_LEN,
        _ => g.size,
    }
}

// Committed reads use bounded u64 arithmetic. A gap, including the lock
// page, ends a run; no physical seek may bridge that gap.
pub fn adjacent(g: Geometry, t: Tag, back: bool, k: u64) -> Option<Tag> {
    if k == 0 {
        return Some(t);
    }
    let n = t.page.raw as u64;
    if k > WINDOW_BYTES / g.size || (back && k >= n) || (!back && k > MAX_DB_PAGES - n) {
        return None;
    }
    let pg = if back { n - k } else { n + k };
    if pg == lock_page(g) {
        return None;
    }
    let v = match t.version {
        VersionKey::Main(e) => VersionKey::Main(e),
        VersionKey::Wal(e, f) => {
            let frame = f.raw as u64;
            if (back && frame <= k) || (!back && k > MAX_DB_PAGES - frame) {
                return None;
            }
            let pos = if back { frame - k } else { frame + k };
            VersionKey::Wal(e, WalFrame { raw: pos as u32 })
        }
        VersionKey::Hot(e, off) => {
            let delta = k * source_stride(g, t);
            if off > MAX_FILE_LEN || (back && off <= delta) || (!back && delta > MAX_FILE_LEN - off)
            {
                return None;
            }
            VersionKey::Hot(e, if back { off - delta } else { off + delta })
        }
        _ => return None,
    };
    Some(Tag {
        page: PageId { raw: pg as u32 },
        version: v,
    })
}

/// A replacement owner may truncate the same WAL instead of rewriting it.
/// Check identity before reporting a short read or exposing a successful fill.
pub fn finish_fill_read(p: &mut Pager, read: Result<(), Error>, len: u64) -> Result<(), Error> {
    if let Err(e) = read {
        if matches!(p.snap.base, Base::Wal(_)) && matches!(e, Error::Truncated | Error::Io) {
            check_read_lease(p)?;
        }
        return Err(e);
    }
    p.bytes_read += len;
    if private_edit_pinned(p) {
        if matches!(p.phase, Phase::Editing | Phase::Armed) {
            return Ok(());
        }
        if is_rollback_dynamic(p) && !matches!(p.main_lock, MainLock::None) {
            return Ok(());
        }
    }
    check_read_lease(p)
}

pub fn read_run(
    p: &mut Pager,
    tag: Tag,
    at: VisibilityAt,
    ahead: Lookahead,
) -> Result<ProofRun, Error> {
    p.io.proof_run = None;
    let g = p.pool.geometry;
    let stride = source_stride(g, tag);
    let limit = ahead.pages.min(1 + (WINDOW_BYTES - g.size) / stride);
    let back = ahead.direction < 0;
    let mut first = tag;
    let mut count = 1u64;
    while count < limit {
        let Some(next) = adjacent(g, tag, back, count) else {
            break;
        };
        if next.page.raw as u64 > visible_count(p, at) {
            break;
        }
        let origin = source_of(p, next.page, at)?;
        if tag_for(p, next.page, origin)? != next {
            break;
        }
        if back {
            first = next;
        }
        count += 1;
    }
    let len = (count - 1) * stride + g.size;
    if matches!(first.version, VersionKey::Virtual(_)) {
        let stamp = tick(&mut p.clock)?;
        if first.page.raw != 1 || count != 1 {
            return Err(Error::Corrupt);
        }
        {
            let head = p.snap.head;
            make_virtual_page(head, &mut p.io.read)
        }?;
        return Ok(ProofRun {
            first,
            offset: 0,
            stride: stride as u32,
            count: count as u32,
            stamp,
        });
    }
    let stored = stored_at(p, first)?;
    if stored.file.is_none() && p.pool.memory_dirty_count != 0 {
        flush_memory(p)?;
    }
    let stamp = tick(&mut p.clock)?;
    if len > u64::MAX - p.bytes_read {
        return Err(Error::ResourceLimit);
    }
    let read = read_stored(&p.memory, stored, len, &mut p.io.read);
    finish_fill_read(p, read, len)?;
    Ok(ProofRun {
        first,
        offset: stored.offset,
        stride: stride as u32,
        count: count as u32,
        stamp,
    })
}

/// A stored committed version: a byte offset into a private volume's
/// memory (no file) or into an open descriptor.
#[derive(Clone, Copy, Debug)]
pub struct Stored {
    pub file: Option<FileRef>,
    pub offset: u64,
}

// The descriptor and byte offset of a stored committed version. The open
// descriptor keeps its identity; unpinned fills recheck the lease after a read.
pub fn stored_at(p: &Pager, tag: Tag) -> Result<Stored, Error> {
    let g = p.pool.geometry;
    if matches!(p.lease.scope, LeaseScope::PrivateVolume)
        && matches!(tag.version, VersionKey::Main(_))
    {
        return Ok(Stored {
            file: None,
            offset: page_offset(g, tag.page)?,
        });
    }
    let (slot, offset) = match tag.version {
        VersionKey::Main(_) => (p.files.main, page_offset(g, tag.page)?),
        VersionKey::Hot(_, off) => (p.files.journal, off),
        VersionKey::Wal(_, frame) => (p.files.wal, frame_offset(g, frame)? + WAL_FRAME_HEADER_LEN),
        _ => return Err(Error::Corrupt),
    };
    if slot.is_none() {
        return Err(Error::Io);
    }
    Ok(Stored { file: slot, offset })
}

/// Replace `dst` with `len` stored bytes.
pub fn read_stored(
    memory: &MemoryBase,
    at: Stored,
    len: u64,
    dst: &mut Bytes,
) -> Result<(), Error> {
    match at.file {
        Some(file) => read_slot(file, at.offset, len, dst),
        None => memory.read(at.offset, len, dst),
    }
}

pub fn fill_single_into(
    p: &mut Pager,
    slot: FrameId,
    tag: Tag,
    at: Stored,
    hint: ReadHint,
) -> Result<Ticket, Error> {
    if at.file.is_none() && p.pool.memory_dirty_count != 0 {
        flush_memory(p)?;
    }
    let size = p.pool.geometry.size;
    let read = read_stored(&p.memory, at, size, &mut p.pool.slabs[slot.raw as usize]);
    if read.is_err() {
        p.pool.slabs[slot.raw as usize].resize(size as usize, 0);
    }
    finish_fill_read(p, read, size)?;
    if !matches!(hint, ReadHint::Branch) {
        p.pool.prior = ReadRun::Last(tag.page);
    }
    let stamp = tick(&mut p.clock)?;
    let hit = assign_frame(&mut p.pool, slot, tag, stamp)?;
    touch_frame(&mut p.pool, slot, hint);
    Ok(hit)
}

/// One committed page, read into the buffer of the frame it will occupy.
/// A failed read or lease check leaves that frame vacant.
pub fn fill_single(p: &mut Pager, tag: Tag, hint: ReadHint) -> Result<Ticket, Error> {
    p.io.proof_run = None;
    let at = stored_at(p, tag)?;
    if p.pool.geometry.size > u64::MAX - p.bytes_read {
        return Err(Error::ResourceLimit);
    }
    let slot = reserve_frame(p)?;
    fill_single_into(p, slot, tag, at, hint)
}

/// Reserve a vacant or newly grown frame without evicting any resident page.
pub fn spare_slot(pool: &mut BufferPool) -> Result<Option<FrameId>, Error> {
    if let Some(free) = vacancy(pool) {
        return Ok(Some(free));
    }
    if (pool.frames.len() as u64) < pool.ceiling as u64 {
        return Ok(Some(grow_pool(pool)?));
    }
    Ok(None)
}

/// Choose a frame for a committed scan miss. Uses any spare slot first; when
/// full, leaves resident pages untouched on first touch and admits only pages
/// that repeat in `pool.recent` (never while private dirty frames are live, so
/// scans cannot force spill I/O).
pub fn scan_slot(p: &mut Pager, page: PageId) -> Result<Option<FrameId>, Error> {
    if let Some(slot) = spare_slot(&mut p.pool)? {
        return Ok(Some(slot));
    }
    if p.edits.heads.count != 0 || !p.pool.private_slots.is_empty() || p.pool.recent.is_empty() {
        return Ok(None);
    }
    let j = page.raw as u64 & (p.pool.recent.len() as u64 - 1);
    match p.pool.recent[j as usize] {
        Some(seen) => {
            if seen.raw == page.raw {
                return Ok(Some(reserve_frame(p)?));
            }
        }
        None => {}
    }
    p.pool.recent[j as usize] = Some(page);
    Ok(None)
}

pub fn note_scan_hit(p: &mut Pager, edit_hit: bool, gen_: u64, t: Ticket) {
    if edit_hit {
        edit_memo_note(p, t);
    } else if gen_ != 0 {
        memo_note(p, gen_, t);
    }
}

pub fn admit_scan_span(
    p: &mut Pager,
    tag: Tag,
    span: Span,
    edit_hit: bool,
    gen_: u64,
) -> Result<ScanPage, Error> {
    let Some(slot) = scan_slot(p, tag.page)? else {
        return Ok(ScanPage::Window(span));
    };
    let stamp = tick(&mut p.clock)?;
    let hit = load_bytes(&mut p.pool, slot, tag, stamp, view_span(&p.io.read, span))?;
    touch_frame(&mut p.pool, slot, ReadHint::Scan);
    note_scan_hit(p, edit_hit, gen_, hit);
    Ok(ScanPage::Pooled(hit))
}

pub fn scan_read_run(p: &mut Pager, tag: Tag, ahead: Lookahead) -> Result<Span, Error> {
    let run = read_run(p, tag, VisibilityAt::Current, ahead)?;
    remember_run(&mut p.pool, tag, ahead, run.count)?;
    let Some(span) = window_span(p, run, tag) else {
        return Err(Error::Corrupt);
    };
    p.io.proof_run = Some(run);
    Ok(span)
}

/// A scanned page, borrowed from a pool frame or the read-ahead window.
#[derive(Clone, Copy, Debug)]
pub enum ScanPage {
    Pooled(Ticket),
    Window(Span),
}

pub fn scan_into(p: &mut Pager, id: PageId, out: &mut Bytes) -> Result<(), Error> {
    let page = scan_page(p, id)?;
    out.extend_from_slice(scan_view(p, page)?);
    Ok(())
}

pub fn scan_view(p: &Pager, page: ScanPage) -> Result<&[u8], Error> {
    match page {
        ScanPage::Pooled(t) => page_view(p, t),
        ScanPage::Window(span) => Ok(view_span(&p.io.read, span)),
    }
}

/// Resolve each scan request (including private versions). Committed misses
/// populate spare pool slots with `.Stream` heat and, when the pool is full
/// with no live private frames, admit only pages that repeat in `pool.recent`
/// so repeated scans hit the buffer pool while one-shot scans spare a hot
/// working set. Unadmitted misses borrow the shared read-ahead window until a
/// physical refill or private fault retires it.
pub fn scan_page(p: &mut Pager, id: PageId) -> Result<ScanPage, Error> {
    if id.raw == 0 || id.raw as u64 > page_count(p) {
        return Err(Error::Truncated);
    }
    let mut gen_ = 0u64;
    let edit_hit = p.edits.heads.count != 0;
    if edit_hit {
        if p.fast_paths
            && matches!(p.phase, Phase::Editing)
            && let Some(t) = edit_memo_fetch(p, id.raw, ReadHint::Scan)?
        {
            return Ok(ScanPage::Pooled(t));
        }
    } else {
        gen_ = memo_gen(p);
        if let Some(t) = memo_fetch(p, id.raw, gen_, ReadHint::Scan)? {
            return Ok(ScanPage::Pooled(t));
        }
    }
    if matches!(p.phase, Phase::Poisoned) {
        return Err(Error::Io);
    }
    let tag = resolve_tag(p, id, VisibilityAt::Current)?;
    count_request(p)?;
    if let Some(t) = resident(&p.pool, tag) {
        touch_frame(&mut p.pool, t.slot, ReadHint::Scan);
        note_scan_hit(p, edit_hit, gen_, t);
        return Ok(ScanPage::Pooled(t));
    }
    if matches!(tag.version, VersionKey::Private(_)) || matches!(p.proof, Proof::Checking) {
        return Ok(ScanPage::Pooled(fill_resolved(
            p,
            tag,
            VisibilityAt::Current,
            ReadHint::Scan,
        )?));
    }
    if let Some(run) = p.io.proof_run
        && let Some(span) = window_span(p, run, tag)
    {
        return admit_scan_span(p, tag, span, edit_hit, gen_);
    }
    let mut ahead = lookahead(&p.pool, id, ReadHint::Scan);
    // Readers have no writer proof window to reuse. Limit read-ahead to
    // 32 KiB, or one page for larger geometries.
    if matches!(p.lease.access, Access::Reader) {
        ahead.pages = ahead
            .pages
            .min((CHAIN_WINDOW_BYTES / p.pool.geometry.size).max(1));
    }
    if ahead.pages == 1 && !matches!(tag.version, VersionKey::Virtual(_)) {
        p.io.proof_run = None;
        let at = stored_at(p, tag)?;
        if p.pool.geometry.size > u64::MAX - p.bytes_read {
            return Err(Error::ResourceLimit);
        }
        if let Some(slot) = scan_slot(p, id)? {
            let hit = fill_single_into(p, slot, tag, at, ReadHint::Scan)?;
            note_scan_hit(p, edit_hit, gen_, hit);
            return Ok(ScanPage::Pooled(hit));
        }
        return Ok(ScanPage::Window(scan_read_run(p, tag, ahead)?));
    }
    let span = scan_read_run(p, tag, ahead)?;
    admit_scan_span(p, tag, span, edit_hit, gen_)
}

pub fn remember_run(
    pool: &mut BufferPool,
    tag: Tag,
    ahead: Lookahead,
    count: u32,
) -> Result<(), Error> {
    let Some(edge) = adjacent(pool.geometry, tag, ahead.direction < 0, count as u64 - 1) else {
        return Err(Error::Corrupt);
    };
    pool.prior = if count == 1 {
        ReadRun::Last(tag.page)
    } else {
        ReadRun::Run(edge.page, ahead.direction, count)
    };
    Ok(())
}

pub fn fill_resolved(
    p: &mut Pager,
    tag: Tag,
    at: VisibilityAt,
    hint: ReadHint,
) -> Result<Ticket, Error> {
    if let VersionKey::Private(v) = tag.version {
        return Ok(match fault_private(p, tag, v) {
            Ok(v) => v,
            Err(e) => {
                p.phase = Phase::Poisoned;
                return Err(e);
            }
        });
    }
    let ahead = if matches!(p.proof, Proof::Checking) {
        Lookahead {
            direction: 0,
            pages: 1,
        }
    } else {
        lookahead(&p.pool, tag.page, hint)
    };
    if ahead.pages == 1 && !matches!(tag.version, VersionKey::Virtual(_)) {
        return fill_single(p, tag, hint);
    }
    let run = read_run(p, tag, at, ahead)?;
    let g = p.pool.geometry;
    let n = run.count as u64;
    let back = ahead.direction < 0;
    if !matches!(hint, ReadHint::Branch) {
        remember_run(&mut p.pool, tag, ahead, run.count)?;
    }
    // Install the demanded page last. A speculative insertion must never
    // hand the caller an already evicted ticket, even with just four frames.
    for j in 0..n {
        let k = if back { j } else { n - 1 - j };
        let Some(next) = adjacent(g, run.first, false, k) else {
            return Err(Error::Corrupt);
        };
        if resident(&p.pool, next).is_some() {
            continue;
        }
        let off = k * run.stride as u64;
        let slot = reserve_frame(p)?;
        let stamp = tick(&mut p.clock)?;
        let hit = load_bytes(
            &mut p.pool,
            slot,
            next,
            stamp,
            &p.io.read[off as usize..(off + g.size) as usize],
        )?;
        if next == tag {
            touch_frame(&mut p.pool, slot, hint);
            return Ok(hit);
        }
    }
    Err(Error::Corrupt)
}

pub fn fill(p: &mut Pager, tag: Tag, hint: ReadHint) -> Result<Ticket, Error> {
    let src = resolve(p, tag.page, VisibilityAt::Current)?;
    if tag_for(p, tag.page, src)? != tag || resident(&p.pool, tag).is_some() {
        return Err(Error::Corrupt);
    }
    fill_resolved(p, tag, VisibilityAt::Current, hint)
}

pub fn proof_ready(p: &Pager) -> bool {
    matches!(p.proof, Proof::Checking)
        && matches!(p.phase, Phase::Snapshot)
        && writer_access(p.lease.access)
        && p.edits.live.is_none()
        && p.edits.heads.count == 0
}

pub fn window_span(p: &Pager, run: ProofRun, tag: Tag) -> Option<Span> {
    let g = p.pool.geometry;
    if tag.page.raw < run.first.page.raw || run.stride as u64 != source_stride(g, tag) {
        return None;
    }
    let index = tag.page.raw - run.first.page.raw;
    if index >= run.count || adjacent(g, run.first, false, index as u64) != Some(tag) {
        return None;
    }
    let start = run.stride as u64 * index as u64;
    if start > WINDOW_BYTES - g.size || start + g.size > p.io.read.len() as u64 {
        return None;
    }
    Some(Span {
        off: start as u32,
        len: g.size as u32,
    })
}

/// Start with a full proof window. Adjacent misses continue the run in
/// either direction; a jump (notably the next free trunk) reads just one
/// page before growing again. read_run still resolves every prospective tag.
pub fn proof_lookahead(p: &Pager, id: PageId) -> Lookahead {
    let size = p.pool.geometry.size;
    let Some(old) = p.io.proof_run else {
        return Lookahead {
            direction: 1,
            pages: WINDOW_BYTES / size,
        };
    };
    let first = old.first.page.raw as i64;
    let last = first + old.count as i64 - 1;
    let n = id.raw as i64;
    let delta = if n < first { n - first } else { n - last };
    if (first <= n && n <= last) || delta < -2 || delta > 2 {
        return Lookahead {
            direction: 0,
            pages: 1,
        };
    }
    let limit = if delta == -2 || delta == 2 {
        CHAIN_WINDOW_BYTES
    } else {
        WINDOW_BYTES
    };
    let grow = (limit / size).min(4 * old.count as u64);
    Lookahead {
        direction: delta as i32,
        pages: grow.max(1),
    }
}

/// This handle never pins a slab. A new run retires it before the first
/// read, including a failed read. Proof never warms a one-shot leaf.
pub fn proof_page(p: &mut Pager, id: PageId) -> Result<ProofPage, Error> {
    if !proof_ready(p) {
        return Err(Error::Corrupt);
    }
    p.observed.visits += 1;
    let result: Result<_, Error> = (|| {
        // The protected proof borrows one physical read across many pages.
        // Resolve every logical owner, but check names at the read boundaries
        // and at close_admission, rather than once per span of that same read.
        let source = source_of(p, id, VisibilityAt::Committed)?;
        let tag = requested(p, id, source)?;
        if let Some(t) = resident(&p.pool, tag) {
            return Ok(ProofPage::Pooled(t));
        }
        if let Some(r) = p.io.proof_run
            && let Some(span) = window_span(p, r, tag)
        {
            return Ok(ProofPage::Window(tag, r.stamp, span));
        }
        let want = proof_lookahead(p, id);
        check_lease(p)?;
        let run = read_run(p, tag, VisibilityAt::Committed, want)?;
        let Some(span) = window_span(p, run, tag) else {
            return Err(Error::Corrupt);
        };
        p.io.proof_run = Some(run);
        Ok(ProofPage::Window(tag, run.stamp, span))
    })();
    if result.is_err() {
        p.io.proof_run = None;
    }
    result
}

pub fn still_pinned(p: &Pager, tag: Tag) -> bool {
    if tag.page.raw as u64 > extent_pages(p.snap.head) {
        return false;
    }
    match tag.version {
        VersionKey::Virtual(e) => e == p.snap.id && matches!(p.snap.base, Base::Virtual),
        VersionKey::Main(e) => e == p.snap.main_epoch,
        VersionKey::Hot(e, _) => e == p.snap.id && matches!(p.snap.base, Base::Recovered(_)),
        VersionKey::Wal(e, f) => {
            let Base::Wal(log) = p.snap.base else {
                return false;
            };
            let Some(gen_) = log.generation else {
                return false;
            };
            e == gen_.id && f.raw != 0 && f.raw <= log.committed.frames
        }
        VersionKey::Private(_) => false,
    }
}

pub fn proof_view(p: &Pager, hit: ProofPage) -> Result<&[u8], Error> {
    if !proof_ready(p) {
        return Err(Error::Corrupt);
    }
    match hit {
        ProofPage::Pooled(t) => {
            if !still_pinned(p, t.tag) {
                return Err(Error::Corrupt);
            }
            page_view(p, t)
        }
        ProofPage::Window(tag, stamp, span) => {
            let Some(r) = p.io.proof_run else {
                return Err(Error::Corrupt);
            };
            if !still_pinned(p, tag) || r.stamp != stamp || window_span(p, r, tag) != Some(span) {
                return Err(Error::Corrupt);
            }
            Ok(view_span(&p.io.read, span))
        }
    }
}

pub fn checked_range(off: u64, len: u64, low: u64, end: u64) -> Result<(), Error> {
    if off < low || off > end || len > end - off {
        return Err(Error::Corrupt);
    };
    Ok(())
}

pub fn check_op(op: Op, src_len: u64, low: u64, end: u64) -> Result<(), Error> {
    match op {
        Op::Copy(dst, start, n) => {
            checked_range(dst as u64, n as u64, low, end)?;
            checked_range(start as u64, n as u64, 0, src_len)
        }
        Op::Shift(dst, start, n) => {
            checked_range(dst as u64, n as u64, low, end)?;
            checked_range(start as u64, n as u64, low, end)
        }
        Op::Fill(dst, n, _) => checked_range(dst as u64, n as u64, low, end),
    }
}

#[inline]
pub fn copy_patch_bytes(b: &mut Bytes, at: u64, src: &[u8], from: u64, n: u64) {
    if n == 4 {
        store_u32_le(b, at, load_u32_le(src, from));
    } else if n == 8 {
        store_u64_le(b, at, load_u64_le(src, from));
    } else if n == 2 {
        store_u16_le(b, at, load_u16_le(src, from));
    } else if n == 1 {
        copy_bytes(b, at, src, from, 1);
    } else {
        copy_bytes(b, at, src, from, n);
    }
}

pub fn run_fill(b: &mut Bytes, at_in: u64, n: u64, x: u8) {
    let mut at = at_in;
    let end = at + n;
    let word = x as u64 * 0x0101_0101_0101_0101;
    while at + 8 <= end {
        store_u64_le(b, at, word);
        at += 8;
    }
    while at < end {
        b[at as usize] = x;
        at += 1;
    }
}

#[inline]
pub fn run_op(b: &mut Bytes, base: u64, op: Op, src: &[u8]) {
    match op {
        Op::Copy(dst, start, n) => {
            copy_patch_bytes(b, base + dst as u64, src, start as u64, n as u64)
        }
        Op::Shift(dst, start, n) => {
            copy_within(b, base + dst as u64, base + start as u64, n as u64)
        }
        Op::Fill(dst, n, x) => run_fill(b, base + dst as u64, n as u64, x),
    }
}

/// Validate the entire plan against the page, not just the slab. An
/// invalid second operation cannot expose a partially executed first one.
pub fn patch_page(p: &mut Pager, w: WriteTicket, patch: Patch<'_>) -> Result<(), Error> {
    let WriteTicket { frame, version } = w;
    let result: Result<_, Error> = (|| {
        require_edit(p)?;
        let f = require_private_frame(&p.pool, frame, version)?;
        let (slab, base) = slab_address(p.pool.geometry, frame.slot);
        let low = page_header_off(frame.tag.page.raw);
        let end = p.pool.geometry.usable;
        let stamp = tick(&mut p.clock)?;
        match patch {
            Patch::Replace(dst, bytes) => {
                checked_range(dst as u64, bytes.len() as u64, low, end)?;
                copy_patch_bytes(
                    &mut p.pool.slabs[slab.raw as usize],
                    base + dst as u64,
                    bytes,
                    0,
                    bytes.len() as u64,
                );
            }
            Patch::Shift(dst, start, n) => {
                let op = Op::Shift(dst, start, n);
                check_op(op, 0, low, end)?;
                run_op(&mut p.pool.slabs[slab.raw as usize], base, op, b"");
            }
            Patch::Fill(dst, n, x) => {
                let op = Op::Fill(dst, n, x);
                check_op(op, 0, low, end)?;
                run_op(&mut p.pool.slabs[slab.raw as usize], base, op, b"");
            }
            Patch::Program(ops, src) => {
                for &op in ops.iter() {
                    check_op(op, src.len() as u64, low, end)?;
                }
                if ops.len() == 1 {
                    run_op(&mut p.pool.slabs[slab.raw as usize], base, ops[0], src);
                } else if ops.len() > 1 {
                    if (p.pool.slabs[slab.raw as usize].len() as u64) < base + end {
                        return Err(Error::Corrupt);
                    }
                    let mut buf = std::mem::take(&mut p.pool.slabs[slab.raw as usize]);
                    for &op in ops.iter() {
                        run_op(&mut buf, base, op, src);
                    }
                    let _ = std::mem::replace(&mut p.pool.slabs[slab.raw as usize], buf);
                }
            }
        }
        p.pool.frames[frame.slot.raw as usize] = Some(stamped_unchecked_frame(f, stamp));
        p.mutation = stamp;
        Ok(())
    })();
    if result.is_err() {
        p.phase = Phase::Poisoned;
    }
    result
}

/// Rebuilds a frame header at `stamp` with `.Unchecked` layout so callers do
/// not copy the dead `LayoutProof` payload bytes back into `pool.frames`.
#[inline(always)]
pub fn stamped_unchecked_frame(f: Frame, stamp: Epoch) -> Frame {
    Frame {
        tag: f.tag,
        incarnation: f.incarnation,
        content: stamp,
        heat: f.heat,
        layout: LayoutProof::Unchecked,
        memory_dirty: f.memory_dirty,
        layout_local: false,
    }
}

/// Check whether ticket t still names id's live top-level private frame;
/// returns the slab slot index (>= 0) or -1 without mutating p.
#[inline(always)]
pub fn private_known_slot(p: &Pager, id: PageId, t: Ticket) -> i64 {
    if !matches!(p.phase, Phase::Editing)
        || id.raw == 0
        || id.raw as u64 > MAX_DB_PAGES
        || t.tag.page.raw != id.raw
    {
        return -1;
    }
    let Proof::Closed(lease, snap) = p.proof else {
        return -1;
    };
    if lease != p.lease.id || snap != p.snap.id || !valid_geometry(p.pool.geometry) {
        return -1;
    }
    let Some(live) = p.edits.live else {
        return -1;
    };
    if matches!(live.extent, Extent::Virtual)
        || id.raw as u64 > extent_pages(live)
        || is_lock_page(p.pool.geometry, id.raw as u64)
    {
        return -1;
    }
    let nlev = p.edits.levels.len() as u64;
    if nlev == 0 {
        return -1;
    }
    let VersionKey::Private(v) = t.tag.version else {
        return -1;
    };
    let sidx = t.slot.raw as u64;
    if sidx >= p.pool.frames.len() as u64
        || v.raw == 0
        || v.raw > p.work.limits.hot_versions as u64
        || v.raw > p.work.nodes.len() as u64
    {
        return -1;
    }
    let Some(f0) = p.pool.frames[sidx as usize] else {
        return -1;
    };
    if f0.incarnation.raw != t.incarnation.raw
        || f0.content.raw != t.content.raw
        || f0.tag.page.raw != id.raw
        || !is_private_version(f0.tag.version, v)
    {
        return -1;
    }
    let Version::Live(node) = p.work.nodes[(v.raw - 1) as usize] else {
        return -1;
    };
    if node.page.raw != id.raw || node.owner.raw != (nlev - 1) as u32 {
        return -1;
    }
    sidx as i64
}

/// Advance the pager clock (matching writable_known + edit_slab_page) and
/// finalize the frame header after an in-place edit on a claimed private slot.
#[inline(always)]
pub fn commit_private_slot(
    p: &mut Pager,
    sidx: u64,
    t: Ticket,
    stamp: Epoch,
) -> Result<Ticket, Error> {
    if sidx >= p.pool.frames.len() as u64 {
        return Err(Error::Corrupt);
    }
    let Some(f0) = p.pool.frames[sidx as usize] else {
        return Err(Error::Corrupt);
    };
    p.pool.frames[sidx as usize] = Some(stamped_unchecked_frame(f0, stamp));
    if let VersionKey::Private(v) = t.tag.version {
        clear_proven_changed(&mut p.work, v);
    }
    p.mutation = stamp;
    Ok(Ticket {
        slot: t.slot,
        tag: t.tag,
        incarnation: t.incarnation,
        content: stamp,
    })
}

/// Apply a pre-validated local B-tree edit directly onto a private frame's
/// slab through patch_page's write-barrier checks and stamping, returning the
/// ticket at the new content stamp.
pub fn edit_slab_page(
    p: &mut Pager,
    w: WriteTicket,
    id: PageId,
    op: SlabOp,
    cell: &[u8],
) -> Result<Ticket, Error> {
    let WriteTicket { frame, version } = w;
    let result: Result<_, Error> = (|| {
        require_edit(p)?;
        if frame.tag.page.raw != id.raw {
            return Err(Error::Corrupt);
        }
        let f = require_private_frame(&p.pool, frame, version)?;
        let (slab, base) = slab_address(p.pool.geometry, frame.slot);
        let stamp = tick(&mut p.clock)?;
        let low = page_header_off(id.raw);
        let usable = p.pool.geometry.usable;
        match op {
            SlabOp::Append(at, gap, count, rowid) => slab_append_leaf(
                &mut p.pool.slabs[slab.raw as usize],
                base,
                low,
                usable,
                at,
                gap,
                count,
                rowid,
                cell,
            )?,
            SlabOp::Remove(node, slot, fp) => slab_remove(
                &mut p.pool.slabs[slab.raw as usize],
                base,
                low,
                usable,
                ne_width(node.kind),
                node.count as u64,
                slot as u64,
                fp,
            )?,
            SlabOp::InsertGap(at, width, count, slot, cell_len, src) => slab_insert_gap(
                &mut p.pool.slabs[slab.raw as usize],
                base,
                low,
                usable,
                at,
                width,
                count,
                slot,
                cell_len,
                src,
                cell,
            )?,
            SlabOp::Local(_, _, begin, true, _, src) => {
                let cell_len = cell_src_len(src, cell);
                let nbyte = cell_len.max(4u64);
                if cell.is_empty()
                    || base + usable > p.pool.slabs[slab.raw as usize].len() as u64
                    || low >= usable
                    || begin < low
                    || nbyte > usable
                    || begin > usable - nbyte
                {
                    return Err(Error::Corrupt);
                }
                slab_write_cell(
                    &mut p.pool.slabs[slab.raw as usize],
                    base,
                    begin,
                    src,
                    cell,
                    cell_len,
                );
            }
            SlabOp::Local(_, _, _, false, _, _) => {
                let mut io = SlabBytes {
                    bytes: std::mem::take(&mut p.pool.slabs[slab.raw as usize]),
                    base,
                };
                let ran = slab_apply(&mut io, low, usable, op, cell);
                let _ = std::mem::replace(&mut p.pool.slabs[slab.raw as usize], io.bytes);
                if let Err(e) = ran {
                    return Err(e);
                }
            }
        }
        p.pool.frames[frame.slot.raw as usize] = Some(stamped_unchecked_frame(f, stamp));
        p.mutation = stamp;
        Ok(Ticket {
            slot: frame.slot,
            tag: frame.tag,
            incarnation: frame.incarnation,
            content: stamp,
        })
    })();
    if result.is_err() {
        p.phase = Phase::Poisoned;
    }
    result
}
