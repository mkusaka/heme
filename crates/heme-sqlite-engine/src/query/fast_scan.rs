pub mod agg;
pub use agg::*;

use crate::*;

// Fast reads over borrowed local records: bound multi-column point projections
// and aggregate scans. Both specialize only how rows are reached and decoded.
// Values, aggregate states, group identities, finishing, ordering and delivery
// stay with the general executor, so a row the specialization cannot read
// exactly hands the whole statement back before any output.
// ---- point projections ---------------------------------------------------------
/// A bound `SELECT a, b, ... FROM t WHERE rowid = ?` of one to eight bare
/// columns. Column slots are valid only under the statement's schema stamp.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointKey {
    Rowid,
    ClusterTextBin(bool),
}

#[derive(Debug)]
pub struct FastPoint {
    pub slot: u32,
    pub root: u32,
    pub table: u64,
    pub budget: u64,
    pub count: u64,
    pub need: u64,
    pub fields: [PointField; 8],
    pub key: PointKey,
}

pub fn point_projection(
    q: &Query,
    narrow: Option<ExprId>,
    src: &ScanSpec,
    schema: &Schema,
) -> Option<FastPoint> {
    if q.cols.len() < 2 || q.cols.len() > 8 || q.operands.len() != 1 {
        return None;
    }
    if q.filter.is_some()
        || q.offset != 0
        || matches!(q.limit, Some(0))
        || !q.value_rows.is_empty()
        || src.root == 0
    {
        return None;
    }
    let Some(table) = src.table else {
        return None;
    };
    let Some(e) = narrow else {
        return None;
    };
    let Ok(t) = cursor_table(schema, src, &[]) else {
        return None;
    };
    if !matches!(rowid_operand(q, t, e), Some(0)) {
        return None;
    }
    let mut fields = [PointField::Rowid; 8];
    let mut need = 0u64;
    for k in 0..q.cols.len() as u64 {
        let Some((col, affinity)) = local_expr(q, t, q.cols[k as usize].expr) else {
            return None;
        };
        if let LocalCol::Field(slot) = col {
            fields[k as usize] = PointField::Stored { slot, affinity };
        }
        need = need.max(col.need());
    }
    let budget = MAX_BUFFERED_RECORD - (q.lits.len() as u64).min(MAX_BUFFERED_RECORD);
    Some(FastPoint {
        slot: q.operands[0].slot.raw,
        root: src.root,
        table,
        budget,
        count: q.cols.len() as u64,
        need,
        fields,
        key: PointKey::Rowid,
    })
}

pub const RANGE_ROWID: u8 = 255;

#[derive(Clone, Copy, Debug)]
pub struct RangeField {
    pub slot: u8,
    pub affinity: Affinity,
}

/// A prepared bare-column table scan whose residual filter is empty and offset
/// is zero. `count == 0` means inactive. Stored directly inside [[SelectPlan]]
/// so callers borrow it without copying an `Option` payload per row.
#[derive(Clone, Copy, Debug)]
pub struct FastRange {
    pub table: u64,
    pub root: u32,
    pub count: u64,
    pub need: u64,
    pub fields: [RangeField; 32],
}

pub fn range_projection(q: &Query, src: &ScanSpec, schema: &Schema) -> FastRange {
    if q.cols.is_empty() || q.cols.len() as u64 > LOCAL_FIELDS {
        return FastRange {
            table: 0,
            root: 0,
            count: 0,
            need: 0,
            fields: [RangeField {
                slot: RANGE_ROWID,
                affinity: Affinity::Integer,
            }; 32],
        };
    }
    if q.filter.is_some() || q.offset != 0 || !q.value_rows.is_empty() || src.root == 0 {
        return FastRange {
            table: 0,
            root: 0,
            count: 0,
            need: 0,
            fields: [RangeField {
                slot: RANGE_ROWID,
                affinity: Affinity::Integer,
            }; 32],
        };
    }
    if q.distinct || q.has_agg || !q.order.is_empty() || q.sources.len() != 1 {
        return FastRange {
            table: 0,
            root: 0,
            count: 0,
            need: 0,
            fields: [RangeField {
                slot: RANGE_ROWID,
                affinity: Affinity::Integer,
            }; 32],
        };
    }
    let Some(base_need) = fast_scan_need(q) else {
        return FastRange {
            table: 0,
            root: 0,
            count: 0,
            need: 0,
            fields: [RangeField {
                slot: RANGE_ROWID,
                affinity: Affinity::Integer,
            }; 32],
        };
    };
    if q.sources[0].on.is_some() || matches!(q.sources[0].hint, IndexHint::Force(_)) {
        return FastRange {
            table: 0,
            root: 0,
            count: 0,
            need: 0,
            fields: [RangeField {
                slot: RANGE_ROWID,
                affinity: Affinity::Integer,
            }; 32],
        };
    }
    let Some(table) = src.table else {
        return FastRange {
            table: 0,
            root: 0,
            count: 0,
            need: 0,
            fields: [RangeField {
                slot: RANGE_ROWID,
                affinity: Affinity::Integer,
            }; 32],
        };
    };
    let Ok(t) = cursor_table(schema, src, &[]) else {
        return FastRange {
            table: 0,
            root: 0,
            count: 0,
            need: 0,
            fields: [RangeField {
                slot: RANGE_ROWID,
                affinity: Affinity::Integer,
            }; 32],
        };
    };
    if t.without_rowid || has_clock_defaults(q, t) {
        return FastRange {
            table: 0,
            root: 0,
            count: 0,
            need: 0,
            fields: [RangeField {
                slot: RANGE_ROWID,
                affinity: Affinity::Integer,
            }; 32],
        };
    }
    let mut fields = [RangeField {
        slot: RANGE_ROWID,
        affinity: Affinity::Integer,
    }; 32];
    let mut need = base_need;
    for k in 0..q.cols.len() as u64 {
        let Some((col, affinity)) = local_expr(q, t, q.cols[k as usize].expr) else {
            return FastRange {
                table: 0,
                root: 0,
                count: 0,
                need: 0,
                fields: [RangeField {
                    slot: RANGE_ROWID,
                    affinity: Affinity::Integer,
                }; 32],
            };
        };
        if let LocalCol::Field(slot) = col {
            fields[k as usize] = RangeField {
                slot: slot as u8,
                affinity,
            };
        }
        need = need.max(col.need());
    }
    FastRange {
        table,
        root: src.root,
        count: q.cols.len() as u64,
        need,
        fields,
    }
}

pub fn push_local_other(
    f: &LocalFields,
    payload: &[u8],
    rowid: i64,
    col: LocalCol,
    affinity: Affinity,
    cap: u64,
    data: &mut u64,
    bytes: &mut u64,
    cells: &mut Vec<OwnedVal>,
) -> Result<(), Error> {
    f.own(payload, rowid, col, affinity, cap, data, bytes, cells)
}

#[inline]
pub fn push_local_stored(
    f: &LocalFields,
    payload: &[u8],
    rowid: i64,
    slot: u64,
    affinity: Affinity,
    cap: u64,
    data: &mut u64,
    bytes: &mut u64,
    cells: &mut Vec<OwnedVal>,
) -> Result<(), Error> {
    let col = LocalCol::Field(slot);
    match f.num(payload, rowid, col) {
        LocalNum::Int(i) => {
            charge(bytes, 32)?;
            cells.push(if matches!(affinity, Affinity::Real) {
                OwnedVal::Real(i as f64)
            } else {
                OwnedVal::Int(i)
            });
            Ok(())
        }
        LocalNum::Null => {
            charge(bytes, 32)?;
            cells.push(OwnedVal::Null);
            Ok(())
        }
        LocalNum::Other => {
            push_local_other(f, payload, rowid, col, affinity, cap, data, bytes, cells)
        }
    }
}

/// Length in bytes of a 1-byte SQLite serial type (`s < 0x80`, `s != 10`, `s != 11`).
#[inline(always)]
pub fn fast_serial_len(s: u8) -> u64 {
    serial_width_1b(s)
}

/// Sign-extended big-endian SQLite integer (`t` in `1..=6, 8, 9`) when 8 bytes
/// remain at `at`. Callers check `at + 8 <= page.len()` up front.
#[inline(always)]
pub fn fast_page_int8(page: &[u8], at: u64, t: u8) -> i64 {
    if t >= 8 {
        return t.wrapping_sub(8) as i64;
    }
    // Byte lanes 1..=6 hold (8 - width) * 8: 56, 48, 40, 32, 16, 0.
    let sh = 0x0000_1020_2830_3800u64.wrapping_shr(((t as u64) << 3) as u32) & 0x3f;
    (load_u64_be(page, at) as i64).wrapping_shr(sh as i64 as u32)
}

/// Sign-extended big-endian SQLite integer (`t` in `1..=6, 8, 9`) from
/// `page[..u]` when `8 <= u <= page.len()` and `at + int_width(t) <= u`.
/// Uses `fast_page_int8` when 8 bytes remain at `at`, and a tail-aligned
/// 8-byte load ending at `u` otherwise (for exact-length payload slices and
/// rows near a page end). Non-integer serial types (`0`, `7`, or `> 9`)
/// return `0`.
#[inline(always)]
pub fn fast_page_int_short(page: &[u8], u: u64, at: u64, t: u8) -> i64 {
    if t >= 8 {
        return if t == 9 { 1 } else { 0 };
    }
    if t == 0 || t == 7 {
        return 0;
    }
    let base = u.wrapping_sub(8);
    if at <= base {
        return fast_page_int8(page, at, t);
    }
    let w = int_width(t);
    let raw = load_u64_le(page, base)
        .swap_bytes()
        .wrapping_shl((at.wrapping_sub(base) << 3) as u32);
    (raw as i64).wrapping_shr((8u64.wrapping_sub(w) << 3) as i64 as u32)
}

/// Fast common-case equality for `VersionKey` (no jump table, no out-of-line
/// derived `Eq`). Rare `Virtual`/`Hot` variants fall back to `pull_range_plan`.
#[inline]
pub fn version_key_eq_fast(a: VersionKey, b: VersionKey) -> bool {
    if let VersionKey::Main(x) = a {
        return matches!(b, VersionKey::Main(y) if x == y);
    }
    if let VersionKey::Wal(x, fx) = a {
        return matches!(b, VersionKey::Wal(y, fy) if x == y && fx == fy);
    }
    if let VersionKey::Private(x) = a {
        return matches!(b, VersionKey::Private(y) if x == y);
    }
    false
}

/// Exact subset of `require_current` without copying `Frame`/`Ticket`.
#[inline]
pub fn ticket_current_fast(pool: &BufferPool, t: Ticket) -> bool {
    let slot = t.slot.raw as u64;
    if slot >= pool.frames.len() as u64 {
        return false;
    }
    let Some(f) = pool.frames[slot as usize] else {
        return false;
    };
    f.incarnation == t.incarnation
        && f.content == t.content
        && f.tag.page == t.tag.page
        && version_key_eq_fast(f.tag.version, t.tag.version)
}

pub const RANGE_BUF_CAP: u64 = 128;

pub const HDR_CACHE_SHIFT: u64 = 61;

/// Masked `1..=8`-byte record header in little-endian order, or `0` when the
/// leading header-length byte is outside `1..=8`. Byte 0 holds `hdr_len >= 1`,
/// so `0` is never a valid key and distinct short headers yield distinct keys.
#[inline(always)]
pub fn hdr_cache_key(raw: u64) -> u64 {
    let hlen = raw & 0xff;
    if hlen == 0 || hlen > 8 {
        return 0;
    }
    raw & u64::MAX.wrapping_shr((8u64.wrapping_sub(hlen) << 3) as u32)
}

#[inline(always)]
pub fn hdr_cache_slot(key: u64) -> u64 {
    key.wrapping_mul(SHORT_CACHE_MUL)
        .wrapping_shr(HDR_CACHE_SHIFT as u32)
}

/// Validate remaining 1-byte and canonical 2-byte serial types in a short
/// header and confirm their widths end at `total`. Caller guarantees
/// `body + hdr_len <= body + total <= u <= page.len()`, `at <= hdr_len`, and `boff <= total`.
#[inline(always)]
pub fn hdr_tail_matches(
    page: &[u8],
    body: u64,
    total: u64,
    hdr_len: u64,
    at: u64,
    boff: u64,
) -> bool {
    let mut tail_at = at;
    let mut tail_off = boff;
    while tail_at < hdr_len {
        let s = page[body.wrapping_add(tail_at) as usize];
        let fw = if s < 0x80 {
            if s == 10 || s == 11 {
                return false;
            }
            tail_at = tail_at.wrapping_add(1);
            fast_serial_len(s)
        } else {
            // Canonical 2-byte varints encode serial types >= 128 (BLOB/TEXT of
            // >= 58 bytes); reject overlong 0x80, truncated, and 3+ byte varints.
            if s == 0x80 || tail_at.wrapping_add(1) >= hdr_len {
                return false;
            }
            let lo = page[body.wrapping_add(tail_at).wrapping_add(1) as usize];
            if lo >= 0x80 {
                return false;
            }
            let st = (((s & 0x7f) as u64) << 7) | lo as u64;
            tail_at = tail_at.wrapping_add(2);
            st.wrapping_sub(12) >> 1
        };
        if fw > total.wrapping_sub(tail_off) {
            return false;
        }
        tail_off = tail_off.wrapping_add(fw);
    }
    tail_off == total
}

/// 8-slot direct-mapped cache of proven short (`hdr_len <= 8`, `total < 128`)
/// record header shapes for `decode_local_int2`. `keys[i]` holds the masked
/// little-endian header bytes (`0` = empty); `meta[i]` packs `tot` (0..7),
/// `off0` (8..15), `st0` (16..23), `off1` (24..31), `st1` (32..39), and
/// `need_end` (40..47, `max(8, total, end0, end1)`).
#[derive(Debug)]
pub struct Int2HdrCache {
    pub keys: [u64; 8],
    pub meta: [u64; 8],
}

/// Decode one `< 128`-byte 2-column non-NULL integer record at
/// `page[body..body+total]` (`u <= page.len()`), leaving `v0`/`v1` untouched
/// on `false`. The caller guarantees `need <= 8` and keeps `s0`, `s1`, `need`
/// constant across one `hc`; a cached slot's `need_end = max(8, total, end0, end1)`
/// proves the 8-byte header load and both wide `fast_page_int8` loads stay
/// within `page[..u]` on cache hits, while shorter tails use
/// `fast_page_int_short`.
#[inline(always)]
pub fn decode_local_int2(
    page: &[u8],
    u: u64,
    body: u64,
    total: u64,
    rowid: i64,
    s0: u8,
    s1: u8,
    need: u64,
    hc: &mut Int2HdrCache,
    v0: &mut i64,
    v1: &mut i64,
) -> bool {
    if total == 0
        || total >= 128
        || body >= u
        || total > u.wrapping_sub(body)
        || u > page.len() as u64
    {
        return false;
    }
    let rem = u.wrapping_sub(body);
    if rem >= 8 {
        let key = hdr_cache_key(load_u64_le(page, body));
        if key != 0 {
            let idx = hdr_cache_slot(key);
            if hc.keys[idx as usize] == key {
                let m = hc.meta[idx as usize];
                if total == (m & 0xff) {
                    let off0 = (m >> 8) & 0xff;
                    let st0 = ((m >> 16) & 0xff) as u8;
                    let off1 = (m >> 24) & 0xff;
                    let st1 = ((m >> 32) & 0xff) as u8;
                    let need_end = m >> 40;
                    if rem >= need_end {
                        *v0 = if s0 == RANGE_ROWID {
                            rowid
                        } else {
                            fast_page_int8(page, body.wrapping_add(off0), st0)
                        };
                        *v1 = if s1 == RANGE_ROWID {
                            rowid
                        } else {
                            fast_page_int8(page, body.wrapping_add(off1), st1)
                        };
                    } else {
                        *v0 = if s0 == RANGE_ROWID {
                            rowid
                        } else {
                            fast_page_int_short(page, u, body.wrapping_add(off0), st0)
                        };
                        *v1 = if s1 == RANGE_ROWID {
                            rowid
                        } else {
                            fast_page_int_short(page, u, body.wrapping_add(off1), st1)
                        };
                    }
                    return true;
                }
            }
        }
    }
    decode_local_int2_miss(page, u, body, total, rowid, s0, s1, need, hc, v0, v1)
}

#[cold]
pub fn decode_local_int2_miss(
    page: &[u8],
    u: u64,
    body: u64,
    total: u64,
    rowid: i64,
    s0: u8,
    s1: u8,
    need: u64,
    hc: &mut Int2HdrCache,
    v0: &mut i64,
    v1: &mut i64,
) -> bool {
    let mut hdr = PackedHdr8 {
        hdr_len: 0,
        types: 0,
        offs: 0,
        at: 0,
        boff: 0,
        fcount: 0,
    };
    if !fast_pack_hdr8(page, body, total, need, &mut hdr) {
        return false;
    }
    let mut r0 = rowid;
    let mut st0 = 0u8;
    let mut off0 = 0u64;
    let mut end0 = 0u64;
    if s0 != RANGE_ROWID {
        let si = s0 as u64;
        if si >= hdr.fcount {
            return false;
        }
        let sh = (si & 7) << 3;
        st0 = (hdr.types.wrapping_shr(sh as u32) & 0xff) as u8;
        if st0 == 0 || st0 == 7 || st0 > 9 {
            return false;
        }
        off0 = hdr.offs.wrapping_shr(sh as u32) & 0xff;
        end0 = if st0 < 8 { off0.wrapping_add(8) } else { 0 };
        r0 = drain_read_int(page, u, body, total, off0, st0);
    }
    let mut r1 = rowid;
    let mut st1 = 0u8;
    let mut off1 = 0u64;
    let mut end1 = 0u64;
    if s1 != RANGE_ROWID {
        let si = s1 as u64;
        if si >= hdr.fcount {
            return false;
        }
        let sh = (si & 7) << 3;
        st1 = (hdr.types.wrapping_shr(sh as u32) & 0xff) as u8;
        if st1 == 0 || st1 == 7 || st1 > 9 {
            return false;
        }
        off1 = hdr.offs.wrapping_shr(sh as u32) & 0xff;
        end1 = if st1 < 8 { off1.wrapping_add(8) } else { 0 };
        r1 = drain_read_int(page, u, body, total, off1, st1);
    }
    if hdr.hdr_len <= 8
        && u.wrapping_sub(body) >= 8
        && hdr_tail_matches(page, body, total, hdr.hdr_len, hdr.at, hdr.boff)
    {
        let key = hdr_cache_key(load_u64_le(page, body));
        let idx = hdr_cache_slot(key);
        let need_end = total.max(end0.max(end1)).max(8);
        hc.keys[idx as usize] = key;
        hc.meta[idx as usize] = total
            | (off0 << 8)
            | ((st0 as u64) << 16)
            | (off1 << 24)
            | ((st1 as u64) << 32)
            | (need_end << 40);
    }
    *v0 = r0;
    *v1 = r1;
    true
}

/// Pre-decode up to `limit` (`<= RANGE_BUF_CAP`) strictly interior 2-column
/// non-NULL integer rows from one proven leaf page into `vals` (pairs of
/// `v0, v1`) and `rowids`. Stops immediately before any row that does not
/// fit the fast 1..3-byte rowid / `< 128`-byte payload / non-NULL integer
/// layout so the caller serves that row on the normal path.
pub fn fill_range_buf2_slices(
    page: &[u8],
    first: u64,
    start: u64,
    limit: u64,
    s0: u8,
    s1: u8,
    need: u64,
    out_vals: &mut [i64],
    out_ids: &mut [i64],
) -> u32 {
    let u = page.len() as u64;
    if limit > out_ids.len() as u64 || (limit << 1) > out_vals.len() as u64 {
        return 0;
    }
    if first.wrapping_add(start.wrapping_add(limit) << 1) > u {
        return 0;
    }
    let mut hc = Int2HdrCache {
        keys: [0; 8],
        meta: [0; 8],
    };
    let mut out = 0u64;
    let mut ptr = first.wrapping_add(start << 1);
    while out < limit {
        let off = ((page[ptr as usize] as u64) << 8) | page[ptr.wrapping_add(1) as usize] as u64;
        if off.wrapping_add(4) > u {
            break;
        }
        let tb = page[off as usize];
        if tb == 0 || tb >= 0x80 {
            break;
        }
        let total = tb as u64;
        let b0 = page[off.wrapping_add(1) as usize];
        let raw_id: u64;
        let body: u64;
        if b0 < 0x80 {
            raw_id = b0 as u64;
            body = off.wrapping_add(2);
        } else {
            let b1 = page[off.wrapping_add(2) as usize];
            let v1 = (((b0 & 0x7f) as u64) << 7) | (b1 & 0x7f) as u64;
            if b1 < 0x80 {
                raw_id = v1;
                body = off.wrapping_add(3);
            } else {
                let b2 = page[off.wrapping_add(3) as usize];
                if b2 >= 0x80 {
                    break;
                }
                raw_id = (v1 << 7) | b2 as u64;
                body = off.wrapping_add(4);
            }
        }
        let rowid = raw_id as i64;
        let mut v0 = 0i64;
        let mut v1 = 0i64;
        if !decode_local_int2(
            page, u, body, total, rowid, s0, s1, need, &mut hc, &mut v0, &mut v1,
        ) {
            break;
        }
        let base = out << 1;
        out_vals[base as usize] = v0;
        out_vals[base.wrapping_add(1) as usize] = v1;
        out_ids[out as usize] = rowid;
        out = out.wrapping_add(1);
        ptr = ptr.wrapping_add(2);
    }
    out as u32
}

pub fn fill_range_buf2(
    page: &[u8],
    first: u64,
    start: u64,
    limit: u64,
    s0: u8,
    s1: u8,
    need: u64,
    vals: &mut Vec<i64>,
    rowids: &mut Vec<i64>,
) -> u32 {
    if (vals.len() as u64) < RANGE_BUF_CAP.wrapping_mul(2) {
        *vals = vec![0; RANGE_BUF_CAP.wrapping_mul(2) as usize];
    }
    if (rowids.len() as u64) < RANGE_BUF_CAP {
        *rowids = vec![0; RANGE_BUF_CAP as usize];
    }
    fill_range_buf2_slices(page, first, start, limit, s0, s1, need, vals, rowids)
}

/// Decode one interior resident proven pooled `FastRange` row whose payload is
/// under 128 bytes, rowid fits in 1..3 varint bytes, and projected columns are
/// integer or NULL (`count <= 8`, `need <= 8`). Because `total < 128`, all 8
/// serial types and all 8 body offsets pack into one `u64` each. Boundary rows
/// (`remaining == 1`, `at + 1 == end`, or integer reads within 8 bytes of the
/// page end) return `false` untouched so `pull_range_plan` handles them, keeping
/// leaf-clear stores and cold fallbacks off the per-row path.
#[inline]
pub fn resume_range_cursor(
    p: &Pager,
    cat_epoch: Epoch,
    fast: FastRange,
    c: &mut ReadCursor,
    cells: &mut Vec<OwnedVal>,
    rb_len: &mut u32,
    rb_vals: &mut Vec<i64>,
    rb_rowids: &mut Vec<i64>,
) -> bool {
    if !matches!(c.resume, ScanResume::Ordered) || c.remaining <= 1 {
        return false;
    }
    if !matches!(c.schema_epoch, Some(se) if se == cat_epoch) {
        return false;
    }
    if !matches!(c.mutation, Some(mu) if mu == p.mutation) {
        return false;
    }
    let Some(cur) = c.leaf else {
        return false;
    };
    if !cur.proven || c.at >= cur.end || cur.end.wrapping_sub(c.at) <= 1 {
        return false;
    }
    let LeafBytes::Pooled(tk) = cur.src else {
        return false;
    };
    if !ticket_current_fast(&p.pool, tk) {
        return false;
    }
    let u = c.usable;
    if u < MIN_USABLE_SIZE || u > p.pool.geometry.size || u > 65_536 {
        return false;
    }
    let page = &slot_bytes(&p.pool, tk.slot)[..u as usize];
    if c.at > 32_768 || cur.layout.first > u {
        return false;
    }
    let ptr = cur.layout.first.wrapping_add(c.at << 1);
    if ptr >= u.wrapping_sub(1) {
        return false;
    }
    let off = ((page[ptr as usize] as u64) << 8) | page[ptr.wrapping_add(1) as usize] as u64;
    if off >= u {
        return false;
    }
    let tb = page[off as usize];
    if tb == 0 || tb >= 0x80 {
        return false;
    }
    let total = tb as u64;
    let key_at = off.wrapping_add(1);
    if key_at >= u {
        return false;
    }
    let b0 = page[key_at as usize];
    let raw_id: u64;
    let body: u64;
    if b0 < 0x80 {
        raw_id = b0 as u64;
        body = key_at.wrapping_add(1);
    } else {
        if key_at.wrapping_add(1) >= u {
            return false;
        }
        let b1 = page[key_at.wrapping_add(1) as usize];
        let v1 = (((b0 & 0x7f) as u64) << 7) | (b1 & 0x7f) as u64;
        if b1 < 0x80 {
            raw_id = v1;
            body = key_at.wrapping_add(2);
        } else {
            if key_at.wrapping_add(2) >= u {
                return false;
            }
            let b2 = page[key_at.wrapping_add(2) as usize];
            if b2 >= 0x80 {
                return false;
            }
            raw_id = (v1 << 7) | b2 as u64;
            body = key_at.wrapping_add(3);
        }
    }
    if body >= u || total > u.wrapping_sub(body) {
        return false;
    }
    let rowid = raw_id as i64;
    let count = fast.count;
    if count > 8 || fast.need > 8 {
        return false;
    }
    let hdr_b = page[body as usize];
    if hdr_b == 0 || hdr_b >= 0x80 {
        return false;
    }
    let hdr_len = hdr_b as u64;
    if hdr_len > total {
        return false;
    }
    let mut types = 0u64;
    let mut offs = 0u64;
    let mut at = 1u64;
    let mut boff = hdr_len;
    let mut fcount = 0u64;
    while at < hdr_len && fcount < fast.need {
        let s = page[body.wrapping_add(at) as usize];
        if s >= 0x80 || s == 10 || s == 11 {
            return false;
        }
        let w = fast_serial_len(s);
        if w > total.wrapping_sub(boff) {
            return false;
        }
        let sh = fcount << 3;
        offs |= boff.wrapping_shl(sh as u32);
        types |= (s as u64).wrapping_shl(sh as u32);
        boff = boff.wrapping_add(w);
        at = at.wrapping_add(1);
        fcount = fcount.wrapping_add(1);
    }
    if at == hdr_len && boff != total {
        return false;
    }
    if count == 2 {
        let f0 = fast.fields[0];
        let f1 = fast.fields[1];
        let mut v0 = rowid;
        let mut n0 = false;
        if f0.slot != RANGE_ROWID {
            let si = f0.slot as u64;
            if si >= fcount {
                n0 = true;
            } else {
                let sh = (si & 7) << 3;
                let st = (types.wrapping_shr(sh as u32) & 0xff) as u8;
                if st == 0 {
                    n0 = true;
                } else {
                    if st > 9 || st == 7 || matches!(f0.affinity, Affinity::Real) {
                        return false;
                    }
                    let pos = body.wrapping_add(offs.wrapping_shr(sh as u32) & 0xff);
                    if st < 8 && pos.wrapping_add(8) > u {
                        return false;
                    }
                    v0 = fast_page_int8(page, pos, st);
                }
            }
        }
        let mut v1 = rowid;
        let mut n1 = false;
        if f1.slot != RANGE_ROWID {
            let si = f1.slot as u64;
            if si >= fcount {
                n1 = true;
            } else {
                let sh = (si & 7) << 3;
                let st = (types.wrapping_shr(sh as u32) & 0xff) as u8;
                if st == 0 {
                    n1 = true;
                } else {
                    if st > 9 || st == 7 || matches!(f1.affinity, Affinity::Real) {
                        return false;
                    }
                    let pos = body.wrapping_add(offs.wrapping_shr(sh as u32) & 0xff);
                    if st < 8 && pos.wrapping_add(8) > u {
                        return false;
                    }
                    v1 = fast_page_int8(page, pos, st);
                }
            }
        }
        let next_at = c.at.wrapping_add(1);
        let next_rem = c.remaining.wrapping_sub(1);
        c.at = next_at;
        c.walk.last = Some(rowid);
        c.remaining = next_rem;
        if n0 {
            clear_owned_val(&mut cells[0]);
        } else {
            set_owned_int(&mut cells[0], v0);
        }
        if n1 {
            clear_owned_val(&mut cells[1]);
        } else {
            set_owned_int(&mut cells[1], v1);
        }
        if !n0
            && !n1
            && !matches!(f0.affinity, Affinity::Real)
            && !matches!(f1.affinity, Affinity::Real)
            && next_rem > 1
            && cur.end > next_at.wrapping_add(1)
            && cur.end <= 32_768
        {
            let limit = RANGE_BUF_CAP.min(
                next_rem
                    .wrapping_sub(1)
                    .min(cur.end.wrapping_sub(next_at).wrapping_sub(1)),
            );
            *rb_len = fill_range_buf2(
                page,
                cur.layout.first,
                next_at,
                limit,
                f0.slot,
                f1.slot,
                fast.need,
                rb_vals,
                rb_rowids,
            );
        }
        return true;
    }
    resume_range_many(page, u, body, rowid, fast, fcount, types, offs, c, cells)
}

pub fn resume_range_many(
    page: &[u8],
    u: u64,
    body: u64,
    rowid: i64,
    fast: FastRange,
    fcount: u64,
    types: u64,
    offs: u64,
    c: &mut ReadCursor,
    cells: &mut Vec<OwnedVal>,
) -> bool {
    let count = fast.count;
    for k in 0..count {
        let rf = fast.fields[k as usize];
        if rf.slot != RANGE_ROWID {
            let si = rf.slot as u64;
            if si < fcount {
                let sh = (si & 7) << 3;
                let st = (types.wrapping_shr(sh as u32) & 0xff) as u8;
                if st != 0 {
                    if st > 9 || st == 7 || matches!(rf.affinity, Affinity::Real) {
                        return false;
                    }
                    if st < 8
                        && body
                            .wrapping_add(offs.wrapping_shr(sh as u32) & 0xff)
                            .wrapping_add(8)
                            > u
                    {
                        return false;
                    }
                }
            }
        }
    }
    c.at = c.at.wrapping_add(1);
    c.walk.last = Some(rowid);
    c.remaining = c.remaining.wrapping_sub(1);
    for k in 0..count {
        let rf = fast.fields[k as usize];
        let out = if rf.slot == RANGE_ROWID {
            OwnedVal::Int(rowid)
        } else {
            let si = rf.slot as u64;
            if si >= fcount {
                OwnedVal::Null
            } else {
                let sh = (si & 7) << 3;
                let st = (types.wrapping_shr(sh as u32) & 0xff) as u8;
                if st == 0 {
                    OwnedVal::Null
                } else {
                    OwnedVal::Int(fast_page_int8(
                        page,
                        body.wrapping_add(offs.wrapping_shr(sh as u32) & 0xff),
                        st,
                    ))
                }
            }
        };
        cells[k as usize] = out;
    }
    true
}

/// Project bare local columns for a [[FastRange]], charged as `freeze_cells` charges them.
#[inline]
pub fn emit_range_fields(
    fast: FastRange,
    payload: &[u8],
    rowid: i64,
    cap: u64,
    f: &mut LocalFields,
    cells: &mut Vec<OwnedVal>,
) -> Result<(), Error> {
    if fast.count > LOCAL_FIELDS {
        return Err(Error::Corrupt);
    }
    if fast.need == 0 {
        for _ in 0..fast.count {
            cells.push(OwnedVal::Int(rowid));
        }
        return Ok(());
    }
    f.read(payload, fast.need)?;
    let mut bytes = 0u64;
    let mut data = 0u64;
    for k in 0..fast.count {
        let rf = fast.fields[k as usize];
        if rf.slot == RANGE_ROWID {
            if data == 0 {
                bytes += 32;
            } else {
                charge(&mut bytes, 32)?;
            }
            cells.push(OwnedVal::Int(rowid));
        } else {
            push_local_stored(
                f,
                payload,
                rowid,
                rf.slot as u64,
                rf.affinity,
                cap,
                &mut data,
                &mut bytes,
                cells,
            )?;
        }
    }
    Ok(())
}

/// The projected cells of one local record, charged as `freeze_cells` charges them.
/// Fast path for `point_cells` when `plan.need <= 8` and the record uses a
/// 1-byte header with 1-byte non-REAL serial types, avoiding zero-initializing
/// the 648-byte `LocalFields` struct. Returns `false` with `cells` untouched on
/// any other record shape or error so `point_cells` runs the general path.
pub fn point_cells_fast(
    plan: &FastPoint,
    payload: &[u8],
    rowid: i64,
    cells: &mut Vec<OwnedVal>,
) -> Result<bool, Error> {
    if plan.count > 8 || plan.need > 8 {
        return Ok(false);
    }
    if plan.need == 0 {
        let mut bytes = 0u64;
        for k in 0..plan.count {
            match plan.fields[k as usize] {
                PointField::Rowid => {
                    charge(&mut bytes, 32)?;
                    cells.push(OwnedVal::Int(rowid));
                }
                PointField::Stored {
                    slot: _,
                    affinity: _,
                } => {
                    charge(&mut bytes, 32)?;
                    cells.push(OwnedVal::Null);
                }
            }
        }
        return Ok(true);
    }
    let plen = payload.len() as u64;
    if plen == 0 || plen > MAX_PAGE_SIZE {
        return Ok(false);
    }
    let hb = payload[0];
    if hb < 2 || hb >= 0x80 {
        return Ok(false);
    }
    let hlen = hb as u64;
    if hlen > plen {
        return Ok(false);
    }
    let mut types = 0u64;
    let mut offs = [0u32; 8];
    let mut at = 1u64;
    let mut boff = hlen;
    let mut fcount = 0u64;
    while at < hlen && fcount < plan.need {
        let s = payload[at as usize];
        if s >= 0x80 || s == 7 || s == 10 || s == 11 {
            return Ok(false);
        }
        let w = fast_serial_len(s);
        if w > plen.wrapping_sub(boff) {
            return Ok(false);
        }
        types |= (s as u64).wrapping_shl((fcount << 3u64) as u32);
        offs[fcount as usize] = boff as u32;
        boff = boff.wrapping_add(w);
        at = at.wrapping_add(1);
        fcount = fcount.wrapping_add(1);
    }
    if at == hlen && boff != plen {
        return Ok(false);
    }
    let mut bytes = 0u64;
    let mut data = 0u64;
    for k in 0..plan.count {
        match plan.fields[k as usize] {
            PointField::Rowid => {
                charge(&mut bytes, 32)?;
                cells.push(OwnedVal::Int(rowid));
            }
            PointField::Stored { slot, affinity } => {
                if slot >= fcount {
                    charge(&mut bytes, 32)?;
                    cells.push(OwnedVal::Null);
                } else {
                    let st = (types.wrapping_shr((slot << 3u64) as u32) & 0xff) as u8;
                    let off = offs[slot as usize] as u64;
                    if st == 0 {
                        charge(&mut bytes, 32)?;
                        cells.push(OwnedVal::Null);
                    } else if st >= 12 {
                        let w = st.wrapping_sub(12) as u64 >> 1u64;
                        if w > MAX_BUFFERED_RECORD.wrapping_sub(data) {
                            return Err(Error::ResourceLimit);
                        }
                        data = data.wrapping_add(w);
                        charge(&mut bytes, 32u64.wrapping_add(w))?;
                        let raw = own_bytes(&payload[off as usize..off.wrapping_add(w) as usize]);
                        cells.push(if (st & 1) == 1 {
                            OwnedVal::Text(raw)
                        } else {
                            OwnedVal::Blob(raw)
                        });
                    } else {
                        let v = local_page_int(payload, off, st);
                        charge(&mut bytes, 32)?;
                        cells.push(if matches!(affinity, Affinity::Real) {
                            OwnedVal::Real(v as f64)
                        } else {
                            OwnedVal::Int(v)
                        });
                    }
                }
            }
        }
    }
    Ok(true)
}

pub fn point_cells(
    plan: &FastPoint,
    payload: &[u8],
    rowid: i64,
    cells: &mut Vec<OwnedVal>,
) -> Result<(), Error> {
    if point_cells_fast(plan, payload, rowid, cells)? {
        return Ok(());
    }
    let mut f = LocalFields {
        count: 0,
        types: [0; 32],
        offs: [0; 32],
        hdr_keys: [0; 8],
        hdr_offs: [0; 8],
    };
    if plan.need > 0 {
        f.read(payload, plan.need)?;
    }
    let mut bytes = 0u64;
    let mut data = 0u64;
    for k in 0..plan.count {
        match plan.fields[k as usize] {
            PointField::Rowid => {
                charge(&mut bytes, 32)?;
                cells.push(OwnedVal::Int(rowid));
            }
            PointField::Stored { slot, affinity } => push_local_stored(
                &f,
                payload,
                rowid,
                slot,
                affinity,
                MAX_BUFFERED_RECORD,
                &mut data,
                &mut bytes,
                cells,
            )?,
        }
    }
    Ok(())
}

/// Serve a bound point projection from its landing leaf. `.None` hands a
/// record that spills past the leaf to the full cursor.
pub fn start_point(
    s: &mut Session,
    plan: &FastPoint,
    values: &[OwnedVal],
    cells: &mut Vec<OwnedVal>,
    phase: &mut StatementPhase,
) -> Result<Option<StepResult>, Error> {
    stamp_sql_clock(&mut s.pager);
    let Some(cat) = &s.catalog else {
        return Err(Error::Corrupt);
    };
    if !s.reading.is_empty() || plan.slot as u64 >= values.len() as u64 {
        return Err(Error::Corrupt);
    }
    if !point_root_current(&s.pager, &cat.schema, plan.root, plan.table) {
        return Err(Error::Corrupt);
    }
    if binding_bytes(&values[plan.slot as usize]) > plan.budget {
        return Err(Error::ResourceLimit);
    }
    plan_rules(s, plan.root)?;
    match plan.key {
        PointKey::Rowid => {
            let key = rowid_seek(&values[plan.slot as usize]);
            let Some(k) = key else {
                *phase = StatementPhase::SingleRow;
                return Ok(Some(StepResult::Done));
            };
            match seek_local_rowid(&mut s.pager, plan.root, k)? {
                LocalRow::Missing => {
                    *phase = StatementPhase::SingleRow;
                    Ok(Some(StepResult::Done))
                }
                LocalRow::Overflow(_) => Ok(None),
                LocalRow::Local(payload) => {
                    point_cells(plan, payload, k, cells)?;
                    Ok(Some(StepResult::Row))
                }
            }
        }
        PointKey::ClusterTextBin(desc) => match &values[plan.slot as usize] {
            OwnedVal::Null => {
                *phase = StatementPhase::SingleRow;
                Ok(Some(StepResult::Done))
            }
            OwnedVal::Text(b) => {
                let mark = seek_mark(&s.pager);
                match seek_local_index_text(&mut s.pager, plan.root, b, desc)? {
                    Some(LocalRow::Missing) => {
                        *phase = StatementPhase::SingleRow;
                        Ok(Some(StepResult::Done))
                    }
                    Some(LocalRow::Local(payload)) => {
                        point_cells(plan, payload, 0, cells)?;
                        Ok(Some(StepResult::Row))
                    }
                    _ => {
                        seek_undo(&mut s.pager, mark);
                        Ok(None)
                    }
                }
            }
            _ => Ok(None),
        },
    }
}

// ---- resident range sums -------------------------------------------------------
pub const RS_FLAG_COUNT: u8 = 1;

pub const RS_FLAG_LO_PARAM: u8 = 2;

pub const RS_FLAG_HI_PARAM: u8 = 4;

pub const RS_FLAG_LO_SET: u8 = 8;

pub const RS_FLAG_HI_SET: u8 = 16;

/// A bound ungrouped SELECT SUM(col) or SELECT COUNT(*) over one plain
/// main-schema rowid table, with no filter or exact rowid bounds. root == 0
/// means inactive.
#[derive(Clone, Copy, Debug)]
pub struct FastRangeSum {
    pub table: u64,
    pub lo_lit: i64,
    pub hi_lit: i64,
    pub root: u32,
    pub lo_slot: u32,
    pub hi_slot: u32,
    pub slot: u8,
    pub need: u8,
    pub flags: u8,
}

pub fn rs_set_lo(q: &Query, e: ExprId, rs: &mut FastRangeSum) -> bool {
    if (rs.flags & RS_FLAG_LO_SET) != 0 || !exact_edge(q, e) {
        return false;
    }
    match q.exprs[e.raw as usize].kind {
        ExprKind::Extension(site) => {
            if site as u64 >= q.operands.len() as u64 {
                return false;
            }
            rs.lo_slot = q.operands[site as usize].slot.raw;
            rs.flags = rs.flags | RS_FLAG_LO_PARAM | RS_FLAG_LO_SET;
            true
        }
        ExprKind::Lit(Val::Int(v)) => {
            rs.lo_lit = v;
            rs.flags |= RS_FLAG_LO_SET;
            true
        }
        _ => false,
    }
}

pub fn rs_set_hi(q: &Query, e: ExprId, rs: &mut FastRangeSum) -> bool {
    if (rs.flags & RS_FLAG_HI_SET) != 0 || !exact_edge(q, e) {
        return false;
    }
    match q.exprs[e.raw as usize].kind {
        ExprKind::Extension(site) => {
            if site as u64 >= q.operands.len() as u64 {
                return false;
            }
            rs.hi_slot = q.operands[site as usize].slot.raw;
            rs.flags = rs.flags | RS_FLAG_HI_PARAM | RS_FLAG_HI_SET;
            true
        }
        ExprKind::Lit(Val::Int(v)) => {
            rs.hi_lit = v;
            rs.flags |= RS_FLAG_HI_SET;
            true
        }
        _ => false,
    }
}

pub fn rs_extract_filter(q: &Query, t: TableRef<'_>, e: ExprId, rs: &mut FastRangeSum) -> bool {
    match q.exprs[e.raw as usize].kind {
        ExprKind::And(a, b) => {
            if !rs_extract_filter(q, t, a, rs) {
                return false;
            }
            rs_extract_filter(q, t, b, rs)
        }
        ExprKind::Between(b) => {
            if b.negated || !is_rowid_expr(q, t, b.operand) {
                return false;
            }
            if !rs_set_lo(q, b.lo, rs) {
                return false;
            }
            rs_set_hi(q, b.hi, rs)
        }
        ExprKind::Bin(_) => {
            let Some((op, site)) = rowid_cmp_operand(q, t, e) else {
                return false;
            };
            if op == CMP_GE {
                if (rs.flags & RS_FLAG_LO_SET) != 0 || site as u64 >= q.operands.len() as u64 {
                    return false;
                }
                rs.lo_slot = q.operands[site as usize].slot.raw;
                rs.flags = rs.flags | RS_FLAG_LO_PARAM | RS_FLAG_LO_SET;
                return true;
            }
            if op == CMP_LE {
                if (rs.flags & RS_FLAG_HI_SET) != 0 || site as u64 >= q.operands.len() as u64 {
                    return false;
                }
                rs.hi_slot = q.operands[site as usize].slot.raw;
                rs.flags = rs.flags | RS_FLAG_HI_PARAM | RS_FLAG_HI_SET;
                return true;
            }
            false
        }
        ExprKind::CmpCol(x) => {
            if !is_rowid_col(t, x.col) || !matches!(x.aff, Affinity::Integer) {
                return false;
            }
            let Val::Int(v) = x.lit else {
                return false;
            };
            if x.op == CMP_GE {
                if (rs.flags & RS_FLAG_LO_SET) != 0 {
                    return false;
                }
                rs.lo_lit = v;
                rs.flags |= RS_FLAG_LO_SET;
                return true;
            }
            if x.op == CMP_LE {
                if (rs.flags & RS_FLAG_HI_SET) != 0 {
                    return false;
                }
                rs.hi_lit = v;
                rs.flags |= RS_FLAG_HI_SET;
                return true;
            }
            false
        }
        _ => false,
    }
}

pub fn range_sum_projection(q: &Query, schema: &Schema) -> FastRangeSum {
    if !q.has_agg || q.defer_key_err || q.defer_filter.is_some() || q.distinct || has_win_syntax(q)
    {
        return FastRangeSum {
            table: 0,
            lo_lit: i64::MIN,
            hi_lit: i64::MAX,
            root: 0,
            lo_slot: 0,
            hi_slot: 0,
            slot: RANGE_ROWID,
            need: 0,
            flags: 0,
        };
    }
    if q.cols.len() != 1
        || q.agg_args.len() != 1
        || q.sources.len() != 1
        || !q.group_by.is_empty()
        || !q.group_ord.is_empty()
        || q.having.is_some()
        || !q.order.is_empty()
        || q.limit.is_some()
        || q.offset != 0
        || q.bad_limit.is_some()
        || q.bad_limit_zero
    {
        return FastRangeSum {
            table: 0,
            lo_lit: i64::MIN,
            hi_lit: i64::MAX,
            root: 0,
            lo_slot: 0,
            hi_slot: 0,
            slot: RANGE_ROWID,
            need: 0,
            flags: 0,
        };
    }
    if !q.arms.is_empty()
        || !q.ctes.is_empty()
        || !q.subqueries.is_empty()
        || !q.sets.is_empty()
        || !q.value_rows.is_empty()
        || !q.bounds.is_empty()
        || q.outer.is_some()
        || q.uses_outer
        || q.has_ordered_agg
        || q.needs_sample
        || q.row_order.is_some()
        || q.skip_proj != 0
        || q.values_no_merge_from != u64::MAX
        || !q.windows.is_empty()
        || !q.window_defs.is_empty()
        || !q.win_parts.is_empty()
        || !q.win_orders.is_empty()
    {
        return FastRangeSum {
            table: 0,
            lo_lit: i64::MIN,
            hi_lit: i64::MAX,
            root: 0,
            lo_slot: 0,
            hi_slot: 0,
            slot: RANGE_ROWID,
            need: 0,
            flags: 0,
        };
    }
    let src = &q.sources[0];
    if !src.sql.is_empty()
        || src.on.is_some()
        || !src.using_cols.is_empty()
        || matches!(src.hint, IndexHint::Force(_))
        || src.base.is_some()
        || !src.uses.is_empty()
        || !src.values.is_empty()
        || !matches!(src.join, JoinKind::First)
        || src.after_with
        || !src.is_main_table
    {
        return FastRangeSum {
            table: 0,
            lo_lit: i64::MIN,
            hi_lit: i64::MAX,
            root: 0,
            lo_slot: 0,
            hi_slot: 0,
            slot: RANGE_ROWID,
            need: 0,
            flags: 0,
        };
    }
    let Some(tid) = schema.table_index(&src.name) else {
        return FastRangeSum {
            table: 0,
            lo_lit: i64::MIN,
            hi_lit: i64::MAX,
            root: 0,
            lo_slot: 0,
            hi_slot: 0,
            slot: RANGE_ROWID,
            need: 0,
            flags: 0,
        };
    };
    if tid >= schema.tables.len() as u64 {
        return FastRangeSum {
            table: 0,
            lo_lit: i64::MIN,
            hi_lit: i64::MAX,
            root: 0,
            lo_slot: 0,
            hi_slot: 0,
            slot: RANGE_ROWID,
            need: 0,
            flags: 0,
        };
    }
    let tbl = &schema.tables[tid as usize];
    if tbl.root < 2 || tbl.without_rowid {
        return FastRangeSum {
            table: 0,
            lo_lit: i64::MIN,
            hi_lit: i64::MAX,
            root: 0,
            lo_slot: 0,
            hi_slot: 0,
            slot: RANGE_ROWID,
            need: 0,
            flags: 0,
        };
    }
    let tref = TableRef {
        cols: &tbl.cols,
        root: tbl.root,
        without_rowid: tbl.without_rowid,
        rowid_alias: tbl.rowid_alias,
        generated: Some(&tbl.generated),
    };
    if has_clock_defaults(q, tref) {
        return FastRangeSum {
            table: 0,
            lo_lit: i64::MIN,
            hi_lit: i64::MAX,
            root: 0,
            lo_slot: 0,
            hi_slot: 0,
            slot: RANGE_ROWID,
            need: 0,
            flags: 0,
        };
    }
    let mut pe = q.cols[0].expr;
    if pe.raw as u64 >= q.exprs.len() as u64 {
        return FastRangeSum {
            table: 0,
            lo_lit: i64::MIN,
            hi_lit: i64::MAX,
            root: 0,
            lo_slot: 0,
            hi_slot: 0,
            slot: RANGE_ROWID,
            need: 0,
            flags: 0,
        };
    }
    let mut guard = 0u64;
    while guard < 8
        && (pe.raw as u64) < q.exprs.len() as u64
        && let ExprKind::Alias(inner) = q.exprs[pe.raw as usize].kind
    {
        pe = inner;
        guard += 1;
    }
    if pe.raw as u64 >= q.exprs.len() as u64 {
        return FastRangeSum {
            table: 0,
            lo_lit: i64::MIN,
            hi_lit: i64::MAX,
            root: 0,
            lo_slot: 0,
            hi_slot: 0,
            slot: RANGE_ROWID,
            need: 0,
            flags: 0,
        };
    }
    let ExprKind::Agg(ai) = q.exprs[pe.raw as usize].kind else {
        return FastRangeSum {
            table: 0,
            lo_lit: i64::MIN,
            hi_lit: i64::MAX,
            root: 0,
            lo_slot: 0,
            hi_slot: 0,
            slot: RANGE_ROWID,
            need: 0,
            flags: 0,
        };
    };
    if ai != 0 {
        return FastRangeSum {
            table: 0,
            lo_lit: i64::MIN,
            hi_lit: i64::MAX,
            root: 0,
            lo_slot: 0,
            hi_slot: 0,
            slot: RANGE_ROWID,
            need: 0,
            flags: 0,
        };
    }
    let aa = q.agg_args[0];
    if aa.distinct || aa.filter.is_some() || aa.separator.is_some() {
        return FastRangeSum {
            table: 0,
            lo_lit: i64::MIN,
            hi_lit: i64::MAX,
            root: 0,
            lo_slot: 0,
            hi_slot: 0,
            slot: RANGE_ROWID,
            need: 0,
            flags: 0,
        };
    }
    let mut flags = 0u8;
    let mut slot = RANGE_ROWID;
    let mut need = 0u8;
    if matches!(aa.func, Aggregate::Count) {
        if aa.arg.is_some() {
            return FastRangeSum {
                table: 0,
                lo_lit: i64::MIN,
                hi_lit: i64::MAX,
                root: 0,
                lo_slot: 0,
                hi_slot: 0,
                slot: RANGE_ROWID,
                need: 0,
                flags: 0,
            };
        }
        flags = RS_FLAG_COUNT;
    } else if matches!(aa.func, Aggregate::Sum) {
        let Some(ae) = aa.arg else {
            return FastRangeSum {
                table: 0,
                lo_lit: i64::MIN,
                hi_lit: i64::MAX,
                root: 0,
                lo_slot: 0,
                hi_slot: 0,
                slot: RANGE_ROWID,
                need: 0,
                flags: 0,
            };
        };
        let Some((col, aff)) = local_expr(q, tref, ae) else {
            return FastRangeSum {
                table: 0,
                lo_lit: i64::MIN,
                hi_lit: i64::MAX,
                root: 0,
                lo_slot: 0,
                hi_slot: 0,
                slot: RANGE_ROWID,
                need: 0,
                flags: 0,
            };
        };
        if matches!(aff, Affinity::Real) {
            return FastRangeSum {
                table: 0,
                lo_lit: i64::MIN,
                hi_lit: i64::MAX,
                root: 0,
                lo_slot: 0,
                hi_slot: 0,
                slot: RANGE_ROWID,
                need: 0,
                flags: 0,
            };
        }
        match col {
            LocalCol::Rowid => {
                slot = RANGE_ROWID;
                need = 0;
            }
            LocalCol::Field(si) => {
                if si >= 8 {
                    return FastRangeSum {
                        table: 0,
                        lo_lit: i64::MIN,
                        hi_lit: i64::MAX,
                        root: 0,
                        lo_slot: 0,
                        hi_slot: 0,
                        slot: RANGE_ROWID,
                        need: 0,
                        flags: 0,
                    };
                }
                for k in 0..tbl.cols.len() as u64 {
                    let c = &tbl.cols[k as usize];
                    if c.slot >= 0 && c.slot as u64 == si && c.generated {
                        return FastRangeSum {
                            table: 0,
                            lo_lit: i64::MIN,
                            hi_lit: i64::MAX,
                            root: 0,
                            lo_slot: 0,
                            hi_slot: 0,
                            slot: RANGE_ROWID,
                            need: 0,
                            flags: 0,
                        };
                    }
                }
                slot = si as u8;
                need = (si + 1) as u8;
            }
        }
    } else {
        return FastRangeSum {
            table: 0,
            lo_lit: i64::MIN,
            hi_lit: i64::MAX,
            root: 0,
            lo_slot: 0,
            hi_slot: 0,
            slot: RANGE_ROWID,
            need: 0,
            flags: 0,
        };
    }
    let mut rs = FastRangeSum {
        table: tid,
        root: tbl.root,
        slot,
        need,
        flags,
        lo_lit: i64::MIN,
        hi_lit: i64::MAX,
        lo_slot: 0,
        hi_slot: 0,
    };
    if let Some(fe) = q.filter {
        if !rs_extract_filter(q, tref, fe, &mut rs) {
            return FastRangeSum {
                table: 0,
                lo_lit: i64::MIN,
                hi_lit: i64::MAX,
                root: 0,
                lo_slot: 0,
                hi_slot: 0,
                slot: RANGE_ROWID,
                need: 0,
                flags: 0,
            };
        }
        if !matches!(src.hint, IndexHint::Table) {
            for ix in schema.indexes.iter() {
                if !name_eq(&ix.table, &src.name)
                    || !ix.predicate.is_empty()
                    || ix.root < 2
                    || ix.layout.arity == 0
                    || ix.layout.keys.is_empty()
                {
                    continue;
                }
                if is_rowid_col(tref, ix.layout.keys[0].column) {
                    return FastRangeSum {
                        table: 0,
                        lo_lit: i64::MIN,
                        hi_lit: i64::MAX,
                        root: 0,
                        lo_slot: 0,
                        hi_slot: 0,
                        slot: RANGE_ROWID,
                        need: 0,
                        flags: 0,
                    };
                }
            }
        }
    } else if flags == RS_FLAG_COUNT
        && !matches!(src.hint, IndexHint::Table)
        && pick_count_index(schema, q, tref) >= 2
    {
        return FastRangeSum {
            table: 0,
            lo_lit: i64::MIN,
            hi_lit: i64::MAX,
            root: 0,
            lo_slot: 0,
            hi_slot: 0,
            slot: RANGE_ROWID,
            need: 0,
            flags: 0,
        };
    }
    rs
}

/// 8-slot direct-mapped cache of proven short (`hdr_len <= 8`, `total < 128`)
/// record header shapes for `sum_leaf_int_range`. `keys[i]` holds the masked
/// little-endian header bytes (`0` = empty); `meta[i]` packs `tot` (0..7),
/// `off` (8..15), `st` (16..23, always in `1..=6, 8, 9`), and `need_end`
/// (24..31, `max(8, total, end)`). Callers must keep `slot` and `need`
/// (`<= 8`) constant across one cache.
#[derive(Debug)]
pub struct Int1HdrCache {
    pub keys: [u64; 8],
    pub meta: [u32; 8],
}

#[derive(Clone, Copy, Debug)]
pub struct PackedHdr8 {
    pub hdr_len: u64,
    pub types: u64,
    pub offs: u64,
    pub at: u64,
    pub boff: u64,
    pub fcount: u64,
}

/// Decode a short (`1..=127`-byte) table-leaf cell header at `page[off..u]`,
/// using `page_varint` for 4..9-byte rowids. Leaves `total`, `raw_id`, and
/// `body` untouched on `false`. Caller guarantees `u <= page.len`.
#[inline(always)]
pub fn fast_short_leaf_cell(
    page: &[u8],
    u: u64,
    off: u64,
    total: &mut u64,
    raw_id: &mut u64,
    body: &mut u64,
) -> bool {
    if off >= u || u.wrapping_sub(off) < 4 {
        return false;
    }
    let w = load_u32_be(page, off);
    let tb = w >> 24;
    if tb == 0 || tb >= 0x80 {
        return false;
    }
    let tot = tb as u64;
    let rv: u64;
    let b: u64;
    let b0 = (w >> 16) & 0xff;
    if b0 < 0x80 {
        rv = b0 as u64;
        b = off.wrapping_add(2);
    } else {
        let b1 = (w >> 8) & 0xff;
        let v1 = ((b0 & 0x7f) << 7) | (b1 & 0x7f);
        if b1 < 0x80 {
            rv = v1 as u64;
            b = off.wrapping_add(3);
        } else {
            let b2 = w & 0xff;
            if b2 < 0x80 {
                rv = ((v1 << 7) | b2) as u64;
                b = off.wrapping_add(4);
            } else {
                let (p_rv, next) = page_varint(page, off.wrapping_add(1));
                if next == 0 || next > u {
                    return false;
                }
                rv = p_rv;
                b = next;
            }
        }
    }
    if tot > u.wrapping_sub(b) {
        return false;
    }
    *total = tot;
    *raw_id = rv;
    *body = b;
    true
}

/// Pack up to `need` (`<= 8`) 1-byte serial types and body offsets of a
/// short (`1..=127`-byte) record header at `page[body..body+total]` into
/// `out`. Rejects zero/multi-byte header lengths, `hdr_len > total`,
/// multi-byte/reserved serial types (`>= 0x80`, `10`, `11`), overflowing
/// field widths, and mismatched exact totals when the full header is read.
#[inline(always)]
pub fn fast_pack_hdr8(page: &[u8], body: u64, total: u64, need: u64, out: &mut PackedHdr8) -> bool {
    let hdr_b = page[body as usize];
    if hdr_b == 0 || hdr_b >= 0x80 {
        return false;
    }
    let hdr_len = hdr_b as u64;
    if hdr_len > total {
        return false;
    }
    let mut types = 0u64;
    let mut offs = 0u64;
    let mut at = 1u64;
    let mut boff = hdr_len;
    let mut fcount = 0u64;
    while at < hdr_len && fcount < need {
        let s = page[body.wrapping_add(at) as usize];
        if s >= 0x80 || s == 10 || s == 11 {
            return false;
        }
        let fw = fast_serial_len(s);
        if fw > total.wrapping_sub(boff) {
            return false;
        }
        let sh = (fcount & 7) << 3;
        offs |= boff.wrapping_shl(sh as u32);
        types |= (s as u64).wrapping_shl(sh as u32);
        boff = boff.wrapping_add(fw);
        at = at.wrapping_add(1);
        fcount = fcount.wrapping_add(1);
    }
    if at == hdr_len && boff != total {
        return false;
    }
    *out = PackedHdr8 {
        hdr_len,
        types,
        offs,
        at,
        boff,
        fcount,
    };
    true
}

#[cold]
pub fn sum_leaf_int_miss(
    page: &[u8],
    u: u64,
    body: u64,
    total: u64,
    slot: u8,
    need: u64,
    hc: &mut Int1HdrCache,
    acc: &mut i64,
    seen: &mut u64,
) -> bool {
    let mut hdr = PackedHdr8 {
        hdr_len: 0,
        types: 0,
        offs: 0,
        at: 0,
        boff: 0,
        fcount: 0,
    };
    if !fast_pack_hdr8(page, body, total, need, &mut hdr) {
        return false;
    }
    let si = slot as u64;
    if si >= hdr.fcount {
        return false;
    }
    let sh = (si & 7) << 3;
    let st = (hdr.types.wrapping_shr(sh as u32) & 0xff) as u8;
    if st == 0 {
        return true;
    }
    if st == 7 || st > 9 {
        return false;
    }
    let foff = hdr.offs.wrapping_shr(sh as u32) & 0xff;
    let v = drain_read_int(page, u, body, total, foff, st);
    let next = (*acc).wrapping_add(v);
    if ((*acc ^ next) & (v ^ next)) < 0 {
        return false;
    }
    *acc = next;
    *seen = (*seen).wrapping_add(1);
    if hdr.hdr_len <= 8
        && u.wrapping_sub(body) >= 8
        && hdr_tail_matches(page, body, total, hdr.hdr_len, hdr.at, hdr.boff)
    {
        let key = hdr_cache_key(load_u64_le(page, body));
        let idx = hdr_cache_slot(key);
        let end_off = if st < 8 { foff.wrapping_add(8) } else { 0 };
        let need_end = total.max(end_off).max(8);
        hc.keys[idx as usize] = key;
        hc.meta[idx as usize] =
            (total | (foff << 8) | ((st as u64) << 16) | (need_end << 24)) as u32;
    }
    true
}

/// Sum non-NULL integer values (or rowids when `slot == RANGE_ROWID`) across
/// `start..end` of one table leaf page. Caller guarantees `need <= 8` and keeps
/// `slot` and `need` constant across one `hc`. Returns `false` on any shape it
/// cannot prove or on signed `i64` overflow.
#[inline]
pub fn sum_leaf_int_range(
    page: &[u8],
    u: u64,
    first: u64,
    content: u64,
    start: u64,
    end: u64,
    slot: u8,
    need: u64,
    hc: &mut Int1HdrCache,
    acc: &mut i64,
    seen: &mut u64,
) -> bool {
    if start > end || u > page.len() as u64 || first > u || content > u {
        return false;
    }
    if end > u.wrapping_sub(first) >> 1 {
        return false;
    }
    let mut ptr = first.wrapping_add(start << 1);
    for _ in start..end {
        let off = load_u16_be(page, ptr) as u64;
        if off < content {
            return false;
        }
        let mut total = 0u64;
        let mut raw_id = 0u64;
        let mut body = 0u64;
        if !fast_short_leaf_cell(page, u, off, &mut total, &mut raw_id, &mut body) {
            return false;
        }
        if slot == RANGE_ROWID {
            let v = raw_id as i64;
            let next = (*acc).wrapping_add(v);
            if ((*acc ^ next) & (v ^ next)) < 0 {
                return false;
            }
            *acc = next;
            *seen = (*seen).wrapping_add(1);
            ptr = ptr.wrapping_add(2);
            continue;
        }
        let rem = u.wrapping_sub(body);
        if rem >= 8 {
            let key = hdr_cache_key(load_u64_le(page, body));
            if key != 0 {
                let idx = hdr_cache_slot(key);
                if hc.keys[idx as usize] == key {
                    let m = hc.meta[idx as usize] as u64;
                    if total == (m & 0xff) {
                        let foff = (m >> 8) & 0xff;
                        let st = ((m >> 16) & 0xff) as u8;
                        let need_end = m >> 24;
                        let v = if rem >= need_end {
                            fast_page_int8(page, body.wrapping_add(foff), st)
                        } else {
                            fast_page_int_short(page, u, body.wrapping_add(foff), st)
                        };
                        let next = (*acc).wrapping_add(v);
                        if ((*acc ^ next) & (v ^ next)) < 0 {
                            return false;
                        }
                        *acc = next;
                        *seen = (*seen).wrapping_add(1);
                        ptr = ptr.wrapping_add(2);
                        continue;
                    }
                }
            }
        }
        if !sum_leaf_int_miss(page, u, body, total, slot, need, hc, acc, seen) {
            return false;
        }
        ptr = ptr.wrapping_add(2);
    }
    true
}

pub fn rs_interior_first_ge(page: &[u8], u: u64, h: PageLayout, lo: i64) -> Option<u64> {
    let mut a = 0u64;
    let mut b = h.count;
    while a < b {
        let mid = (a + b) >> 1;
        let at = h.first + (mid << 1);
        if at + 2 > u {
            return None;
        }
        let off = load_u16_be(page, at) as u64;
        if off < h.content || off + 4 > u {
            return None;
        }
        let (raw, next) = page_varint(page, off + 4);
        if next == 0 || next > u {
            return None;
        }
        if (raw as i64) < lo {
            a = mid + 1;
        } else {
            b = mid;
        }
    }
    Some(a)
}

#[inline]
pub fn count_leaf_local_only(
    page: &[u8],
    u: u64,
    first: u64,
    content: u64,
    start: u64,
    end: u64,
) -> bool {
    if start > end
        || u > page.len() as u64
        || u < 35
        || first > u
        || content > u
        || end > u.wrapping_sub(first) >> 1
    {
        return false;
    }
    let max_local = u.wrapping_sub(35);
    let span = u.wrapping_sub(content);
    let mut ptr = first.wrapping_add(start << 1);
    for _ in start..end {
        let off = load_u16_be(page, ptr) as u64;
        if off.wrapping_sub(content) >= span {
            return false;
        }
        let tb = page[off as usize];
        if (tb as u64).wrapping_sub(1) >= 127 {
            if tb == 0 {
                return false;
            }
            let (total, next) = page_varint(page, off);
            if next == 0 || next > u || total == 0 || total > max_local {
                return false;
            }
        }
        ptr = ptr.wrapping_add(2);
    }
    true
}

pub fn resident_range_sum(
    s: &mut Session,
    rs: FastRangeSum,
    values: &[OwnedVal],
    out_val: &mut OwnedVal,
) -> ResidentStep {
    let Some(cat) = &s.catalog else {
        return ResidentStep::NeedFs;
    };
    if s.pager.edits.heads.count != 0 {
        return ResidentStep::NeedFs;
    }
    if !point_root_current(&s.pager, &cat.schema, rs.root, rs.table) {
        return ResidentStep::NeedFs;
    }
    let is_count = (rs.flags & RS_FLAG_COUNT) != 0;
    let mut lo = rs.lo_lit;
    let mut hi = rs.hi_lit;
    let mut has_null = false;
    if (rs.flags & RS_FLAG_LO_PARAM) != 0 {
        if rs.lo_slot as u64 >= values.len() as u64 {
            return ResidentStep::NeedFs;
        }
        match &values[rs.lo_slot as u64 as usize] {
            OwnedVal::Int(v) => {
                lo = *v;
            }
            OwnedVal::Null => {
                has_null = true;
            }
            _ => return ResidentStep::NeedFs,
        }
    }
    if (rs.flags & RS_FLAG_HI_PARAM) != 0 {
        if rs.hi_slot as u64 >= values.len() as u64 {
            return ResidentStep::NeedFs;
        }
        match &values[rs.hi_slot as u64 as usize] {
            OwnedVal::Int(v) => {
                hi = *v;
            }
            OwnedVal::Null => {
                has_null = true;
            }
            _ => return ResidentStep::NeedFs,
        }
    }
    if has_null || lo > hi {
        *out_val = if is_count {
            OwnedVal::Int(0)
        } else {
            OwnedVal::Null
        };
        return ResidentStep::Row;
    }
    let u = s.pager.pool.geometry.usable;
    if u < MIN_USABLE_SIZE || u > s.pager.pool.geometry.size || u > 65_536 {
        return ResidentStep::NeedFs;
    }
    let gen_ = memo_gen(&mut s.pager);
    if gen_ == 0 {
        return ResidentStep::NeedFs;
    }
    let limit = main_seek_limit(&s.pager);
    let mark = seek_mark(&s.pager);
    let rem_pages = reachable_pages(&s.pager);
    if rem_pages == 0 {
        return ResidentStep::NeedFs;
    }
    let mut queued = 1u64;
    let mut st_slot = [0u32; 32];
    let mut st_first = [0u64; 32];
    let mut st_count = [0u64; 32];
    let mut st_content = [0u64; 32];
    let mut st_idx = [0u64; 32];
    let mut st_bhi = [0i64; 32];
    let mut st_clo = [0i64; 32];
    let mut st_done = [false; 32];
    let mut st_pgno = [0u32; 32];
    let mut sp = 0u64;
    let mut cur = rs.root;
    let mut cur_lo = i64::MIN;
    let mut cur_hi = i64::MAX;
    let mut cur_depth = 0u64;
    let mut visited = 0u64;
    let mut has_prev = false;
    let mut prev_high = 0i64;
    let mut acc = 0i64;
    let mut seen = 0u64;
    let mut hc = Int1HdrCache {
        keys: [0; 8],
        meta: [0; 8],
    };
    let mut ok = true;
    while ok {
        if cur < 2 || visited >= rem_pages || cur_depth >= MAX_BTREE_DEPTH {
            ok = false;
            break;
        }
        visited += 1;
        let Ok(Some((slot, sl, inc))) = seek_resident_slot(&mut s.pager, cur, gen_, limit) else {
            ok = false;
            break;
        };
        let h = sl.header;
        if h.kind == PAGE_LEAF_TABLE {
            if h.count == 0 {
                if cur_depth != 0 {
                    ok = false;
                    break;
                }
            } else {
                if sl.low < cur_lo || sl.high > cur_hi || (has_prev && sl.low <= prev_high) {
                    ok = false;
                    break;
                }
                if sl.high >= lo && sl.low <= hi {
                    let sidx = slot as u64;
                    let local_ok = is_count
                        && sidx < s.pager.pool.frames.len() as u64
                        && (match s.pager.pool.frames[sidx as usize] {
                            Some(fr) => {
                                fr.layout_local
                                    && fr.incarnation.raw == inc.raw
                                    && !matches!(fr.tag.version, VersionKey::Private(_))
                                    && matches!(fr.layout, LayoutProof::Table(ep, _) if ep.raw == fr.content.raw)
                            }
                            None => false,
                        });
                    if local_ok && lo <= sl.low && hi >= sl.high {
                        seen += h.count;
                    } else {
                        let mut mark_local = false;
                        {
                            let page = &s.pager.pool.slabs[sidx as usize][..u as usize];
                            let mut start = 0u64;
                            if lo > sl.low {
                                let Ok(v) = leaf_floor(page, h, sl, lo) else {
                                    ok = false;
                                    break;
                                };
                                start = v;
                            }
                            let mut end = h.count;
                            if hi < sl.high {
                                let Ok(v) = leaf_floor(page, h, sl, hi + 1) else {
                                    ok = false;
                                    break;
                                };
                                end = v;
                            }
                            if end < start || end > h.count {
                                ok = false;
                                break;
                            }
                            if start < end {
                                if is_count {
                                    if !local_ok {
                                        if !count_leaf_local_only(
                                            page, u, h.first, h.content, start, end,
                                        ) {
                                            ok = false;
                                            break;
                                        }
                                        if start == 0 && end == h.count {
                                            mark_local = true;
                                        }
                                    }
                                    seen += end - start;
                                } else if !sum_leaf_int_range(
                                    page,
                                    u,
                                    h.first,
                                    h.content,
                                    start,
                                    end,
                                    rs.slot,
                                    rs.need as u64,
                                    &mut hc,
                                    &mut acc,
                                    &mut seen,
                                ) {
                                    ok = false;
                                    break;
                                }
                            }
                        }
                        if mark_local
                            && sidx < s.pager.pool.frames.len() as u64
                            && let Some(fr0) = s.pager.pool.frames[sidx as usize]
                            && fr0.incarnation.raw == inc.raw
                            && !matches!(fr0.tag.version, VersionKey::Private(_))
                            && let LayoutProof::Table(ep, _) = fr0.layout
                            && ep.raw == fr0.content.raw
                        {
                            let mut fr = fr0;
                            fr.layout_local = true;
                            s.pager.pool.frames[sidx as usize] = Some(fr);
                        }
                    }
                }
                has_prev = true;
                prev_high = sl.high;
            }
        } else if h.kind == PAGE_INTERIOR_TABLE {
            if h.count == 0
                || h.first < 12
                || sp >= 32
                || sp >= MAX_BTREE_DEPTH
                || cur_depth + 1 >= MAX_BTREE_DEPTH
            {
                ok = false;
                break;
            }
            if sl.low < cur_lo || sl.high > cur_hi {
                ok = false;
                break;
            }
            let page = &s.pager.pool.slabs[slot as u64 as usize][..u as usize];
            let fi: u64;
            if lo <= sl.low {
                fi = 0;
            } else if lo > sl.high {
                fi = h.count;
            } else {
                let Some(v) = rs_interior_first_ge(page, u, h, lo) else {
                    ok = false;
                    break;
                };
                fi = v;
            }
            if fi > h.count {
                ok = false;
                break;
            }
            let mut clo = cur_lo;
            if fi != 0 {
                let at = h.first + ((fi - 1) << 1);
                if at + 2 > u {
                    ok = false;
                    break;
                }
                let off = load_u16_be(page, at) as u64;
                if off < h.content || off + 4 > u {
                    ok = false;
                    break;
                }
                let (raw, next) = page_varint(page, off + 4);
                if next == 0 || next > u {
                    ok = false;
                    break;
                }
                let pk = raw as i64;
                if pk < cur_lo || pk > cur_hi || pk == i64::MAX {
                    ok = false;
                    break;
                }
                clo = pk + 1;
            }
            let children = h.count + 1;
            if children > rem_pages - queued {
                ok = false;
                break;
            }
            queued += children;
            st_pgno[sp as usize] = cur;
            st_slot[sp as usize] = slot;
            st_first[sp as usize] = h.first;
            st_count[sp as usize] = h.count;
            st_content[sp as usize] = h.content;
            st_idx[sp as usize] = fi;
            st_bhi[sp as usize] = cur_hi;
            st_clo[sp as usize] = clo;
            st_done[sp as usize] = false;
            sp += 1;
        } else {
            ok = false;
            break;
        }
        let mut found = false;
        while sp > 0 {
            let ti = sp - 1;
            if st_done[ti as usize] {
                sp -= 1;
                continue;
            }
            let idx = st_idx[ti as usize];
            let cnt = st_count[ti as usize];
            if idx > cnt {
                sp -= 1;
                continue;
            }
            let page = &s.pager.pool.slabs[st_slot[ti as usize] as u64 as usize][..u as usize];
            let fh = st_first[ti as usize];
            if idx < cnt {
                let at = fh + (idx << 1);
                if at + 2 > u {
                    ok = false;
                    break;
                }
                let off = load_u16_be(page, at) as u64;
                if off < st_content[ti as usize] || off + 4 > u {
                    ok = false;
                    break;
                }
                let Ok(child_pg) = be32(page, off) else {
                    ok = false;
                    break;
                };
                if child_pg < 2 || child_pg == st_pgno[ti as usize] {
                    ok = false;
                    break;
                }
                let (raw, next) = page_varint(page, off + 4);
                if next == 0 || next > u {
                    ok = false;
                    break;
                }
                let key = raw as i64;
                let clo_t = st_clo[ti as usize];
                let bhi_t = st_bhi[ti as usize];
                if key < clo_t || key > bhi_t || key == i64::MAX {
                    ok = false;
                    break;
                }
                cur = child_pg;
                cur_lo = clo_t;
                cur_hi = key;
                cur_depth = sp;
                st_idx[ti as usize] = idx + 1;
                if key >= hi {
                    st_done[ti as usize] = true;
                } else {
                    st_clo[ti as usize] = key + 1;
                }
                found = true;
                break;
            }
            let Ok(child_pg) = page_right_child(page, fh - 12) else {
                ok = false;
                break;
            };
            if child_pg < 2 || child_pg == st_pgno[ti as usize] {
                ok = false;
                break;
            }
            cur = child_pg;
            cur_lo = st_clo[ti as usize];
            cur_hi = st_bhi[ti as usize];
            cur_depth = sp;
            st_done[ti as usize] = true;
            found = true;
            break;
        }
        if !ok || !found {
            break;
        }
    }
    if !ok {
        seek_undo(&mut s.pager, mark);
        return ResidentStep::NeedFs;
    }
    if is_count {
        if seen > i64::MAX as u64 {
            seek_undo(&mut s.pager, mark);
            return ResidentStep::NeedFs;
        }
        *out_val = OwnedVal::Int(seen as i64);
    } else {
        *out_val = if seen == 0 {
            OwnedVal::Null
        } else {
            OwnedVal::Int(acc)
        };
    }
    ResidentStep::Row
}
