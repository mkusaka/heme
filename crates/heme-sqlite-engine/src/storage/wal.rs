use crate::*;

pub const WAL_HEADER_LEN: u64 = 32;

pub const WAL_FRAME_HEADER_LEN: u64 = 24;

pub const WAL_MAGIC_NATIVE: u32 = 0x377f_0682;

pub const WAL_MAGIC_BIG: u32 = 0x377f_0683;

pub const WAL_VERSION: u32 = 3007000;

/// The decoded 32-byte WAL header.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WalHeader {
    pub page_size: u64,
    pub checkpoint_seq: u32,
    pub salt1: u32,
    pub salt2: u32,
    pub cksum1: u32,
    pub cksum2: u32,
    pub big_endian: bool,
}

/// What a scan of a WAL proved: the committed page map and the database size at the
/// last commit frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WalInfo {
    pub page_size: u64,
    pub frames: u64,
    pub last_db_size: u64,
    pub valid: bool,
}

pub const MAX_WAL_PAGES: u64 = 262_144;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pair {
    pub a: u32,
    pub b: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct Frontier {
    pub frames: u32,
    pub pages: u32,
    pub sum: Pair,
}

#[derive(Clone, Copy, Debug)]
pub struct Generation {
    pub id: Epoch,
    pub header: WalHeader,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Handoff {
    Inherited,
    Adopted,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Durability {
    Unknown,
    Empty,
    Through(Epoch, u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Install {
    Unknown,
    Through(Epoch, u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Restart {
    Continuing,
    NextAppend,
}

#[derive(Clone, Copy, Debug)]
pub struct WalState {
    pub generation: Option<Generation>,
    pub committed: Frontier,
    pub map: PageLookup,
    pub handoff: Handoff,
    pub stable: Durability,
    pub installed: Install,
    pub restart: Restart,
    // A live reader's map lives in the SQLite index regions copied to io.shm.
    pub shared: Option<SharedIndex>,
}

#[derive(Clone, Copy, Debug)]
pub struct Rolling {
    pub header: WalHeader,
    pub checked: u32,
    pub sum: Pair,
    pub committed: Frontier,
}

#[derive(Clone, Copy, Debug)]
pub struct FrameHeader {
    pub page: PageId,
    pub pages: u32,
    pub sum: Pair,
}

/// SQLite 3.55.0 WAL-index geometry (wal.c): each 32 KiB region holds 4096
/// page numbers, then 8192 u16 hash slots at byte 16384. Region zero cedes its
/// first 136 bytes (34 words) to the two headers and the checkpoint block.
pub const SHM_BYTES: u64 = 32_768;

pub const SHM_PAGES: u64 = 4096;

pub const SHM_FIRST: u64 = 4062;

pub const SHM_SLOTS: u64 = 8192;

pub const SHM_HASH_AT: u64 = 16_384;

pub const SHM_PREFIX: u64 = 136;

/// A reader copies at most 8 MiB of regions (about a million unbackfilled
/// frames); a longer live suffix is proven by the full scan instead.
pub const SHM_READ_REGIONS: u64 = 256;

/// The open transaction's page numbers wait here until its commit frame; a
/// longer uncommitted tail falls back to a second pass over the proven prefix.
pub const PENDING_LIMIT: u64 = 1_048_576;

/// The unbackfilled committed frames [first, last] of a live pin, resolved
/// through regions base..base+regions held in io.shm.
#[derive(Clone, Copy, Debug)]
pub struct SharedIndex {
    pub first: u32,
    pub last: u32,
    pub base: u64,
    pub regions: u64,
}

/// walFramePage: the region holding one-based frame `frame`.
pub fn shm_region(frame: u64) -> u64 {
    (frame + SHM_PAGES - SHM_FIRST - 1) / SHM_PAGES
}

/// walHashGet's iZero: the frame just before a region's first slot.
#[inline]
pub fn shm_zero(part: u64) -> u64 {
    if part == 0 {
        0
    } else {
        SHM_FIRST + (part - 1) * SHM_PAGES
    }
}

/// A region's page-number array, relative to the region start.
#[inline]
pub fn shm_pgnos(part: u64) -> u64 {
    if part == 0 { SHM_PREFIX } else { 0 }
}

/// walHash: (page * 383) mod 8192.
#[inline]
pub fn shm_hash(page: u32) -> u64 {
    (page as u64 * 383) & (SHM_SLOTS - 1)
}

pub fn shm_hash_clear(buf: &mut Bytes) {
    let end = SHM_HASH_AT + SHM_SLOTS * 2;
    if end <= buf.len() as u64 {
        let s = &mut buf[SHM_HASH_AT as usize..end as usize];
        let z = U8x32::splat(0);
        let mut i: u64 = 0;
        while i + 32 <= s.len() as u64 {
            z.store(s, i);
            i += 32;
        }
        return;
    }
    for k in 0..(SHM_SLOTS / 2) {
        store_u32_le(buf, SHM_HASH_AT + k * 4, 0);
    }
}

pub fn shm_hash_insert(buf: &mut Bytes, idx: u64, page: u32) -> Result<(), Error> {
    let mut key = shm_hash(page);
    for _ in 0..SHM_SLOTS {
        let at = SHM_HASH_AT + key * 2;
        if load_u16_le(buf, at) == 0 {
            store_u16_le(buf, at, idx as u16);
            return Ok(());
        }
        key = (key + 1) & (SHM_SLOTS - 1);
    }
    Err(Error::Corrupt)
}

/// SQLite walCleanupHash: rebuild aHash for the already-valid slots 1..idx
/// from aPgno instead of punching holes in linear-probe chains.
pub fn shm_hash_rebuild(buf: &mut Bytes, part: u64, idx: u64) -> Result<(), Error> {
    shm_hash_clear(buf);
    if idx > 1 {
        let base = shm_pgnos(part);
        for slot in 1..idx {
            let page = load_u32_le(buf, base + (slot - 1) * 4);
            if page != 0 {
                shm_hash_insert(buf, slot, page)?;
            }
        }
    };
    Ok(())
}

pub fn shm_hash_stale(buf: &[u8], idx: u64) -> bool {
    for k in 0..SHM_SLOTS {
        if load_u16_le(buf, SHM_HASH_AT + k * 2) as u64 >= idx {
            return true;
        }
    }
    false
}

/// One-based slot index of `frame` inside WAL-index region `part`. Region 0
/// holds `SHM_FIRST` (4062) slots before `SHM_HASH_AT`; later regions hold `SHM_PAGES` (4096).
#[inline]
pub fn shm_slot_idx(part: u64, frame: u64) -> Result<u64, Error> {
    if part > (u64::MAX - SHM_BYTES) / SHM_BYTES {
        return Err(Error::Corrupt);
    }
    let zero = shm_zero(part);
    if frame <= zero {
        return Err(Error::Corrupt);
    }
    let idx = frame - zero;
    let cap = if part == 0 { SHM_FIRST } else { SHM_PAGES };
    if idx > cap {
        return Err(Error::Corrupt);
    }
    Ok(idx)
}

/// Prepare a loaded region before a batch of appends: if any hash entry still
/// names a slot at or after the next frame, rebuild the whole table from aPgno.
pub fn shm_region_prepare(buf: &mut Bytes, part: u64, frame: u64) -> Result<(), Error> {
    let idx = shm_slot_idx(part, frame)?;
    if buf.len() as u64 != SHM_BYTES {
        return Err(Error::Corrupt);
    }
    if idx == 1 {
        shm_hash_clear(buf);
    } else if shm_hash_stale(buf, idx) {
        shm_hash_rebuild(buf, part, idx)?;
    };
    Ok(())
}

/// Fast append after the caller prepared/owns the region and its hash table.
pub fn shm_append_prepared(buf: &mut Bytes, part: u64, frame: u64, page: u32) -> Result<(), Error> {
    let idx = shm_slot_idx(part, frame)?;
    if buf.len() as u64 != SHM_BYTES {
        return Err(Error::Corrupt);
    }
    if idx == 1 {
        shm_hash_clear(buf);
    }
    store_u32_le(buf, shm_pgnos(part) + (idx - 1) * 4, page);
    shm_hash_insert(buf, idx, page)
}

/// walIndexAppend's region preparation straight in a pinned live index:
/// a region's first frame clears its aPgno and aHash; otherwise a page number
/// left in this frame's own slot marks an aborted writer, and walCleanupHash
/// drops every hash entry at or past the frame and zeroes the page numbers from
/// it on. Earlier entries never probed past a later one, so their chains stay
/// whole for readers walking them concurrently.
pub fn shm_pin_prepare(pin: &SharedRwPin, part: u64, frame: u64) -> Result<(), Error> {
    let idx = shm_slot_idx(part, frame)?;
    let base = part * SHM_BYTES;
    let pgnos = base + shm_pgnos(part);
    if idx == 1 {
        if !pin.zero(pgnos, SHM_BYTES - shm_pgnos(part)) {
            return Err(Error::Corrupt);
        }
        return Ok(());
    }
    if pin.load_u32_le(pgnos + (idx - 1) * 4) == 0 {
        return Ok(());
    }
    for k in 0..SHM_SLOTS {
        let at = base + SHM_HASH_AT + k * 2;
        if pin.load_u16_le(at) as u64 >= idx && !pin.store_u16_le(at, 0) {
            return Err(Error::Corrupt);
        }
    }
    if !pin.zero(
        pgnos + (idx - 1) * 4,
        base + SHM_HASH_AT - (pgnos + (idx - 1) * 4),
    ) {
        return Err(Error::Corrupt);
    };
    Ok(())
}

/// walIndexAppend's store straight in a pinned live index: the page number
/// first, then its hash slot, each one atomic word.
pub fn shm_pin_append(pin: &SharedRwPin, part: u64, frame: u64, page: u32) -> Result<(), Error> {
    let idx = shm_slot_idx(part, frame)?;
    let base = part * SHM_BYTES;
    if !pin.store_u32_le(base + shm_pgnos(part) + (idx - 1) * 4, page) {
        return Err(Error::Corrupt);
    }
    let hash_base = base + SHM_HASH_AT;
    let hash_bytes = SHM_SLOTS * 2;
    let plen = pin.len();
    let can_wide = hash_base <= plen && hash_bytes <= plen - hash_base;
    let mut key = shm_hash(page);
    let mut rem = SHM_SLOTS;
    while (key & 3) != 0 && rem != 0 {
        let at = hash_base + key * 2;
        if pin.load_u16_le(at) == 0 {
            if !pin.store_u16_le(at, idx as u16) {
                return Err(Error::Corrupt);
            }
            return Ok(());
        }
        key = (key + 1) & (SHM_SLOTS - 1);
        rem -= 1;
    }
    while can_wide && rem >= 4 {
        let at = hash_base + key * 2;
        let w = pin.load_u64_le(at);
        if ((w.wrapping_sub(0x0001_0001_0001_0001) & (w ^ 0xffff_ffff_ffff_ffff))
            & 0x8000_8000_8000_8000)
            != 0
        {
            let lane = if (w & 0xffff) == 0 {
                0u64
            } else if (w & 0xffff_0000) == 0 {
                2
            } else if (w & 0xffff_0000_0000) == 0 {
                4
            } else {
                6
            };
            if !pin.store_u16_le(at + lane, idx as u16) {
                return Err(Error::Corrupt);
            }
            return Ok(());
        }
        key = (key + 4) & (SHM_SLOTS - 1);
        rem -= 4;
    }
    while rem != 0 {
        let at = hash_base + key * 2;
        if pin.load_u16_le(at) == 0 {
            if !pin.store_u16_le(at, idx as u16) {
                return Err(Error::Corrupt);
            }
            return Ok(());
        }
        key = (key + 1) & (SHM_SLOTS - 1);
        rem -= 1;
    }
    Err(Error::Corrupt)
}

/// walIndexAppend into one region-sized buffer. The first frame clears aHash;
/// stale entries at or past this frame trigger a full walCleanupHash rebuild
/// from aPgno so linear-probing chains stay intact.
pub fn shm_append(buf: &mut Bytes, part: u64, frame: u64, page: u32) -> Result<(), Error> {
    let idx = shm_slot_idx(part, frame)?;
    if buf.len() as u64 != SHM_BYTES {
        return Err(Error::Corrupt);
    }
    if idx == 1 {
        shm_hash_clear(buf);
    } else if shm_hash_stale(buf, idx) {
        shm_hash_rebuild(buf, part, idx)?;
    }
    store_u32_le(buf, shm_pgnos(part) + (idx - 1) * 4, page);
    shm_hash_insert(buf, idx, page)
}

/// walFindFrame over the copied regions, newest region first: the largest
/// frame in [first, last] whose page-number word names `page`.
pub fn shared_frame(p: &Pager, s: SharedIndex, page: u32) -> Result<Option<WalFrame>, Error> {
    let b = &p.io.shm;
    if b.len() as u64 != s.regions * SHM_BYTES {
        return Err(Error::Corrupt);
    }
    let first = s.first as u64;
    let last = s.last as u64;
    let mut k = s.regions;
    while k > 0 {
        k -= 1;
        let part = s.base + k;
        let off = k * SHM_BYTES;
        let zero = shm_zero(part);
        let pgnos = off + shm_pgnos(part);
        // The region's newest frame in range is the most any probe here can
        // find: when it carries the page, it is the answer.
        let cap = if part == 0 { SHM_FIRST } else { SHM_PAGES };
        let top = last.min(zero + cap);
        if top >= first && top > zero && load_u32_le(b, pgnos + (top - zero - 1) * 4) == page {
            return Ok(Some(WalFrame { raw: top as u32 }));
        }
        let hash = off + SHM_HASH_AT;
        let mut key = shm_hash(page);
        let mut best = 0u64;
        let open = 'find_1: {
            for _ in 0..SHM_SLOTS {
                let slot = load_u16_le(b, hash + key * 2) as u64;
                if slot == 0 {
                    break 'find_1 true;
                }
                if slot > cap {
                    return Err(Error::Corrupt);
                }
                if load_u32_le(b, pgnos + (slot - 1) * 4) == page {
                    let frame = slot + zero;
                    if frame <= last && frame >= first && frame > best {
                        best = frame;
                    }
                }
                key = (key + 1) & (SHM_SLOTS - 1);
            }
            false
        };
        if !open {
            return Err(Error::Corrupt);
        }
        if best != 0 {
            return Ok(Some(WalFrame { raw: best as u32 }));
        }
    }
    Ok(None)
}

/// One frame header of the pinned prefix, as the interior and end checks need it.
pub fn frame_head(p: &mut Pager, h: WalHeader, frame: u32) -> Result<FrameHeader, Error> {
    let Some(wal) = p.files.wal else {
        return Err(Error::Io);
    };
    read_slot(
        wal,
        WAL_HEADER_LEN + (frame as u64 - 1) * wal_stride(h)?,
        WAL_FRAME_HEADER_LEN,
        &mut p.io.batch,
    )?;
    let b = &p.io.batch;
    if be32(b, 8)? != h.salt1 || be32(b, 12)? != h.salt2 {
        return Err(Error::Busy);
    }
    Ok(FrameHeader {
        page: PageId { raw: be32(b, 0)? },
        pages: be32(b, 4)?,
        sum: Pair {
            a: be32(b, 16)?,
            b: be32(b, 20)?,
        },
    })
}

/// Adopt a live index's committed prefix without reading the log (stock
/// walTryBeginRead + walFindFrame). The checksummed header names the end; the
/// end frame's own header must carry the published size, salts and chain
/// value; backfill, mark and attempted must land on commit frames; and every
/// unbackfilled frame must have a page number. An index without page numbers
/// for its frames returns None, and the caller proves the prefix by scanning.
pub fn shared_view(p: &mut Pager, h: WalHeader, live: LivePin) -> Result<Option<WalState>, Error> {
    let Some(shm) = p.files.shm else {
        return Ok(None);
    };
    let pub_ = live.published;
    let end = pub_.end;
    if end == 0
        || end > FRAME_LIMIT
        || pub_.pages == 0
        || pub_.pages > FRAME_LIMIT
        || pub_.salt1 != h.salt1
        || pub_.salt2 != h.salt2
    {
        return Err(Error::Busy);
    }
    if live.backfill > live.attempted || live.attempted > end {
        return Err(Error::Busy);
    }
    let ReadSlot::Positive(slot, mark) = live.slot else {
        return Err(Error::Busy);
    };
    if slot == 0 || slot >= 5 || mark == 0 || mark < live.backfill || mark > end {
        return Err(Error::Busy);
    }
    let last = frame_head(p, h, end)?;
    if last.page.raw == 0
        || last.page.raw > FRAME_LIMIT
        || last.page.raw as u64 == lock_page(p.pool.geometry)
        || last.pages != pub_.pages
        || last.sum.a != pub_.sum1
        || last.sum.b != pub_.sum2
    {
        return Err(Error::Busy);
    }
    for &at in [live.backfill, mark, live.attempted].iter() {
        if at != 0 && at != end && frame_head(p, h, at)?.pages == 0 {
            return Err(Error::Busy);
        }
    }
    let mut s = SharedIndex {
        first: live.backfill + 1,
        last: end,
        base: 0,
        regions: 0,
    };
    let lo = live.backfill as u64 + 1;
    let hi = end as u64;
    p.io.shm.clear();
    if lo <= hi {
        let base = shm_region(lo);
        let top = shm_region(hi);
        let n = top - base + 1;
        if n > SHM_READ_REGIONS {
            return Ok(None);
        }
        if let Err(e) = read_slot(shm, base * SHM_BYTES, n * SHM_BYTES, &mut p.io.shm) {
            p.io.shm.clear();
            if matches!(e, Error::Truncated) {
                return Err(Error::Busy);
            }
            return Err(e);
        }
        let b = &p.io.shm;
        for part in base..(top + 1) {
            let zero = shm_zero(part);
            let cap = if part == 0 { SHM_FIRST } else { SHM_PAGES };
            let from = lo.max(zero + 1);
            let to = hi.min(zero + cap);
            let words = (part - base) * SHM_BYTES + shm_pgnos(part);
            // walIndexAppend fills a region's slots in frame order, so its last
            // slot in range proves the ones before it were written; an index
            // without page numbers falls back to the checked pass. SQLite
            // trusts the rest of the index as published.
            if from > to {
                p.io.shm.clear();
                return Ok(None);
            }
            let first_pg = load_u32_le(b, words + (from - zero - 1) * 4);
            let last_pg = load_u32_le(b, words + (to - zero - 1) * 4);
            if first_pg == 0
                || first_pg > FRAME_LIMIT
                || last_pg == 0
                || last_pg > FRAME_LIMIT
                || (to == hi && last_pg != last.page.raw)
            {
                p.io.shm.clear();
                return Ok(None);
            }
        }
        s.base = base;
        s.regions = n;
    }
    let mut state = empty_log();
    state.handoff = Handoff::Adopted;
    state.generation = Some(Generation {
        id: tick(&mut p.clock)?,
        header: h,
    });
    state.committed = Frontier {
        frames: end,
        pages: pub_.pages,
        sum: Pair {
            a: pub_.sum1,
            b: pub_.sum2,
        },
    };
    state.shared = Some(s);
    Ok(Some(state))
}

// One window of the bounded distinct counter: one bit per page number, 2 MiB of bits.
pub const REPLAY_WINDOW: u64 = 16_777_216;

// The largest page number a frame or a committed size may name. 0xffff_ffff never is one.
pub const FRAME_LIMIT: u32 = 0xffff_fffe;

/// The whole on-disk span of one frame: its 24-byte header plus the page it carries.
#[inline]
pub fn wal_stride(h: WalHeader) -> Result<u64, Error> {
    if !page_size_valid(h.page_size) {
        return Err(Error::Corrupt);
    }
    Ok(WAL_FRAME_HEADER_LEN + h.page_size)
}

/// Complete frames per bounded batch: never more than WINDOW_BYTES of log at once.
pub fn wal_batch(h: WalHeader) -> Result<u64, Error> {
    let stride = wal_stride(h)?;
    Ok((WINDOW_BYTES / stride).max(1))
}

/// Count the distinct committed page numbers inside the half-open range [lo, hi)
/// without writable scratch and without allocating to the largest key: disjoint
/// 2 MiB key windows over the still pinned committed prefix, at most 256 of them.
pub fn replay_count(
    p: &mut Pager,
    h: WalHeader,
    frames: u32,
    lo: u64,
    hi: u64,
) -> Result<u64, Error> {
    if hi <= lo || frames == 0 {
        return Ok(0);
    }
    let Some(wal) = p.files.wal else {
        return Err(Error::Io);
    };
    let stride = wal_stride(h)?;
    let per_batch = wal_batch(h)?;
    let stop = WAL_HEADER_LEN + frames as u64 * stride;
    let mut marks = Bytes::new();
    let mut total = 0u64;
    let mut base = lo;
    while base < hi {
        let width = (hi - base).min(REPLAY_WINDOW);
        let end = base + width;
        marks.clear();
        marks.resize(((width + 7) / 8) as usize, 0);
        let mut at = WAL_HEADER_LEN;
        while stride <= stop - at {
            let left = (stop - at) / stride;
            let count = left.min(per_batch);
            let span = count * stride;
            read_slot(wal, at, span, &mut p.io.batch)?;
            let mut k: u64 = 0;
            while k < count {
                let off = k * stride;
                let v = be32(&p.io.batch, off)? as u64;
                if v >= base && v < end {
                    let bit = v - base;
                    let at_byte = bit / 8;
                    let seen = (&marks)[at_byte as usize];
                    let mark = 1u8 << (bit & 7) as u8;
                    if (seen & mark) == 0 {
                        marks[at_byte as usize] = seen | mark;
                        total += 1;
                    }
                }
                k += 1;
            }
            at += span;
        }
        base = end;
    }
    Ok(total)
}

/// The newest committed frame for one page when no map is resident: walk complete
/// frame headers backward from the proven frontier. Nothing past it is trusted.
pub fn replay_frame(
    p: &mut Pager,
    page: PageId,
    h: WalHeader,
    frames: u32,
) -> Result<Option<WalFrame>, Error> {
    let Some(wal) = p.files.wal else {
        return Err(Error::Io);
    };
    let stride = wal_stride(h)?;
    let per_batch = wal_batch(h)?;
    let mut last = frames as u64;
    while last >= 1 {
        let count = last.min(per_batch);
        let first = last - count + 1;
        let at = WAL_HEADER_LEN + (first - 1) * stride;
        read_slot(wal, at, count * stride, &mut p.io.batch)?;
        let mut k = count;
        while k > 0 {
            k -= 1;
            let off = k * stride;
            if be32(&p.io.batch, off)? == page.raw {
                return Ok(Some(WalFrame {
                    raw: (first + k) as u32,
                }));
            }
        }
        last = first - 1;
    }
    Ok(None)
}

// A = [[1, 1], [1, 2]] advances (s1, s2) by one 8-byte pair; A^64 mod 2^32
// advances by 512 bytes (64 pairs): [[F_127, F_128], [F_128, F_129]] mod 2^32.
pub const WAL_CKSUM_A64_00: u32 = 0x9bcc_a01d;

pub const WAL_CKSUM_A64_01: u32 = 0xaedf_2ac5;

pub const WAL_CKSUM_A64_11: u32 = 0x4aab_cae2;

// Reversed Fibonacci weights F_{128}, F_{127}, ..., F_0 mod 2^32 for 512-byte blocks.
pub const WAL_FIB_REV_128: [u32; 129] = [
    0xaedf2ac5, 0x9bcca01d, 0x13128aa8, 0x88ba1575, 0x8a587533, 0xfe61a042, 0x8bf6d4f1, 0x726acb51,
    0x198c09a0, 0x58dec1b1, 0xc0ad47ef, 0x983179c2, 0x287bce2d, 0x6fb5ab95, 0xb8c62298, 0xb6ef88fd,
    0x01d6999b, 0xb518ef62, 0x4cbdaa39, 0x685b4529, 0xe4626510, 0x83f8e019, 0x606984f7, 0x238f5b22,
    0x3cda29d5, 0xe6b5314d, 0x5624f888, 0x909038c5, 0xc594bfc3, 0xcafb7902, 0xfa9946c1, 0xd0623241,
    0x2a371480, 0xa62b1dc1, 0x840bf6bf, 0x221f2702, 0x61eccfbd, 0xc0325745, 0xa1ba7878, 0x1e77decd,
    0x834299ab, 0x9b354522, 0xe80d5489, 0xb327f099, 0x34e563f0, 0x7e428ca9, 0xb6a2d747, 0xc79fb562,
    0xef0321e5, 0xd89c937d, 0x16668e68, 0xc2360515, 0x54308953, 0x6e057bc2, 0xe62b0d91, 0x87da6e31,
    0x5e509f60, 0x2989ced1, 0x34c6d08f, 0xf4c2fe42, 0x4003d24d, 0xb4bf2bf5, 0x8b44a658, 0x297a859d,
    0x61ca20bb, 0xc7b064e2, 0x9a19bbd9, 0x2d96a909, 0x6c8312d0, 0xc1139639, 0xab6f7c97, 0x15a419a2,
    0x95cb62f5, 0x7fd8b6ad, 0x15f2ac48, 0x69e60a65, 0xac0ca1e3, 0xbdd96882, 0xee333961, 0xcfa62f21,
    0x1e8d0a40, 0xb11924e1, 0x6d73e55f, 0x43a53f82, 0x29cea5dd, 0x19d699a5, 0x0ff80c38, 0x09de8d6d,
    0x06197ecb, 0x03c50ea2, 0x02547029, 0x01709e79, 0x00e3d1b0, 0x008cccc9, 0x005704e7, 0x0035c7e2,
    0x00213d05, 0x00148add, 0x000cb228, 0x0007d8b5, 0x0004d973, 0x0002ff42, 0x0001da31, 0x00012511,
    0x0000b520, 0x00006ff1, 0x0000452f, 0x00002ac2, 0x00001a6d, 0x00001055, 0x00000a18, 0x0000063d,
    0x000003db, 0x00000262, 0x00000179, 0x000000e9, 0x00000090, 0x00000059, 0x00000037, 0x00000022,
    0x00000015, 0x0000000d, 0x00000008, 0x00000005, 0x00000003, 0x00000002, 0x00000001, 0x00000001,
    0x00000000,
];

#[inline(always)]
pub fn wal_cksum_le_512(blk: &[u8], s1: u32, s2: u32) -> (u32, u32) {
    let fib = &WAL_FIB_REV_128[..129];
    let mut a1 = U32x8::splat(0);
    let mut a2 = U32x8::splat(0);
    let mut b1 = U32x8::splat(0);
    let mut b2 = U32x8::splat(0);
    let mut k: u64 = 0;
    while k < 128 {
        let v0 = U32x8::load(blk, k << 2u64);
        let v1 = U32x8::load(blk, k.wrapping_add(8) << 2u64);
        a2 = a2 + v0 * U32x8::load_slice(fib, k);
        a1 = a1 + v0 * U32x8::load_slice(fib, k.wrapping_add(1));
        b2 = b2 + v1 * U32x8::load_slice(fib, k.wrapping_add(8));
        b1 = b1 + v1 * U32x8::load_slice(fib, k.wrapping_add(9));
        k = k.wrapping_add(16);
    }
    let c1 = (a1 + b1).reduce_add();
    let c2 = (a2 + b2).reduce_add();
    let n1 = s1
        .wrapping_mul(WAL_CKSUM_A64_00)
        .wrapping_add(s2.wrapping_mul(WAL_CKSUM_A64_01))
        .wrapping_add(c1);
    let n2 = s1
        .wrapping_mul(WAL_CKSUM_A64_01)
        .wrapping_add(s2.wrapping_mul(WAL_CKSUM_A64_11))
        .wrapping_add(c2);
    (n1, n2)
}

/// The SQLite checksum chain: for each consecutive pair of 32-bit words,
/// s1 += x0 + s2; s2 += x1 + s1, all modulo 2^32. Words are native order for a
/// native-endian log and byte-swapped for a big-endian one. A trailing partial pair
/// is not part of the chain.
pub fn wal_cksum(data: &[u8], s1_in: u32, s2_in: u32, big_endian: bool) -> (u32, u32) {
    let mut s1 = s1_in;
    let mut s2 = s2_in;
    let n = data.len() as u64;
    let n32: u64 = n - (n & 31);
    let n8: u64 = n - (n & 7);
    let mut i: u64 = 0;
    if !big_endian {
        let n512: u64 = n - (n & 511);
        while i < n512 {
            let r = wal_cksum_le_512(&data[i as usize..(i + 512) as usize], s1, s2);
            s1 = r.0;
            s2 = r.1;
            i += 512;
        }
        while i < n32 {
            let w0 = load_u64_le(data, i);
            let w1 = load_u64_le(data, i + 8);
            let w2 = load_u64_le(data, i + 16);
            let w3 = load_u64_le(data, i + 24);
            s1 = s1.wrapping_add((w0 & 0xffff_ffff) as u32).wrapping_add(s2);
            s2 = s2.wrapping_add((w0 >> 32) as u32).wrapping_add(s1);
            s1 = s1.wrapping_add((w1 & 0xffff_ffff) as u32).wrapping_add(s2);
            s2 = s2.wrapping_add((w1 >> 32) as u32).wrapping_add(s1);
            s1 = s1.wrapping_add((w2 & 0xffff_ffff) as u32).wrapping_add(s2);
            s2 = s2.wrapping_add((w2 >> 32) as u32).wrapping_add(s1);
            s1 = s1.wrapping_add((w3 & 0xffff_ffff) as u32).wrapping_add(s2);
            s2 = s2.wrapping_add((w3 >> 32) as u32).wrapping_add(s1);
            i += 32;
        }
        while i < n8 {
            let w = load_u64_le(data, i);
            s1 = s1.wrapping_add((w & 0xffff_ffff) as u32).wrapping_add(s2);
            s2 = s2.wrapping_add((w >> 32) as u32).wrapping_add(s1);
            i += 8;
        }
    } else {
        while i < n32 {
            let w0 = load_u64_le(data, i).swap_bytes();
            let w1 = load_u64_le(data, i + 8).swap_bytes();
            let w2 = load_u64_le(data, i + 16).swap_bytes();
            let w3 = load_u64_le(data, i + 24).swap_bytes();
            s1 = s1.wrapping_add((w0 >> 32) as u32).wrapping_add(s2);
            s2 = s2.wrapping_add((w0 & 0xffff_ffff) as u32).wrapping_add(s1);
            s1 = s1.wrapping_add((w1 >> 32) as u32).wrapping_add(s2);
            s2 = s2.wrapping_add((w1 & 0xffff_ffff) as u32).wrapping_add(s1);
            s1 = s1.wrapping_add((w2 >> 32) as u32).wrapping_add(s2);
            s2 = s2.wrapping_add((w2 & 0xffff_ffff) as u32).wrapping_add(s1);
            s1 = s1.wrapping_add((w3 >> 32) as u32).wrapping_add(s2);
            s2 = s2.wrapping_add((w3 & 0xffff_ffff) as u32).wrapping_add(s1);
            i += 32;
        }
        while i < n8 {
            let w = load_u64_le(data, i).swap_bytes();
            s1 = s1.wrapping_add((w >> 32) as u32).wrapping_add(s2);
            s2 = s2.wrapping_add((w & 0xffff_ffff) as u32).wrapping_add(s1);
            i += 8;
        }
    }
    (s1, s2)
}

/// Parses and checksum-validates the 32-byte WAL header.
pub fn parse_wal_header(wal: &[u8]) -> Result<WalHeader, Error> {
    if (wal.len() as u64) < WAL_HEADER_LEN {
        return Err(Error::Truncated);
    }
    let magic: u32 = be32(wal, 0)?;
    if magic != WAL_MAGIC_NATIVE && magic != WAL_MAGIC_BIG {
        return Err(Error::InvalidHeader);
    }
    let version: u32 = be32(wal, 4)?;
    if version != WAL_VERSION {
        return Err(Error::Unsupported);
    }
    let raw_ps = be32(wal, 8)? as u64;
    if !page_size_valid(raw_ps) {
        return Err(Error::InvalidHeader);
    }
    let big_endian = magic == WAL_MAGIC_BIG;
    let (c1, c2) = wal_cksum(&wal[..24], 0, 0, big_endian);
    if c1 != be32(wal, 24)? || c2 != be32(wal, 28)? {
        return Err(Error::Corrupt);
    }
    Ok(WalHeader {
        page_size: raw_ps,
        checkpoint_seq: be32(wal, 12)?,
        salt1: be32(wal, 16)?,
        salt2: be32(wal, 20)?,
        cksum1: c1,
        cksum2: c2,
        big_endian,
    })
}

#[inline]
pub fn check_frame(r: &mut Rolling, frame: &[u8]) -> Result<Option<FrameHeader>, Error> {
    check_frame_inner(r, frame)
}

pub fn check_frame_inner(r: &mut Rolling, frame: &[u8]) -> Result<Option<FrameHeader>, Error> {
    let stride = wal_stride(r.header)?;
    if frame.len() as u64 != stride {
        return Ok(None);
    }
    let pgno: u32 = be32(frame, 0)?;
    let pages: u32 = be32(frame, 4)?;
    let size = r.header.page_size;
    if pgno == 0
        || pgno > FRAME_LIMIT
        || pgno as u64 == (lock_page(Geometry { size, usable: size }))
    {
        return Ok(None);
    }
    if be32(frame, 8)? != r.header.salt1 || be32(frame, 12)? != r.header.salt2 {
        return Ok(None);
    }
    let (a, b) = wal_cksum(&frame[..8], r.sum.a, r.sum.b, r.header.big_endian);
    let (c, d) = wal_cksum(
        &frame[WAL_FRAME_HEADER_LEN as usize..stride as usize],
        a,
        b,
        r.header.big_endian,
    );
    if c != be32(frame, 16)? || d != be32(frame, 20)? {
        return Ok(None);
    }
    if pages > FRAME_LIMIT {
        return Err(Error::Corrupt);
    }
    if r.checked >= FRAME_LIMIT {
        return Err(Error::ResourceLimit);
    }
    r.checked += 1;
    let sum = Pair { a: c, b: d };
    r.sum = sum;
    if pages != 0 {
        r.committed = Frontier {
            frames: r.checked,
            pages,
            sum,
        };
    }
    Ok(Some(FrameHeader {
        page: PageId { raw: pgno },
        pages,
        sum,
    }))
}

pub fn wal_start(h: WalHeader) -> Rolling {
    let sum = Pair {
        a: h.cksum1,
        b: h.cksum2,
    };
    Rolling {
        header: h,
        checked: 0,
        sum,
        committed: Frontier {
            frames: 0,
            pages: 0,
            sum,
        },
    }
}

#[inline]
pub fn build_index(
    wal: &[u8],
    db_page_size: u64,
    frames: &mut SecureMap<u32, u64>,
    info: &mut WalInfo,
) -> Result<bool, Error> {
    build_index_inner(wal, db_page_size, frames, info)
}

pub fn build_index_inner(
    wal: &[u8],
    db_page_size: u64,
    frames: &mut SecureMap<u32, u64>,
    info: &mut WalInfo,
) -> Result<bool, Error> {
    let h = parse_wal_header(wal)?;
    if h.page_size != db_page_size {
        return Err(Error::Corrupt);
    }
    let stride = wal_stride(h)?;
    frames.clear();
    let mut r = wal_start(h);
    let mut at = WAL_HEADER_LEN;
    while stride <= wal.len() as u64 - at {
        let Some(_) = check_frame(&mut r, &wal[at as usize..(at + stride) as usize])? else {
            break;
        };
        at += stride;
    }
    let through = r.committed;
    for k in 0..through.frames as u64 {
        let n = be32(wal, WAL_HEADER_LEN + k * stride)?;
        if n > through.pages {
            continue;
        }
        frames.insert(n, k + 1);
        if frames.len() > MAX_WAL_PAGES {
            return Err(Error::Unsupported);
        }
    }
    *info = WalInfo {
        page_size: db_page_size,
        frames: through.frames as u64,
        last_db_size: through.pages as u64,
        valid: through.frames != 0,
    };
    Ok(info.valid)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Projecting {
    Indexed,
    Replay,
    Deferred,
}

/// The single-pass page map (arena/wal-commits/projection.py): committed
/// frames go straight into the directory, and the open transaction's page
/// numbers wait in `pending` until its commit frame. That is the two-ordinal
/// rule with the uncommitted ordinal kept outside the map, so a valid but
/// uncommitted overwrite never hides the committed frame beneath it.
#[derive(Debug)]
pub struct Projection {
    pub dir: Directory,
    pub pending: Vec<u32>,
    pub mode: Projecting,
    // Largest committed page number seen, and largest key installed.
    pub observed: u32,
    pub top: u32,
}

pub fn projection() -> Projection {
    Projection {
        dir: empty_directory(DirectoryKind::Frames),
        pending: Vec::new(),
        mode: Projecting::Indexed,
        observed: 0,
        top: 0,
    }
}

/// Feed one checked frame. A commit frame installs its whole transaction;
/// read-only pressure discards the accelerator, never a proven page.
pub fn project_frame(
    p: &mut Pager,
    b: &mut Projection,
    f: FrameHeader,
    frame: u32,
) -> Result<(), Error> {
    if matches!(b.mode, Projecting::Deferred) {
        return Ok(());
    }
    b.pending.push(f.page.raw);
    if f.pages == 0 {
        if b.pending.len() as u64 > PENDING_LIMIT {
            b.pending.clear();
            if matches!(b.mode, Projecting::Indexed) {
                drop_dir(&mut p.work, &mut b.dir)?;
            }
            b.mode = Projecting::Deferred;
        }
        return Ok(());
    }
    let first = frame - b.pending.len() as u64 as u32;
    for i in 0..b.pending.len() as u64 {
        let n = b.pending[i as usize];
        if n > b.observed {
            b.observed = n;
        }
        if matches!(b.mode, Projecting::Replay) {
            continue;
        }
        let id = PageId { raw: n };
        if read_map_full(&p.work, b.dir) && lookup_entry(&mut p.work, b.dir, id)?.is_none() {
            drop_dir(&mut p.work, &mut b.dir)?;
            b.mode = Projecting::Replay;
            continue;
        }
        set_entry(
            &mut p.work,
            &mut b.dir,
            id,
            Some(Entry::Frame(WalFrame {
                raw: first + i as u32 + 1,
            })),
        )?;
        if n > b.top {
            b.top = n;
        }
    }
    b.pending.clear();
    Ok(())
}

/// Publish the map for the proven frontier: keys above the final size drop
/// out, a full read-only map becomes an exact replay count, and an oversized
/// open transaction falls back to the bounded second pass.
pub fn finish_projection(
    p: &mut Pager,
    h: WalHeader,
    through: Frontier,
    b: &mut Projection,
) -> Result<PageLookup, Error> {
    b.pending.clear();
    match b.mode {
        Projecting::Deferred => return wal_directory(p, h, through),
        Projecting::Replay => {
            let hi = b.observed.min(through.pages) as u64;
            return Ok(PageLookup::Replay(replay_count(
                p,
                h,
                through.frames,
                1,
                hi + 1,
            )?));
        }
        Projecting::Indexed => {}
    }
    if b.top > through.pages {
        if b.dir.count > p.work.limits.flat_keys as u64 {
            drop_dir(&mut p.work, &mut b.dir)?;
            return wal_directory(p, h, through);
        }
        let mut doomed: Vec<u32> = Vec::new();
        let mut scan = scan_dir(b.dir);
        loop {
            let Some(hit) = next_entry(&mut p.work, b.dir, &mut scan)? else {
                break;
            };
            if hit.0.raw > through.pages {
                doomed.push(hit.0.raw);
            }
        }
        for i in 0..doomed.len() as u64 {
            set_entry(
                &mut p.work,
                &mut b.dir,
                PageId {
                    raw: doomed[i as usize],
                },
                None,
            )?;
        }
    }
    Ok(PageLookup::Indexed(b.dir))
}

/// The bounded fallback for an uncommitted tail past PENDING_LIMIT: a second
/// pass over headers through the proven frontier.
pub fn wal_directory(p: &mut Pager, h: WalHeader, through: Frontier) -> Result<PageLookup, Error> {
    let Some(wal) = p.files.wal else {
        return Err(Error::Io);
    };
    let stride = wal_stride(h)?;
    let per_batch = wal_batch(h)?;
    let mut d = empty_directory(DirectoryKind::Frames);
    let mut replay = false;
    let mut observed: u32 = 0;
    let mut base = 0u64;
    while base < through.frames as u64 {
        let count = (through.frames as u64 - base).min(per_batch);
        read_slot(
            wal,
            WAL_HEADER_LEN + base * stride,
            count * stride,
            &mut p.io.batch,
        )?;
        for k in 0..count {
            let n = be32(&p.io.batch, k * stride)?;
            if n > through.pages {
                continue;
            }
            if n > observed {
                observed = n;
            }
            if replay {
                continue;
            }
            let id = PageId { raw: n };
            if read_map_full(&p.work, d) && lookup_entry(&mut p.work, d, id)?.is_none() {
                drop_dir(&mut p.work, &mut d)?;
                replay = true;
                continue;
            }
            let frame = WalFrame {
                raw: (base + k + 1) as u32,
            };
            set_entry(&mut p.work, &mut d, id, Some(Entry::Frame(frame)))?;
        }
        base += count;
    }
    if !replay {
        return Ok(PageLookup::Indexed(d));
    }
    Ok(PageLookup::Replay(replay_count(
        p,
        h,
        through.frames,
        1,
        observed as u64 + 1,
    )?))
}

pub fn read_map_full(w: &Workspace, d: Directory) -> bool {
    matches!(w.policy, ScratchPolicy::ReadOnly) && d.count >= w.limits.flat_keys as u64
}

/// Prove the committed prefix of the pinned log and install its newest frame per
/// page into the workspace source directory in the same pass. A live pin whose
/// index vouches for its frames reads no log frames at all. This runs during
/// Opening: no resolve, fetch, current_head or page_into, and nothing is
/// allocated to an untrusted count.
pub fn scan_wal(p: &mut Pager, length: u64, pin: Option<LivePin>) -> Result<WalState, Error> {
    let Some(wal) = p.files.wal else {
        return Err(Error::Io);
    };
    let g = p.pool.geometry;
    if length < WAL_HEADER_LEN {
        if pin.is_some() {
            return Err(Error::Busy);
        }
        return Ok(empty_log());
    }
    let parsed: Result<WalHeader, Error> = 'try_2: {
        match read_slot(wal, 0, WAL_HEADER_LEN, &mut p.io.batch) {
            Ok(v) => v,
            Err(e) => break 'try_2 Err(e),
        };
        Ok(match parse_wal_header(&p.io.batch) {
            Ok(v) => v,
            Err(e) => break 'try_2 Err(e),
        })
    };
    let h = match parsed {
        Ok(value) => value,
        Err(e) => {
            // SQLite walIndexRecover treats a torn, zeroed or concurrently truncated
            // unpinned header as an empty log; an unknown version still fails closed.
            if pin.is_none()
                && (matches!(e, Error::InvalidHeader)
                    || matches!(e, Error::Corrupt)
                    || matches!(e, Error::Truncated))
            {
                return Ok(empty_log());
            }
            return Err(e);
        }
    };
    if h.page_size != g.size {
        return Err(Error::Corrupt);
    }
    let stride = wal_stride(h)?;
    let per_batch = wal_batch(h)?;
    let mut limit = length;
    let mut backfill: u32 = 0;
    let mut mark: u32 = 0;
    let mut attempted: u32 = 0;
    if let Some(live) = pin {
        let pubd = live.published;
        if pubd.size != h.page_size || pubd.big != h.big_endian {
            return Err(Error::Busy);
        }
        if pubd.end == 0xffff_ffff || live.backfill > pubd.end {
            return Err(Error::Busy);
        }
        match live.slot {
            ReadSlot::Zero => {}
            ReadSlot::Positive(_, value) => {
                if value > pubd.end {
                    return Err(Error::Busy);
                }
                mark = value;
                attempted = live.attempted;
            }
        }
        backfill = live.backfill;
        let need = WAL_HEADER_LEN + pubd.end as u64 * stride;
        if length < need {
            return Err(Error::Busy);
        }
        limit = need;
        // Writers need the complete committed page map to append and
        // checkpoint, so only read-only snapshots use the shared index map.
        if matches!(p.lease.access, Access::Reader)
            && let Some(state) = shared_view(p, h, live)?
        {
            return Ok(state);
        }
    }
    let mut r = wal_start(h);
    let mut b = projection();
    let mut at = WAL_HEADER_LEN;
    let mut torn = false;
    while !torn && stride <= limit - at {
        let count = ((limit - at) / stride).min(per_batch);
        let span = count * stride;
        read_slot(wal, at, span, &mut p.io.batch)?;
        for k in 0..count {
            let off = k * stride;
            let Some(f) = check_frame(&mut r, &p.io.batch[off as usize..(off + stride) as usize])?
            else {
                torn = true;
                break;
            };
            if f.pages == 0
                && (r.checked == backfill || r.checked == mark || r.checked == attempted)
            {
                return Err(Error::Busy);
            }
            project_frame(p, &mut b, f, r.checked)?;
        }
        at += span;
    }
    if let Some(live) = pin {
        validate_pin(live, r)?;
    }
    let mut state = empty_log();
    if pin.is_some() {
        state.handoff = Handoff::Adopted;
    }
    state.generation = Some(Generation {
        id: tick(&mut p.clock)?,
        header: h,
    });
    state.committed = r.committed;
    if r.committed.frames != 0 {
        state.map = finish_projection(p, h, r.committed, &mut b)?;
    }
    Ok(state)
}

/// Every address of the committed logical extent that complete main pages cannot
/// cover needs its own committed frame, including a partial final page and
/// excluding the reserved lock page. A key count is not a derivation here.
pub fn check_extent(p: &mut Pager) -> Result<(), Error> {
    let Base::Wal(log) = p.snap.base else {
        return Ok(());
    };
    let frames = log.committed.frames;
    if frames == 0 {
        return Ok(());
    }
    let g = p.pool.geometry;
    let n = log.committed.pages as u64;
    if n == 0 || n > MAX_DB_PAGES {
        return Err(Error::Corrupt);
    }
    let complete = p.snap.main_bytes / g.size;
    if n <= complete {
        return Ok(());
    }
    let gap = lock_page(g);
    let first = complete + 1;
    let mut total = n - complete;
    if gap > complete && gap <= n {
        total -= 1;
    }
    if total > frames as u64 {
        return Err(Error::Truncated);
    }
    if let Some(s) = log.shared {
        for addr in first..(n + 1) {
            if addr == gap {
                continue;
            }
            if shared_frame(p, s, addr as u32)?.is_none() {
                return Err(Error::Truncated);
            }
        }
        return Ok(());
    }
    match log.map {
        PageLookup::Indexed(d) => {
            if d.count < total {
                return Err(Error::Truncated);
            }
            for addr in first..(n + 1) {
                if addr == gap {
                    continue;
                }
                match lookup_entry(&mut p.work, d, PageId { raw: addr as u32 })? {
                    Some(Entry::Frame(f)) => {
                        if f.raw == 0 || f.raw > frames {
                            return Err(Error::Corrupt);
                        }
                    }
                    Some(_) => return Err(Error::Corrupt),
                    None => return Err(Error::Truncated),
                }
            }
            Ok(())
        }
        PageLookup::Replay(_) => {
            let Some(gen_) = log.generation else {
                return Err(Error::Corrupt);
            };
            let found = replay_count(p, gen_.header, frames, first, n + 1)?;
            if found != total {
                return Err(Error::Truncated);
            };
            Ok(())
        }
    }
}

/// The newest committed frame for one page of the installed projection. A zero-frame
/// log never probes its directory, and keys above the committed size stay dropped.
pub fn committed_frame(p: &mut Pager, page: PageId) -> Result<Option<WalFrame>, Error> {
    let Base::Wal(log) = p.snap.base else {
        return Ok(None);
    };
    if log.committed.frames == 0 {
        return Ok(None);
    }
    let pages = log.committed.pages;
    if pages == 0 || pages > FRAME_LIMIT {
        return Err(Error::Corrupt);
    }
    if page.raw == 0 || page.raw > pages || page.raw as u64 == lock_page(p.pool.geometry) {
        return Ok(None);
    }
    if let Some(s) = log.shared {
        let found = shared_frame(p, s, page.raw)?;
        if let Some(f) = found
            && f.raw > log.committed.frames
        {
            return Err(Error::Corrupt);
        }
        return Ok(found);
    }
    match log.map {
        PageLookup::Indexed(d) => match lookup_entry(&mut p.work, d, page)? {
            Some(Entry::Frame(f)) => {
                if f.raw == 0 || f.raw > log.committed.frames {
                    return Err(Error::Corrupt);
                }
                Ok(Some(f))
            }
            Some(_) => Err(Error::Corrupt),
            None => Ok(None),
        },
        PageLookup::Replay(_) => {
            let Some(gen_) = log.generation else {
                return Err(Error::Corrupt);
            };
            replay_frame(p, page, gen_.header, log.committed.frames)
        }
    }
}
