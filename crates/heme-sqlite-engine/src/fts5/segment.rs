use crate::*;

pub fn fts_write_config_int(
    p: &mut Pager,
    sh: &FtsShadows,
    key: &str,
    val: i64,
    tmp: &mut TreeWork,
) -> Result<(), Error> {
    let kv: Vec<OwnedVal> = vec![ss_text(key)];
    let mut kbuf = Bytes::new();
    put_record(&kv, 0, &[], &mut kbuf)?;
    let mut exists = false;
    let mut c = open_cursor(p, &sh.config, VisibilityAt::Current, Direction::Asc);
    if let Some(pos) = seek(
        p,
        &sh.config,
        &mut c,
        Key::Record(&kbuf, 1),
        BoundKind::Lower,
        &mut tmp.decode,
    )? {
        let data = payload_at(p, &sh.config, &c, pos)?;
        load_payload(p, VisibilityAt::Current, data, &mut tmp.decode.bytes)?;
        rec_fill(&tmp.decode.bytes, 2, &mut tmp.decode.left)?;
        let got = rec_val(&tmp.decode.bytes, &tmp.decode.left, 0)?;
        let buf = Buf {
            row: &tmp.decode.bytes,
            lits: b"",
            agg: b"",
        };
        if is_text(got) && bytes_to_str(val_bytes(got, buf)).unwrap_or_default() == *key {
            exists = true;
        }
    }
    let vals: Vec<OwnedVal> = vec![ss_text(key), OwnedVal::Int(val)];
    let mut rec = Bytes::new();
    put_record(&vals, 0, &[], &mut rec)?;
    if exists {
        change_cell(
            p,
            &sh.config,
            Change::Replace(Key::Record(&rec, 1), &rec),
            tmp,
        )
    } else {
        change_cell(p, &sh.config, Change::Add(Key::Record(&rec, 1), &rec), tmp)
    }
}

pub fn fts_read_config(p: &mut Pager, sh: &FtsShadows, d: &mut Decode) -> Result<FtsConfig, Error> {
    let mut cfg = FtsConfig {
        version: 0,
        pgsz: FTS_DEFAULT_PGSZ,
        has_version: false,
    };
    let mut c = open_cursor(p, &sh.config, VisibilityAt::Current, Direction::Asc);
    let mut at = first(p, &sh.config, &mut c)?;
    while let Some(pos) = at {
        let data = payload_at(p, &sh.config, &c, pos)?;
        load_payload(p, VisibilityAt::Current, data, &mut d.bytes)?;
        rec_fill(&d.bytes, 2, &mut d.left)?;
        let kv = rec_val(&d.bytes, &d.left, 0)?;
        let vv = rec_val(&d.bytes, &d.left, 1)?;
        let buf = Buf {
            row: &d.bytes,
            lits: b"",
            agg: b"",
        };
        if is_text(kv) {
            let k = bytes_to_str(val_bytes(kv, buf)).unwrap_or_default();
            if k == "version" {
                let Val::Int(v) = vv else {
                    return Err(Error::Corrupt);
                };
                cfg.version = v;
                cfg.has_version = true;
            } else if k == "pgsz" {
                if let Val::Int(v) = vv {
                    let pv = if v < FTS_MIN_PGSZ as i64 {
                        FTS_MIN_PGSZ
                    } else if v > FTS_MAX_PGSZ as i64 {
                        FTS_MAX_PGSZ
                    } else {
                        v as u64
                    };
                    cfg.pgsz = pv;
                }
            } else if (k == "secure-delete" || k == "insttoken")
                && let Val::Int(v) = vv
                && v != 0
            {
                return Err(Error::Unsupported);
            }
        }
        at = advance(p, &sh.config, &mut c, d)?;
    }
    if !cfg.has_version {
        return Err(Error::Corrupt);
    }
    if cfg.version != FTS_VERSION {
        return Err(Error::Unsupported);
    }
    Ok(cfg)
}

pub fn fts_read_avg(
    p: &mut Pager,
    sh: &FtsShadows,
    ncols: u64,
    d: &mut Decode,
) -> Result<FtsAvg, Error> {
    let Some(raw) = fts_get_blob(p, &sh.data, FTS_AVG_ROWID, d)? else {
        return Err(Error::Corrupt);
    };
    if raw.is_empty() {
        return Ok(FtsAvg {
            n_row: 0,
            sums: vec![0; ncols as usize],
        });
    }
    let b = &raw;
    let (n_row, mut at) = varint(b, 0)?;
    if n_row > i64::MAX as u64 {
        return Err(Error::Corrupt);
    }
    let mut sums = Vec::with_capacity(ncols as usize);
    let mut i: u64 = 0;
    while i < ncols {
        if at >= b.len() as u64 {
            return Err(Error::Corrupt);
        }
        let (v, next) = varint(b, at)?;
        sums.push(v);
        at = next;
        i += 1;
    }
    if at != b.len() as u64 {
        return Err(Error::Corrupt);
    }
    Ok(FtsAvg { n_row, sums })
}

pub fn fts_write_avg(
    p: &mut Pager,
    sh: &FtsShadows,
    avg: &FtsAvg,
    tmp: &mut TreeWork,
) -> Result<(), Error> {
    let mut out = Bytes::new();
    put_varint(&mut out, avg.n_row);
    for &s in avg.sums.iter() {
        put_varint(&mut out, s);
    }
    fts_put_blob(p, &sh.data, FTS_AVG_ROWID, &out, tmp)
}

pub fn fts_read_struct(p: &mut Pager, sh: &FtsShadows, d: &mut Decode) -> Result<FtsStruct, Error> {
    let Some(raw) = fts_get_blob(p, &sh.data, FTS_STRUCT_ROWID, d)? else {
        return Err(Error::Corrupt);
    };
    let b = &raw;
    if b.len() < 7 {
        return Err(Error::Corrupt);
    }
    let cookie = be32(b, 0)?;
    let is_v2 = b.len() >= 8 && b[4] == 0xff && b[5] == 0 && b[6] == 0 && b[7] == 1;
    let start: u64 = if is_v2 { 8 } else { 4 };
    if (b.len() as u64) < start + 3 {
        return Err(Error::Corrupt);
    }
    let (n_level, mut at) = varint(b, start)?;
    if at >= b.len() as u64 {
        return Err(Error::Corrupt);
    }
    let (claimed_total, at2) = varint(b, at)?;
    at = at2;
    if at >= b.len() as u64 {
        return Err(Error::Corrupt);
    }
    let (n_write, at3) = varint(b, at)?;
    at = at3;
    if n_level > 64 || claimed_total > FTS_MAX_SEGID + 1 {
        return Err(Error::Corrupt);
    }
    let mut levels = Vec::with_capacity(n_level as usize);
    let mut seen_ids = Vec::with_capacity(claimed_total as usize);
    let mut total_segs: u64 = 0;
    let mut max_origin: u64 = 0;
    let mut li: u64 = 0;
    while li < n_level {
        if at >= b.len() as u64 {
            return Err(Error::Corrupt);
        }
        let (n_merge, a1) = varint(b, at)?;
        at = a1;
        if at >= b.len() as u64 {
            return Err(Error::Corrupt);
        }
        let (n_seg, a2) = varint(b, at)?;
        at = a2;
        if n_merge > n_seg || n_seg > FTS_MAX_SEGID + 1 {
            return Err(Error::Corrupt);
        }
        total_segs += n_seg;
        if total_segs > FTS_MAX_SEGID + 1 {
            return Err(Error::Corrupt);
        }
        let mut segs = Vec::with_capacity(n_seg as usize);
        let mut si: u64 = 0;
        while si < n_seg {
            if at >= b.len() as u64 {
                return Err(Error::Corrupt);
            }
            let (segid, b1) = varint(b, at)?;
            at = b1;
            if at >= b.len() as u64 {
                return Err(Error::Corrupt);
            }
            let (pf, b2) = varint(b, at)?;
            at = b2;
            if at >= b.len() as u64 {
                return Err(Error::Corrupt);
            }
            let (pl, b3) = varint(b, at)?;
            at = b3;
            let mut origin1: u64 = 0;
            let mut origin2: u64 = 0;
            let mut n_pg_tombstone: u64 = 0;
            let mut n_entry_tombstone: u64 = 0;
            let mut n_entry: u64 = 0;
            if is_v2 {
                if at >= b.len() as u64 {
                    return Err(Error::Corrupt);
                }
                let (o1, b4) = varint(b, at)?;
                at = b4;
                if at >= b.len() as u64 {
                    return Err(Error::Corrupt);
                }
                let (o2, b5) = varint(b, at)?;
                at = b5;
                if at >= b.len() as u64 {
                    return Err(Error::Corrupt);
                }
                let (npt, b6) = varint(b, at)?;
                at = b6;
                if at >= b.len() as u64 {
                    return Err(Error::Corrupt);
                }
                let (net, b7) = varint(b, at)?;
                at = b7;
                if at >= b.len() as u64 {
                    return Err(Error::Corrupt);
                }
                let (ne, b8) = varint(b, at)?;
                at = b8;
                if o1 > o2 || npt > 0x7fff_ffff {
                    return Err(Error::Corrupt);
                }
                if o2 > max_origin {
                    max_origin = o2;
                }
                origin1 = o1;
                origin2 = o2;
                n_pg_tombstone = npt;
                n_entry_tombstone = net;
                n_entry = ne;
            }
            if segid == 0 || segid > FTS_MAX_SEGID || pl > 0x7fff_ffff {
                return Err(Error::Corrupt);
            }
            if pf != 0 && pf > pl {
                return Err(Error::Corrupt);
            }
            seen_ids.push(segid);
            segs.push(FtsSeg {
                segid,
                pgno_first: pf,
                pgno_last: pl,
                origin1,
                origin2,
                n_pg_tombstone,
                n_entry_tombstone,
                n_entry,
            });
            si += 1;
        }
        levels.push(FtsLevel { n_merge, segs });
        li += 1;
    }
    if at != b.len() as u64 || total_segs != claimed_total {
        return Err(Error::Corrupt);
    }
    let mut mi: u64 = 0;
    while mi < levels.len() as u64 {
        if levels[mi as usize].n_merge > 0 {
            if mi + 1 >= levels.len() as u64 {
                return Err(Error::Corrupt);
            }
            if (levels[(mi + 1) as usize].segs.len() as u64) <= levels[(mi + 1) as usize].n_merge {
                return Err(Error::Corrupt);
            }
        }
        mi += 1;
    }
    seen_ids.sort_by(|a, b| fts_cmp_u64(*a, *b));
    let mut dup_i: u64 = 1;
    while dup_i < seen_ids.len() as u64 {
        if seen_ids[dup_i as usize] == seen_ids[(dup_i - 1) as usize] {
            return Err(Error::Corrupt);
        }
        dup_i += 1;
    }
    let origin_cntr: u64 = if is_v2 {
        if max_origin > i64::MAX as u64 {
            return Err(Error::Corrupt);
        }
        max_origin + 1
    } else {
        0
    };
    Ok(FtsStruct {
        cookie,
        n_write,
        is_v2,
        origin_cntr,
        levels,
    })
}

pub fn fts_write_struct(
    p: &mut Pager,
    sh: &FtsShadows,
    st: &FtsStruct,
    tmp: &mut TreeWork,
) -> Result<(), Error> {
    let mut total_segs: u64 = 0;
    for lvl in st.levels.iter() {
        total_segs += lvl.segs.len() as u64;
    }
    let mut out = Bytes::new();
    push_be32(&mut out, st.cookie);
    if st.is_v2 || st.origin_cntr > 0 {
        let v2: [u8; 4] = [0xff, 0, 0, 1];
        out.push_bytes(&v2);
    }
    put_varint(&mut out, st.levels.len() as u64);
    put_varint(&mut out, total_segs);
    put_varint(&mut out, st.n_write);
    for lvl in st.levels.iter() {
        put_varint(&mut out, lvl.n_merge);
        put_varint(&mut out, lvl.segs.len() as u64);
        for &seg in lvl.segs.iter() {
            put_varint(&mut out, seg.segid);
            put_varint(&mut out, seg.pgno_first);
            put_varint(&mut out, seg.pgno_last);
            if st.is_v2 || st.origin_cntr > 0 {
                put_varint(&mut out, seg.origin1);
                put_varint(&mut out, seg.origin2);
                put_varint(&mut out, seg.n_pg_tombstone);
                put_varint(&mut out, seg.n_entry_tombstone);
                put_varint(&mut out, seg.n_entry);
            }
        }
    }
    fts_put_blob(p, &sh.data, FTS_STRUCT_ROWID, &out, tmp)
}

pub fn fts_segid_used(st: &FtsStruct, id: u64) -> bool {
    for lvl in st.levels.iter() {
        for &seg in lvl.segs.iter() {
            if seg.segid == id {
                return true;
            }
        }
    }
    false
}

pub fn fts_next_segid(st: &FtsStruct) -> Result<u64, Error> {
    let mut id: u64 = 1;
    while id <= FTS_MAX_SEGID {
        if !fts_segid_used(st, id) {
            return Ok(id);
        }
        id += 1;
    }
    Err(Error::Full)
}

// ---- Leaf page reading & doclist streaming ------------------------------------
pub fn fts_load_leaf(
    p: &mut Pager,
    sh: &FtsShadows,
    segid: u64,
    pgno: u64,
    d: &mut Decode,
) -> Result<FtsLeafPage, Error> {
    let key = ((segid << 37u64) | pgno) as i64;
    let Some(raw) = fts_get_blob(p, &sh.data, key, d)? else {
        return Err(Error::Corrupt);
    };
    let b = &raw;
    if b.len() < 4 {
        return Err(Error::Corrupt);
    }
    let roff = be16(b, 0)? as u64;
    let sz = be16(b, 2)? as u64;
    if sz < 4 || sz > b.len() as u64 {
        return Err(Error::Corrupt);
    }
    let mut offs: Vec<u64> = Vec::new();
    let mut at = sz;
    let mut acc: u64 = 0;
    while at < b.len() as u64 {
        let (delta, next) = varint(b, at)?;
        at = next;
        if delta > sz - acc {
            return Err(Error::Corrupt);
        }
        acc += delta;
        if acc < 4 || acc >= sz {
            return Err(Error::Corrupt);
        }
        if !offs.is_empty() && acc <= offs[offs.len() - 1] {
            return Err(Error::Corrupt);
        }
        offs.push(acc);
    }
    Ok(FtsLeafPage {
        bytes: raw,
        roff,
        sz,
        offs,
    })
}

pub fn fts_idx_seek_pg(
    p: &mut Pager,
    sh: &FtsShadows,
    seg: FtsSeg,
    key: &[u8],
    d: &mut Decode,
) -> Result<u64, Error> {
    let kv: Vec<OwnedVal> = vec![
        OwnedVal::Int(seg.segid as i64),
        OwnedVal::Blob(own_bytes(key)),
    ];
    let mut kbuf = Bytes::new();
    put_record(&kv, 0, &[], &mut kbuf)?;
    let mut c = open_cursor(p, &sh.idx, VisibilityAt::Current, Direction::Desc);
    let Some(pos) = seek(
        p,
        &sh.idx,
        &mut c,
        Key::Record(&kbuf, 2),
        BoundKind::Lower,
        d,
    )?
    else {
        return Ok(seg.pgno_first);
    };
    let data = payload_at(p, &sh.idx, &c, pos)?;
    load_payload(p, VisibilityAt::Current, data, &mut d.bytes)?;
    rec_fill(&d.bytes, 3, &mut d.left)?;
    let sv = rec_val(&d.bytes, &d.left, 0)?;
    let Val::Int(got) = sv else {
        return Ok(seg.pgno_first);
    };
    if got != seg.segid as i64 {
        return Ok(seg.pgno_first);
    }
    let pv = rec_val(&d.bytes, &d.left, 2)?;
    let Val::Int(enc) = pv else {
        return Err(Error::Corrupt);
    };
    if enc < 2 {
        return Err(Error::Corrupt);
    }
    let pg = (enc >> 1i64) as u64;
    if pg < seg.pgno_first {
        Ok(seg.pgno_first)
    } else if pg > seg.pgno_last {
        Ok(seg.pgno_last)
    } else {
        Ok(pg)
    }
}

pub fn fts_dr_ensure(
    p: &mut Pager,
    sh: &FtsShadows,
    dr: &mut FtsDocReader,
    d: &mut Decode,
) -> Result<bool, Error> {
    while dr.pos >= dr.end {
        if !dr.can_continue || dr.pg >= dr.pgno_last {
            return Ok(false);
        }
        let next_pg = dr.pg + 1;
        let lp = fts_load_leaf(p, sh, dr.segid, next_pg, d)?;
        let first_off = if !lp.offs.is_empty() {
            lp.offs[0]
        } else {
            lp.sz
        };
        if first_off == 4 {
            // Next term starts immediately at byte 4; keep next page available for caller.
            dr.pg = next_pg;
            dr.page = lp;
            dr.pos = 4;
            dr.end = 4;
            dr.can_continue = false;
            dr.on_cont = false;
            return Ok(false);
        }
        dr.can_continue = lp.offs.is_empty() && next_pg < dr.pgno_last;
        dr.on_cont = lp.roff >= 4 && lp.roff < first_off;
        dr.cont_roff = lp.roff;
        dr.pg = next_pg;
        dr.page = lp;
        dr.pos = 4;
        dr.end = first_off;
    }
    Ok(true)
}

pub fn fts_dr_varint(
    p: &mut Pager,
    sh: &FtsShadows,
    dr: &mut FtsDocReader,
    d: &mut Decode,
) -> Result<u64, Error> {
    let mut v: u64 = 0;
    let mut k: u64 = 0;
    while k < 9 {
        if !fts_dr_ensure(p, sh, dr, d)? {
            return Err(Error::Corrupt);
        }
        let c = dr.page.bytes[dr.pos as usize];
        dr.pos += 1;
        if k == 8 {
            return Ok((v << 8u64) | c as u64);
        }
        v = (v << 7u64) | (c & 0x7f) as u64;
        if (c & 0x80) == 0 {
            return Ok(v);
        }
        k += 1;
    }
    Err(Error::Corrupt)
}

pub fn fts_dr_bytes(
    p: &mut Pager,
    sh: &FtsShadows,
    dr: &mut FtsDocReader,
    n: u64,
    keep: bool,
    out: &mut Vec<u8>,
    d: &mut Decode,
) -> Result<(), Error> {
    let mut rem = n;
    if keep && rem > 0 {
        out.reserve((if rem < 65_536 { rem } else { 65_536 }) as usize);
    }
    while rem > 0 {
        if !fts_dr_ensure(p, sh, dr, d)? {
            return Err(Error::Corrupt);
        }
        let avail = dr.end - dr.pos;
        let take = if rem < avail { rem } else { avail };
        if keep {
            out.extend_from_slice(&(&dr.page.bytes)[dr.pos as usize..(dr.pos + take) as usize]);
        }
        dr.pos += take;
        rem -= take;
    }
    Ok(())
}

pub fn fts_decode_term_hdr(
    page: &FtsLeafPage,
    ti: u64,
    cur_term: &mut Vec<u8>,
) -> Result<(u64, u64), Error> {
    let off = page.offs[ti as usize];
    let next_off = if ti + 1 < page.offs.len() as u64 {
        page.offs[(ti + 1) as usize]
    } else {
        page.sz
    };
    if off >= next_off || next_off > page.sz || page.sz > page.bytes.len() as u64 {
        return Err(Error::Corrupt);
    }
    let bounded = &(&page.bytes)[..next_off as usize];
    let mut at = off;
    let mut n_pref: u64 = 0;
    if ti > 0 {
        let (np, a1) = varint(bounded, at).map_err(|_| Error::Corrupt)?;
        n_pref = np;
        at = a1;
        if n_pref > cur_term.len() as u64 || at >= next_off {
            return Err(Error::Corrupt);
        }
    } else {
        cur_term.clear();
    }
    let (n_suf, a2) = varint(bounded, at).map_err(|_| Error::Corrupt)?;
    at = a2;
    if n_suf > next_off - at {
        return Err(Error::Corrupt);
    }
    cur_term.truncate(n_pref as usize);
    let mut j: u64 = 0;
    while j < n_suf {
        cur_term.push(bounded[(at + j) as usize]);
        j += 1;
    }
    Ok((at + n_suf, next_off))
}

pub fn fts_scan_segment(
    p: &mut Pager,
    sh: &FtsShadows,
    seg: FtsSeg,
    seg_rank: u32,
    key: &[u8],
    is_prefix: bool,
    keep_pos: bool,
    retained: &mut u64,
    out: &mut Vec<FtsRawPosting>,
    d: &mut Decode,
) -> Result<(), Error> {
    if seg.pgno_first == 0 || seg.pgno_first > seg.pgno_last {
        return Ok(());
    }
    let mut tomb = fts_tomb_cache_new(seg);
    let result: Result<_, Error> = (|| {
        let mut pg = fts_idx_seek_pg(p, sh, seg, key, d)?;
        let mut page = fts_load_leaf(p, sh, seg.segid, pg, d)?;
        let mut ti: u64 = 0;
        let mut cur_term: Vec<u8> = Vec::new();
        loop {
            while ti >= page.offs.len() as u64 {
                if pg >= seg.pgno_last {
                    return Ok(());
                }
                pg += 1;
                page = fts_load_leaf(p, sh, seg.segid, pg, d)?;
                ti = 0;
                cur_term.clear();
            }
            let (doc_start, next_off) = fts_decode_term_hdr(&page, ti, &mut cur_term)?;
            let mut want = false;
            let mut past = false;
            let tv = &cur_term;
            if is_prefix {
                if bytes_start_with(tv, key) {
                    want = true;
                } else if matches!(cmp_bytes(tv, key), Ordering::Greater) {
                    past = true;
                }
            } else {
                match cmp_bytes(tv, key) {
                    Ordering::Equal => {
                        want = true;
                    }
                    Ordering::Greater => {
                        past = true;
                    }
                    Ordering::Less => {}
                }
            }
            if past {
                return Ok(());
            }
            if !want {
                ti += 1;
                continue;
            }
            let start_pg = pg;
            let can_cont = ti + 1 == page.offs.len() as u64 && pg < seg.pgno_last;
            let mut dr = FtsDocReader {
                segid: seg.segid,
                pgno_last: seg.pgno_last,
                pg,
                page,
                pos: doc_start,
                end: next_off,
                can_continue: can_cont,
                on_cont: false,
                cont_roff: 0,
            };
            let mut first_row = true;
            let mut prev_rowid: i64 = 0;
            while fts_dr_ensure(p, sh, &mut dr, d)? {
                let is_abs = first_row || (dr.on_cont && dr.pos == dr.cont_roff);
                let delta = fts_dr_varint(p, sh, &mut dr, d)?;
                let rowid = if is_abs {
                    delta as i64
                } else {
                    prev_rowid.wrapping_add(delta as i64)
                };
                if !first_row && rowid <= prev_rowid {
                    return Err(Error::Corrupt);
                }
                if dr.on_cont && is_abs {
                    dr.on_cont = false;
                }
                prev_rowid = rowid;
                first_row = false;
                let sz_del = fts_dr_varint(p, sh, &mut dr, d)?;
                let is_del = (sz_del & 1) != 0;
                let pos_len = sz_del >> 1u64;
                if pos_len == 0 && !is_del {
                    return Err(Error::Corrupt);
                }
                if pos_len > MAX_RETAINED {
                    return Err(Error::Corrupt);
                }
                let has_pos = pos_len > 0;
                let dead =
                    tomb.n_pg > 0 && fts_tomb_is_deleted(p, sh, &mut tomb, rowid, retained, d)?;
                let keep_here = !dead && keep_pos && has_pos;
                let mut poslist: Vec<u8> = Vec::new();
                let add_bytes = if keep_here { pos_len } else { 0 };
                if !dead {
                    charge(retained, 64 + cur_term.len() as u64)?;
                    if add_bytes > MAX_RETAINED || *retained > MAX_RETAINED - add_bytes {
                        return Err(Error::ResourceLimit);
                    }
                }
                fts_dr_bytes(p, sh, &mut dr, pos_len, keep_here, &mut poslist, d)?;
                if dead {
                    continue;
                }
                charge(retained, poslist.len() as u64)?;
                out.push(FtsRawPosting {
                    term: cur_term.clone(),
                    rowid,
                    seg_rank,
                    delete: is_del,
                    has_pos,
                    poslist,
                });
            }
            if !is_prefix {
                return Ok(());
            }
            page = dr.page;
            if dr.pg != start_pg {
                pg = dr.pg;
                ti = 0;
                cur_term.clear();
            } else {
                ti += 1;
            }
        }
    })();
    fts_tomb_cache_release(&mut tomb, retained);
    result
}

pub fn fts_cmp_raw(a: &FtsRawPosting, b: &FtsRawPosting) -> Ordering {
    match cmp_bytes(&a.term, &b.term) {
        Ordering::Equal => match a.rowid.cmp(&b.rowid) {
            Ordering::Equal => a.seg_rank.cmp(&b.seg_rank),
            ord => ord,
        },
        ord => ord,
    }
}

pub fn fts_decode_poslist(
    poslist: &[u8],
    col_filter: Option<u32>,
    collect: bool,
    retained: &mut u64,
    out: &mut Vec<u64>,
) -> Result<bool, Error> {
    let mut col: u32 = 0;
    let mut pos: u32 = 0;
    let mut at: u64 = 0;
    let mut matched = false;
    while at < poslist.len() as u64 {
        let (v, next) = varint(poslist, at)?;
        at = next;
        if v == 1 {
            if at >= poslist.len() as u64 {
                return Err(Error::Corrupt);
            }
            let (c, next2) = varint(poslist, at)?;
            at = next2;
            if c > 0xffff_ffff {
                return Err(Error::Corrupt);
            }
            col = c as u32;
            pos = 0;
        } else if v >= 2 {
            let delta = v - 2;
            if delta > 0xffff_ffff - pos as u64 {
                return Err(Error::Corrupt);
            }
            pos += delta as u32;
            let ok = match col_filter {
                None => true,
                Some(want) => col == want,
            };
            if ok {
                matched = true;
                if collect {
                    charge(retained, 8)?;
                    if *retained > MAX_RETAINED {
                        return Err(Error::ResourceLimit);
                    }
                    out.push(((col as u64) << 32u64) | pos as u64);
                }
            }
        } else {
            return Err(Error::Corrupt);
        }
    }
    Ok(matched)
}

// ---- Segment writer & compaction ----------------------------------------------
pub fn fts_pb_new(segid: u64, pgsz: u64) -> FtsPageBuilder {
    let mut buf = Bytes::with_capacity((pgsz + 64) as usize);
    buf.push_byte(0);
    buf.push_byte(0);
    buf.push_byte(0);
    buf.push_byte(0);
    FtsPageBuilder {
        segid,
        pgsz,
        pgno: 1,
        buf,
        term_offs: Vec::new(),
        first_term: Vec::new(),
        prev_term: Vec::new(),
        roff: 0,
        footer_bytes: 0,
        last_term_off: 0,
        on_cont_page: false,
        cont_rowid_written: false,
    }
}

pub fn fts_pb_flush(
    p: &mut Pager,
    sh: &FtsShadows,
    pb: &mut FtsPageBuilder,
    cont: bool,
    tmp: &mut TreeWork,
) -> Result<(), Error> {
    let sz = pb.buf.len() as u64;
    if sz <= 4 || sz > 65_535 {
        return Err(Error::Corrupt);
    }
    pb.buf[0] = ((pb.roff >> 8u64) & 0xff) as u8;
    pb.buf[1] = (pb.roff & 0xff) as u8;
    pb.buf[2] = ((sz >> 8u64) & 0xff) as u8;
    pb.buf[3] = (sz & 0xff) as u8;
    let mut prev: u64 = 0;
    for &off in pb.term_offs.iter() {
        put_varint(&mut pb.buf, off - prev);
        prev = off;
    }
    let key = ((pb.segid << 37u64) | pb.pgno) as i64;
    fts_put_blob(p, &sh.data, key, &pb.buf, tmp)?;
    if pb.pgno == 1 {
        fts_put_idx(p, &sh.idx, pb.segid, b"", 2, tmp)?;
    } else if !pb.term_offs.is_empty() {
        fts_put_idx(
            p,
            &sh.idx,
            pb.segid,
            &pb.first_term,
            (pb.pgno << 1u64) as i64,
            tmp,
        )?;
    }
    pb.pgno += 1;
    if pb.pgno > 0x7fff_ffff {
        return Err(Error::Full);
    }
    pb.buf.clear();
    pb.buf.push_byte(0);
    pb.buf.push_byte(0);
    pb.buf.push_byte(0);
    pb.buf.push_byte(0);
    pb.term_offs.clear();
    pb.first_term.clear();
    pb.prev_term.clear();
    pb.roff = 0;
    pb.footer_bytes = 0;
    pb.last_term_off = 0;
    pb.on_cont_page = cont;
    pb.cont_rowid_written = false;
    Ok(())
}

pub fn fts_lcp(a: &[u8], b: &[u8]) -> u64 {
    let lim = if a.len() < b.len() {
        a.len() as u64
    } else {
        b.len() as u64
    };
    let mut i: u64 = 0;
    while i < lim && a[i as usize] == b[i as usize] {
        i += 1;
    }
    i
}

pub fn fts_pb_begin_term(
    p: &mut Pager,
    sh: &FtsShadows,
    pb: &mut FtsPageBuilder,
    tv: &[u8],
    first_rowid: i64,
    first_sz_del: u64,
    tmp: &mut TreeWork,
) -> Result<(), Error> {
    let first_entry_min = varint_len(first_rowid as u64) + varint_len(first_sz_del);
    let mut n_pref = if pb.term_offs.is_empty() {
        0u64
    } else {
        fts_lcp(&pb.prev_term, tv)
    };
    let mut n_suf = tv.len() as u64 - n_pref;
    let mut hdr = (if pb.term_offs.is_empty() {
        0u64
    } else {
        varint_len(n_pref)
    }) + varint_len(n_suf)
        + n_suf;
    let mut add_footer = varint_len(pb.buf.len() as u64 - pb.last_term_off);
    let lim = if pb.pgsz < 65_535 { pb.pgsz } else { 65_535 };
    if pb.buf.len() > 4
        && pb.buf.len() as u64 + hdr + first_entry_min + pb.footer_bytes + add_footer > lim
    {
        fts_pb_flush(p, sh, pb, false, tmp)?;
        n_pref = 0;
        n_suf = tv.len() as u64;
        hdr = varint_len(n_suf) + n_suf;
        add_footer = varint_len(4);
    }
    if pb.buf.len() as u64 + hdr + first_entry_min + pb.footer_bytes + add_footer > 65_535 {
        return Err(Error::ResourceLimit);
    }
    let off = pb.buf.len() as u64;
    pb.term_offs.push(off);
    pb.footer_bytes += varint_len(off - pb.last_term_off);
    pb.last_term_off = off;
    if pb.term_offs.len() == 1 {
        pb.first_term = own_bytes(tv);
    }
    if pb.term_offs.len() > 1 {
        put_varint(&mut pb.buf, n_pref);
    }
    put_varint(&mut pb.buf, n_suf);
    pb.buf.push_bytes(&tv[n_pref as usize..tv.len()]);
    pb.prev_term = own_bytes(tv);
    pb.on_cont_page = false;
    pb.cont_rowid_written = false;
    Ok(())
}

pub fn fts_varint_end(pv: &[u8], pi: u64) -> u64 {
    let mut vi = pi;
    let mut vk: u64 = 0;
    while vi < pv.len() as u64 && vk < 8 && (pv[vi as usize] & 0x80) != 0 {
        vi += 1;
        vk += 1;
    }
    if vi < pv.len() as u64 {
        vi += 1;
    }
    vi
}

pub fn fts_pb_push_posting(
    p: &mut Pager,
    sh: &FtsShadows,
    pb: &mut FtsPageBuilder,
    is_first: bool,
    rowid: i64,
    prev_rowid: i64,
    is_del: bool,
    pv: &[u8],
    tmp: &mut TreeWork,
) -> Result<(), Error> {
    let sz_del = ((pv.len() as u64) << 1u64) | (if is_del { 1 } else { 0 });
    let is_abs = is_first || (pb.on_cont_page && !pb.cont_rowid_written);
    let mut rv = if is_abs {
        rowid as u64
    } else {
        rowid.wrapping_sub(prev_rowid) as u64
    };
    let need = varint_len(rv) + varint_len(sz_del);
    let lim = if pb.pgsz < 65_535 { pb.pgsz } else { 65_535 };
    if !is_first && pb.buf.len() > 4 && pb.buf.len() as u64 + need + pb.footer_bytes > lim {
        fts_pb_flush(p, sh, pb, true, tmp)?;
        rv = rowid as u64;
    }
    if pb.on_cont_page && !pb.cont_rowid_written {
        pb.roff = pb.buf.len() as u64;
        pb.cont_rowid_written = true;
    }
    put_varint(&mut pb.buf, rv);
    put_varint(&mut pb.buf, sz_del);
    // Keep every varint (and `1, col` column-switch pair) intact on a single page,
    // matching SQLite's `fts5WriteAppendPoslistData`.
    let mut pi: u64 = 0;
    while pi < pv.len() as u64 {
        let mut vi = fts_varint_end(pv, pi);
        if pv[pi as usize] == 1 && vi < pv.len() as u64 {
            vi = fts_varint_end(pv, vi);
        }
        let chunk = vi - pi;
        let cap = if pb.pgsz > pb.footer_bytes {
            pb.pgsz - pb.footer_bytes
        } else {
            4
        };
        let hard = if 65_535 > pb.footer_bytes {
            65_535 - pb.footer_bytes
        } else {
            4
        };
        let plim = if cap < hard { cap } else { hard };
        if pb.buf.len() > 4 && pb.buf.len() as u64 + chunk > plim {
            fts_pb_flush(p, sh, pb, true, tmp)?;
        }
        pb.buf.push_bytes(&pv[pi as usize..vi as usize]);
        pi = vi;
    }
    Ok(())
}

/// Sort just the dictionary, then scatter posting indices into term order.
/// The common increasing-rowid case is already ordered within each term.
/// Leave the append buffers untouched: a pager rollback may need a prefix.
pub fn fts_posting_order(keys: &[Vec<u8>], posts: &[FtsPosting]) -> Vec<u32> {
    let mut ids = Vec::with_capacity(keys.len());
    for i in 0..keys.len() as u64 {
        ids.push(i as u32);
    }
    ids.sort_unstable_by(|&a, &b| cmp_bytes(&keys[a as u64 as usize], &keys[b as u64 as usize]));
    let mut offsets = vec![0u64; keys.len()];
    let mut ordered = true;
    for i in 0..posts.len() as u64 {
        offsets[posts[i as usize].term as u64 as usize] += 1;
        if i != 0 && posts[i as usize].rowid < posts[(i - 1) as usize].rowid {
            ordered = false;
        }
    }
    let mut at: u64 = 0;
    for &id in ids.iter() {
        let count = offsets[id as u64 as usize];
        offsets[id as u64 as usize] = at;
        at += count;
    }
    let mut order = vec![0u32; posts.len()];
    for i in 0..posts.len() as u64 {
        let id = posts[i as usize].term as u64;
        order[offsets[id as usize] as usize] = i as u32;
        offsets[id as usize] += 1;
    }
    if !ordered {
        let mut start: u64 = 0;
        for &id in ids.iter() {
            let end = offsets[id as u64 as usize];
            order[start as usize..end as usize].sort_unstable_by(|&a, &b| {
                posts[a as u64 as usize]
                    .rowid
                    .cmp(&posts[b as u64 as usize].rowid)
            });
            start = end;
        }
    }
    order
}

pub fn fts_write_seg(
    p: &mut Pager,
    sh: &FtsShadows,
    segid: u64,
    pgsz: u64,
    terms: &FtsTerms,
    tmp: &mut TreeWork,
) -> Result<u64, Error> {
    let mut pb = fts_pb_new(segid, pgsz);
    let keys = terms.ids.keys_view();
    let order = fts_posting_order(keys, &terms.posts);
    let mut prev: i64 = 0;
    for i in 0..order.len() as u64 {
        let idx = order[i as usize] as u64;
        let post = terms.posts[idx as usize];
        let start = if idx == 0 {
            0u64
        } else {
            terms.posts[(idx - 1) as usize].end as u64
        };
        let pos = &(&terms.positions)[start as usize..post.end as u64 as usize];
        let first =
            i == 0 || terms.posts[order[(i - 1) as usize] as u64 as usize].term != post.term;
        if first {
            let sz_del = ((pos.len() as u64) << 1u64) | (if terms.delete { 1 } else { 0 });
            fts_pb_begin_term(
                p,
                sh,
                &mut pb,
                &keys[post.term as u64 as usize],
                post.rowid,
                sz_del,
                tmp,
            )?;
        }
        fts_pb_push_posting(
            p,
            sh,
            &mut pb,
            first,
            post.rowid,
            prev,
            terms.delete,
            pos,
            tmp,
        )?;
        prev = post.rowid;
    }
    if pb.buf.len() > 4 {
        fts_pb_flush(p, sh, &mut pb, false, tmp)?;
    }
    Ok(pb.pgno - 1)
}

pub fn fts_sc_next(
    p: &mut Pager,
    sh: &FtsShadows,
    sc: &mut FtsSegCursor,
    tomb_ret: &mut u64,
    d: &mut Decode,
) -> Result<(), Error> {
    loop {
        if sc.done {
            return Ok(());
        }
        if sc.in_term {
            if fts_dr_ensure(p, sh, &mut sc.dr, d)? {
                let is_abs = sc.first_row || (sc.dr.on_cont && sc.dr.pos == sc.dr.cont_roff);
                let delta = fts_dr_varint(p, sh, &mut sc.dr, d)?;
                let rowid = if is_abs {
                    delta as i64
                } else {
                    sc.prev_rowid.wrapping_add(delta as i64)
                };
                if !sc.first_row && rowid <= sc.prev_rowid {
                    return Err(Error::Corrupt);
                }
                if sc.dr.on_cont && is_abs {
                    sc.dr.on_cont = false;
                }
                sc.prev_rowid = rowid;
                sc.first_row = false;
                let sz_del = fts_dr_varint(p, sh, &mut sc.dr, d)?;
                let is_del = (sz_del & 1) != 0;
                let pos_len = sz_del >> 1u64;
                if pos_len == 0 && !is_del {
                    return Err(Error::Corrupt);
                }
                if pos_len > MAX_RETAINED {
                    return Err(Error::Corrupt);
                }
                if sc.poslist.len() > 65_536 {
                    sc.poslist = Vec::new();
                } else {
                    sc.poslist.clear();
                }
                let dead = if sc.tomb.n_pg > 0 {
                    let self_b = fts_sc_bytes(sc);
                    if self_b > MAX_RETAINED || *tomb_ret > MAX_RETAINED - self_b {
                        return Err(Error::ResourceLimit);
                    }
                    *tomb_ret += self_b;
                    let hit = fts_tomb_is_deleted(p, sh, &mut sc.tomb, rowid, tomb_ret, d);
                    *tomb_ret -= self_b;
                    hit?
                } else {
                    false
                };
                let has_pos = pos_len > 0;
                if !dead && has_pos {
                    let self_b = fts_sc_bytes(sc);
                    if self_b > MAX_RETAINED
                        || *tomb_ret > MAX_RETAINED - self_b
                        || pos_len > MAX_RETAINED - *tomb_ret - self_b
                    {
                        return Err(Error::ResourceLimit);
                    }
                }
                fts_dr_bytes(
                    p,
                    sh,
                    &mut sc.dr,
                    pos_len,
                    !dead && has_pos,
                    &mut sc.poslist,
                    d,
                )?;
                if dead {
                    continue;
                }
                sc.rowid = rowid;
                sc.delete = is_del;
                sc.has_pos = has_pos;
                return Ok(());
            }
            sc.in_term = false;
            if sc.dr.pg != sc.start_pg {
                sc.ti = 0;
                sc.cur_term.clear();
            } else {
                sc.ti += 1;
            }
        }
        while sc.ti >= sc.dr.page.offs.len() as u64 {
            if sc.dr.pg >= sc.dr.pgno_last {
                sc.done = true;
                sc.poslist = Vec::new();
                sc.cur_term = Vec::new();
                sc.dr.page.bytes = Vec::new();
                fts_tomb_cache_release(&mut sc.tomb, tomb_ret);
                return Ok(());
            }
            sc.dr.pg += 1;
            sc.dr.page = fts_load_leaf(p, sh, sc.dr.segid, sc.dr.pg, d)?;
            sc.ti = 0;
            sc.cur_term.clear();
        }
        let (doc_start, next_off) = {
            let ti = sc.ti;
            fts_decode_term_hdr(&sc.dr.page, ti, &mut sc.cur_term)
        }?;
        sc.start_pg = sc.dr.pg;
        sc.dr.pos = doc_start;
        sc.dr.end = next_off;
        sc.dr.can_continue =
            sc.ti + 1 == sc.dr.page.offs.len() as u64 && sc.dr.pg < sc.dr.pgno_last;
        sc.dr.on_cont = false;
        sc.dr.cont_roff = 0;
        sc.first_row = true;
        sc.prev_rowid = 0;
        sc.in_term = true;
    }
}

pub fn fts_sc_open(
    p: &mut Pager,
    sh: &FtsShadows,
    seg: FtsSeg,
    rank: u32,
    tomb_ret: &mut u64,
    d: &mut Decode,
) -> Result<FtsSegCursor, Error> {
    if seg.pgno_first == 0 || seg.pgno_first > seg.pgno_last {
        return Ok(FtsSegCursor {
            dr: FtsDocReader {
                segid: seg.segid,
                pgno_last: seg.pgno_last,
                pg: seg.pgno_first,
                page: FtsLeafPage {
                    bytes: Vec::new(),
                    roff: 0,
                    sz: 0,
                    offs: Vec::new(),
                },
                pos: 0,
                end: 0,
                can_continue: false,
                on_cont: false,
                cont_roff: 0,
            },
            tomb: fts_tomb_cache_new(seg),
            ti: 0,
            cur_term: Vec::new(),
            in_term: false,
            start_pg: 0,
            first_row: true,
            prev_rowid: 0,
            rank,
            done: true,
            rowid: 0,
            delete: false,
            has_pos: false,
            poslist: Vec::new(),
        });
    }
    let page = fts_load_leaf(p, sh, seg.segid, seg.pgno_first, d)?;
    let mut sc = FtsSegCursor {
        dr: FtsDocReader {
            segid: seg.segid,
            pgno_last: seg.pgno_last,
            pg: seg.pgno_first,
            page,
            pos: 0,
            end: 0,
            can_continue: false,
            on_cont: false,
            cont_roff: 0,
        },
        tomb: fts_tomb_cache_new(seg),
        ti: 0,
        cur_term: Vec::new(),
        in_term: false,
        start_pg: seg.pgno_first,
        first_row: true,
        prev_rowid: 0,
        rank,
        done: false,
        rowid: 0,
        delete: false,
        has_pos: false,
        poslist: Vec::new(),
    };
    fts_sc_next(p, sh, &mut sc, tomb_ret, d)?;
    Ok(sc)
}

pub fn fts_sc_bytes(sc: &FtsSegCursor) -> u64 {
    if sc.done {
        return 0;
    }
    sc.dr.page.bytes.len() as u64 + sc.cur_term.len() as u64 + sc.poslist.len() as u64
}

pub fn fts_cursors_bytes(cursors: &[FtsSegCursor], skip: u64) -> Result<u64, Error> {
    let mut total: u64 = 0;
    let mut i: u64 = 0;
    while i < cursors.len() as u64 {
        if i != skip {
            charge(&mut total, fts_sc_bytes(&cursors[i as usize]))?;
        }
        i += 1;
    }
    Ok(total)
}

pub fn fts_sc_check_budget(cursors: &[FtsSegCursor], tomb_ret: u64) -> Result<(), Error> {
    let mut used = tomb_ret;
    charge(&mut used, fts_cursors_bytes(cursors, u64::MAX)?)?;
    if used > MAX_RETAINED {
        return Err(Error::ResourceLimit);
    };
    Ok(())
}

pub fn fts_sc_better(a: &FtsSegCursor, b: &FtsSegCursor) -> bool {
    match cmp_bytes(&a.cur_term, &b.cur_term) {
        Ordering::Less => true,
        Ordering::Greater => false,
        Ordering::Equal => {
            if a.rowid != b.rowid {
                a.rowid < b.rowid
            } else {
                a.rank < b.rank
            }
        }
    }
}

pub fn fts_stream_merge(
    p: &mut Pager,
    sh: &FtsShadows,
    new_id: u64,
    pgsz: u64,
    segs: &[FtsSeg],
    drop_tombstones: bool,
    tmp: &mut TreeWork,
) -> Result<u64, Error> {
    let mut tomb_ret: u64 = 0;
    let mut cursors = Vec::with_capacity(segs.len());
    let mut rank: u32 = 0;
    let mut k = segs.len() as u64;
    while k > 0 {
        k -= 1;
        let base = fts_cursors_bytes(&cursors, u64::MAX)?;
        let mut budget = tomb_ret;
        charge(&mut budget, base)?;
        let sc = fts_sc_open(p, sh, segs[k as usize], rank, &mut budget, &mut tmp.decode)?;
        tomb_ret = budget - base;
        if !sc.done {
            cursors.push(sc);
        }
        rank += 1;
    }
    fts_sc_check_budget(&cursors, tomb_ret)?;
    let mut pb = fts_pb_new(new_id, pgsz);
    let mut emitted = false;
    let mut has_out_term = false;
    let mut out_term: Vec<u8> = Vec::new();
    let mut out_prev_rowid: i64 = 0;
    loop {
        let mut best: Option<u64> = None;
        let mut ci: u64 = 0;
        while ci < cursors.len() as u64 {
            if !cursors[ci as usize].done {
                match best {
                    None => {
                        best = Some(ci);
                    }
                    Some(bi) => {
                        if fts_sc_better(&cursors[ci as usize], &cursors[bi as usize]) {
                            best = Some(ci);
                        }
                    }
                }
            }
            ci += 1;
        }
        let Some(bi) = best else {
            break;
        };
        let win_term = cursors[bi as usize].cur_term.clone();
        let win_rowid = cursors[bi as usize].rowid;
        let win_has_pos = cursors[bi as usize].has_pos;
        let win_pos = std::mem::take(&mut cursors[bi as usize].poslist);
        let mut saw_del = cursors[bi as usize].delete;
        let hold = win_term.len() as u64 + win_pos.len() as u64;
        let mut base_b = fts_cursors_bytes(&cursors, bi)?;
        charge(&mut base_b, hold)?;
        let mut budget_b = tomb_ret;
        charge(&mut budget_b, base_b)?;
        fts_sc_next(
            p,
            sh,
            &mut cursors[bi as usize],
            &mut budget_b,
            &mut tmp.decode,
        )?;
        tomb_ret = budget_b - base_b;
        let mut oi: u64 = 0;
        while oi < cursors.len() as u64 {
            if oi != bi
                && !cursors[oi as usize].done
                && cursors[oi as usize].rowid == win_rowid
                && matches!(
                    cmp_bytes(&cursors[oi as usize].cur_term, &win_term),
                    Ordering::Equal
                )
            {
                if cursors[oi as usize].delete {
                    saw_del = true;
                }
                let mut base_o = fts_cursors_bytes(&cursors, oi)?;
                charge(&mut base_o, hold)?;
                let mut budget_o = tomb_ret;
                charge(&mut budget_o, base_o)?;
                fts_sc_next(
                    p,
                    sh,
                    &mut cursors[oi as usize],
                    &mut budget_o,
                    &mut tmp.decode,
                )?;
                tomb_ret = budget_o - base_o;
            }
            oi += 1;
        }
        let mut chk = tomb_ret;
        charge(&mut chk, hold)?;
        fts_sc_check_budget(&cursors, chk)?;
        let emit_del = if !win_has_pos {
            if drop_tombstones {
                continue;
            }
            true
        } else {
            if drop_tombstones { false } else { saw_del }
        };
        let new_term = if !has_out_term {
            true
        } else {
            match cmp_bytes(&win_term, &out_term) {
                Ordering::Equal => {
                    if win_rowid <= out_prev_rowid {
                        return Err(Error::Corrupt);
                    }
                    false
                }
                Ordering::Greater => true,
                Ordering::Less => return Err(Error::Corrupt),
            }
        };
        if new_term {
            let sz_del = ((win_pos.len() as u64) << 1u64) | (if emit_del { 1 } else { 0 });
            fts_pb_begin_term(p, sh, &mut pb, &win_term, win_rowid, sz_del, tmp)?;
            fts_pb_push_posting(p, sh, &mut pb, true, win_rowid, 0, emit_del, &win_pos, tmp)?;
            out_term = win_term;
            has_out_term = true;
        } else {
            fts_pb_push_posting(
                p,
                sh,
                &mut pb,
                false,
                win_rowid,
                out_prev_rowid,
                emit_del,
                &win_pos,
                tmp,
            )?;
        }
        out_prev_rowid = win_rowid;
        emitted = true;
    }
    if !emitted {
        return Ok(0);
    }
    if pb.buf.len() > 4 {
        fts_pb_flush(p, sh, &mut pb, false, tmp)?;
    }
    Ok(pb.pgno - 1)
}

pub fn fts_maybe_compact(
    p: &mut Pager,
    sh: &FtsShadows,
    pgsz: u64,
    st: &mut FtsStruct,
    tmp: &mut TreeWork,
) -> Result<(), Error> {
    let mut lvl: u64 = 0;
    while lvl < st.levels.len() as u64 {
        let nm = st.levels[lvl as usize].n_merge;
        let ns = st.levels[lvl as usize].segs.len() as u64;
        let has_out = lvl > 0 && st.levels[(lvl - 1) as usize].n_merge > 0;
        let avail = if has_out && ns > 0 { ns - 1 } else { ns };
        if (has_out && ns == 0) || avail <= nm || avail - nm < FTS_MERGE_FANIN {
            lvl += 1;
            continue;
        }
        if nm == 0 && lvl + 1 == st.levels.len() as u64 && st.levels.len() >= 64 {
            lvl += 1;
            continue;
        }
        let end = nm + FTS_MERGE_FANIN;
        let drop_tomb = nm == 0 && lvl + 1 == st.levels.len() as u64;
        let new_id = fts_next_segid(st)?;
        let pg_last = fts_stream_merge(
            p,
            sh,
            new_id,
            pgsz,
            &(&st.levels[lvl as usize].segs)[nm as usize..end as usize],
            drop_tomb,
            tmp,
        )?;
        let mut new_orig1 = if st.is_v2 {
            st.levels[lvl as usize].segs[nm as usize].origin1
        } else {
            0
        };
        let mut new_orig2 = if st.is_v2 {
            st.levels[lvl as usize].segs[nm as usize].origin2
        } else {
            0
        };
        let mut new_entries: u64 = 0;
        let mut d_i = nm;
        while d_i < end {
            let old_seg = st.levels[lvl as usize].segs[d_i as usize];
            if st.is_v2 {
                if old_seg.origin1 < new_orig1 {
                    new_orig1 = old_seg.origin1;
                }
                if old_seg.origin2 > new_orig2 {
                    new_orig2 = old_seg.origin2;
                }
                if old_seg.n_entry > old_seg.n_entry_tombstone {
                    let live = old_seg.n_entry - old_seg.n_entry_tombstone;
                    if live > u64::MAX - new_entries {
                        return Err(Error::Corrupt);
                    }
                    new_entries += live;
                }
            }
            fts_del_seg_data(p, sh, old_seg, tmp)?;
            d_i += 1;
        }
        let merged_seg = FtsSeg {
            segid: new_id,
            pgno_first: 1,
            pgno_last: pg_last,
            origin1: new_orig1,
            origin2: new_orig2,
            n_entry: new_entries,
            n_pg_tombstone: 0,
            n_entry_tombstone: 0,
        };
        let mut kept = Vec::with_capacity((ns - (end - nm) + 1) as usize);
        let mut ki: u64 = 0;
        while ki < nm {
            kept.push(st.levels[lvl as usize].segs[ki as usize]);
            ki += 1;
        }
        if nm > 0 && pg_last > 0 {
            kept.push(merged_seg);
        }
        let mut ti = end;
        while ti < ns {
            kept.push(st.levels[lvl as usize].segs[ti as usize]);
            ti += 1;
        }
        st.levels[lvl as usize].segs = kept;
        st.cookie = st.cookie.wrapping_add(1);
        if nm == 0 && pg_last > 0 {
            if lvl + 1 == st.levels.len() as u64 {
                st.levels.push(FtsLevel {
                    n_merge: 0,
                    segs: Vec::new(),
                });
            }
            st.levels[(lvl + 1) as usize].segs.push(merged_seg);
        }
    }
    while !st.levels.is_empty() {
        let last = st.levels.len() as u64 - 1;
        let is_merge_target = last > 0 && st.levels[(last - 1) as usize].n_merge > 0;
        if !is_merge_target
            && st.levels[last as usize].n_merge == 0
            && st.levels[last as usize].segs.is_empty()
        {
            st.levels.truncate(last as usize);
        } else {
            break;
        }
    }
    Ok(())
}

pub fn fts_append_terms(
    p: &mut Pager,
    sh: &FtsShadows,
    cfg: FtsConfig,
    terms: &FtsTerms,
    tmp: &mut TreeWork,
) -> Result<(), Error> {
    if terms.posts.is_empty() {
        return Ok(());
    }
    let mut st = fts_read_struct(p, sh, &mut tmp.decode)?;
    if st.levels.is_empty() {
        st.levels.push(FtsLevel {
            n_merge: 0,
            segs: Vec::new(),
        });
    }
    let segid = fts_next_segid(&st)?;
    let pg_last = fts_write_seg(p, sh, segid, cfg.pgsz, terms, tmp)?;
    let seg = if st.is_v2 {
        let orig = st.origin_cntr;
        if orig > i64::MAX as u64 {
            return Err(Error::Full);
        }
        st.origin_cntr = orig + 1;
        FtsSeg {
            segid,
            pgno_first: 1,
            pgno_last: pg_last,
            origin1: orig,
            origin2: orig,
            n_entry: 1,
            n_pg_tombstone: 0,
            n_entry_tombstone: 0,
        }
    } else {
        FtsSeg {
            segid,
            pgno_first: 1,
            pgno_last: pg_last,
            origin1: 0,
            origin2: 0,
            n_pg_tombstone: 0,
            n_entry_tombstone: 0,
            n_entry: 0,
        }
    };
    st.levels[0].segs.push(seg);
    st.n_write = st.n_write.wrapping_add(pg_last);
    fts_maybe_compact(p, sh, cfg.pgsz, &mut st, tmp)?;
    let mut total: u64 = 0;
    for lvl in st.levels.iter() {
        total += lvl.segs.len() as u64;
    }
    if total > FTS_MAX_SEGMENTS {
        return Err(Error::Full);
    }
    fts_write_struct(p, sh, &st, tmp)
}

/// Record a tombstone for `rowid` in every V2 segment whose origin range covers
/// `origin`, matching `sqlite3Fts5IndexContentlessDelete`.
pub fn fts_contentless_delete_origin(
    p: &mut Pager,
    sh: &FtsShadows,
    cfg: FtsConfig,
    origin: u64,
    rowid: i64,
    tmp: &mut TreeWork,
) -> Result<(), Error> {
    let mut st = fts_read_struct(p, sh, &mut tmp.decode)?;
    if !st.is_v2 {
        return Err(Error::Corrupt);
    }
    let mut found = false;
    let mut added: u64 = 0;
    let mut li = st.levels.len() as u64;
    while li > 0 {
        li -= 1;
        let mut si = st.levels[li as usize].segs.len() as u64;
        while si > 0 {
            si -= 1;
            let mut seg = st.levels[li as usize].segs[si as usize];
            if seg.origin1 <= origin && origin <= seg.origin2 {
                if !found {
                    seg.n_entry_tombstone = seg.n_entry_tombstone.wrapping_add(1);
                    found = true;
                }
                let _ = fts_tomb_add(p, sh, &mut seg, cfg.pgsz, rowid, tmp)?;
                st.levels[li as usize].segs[si as usize] = seg;
                added += 1;
            }
        }
    }
    if added > 0 {
        st.n_write = st.n_write.wrapping_add(added);
        fts_write_struct(p, sh, &st, tmp)?;
    };
    Ok(())
}
