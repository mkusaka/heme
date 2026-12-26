use crate::*;

pub const FTS_TOMB_MINSLOT: u64 = 32;

pub const FTS_TOMB_MAX_PAGES: u64 = 16_384;

#[inline]
pub fn fts_tomb_rowid(segid: u64, ipg: u64) -> i64 {
    (((segid + 65_536) << 37u64) | ipg) as i64
}

/// Decode `(sz_key, n_slot)` from a tombstone hash page, failing closed on invalid headers.
/// Deliberately stricter than SQLite's `TOMBSTONE_KEYSIZE`/`TOMBSTONE_NSLOT` macros (which map
/// non-4 key bytes to 8 and cap synthetic `nn <= 16` pages to 1 slot); writers always emit at
/// least `FTS_TOMB_MINSLOT` (32) slots, so all valid SQLite pages (`>= 136` bytes) match verbatim.
pub fn fts_tomb_page_shape(page: &[u8]) -> Result<(u64, u64), Error> {
    if page.len() < 8 {
        return Err(Error::Corrupt);
    }
    let sz_key: u64 = match page[0] {
        4 => 4,
        8 => 8,
        _ => return Err(Error::Corrupt),
    };
    let body = page.len() as u64 - 8;
    if body == 0 || body % sz_key != 0 {
        return Err(Error::Corrupt);
    }
    Ok((sz_key, body / sz_key))
}

pub fn fts_tomb_page_has(page: &[u8], n_pg: u64, key: u64) -> Result<bool, Error> {
    let (sz_key, n_slot) = fts_tomb_page_shape(page)?;
    if key == 0 {
        return Ok(page[1] != 0);
    }
    let mut slot = (key / n_pg) % n_slot;
    let mut step: u64 = 0;
    while step < n_slot {
        let off = 8 + slot * sz_key;
        let got: u64 = if sz_key == 4 {
            be32(page, off)? as u64
        } else {
            be64(page, off)?
        };
        if got == 0 {
            return Ok(false);
        }
        if got == key {
            return Ok(true);
        }
        slot = (slot + 1) % n_slot;
        step += 1;
    }
    Err(Error::Corrupt)
}

/// Cached lazy-loaded tombstone hash pages for a single FTS5 segment.
#[derive(Debug)]
pub struct FtsTombCache {
    pub segid: u64,
    pub n_pg: u64,
    pub pages: Vec<Option<Vec<u8>>>,
    pub retained: u64,
}

pub fn fts_tomb_cache_new(seg: FtsSeg) -> FtsTombCache {
    FtsTombCache {
        segid: seg.segid,
        n_pg: seg.n_pg_tombstone,
        pages: Vec::new(),
        retained: 0,
    }
}

pub fn fts_tomb_is_deleted(
    p: &mut Pager,
    sh: &FtsShadows,
    tc: &mut FtsTombCache,
    rowid: i64,
    retained: &mut u64,
    d: &mut Decode,
) -> Result<bool, Error> {
    if tc.n_pg == 0 {
        return Ok(false);
    }
    if tc.n_pg > FTS_TOMB_MAX_PAGES {
        return Err(Error::ResourceLimit);
    }
    if tc.pages.is_empty() {
        let slots_bytes = tc.n_pg * 32;
        charge(retained, slots_bytes)?;
        if *retained > MAX_RETAINED {
            return Err(Error::ResourceLimit);
        }
        tc.retained += slots_bytes;
        tc.pages = vec![None; tc.n_pg as usize];
    }
    let key = rowid as u64;
    let ipg = key % tc.n_pg;
    if tc.pages[ipg as usize].is_none() {
        let Some(raw) = fts_get_blob(p, &sh.data, fts_tomb_rowid(tc.segid, ipg), d)? else {
            return Err(Error::Corrupt);
        };
        let _ = fts_tomb_page_shape(&raw)?;
        let raw_len = raw.len() as u64;
        charge(retained, raw_len)?;
        if *retained > MAX_RETAINED {
            return Err(Error::ResourceLimit);
        }
        tc.retained += raw_len;
        tc.pages[ipg as usize] = Some(raw);
    }
    let Some(page) = &tc.pages[ipg as usize] else {
        return Ok(false);
    };
    fts_tomb_page_has(page, tc.n_pg, key)
}

pub fn fts_tomb_cache_release(tc: &mut FtsTombCache, retained: &mut u64) {
    tc.pages = Vec::new();
    if *retained >= tc.retained {
        *retained -= tc.retained;
    } else {
        *retained = 0;
    }
    tc.retained = 0;
}

/// Insert `key` into a single tombstone page. Returns:
/// - `0`: inserted (or already present)
/// - `1`: page at/above 50% load and `!force`
/// - `2`: 4-byte page cannot store `key > 0xFFFF_FFFF`
pub fn fts_tomb_add_to_page(
    page: &mut Vec<u8>,
    force: bool,
    n_pg: u64,
    key: u64,
) -> Result<u8, Error> {
    let (sz_key, n_slot) = fts_tomb_page_shape(page)?;
    if sz_key == 4 && key > 0xffff_ffff {
        return Ok(2);
    }
    if key == 0 {
        page[1] = 1;
        return Ok(0);
    }
    let n_elem = be32(page, 4)? as u64;
    let slot = (key / n_pg) % n_slot;
    // Avoid duplicating an existing entry if replayed.
    let mut probe = slot;
    let mut seen: u64 = 0;
    while seen < n_slot {
        let off = 8 + probe * sz_key;
        let got: u64 = if sz_key == 4 {
            be32(page, off)? as u64
        } else {
            be64(page, off)?
        };
        if got == 0 {
            break;
        }
        if got == key {
            return Ok(0);
        }
        probe = (probe + 1) % n_slot;
        seen += 1;
    }
    if seen >= n_slot {
        return Err(Error::Corrupt);
    }
    if !force && n_elem >= n_slot / 2 {
        return Ok(1);
    }
    let next_elem = if n_elem < u32::MAX as u64 {
        (n_elem + 1) as u32
    } else {
        u32::MAX
    };
    store_u32_be(page, 4, next_elem);
    let off = 8 + probe * sz_key;
    if sz_key == 4 {
        store_u32_be(page, off, key as u32);
    } else {
        store_u64_be(page, off, key);
    }
    Ok(0)
}

pub fn fts_tomb_rehash(
    p: &mut Pager,
    sh: &FtsShadows,
    seg: FtsSeg,
    cached_pg: &Option<Vec<u8>>,
    cached_idx: u64,
    sz_key: u64,
    out: &mut Vec<Vec<u8>>,
    d: &mut Decode,
) -> Result<bool, Error> {
    let n_out = out.len() as u64;
    let mut oi: u64 = 0;
    while oi < n_out {
        out[oi as usize][0] = sz_key as u8;
        store_u32_be(&mut out[oi as usize], 4, 0);
        oi += 1;
    }
    let mut ii: u64 = 0;
    while ii < seg.n_pg_tombstone {
        let cur = if let Some(cp) = cached_pg
            && ii == cached_idx
        {
            cp.clone()
        } else {
            let Some(raw) = fts_get_blob(p, &sh.data, fts_tomb_rowid(seg.segid, ii), d)? else {
                return Err(Error::Corrupt);
            };
            raw
        };
        let (in_sz, in_slots) = fts_tomb_page_shape(&cur)?;
        if in_sz > sz_key {
            return Err(Error::Corrupt);
        }
        let mut si: u64 = 0;
        while si < in_slots {
            let off = 8 + si * in_sz;
            let val: u64 = if in_sz == 4 {
                be32(&cur, off)? as u64
            } else {
                be64(&cur, off)?
            };
            if val != 0 {
                let dst = val % n_out;
                let rc = fts_tomb_add_to_page(&mut out[dst as usize], false, n_out, val)?;
                if rc == 2 {
                    return Err(Error::Corrupt);
                }
                if rc != 0 {
                    return Ok(false);
                }
            }
            si += 1;
        }
        if ii == 0 && cur[1] != 0 {
            out[0][1] = cur[1];
        }
        ii += 1;
    }
    Ok(true)
}

/// Add a tombstone for `rowid` to segment `seg`, growing/rehashing its hash pages
/// using SQLite's exact sizing schedule. Returns `true` if `seg.n_pg_tombstone` changed.
pub fn fts_tomb_add(
    p: &mut Pager,
    sh: &FtsShadows,
    seg: &mut FtsSeg,
    pgsz: u64,
    rowid: i64,
    tmp: &mut TreeWork,
) -> Result<bool, Error> {
    let key = rowid as u64;
    let mut cached_pg: Option<Vec<u8>> = None;
    let mut cached_idx = u64::MAX;
    if seg.n_pg_tombstone > 0 {
        let ipg = key % seg.n_pg_tombstone;
        let Some(mut pg) =
            fts_get_blob(p, &sh.data, fts_tomb_rowid(seg.segid, ipg), &mut tmp.decode)?
        else {
            return Err(Error::Corrupt);
        };
        if fts_tomb_add_to_page(&mut pg, false, seg.n_pg_tombstone, key)? == 0 {
            fts_put_blob(p, &sh.data, fts_tomb_rowid(seg.segid, ipg), &pg, tmp)?;
            return Ok(false);
        }
        cached_idx = ipg;
        cached_pg = Some(pg);
    }
    let mut sz_key: u64 = match &cached_pg {
        Some(pg) => fts_tomb_page_shape(pg)?.0,
        None => 4,
    };
    if key > 0xffff_ffff {
        sz_key = 8;
    }
    let usable = if pgsz > 8 { (pgsz - 8) / sz_key } else { 0 };
    let slots_per_page = if usable > FTS_TOMB_MINSLOT {
        usable
    } else {
        FTS_TOMB_MINSLOT
    };
    let mut n_out: u64 = 0;
    let mut n_slot: u64 = 0;
    if seg.n_pg_tombstone == 0 {
        n_out = 1;
        n_slot = FTS_TOMB_MINSLOT;
    } else if seg.n_pg_tombstone == 1 {
        let Some(pg0) = &cached_pg else {
            return Err(Error::Corrupt);
        };
        let n_elem = be32(pg0, 4)? as u64;
        if n_elem <= slots_per_page / 4 {
            n_out = 1;
            let grown = n_elem * 4;
            n_slot = if grown > FTS_TOMB_MINSLOT {
                grown
            } else {
                FTS_TOMB_MINSLOT
            };
        }
    }
    if n_out == 0 {
        n_out = seg.n_pg_tombstone * 2 + 1;
        n_slot = slots_per_page;
    }
    loop {
        if n_out > FTS_TOMB_MAX_PAGES {
            return Err(Error::ResourceLimit);
        }
        let sz_page = 8 + n_slot * sz_key;
        if sz_page > MAX_RETAINED / n_out {
            return Err(Error::ResourceLimit);
        }
        let mut pages = Vec::with_capacity(n_out as usize);
        let mut i: u64 = 0;
        while i < n_out {
            pages.push(vec![0; sz_page as usize]);
            i += 1;
        }
        if fts_tomb_rehash(
            p,
            sh,
            *seg,
            &cached_pg,
            cached_idx,
            sz_key,
            &mut pages,
            &mut tmp.decode,
        )? {
            let dst = key % n_out;
            if fts_tomb_add_to_page(&mut pages[dst as usize], true, n_out, key)? != 0 {
                return Err(Error::Corrupt);
            }
            let mut wi: u64 = 0;
            while wi < n_out {
                fts_put_blob(
                    p,
                    &sh.data,
                    fts_tomb_rowid(seg.segid, wi),
                    &pages[wi as usize],
                    tmp,
                )?;
                wi += 1;
            }
            let changed = seg.n_pg_tombstone != n_out;
            seg.n_pg_tombstone = n_out;
            return Ok(changed);
        }
        n_slot = slots_per_page;
        n_out = n_out * 2 + 1;
    }
}
