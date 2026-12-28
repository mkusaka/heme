use crate::*;

// Leaf: hot reader, closure iterator, verified DELETE publisher and replay.
// Stage 2: the stock rollback-journal codec, the immutable sector-closure
// iterator, and the arm / install / retire tail that `publish` consumes.
// Nothing here reads a whole journal or a whole main file. Recovery reads one
// record at a time; publication moves bounded 64 KiB runs through one buffer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JournalForm {
    Stock,
    PriorFull,
    PriorLocal(u32),
}

#[derive(Clone, Copy, Debug)]
pub struct Segment {
    pub start: u64,
    pub size: u64,
    pub sector: u64,
    pub original: u32,
    pub count: u32,
    pub nonce: u32,
    pub form: JournalForm,
}

#[derive(Clone, Copy, Debug)]
pub struct Band {
    pub first: u32,
    pub last: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct Bands {
    pub scan: DirtyScan,
    pub held: Option<Band>,
    pub tail: Option<Band>,
    pub first: Option<Band>,
}

/// The stock journal magic (journal:138-162); it is armed by byte 0 alone.
pub const UJ_JOURNAL_MAGIC: [u8; 8] = *b"\xd9\xd5\x05\xf9\x20\xa1\x63\xd7";

/// The one byte whose write is the commit point of the DELETE protocol.
pub const UJ_ARMED_MAGIC: [u8; 1] = *b"\xd9";

/// Standard zero padding through the first 64 KiB sector; records follow it.
pub const UJ_SECTOR_BYTES: u64 = 65_536;

/// Magic plus record count, nonce, original page count, sector and page size.
pub const UJ_HEAD_BYTES: u64 = 32;

/// A first-segment count of all ones means "to end of file" (stock spill).
pub const UJ_COUNT_EOF: u32 = 0xffff_ffff;

// ---- journal codec ---------------------------------------------------------
/// The physical page count the sealed batch started from; a virtual genesis
/// owns no pages at all.
pub fn uj_old_pages(from: Head) -> u32 {
    match from.extent {
        Extent::Virtual => 0,
        Extent::Stored(n) => n,
    }
}

/// The reserved lock page for a page size: floor(0x40000000/S)+1.
pub fn uj_lock_of(size: u64) -> Result<u32, Error> {
    if !page_size_valid(size) {
        return Err(Error::Corrupt);
    }
    Ok((0x4000_0000 / size + 1) as u32)
}

pub fn uj_nonce(p: &Pager) -> u32 {
    let raw = p.snap.id.raw & 0xffff_ffff;
    raw as u32
}

/// Where a segment's records begin: the stock header span is exactly one
/// declared sector (JOURNAL_HDR_SZ), whatever the page size.
pub fn uj_head_size(s: Segment) -> u64 {
    s.sector
}

/// A descriptor write through the locked fd seam: a short write is an I/O
/// failure, never a silent truncation.
pub fn uj_write_ref(f: FileRef, at: u64, src: &[u8]) -> Result<(), Error> {
    match fd_io(f.raw, |fd| write_exact(fd, at, src)) {
        Ok(_) => Ok(()),
        Err(e) => Err(e),
    }
}

pub fn uj_truncate_ref(f: FileRef, len: u64) -> Result<(), Error> {
    match fd_io(f.raw, |fd| ww_truncate_fd(fd, len)) {
        Ok(_) => Ok(()),
        Err(e) => Err(e),
    }
}

pub fn uj_sync_ref(f: FileRef) -> Result<(), Error> {
    match fd_io(f.raw, |fd| stable(fd)) {
        Ok(_) => Ok(()),
        Err(e) => Err(e),
    }
}

/// The recognized unarmed prefixes (rollback:138-145): a zero first byte,
/// then a prefix of the remaining magic, then only zeros, at any cut. This
/// covers a torn first sector, an unarmed header and an all-zero sector.
pub fn uj_inert_prefix(b: &[u8], at: u64, avail: u64) -> bool {
    if avail == 0 || b[at as usize] != 0 {
        return false;
    }
    let mut i = 1u64;
    while i < avail && i < 8 && b[(at + i) as usize] == UJ_JOURNAL_MAGIC[i as usize] {
        i += 1;
    }
    if i == 8 {
        return true;
    }
    while i < avail && b[(at + i) as usize] == 0 {
        i += 1;
    }
    i == avail
}

/// Pinned Blood tags at header byte 28 (rollback:9-10). Stock leaves zero.
pub const UJ_TAG_FULL: u32 = 0x4253_5101;

pub const UJ_TAG_LOCAL: u32 = 0x4253_5102;

/// A tagged header carries the local target page at 32..36.
pub const UJ_TAGGED_HEAD: u64 = 36;

pub const UJ_FULL_SECTOR: u64 = 4096;

/// Parse one segment header at at within a journal of length bytes.
/// .None for an inert unarmed prefix or a zeroed header (stock PERSIST and
/// a stock segment written but not yet synced, whose magic and count are
/// still zero). Any other prefix is refused, never guessed at.
pub fn journal_header(bytes: &[u8], at: u64, length: u64) -> Result<Option<Segment>, Error> {
    if at > length || at > bytes.len() as u64 {
        return Err(Error::Corrupt);
    }
    let end = length.min(bytes.len() as u64);
    let avail = end - at;
    if avail == 0 {
        return Err(Error::Truncated);
    }
    if uj_inert_prefix(bytes, at, avail.min(UJ_HEAD_BYTES)) {
        return Ok(None);
    }
    if avail < 8 {
        return Err(Error::Unsupported);
    }
    let mut zeroed = true;
    for i in 0u64..8 {
        if bytes[(at + i) as usize] != 0 {
            zeroed = false;
        }
    }
    if zeroed {
        // rollback:88-91: a zeroed stock header must also have no records.
        let tag = if avail >= UJ_HEAD_BYTES {
            be32(bytes, at + 28)?
        } else {
            0
        };
        if tag != 0 && tag != UJ_TAG_FULL && tag != UJ_TAG_LOCAL {
            return Err(Error::Unsupported);
        }
        if tag == 0 && avail >= 12 && be32(bytes, at + 8)? != 0 {
            return Err(Error::Corrupt);
        }
        return Ok(None);
    }
    for i in 0u64..8 {
        if bytes[(at + i) as usize] != UJ_JOURNAL_MAGIC[i as usize] {
            return Err(Error::Unsupported);
        }
    }
    // An armed header cut short is never a clean end.
    if avail < UJ_HEAD_BYTES {
        return Err(Error::Truncated);
    }
    let count = be32(bytes, at + 8)?;
    let nonce = be32(bytes, at + 12)?;
    let original = be32(bytes, at + 16)?;
    let sector = be32(bytes, at + 20)? as u64;
    let size = be32(bytes, at + 24)? as u64;
    let tag = be32(bytes, at + 28)?;
    let form = if tag == 0 {
        JournalForm::Stock
    } else if tag == UJ_TAG_FULL {
        JournalForm::PriorFull
    } else if tag == UJ_TAG_LOCAL {
        if avail < UJ_TAGGED_HEAD {
            return Err(Error::Truncated);
        }
        JournalForm::PriorLocal(be32(bytes, at + 32)?)
    } else {
        return Err(Error::Unsupported);
    };
    if !page_size_valid(size) {
        return Err(Error::Corrupt);
    }
    // Stock accepts any power-of-two sector from 32 bytes through 64 KiB.
    if sector < UJ_HEAD_BYTES || sector > UJ_SECTOR_BYTES || (sector & (sector - 1)) != 0 {
        return Err(Error::Corrupt);
    }
    Ok(Some(Segment {
        start: at,
        size,
        sector,
        original,
        count,
        nonce,
        form,
    }))
}

/// The exact record layout of a pinned tagged journal (rollback:30-47):
/// (records, prefix, gap). Record i restores page i+1 below prefix and
/// page i+1+gap from there on. Stock journals have no fixed layout.
pub fn uj_tagged_layout(
    form: JournalForm,
    size: u64,
    pages: u64,
) -> Result<(u64, u64, u64), Error> {
    match form {
        JournalForm::Stock => Err(Error::Corrupt),
        JournalForm::PriorFull => Ok((pages, 0, 0)),
        JournalForm::PriorLocal(target) => {
            if target < 2 || target as u64 > pages || !page_size_valid(size) {
                return Err(Error::Corrupt);
            }
            let width = UJ_SECTOR_BYTES / size;
            let next = (target as u64 - 1) / width * width;
            if next == 0 {
                return Ok((width.min(pages), 0, 0));
            }
            Ok((width + width.min(pages - next), width, next - width))
        }
    }
}

pub fn uj_tagged_sector(form: JournalForm) -> u64 {
    if matches!(form, JournalForm::PriorFull) {
        UJ_FULL_SECTOR
    } else {
        UJ_SECTOR_BYTES
    }
}

/// rollback:51-54: a local journal's old page 1 must describe exactly the
/// replayed extent with no freelist, so a partial preimage is complete.
pub fn uj_local_header(page1: &[u8], pages: u64) -> Result<bool, Error> {
    let h = parse_header(page1)?;
    Ok(h.page_count == pages
        && h.read_version == 1
        && h.write_version == 1
        && h.schema_format == 4
        && h.freelist_trunk == 0
        && h.freelist_pages == 0)
}

/// nonce + Σ old[S−200·j] for j ≥ 1 and nonnegative index, wrapping.
pub fn journal_sum(seed: u32, page: &[u8]) -> u32 {
    let mut s = seed;
    let mut i = page.len() as u64;
    while i > 200 {
        i -= 200;
        s = s.wrapping_add(page[i as usize] as u32);
    }
    if i == 200 {
        s = s.wrapping_add(page[0] as u32);
    }
    s
}

/// One sector-aligned segment header read from the journal, or .None once the
/// validated chain has no further segment.
pub fn uj_read_header(
    file: FileRef,
    at: u64,
    length: u64,
    dst: &mut Bytes,
) -> Result<Option<Segment>, Error> {
    if at >= length {
        return Ok(None);
    }
    let n = UJ_TAGGED_HEAD.min(length - at);
    read_slot(file, at, n, dst)?;
    // The header was copied to offset 0 of dst; the segment starts at at.
    match journal_header(dst, 0, n)? {
        Some(s) => {
            let mut placed = s;
            placed.start = at;
            Ok(Some(placed))
        }
        None => Ok(None),
    }
}

/// Records in one segment, refusing a count the segment's bytes cannot hold.
pub fn uj_segment_count(s: Segment, length: u64) -> Result<u64, Error> {
    let head = uj_head_size(s);
    if s.start > length || head > length - s.start {
        return Err(Error::Truncated);
    }
    let room = length - s.start - head;
    let stride = s.size + 8;
    let fit = room / stride;
    if s.count == UJ_COUNT_EOF {
        if room % stride != 0 {
            return Err(Error::Truncated);
        }
        return Ok(fit);
    }
    let n = s.count as u64;
    if n > fit {
        return Err(Error::Truncated);
    }
    Ok(n)
}

/// The aligned start of the segment that would follow n records, or .None when
/// that offset cannot be represented.
pub fn uj_next_segment(s: Segment, n: u64) -> Option<u64> {
    let stride = s.size + 8;
    let head = uj_head_size(s);
    if s.start > MAX_FILE_LEN || head > MAX_FILE_LEN - s.start {
        return None;
    }
    let room = MAX_FILE_LEN - s.start - head;
    if n > room / stride {
        return None;
    }
    let raw = s.start + head + n * stride;
    let rem = raw % s.sector;
    if rem == 0 {
        return Some(raw);
    }
    let pad = s.sector - rem;
    if raw > MAX_FILE_LEN - pad {
        return None;
    }
    Some(raw + pad)
}

pub fn uj_check_record(page: u32, original: u32, lock: u32) -> Result<(), Error> {
    if page == 0 || page == lock || page > original {
        return Err(Error::Corrupt);
    };
    Ok(())
}

/// A forward walk over every verified record of one journal, one at a time.
/// Each segment must agree with the recovered geometry.
#[derive(Clone, Copy, Debug)]
pub struct UjCursor {
    pub next: u64,
    pub at: u64,
    pub sector: u64,
    pub size: u64,
    pub count: u64,
    pub index: u64,
    pub nonce: u32,
    pub live: bool,
}

pub fn uj_cursor_open() -> UjCursor {
    UjCursor {
        next: 0,
        at: 0,
        sector: UJ_SECTOR_BYTES,
        size: 0,
        count: 0,
        index: 0,
        nonce: 0,
        live: false,
    }
}

/// The first segment header of a validated chain, the geometry every later
/// segment must repeat.
pub fn uj_first_segment(file: FileRef, length: u64) -> Result<Segment, Error> {
    let mut head = Bytes::new();
    let Some(first) = uj_read_header(file, 0, length, &mut head)? else {
        return Err(Error::Corrupt);
    };
    Ok(first)
}

pub fn uj_next_record(
    file: FileRef,
    length: u64,
    cur: &mut UjCursor,
    first: Segment,
    scratch: &mut Bytes,
) -> Result<Option<(u32, u64)>, Error> {
    loop {
        if cur.live && cur.index < cur.count {
            let stride = cur.size + 8;
            if cur.at > length || cur.sector > length - cur.at {
                return Err(Error::Corrupt);
            }
            if cur.index > (length - cur.at - cur.sector) / stride {
                return Err(Error::Corrupt);
            }
            let off = cur.at + cur.sector + cur.index * stride;
            read_slot(file, off, stride, scratch)?;
            let page = be32(scratch, 0)?;
            uj_check_record(page, first.original, uj_lock_of(first.size)?)?;
            let sum = be32(scratch, cur.size + 4)?;
            if journal_sum(cur.nonce, &scratch[4..(4 + cur.size) as usize]) != sum {
                return Err(Error::Corrupt);
            }
            cur.index += 1;
            return Ok(Some((page, off + 4)));
        }
        cur.live = false;
        if cur.next >= length {
            return Ok(None);
        }
        let Some(s) = uj_read_header(file, cur.next, length, scratch)? else {
            return Ok(None);
        };
        if s.size != first.size || s.sector != first.sector || s.original != first.original {
            return Err(Error::Corrupt);
        }
        let n = uj_segment_count(s, length)?;
        let Some(after) = uj_next_segment(s, n) else {
            return Err(Error::Corrupt);
        };
        cur.at = cur.next;
        cur.sector = uj_head_size(s);
        cur.size = s.size;
        cur.count = n;
        cur.index = 0;
        cur.nonce = s.nonce;
        cur.next = after;
        cur.live = true;
    }
}

/// A main file whose header still parses must agree with the journal's page
/// size; a torn header is interpreted by the journal, not refused there.
pub fn uj_check_geometry(p: &Pager, size: u64) -> Result<(), Error> {
    if p.snap.main_bytes < DB_HEADER_LEN {
        return Ok(());
    }
    let Some(main) = p.files.main else {
        return Ok(());
    };
    let mut head = Bytes::new();
    read_slot(main, 0, DB_HEADER_LEN, &mut head)?;
    let parsed = parse_header(&head);
    match parsed {
        Ok(h) => {
            if h.page_size != size {
                return Err(Error::Corrupt);
            };
            Ok(())
        }
        Err(_) => Ok(()),
    }
}

#[derive(Clone, Copy, Debug)]
pub struct UjChain {
    pub total: u64,
    pub end: u64,
    pub segments: u64,
    pub layout: (u64, u64, u64),
}

/// Walk and validate every segment header of one journal chain, starting from
/// the already-parsed first segment. zero_only selects genesis semantics: the
/// mismatch code is Busy and every segment must hold zero records.
pub fn uj_scan_chain(
    journal: FileRef,
    length: u64,
    first: Segment,
    zero_only: bool,
    head: &mut Bytes,
) -> Result<UjChain, Error> {
    let bad = if zero_only {
        Error::Busy
    } else {
        Error::Corrupt
    };
    let tagged = !matches!(first.form, JournalForm::Stock);
    let stride = first.size + 8;
    let mut layout = (0u64, 0u64, 0u64);
    if tagged {
        // A pinned tagged journal is one segment of an exact layout.
        layout = uj_tagged_layout(first.form, first.size, first.original as u64)?;
        if first.sector != uj_tagged_sector(first.form)
            || first.count as u64 != layout.0
            || layout.0 > (MAX_FILE_LEN - first.sector) / stride
            || length != first.sector + layout.0 * stride
        {
            return Err(bad);
        }
    } else if length >= first.sector + 8 {
        // A super-journal pointer ends in the magic: the commit decision
        // lives in another file, so never guess it (rollback:164-169).
        read_slot(journal, length - 8, 8, head)?;
        if head == &UJ_JOURNAL_MAGIC[..8] {
            return Err(Error::Unsupported);
        }
    }
    let mut total = 0u64;
    let mut end = 0u64;
    let mut segments = 0u64;
    let mut cur: Option<Segment> = Some(first);
    loop {
        let Some(s) = cur else {
            break;
        };
        if segments > 0 && (tagged || !matches!(s.form, JournalForm::Stock)) {
            return Err(bad);
        }
        if s.size != first.size || s.sector != first.sector || s.original != first.original {
            return Err(bad);
        }
        let n = uj_segment_count(s, length)?;
        if zero_only && n != 0 {
            return Err(bad);
        }
        total += n;
        if total > UJ_COUNT_EOF as u64 - 1 {
            return Err(Error::ResourceLimit);
        }
        let Some(after) = uj_next_segment(s, n) else {
            return Err(bad);
        };
        end = s.start + uj_head_size(s) + n * stride;
        segments += 1;
        cur = uj_read_header(journal, after, length, head)?;
    }
    if segments == 0 {
        return Err(bad);
    }
    Ok(UjChain {
        total,
        end,
        segments,
        layout,
    })
}

/// Validate a hot journal completely before exposing a single preimage.
/// An empty journal slot is not hot; a recognized unarmed prefix is inert.
/// Every byte after the first header is either another checked segment or
/// an inert end; nothing else is skipped (P09).
pub fn scan_hot(p: &mut Pager) -> Result<Option<Recovery>, Error> {
    let Some(journal) = p.files.journal else {
        return Ok(None);
    };
    let length = slot_len(p.files.journal)?;
    if length == 0 {
        return Ok(None);
    }
    let mut head = Bytes::new();
    let Some(first) = uj_read_header(journal, 0, length, &mut head)? else {
        return Ok(None);
    };
    uj_check_geometry(p, first.size)?;
    if first.original as u64 > MAX_DB_PAGES {
        return Err(Error::Corrupt);
    }
    let original = first.original;
    let stride = first.size + 8;
    let lock = uj_lock_of(first.size)?;
    let tagged = !matches!(first.form, JournalForm::Stock);
    // Pass 1: segment headers alone fix the record total before the map
    // representation is chosen, so no page-count vector is ever needed.
    let chain = uj_scan_chain(journal, length, first, false, &mut head)?;
    let layout = chain.layout;
    let total = chain.total;
    let end = chain.end;
    let indexed = total <= p.work.limits.flat_keys as u64;
    let mut map = empty_directory(DirectoryKind::UndoOffsets);
    // Replay mode keeps no directory, so distinct pages are proven with the
    // claim bits instead.
    let mut seen_pages = Claims { count: 0 };
    // P09: every original page main no longer holds whole must be listed.
    let complete = p.snap.main_bytes / first.size;
    let mut covered = 0u64;
    // Pass 2: every record is checked and, when it fits, indexed by the offset
    // of its page bytes so source_of(.Hot) resolves without a second read.
    let mut scratch = Bytes::new();
    let mut at = 0u64;
    let mut seen = 0u64;
    loop {
        let Some(s) = uj_read_header(journal, at, length, &mut head)? else {
            break;
        };
        let n = uj_segment_count(s, length)?;
        let head_size = uj_head_size(s);
        for i in 0..n {
            let off = s.start + head_size + i * stride;
            read_slot(journal, off, stride, &mut scratch)?;
            let page = be32(&scratch, 0)?;
            uj_check_record(page, original, lock)?;
            if tagged
                && page as u64
                    != (if i < layout.1 {
                        i + 1
                    } else {
                        i + 1 + layout.2
                    })
            {
                return Err(Error::Corrupt);
            }
            let sum = be32(&scratch, s.size + 4)?;
            if journal_sum(s.nonce, &scratch[4..(4 + s.size) as usize]) != sum {
                return Err(Error::Corrupt);
            }
            if matches!(first.form, JournalForm::PriorLocal(_))
                && i == 0
                && !uj_local_header(&scratch[4..(4 + s.size) as usize], original as u64)?
            {
                return Err(Error::Corrupt);
            }
            let id = PageId { raw: page };
            // Hot playback (pager_playback) writes every valid record in order, so
            // the last record of a repeated page wins; coverage counts each page once.
            let fresh = if indexed {
                let prior = lookup_entry(&mut p.work, map, id)?;
                let value: Option<Entry> = Some(Entry::UndoOffset(off + 4));
                set_entry(&mut p.work, &mut map, id, value)?;
                prior.is_none()
            } else {
                claim_first(&mut p.work, &mut seen_pages, id)?
            };
            if fresh && page as u64 > complete {
                covered += 1;
            }
        }
        seen += n;
        let Some(after) = uj_next_segment(s, n) else {
            return Err(Error::Corrupt);
        };
        at = after;
    }
    if !indexed {
        finish_claims(&mut p.work, &mut seen_pages)?;
    }
    if seen != total {
        return Err(Error::Corrupt);
    }
    if complete < original as u64 {
        let missing = original as u64 - complete;
        let gap = if lock as u64 > complete && (lock as u64) <= original as u64 {
            1u64
        } else {
            0
        };
        if covered != missing - gap {
            return Err(Error::Corrupt);
        }
    }
    if indexed {
        order_dir(&mut p.work, map)?;
        let dir: PageLookup = PageLookup::Indexed(map);
        return Ok(Some(Recovery {
            original,
            size: first.size,
            bytes: end,
            map: dir,
        }));
    }
    let replay: PageLookup = PageLookup::Replay(total);
    Ok(Some(Recovery {
        original,
        size: first.size,
        bytes: end,
        map: replay,
    }))
}

/// Read-only pressure: the last preimage offset of id by a bounded forward
/// scan over verified segments, as hot playback writes every record in order.
pub fn replay_undo(p: &mut Pager, id: PageId) -> Result<Option<u64>, Error> {
    let Some(journal) = p.files.journal else {
        return Err(Error::Io);
    };
    let Base::Recovered(r) = p.snap.base else {
        return Err(Error::Corrupt);
    };
    if id.raw == 0 {
        return Err(Error::Corrupt);
    }
    let first = uj_first_segment(journal, r.bytes)?;
    let mut scratch = Bytes::new();
    let mut cur = uj_cursor_open();
    let mut found: Option<u64> = None;
    loop {
        let Some((page, off)) = uj_next_record(journal, r.bytes, &mut cur, first, &mut scratch)?
        else {
            break;
        };
        if page == id.raw {
            found = Some(off);
        }
    }
    Ok(found)
}

/// Copy one listed preimage over main at its original address.
pub fn uj_copy_page(
    _p: &Pager,
    journal: FileRef,
    main: FileRef,
    off: u64,
    id: PageId,
    size: u64,
    page: &mut Bytes,
) -> Result<(), Error> {
    if id.raw == 0 {
        return Err(Error::Corrupt);
    }
    let at = (id.raw as u64 - 1) * size;
    if at > MAX_FILE_LEN || size > MAX_FILE_LEN - at {
        return Err(Error::ResourceLimit);
    }
    read_slot(journal, off, size, page)?;
    uj_write_ref(main, at, page)
}

/// Verified unlink: only the journal this pager wrote, still armed at the
/// same length and geometry, may go; the parent drains afterwards.
pub fn uj_retire_journal(
    p: &mut Pager,
    expect: Option<Recovery>,
    nonce: Option<u32>,
    size: u64,
    sync_dir: bool,
) -> Result<(), Error> {
    let Some(journal) = p.files.journal else {
        return Err(Error::Io);
    };
    let length = slot_len(p.files.journal)?;
    if length < UJ_HEAD_BYTES {
        return Err(Error::Corrupt);
    }
    let n = length.min(UJ_TAGGED_HEAD);
    let mut head = Bytes::new();
    read_slot(journal, 0, n, &mut head)?;
    let Some(s) = journal_header(&head, 0, n)? else {
        return Err(Error::Corrupt);
    };
    if let Some(want) = nonce
        && s.nonce != want
    {
        return Err(Error::Busy);
    }
    match expect {
        Some(r) => {
            if s.size != r.size || s.original != r.original {
                return Err(Error::Busy);
            }
            if length < r.bytes {
                return Err(Error::Busy);
            }
        }
        None => {
            if s.size != size || s.sector != UJ_SECTOR_BYTES {
                return Err(Error::Busy);
            }
            if s.original != uj_old_pages(p.snap.head) {
                return Err(Error::Busy);
            }
            if s.count == UJ_COUNT_EOF {
                return Err(Error::Busy);
            }
            let stride = s.size + 8;
            let head_size = uj_head_size(s);
            if s.start > length || head_size > length - s.start {
                return Err(Error::Busy);
            }
            if s.count as u64 > (length - s.start - head_size) / stride {
                return Err(Error::Busy);
            }
            if length != s.start + head_size + s.count as u64 * stride {
                return Err(Error::Busy);
            }
        }
    }
    // The name and descriptor must still identify one singly linked journal.
    let path = heme_rt::text(&[&p.files.path, &"-journal"]);
    check_name(&path, journal, LinkPolicy::Single)?;
    fs::remove(&path).map_err(|e| io_to_err(&e))?;
    if sync_dir {
        sync_parent(&path)?;
    }
    close_slot(&mut p.files.journal);
    Ok(())
}

/// Under the exclusive lock: replay listed pages (page 1 last), resize,
/// drain main, unlink the journal and drain the directory.
pub fn restore_hot(p: &mut Pager) -> Result<(), Error> {
    if !matches!(p.phase, Phase::Snapshot)
        || in_transaction(p)
        || !matches!(p.lease.access, Access::Exclusive)
    {
        return Err(Error::Transaction);
    }
    check_lease(p)?;
    let proven = vs_proven(p);
    let hot = match p.snap.base {
        Base::Recovered(r) => Some(r),
        _ => None,
    };
    if hot.is_none() {
        // Only a virtual genesis can own an armed zero-page or deferred stale journal.
        if !matches!(p.snap.base, Base::Virtual) || !is_virtual(p) {
            return Ok(());
        }
        if retire_virtual_journal(p)? {
            p.snap.id = tick(&mut p.clock)?;
            if proven {
                p.proof = Proof::Closed(p.lease.id, p.snap.id);
            } else {
                p.proof = Proof::Needed;
            }
            set_phase(p, Phase::Snapshot)?;
            p.io.proof_run = None;
        }
        return Ok(());
    }
    let Some(r) = hot else {
        return Err(Error::Corrupt);
    };
    uj_replay_hot(p, r)?;
    if r.original == 0 {
        p.snap.base = Base::Virtual;
    } else {
        let Some(main) = p.files.main else {
            return Err(Error::Io);
        };
        let restored = read_head(p, main, 0)?;
        if restored.header.page_size != r.size {
            return Err(Error::Corrupt);
        }
        p.snap.head = restored;
        p.snap.head.extent = Extent::Stored(r.original);
    }
    p.snap.id = tick(&mut p.clock)?;
    if proven {
        p.proof = Proof::Closed(p.lease.id, p.snap.id);
    } else {
        p.proof = Proof::Needed;
    }
    set_phase(p, Phase::Snapshot)?;
    p.io.proof_run = None;
    Ok(())
}

/// The shared install/drain/retire tail of a restoration.
/// main ends byte-identical to the logical snapshot the hot journal exposed,
/// so the caller's snapshot id, head and open batch stay valid; only the
/// physical source moves from .Hot to a fresh main epoch.
pub fn uj_replay_hot(p: &mut Pager, r: Recovery) -> Result<(), Error> {
    if !matches!(p.lease.access, Access::Exclusive) {
        return Err(Error::Transaction);
    }
    check_lease(p)?;
    let Some(journal) = p.files.journal else {
        return Err(Error::Io);
    };
    let Some(main) = p.files.main else {
        return Err(Error::Io);
    };
    let result: Result<_, Error> = (|| {
        let length = slot_len(p.files.journal)?;
        let mut scratch = Bytes::new();
        let mut page = Bytes::new();
        let mut one: Option<u64> = None;
        match r.map {
            PageLookup::Indexed(d) => {
                let mut it = scan_dir(d);
                loop {
                    let Some((id, entry)) = next_entry(&mut p.work, d, &mut it)? else {
                        break;
                    };
                    let Entry::UndoOffset(off) = entry else {
                        return Err(Error::Corrupt);
                    };
                    if id.raw == 1 {
                        one = Some(off);
                    } else {
                        uj_copy_page(p, journal, main, off, id, r.size, &mut page)?;
                    }
                }
            }
            PageLookup::Replay(_) => {
                let first = uj_first_segment(journal, length)?;
                let mut cur = uj_cursor_open();
                // Every record in journal order: a repeated page ends on its last
                // record, exactly as the indexed map's last offset does.
                loop {
                    let Some((pg, off)) =
                        uj_next_record(journal, length, &mut cur, first, &mut scratch)?
                    else {
                        break;
                    };
                    if pg == 1 {
                        one = Some(off);
                    } else {
                        uj_copy_page(p, journal, main, off, PageId { raw: pg }, r.size, &mut page)?;
                    }
                }
            }
        }
        match one {
            Some(off) => {
                uj_copy_page(p, journal, main, off, PageId { raw: 1 }, r.size, &mut page)?;
            }
            None => {}
        }
        let target = if r.original == 0 {
            0u64
        } else {
            r.original as u64 * r.size
        };
        if target > MAX_FILE_LEN {
            return Err(Error::ResourceLimit);
        }
        if slot_len(p.files.main)? != target {
            uj_truncate_ref(main, target)?;
        }
        uj_sync_ref(main)?;
        let expected: Option<Recovery> = Some(r);
        let no_nonce: Option<u32> = None;
        uj_retire_journal(p, expected, no_nonce, r.size, true)?;
        match r.map {
            PageLookup::Indexed(held) => {
                let mut dir = held;
                drop_dir(&mut p.work, &mut dir)?;
            }
            PageLookup::Replay(_) => {}
        }
        p.snap.main_bytes = slot_len(p.files.main)?;
        p.snap.base = if r.original == 0 {
            Base::Virtual
        } else {
            Base::Main
        };
        p.snap.main_epoch = tick(&mut p.clock)?;
        Ok(())
    })();
    if result.is_err() {
        p.phase = Phase::Poisoned;
    }
    result
}

/// A crash that interrupted the materialization of a virtual database left
/// nothing committed: truncate and drain main, then retire the zero-record
/// journal (main first, so a fault never leaves torn genesis bytes without
/// their journal). Snapshot id, phase and any open batch stay valid; true
/// when an armed genesis journal was retired.
pub fn uj_replay_genesis(p: &mut Pager) -> Result<bool, Error> {
    let Some(journal) = p.files.journal else {
        return Ok(false);
    };
    let length = slot_len(p.files.journal)?;
    if length == 0 {
        return Ok(false);
    }
    let mut head = Bytes::new();
    let Some(seg) = uj_read_header(journal, 0, length, &mut head)? else {
        return Ok(false);
    };
    if seg.original != 0 || !matches!(seg.form, JournalForm::Stock | JournalForm::PriorFull) {
        return Err(Error::Busy);
    }
    // Walk the segment chain exactly as scan_hot does; only zero-record
    // stock segments are genesis.
    let chain = uj_scan_chain(journal, length, seg, true, &mut head)?;
    let end = chain.end;
    let result: Result<_, Error> = (|| {
        match p.files.main {
            Some(main) => {
                uj_truncate_ref(main, 0)?;
                uj_sync_ref(main)?;
            }
            None => {}
        }
        let expect: Option<Recovery> = Some(Recovery {
            original: 0,
            size: seg.size,
            bytes: end,
            map: PageLookup::Replay(0),
        });
        let no_nonce: Option<u32> = None;
        uj_retire_journal(p, expect, no_nonce, seg.size, true)?;
        p.snap.main_bytes = 0;
        p.snap.main_epoch = tick(&mut p.clock)?;
        Ok(true)
    })();
    if result.is_err() {
        p.phase = Phase::Poisoned;
    }
    result
}

// ---- sector closure --------------------------------------------------------
/// The 64 KiB-sector closure of page x, clipped to the original file. Pages
/// above the original extent keep only their old neighbors.
pub fn uj_band_of(x: u32, old: u32, q: u64) -> Option<Band> {
    if old == 0 || x == 0 || q == 0 {
        return None;
    }
    let first = 1 + q * ((x as u64 - 1) / q);
    if first > old as u64 {
        return None;
    }
    let last = (first + q - 1).min(old as u64);
    Some(Band {
        first: first as u32,
        last: last as u32,
    })
}

/// The aligned interval over the whole removed suffix of a shrink, including
/// the first sector it only partially retains.
pub fn uj_tail_band(to: Head, old: u32, q: u64) -> Option<Band> {
    if old == 0 || q == 0 {
        return None;
    }
    let last = extent_pages(to);
    if last == 0 || last >= old as u64 {
        return None;
    }
    let first = 1 + q * (last / q);
    if first > old as u64 {
        return None;
    }
    Some(Band {
        first: first as u32,
        last: old,
    })
}

/// Build a sector-closure iterator over a sealed batch, optionally including
/// the removed shrink suffix. Commit defers shrink truncation until after the
/// journal is unlinked; policies that sync the parent directory after unlink
/// leave untouched tail pages intact on disk while the journal can still be
/// seen and pass `with_tail = false`, while `SyncPolicy.Normal` skips that
/// directory sync and passes `with_tail = true`.
pub fn uj_bands(
    p: &Pager,
    batch: &Sealed,
    old_pages: u32,
    with_tail: bool,
) -> Result<Bands, Error> {
    if old_pages != uj_old_pages(batch.from) {
        return Err(Error::Corrupt);
    }
    let scan = dirty_scan(p, batch)?;
    let q = UJ_SECTOR_BYTES / p.pool.geometry.size;
    Ok(Bands {
        scan,
        held: None,
        tail: if with_tail {
            uj_tail_band(batch.to, old_pages, q)
        } else {
            None
        },
        first: uj_band_of(1, old_pages, q),
    })
}

/// The immutable full sector-closure iterator over a sealed batch, including
/// any removed shrink suffix (`with_tail = true`).
pub fn bands(p: &Pager, batch: &Sealed, old_pages: u32) -> Result<Bands, Error> {
    uj_bands(p, batch, old_pages, true)
}

/// The raw band stream: page 1's closure first, then the increasing closures of
/// the changed pages, then the removed tail. Never a page-count vector.
pub fn uj_raw_next(p: &mut Pager, batch: &Sealed, it: &mut Bands) -> Result<Option<Band>, Error> {
    let lead = it.first;
    if lead.is_some() {
        it.first = None;
        return Ok(lead);
    }
    let old = uj_old_pages(batch.from);
    let q = UJ_SECTOR_BYTES / p.pool.geometry.size;
    loop {
        let Some(id) = next_dirty(p, batch, &mut it.scan)? else {
            break;
        };
        if id.raw == 1 {
            continue;
        }
        let cand = uj_band_of(id.raw, old, q);
        if cand.is_some() {
            return Ok(cand);
        }
    }
    let end = it.tail;
    if end.is_some() {
        it.tail = None;
        return Ok(end);
    }
    Ok(None)
}

pub fn next_band(p: &mut Pager, batch: &Sealed, it: &mut Bands) -> Result<Option<Band>, Error> {
    loop {
        let Some(nxt) = uj_raw_next(p, batch, it)? else {
            let last = it.held;
            it.held = None;
            return Ok(last);
        };
        let held = it.held;
        match held {
            None => {
                it.held = Some(nxt);
            }
            Some(cur) => {
                if nxt.first <= cur.last {
                    if nxt.last > cur.last {
                        let mut grown = cur;
                        grown.last = nxt.last;
                        it.held = Some(grown);
                    }
                } else {
                    it.held = Some(nxt);
                    return Ok(Some(cur));
                }
            }
        }
    }
}

pub fn band_records(b: Band, lock_page: u32) -> Result<u64, Error> {
    if b.first == 0 || b.last < b.first {
        return Err(Error::Corrupt);
    }
    let width = b.last as u64 - b.first as u64 + 1;
    if b.first <= lock_page && lock_page <= b.last {
        return Ok(width - 1);
    }
    Ok(width)
}

// ---- the DELETE publisher --------------------------------------------------
/// Materialize main for a virtual genesis (journal:176–203). The name is
/// published with O_EXCL and locked before anything else, and never unlinked
/// once visible: a concurrent opener may already hold it. After the lock the
/// name must still be our empty file, no -shm may exist, and every sidecar
/// must be the empty one sampled at admission (or still absent).
pub fn uj_ensure_main(p: &mut Pager) -> Result<(), Error> {
    if p.files.main.is_some() {
        return Ok(());
    }
    let path = &p.files.path;
    let main = create_exclusive_file(path, LinkPolicy::AllowAliases, DEFAULT_FILE_MODE)?;
    let id = main.id;
    let raw = main.raw;
    p.files.main = Some(main);
    let held = 'try_1: {
        if target_os() != Os::MacOs
            && !(match guard_try_slot(raw, FlockMode::ExclusiveNonBlocking) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            })
        {
            break 'try_1 Err(Error::Busy);
        }
        if !(match guard_try_slot(
            raw,
            FlockMode::RangeExclusive {
                start: GUARD_LOCK_START,
                len: GUARD_LOCK_LEN,
            },
        ) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        }) {
            break 'try_1 Err(Error::Busy);
        }
        let st = match guard_verify_slot(raw, path, LinkPolicy::AllowAliases) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        if st.len != 0 || st.file_id() != Some(id) {
            break 'try_1 Err(Error::Busy);
        }
        Ok(())
    };
    if let Err(e) = held {
        close_slot(&mut p.files.main);
        return Err(e);
    }
    p.files.main_rw = true;
    p.lease.guard = Guard::Private;
    p.main_lock = MainLock::Exclusive;
    if regular_stat(&heme_rt::text(&[&path, &"-shm"]))?.is_some() {
        return Err(Error::Busy);
    }
    guard_verify_names(&p.files, LinkPolicy::Single)?;
    if slot_len(p.files.wal)? != 0 || slot_len(p.files.journal)? != 0 {
        return Err(Error::Busy);
    };
    Ok(())
}

/// A fresh empty journal: an inert leftover is removed under its proven
/// identity, an armed one is never overwritten.
pub fn uj_prepare_journal(p: &mut Pager) -> Result<(), Error> {
    if p.files.journal.is_some() {
        let length = slot_len(p.files.journal)?;
        if length == 0 {
            return Ok(());
        }
        let Some(journal) = p.files.journal else {
            return Err(Error::Io);
        };
        let n = length.min(UJ_TAGGED_HEAD);
        let mut head = Bytes::new();
        read_slot(journal, 0, n, &mut head)?;
        let step = journal_header(&head, 0, n);
        let opt = match step {
            Ok(v) => v,
            Err(_) => return Err(Error::Busy),
        };
        // Only an unarmed, inert leftover may go; an armed genesis journal is
        // replayed by uj_settle_sidecars first.
        if opt.is_some() {
            return Err(Error::Busy);
        }
        let path = heme_rt::text(&[&p.files.path, &"-journal"]);
        check_name(&path, journal, LinkPolicy::Single)?;
        fs::remove(&path).map_err(|e| io_to_err(&e))?;
        sync_parent(&path)?;
        close_slot(&mut p.files.journal);
    }
    let mode = sidecar_mode(p.files.main)?;
    p.files.journal = Some(create_exclusive_file(
        &heme_rt::text(&[&p.files.path, &"-journal"]),
        LinkPolicy::Single,
        mode,
    )?);
    Ok(())
}

/// Settle a pinned journal on a `.Virtual` snapshot. A zero-length main file
/// is drained before unlinking a deferred stale journal so an unsynced truncate
/// from an interrupted genesis rollback cannot revert across power loss; a torn
/// non-empty main validates and replays its armed genesis journal instead.
pub fn retire_virtual_journal(p: &mut Pager) -> Result<bool, Error> {
    if p.snap.main_bytes == 0
        && let Some(main) = p.files.main
    {
        if slot_len(p.files.main)? != 0 {
            return Err(Error::Busy);
        }
        if slot_len(p.files.journal)? == 0 {
            return Ok(false);
        }
        uj_sync_ref(main)?;
        if !remove_stale_sidecar(
            &p.files.path,
            main,
            &p.files.journal_name,
            p.files.journal,
            UnlinkPolicy::Required,
        )? {
            return Ok(false);
        }
        close_slot(&mut p.files.journal);
        sync_parent(&p.files.path)?;
        return Ok(true);
    }
    uj_replay_genesis(p)
}

/// Before any rollback publication: a nonempty WAL beside a rollback main is
/// never silently ignored (P10), a hot journal is restored onto main first so
/// preimages come from the verified old main, and an
/// inherited zero WAL is drained so an unsynced truncate cannot resurrect
/// committed frames after power loss.
pub fn uj_settle_sidecars(p: &mut Pager) -> Result<(), Error> {
    if slot_len(p.files.wal)? != 0 {
        return Err(Error::Corrupt);
    }
    if let Base::Recovered(r) = p.snap.base {
        uj_replay_hot(p, r)?;
    }
    if matches!(p.snap.base, Base::Virtual) && p.files.journal.is_some() {
        let _ = retire_virtual_journal(p)?;
    }
    let Some(wal) = p.files.wal else {
        return Ok(());
    };
    uj_sync_ref(wal)
}

// ---- bounded publication runs ----------------------------------------------
/// The byte target of one publication write (1 MiB), shared across
/// `uj_record_pass` and `install_dirty`.
pub const UJ_RUN_BYTES: u64 = 1_048_576;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UjPass {
    Write,
    Verify,
}

/// Lend the publication buffer arm_undo parked. A rollback publisher never
/// reads a WAL, so p.io.batch is idle from arm through install; fetch sees an
/// empty stand-in and can never alias the lent bytes.
pub fn uj_lend(p: &mut Pager) -> Bytes {
    std::mem::take(&mut p.io.batch)
}

/// Extend the held run with page, or return the finished run and start a new
/// one. A gap (the lock page included) or a full run ends it. Page 1 is always
/// its own run: first in the preimage, last in main.
pub fn uj_push_run(held: &mut Option<Band>, page: u32, limit: u64) -> Option<Band> {
    let prior = *held;
    if let Some(b) = prior
        && b.first != 1
        && page as u64 == b.last as u64 + 1
        && (page as u64 - b.first as u64) < limit
    {
        *held = Some(Band {
            first: b.first,
            last: page,
        });
        return None;
    }
    *held = Some(Band {
        first: page,
        last: page,
    });
    prior
}

/// Bounded scratch read cap (256 KiB) for coalescing non-resident preimage
/// reads from main inside `uj_record_run`.
pub const UJ_READ_BYTES: u64 = 262_144;

/// Append one journal record (BE page number, S preimage bytes, BE checksum).
pub fn uj_push_record(buf: &mut Bytes, n: u32, nonce: u32, view: &[u8]) {
    buf.push_bytes(&n.to_be_bytes());
    buf.push_bytes(view);
    buf.push_bytes(&journal_sum(nonce, view).to_be_bytes());
}

/// Write or verify one run of consecutive records at at. Readback derives the
/// expected page numbers from the sealed run, never from the file.
pub fn uj_record_run(
    p: &mut Pager,
    journal: FileRef,
    pass: UjPass,
    run: Band,
    at: u64,
    buf: &mut Bytes,
    raw: &mut Bytes,
) -> Result<u64, Error> {
    let size = p.pool.geometry.size;
    let stride = size + 8;
    let nonce = uj_nonce(p);
    if run.first == 0 || run.last < run.first {
        return Err(Error::Corrupt);
    }
    let count = run.last as u64 + 1 - run.first as u64;
    if matches!(pass, UjPass::Write) {
        buf.clear();
        buf.make_room(count * stride);
        let bulk_main = matches!(p.snap.base, Base::Main)
            && matches!(p.lease.scope, LeaseScope::Named)
            && p.files.main.is_some()
            && (run.last as u64) <= p.snap.main_bytes / size
            && (run.last as u64) <= extent_pages(p.snap.head);
        if bulk_main {
            let Some(main) = p.files.main else {
                return Err(Error::Io);
            };
            let epoch = p.snap.main_epoch;
            let chunk = (UJ_READ_BYTES / size).max(1);
            let mut i = 0u64;
            while i < count {
                let n = (run.first as u64 + i) as u32;
                let tag = Tag {
                    page: PageId { raw: n },
                    version: VersionKey::Main(epoch),
                };
                if let Some(t) = resident(&p.pool, tag) {
                    let view = slot_bytes(&p.pool, t.slot);
                    if view.len() as u64 != size {
                        return Err(Error::Corrupt);
                    }
                    uj_push_record(buf, n, nonce, view);
                    i += 1;
                    continue;
                }
                let mut j = i + 1;
                let stop = count.min(i + chunk);
                while j < stop {
                    let nj = (run.first as u64 + j) as u32;
                    if resident(
                        &p.pool,
                        Tag {
                            page: PageId { raw: nj },
                            version: VersionKey::Main(epoch),
                        },
                    )
                    .is_some()
                    {
                        break;
                    }
                    j += 1;
                }
                let span = j - i;
                let len = span * size;
                if len > u64::MAX - p.bytes_read {
                    return Err(Error::ResourceLimit);
                }
                read_slot(main, (n as u64 - 1) * size, len, raw)?;
                check_read_lease(p)?;
                p.bytes_read += len;
                for k in 0..span {
                    let view = &raw[(k * size) as usize..((k + 1) * size) as usize];
                    uj_push_record(buf, n + k as u32, nonce, view);
                }
                i = j;
            }
        } else {
            for i in 0..count {
                let n = (run.first as u64 + i) as u32;
                let t = fetch(
                    p,
                    PageId { raw: n },
                    VisibilityAt::Committed,
                    ReadHint::Seek,
                )?;
                let view = page_view(p, t)?;
                if view.len() as u64 != size {
                    return Err(Error::Corrupt);
                }
                uj_push_record(buf, n, nonce, view);
            }
        }
        if buf.len() as u64 != count * stride {
            return Err(Error::Corrupt);
        }
        uj_write_ref(journal, at, buf)?;
        return Ok(count);
    }
    read_slot(journal, at, count * stride, buf)?;
    for i in 0..count {
        let off = i * stride;
        if be32(buf, off)? as u64 != run.first as u64 + i {
            return Err(Error::Corrupt);
        }
        let sum = be32(buf, off + 4 + size)?;
        if journal_sum(nonce, &buf[(off + 4) as usize..(off + 4 + size) as usize]) != sum {
            return Err(Error::Corrupt);
        }
    }
    Ok(count)
}

/// One pass over every band record in journal order, in bounded runs.
pub fn uj_record_pass(
    p: &mut Pager,
    batch: &Sealed,
    journal: FileRef,
    pass: UjPass,
    with_tail: bool,
    buf: &mut Bytes,
) -> Result<u64, Error> {
    let stride = p.pool.geometry.size + 8;
    let limit = (UJ_RUN_BYTES / stride).max(1);
    let lock = uj_lock_of(p.pool.geometry.size)?;
    let mut it = uj_bands(p, batch, uj_old_pages(batch.from), with_tail)?;
    let mut raw = Bytes::new();
    let mut held: Option<Band> = None;
    let mut done = 0u64;
    loop {
        let Some(b) = next_band(p, batch, &mut it)? else {
            break;
        };
        for n in b.first as u64..b.last as u64 + 1 {
            if n == lock as u64 {
                continue;
            }
            if let Some(run) = uj_push_run(&mut held, n as u32, limit) {
                done += uj_record_run(
                    p,
                    journal,
                    pass,
                    run,
                    UJ_SECTOR_BYTES + done * stride,
                    buf,
                    &mut raw,
                )?;
            }
        }
    }
    if let Some(run) = held {
        done += uj_record_run(
            p,
            journal,
            pass,
            run,
            UJ_SECTOR_BYTES + done * stride,
            buf,
            &mut raw,
        )?;
    }
    Ok(done)
}

/// Write, drain, verify (under Extra) and arm the undo journal for batch.
pub fn arm_undo(p: &mut Pager, batch: &Sealed, sync: SyncPolicy) -> Result<(), Error> {
    let g = p.pool.geometry;
    let size = g.size;
    let sector = UJ_SECTOR_BYTES;
    let old = uj_old_pages(batch.from);
    let nonce = uj_nonce(p);
    let lock = uj_lock_of(size)?;
    uj_settle_sidecars(p)?;
    uj_ensure_main(p)?;
    uj_prepare_journal(p)?;
    let Some(journal) = p.files.journal else {
        return Err(Error::Io);
    };
    let stride = size + 8;
    // NORMAL skips the parent-directory sync after journal unlink, so a crash
    // can retain the armed journal entry alongside the deferred truncate; keep
    // shrink-tail preimages so hot recovery can still reconstruct old pages.
    let with_tail = matches!(sync, SyncPolicy::Normal);
    let mut count = 0u64;
    let mut it = uj_bands(p, batch, old, with_tail)?;
    loop {
        let Some(b) = next_band(p, batch, &mut it)? else {
            break;
        };
        count += band_records(b, lock)?;
    }
    if count > UJ_COUNT_EOF as u64 - 1 {
        return Err(Error::ResourceLimit);
    }
    if count > (MAX_FILE_LEN - sector) / stride {
        return Err(Error::ResourceLimit);
    }
    let total = sector + count * stride;
    // One bounded buffer (reusing any buffer compact_main parked in p.io.batch),
    // sized for the larger of the zero-padded header sector and one record,
    // carries the header, every record run and readback; install_dirty drops it.
    let mut buf = uj_lend(p);
    buf.clear();
    buf.resize(sector.max(stride) as usize, 0);
    copy_bytes(&mut buf, 1, &UJ_JOURNAL_MAGIC, 1, 7);
    store_u32_le(&mut buf, 8, (count as u32).swap_bytes());
    store_u32_le(&mut buf, 12, nonce.swap_bytes());
    store_u32_le(&mut buf, 16, old.swap_bytes());
    store_u32_le(&mut buf, 20, (sector as u32).swap_bytes());
    store_u32_le(&mut buf, 24, (size as u32).swap_bytes());
    check_name(&p.files.journal_name, journal, LinkPolicy::Single)?;
    uj_write_ref(journal, 0, &buf[..sector as usize])?;
    let run_limit = (UJ_RUN_BYTES / stride).max(1);
    if count > 0 {
        let need = if count >= run_limit {
            stride.max(UJ_RUN_BYTES)
        } else {
            count * stride
        };
        buf.clear();
        buf.make_room(need);
    }
    // Records per band page: BE page number, the old S bytes, the checksum.
    let idx = uj_record_pass(p, batch, journal, UjPass::Write, with_tail, &mut buf)?;
    if idx != count {
        return Err(Error::Corrupt);
    }
    if !matches!(sync, SyncPolicy::Normal | SyncPolicy::Off) {
        uj_sync_ref(journal)?;
    }
    // Under Extra, read the unarmed manifest back before any main byte moves;
    // hot-journal replay still checks every record checksum on recovery.
    if matches!(sync, SyncPolicy::Extra) {
        let seen = uj_record_pass(p, batch, journal, UjPass::Verify, with_tail, &mut buf)?;
        if seen != count {
            return Err(Error::Corrupt);
        }
    }
    if slot_len(p.files.journal)? != total {
        return Err(Error::Corrupt);
    }
    buf.clear();
    // Park the buffer for install_dirty.
    p.io.batch = buf;
    uj_write_ref(journal, 0, &UJ_ARMED_MAGIC)?;
    if !matches!(sync, SyncPolicy::Off) {
        uj_sync_ref(journal)?;
        sync_parent(&heme_rt::text(&[&p.files.path, &"-journal"]))?;
    };
    Ok(())
}

/// Install one run of consecutive dirty pages. A singleton borrows its frame
/// directly; no frame view survives a later fetch.
pub fn uj_install_run(
    p: &mut Pager,
    main: FileRef,
    run: Band,
    buf: &mut Bytes,
) -> Result<(), Error> {
    let g = p.pool.geometry;
    let first = PageId { raw: run.first };
    let at = page_offset(g, first)?;
    if run.first == run.last {
        let t = fetch(p, first, VisibilityAt::Current, ReadHint::Seek)?;
        uj_write_ref(main, at, page_view(p, t)?)?;
        return Ok(());
    }
    let bytes = (run.last as u64 + 1 - run.first as u64) * g.size;
    buf.clear();
    buf.make_room(bytes);
    for n in run.first as u64..run.last as u64 + 1 {
        let t = fetch(
            p,
            PageId { raw: n as u32 },
            VisibilityAt::Current,
            ReadHint::Seek,
        )?;
        buf.push_bytes(page_view(p, t)?);
    }
    if buf.len() as u64 != bytes {
        return Err(Error::Corrupt);
    }
    uj_write_ref(main, at, buf)
}

/// Install changed pages in bounded runs, page 1 alone and last, then resize
/// and drain main. The lent publication buffer is dropped on the way out.
pub fn install_dirty(p: &mut Pager, batch: &Sealed, sync: SyncPolicy) -> Result<(), Error> {
    let Some(main) = p.files.main else {
        return Err(Error::Io);
    };
    let g = p.pool.geometry;
    let mut scan = dirty_scan(p, batch)?;
    let mut buf = uj_lend(p);
    let limit = (UJ_RUN_BYTES / g.size).max(1);
    let mut held: Option<Band> = None;
    loop {
        let Some(id) = next_dirty(p, batch, &mut scan)? else {
            break;
        };
        if let Some(run) = uj_push_run(&mut held, id.raw, limit) {
            uj_install_run(p, main, run, &mut buf)?;
        }
    }
    // next_dirty yields page 1 exactly once and last.
    let Some(last) = held else {
        return Err(Error::Corrupt);
    };
    if last.first != 1 || last.last != 1 {
        return Err(Error::Corrupt);
    }
    uj_install_run(p, main, last, &mut buf)?;
    let pages = extent_pages(batch.to);
    if pages > MAX_FILE_LEN / g.size {
        return Err(Error::ResourceLimit);
    }
    let target = pages * g.size;
    // Only extend before syncing main; shrinking is deferred until after
    // retire_undo unlinks the journal so untouched tail pages stay intact on
    // disk while a post-unlink directory sync prevents the journal from
    // reappearing (NORMAL skips that sync and keeps tail preimages in the
    // journal; page 1 already records the shrunk page_count).
    if slot_len(p.files.main)? < target {
        uj_truncate_ref(main, target)?;
    }
    if !matches!(sync, SyncPolicy::Off) {
        uj_sync_ref(main)?;
    };
    Ok(())
}

/// Verified unlink of the armed journal, draining the directory when required,
/// followed by any deferred shrink of main now that the commit is durable.
pub fn retire_undo(p: &mut Pager, sync: SyncPolicy) -> Result<(), Error> {
    let no_expect: Option<Recovery> = None;
    let want: Option<u32> = Some(uj_nonce(p));
    {
        let size = p.pool.geometry.size;
        uj_retire_journal(
            p,
            no_expect,
            want,
            size,
            !matches!(sync, SyncPolicy::Normal | SyncPolicy::Off),
        )
    }?;
    let Some(main) = p.files.main else {
        return Ok(());
    };
    let Some(live) = p.edits.live else {
        return Ok(());
    };
    let g = p.pool.geometry;
    let pages = extent_pages(live);
    if pages > MAX_FILE_LEN / g.size {
        return Err(Error::ResourceLimit);
    }
    let target = pages * g.size;
    if target < p.snap.main_bytes && slot_len(p.files.main)? > target {
        uj_truncate_ref(main, target)?;
    };
    Ok(())
}
