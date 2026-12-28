use crate::*;

/// Validate a non-partial 1-column ascending BINARY/INT secondary index against
/// its rowid primary table in lockstep without materializing unindexed columns
/// or sorting, returning `true` only when every primary row is wholly local with
/// canonical serial encoding, strictly ascending in index order (matching SQLite
/// storage-class order `INT < TEXT`), and byte-identical to the matching index
/// entry (with identical row counts). Returns `false` on any overflow, NULL,
/// REAL/BLOB, non-canonical integer, short/wide header, duplicate/out-of-order
/// key, or mismatch so `mu_certify` runs the full sort-based verification.
pub fn mu_certify_lockstep_fast(
    p: &mut Pager,
    t: &Table,
    primary: &TreeSpec,
    ix: &TreeSpec,
    tmp: &mut TreeWork,
) -> Result<bool, Error> {
    if !p.fast_paths || matches!(p.phase, Phase::Poisoned) || !t.generated.is_empty() {
        return Ok(false);
    }
    if !matches!(primary.kind, TreeKind::Rowids(_))
        || !matches!(ix.kind, TreeKind::Secondary(_))
        || ix.partial.is_some()
    {
        return Ok(false);
    }
    if ix.slots.len() != 2 || ix.order.len() != 2 || primary.slots.is_empty() {
        return Ok(false);
    }
    let Field::Column(col) = ix.slots[0] else {
        return Ok(false);
    };
    if !matches!(ix.slots[1], Field::Rowid) {
        return Ok(false);
    }
    if col.raw as u64 >= t.cols.len() as u64
        || t.rowid_alias == Some(col.raw)
        || t.cols[col.raw as usize].generated
    {
        return Ok(false);
    }
    if matches!(t.cols[col.raw as usize].affinity, Affinity::Real) {
        return Ok(false);
    }
    let o0 = ix.order[0];
    let o1 = ix.order[1];
    if o0.field != 0
        || !matches!(o0.direction, Direction::Asc)
        || !matches!(o0.coll, Collation::Binary)
    {
        return Ok(false);
    }
    if o1.field != 1 || !matches!(o1.direction, Direction::Asc) {
        return Ok(false);
    }
    let Some(f_u32) = fd_field(primary, col.raw) else {
        return Ok(false);
    };
    let f = f_u32 as u64;
    let n_pri = primary.slots.len() as u64;
    if f >= n_pri {
        return Ok(false);
    }
    let mut col_hits = 0u64;
    for &s in primary.slots.iter() {
        match s {
            Field::Column(c) => {
                if c.raw as u64 >= t.cols.len() as u64 {
                    return Ok(false);
                }
                if c.raw == col.raw {
                    col_hits = col_hits.wrapping_add(1);
                    if col_hits > 1 {
                        return Ok(false);
                    }
                }
            }
            Field::Rowid => return Ok(false),
            Field::NullAlias => {}
        }
    }
    let g = p.pool.geometry;
    if !valid_geometry(g) || g.usable > MAX_PAGE_SIZE || n_pri > 256 {
        return Ok(false);
    }
    let u = g.usable;
    let max_pri = if u >= 35 {
        u.wrapping_sub(35)
    } else {
        return Ok(false);
    };
    let max_ix = tr_index_max_local(g);
    if max_ix == 0 {
        return Ok(false);
    }
    let mark = seek_mark(p);
    let mut prev_txt = Bytes::new();
    let result: Result<_, Error> = (|| {
        let mut src = open_cursor(p, primary, VisibilityAt::Current, Direction::Asc);
        let mut index = open_cursor(p, ix, VisibilityAt::Current, Direction::Asc);
        let mut pat = first(p, primary, &mut src)?;
        let mut iat = first(p, ix, &mut index)?;
        let mut has_prev = false;
        let mut prev_is_text = false;
        let mut prev_i = 0i64;
        let mut ok = true;
        while let Some(ppos) = pat {
            let Some(ipos) = iat else {
                ok = false;
                break;
            };
            if ppos.page.raw == ipos.page.raw || ppos.height != 0 {
                ok = false;
                break;
            }
            let pt = fetch(p, ppos.page, VisibilityAt::Current, ReadHint::Seek)?;
            let it = fetch(p, ipos.page, VisibilityAt::Current, ReadHint::Seek)?;
            if !tr_ticket_live(p, pt, ppos.page) || pt.slot.raw == it.slot.raw {
                ok = false;
                break;
            }
            let mut ps = ppos.slot.raw;
            let mut islot = ipos.slot.raw;
            let mut pcount = 0u32;
            let mut ix_limit = 0u32;
            let mut page_ok = true;
            {
                let ppage = slot_bytes(&p.pool, pt.slot);
                let ipage = slot_bytes(&p.pool, it.slot);
                if u > ppage.len() as u64 || u > ipage.len() as u64 {
                    page_ok = false;
                } else {
                    let pnode = tr_table_head(ppage, ppos.page, g, primary)?;
                    let inode = tr_index_head(ipage, ipos.page, g, ix)?;
                    if !matches!(pnode.kind, NodeKind::TableLeaf) {
                        page_ok = false;
                    } else {
                        let is_branch = matches!(inode.kind, NodeKind::IndexBranch);
                        if (ipos.height == 0 && is_branch) || (ipos.height != 0 && !is_branch) {
                            page_ok = false;
                        } else {
                            pcount = pnode.count;
                            ix_limit = if is_branch {
                                islot.wrapping_add(1)
                            } else {
                                inode.count
                            };
                            if pcount == 0
                                || ps >= pcount
                                || islot >= inode.count
                                || islot >= ix_limit
                            {
                                page_ok = false;
                            }
                            let pbytes = &ppage[..u as usize];
                            let ibytes = &ipage[..u as usize];
                            let (pfirst, pcontent) = (pnode.first as u64, pnode.content as u64);
                            let (ifirst, icontent) = (inode.first as u64, inode.content as u64);
                            let (mut prev_in_page, mut prev_poff, mut prev_plen) =
                                (false, 0u64, 0u64);
                            let (
                                mut c_valid,
                                mut c_ptot,
                                mut c_hdr8,
                                mut c_hmask,
                                mut c_ty,
                                mut c_off,
                                mut c_w,
                            ) = (false, 0u64, 0u64, 0u64, 0u64, 0u64, 0u64);
                            while page_ok && ps < pcount && islot < ix_limit {
                                let poff =
                                    load_u16_be(pbytes, pfirst.wrapping_add((ps as u64) << 1))
                                        as u64;
                                if poff < pcontent || poff.wrapping_add(3) > u {
                                    page_ok = false;
                                    break;
                                }
                                let (ptot, p1) = if pbytes[poff as usize] < 0x80 {
                                    (pbytes[poff as usize] as u64, poff.wrapping_add(1))
                                } else {
                                    page_varint(pbytes, poff)
                                };
                                if p1 == 0 || p1 >= u || ptot < 2 || ptot > max_pri {
                                    page_ok = false;
                                    break;
                                }
                                let rb0 = pbytes[p1 as usize] as u64;
                                let (rid_raw, pbody) = if rb0 < 0x80 {
                                    (rb0, p1.wrapping_add(1))
                                } else if p1.wrapping_add(1) < u
                                    && pbytes[p1.wrapping_add(1) as usize] < 0x80
                                {
                                    (
                                        ((rb0 & 0x7f) << 7u64)
                                            | pbytes[p1.wrapping_add(1) as usize] as u64,
                                        p1.wrapping_add(2),
                                    )
                                } else if p1.wrapping_add(2) < u
                                    && pbytes[p1.wrapping_add(2) as usize] < 0x80
                                {
                                    (
                                        ((rb0 & 0x7f) << 14u64)
                                            | ((pbytes[p1.wrapping_add(1) as usize] as u64 & 0x7f)
                                                << 7u64)
                                            | pbytes[p1.wrapping_add(2) as usize] as u64,
                                        p1.wrapping_add(3),
                                    )
                                } else {
                                    page_varint(pbytes, p1)
                                };
                                if pbody == 0 || pbody > u || ptot > u.wrapping_sub(pbody) {
                                    page_ok = false;
                                    break;
                                }
                                let rid = rid_raw as i64;
                                let (mut col_ty, mut col_off, mut col_w) = (0u64, 0u64, 0u64);
                                let phlen = n_pri.wrapping_add(1);
                                if c_valid
                                    && ptot == c_ptot
                                    && phlen <= 8
                                    && pbody.wrapping_add(8) <= u
                                    && (load_u64_le(pbytes, pbody) & c_hmask) == c_hdr8
                                {
                                    col_ty = c_ty;
                                    col_off = c_off;
                                    col_w = c_w;
                                } else {
                                    let phb = pbytes[pbody as usize];
                                    if phb < 2 || phb >= 0x80 || phb as u64 != phlen || phlen > ptot
                                    {
                                        page_ok = false;
                                        break;
                                    }
                                    let (mut acc, mut k, mut hdr_ok) = (phlen, 0u64, true);
                                    while k < n_pri {
                                        let sb =
                                            pbytes[pbody.wrapping_add(1).wrapping_add(k) as usize];
                                        if sb >= 0x80 || sb == 10 || sb == 11 {
                                            hdr_ok = false;
                                            break;
                                        }
                                        let wk = fast_serial_len(sb);
                                        if wk > ptot.wrapping_sub(acc) {
                                            hdr_ok = false;
                                            break;
                                        }
                                        if k == f {
                                            col_ty = sb as u64;
                                            col_off = acc;
                                            col_w = wk;
                                        }
                                        acc = acc.wrapping_add(wk);
                                        k = k.wrapping_add(1);
                                    }
                                    if !hdr_ok || acc != ptot {
                                        page_ok = false;
                                        break;
                                    }
                                    if phlen <= 8 && pbody.wrapping_add(8) <= u {
                                        c_hmask = if phlen == 8 {
                                            u64::MAX
                                        } else {
                                            1u64.wrapping_shl((phlen << 3) as u32).wrapping_sub(1)
                                        };
                                        c_hdr8 = load_u64_le(pbytes, pbody) & c_hmask;
                                        c_ptot = ptot;
                                        c_ty = col_ty;
                                        c_off = col_off;
                                        c_w = col_w;
                                        c_valid = true;
                                    }
                                }
                                let is_int = col_ty >= 1 && col_ty <= 9 && col_ty != 7;
                                let is_txt = col_ty >= 13 && (col_ty & 1) == 1;
                                if !is_int && !is_txt {
                                    page_ok = false;
                                    break;
                                }
                                let ioff =
                                    load_u16_be(ibytes, ifirst.wrapping_add((islot as u64) << 1))
                                        as u64;
                                if ioff < icontent || ioff.wrapping_add(3) > u {
                                    page_ok = false;
                                    break;
                                }
                                let istart = if is_branch {
                                    if ioff.wrapping_add(5) > u {
                                        page_ok = false;
                                        break;
                                    }
                                    ioff.wrapping_add(4)
                                } else {
                                    ioff
                                };
                                let (itot, ibody) = if ibytes[istart as usize] < 0x80 {
                                    (ibytes[istart as usize] as u64, istart.wrapping_add(1))
                                } else {
                                    page_varint(ibytes, istart)
                                };
                                if ibody == 0
                                    || ibody > u
                                    || itot < 3
                                    || itot > max_ix
                                    || itot > u.wrapping_sub(ibody)
                                {
                                    page_ok = false;
                                    break;
                                }
                                let rid_ty = serial_int(rid);
                                let rid_w = serial_width_1b(rid_ty as u8);
                                if itot != 3u64.wrapping_add(col_w).wrapping_add(rid_w)
                                    || ibytes[ibody as usize] != 3
                                    || ibytes[ibody.wrapping_add(1) as usize] != col_ty as u8
                                    || ibytes[ibody.wrapping_add(2) as usize] != rid_ty as u8
                                {
                                    page_ok = false;
                                    break;
                                }
                                let irid = page_int_inline(
                                    ibytes,
                                    ibody.wrapping_add(3).wrapping_add(col_w),
                                    rid_ty as u8,
                                    rid_w,
                                );
                                if irid != rid {
                                    page_ok = false;
                                    break;
                                }
                                if is_int {
                                    let cur_i = page_int_inline(
                                        pbytes,
                                        pbody.wrapping_add(col_off),
                                        col_ty as u8,
                                        col_w,
                                    );
                                    if serial_int(cur_i) != col_ty {
                                        page_ok = false;
                                        break;
                                    }
                                    let icur = page_int_inline(
                                        ibytes,
                                        ibody.wrapping_add(3),
                                        col_ty as u8,
                                        col_w,
                                    );
                                    if icur != cur_i {
                                        page_ok = false;
                                        break;
                                    }
                                    if has_prev && (prev_is_text || cur_i <= prev_i) {
                                        page_ok = false;
                                        break;
                                    }
                                    has_prev = true;
                                    prev_is_text = false;
                                    prev_i = cur_i;
                                    prev_in_page = false;
                                } else {
                                    let (coff, ioff3) =
                                        (pbody.wrapping_add(col_off), ibody.wrapping_add(3));
                                    if col_w >= 8 && col_w <= 16 {
                                        let tail = col_w.wrapping_sub(8);
                                        let (a0, at) = (
                                            load_u64_be(pbytes, coff),
                                            load_u64_be(pbytes, coff.wrapping_add(tail)),
                                        );
                                        if a0 != load_u64_be(ibytes, ioff3)
                                            || at != load_u64_be(ibytes, ioff3.wrapping_add(tail))
                                        {
                                            page_ok = false;
                                            break;
                                        }
                                        if has_prev && prev_is_text {
                                            if prev_in_page && prev_plen == col_w {
                                                let b0 = load_u64_be(pbytes, prev_poff);
                                                if a0 < b0
                                                    || (a0 == b0
                                                        && at
                                                            <= load_u64_be(
                                                                pbytes,
                                                                prev_poff.wrapping_add(tail),
                                                            ))
                                                {
                                                    page_ok = false;
                                                    break;
                                                }
                                            } else {
                                                let psl = if prev_in_page {
                                                    &pbytes[prev_poff as usize
                                                        ..prev_poff.wrapping_add(prev_plen)
                                                            as usize]
                                                } else {
                                                    &prev_txt
                                                };
                                                if !matches!(
                                                    cmp_bytes(
                                                        &pbytes[coff as usize
                                                            ..coff.wrapping_add(col_w) as usize],
                                                        psl
                                                    ),
                                                    Ordering::Greater
                                                ) {
                                                    page_ok = false;
                                                    break;
                                                }
                                            }
                                        }
                                    } else if col_w >= 4 && col_w < 8 {
                                        let tail = col_w.wrapping_sub(4);
                                        let a64 = ((load_u32_be(pbytes, coff) as u64) << 32)
                                            | load_u32_be(pbytes, coff.wrapping_add(tail)) as u64;
                                        let i64v = ((load_u32_be(ibytes, ioff3) as u64) << 32)
                                            | load_u32_be(ibytes, ioff3.wrapping_add(tail)) as u64;
                                        if a64 != i64v {
                                            page_ok = false;
                                            break;
                                        }
                                        if has_prev && prev_is_text {
                                            if prev_in_page && prev_plen == col_w {
                                                let b64 = ((load_u32_be(pbytes, prev_poff) as u64)
                                                    << 32)
                                                    | load_u32_be(
                                                        pbytes,
                                                        prev_poff.wrapping_add(tail),
                                                    )
                                                        as u64;
                                                if a64 <= b64 {
                                                    page_ok = false;
                                                    break;
                                                }
                                            } else {
                                                let psl = if prev_in_page {
                                                    &pbytes[prev_poff as usize
                                                        ..prev_poff.wrapping_add(prev_plen)
                                                            as usize]
                                                } else {
                                                    &prev_txt
                                                };
                                                if !matches!(
                                                    cmp_bytes(
                                                        &pbytes[coff as usize
                                                            ..coff.wrapping_add(col_w) as usize],
                                                        psl
                                                    ),
                                                    Ordering::Greater
                                                ) {
                                                    page_ok = false;
                                                    break;
                                                }
                                            }
                                        }
                                    } else {
                                        let cur_txt = &pbytes
                                            [coff as usize..coff.wrapping_add(col_w) as usize];
                                        if !matches!(
                                            cmp_bytes(
                                                cur_txt,
                                                &ibytes[ioff3 as usize
                                                    ..ioff3.wrapping_add(col_w) as usize]
                                            ),
                                            Ordering::Equal
                                        ) {
                                            page_ok = false;
                                            break;
                                        }
                                        if has_prev && prev_is_text {
                                            let psl = if prev_in_page {
                                                &pbytes[prev_poff as usize
                                                    ..prev_poff.wrapping_add(prev_plen) as usize]
                                            } else {
                                                &prev_txt
                                            };
                                            if !matches!(cmp_bytes(cur_txt, psl), Ordering::Greater)
                                            {
                                                page_ok = false;
                                                break;
                                            }
                                        }
                                    }
                                    has_prev = true;
                                    prev_is_text = true;
                                    prev_in_page = true;
                                    prev_poff = coff;
                                    prev_plen = col_w;
                                }
                                ps = ps.wrapping_add(1);
                                islot = islot.wrapping_add(1);
                            }
                            if page_ok && prev_in_page && prev_is_text {
                                prev_txt.clear();
                                prev_txt.push_bytes(
                                    &pbytes[prev_poff as usize
                                        ..prev_poff.wrapping_add(prev_plen) as usize],
                                );
                            }
                        }
                    }
                }
            }
            if !page_ok {
                ok = false;
                break;
            }
            if src.path.is_empty() || index.path.is_empty() {
                ok = false;
                break;
            }
            if ps == pcount {
                let last_p = ps.wrapping_sub(1);
                let last = (src.path.len() as u64).wrapping_sub(1) as usize;
                src.path[last].child = last_p;
                src.here = Some(Place {
                    page: ppos.page,
                    slot: CellId { raw: last_p },
                    side: Side::At,
                    height: 0,
                    revision: p.mutation,
                });
                pat = advance(p, primary, &mut src, &mut tmp.decode)?;
            } else {
                let next_p = Place {
                    page: ppos.page,
                    slot: CellId { raw: ps },
                    side: Side::At,
                    height: 0,
                    revision: p.mutation,
                };
                let last = (src.path.len() as u64).wrapping_sub(1) as usize;
                src.path[last].child = ps;
                src.here = Some(next_p);
                pat = Some(next_p);
            }
            if islot == ix_limit {
                let last_i = islot.wrapping_sub(1);
                let last = (index.path.len() as u64).wrapping_sub(1) as usize;
                index.path[last].child = last_i;
                index.here = Some(Place {
                    page: ipos.page,
                    slot: CellId { raw: last_i },
                    side: Side::At,
                    height: ipos.height,
                    revision: p.mutation,
                });
                iat = advance(p, ix, &mut index, &mut tmp.decode)?;
            } else {
                let next_i = Place {
                    page: ipos.page,
                    slot: CellId { raw: islot },
                    side: Side::At,
                    height: 0,
                    revision: p.mutation,
                };
                let last = (index.path.len() as u64).wrapping_sub(1) as usize;
                index.path[last].child = islot;
                index.here = Some(next_i);
                iat = Some(next_i);
            }
        }
        if ok && iat.is_none() {
            return Ok(true);
        }
        seek_undo(p, mark);
        Ok(false)
    })();
    if result.is_err() {
        seek_undo(p, mark);
    }
    result
}

/// Whether a clustered (WITHOUT ROWID) primary tree repeats a column in its
/// primary-key prefix (for example under distinct collations).
pub fn mu_has_dup_pk(primary: &TreeSpec) -> Result<bool, Error> {
    if !matches!(primary.kind, TreeKind::Clustered(_)) {
        return Ok(false);
    }
    let n = primary.order.len() as u64;
    if n > primary.slots.len() as u64 {
        return Err(Error::Corrupt);
    }
    for i in 0..n {
        let Field::Column(ci) = primary.slots[i as usize] else {
            continue;
        };
        for j in (i + 1)..n {
            if let Field::Column(cj) = primary.slots[j as usize]
                && ci == cj
            {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

/// Certify a structurally verified secondary index `ix` (already proven
/// strictly ordered with `expected_entries` entries by `proof_walk_live`)
/// against its verified primary table using extra memory independent of row
/// count (bounded by row/key size and existing page-claim metadata) and zero
/// sort-spool I/O, matching SQLite's probe-and-count integrity check.
pub fn mu_certify_verified(
    p: &mut Pager,
    cat: &Catalog,
    table: TableId,
    ix: &TreeSpec,
    expected_entries: u64,
    tmp: &mut TreeWork,
) -> Result<(), Error> {
    let primary = &cat.trees[cat.tables[table.raw as usize].primary.raw as usize];
    let t = &cat.schema.tables[table.raw as usize];
    if mu_certify_lockstep_fast(p, t, primary, ix, tmp)? {
        return Ok(());
    }
    if ix.order.is_empty() {
        return Err(Error::Corrupt);
    }
    let check_pk = mu_has_dup_pk(primary)?;
    let pk_len = primary.order.len() as u64;
    let pk_terms = pk_len as u32;
    let defaults = ss_defaults_at(t, p.sql.now_ns)?;
    let mut src = open_cursor(p, primary, VisibilityAt::Current, Direction::Asc);
    let mut idx = open_cursor(p, ix, VisibilityAt::Current, Direction::Asc);
    let mut count: u64 = 0;
    let mut pbuf = Bytes::new();
    let mut at = first(p, primary, &mut src)?;
    while let Some(pos) = at {
        let row = mu_at(p, primary, t, &defaults, &src, pos, &mut tmp.decode)?;
        if check_pk {
            // `ss_row_values` keeps the last slot per column; confirm the
            // re-encoded PK still matches so probing stays injective.
            encode_record_into(&row, &(&primary.slots)[..pk_len as usize], &mut tmp.out)?;
            let expected_pk = &tmp.out.bytes;
            let actual_pk = &tmp.decode.bytes;
            let ord = compare_split(
                primary,
                actual_pk,
                expected_pk,
                pk_terms,
                &mut tmp.decode.left,
                &mut tmp.decode.right,
            )?;
            if !matches!(ord, Ordering::Equal) {
                return Err(Error::Corrupt);
            }
        }
        if partial_match(ix, t, &row, &mut pbuf)? {
            encode_record_into(&row, &ix.slots, &mut tmp.out)?;
            mu_require_at(p, t, ix, &mut idx, &tmp.out.bytes, &mut tmp.decode)?;
            count += 1;
        }
        at = advance(p, primary, &mut src, &mut tmp.decode)?;
    }
    if count != expected_entries {
        return Err(Error::Corrupt);
    };
    Ok(())
}

// Amortize unproved UNIQUE misses in a batch. One bounded external sort
// projects the primary; the second cursor includes promoted records. No
// certificate is issued for equal counts alone or for a matching checksum.
pub fn mu_certify(
    p: &mut Pager,
    cat: &Catalog,
    table: TableId,
    ix: &TreeSpec,
    tmp: &mut TreeWork,
) -> Result<(), Error> {
    let primary = &cat.trees[cat.tables[table.raw as usize].primary.raw as usize];
    let t = &cat.schema.tables[table.raw as usize];
    if mu_certify_lockstep_fast(p, t, primary, ix, tmp)? {
        return Ok(());
    }
    let defaults = ss_defaults_at(t, p.sql.now_ns)?;
    let mut rows = sort_new(StreamKind::VerifyKeys);
    let start = p.work.spool_top;
    let mut src = open_cursor(p, primary, VisibilityAt::Current, Direction::Asc);
    let mut seq = 0u64;
    let mut pbuf = Bytes::new();
    let mut at = first(p, primary, &mut src)?;
    while let Some(pos) = at {
        let row = mu_at(p, primary, t, &defaults, &src, pos, &mut tmp.decode)?;
        if partial_match(ix, t, &row, &mut pbuf)? {
            encode_record_into(&row, &ix.slots, &mut tmp.out)?;
            sort_add(
                &mut p.work,
                &mut rows,
                cat,
                ix.id,
                ChangeKind::Add,
                seq,
                &tmp.out.bytes,
            )?;
            seq += 1;
        }
        at = advance(p, primary, &mut src, &mut tmp.decode)?;
    }
    sort_seal(&mut p.work, &mut rows, cat)?;
    let mut index = open_cursor(p, ix, VisibilityAt::Current, Direction::Asc);
    at = first(p, ix, &mut index)?;
    while let Some(item) = sort_next(&mut p.work, &mut rows, &mut tmp.out.bytes)? {
        let Some(pos) = at else {
            return Err(Error::Corrupt);
        };
        if item.tree != ix.id || seq == 0 {
            return Err(Error::Corrupt);
        }
        let data = payload_at(p, ix, &index, pos)?;
        load_payload(p, VisibilityAt::Current, data, &mut tmp.decode.bytes)?;
        if !mu_bytes(&tmp.out.bytes, &tmp.decode.bytes)
            && !mu_certify_entry_eq(
                t,
                ix,
                &tmp.out.bytes,
                &tmp.decode.bytes,
                &mut tmp.decode.left,
                &mut tmp.decode.right,
            )?
        {
            return Err(Error::Corrupt);
        }
        seq -= 1;
        at = advance(p, ix, &mut index, &mut tmp.decode)?;
    }
    if at.is_some() || seq != 0 {
        return Err(Error::Corrupt);
    }
    // Release just the completed sort, preserving the frozen input spool.
    rewind_spool(&mut p.work, start);
    Ok(())
}

pub fn mu_batch(
    p: &mut Pager,
    cat: &Catalog,
    table: TableId,
    indexes: IndexSet<'_>,
    facts: &mut Evidence,
    tmp: &mut TreeWork,
) -> Result<(), Error> {
    if cat.epoch != p.schema_epoch {
        return Err(Error::Corrupt);
    }
    if facts.trusted {
        return Ok(());
    }
    let trees = mu_indexes(&cat.tables[table.raw as usize], indexes);
    if trees.is_empty() {
        return Ok(());
    }
    for &tree in trees.iter() {
        let ix = &cat.trees[tree.raw as usize];
        if matches!(ix.unique, UniquePrefix::None) {
            continue;
        }
        mu_certify_index(p, cat, table, ix, facts, tmp)?;
    }
    Ok(())
}

// A structured, ordered index is not a membership certificate. If neither
// the exact epoch nor a zero integer bound proves a miss, inspect the table.
pub fn mu_verify_miss(
    p: &mut Pager,
    cat: &Catalog,
    table: TableId,
    ix: &TreeSpec,
    terms: u32,
    facts: &Evidence,
    row: &WriteRow,
    prefix: &[u8],
    d: &mut Decode,
) -> Result<(), Error> {
    let TreeKind::Secondary(_) = ix.kind else {
        return Err(Error::Corrupt);
    };
    if facts.trusted {
        return Ok(());
    }
    if mu_coverage_exact(cat, p, facts, ix) {
        return Ok(());
    }
    if let Field::Column(col) = ix.slots[0]
        && let OwnedVal::Int(n) = &row.vals[col.raw as usize]
        && class_bound(facts, table, col, *n) == Some(0)
    {
        return Ok(());
    }
    verify_prefix_miss(p, cat, table, ix, terms, prefix, d)
}

pub fn verify_prefix_miss(
    p: &mut Pager,
    cat: &Catalog,
    table: TableId,
    ix: &TreeSpec,
    terms: u32,
    prefix: &[u8],
    d: &mut Decode,
) -> Result<(), Error> {
    let primary = &cat.trees[cat.tables[table.raw as usize].primary.raw as usize];
    let t = &cat.schema.tables[table.raw as usize];
    let mut c = open_cursor(p, primary, VisibilityAt::Current, Direction::Asc);
    let defaults = ss_defaults_at(t, p.sql.now_ns)?;
    let mut bytes = Bytes::new();
    let mut pbuf = Bytes::new();
    let mut at = first(p, primary, &mut c)?;
    while let Some(pos) = at {
        let stored = mu_at(p, primary, t, &defaults, &c, pos, d)?;
        if partial_match(ix, t, &stored, &mut pbuf)? {
            put_record(
                &stored.vals,
                stored.id,
                &(&ix.slots)[..terms as u64 as usize],
                &mut bytes,
            )?;
            if matches!(
                compare_record(ix, &bytes, prefix, terms, d)?,
                Ordering::Equal
            ) {
                return Err(Error::Corrupt);
            }
        }
        at = advance(p, primary, &mut c, d)?;
    }
    Ok(())
}

pub fn mu_indexes<'a>(rules: &'a Rules, indexes: IndexSet<'a>) -> &'a [TreeId] {
    match indexes {
        IndexSet::All => &rules.secondaries,
        IndexSet::Selected(trees) => trees,
    }
}

pub fn mu_unique_hit(
    p: &mut Pager,
    cat: &Catalog,
    table: TableId,
    ix: &TreeSpec,
    facts: &Evidence,
    row: &WriteRow,
    d: &mut Decode,
    buf: &mut Bytes,
) -> Result<Option<WriteRow>, Error> {
    let primary = &cat.trees[cat.tables[table.raw as usize].primary.raw as usize];
    let t = &cat.schema.tables[table.raw as usize];
    let UniquePrefix::Terms(n) = ix.unique else {
        return Ok(None);
    };
    if n == 0 || n as u64 > ix.slots.len() as u64 {
        return Err(Error::Corrupt);
    }
    let mut pbuf = Bytes::new();
    if !partial_match(ix, t, row, &mut pbuf)? {
        return Ok(None);
    }
    let prefix = &(&ix.slots)[..n as u64 as usize];
    let nullable = 'find_1: {
        for &field in prefix.iter() {
            let Field::Column(col) = field else {
                return Err(Error::Corrupt);
            };
            if matches!(row.vals[col.raw as usize], OwnedVal::Null) {
                break 'find_1 true;
            }
        }
        false
    };
    if nullable {
        return Ok(None);
    }
    put_record(&row.vals, row.id, prefix, buf)?;
    if !mu_find(p, ix, Key::Record(buf, n), d)? {
        mu_verify_miss(p, cat, table, ix, n, facts, row, buf, d)?;
        return Ok(None);
    }
    buf.clear();
    buf.push_bytes(&d.bytes);
    let victim = mu_resolve(p, primary, t, ix, buf, d)?;
    Ok(Some(victim))
}

/// SQLite defers `STRICT` `TypeCheck` past the rowid `NotExists` probe on rowid
/// tables with no `CHECK` constraints or generated columns (matching `BEFORE`
/// triggers already run `strict_row` in `trigger/run.blood`). `OR REPLACE` stays
/// eager because a duplicate rowid becomes a victim rather than skipping or failing.
pub fn mu_defer_strict(t: &Table, rules: &Rules, primary: &TreeSpec, mode: Conflict) -> bool {
    mode != Conflict::Replace
        && !rules.strict.is_empty()
        && matches!(primary.kind, TreeKind::Rowids(_))
        && rules.checks.is_empty()
        && t.generated.is_empty()
}

/// Row-width and `NOT NULL` checks shared by `mu_accepts` and `mu_precheck_row`.
/// Callers that defer `strict_row` should go through `mu_precheck_row` so
/// `rules.strict.len()` stays guarded structurally.
pub fn mu_check_not_null(t: &Table, rules: &Rules, row: &WriteRow) -> Result<i32, Error> {
    if row.vals.len() != t.cols.len() {
        return Err(Error::Corrupt);
    }
    for i in 0..row.vals.len() as u64 {
        if rules.required[i as usize] && matches!(row.vals[i as usize], OwnedVal::Null) {
            return Ok(EXT_CONSTRAINT_NOTNULL);
        }
    }
    Ok(0)
}

/// Pre-checks a row before conflict probing. When `defer_strict` is true, enforces
/// `rules.strict.len() == row.vals.len()` structurally; callers must run `strict_row`
/// right after the primary rowid probe passes, before probing secondary unique indexes.
pub fn mu_precheck_row(
    p: &mut Pager,
    t: &Table,
    rules: &Rules,
    row: &WriteRow,
    defer_strict: bool,
) -> Result<i32, Error> {
    if defer_strict {
        if rules.strict.len() != row.vals.len() {
            return Err(Error::Corrupt);
        }
        mu_check_not_null(t, rules, row)
    } else {
        {
            let sql = live_sql(p);
            mu_accepts(p, t, rules, row, sql)
        }
    }
}

pub fn mu_check_row(
    p: &mut Pager,
    cat: &Catalog,
    table: TableId,
    indexes: IndexSet<'_>,
    facts: &Evidence,
    row: &WriteRow,
    old: Option<Key<'_>>,
    mode: Conflict,
    victims: &mut Vec<SavedKey>,
    buf: &mut Bytes,
) -> Result<Decision, Error> {
    let t = &cat.schema.tables[table.raw as usize];
    let rules = &cat.tables[table.raw as usize];
    let primary = &cat.trees[rules.primary.raw as usize];
    let defer_strict = mu_defer_strict(t, rules, primary, mode);
    let rej = mu_precheck_row(p, t, rules, row, defer_strict)?;
    if rej != 0 {
        if mode == Conflict::Ignore {
            p.err_ext = rej;
            return Ok(Decision::Skip);
        }
        fail_constraint(p, rej)?;
    }
    let mut d = decode_new();
    mu_locator(primary, row, buf)?;
    let key = mu_key(primary, buf)?;
    if !matches!(old, Some(own) if mu_same(primary, key, own, &mut d)?)
        && mu_find(p, primary, key, &mut d)?
    {
        let pk_ext = key_conflict_ext(cat, table, primary);
        if matches!(
            mu_conflict(p, pk_ext, primary, key, old, mode, victims, &mut d)?,
            Decision::Skip
        ) {
            return Ok(Decision::Skip);
        }
    }
    if defer_strict {
        strict_row(p, rules, row)?;
    }
    for &tree in mu_indexes(rules, indexes).iter() {
        let ix = &cat.trees[tree.raw as usize];
        let Some(victim) = mu_unique_hit(p, cat, table, ix, facts, row, &mut d, buf)? else {
            continue;
        };
        mu_locator(primary, &victim, buf)?;
        let ix_ext = key_conflict_ext(cat, table, ix);
        if matches!(
            mu_conflict(
                p,
                ix_ext,
                primary,
                mu_key(primary, buf)?,
                old,
                mode,
                victims,
                &mut d
            )?,
            Decision::Skip
        ) {
            return Ok(Decision::Skip);
        }
    }
    Ok(Decision::Apply)
}

pub fn check_change(
    p: &mut Pager,
    cat: &Catalog,
    table: TableId,
    indexes: IndexSet<'_>,
    facts: &Evidence,
    change: &RowChange,
    mode: Conflict,
    work: &mut StatementWork,
) -> Result<Decision, Error> {
    work.conflicts.clear();
    if cat.epoch != p.schema_epoch {
        return Err(Error::Corrupt);
    }
    match change {
        RowChange::Delete(_) => Ok(Decision::Apply),
        RowChange::Insert(row) => mu_check_row(
            p,
            cat,
            table,
            IndexSet::All,
            facts,
            row,
            None,
            mode,
            &mut work.conflicts,
            &mut work.val_buf.bytes,
        ),
        RowChange::Update(before, row) => {
            if mode == Conflict::Replace {
                return Err(Error::Unsupported);
            }
            let primary = &cat.trees[cat.tables[table.raw as usize].primary.raw as usize];
            mu_locator(primary, before, &mut work.key_buf.bytes)?;
            let old = mu_key(primary, &work.key_buf.bytes)?;
            mu_check_row(
                p,
                cat,
                table,
                indexes,
                facts,
                row,
                Some(old),
                mode,
                &mut work.conflicts,
                &mut work.val_buf.bytes,
            )
        }
    }
}

/// Fork a tracked histogram on its first write. NULL leaves it untouched; any
/// non-integer value or saturating/underflowing delta retires only that column.
pub fn mu_delta(committed: &[Classes], c: &mut WorkClass, row: &WriteRow, dir: ClassDeltaDir) {
    if !matches!(class_entry_kind(committed, &c.state), ClassSlotKind::Ready) {
        c.state = ClassEntry::Owned(ClassCounts::Unavailable);
        return;
    }
    match &row.vals[c.column.raw as usize] {
        OwnedVal::Null => {}
        OwnedVal::Int(n) => class_entry_apply(
            committed,
            &mut c.state,
            *n as u64 & (CLASS_BUCKETS - 1),
            dir,
        ),
        _ => {
            c.state = ClassEntry::Owned(ClassCounts::Unavailable);
        }
    }
}

pub fn mu_account(facts: &mut Evidence, table: TableId, row: &WriteRow, adding: bool) {
    // A write after schema invalidation or ROLLBACK TO cannot resurrect
    // the base at commit. Carry an explicitly empty working set instead.
    if matches!(facts.current, ClassWork::Unavailable) {
        facts.current = ClassWork::Active(Vec::new());
        return;
    }
    if let ClassWork::Active(cs) = &facts.current
        && cs.is_empty()
    {
        return;
    }
    if matches!(facts.current, ClassWork::Same) && facts.committed.is_empty() {
        return;
    }
    let dir = if adding {
        ClassDeltaDir::Add
    } else {
        ClassDeltaDir::Sub
    };
    if matches!(facts.current, ClassWork::Same) || matches!(facts.current, ClassWork::Delta(_)) {
        let pending = if let ClassWork::Delta(d) = &facts.current {
            *d
        } else {
            ClassDelta {
                entries: [0; 4],
                len: 0,
            }
        };
        let mut next = pending;
        let mask = CLASS_BUCKETS - 1;
        let mut ci = 0u64;
        let fallback = 'find_2: {
            for class in facts.committed.iter() {
                let idx = ci;
                ci += 1;
                if class.table != table || matches!(class.state, ClassCounts::Unavailable) {
                    continue;
                }
                if !matches!(class_counts_kind(&class.state), ClassSlotKind::Ready) {
                    break 'find_2 true;
                }
                let col = class.column.raw as u64;
                if col >= row.vals.len() as u64 {
                    break 'find_2 true;
                }
                match &row.vals[col as usize] {
                    OwnedVal::Null => continue,
                    OwnedVal::Int(n) => {
                        if !class_delta_record(&mut next, &class.state, idx, *n as u64 & mask, dir)
                        {
                            break 'find_2 true;
                        }
                    }
                    _ => break 'find_2 true,
                }
            }
            false
        };
        if !fallback {
            facts.current = if next.len > 0 {
                ClassWork::Delta(next)
            } else {
                ClassWork::Same
            };
            return;
        }
        facts.current = ClassWork::Active(materialize_class_deltas(&facts.committed, pending));
    }
    let held = std::mem::replace(&mut facts.current, ClassWork::Unavailable);
    match held {
        ClassWork::Active(mut classes) => {
            let committed = &facts.committed;
            for class in classes.iter_mut() {
                if class.table != table {
                    continue;
                }
                if class.column.raw as u64 >= row.vals.len() as u64 {
                    class.state = ClassEntry::Owned(ClassCounts::Unavailable);
                } else {
                    mu_delta(committed, class, row, dir);
                }
            }
            facts.current = ClassWork::Active(classes);
        }
        _ => {}
    }
}

// Both encoders finish before the first borrowed slice reaches change_cell.
// Only an equal *primary* key may be replaced in place; a changed secondary
// is removed and reinserted even when its collation considers it equal.
#[derive(Clone, Copy, Debug)]
pub struct TreeActive {
    pub old: bool,
    pub next: bool,
}

pub fn mu_check_insert_hinted(
    p: &mut Pager,
    cat: &Catalog,
    table: TableId,
    facts: &Evidence,
    row: &WriteRow,
    mode: Conflict,
    work: &mut StatementWork,
    tmp: &mut TreeWork,
    hint: &mut Option<ChangeHint>,
    primary_ready: &mut bool,
) -> Result<Decision, Error> {
    work.conflicts.clear();
    *hint = None;
    *primary_ready = false;
    if cat.epoch != p.schema_epoch {
        return Err(Error::Corrupt);
    }
    let t = &cat.schema.tables[table.raw as usize];
    let rules = &cat.tables[table.raw as usize];
    let primary = &cat.trees[rules.primary.raw as usize];
    let defer_strict = mu_defer_strict(t, rules, primary, mode);
    let rej = mu_precheck_row(p, t, rules, row, defer_strict)?;
    if rej != 0 {
        if mode == Conflict::Ignore {
            p.err_ext = rej;
            return Ok(Decision::Skip);
        }
        fail_constraint(p, rej)?;
    }
    if matches!(primary.kind, TreeKind::Rowids(_)) {
        let (found, ln, lt) = tr_rowid_hit(p, primary, row.id, &mut tmp.path)?;
        if found.is_some() {
            let pk_ext = key_conflict_ext(cat, table, primary);
            if matches!(
                mu_conflict(
                    p,
                    pk_ext,
                    primary,
                    Key::Rowid(row.id),
                    None,
                    mode,
                    &mut work.conflicts,
                    &mut tmp.decode
                )?,
                Decision::Skip
            ) {
                return Ok(Decision::Skip);
            }
        } else {
            *hint = tr_rowid_miss_hint(p, primary, row.id, ln, lt, &tmp.path);
        }
    } else {
        let terms = primary.order.len() as u64 as u32;
        tr_key_fits(primary, Key::Record(b"", terms))?;
        encode_record_into(row, &primary.slots, &mut work.val_buf)?;
        let (hit, ln, lt) = tr_find_record(p, primary, &work.val_buf.bytes, terms, tmp)?;
        if hit {
            let pk_ext = key_conflict_ext(cat, table, primary);
            if mode == Conflict::Ignore {
                p.err_ext = pk_ext;
                return Ok(Decision::Skip);
            }
            if mode != Conflict::Replace {
                fail_constraint(p, pk_ext)?;
            }
            mu_locator(primary, row, &mut work.key_buf.bytes)?;
            if matches!(
                {
                    let key = mu_key(primary, &work.key_buf.bytes)?;
                    mu_conflict(
                        p,
                        pk_ext,
                        primary,
                        key,
                        None,
                        mode,
                        &mut work.conflicts,
                        &mut tmp.decode,
                    )
                }?,
                Decision::Skip
            ) {
                return Ok(Decision::Skip);
            }
        } else {
            *hint = tr_record_hint_of(p, primary, false, ln, lt, &tmp.path);
            *primary_ready = hint.is_some();
        }
    }
    if defer_strict {
        strict_row(p, rules, row)?;
    }
    for &tree in rules.secondaries.iter() {
        let ix = &cat.trees[tree.raw as usize];
        let Some(victim) = mu_unique_hit(
            p,
            cat,
            table,
            ix,
            facts,
            row,
            &mut tmp.decode,
            &mut work.key_buf.bytes,
        )?
        else {
            continue;
        };
        mu_locator(primary, &victim, &mut work.key_buf.bytes)?;
        let ix_ext = key_conflict_ext(cat, table, ix);
        if matches!(
            {
                let key = mu_key(primary, &work.key_buf.bytes)?;
                mu_conflict(
                    p,
                    ix_ext,
                    primary,
                    key,
                    None,
                    mode,
                    &mut work.conflicts,
                    &mut tmp.decode,
                )
            }?,
            Decision::Skip
        ) {
            return Ok(Decision::Skip);
        }
    }
    if !work.conflicts.is_empty() {
        *hint = None;
        *primary_ready = false;
    }
    Ok(Decision::Apply)
}

pub fn mu_add_tree(
    p: &mut Pager,
    spec: &TreeSpec,
    row: &WriteRow,
    work: &mut StatementWork,
    tmp: &mut TreeWork,
) -> Result<(), Error> {
    encode_record_into(row, &spec.slots, &mut work.val_buf)?;
    let after = &work.val_buf.bytes;
    let terms = spec.order.len() as u64 as u32;
    let key = if matches!(spec.kind, TreeKind::Rowids(_)) {
        Key::Rowid(row.id)
    } else {
        Key::Record(after, terms)
    };
    change_cell(p, spec, Change::Add(key, after), tmp)
}

pub fn mu_add_tree_at(
    p: &mut Pager,
    spec: &TreeSpec,
    row: &WriteRow,
    h: &ChangeHint,
    val_ready: bool,
    work: &mut StatementWork,
    tmp: &mut TreeWork,
) -> Result<(), Error> {
    if !val_ready {
        encode_record_into(row, &spec.slots, &mut work.val_buf)?;
    }
    let after = &work.val_buf.bytes;
    let terms = spec.order.len() as u64 as u32;
    let key = if matches!(spec.kind, TreeKind::Rowids(_)) {
        Key::Rowid(row.id)
    } else {
        Key::Record(after, terms)
    };
    change_cell_at(p, spec, Change::Add(key, after), h, tmp)
}

pub fn mu_write_insert_hinted(
    p: &mut Pager,
    cat: &Catalog,
    table: TableId,
    facts: &mut Evidence,
    row: &WriteRow,
    h: &ChangeHint,
    primary_ready: bool,
    work: &mut StatementWork,
    tmp: &mut TreeWork,
) -> Result<(), Error> {
    let rules = &cat.tables[table.raw as usize];
    let t = &cat.schema.tables[table.raw as usize];
    let pspec = &cat.trees[rules.primary.raw as usize];
    let mut pbuf = Bytes::new();
    let primary_first = h.tree == pspec.id;
    if primary_first {
        mu_add_tree_at(p, pspec, row, h, primary_ready, work, tmp)?;
    }
    for &tree in rules.secondaries.iter() {
        let spec = &cat.trees[tree.raw as usize];
        if !partial_match(spec, t, row, &mut pbuf)? {
            continue;
        }
        if !primary_first && h.tree == spec.id {
            mu_add_tree_at(p, spec, row, h, false, work, tmp)?;
        } else {
            mu_add_tree(p, spec, row, work, tmp)?;
        }
    }
    if !primary_first {
        mu_add_tree(p, pspec, row, work, tmp)?;
    }
    mu_account(facts, table, row, true);
    Ok(())
}

pub fn mu_write_update_primary_hinted(
    p: &mut Pager,
    cat: &Catalog,
    table: TableId,
    facts: &mut Evidence,
    old: &WriteRow,
    next: &WriteRow,
    h: &ChangeHint,
    work: &mut StatementWork,
    tmp: &mut TreeWork,
) -> Result<(), Error> {
    let pspec = &cat.trees[cat.tables[table.raw as usize].primary.raw as usize];
    let terms = pspec.order.len() as u64 as u32;
    if !matches!(pspec.kind, TreeKind::Rowids(_)) {
        encode_record_into(old, &pspec.slots, &mut work.key_buf)?;
    }
    encode_record_into(next, &pspec.slots, &mut work.val_buf)?;
    let before = &work.key_buf.bytes;
    let after = &work.val_buf.bytes;
    let same = if matches!(pspec.kind, TreeKind::Rowids(_)) {
        old.id == next.id
    } else {
        matches!(
            compare_record(pspec, before, after, terms, &mut tmp.decode)?,
            Ordering::Equal
        )
    };
    if same {
        let key = if matches!(pspec.kind, TreeKind::Rowids(_)) {
            Key::Rowid(old.id)
        } else {
            Key::Record(before, terms)
        };
        change_cell_at(p, pspec, Change::Replace(key, after), h, tmp)?;
    } else {
        let old_key = if matches!(pspec.kind, TreeKind::Rowids(_)) {
            Key::Rowid(old.id)
        } else {
            Key::Record(before, terms)
        };
        let new_key = if matches!(pspec.kind, TreeKind::Rowids(_)) {
            Key::Rowid(next.id)
        } else {
            Key::Record(after, terms)
        };
        change_cell(p, pspec, Change::Remove(old_key), tmp)?;
        change_cell(p, pspec, Change::Add(new_key, after), tmp)?;
    }
    mu_account(facts, table, old, false);
    mu_account(facts, table, next, true);
    Ok(())
}

pub fn mu_edit(
    p: &mut Pager,
    t: &Table,
    spec: &TreeSpec,
    old: Option<&WriteRow>,
    next: Option<&WriteRow>,
    active: TreeActive,
    work: &mut StatementWork,
    tmp: &mut TreeWork,
) -> Result<(), Error> {
    let secondary = matches!(spec.kind, TreeKind::Secondary(_));
    let old_active = old.is_some() && (!secondary || active.old);
    let next_active = next.is_some() && (!secondary || active.next);
    if !matches!(spec.kind, TreeKind::Rowids(_))
        && old_active
        && let Some(a) = old
    {
        encode_record_into(a, &spec.slots, &mut work.key_buf)?;
    }
    if next_active && let Some(b) = next {
        encode_record_into(b, &spec.slots, &mut work.val_buf)?;
    }
    let before = &work.key_buf.bytes;
    let after = &work.val_buf.bytes;
    let terms = spec.order.len() as u64 as u32;
    if old_active && next_active {
        if secondary {
            if mu_bytes(before, after) {
                return Ok(());
            }
        } else {
            if let Some(a) = old
                && let Some(b) = next
            {
                let same = if matches!(spec.kind, TreeKind::Rowids(_)) {
                    a.id == b.id
                } else {
                    matches!(
                        compare_record(spec, before, after, terms, &mut tmp.decode)?,
                        Ordering::Equal
                    )
                };
                if same {
                    let key = if matches!(spec.kind, TreeKind::Rowids(_)) {
                        Key::Rowid(a.id)
                    } else {
                        Key::Record(before, terms)
                    };
                    change_cell(p, spec, Change::Replace(key, after), tmp)?;
                    return Ok(());
                }
            }
        }
    }
    if old_active && let Some(a) = old {
        // One descent proves the old entry (exact or certified compact REAL) and removes it.
        if secondary {
            remove_certified(p, t, spec, before, tmp)?;
        } else {
            let key = if matches!(spec.kind, TreeKind::Rowids(_)) {
                Key::Rowid(a.id)
            } else {
                Key::Record(before, terms)
            };
            change_cell(p, spec, Change::Remove(key), tmp)?;
        }
    }
    if next_active && let Some(b) = next {
        let key = if matches!(spec.kind, TreeKind::Rowids(_)) {
            Key::Rowid(b.id)
        } else {
            Key::Record(after, terms)
        };
        change_cell(p, spec, Change::Add(key, after), tmp)?;
    };
    Ok(())
}

pub fn mu_write(
    p: &mut Pager,
    cat: &Catalog,
    table: TableId,
    indexes: IndexSet<'_>,
    facts: &mut Evidence,
    old: Option<&WriteRow>,
    next: Option<&WriteRow>,
    work: &mut StatementWork,
    tmp: &mut TreeWork,
) -> Result<(), Error> {
    let rules = &cat.tables[table.raw as usize];
    let t = &cat.schema.tables[table.raw as usize];
    let mut pbuf = Bytes::new();
    for &tree in mu_indexes(rules, indexes).iter() {
        let spec = &cat.trees[tree.raw as usize];
        let old_in = if let Some(a) = old {
            partial_match(spec, t, a, &mut pbuf)?
        } else {
            false
        };
        let next_in = if let Some(b) = next {
            partial_match(spec, t, b, &mut pbuf)?
        } else {
            false
        };
        mu_edit(
            p,
            t,
            spec,
            old,
            next,
            TreeActive {
                old: old_in,
                next: next_in,
            },
            work,
            tmp,
        )?;
    }
    let pspec = &cat.trees[rules.primary.raw as usize];
    mu_edit(
        p,
        t,
        pspec,
        old,
        next,
        TreeActive {
            old: true,
            next: true,
        },
        work,
        tmp,
    )?;
    if let Some(a) = old {
        mu_account(facts, table, a, false);
    }
    if let Some(b) = next {
        mu_account(facts, table, b, true);
    };
    Ok(())
}

pub fn apply_change(
    p: &mut Pager,
    cat: &Catalog,
    table: TableId,
    indexes: IndexSet<'_>,
    facts: &mut Evidence,
    change: RowChange,
    work: &mut StatementWork,
    tmp: &mut TreeWork,
) -> Result<(), Error> {
    apply_checked(p, cat, table, indexes, facts, &change, work, tmp)
}

pub fn apply_checked(
    p: &mut Pager,
    cat: &Catalog,
    table: TableId,
    indexes: IndexSet<'_>,
    facts: &mut Evidence,
    change: &RowChange,
    work: &mut StatementWork,
    tmp: &mut TreeWork,
) -> Result<(), Error> {
    if cat.epoch != p.schema_epoch {
        return Err(Error::Corrupt);
    }
    let revision = p.mutation;
    let inserted = matches!(change, RowChange::Insert(_));
    let new_id: i64 = if let RowChange::Insert(r) = change {
        r.id
    } else {
        0
    };
    match change {
        RowChange::Insert(row) => {
            let primary = &cat.trees[cat.tables[table.raw as usize].primary.raw as usize];
            let mut victims = std::mem::take(&mut work.conflicts);
            for v in victims.iter() {
                let saved = match v {
                    SavedKey::Rowid(n) => Key::Rowid(*n),
                    SavedKey::Record(b, n) => Key::Record(b, *n),
                };
                let gone = mu_load(
                    p,
                    primary,
                    &cat.schema.tables[table.raw as usize],
                    saved,
                    &mut tmp.decode,
                )?;
                mu_write(
                    p,
                    cat,
                    table,
                    IndexSet::All,
                    facts,
                    Some(&gone),
                    None,
                    work,
                    tmp,
                )?;
            }
            victims.clear();
            work.conflicts = victims;
            mu_write(
                p,
                cat,
                table,
                IndexSet::All,
                facts,
                None,
                Some(row),
                work,
                tmp,
            )?;
        }
        RowChange::Update(a, b) => {
            mu_write(p, cat, table, indexes, facts, Some(a), Some(b), work, tmp)?
        }
        RowChange::Delete(a) => mu_write(
            p,
            cat,
            table,
            IndexSet::All,
            facts,
            Some(a),
            None,
            work,
            tmp,
        )?,
    }
    mu_advance(facts, cat.epoch, revision, p.mutation);
    work.affected += 1;
    let not_without: bool = !cat.schema.tables[table.raw as usize].without_rowid;
    if inserted && work.record_last && not_without {
        work.last_rowid = new_id;
        work.has_insert = true;
    };
    Ok(())
}

pub fn apply_checked_hinted(
    p: &mut Pager,
    cat: &Catalog,
    table: TableId,
    indexes: IndexSet<'_>,
    facts: &mut Evidence,
    change: &RowChange,
    hint: &Option<ChangeHint>,
    primary_ready: bool,
    work: &mut StatementWork,
    tmp: &mut TreeWork,
) -> Result<(), Error> {
    if let Some(h) = hint {
        if cat.epoch != p.schema_epoch {
            return Err(Error::Corrupt);
        }
        let rules = &cat.tables[table.raw as usize];
        match change {
            RowChange::Insert(row) if work.conflicts.is_empty() => {
                let revision = p.mutation;
                mu_write_insert_hinted(p, cat, table, facts, row, h, primary_ready, work, tmp)?;
                mu_advance(facts, cat.epoch, revision, p.mutation);
                work.affected += 1;
                if work.record_last && !cat.schema.tables[table.raw as usize].without_rowid {
                    work.last_rowid = row.id;
                    work.has_insert = true;
                }
                return Ok(());
            }
            RowChange::Update(a, b)
                if h.tree == rules.primary && mu_indexes(rules, indexes).is_empty() =>
            {
                let revision = p.mutation;
                mu_write_update_primary_hinted(p, cat, table, facts, a, b, h, work, tmp)?;
                mu_advance(facts, cat.epoch, revision, p.mutation);
                work.affected += 1;
                return Ok(());
            }
            _ => {}
        }
    }
    apply_checked(p, cat, table, indexes, facts, change, work, tmp)
}

#[inline(never)]
pub fn rekey_coverage(
    facts: &mut Evidence,
    from_epoch: Epoch,
    from_revision: Epoch,
    to_epoch: Epoch,
    to_revision: Epoch,
) {
    for item in facts.coverage.iter_mut() {
        match *item {
            Coverage::Exact(e, r) if e == from_epoch && r == from_revision => {
                *item = Coverage::Exact(to_epoch, to_revision);
            }
            Coverage::Pending(e, r) if e == from_epoch && r == from_revision => {
                *item = Coverage::Pending(to_epoch, to_revision);
            }
            _ => {}
        }
    }
}

/// Promote coverage certificates valid at commit time onto the new committed snapshot.
#[inline(never)]
pub fn commit_coverage(
    facts: &mut Evidence,
    from_epoch: Epoch,
    from_revision: Epoch,
    to_epoch: Epoch,
    to_revision: Epoch,
) {
    for item in facts.coverage.iter_mut() {
        if coverage_matches(*item, from_epoch, from_revision) {
            *item = Coverage::Exact(to_epoch, to_revision);
        } else {
            *item = Coverage::Unknown;
        }
    }
}

/// Carry committed-snapshot coverage certificates across a full rollback and drop
/// any certificate proved only inside the rolled-back transaction.
#[inline(never)]
pub fn rollback_coverage(
    facts: &mut Evidence,
    from_epoch: Epoch,
    to_epoch: Epoch,
    to_revision: Epoch,
) {
    for item in facts.coverage.iter_mut() {
        match *item {
            Coverage::Exact(e, _) if e == from_epoch => {
                *item = Coverage::Exact(to_epoch, to_revision);
            }
            _ => {
                *item = Coverage::Unknown;
            }
        }
    }
}

#[inline(always)]
pub fn mu_advance(facts: &mut Evidence, epoch: Epoch, revision: Epoch, current: Epoch) {
    // A full logical edit (including all victims) has accounted for every
    // delta. A stale certificate must never acquire a fresh revision.
    if facts.coverage.is_empty() || revision == current {
        return;
    }
    rekey_coverage(facts, epoch, revision, epoch, current);
}

pub fn mu_advance_seq(facts: &mut Evidence, cat: &Catalog, revision: Epoch, current: Epoch) {
    if revision == current {
        return;
    }
    if let Some(si) = seq_table(cat)
        && si < cat.tables.len() as u64
        && cat.tables[si as usize].secondaries.is_empty()
    {
        mu_advance(facts, cat.epoch, revision, current);
    }
}

pub fn coerce(v: OwnedVal, aff: Affinity) -> OwnedVal {
    if matches!(aff, Affinity::Blob | Affinity::None) {
        return v;
    }
    if matches!(aff, Affinity::Text) && matches!(v, OwnedVal::Int(_) | OwnedVal::Real(_)) {
        let mut buf = Bytes::with_capacity(32);
        if let OwnedVal::Int(i) = &v {
            push_i64_text(&mut buf, *i);
        }
        if let OwnedVal::Real(r) = &v {
            fmt_real(*r, &mut buf);
        }
        return OwnedVal::Text(buf);
    }
    if numeric_affinity(aff) {
        let n = match &v {
            OwnedVal::Text(bytes) => parse_numeric(bytes, true).unwrap_or(Val::Null),
            OwnedVal::Int(i) => Val::Int(*i),
            OwnedVal::Real(r) => Val::Real(*r),
            _ => Val::Null,
        };
        let from = if matches!(v, OwnedVal::Text(_)) {
            AffinitySource::Text
        } else {
            AffinitySource::Real
        };
        match affine_number(n, aff, from) {
            Val::Int(i) => return OwnedVal::Int(i),
            Val::Real(r) => return OwnedVal::Real(r),
            _ => {}
        }
    }
    v
}

/// INTEGER, REAL or NUMERIC affinity on a number: REAL holds an integer as a
/// real, the others hold an integral real as an integer. `from` says whether
/// the real was parsed from text.
pub fn affine_number(n: Val, aff: Affinity, from: AffinitySource) -> Val {
    match n {
        Val::Int(i) => {
            if matches!(aff, Affinity::Real) {
                Val::Real(i as f64)
            } else {
                n
            }
        }
        Val::Real(r) => {
            if matches!(aff, Affinity::Real) {
                return n;
            }
            match affinity_integer(r, from) {
                Some(i) => Val::Int(i),
                None => n,
            }
        }
        _ => n,
    }
}

/// A rowid assignment needs an exact integer, not a NUMERIC storage
/// class. An incoming REAL -0.0 is integer zero for this purpose. A
/// TEXT operand still goes through numeric affinity first, as for LIMIT.
pub fn coerce_rowid(value: OwnedVal) -> OwnedVal {
    if let OwnedVal::Real(r) = &value
        && let Some(id) = real_as_exact_int(*r)
    {
        return OwnedVal::Int(id);
    }
    coerce(value, Affinity::Integer)
}

pub fn value_expr(sql: &str, state: SqlState) -> Result<OwnedVal, Error> {
    let mut q = parse_single_expr(sql.as_bytes(), None, SyntaxUse::Direct)?;
    let tab = TableRef {
        cols: &[],
        root: 0,
        rowid_alias: None,
        without_rowid: false,
        generated: None,
    };
    bind_query(&mut q, tab)?;
    let empty = RowView {
        table: tab,
        payload: b"",
        types: &[],
        offsets: &[],
        rowid: 0,
        values: &[],
        aggs: &[],
        sql: state,
        wins: None,
        missing: false,
    };
    let mut tmp = Bytes::new();
    let v = eval_expr(&q, &empty, q.cols[0].expr, &mut tmp)?;
    Ok(owned_of(
        v,
        Buf {
            row: b"",
            lits: &q.lits,
            agg: &tmp,
        },
    ))
}

pub fn insert_num_literal(b: &[u8], tok: Token, neg: bool) -> Result<OwnedVal, Error> {
    if neg && let Some(v) = neg_int_min(b, tok) {
        return Ok(OwnedVal::Int(v));
    }
    if tok.len <= 18 {
        let mut n: i64 = 0;
        let plain = 'find_3: {
            for &c in b[tok.off as usize..tok_after(tok) as usize].iter() {
                if !is_digit(c) {
                    break 'find_3 false;
                }
                n = n * 10 + (c - b'0') as i64;
            }
            true
        };
        if plain {
            return Ok(OwnedVal::Int(if neg { 0 - n } else { n }));
        }
    }
    let Some(num) = literal_number(b, tok) else {
        return Err(Error::Sql(tok.off));
    };
    match num {
        Val::Int(n) => Ok(OwnedVal::Int(if neg {
            if n == i64::MIN {
                return Err(Error::Sql(tok.off));
            } else {
                0 - n
            }
        } else {
            n
        })),
        Val::Real(f) => Ok(OwnedVal::Real(if neg { -f } else { f })),
        _ => Err(Error::Sql(tok.off)),
    }
}

pub fn insert_value(
    b: &[u8],
    start: Token,
    next: &mut Token,
    target: Target,
    row: &mut WriteRow,
    state: SqlState,
) -> Result<OwnedVal, Error> {
    if tok_punct(b, *next, b',') || tok_punct(b, *next, b')') {
        if start.kind == TK_NUM {
            return insert_num_literal(b, start, false);
        }
        if start.kind == TK_STR {
            let bytes = &b[(start.off + 1) as usize..(tok_after(start) - 1) as usize];
            // Recycle the prior tuple's text owner, leaving NULL in its slot
            // until affinity is applied.
            let mut value: Vec<u8> = Vec::new();
            if let Target::Column(col) = target
                && matches!(row.vals[col.raw as usize], OwnedVal::Text(_))
            {
                let old = std::mem::replace(&mut row.vals[col.raw as u64 as usize], OwnedVal::Null);
                match old {
                    OwnedVal::Text(buf) => {
                        value = buf;
                        value.clear();
                    }
                    _ => return Err(Error::Corrupt),
                }
            }
            if find_byte(bytes, 0, bytes.len() as u64, b'\'') == bytes.len() as u64 {
                value.extend_from_slice(bytes);
                return Ok(OwnedVal::Text(value));
            }
            let mut i: u64 = 0;
            while i < bytes.len() as u64 {
                let c = bytes[i as usize];
                value.push(c);
                if c == b'\'' {
                    i += 1;
                }
                i += 1;
            }
            return Ok(OwnedVal::Text(value));
        }
        if start.kind == TK_BLOB {
            let mut lits = Vec::with_capacity((start.len / 2) as usize);
            let _ = decode_blob(&mut lits, &span_text(b, start), start.off)?;
            return Ok(OwnedVal::Blob(lits));
        }
        if tok_is(b, start, "NULL") {
            return Ok(OwnedVal::Null);
        }
        if tok_is(b, start, "TRUE") {
            return Ok(OwnedVal::Int(1));
        }
        if tok_is(b, start, "FALSE") {
            return Ok(OwnedVal::Int(0));
        }
    } else if (tok_punct(b, start, b'-') || tok_punct(b, start, b'+'))
        && next.kind == TK_NUM
        && !is_hex_token(b, *next)
    {
        let num_tok = *next;
        let after = lex_at(b, tok_after(num_tok));
        if tok_punct(b, after, b',') || tok_punct(b, after, b')') {
            *next = after;
            return insert_num_literal(b, num_tok, tok_punct(b, start, b'-'));
        }
    }
    value_end(b, start, next)?;
    let sql = bytes_to_str(&b[start.off as usize..next.off as usize]).unwrap_or_default();
    value_expr(&sql, state)
}

pub fn value_end(b: &[u8], start: Token, next: &mut Token) -> Result<(), Error> {
    if start.kind == TK_END || tok_punct(b, start, b',') || tok_punct(b, start, b')') {
        return Err(Error::Sql(start.off));
    }
    let mut depth: u64 = if tok_punct(b, start, b'(') { 1 } else { 0 };
    while next.kind != TK_END {
        if depth == 0 && (tok_punct(b, *next, b',') || tok_punct(b, *next, b')')) {
            break;
        }
        if tok_punct(b, *next, b'(') {
            depth += 1;
        }
        if tok_punct(b, *next, b')') {
            depth -= 1;
        }
        *next = lex_at(b, tok_after(*next));
    }
    Ok(())
}

// All right-hand sides read the same original tuple. The replacement owns
// independent values until both records and every index delta are encoded.
pub fn assignment_affinity(t: &Table, target: Target) -> Affinity {
    match target {
        Target::Column(col) => t.cols[col.raw as usize].affinity,
        Target::Rowid => Affinity::Integer,
    }
}

pub fn mu_assign(
    next: &mut WriteRow,
    target: Target,
    value: OwnedVal,
    affinity: Affinity,
    alias: Option<u32>,
    stepped: bool,
    data: &mut u64,
) -> Result<(), Error> {
    match target {
        Target::Column(col) => {
            let stored = coerce(value, affinity);
            if stepped {
                *data += binding_bytes(&stored);
                if *data > MAX_BUFFERED_RECORD {
                    return Err(Error::ResourceLimit);
                }
            }
            next.vals[col.raw as usize] = stored;
            Ok(())
        }
        Target::Rowid => {
            let OwnedVal::Int(id) = coerce_rowid(value) else {
                return Err(Error::Mismatch);
            };
            next.id = id;
            if let Some(ci) = alias {
                next.vals[ci as usize] = OwnedVal::Int(id);
            };
            Ok(())
        }
    }
}

pub fn mu_update(
    t: &Table,
    m: &Mutation,
    old: &WriteRow,
    stepped: bool,
    tmp: &mut Bytes,
    sql: SqlState,
) -> Result<WriteRow, Error> {
    mu_update_q(t, &m.query, &m.targets, old, stepped, tmp, sql)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowidMode {
    Table,
    StrictInt,
}

pub fn mu_update_q(
    t: &Table,
    q: &Query,
    targets: &[Target],
    old: &WriteRow,
    stepped: bool,
    tmp: &mut Bytes,
    sql: SqlState,
) -> Result<WriteRow, Error> {
    assign_terms(t, q, targets, old, stepped, RowidMode::Table, tmp, sql)
}

pub fn assign_terms(
    t: &Table,
    q: &Query,
    fields: &[Target],
    old: &WriteRow,
    stepped: bool,
    rowid_mode: RowidMode,
    tmp: &mut Bytes,
    sql: SqlState,
) -> Result<WriteRow, Error> {
    let tuple = mu_tuple(t, old)?;
    let row = mu_view(writable_ref(t), &tuple, old.id, &[], sql);
    // hand: clone until the editor can project unchanged fields from old.
    let mut next = WriteRow {
        id: old.id,
        vals: old.vals.clone(),
    };
    let mut data = 0u64;
    for i in 0..fields.len() as u64 {
        tmp.clear();
        let v = eval_expr(q, &row, q.cols[i as usize].expr, tmp)?;
        let buf = row.buf(q, tmp);
        if matches!(fields[i as usize], Target::Rowid) && matches!(rowid_mode, RowidMode::StrictInt)
        {
            // SQLite 3.55.0 rejects REAL and float-text rowids (such as 20.0
            // or '20.0') on FTS5 UPDATE, unlike regular-table coerce_rowid.
            let id = if let Val::Int(n) = v {
                n
            } else if is_text(v)
                && let Some(Val::Int(n)) = parse_numeric(val_bytes(v, buf), true)
            {
                n
            } else {
                return Err(Error::Mismatch);
            };
            next.id = id;
            if let Some(ci) = t.rowid_alias {
                next.vals[ci as usize] = OwnedVal::Int(id);
            }
            continue;
        }
        // Measure before copying: a repeated large binding fails here, not
        // after a second clone. Numeric text may shrink, so mu_assign decides it.
        let affinity = assignment_affinity(t, fields[i as usize]);
        if stepped
            && matches!(fields[i as usize], Target::Column(_))
            && !(is_text(v) && numeric_affinity(affinity))
            && val_bytes(v, buf).len() as u64 > MAX_BUFFERED_RECORD - data
        {
            return Err(Error::ResourceLimit);
        }
        let value = owned_of(v, buf);
        mu_assign(
            &mut next,
            fields[i as usize],
            value,
            affinity,
            t.rowid_alias,
            stepped,
            &mut data,
        )?;
    }
    compute_generated_row(t, &mut next, tmp, sql)?;
    Ok(next)
}

pub fn note_live_last(p: &mut Pager, t: &Table, id: i64) {
    if t.without_rowid {
        return;
    }
    if let Some(live) = p.live_sql {
        let mut st = live;
        st.last_insert_rowid = id;
        p.live_sql = Some(st);
    }
}

pub fn mu_return(
    w: &mut Workspace,
    t: &Table,
    q: &Query,
    row: &WriteRow,
    tmp: &mut Bytes,
    out: &mut Output,
    sql: SqlState,
) -> Result<(), Error> {
    let tuple = mu_tuple(t, row)?;
    let r = mu_view(writable_ref(t), &tuple, row.id, &[], sql);
    if matches!(out.destination, Destination::Typed) {
        out.cells.clear();
        tmp.clear();
        let _ = freeze_projection(q, &r, tmp, MAX_BUFFERED_RECORD, &mut out.cells)?;
        buffer_record(&out.cells, &mut out.buf)?;
        spool_row(w, &mut out.returning, &out.buf)?;
        return Ok(());
    }
    for i in 0..q.cols.len() as u64 {
        tmp.clear();
        let val = eval_expr(q, &r, q.cols[i as usize].expr, tmp)?;
        if i > 0 {
            put_byte(out, b'\t')?;
        }
        push_owned(&owned_of(val, r.buf(q, tmp)), out)?;
    }
    put_byte(out, b'\n')
}

pub fn mu_submit(
    p: &mut Pager,
    cat: &Catalog,
    table: TableId,
    indexes: IndexSet<'_>,
    mode: Conflict,
    returning: &Option<Query>,
    change: RowChange,
    facts: &mut Evidence,
    work: &mut StatementWork,
    tmp: &mut TreeWork,
    header: bool,
    out: &mut Output,
) -> Result<(), Error> {
    if !matches!(change, RowChange::Delete(_))
        && !cat.tables[table.raw as usize].secondaries.is_empty()
    {
        if matches!(change, RowChange::Insert(_)) {
            mu_batch(p, cat, table, IndexSet::All, facts, tmp)?;
        } else {
            mu_batch(p, cat, table, indexes, facts, tmp)?;
        }
    }
    let mut hint: Option<ChangeHint> = None;
    let mut primary_ready = false;
    if p.fast_paths
        && let RowChange::Insert(row) = &change
    {
        if matches!(
            mu_check_insert_hinted(
                p,
                cat,
                table,
                facts,
                row,
                mode,
                work,
                tmp,
                &mut hint,
                &mut primary_ready
            )?,
            Decision::Skip
        ) {
            p.err_ext = 0;
            return Ok(());
        }
    } else if matches!(
        check_change(p, cat, table, indexes, facts, &change, mode, work)?,
        Decision::Skip
    ) {
        p.err_ext = 0;
        return Ok(());
    }
    // Output is staged by the statement until it has fully succeeded, so a
    // row's projection can be rendered from the change itself: a failed
    // apply_change discards the stage with the mark.
    let inserted = matches!(change, RowChange::Insert(_));
    let inserted_id: i64 = if let RowChange::Insert(r) = &change {
        r.id
    } else {
        0
    };
    if let Some(q) = returning {
        primary_ready = false;
        if header && work.affected == 0 {
            put_header(q, out)?;
        }
        let t = &cat.schema.tables[table.raw as usize];
        match &change {
            RowChange::Insert(r) => {
                note_live_last(p, t, r.id);
                {
                    let sql = live_sql(p);
                    mu_return(&mut p.work, t, q, r, &mut work.val_buf.bytes, out, sql)
                }?;
            }
            RowChange::Update(_, r) => {
                let sql = live_sql(p);
                mu_return(&mut p.work, t, q, r, &mut work.val_buf.bytes, out, sql)
            }?,
            RowChange::Delete(r) => {
                let sql = live_sql(p);
                mu_return(&mut p.work, t, q, r, &mut work.val_buf.bytes, out, sql)
            }?,
        }
    }
    apply_checked_hinted(
        p,
        cat,
        table,
        indexes,
        facts,
        &change,
        &hint,
        primary_ready,
        work,
        tmp,
    )?;
    if inserted {
        note_live_last(p, &cat.schema.tables[table.raw as usize], inserted_id);
    };
    Ok(())
}

/// An integer equality on the rowid has at most one target. Its detached
/// pre-image is the entire target set, even when SET changes the rowid.
pub fn mu_point(m: &Mutation, t: &Table, values: &[OwnedVal]) -> Option<i64> {
    if t.without_rowid {
        return None;
    }
    let Some(expr) = m.query.filter else {
        return None;
    };
    let tref = writable_ref(t);
    match m.query.exprs[expr.raw as usize].kind {
        ExprKind::CmpCol(cmp) => {
            if cmp.op != CMP_EQ
                || !matches!(cmp.aff, Affinity::Integer)
                || !is_rowid_col(tref, cmp.col)
            {
                return None;
            }
            if values.len() == 1
                && let OwnedVal::Int(id) = &values[0]
            {
                return Some(*id);
            }
            if values.is_empty()
                && let Val::Int(id) = cmp.lit
            {
                return Some(id);
            }
            None
        }
        ExprKind::Bin(bn) if values.is_empty() => {
            let Some((col, aff, _, other)) = eq_col_operand(&m.query, bn) else {
                return None;
            };
            if !matches!(aff, Affinity::Integer) || !is_rowid_col(tref, col) {
                return None;
            }
            let Some(OwnedVal::Int(id)) = eval_const_key(&m.query, other) else {
                return None;
            };
            Some(id)
        }
        _ => None,
    }
}
