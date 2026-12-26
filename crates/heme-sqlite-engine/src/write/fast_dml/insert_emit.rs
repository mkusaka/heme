use crate::*;

#[inline]
pub fn fd_finish_rowid_insert(
    s: &mut Session,
    table: TableId,
    epoch: Epoch,
    before: Epoch,
    ncols: u64,
    id: i64,
    args: [FastArg; 32],
    defaults: &[OwnedVal],
    values: &[OwnedVal],
    fields: &[ValueField],
) {
    let tracked = fd_stage_insert_classes(s, table, ncols, id, args, defaults, values, fields);
    fast_counted_opt(s, table, epoch, before, id, tracked);
}

/// Editing-epoch leaf-cached descent for a 1-term leading INTEGER key on an
/// index or WITHOUT ROWID B-tree. Returns `.None` (restoring `seek_mark`) when
/// Swap the primary and secondary rowid root-branch separator cache slots in `tmp`.
#[inline]
pub fn fd_rt_swap(tmp: &mut TreeWork) {
    let r = tmp.rt_root;
    tmp.rt_root = tmp.rt2_root;
    tmp.rt2_root = r;
    let s = tmp.rt_slot;
    tmp.rt_slot = tmp.rt2_slot;
    tmp.rt2_slot = s;
    let g = tmp.rt_gen;
    tmp.rt_gen = tmp.rt2_gen;
    tmp.rt2_gen = g;
    let ri = tmp.rt_right;
    tmp.rt_right = tmp.rt2_right;
    tmp.rt2_right = ri;
    let inc = tmp.rt_inc;
    tmp.rt_inc = tmp.rt2_inc;
    tmp.rt2_inc = inc;
    let cnt = tmp.rt_content;
    tmp.rt_content = tmp.rt2_content;
    tmp.rt2_content = cnt;
    let ks = std::mem::take(&mut tmp.rt_keys);
    let ks2 = std::mem::replace(&mut tmp.rt2_keys, ks);
    let _ = std::mem::replace(&mut tmp.rt_keys, ks2);
    let kd = std::mem::take(&mut tmp.rt_kids);
    let kd2 = std::mem::replace(&mut tmp.rt2_kids, kd);
    let _ = std::mem::replace(&mut tmp.rt_kids, kd2);
}

/// Parent-table FK rowid lookup preserving `tmp`'s primary root-branch cache
/// when `ptree` is a distinct root from `primary_root`.
#[inline]
pub fn fd_fk_lookup_rowid(
    p: &mut Pager,
    ptree: &TreeSpec,
    pid: i64,
    primary_root: u32,
    tmp: &mut TreeWork,
    fhit: &mut RowidHit,
) -> Result<Option<Ticket>, Error> {
    if ptree.root.raw == primary_root {
        return tr_rowid_lookup(p, ptree, pid, tmp, fhit);
    }
    if tmp.rt2_gen != tmp.lc_gen {
        tmp.rt2_gen = 0;
    }
    fd_rt_swap(tmp);
    let result: Result<_, Error> = (|| tr_rowid_lookup(p, ptree, pid, tmp, fhit))();
    fd_rt_swap(tmp);
    result
}

/// any page needs the general `tr_find_record` path (overflow, non-INT, etc.).
#[inline(always)]
pub fn fd_find_index_leaf1(
    p: &mut Pager,
    spec: &TreeSpec,
    is_text: bool,
    key: i64,
    rk: &[u8],
    flags: u8,
    tmp: &mut TreeWork,
) -> Result<Option<(bool, Node, Ticket)>, Error> {
    let g = p.pool.geometry;
    if !p.fast_paths
        || matches!(p.phase, Phase::Poisoned)
        || matches!(spec.kind, TreeKind::Rowids(_))
        || !valid_geometry(g)
    {
        return Ok(None);
    }
    let u = g.usable;
    let max_local = (u - 12) * 64 / 255 - 23;
    let lock_pg = lock_page(g) as u32;
    let want_kind: u8 = if is_text { 2 } else { 1 };
    let mark = seek_mark(p);
    let result: Result<_, Error> = (|| {
        tr_lc_sync(p, tmp);
        tmp.path.clear();
        let mut id = spec.root;
        if tmp.ir_gen != 0
            && tmp.ir_gen == tmp.lc_gen
            && tmp.ir_root == id.raw
            && tmp.ir_kind == want_kind
            && tmp.ir_flags == flags
        {
            let rs = tmp.ir_slot;
            if (rs as u64) < p.pool.frames.len() as u64
                && let Some(rf) = p.pool.frames[rs as usize]
                && rf.incarnation.raw == tmp.ir_inc
                && rf.content.raw == tmp.ir_content
                && rf.tag.page.raw == id.raw
            {
                let (hit_ir, pos_u, kid_raw) = {
                    let ks = &tmp.ir_keys;
                    let kn = ks.len() as u64;
                    if !is_text {
                        let pos = if flags == 0 {
                            tr_rt_search(ks, key) as u64
                        } else {
                            let (mut l, mut h) = (0u64, kn);
                            while l < h {
                                let m = l + ((h - l) >> 1);
                                if ks[m as usize] > key {
                                    l = m + 1;
                                } else {
                                    h = m;
                                }
                            }
                            l
                        };
                        if pos == kn || ks[pos as usize] != key {
                            (
                                true,
                                pos as u32,
                                if pos < kn {
                                    tmp.ir_kids[pos as usize]
                                } else {
                                    tmp.ir_right
                                },
                            )
                        } else {
                            (false, 0, 0)
                        }
                    } else {
                        let offs = &tmp.ir_offs;
                        let buf = &tmp.ir_bytes;
                        let t0 = tr_ir_prefix8(rk);
                        let desc = flags == 2;
                        let (mut l, mut h) = (0u64, kn);
                        let mut eq = false;
                        while l < h {
                            let m = l + ((h - l) >> 1);
                            let k0 = ks[m as usize] as u64;
                            let is_lt = if t0 != k0 {
                                t0 < k0
                            } else {
                                match cmp_bytes(
                                    rk,
                                    &buf[offs[m as usize] as u64 as usize
                                        ..offs[(m + 1) as usize] as u64 as usize],
                                ) {
                                    Ordering::Equal => {
                                        eq = true;
                                        break;
                                    }
                                    Ordering::Less => true,
                                    Ordering::Greater => false,
                                }
                            };
                            if is_lt == desc {
                                l = m + 1;
                            } else {
                                h = m;
                            }
                        }
                        if !eq {
                            (
                                true,
                                l as u32,
                                if l < kn {
                                    tmp.ir_kids[l as usize]
                                } else {
                                    tmp.ir_right
                                },
                            )
                        } else {
                            (false, 0, 0)
                        }
                    }
                };
                if hit_ir {
                    let need_touch = frame_needs_touch(rf.heat, ReadHint::Branch);
                    count_request(p)?;
                    if need_touch {
                        touch_frame_slow(&mut p.pool, FrameId { raw: rs }, ReadHint::Branch);
                    }
                    tmp.path.push(Step {
                        page: id,
                        child: pos_u,
                    });
                    id = PageId { raw: kid_raw };
                }
            }
        }
        loop {
            if tmp.path.len() as u64 >= MAX_BTREE_DEPTH
                || id.raw == 0
                || id.raw as u64 > MAX_DB_PAGES
                || id.raw == lock_pg
            {
                seek_undo(p, mark);
                return Ok(None);
            }
            let seen = 'find_1: {
                for &st in tmp.path.iter() {
                    if st.page.raw == id.raw {
                        break 'find_1 true;
                    }
                }
                false
            };
            if seen {
                seek_undo(p, mark);
                return Ok(None);
            }
            let mut fb = LC_NO_FREE;
            let sl = tr_lc_slot(p, id, tmp, &mut fb)?;
            let mut lo = 0u32;
            let mut hi: u32;
            let mut eq_slot = NO_FRAME;
            let mut done = false;
            let mut next_id = PageId { raw: 0 };
            let mut bad = false;
            let n = {
                let page = slot_bytes(&p.pool, FrameId { raw: sl });
                if u > page.len() as u64 {
                    bad = true;
                    Node {
                        kind: NodeKind::IndexLeaf,
                        first: 0,
                        count: 0,
                        content: 0,
                        right: None,
                        free_bytes: 0,
                    }
                } else {
                    let nd = tr_index_head(page, id, g, spec)?;
                    hi = nd.count;
                    let bytes = &page[..u as usize];
                    let sk = if matches!(nd.kind, NodeKind::IndexBranch) {
                        SlotKind::Branch
                    } else {
                        SlotKind::Leaf
                    };
                    done = if is_text {
                        kp_slot_text1(
                            bytes,
                            id.raw,
                            lock_pg,
                            nd.first as u64,
                            nd.content as u64,
                            nd.count,
                            sk,
                            max_local,
                            rk,
                            flags,
                            &mut lo,
                            &mut hi,
                            &mut eq_slot,
                        )
                    } else {
                        kp_slot_int1(
                            bytes,
                            id.raw,
                            lock_pg,
                            nd.first as u64,
                            nd.content as u64,
                            nd.count,
                            sk,
                            max_local,
                            key,
                            flags,
                            &mut lo,
                            &mut hi,
                            &mut eq_slot,
                        )
                    };
                    if done && matches!(nd.kind, NodeKind::IndexBranch) && eq_slot != lo {
                        next_id = tr_index_child_fast(bytes, id, g, nd, lo, max_local, lock_pg)?;
                    }
                    nd
                }
            };
            if bad || !done {
                seek_undo(p, mark);
                return Ok(None);
            }
            let hit = eq_slot == lo;
            if tmp.path.is_empty()
                && matches!(n.kind, NodeKind::IndexBranch)
                && n.count <= RT_MAX_KEYS
                && (tmp.ir_gen != tmp.lc_gen
                    || tmp.ir_root != id.raw
                    || tmp.ir_kind != want_kind
                    || tmp.ir_flags != flags)
            {
                if is_text {
                    {
                        let gen_ = tmp.lc_gen;
                        tr_ir_fill_text1(p, id, sl, g, n, max_local, lock_pg, flags, gen_, tmp)
                    };
                } else {
                    {
                        let gen_ = tmp.lc_gen;
                        tr_ir_fill_int1(p, id, sl, g, n, max_local, lock_pg, flags, gen_, tmp)
                    };
                }
            }
            tmp.path.push(Step {
                page: id,
                child: lo,
            });
            if tr_leaf(n.kind) || hit {
                let t = tr_slot_ticket(&p.pool, sl)?;
                return Ok(Some((hit, n, t)));
            }
            id = next_id;
        }
    })();
    if result.is_err() {
        seek_undo(p, mark);
    }
    result
}

pub fn fd_find_index_int1(
    p: &mut Pager,
    spec: &TreeSpec,
    key: i64,
    flags: u8,
    tmp: &mut TreeWork,
) -> Result<Option<(bool, Node, Ticket)>, Error> {
    fd_find_index_leaf1(p, spec, false, key, b"", flags, tmp)
}

/// Editing-epoch leaf-cached descent for a 1-term leading BINARY TEXT key on an
/// index or WITHOUT ROWID B-tree. Returns `.None` (restoring `seek_mark`) when
/// any page needs the general `tr_find_record` path.
pub fn fd_find_index_text1(
    p: &mut Pager,
    spec: &TreeSpec,
    rk: &[u8],
    flags: u8,
    tmp: &mut TreeWork,
) -> Result<Option<(bool, Node, Ticket)>, Error> {
    fd_find_index_leaf1(p, spec, true, 0, rk, flags, tmp)
}

/// Dispatch a 1-term or general index-record probe through the leaf cache when
/// the leading term is a 1-byte-serial BINARY TEXT or INT field of `rec`.
#[inline]
pub fn fd_find_record_fast(
    p: &mut Pager,
    spec: &TreeSpec,
    rec: &[u8],
    terms: u32,
    tmp: &mut TreeWork,
) -> Result<(bool, Node, Ticket), Error> {
    fd_find_record_fast_inner(p, spec, rec, terms, false, tmp)
}

#[inline]
pub fn fd_find_record_fast_inner(
    p: &mut Pager,
    spec: &TreeSpec,
    rec: &[u8],
    terms: u32,
    trusted: bool,
    tmp: &mut TreeWork,
) -> Result<(bool, Node, Ticket), Error> {
    if p.fast_paths
        && terms == 1
        && spec.slots.len() >= 1
        && spec.order.len() >= 1
        && rec.len() >= 2
    {
        let o0 = spec.order[0];
        if o0.field == 0 {
            let hb = rec[0];
            if hb >= 2 && hb < 0x80 && (hb as u64) <= rec.len() as u64 {
                let hlen = hb as u64;
                let s0 = rec[1] as u64;
                let flags = if matches!(o0.direction, Direction::Desc) {
                    2u8
                } else {
                    0
                };
                if s0 >= 13 && s0 < 0x80 && (s0 & 1) == 1 && matches!(o0.coll, Collation::Binary) {
                    let w0 = (s0 - 13) >> 1;
                    if w0 <= rec.len() as u64 - hlen
                        && (trusted || kp_tail_fast(rec, 0, hlen, hlen + w0, rec.len() as u64))
                        && let Some(found) = fd_find_index_text1(
                            p,
                            spec,
                            &rec[hlen as usize..(hlen + w0) as usize],
                            flags,
                            tmp,
                        )?
                    {
                        return Ok(found);
                    }
                } else if s0 >= 1 && s0 <= 9 && s0 != 7 {
                    let w0 = serial_width_1b(s0 as u8);
                    if w0 <= rec.len() as u64 - hlen
                        && (trusted || kp_tail_fast(rec, 0, hlen, hlen + w0, rec.len() as u64))
                    {
                        let ki = page_int_inline(rec, hlen, s0 as u8, w0);
                        if let Some(found) = fd_find_index_int1(p, spec, ki, flags, tmp)? {
                            return Ok(found);
                        }
                    }
                }
            }
        }
    }
    tr_find_record(p, spec, rec, terms, tmp)
}

/// Fast single-row INSERT into a WITHOUT ROWID table (0..=4 simple secondaries).
pub fn fast_wr_insert(
    s: &mut Session,
    fast: &FastWrInsert,
    plan: &InsertProgram,
    values: &[OwnedVal],
) -> Result<bool, Error> {
    if !fd_ready_kind(s, fast.table, TableShape::Clustered) {
        return Ok(false);
    }
    s.rules.schema_used = true;
    let Some(held) = s.catalog.clone() else {
        return Ok(false);
    };
    let cat = &*held;
    let epoch = cat.epoch;
    let t = &cat.schema.tables[fast.table.raw as usize];
    let rules = &cat.tables[fast.table.raw as usize];
    let primary = &cat.trees[rules.primary.raw as usize];
    let ncols = fast.defaults.len() as u64;
    if t.cols.len() as u64 != ncols
        || ncols > FD_MAX_COLS
        || rules.secondaries.len() != fast.secondaries.len()
        || fast.secondaries.len() as u64 > FD_MAX_SECS
    {
        return Ok(false);
    }
    if !rules.strict.is_empty() && rules.strict.len() as u64 != ncols {
        return Ok(false);
    }
    let max_local = tr_index_max_local(s.pager.pool.geometry);
    if max_local == 0 {
        return Ok(false);
    }
    let result: Result<_, Error> = (|| {
        let mut args = [FastArg::Null; 32];
        let mut hidden: Option<i64> = None;
        if !fd_coerce_insert(
            t,
            plan,
            ncols,
            values,
            &mut args,
            &mut hidden,
            &mut s.insert.row.vals,
        ) || hidden.is_some()
        {
            return Ok(false);
        }
        let defaults = &fast.defaults;
        let fields = &plan.tuples.fields;
        let mut codes = [0u64; 32];
        if !fd_col_codes(
            ncols,
            args,
            defaults,
            values,
            fields,
            &s.insert.row.vals,
            rules,
            &mut codes,
        ) {
            return Ok(false);
        }
        for &term in primary.order.iter() {
            let Field::Column(c) = primary.slots[term.field as usize] else {
                return Ok(false);
            };
            if codes[c.raw as usize] == 0 {
                return Ok(false);
            }
        }
        if !fd_encode_slots(
            &primary.slots,
            ncols,
            args,
            codes,
            0,
            0,
            defaults,
            values,
            fields,
            &s.insert.row.vals,
            max_local,
            &mut s.insert.record.bytes,
        ) {
            return Ok(false);
        }
        for &sid in fast.secondaries.iter() {
            let ix = &cat.trees[sid.raw as usize];
            if !fd_slots_fit(&ix.slots, ncols, codes, 0, max_local) {
                return Ok(false);
            }
            if let UniquePrefix::Terms(n) = ix.unique {
                if !mu_coverage_exact(cat, &s.pager, &s.facts, ix) {
                    return Ok(false);
                }
                for k in 0..n as u64 {
                    let Field::Column(c) = ix.slots[k as usize] else {
                        return Ok(false);
                    };
                    if codes[c.raw as usize] == 0 {
                        return Ok(false);
                    }
                }
            }
        }
        let before = s.pager.mutation;
        let result: Result<_, Error> = (|| {
            let mut wr_probed: Option<(bool, Node, Ticket)> = None;
            if primary.order.len() == 1
                && primary.slots.len() >= 1
                && primary.order[0].field == 0
                && matches!(primary.order[0].coll, Collation::Binary)
                && let Field::Column(c0) = primary.slots[0]
                && codes[c0.raw as usize] >= 13
                && codes[c0.raw as usize] < 0x80
                && (codes[c0.raw as usize] & 1) == 1
                && let FastArg::Slot(si) = args[c0.raw as usize]
                && let OwnedVal::Text(tb) = &values[si as usize]
            {
                wr_probed = fd_find_index_text1(
                    &mut s.pager,
                    primary,
                    tb,
                    if matches!(primary.order[0].direction, Direction::Desc) {
                        2
                    } else {
                        0
                    },
                    &mut s.tree,
                )?;
            }
            let (hit, node, ticket) = match wr_probed {
                Some(found) => found,
                None => fd_find_record_fast_inner(
                    &mut s.pager,
                    primary,
                    &s.insert.record.bytes,
                    primary.order.len() as u64 as u32,
                    true,
                    &mut s.tree,
                )?,
            };
            if hit {
                if plan.policy == Some(ConflictPolicy::Ignore) {
                    s.pager.err_ext = 0;
                    fd_finish(s, epoch, before, 0);
                    return Ok(true);
                }
                return Ok(false);
            }
            let n_sec = fast.secondaries.len() as u64;
            if n_sec == 0 {
                let was_virtual =
                    matches!(s.pager.edits.live, Some(lv) if matches!(lv.extent, Extent::Virtual));
                let lc_hot = !was_virtual && s.tree.lc_gen != 0 && s.tree.lc_mutation == before;
                let pleaf = if !s.tree.path.is_empty() {
                    s.tree.path[s.tree.path.len() - 1].page
                } else {
                    PageId { raw: 0 }
                };
                s.insert.mark = None;
                let mut next_t: Option<Ticket> = None;
                let local = fd_insert_index_landed_next(
                    &mut s.pager,
                    primary,
                    node,
                    ticket,
                    &s.insert.record.bytes,
                    &mut s.tree,
                    &mut next_t,
                )?;
                if lc_hot && local {
                    {
                        let mutation = s.pager.mutation;
                        fd_lc_finish(&mut s.tree, pleaf, next_t, false, None, mutation)
                    };
                }
            } else {
                if !matches!(node.kind, NodeKind::IndexLeaf) || s.tree.path.is_empty() {
                    return Err(Error::Corrupt);
                }
                let ptop = s.tree.path[s.tree.path.len() - 1];
                // Probe unique secondaries after primary (matching mu_check_row /
                // mu_check_insert_hinted) and before non-unique secondary preflight.
                if fast.has_unique_sec {
                    for &sid in fast.secondaries.iter() {
                        let ix = &cat.trees[sid.raw as usize];
                        if let UniquePrefix::Terms(n) = ix.unique {
                            let prefix = &(&ix.slots)[..n as u64 as usize];
                            if !fd_encode_slots(
                                prefix,
                                ncols,
                                args,
                                codes,
                                0,
                                0,
                                defaults,
                                values,
                                fields,
                                &s.insert.row.vals,
                                max_local,
                                &mut s.work.key_buf.bytes,
                            ) {
                                return Ok(false);
                            }
                            let (uhit, _, _) = tr_find_record(
                                &mut s.pager,
                                ix,
                                &s.work.key_buf.bytes,
                                n,
                                &mut s.tree,
                            )?;
                            if uhit {
                                return Ok(false);
                            }
                        }
                    }
                }
                let mut sleaves = [PageId { raw: 0 }; 4];
                let mut sslots = [0u32; 4];
                let mut snodes = [node; 4];
                let mut stickets = [ticket; 4];
                // Preflight every secondary probe before mutating any page so a
                // ResourceLimit (>64 MiB existing entry) or duplicate-index Corrupt
                // leaves the pager unpoisoned, matching ordinary DML's statement mark.
                for i in 0..n_sec {
                    let ix = &cat.trees[fast.secondaries[i as usize].raw as usize];
                    if !fd_encode_slots(
                        &ix.slots,
                        ncols,
                        args,
                        codes,
                        0,
                        0,
                        defaults,
                        values,
                        fields,
                        &s.insert.row.vals,
                        max_local,
                        &mut s.work.key_buf.bytes,
                    ) {
                        return Ok(false);
                    }
                    let (sec_hit, snode, sticket) = tr_find_record(
                        &mut s.pager,
                        ix,
                        &s.work.key_buf.bytes,
                        ix.order.len() as u64 as u32,
                        &mut s.tree,
                    )?;
                    if sec_hit
                        || !matches!(snode.kind, NodeKind::IndexLeaf)
                        || s.tree.path.is_empty()
                    {
                        return Err(Error::Corrupt);
                    }
                    let stop = s.tree.path[s.tree.path.len() - 1];
                    if stop.page == ptop.page {
                        return Err(Error::Corrupt);
                    }
                    for j in 0..i {
                        if sleaves[j as usize] == stop.page {
                            return Err(Error::Corrupt);
                        }
                    }
                    sleaves[i as usize] = stop.page;
                    sslots[i as usize] = stop.child;
                    snodes[i as usize] = snode;
                    stickets[i as usize] = sticket;
                }
                let was_virtual =
                    matches!(s.pager.edits.live, Some(lv) if matches!(lv.extent, Extent::Virtual));
                s.insert.mark = None;
                // The last secondary's encoded payload and landing path are still live.
                let last = n_sec - 1;
                let last_ix = &cat.trees[fast.secondaries[last as usize].raw as usize];
                let last_local = fd_insert_index_landed(
                    &mut s.pager,
                    last_ix,
                    snodes[last as usize],
                    stickets[last as usize],
                    &s.work.key_buf.bytes,
                    &mut s.tree,
                )?;
                let mut all_local = !was_virtual && last_local;
                for i in 0..last {
                    let ix = &cat.trees[fast.secondaries[i as usize].raw as usize];
                    if !fd_encode_slots(
                        &ix.slots,
                        ncols,
                        args,
                        codes,
                        0,
                        0,
                        defaults,
                        values,
                        fields,
                        &s.insert.row.vals,
                        max_local,
                        &mut s.work.key_buf.bytes,
                    ) {
                        return Err(Error::Corrupt);
                    }
                    let sec_bytes = &s.work.key_buf.bytes;
                    let done = if all_local {
                        let lt = if tr_ticket_live(
                            &s.pager,
                            stickets[i as usize],
                            sleaves[i as usize],
                        ) {
                            stickets[i as usize]
                        } else {
                            fetch(
                                &mut s.pager,
                                sleaves[i as usize],
                                VisibilityAt::Current,
                                ReadHint::Seek,
                            )?
                        };
                        tr_local_index_add(
                            &mut s.pager,
                            ix,
                            sleaves[i as usize],
                            lt,
                            snodes[i as usize],
                            sslots[i as usize],
                            sec_bytes,
                            &mut s.tree,
                        )?
                    } else {
                        false
                    };
                    if !done {
                        all_local = false;
                        let (sec_hit, snode, sticket) = tr_find_record(
                            &mut s.pager,
                            ix,
                            sec_bytes,
                            ix.order.len() as u64 as u32,
                            &mut s.tree,
                        )?;
                        if sec_hit {
                            return Err(Error::Corrupt);
                        }
                        let _ = fd_insert_index_landed(
                            &mut s.pager,
                            ix,
                            snode,
                            sticket,
                            sec_bytes,
                            &mut s.tree,
                        )?;
                    }
                }
                let pri_bytes = &s.insert.record.bytes;
                let pri_done = if all_local {
                    let pt = if tr_ticket_live(&s.pager, ticket, ptop.page) {
                        ticket
                    } else {
                        fetch(
                            &mut s.pager,
                            ptop.page,
                            VisibilityAt::Current,
                            ReadHint::Seek,
                        )?
                    };
                    tr_local_index_add(
                        &mut s.pager,
                        primary,
                        ptop.page,
                        pt,
                        node,
                        ptop.child,
                        pri_bytes,
                        &mut s.tree,
                    )?
                } else {
                    false
                };
                if !pri_done {
                    let (phit, pnode, pticket) = tr_find_record(
                        &mut s.pager,
                        primary,
                        pri_bytes,
                        primary.order.len() as u64 as u32,
                        &mut s.tree,
                    )?;
                    if phit {
                        return Err(Error::Corrupt);
                    }
                    let _ = fd_insert_index_landed(
                        &mut s.pager,
                        primary,
                        pnode,
                        pticket,
                        pri_bytes,
                        &mut s.tree,
                    )?;
                }
            }
            if fd_stage_insert_classes(s, fast.table, ncols, 0, args, defaults, values, fields) {
                mu_account(&mut s.facts, fast.table, &s.insert.row, true);
            }
            fd_finish(s, epoch, before, 1);
            Ok(true)
        })();
        if result.is_err() && s.pager.mutation != before {
            s.pager.phase = Phase::Poisoned;
        }
        result
    })();
    if !s.work.key_buf.bytes.is_empty() {
        s.work.key_buf.bytes.clear();
    }
    result
}

// ---- UPSERT DO UPDATE expression evaluation and in-place patching ------------
#[inline]
pub fn fd_tracked_upsert(facts: &Evidence, table: TableId, sets: &[FastUpsertSet]) -> bool {
    if matches!(facts.current, ClassWork::Unavailable) {
        return false;
    }
    let classes = match &facts.current {
        ClassWork::Active(c) => c,
        _ => &facts.committed,
    };
    for c in classes.iter() {
        if c.table != table || matches!(c.state, ClassCounts::Unavailable) {
            continue;
        }
        for &set in sets.iter() {
            if set.col == c.column.raw {
                return true;
            }
        }
    }
    false
}

pub fn fd_upsert_within_arena(plan: &InsertProgram, values: &[OwnedVal]) -> bool {
    let Some(up) = &plan.upsert else {
        return false;
    };
    if up.arms.len() != 1 {
        return false;
    }
    match &up.arms[0].effect {
        UpsertEffect::Nothing => true,
        UpsertEffect::Assign(_, terms, _) => fd_within_arena(&terms.arena, values),
    }
}

#[inline]
pub fn fd_arg_int(
    a: FastArg,
    defaults: &[OwnedVal],
    values: &[OwnedVal],
    fields: &[ValueField],
) -> Option<Option<i64>> {
    match a {
        FastArg::Null => Some(None),
        FastArg::Int(n) => Some(Some(n)),
        FastArg::Real(_) | FastArg::Owned(_) => None,
        FastArg::Default(i) => match &defaults[i as usize] {
            OwnedVal::Int(n) => Some(Some(*n)),
            OwnedVal::Null => Some(None),
            _ => None,
        },
        FastArg::Slot(i) => match &values[i as usize] {
            OwnedVal::Int(n) => Some(Some(*n)),
            OwnedVal::Null => Some(None),
            _ => None,
        },
        FastArg::Lit(i) => match &fields[i as usize] {
            ValueField::Literal(OwnedVal::Int(n)) => Some(Some(*n)),
            ValueField::Literal(OwnedVal::Null) => Some(None),
            _ => None,
        },
    }
}

#[inline(always)]
pub fn fd_atom_int(
    atom: FastAtom,
    args: [FastArg; 32],
    record: &[u8],
    rec: &Rec,
    defaults: &[OwnedVal],
    values: &[OwnedVal],
    fields: &[ValueField],
) -> Result<Option<Option<i64>>, Error> {
    match atom {
        FastAtom::Null => Ok(Some(None)),
        FastAtom::Int(n) => Ok(Some(Some(n))),
        FastAtom::Real(_) => Ok(None),
        FastAtom::Slot(n) => {
            if (n as u64) < values.len() as u64 {
                match &values[n as usize] {
                    OwnedVal::Int(i) => Ok(Some(Some(*i))),
                    OwnedVal::Null => Ok(Some(None)),
                    _ => Ok(None),
                }
            } else {
                Ok(None)
            }
        }
        FastAtom::Excluded(c) => Ok(fd_arg_int(args[c as usize], defaults, values, fields)),
        FastAtom::Stored(f) => {
            if (f as u64) < rec.types.len() as u64 {
                fd_stored(record, rec, f)
            } else {
                Ok(None)
            }
        }
    }
}

#[inline]
pub fn fd_num_arg(n: Val, aff: Affinity) -> Option<FastArg> {
    match fd_number(n, aff, AffinitySource::Real) {
        Some(FastCell::Int(i)) => Some(FastArg::Int(i)),
        Some(FastCell::Real(r)) => {
            if r.is_nan() {
                Some(FastArg::Null)
            } else {
                Some(FastArg::Real(r))
            }
        }
        Some(FastCell::Null) => Some(FastArg::Null),
        _ => None,
    }
}

pub fn fd_upsert_val(
    rhs: FastUpsertRhs,
    aff: Affinity,
    args: [FastArg; 32],
    record: &[u8],
    rec: &Rec,
    defaults: &[OwnedVal],
    values: &[OwnedVal],
    fields: &[ValueField],
    owned: &mut Vec<OwnedVal>,
) -> Result<Option<FastArg>, Error> {
    match rhs {
        FastUpsertRhs::Atom(atom) => match atom {
            FastAtom::Null => Ok(Some(FastArg::Null)),
            FastAtom::Int(i) => Ok(fd_num_arg(Val::Int(i), aff)),
            FastAtom::Real(r) => {
                if r.is_nan() {
                    Ok(Some(FastArg::Null))
                } else {
                    Ok(fd_num_arg(Val::Real(r), aff))
                }
            }
            FastAtom::Slot(n) => {
                if n as u64 >= values.len() as u64 {
                    return Ok(None);
                }
                let a = fa_coerce(&values[n as usize], FastArg::Slot(n), aff, owned);
                if let FastArg::Real(r) = a
                    && r.is_nan()
                {
                    Ok(Some(FastArg::Null))
                } else {
                    Ok(Some(a))
                }
            }
            FastAtom::Excluded(c) => {
                let a = args[c as usize];
                if let FastArg::Real(r) = a {
                    if r.is_nan() {
                        Ok(Some(FastArg::Null))
                    } else if matches!(aff, Affinity::Integer | Affinity::Numeric) {
                        Ok(fd_num_arg(Val::Real(r), aff))
                    } else {
                        Ok(Some(a))
                    }
                } else if let FastArg::Default(i) = a
                    && matches!(aff, Affinity::Integer | Affinity::Numeric)
                {
                    if let OwnedVal::Real(r) = &defaults[i as usize] {
                        Ok(fd_num_arg(Val::Real(*r), aff))
                    } else {
                        Ok(Some(a))
                    }
                } else {
                    Ok(Some(a))
                }
            }
            FastAtom::Stored(f) => {
                if f as u64 >= rec.types.len() as u64 {
                    return Ok(None);
                }
                let Some(iv) = fd_stored(record, rec, f)? else {
                    return Ok(None);
                };
                match iv {
                    None => Ok(Some(FastArg::Null)),
                    Some(i) => Ok(fd_num_arg(Val::Int(i), aff)),
                }
            }
        },
        FastUpsertRhs::Arith(la, op, ra) => {
            let Some(lo) = fd_atom_int(la, args, record, rec, defaults, values, fields)? else {
                return Ok(None);
            };
            let Some(ro) = fd_atom_int(ra, args, record, rec, defaults, values, fields)? else {
                return Ok(None);
            };
            let Some(a) = lo else {
                return Ok(Some(FastArg::Null));
            };
            let Some(b) = ro else {
                return Ok(Some(FastArg::Null));
            };
            let r = if op == OP_ADD {
                add_i(a, b)
            } else if op == OP_SUB {
                sub_i(a, b)
            } else {
                mul_i(a, b)
            };
            let Some(i) = r else {
                return Ok(None);
            };
            Ok(fd_num_arg(Val::Int(i), aff))
        }
    }
}

/// Evaluate every DO UPDATE SET simultaneously against `record` (caller proved no
/// duplicate target fields) and decide Same / SameWidth / Spliced (into `out`).
pub fn fd_upsert_splice(
    sets: &[FastUpsertSet],
    rules: &Rules,
    args: [FastArg; 32],
    record: &[u8],
    rec: &Rec,
    defaults: &[OwnedVal],
    values: &[OwnedVal],
    fields: &[ValueField],
    max_local: u64,
    owned: &mut Vec<OwnedVal>,
    out_args: &mut [FastArg; 8],
    out: &mut Bytes,
) -> Result<FdPlan, Error> {
    if sets.len() as u64 > FD_MAX_SETS
        || rec.types.len() > 256
        || record.len() as u64 > MAX_PAGE_SIZE
        || max_local > MAX_PAGE_SIZE
    {
        return Ok(FdPlan::Reject);
    }
    let (n, mut new_tys, mut order, mut k, mut same_types, mut same_widths) = (
        rec.types.len() as u64,
        [0u64; 8],
        [0u64; 8],
        0u64,
        true,
        true,
    );
    for j in 0..sets.len() as u64 {
        let f = sets[j as usize].field as u64;
        let col = sets[j as usize].col;
        if f >= n {
            return Ok(FdPlan::Reject);
        }
        let Some(a) = fd_upsert_val(
            sets[j as usize].rhs,
            sets[j as usize].dst_aff,
            args,
            record,
            rec,
            defaults,
            values,
            fields,
            owned,
        )?
        else {
            return Ok(FdPlan::Reject);
        };
        let Ok(ty) = fa_serial(a, defaults, values, fields, owned) else {
            return Ok(FdPlan::Reject);
        };
        if ty == 0 && rules.required[col as usize] {
            return Ok(FdPlan::Reject);
        }
        if !rules.strict.is_empty() && !strict_admits(rules.strict[col as usize], ty) {
            return Ok(FdPlan::Reject);
        }
        out_args[j as usize] = a;
        new_tys[j as usize] = ty;
        let old_ty = rec.types[f as usize];
        if ty != old_ty {
            same_types = false;
            if ty >= 0x80 || old_ty >= 0x80 || ty == 10 || ty == 11 || old_ty == 10 || old_ty == 11
            {
                if varint_len(ty) != varint_len(old_ty) || serial_len(ty)? != serial_len(old_ty)? {
                    same_widths = false;
                }
            } else if fast_serial_len(ty as u8) != fast_serial_len(old_ty as u8) {
                same_widths = false;
            }
        }
        let mut pos = k;
        while pos > 0
            && sets[order[pos.wrapping_sub(1) as usize] as usize].field > sets[j as usize].field
        {
            order[pos as usize] = order[pos.wrapping_sub(1) as usize];
            pos = pos.wrapping_sub(1);
        }
        order[pos as usize] = j;
        k = k.wrapping_add(1);
    }
    if same_types {
        return Ok(FdPlan::Same);
    }
    let first_hdr = if !record.is_empty() && record[0] < 0x80 {
        1u64
    } else {
        page_varint(record, 0).1
    };
    let (mut serials, mut hoffs, mut p) = (0u64, [0u32; 8], 0u64);
    for i in 0..n {
        if p < k && sets[order[p as usize] as usize].field as u64 == i {
            let j = order[p as usize];
            hoffs[j as usize] = first_hdr.wrapping_add(serials) as u32;
            serials = serials.wrapping_add(varint_len(new_tys[j as usize]));
            p = p.wrapping_add(1);
        } else {
            serials = serials.wrapping_add(varint_len(rec.types[i as usize]));
        }
    }
    let h = serial_header_len(serials);
    if same_widths && first_hdr != 0 && first_hdr.wrapping_add(serials) == rec.body && h == rec.body
    {
        return Ok(FdPlan::SameWidth(new_tys, hoffs));
    }
    let (mut removed, mut added) = (0u64, 0u64);
    for r in 0..k {
        let ot = rec.types[sets[order[r as usize] as usize].field as usize];
        let nt = new_tys[order[r as usize] as usize];
        let rl = if ot < 0x80 && ot != 10 && ot != 11 {
            fast_serial_len(ot as u8)
        } else {
            serial_len(ot)?
        };
        let al = if nt < 0x80 && nt != 10 && nt != 11 {
            fast_serial_len(nt as u8)
        } else {
            serial_len(nt)?
        };
        if rl > record.len() as u64 || al > max_local {
            return Ok(FdPlan::Reject);
        }
        removed = removed.wrapping_add(rl);
        added = added.wrapping_add(al);
    }
    let kept = (record.len() as u64)
        .wrapping_sub(rec.body)
        .wrapping_sub(removed);
    if added > max_local || kept > max_local.wrapping_sub(added) {
        return Ok(FdPlan::Reject);
    }
    let body = kept.wrapping_add(added);
    if h > max_local.wrapping_sub(body) {
        return Ok(FdPlan::Reject);
    }
    let ov = owned;
    let total = h.wrapping_add(body);
    if h < 0x80 && total <= 64 {
        let mut buf = [0u8; 64];
        buf[0] = h as u8;
        let mut hpos = 1u64;
        let mut hp = 0u64;
        let hdr_ok = 'find_2: {
            for i in 0..n {
                let ct = if hp < k && sets[order[hp as usize] as usize].field as u64 == i {
                    let v = new_tys[order[hp as usize] as usize];
                    hp = hp.wrapping_add(1);
                    v
                } else {
                    rec.types[i as usize]
                };
                if ct >= 0x80 || hpos >= h {
                    break 'find_2 false;
                }
                buf[hpos as usize] = ct as u8;
                hpos = hpos.wrapping_add(1);
            }
            true
        };
        if hdr_ok && hpos == h {
            let mut pos = h;
            let mut cursor = rec.body;
            for r in 0..k {
                let j = order[r as usize];
                let f = sets[j as usize].field as u64;
                let at = rec.offs[f as usize];
                if at > cursor {
                    let seg = at.wrapping_sub(cursor);
                    if at > record.len() as u64 || pos > 64 || seg > 64u64.wrapping_sub(pos) {
                        pos = 65;
                        break;
                    }
                    copy_bytes_exact(
                        &mut buf[pos as usize..pos.wrapping_add(seg) as usize],
                        &record[cursor as usize..at as usize],
                    );
                    pos = pos.wrapping_add(seg);
                }
                pos = fd_put_arg_slice(
                    out_args[j as usize],
                    new_tys[j as usize],
                    defaults,
                    values,
                    fields,
                    ov,
                    &mut buf,
                    pos,
                );
                if pos > 64 {
                    break;
                }
                let old_t = rec.types[f as usize];
                cursor = at.wrapping_add(if old_t < 0x80 && old_t != 10 && old_t != 11 {
                    fast_serial_len(old_t as u8)
                } else {
                    serial_len(old_t)?
                });
            }
            if pos <= 64 && record.len() as u64 > cursor {
                let seg = (record.len() as u64).wrapping_sub(cursor);
                if seg <= 64u64.wrapping_sub(pos) {
                    copy_bytes_exact(
                        &mut buf[pos as usize..pos.wrapping_add(seg) as usize],
                        &record[cursor as usize..record.len()],
                    );
                    pos = pos.wrapping_add(seg);
                } else {
                    pos = 65;
                }
            }
            if pos == total {
                if out.len() as u64 == total {
                    copy_bytes_exact(&mut out[..total as usize], &buf[..total as usize]);
                } else {
                    out.clear();
                    out.extend_from_slice(&buf[..total as usize]);
                }
                return Ok(FdPlan::Spliced);
            }
        }
    }
    out.clear();
    out.reserve(total as usize);
    put_varint(out, h);
    let mut hp = 0u64;
    for i in 0..n {
        if hp < k && sets[order[hp as usize] as usize].field as u64 == i {
            put_varint(out, new_tys[order[hp as usize] as usize]);
            hp = hp.wrapping_add(1);
        } else {
            put_varint(out, rec.types[i as usize]);
        }
    }
    let mut cursor = rec.body;
    for r in 0..k {
        let j = order[r as usize];
        let f = sets[j as usize].field as u64;
        let at = rec.offs[f as usize];
        if at > cursor {
            out.extend_from_slice(&record[cursor as usize..at as usize]);
        }
        fa_put(
            out_args[j as usize],
            new_tys[j as usize],
            defaults,
            values,
            fields,
            ov,
            out,
        );
        cursor = at.wrapping_add(serial_len(rec.types[f as usize])?);
    }
    if record.len() as u64 > cursor {
        out.extend_from_slice(&record[cursor as usize..record.len()]);
    }
    Ok(FdPlan::Spliced)
}

pub fn fd_upsert_emit_same(
    sets: &[FastUpsertSet],
    new_args: [FastArg; 8],
    rec: &Rec,
    record: &[u8],
    payload_off: u64,
    plan: FdPlan,
    defaults: &[OwnedVal],
    values: &[OwnedVal],
    fields: &[ValueField],
    owned: &[OwnedVal],
    out: &mut Encoded,
) -> Result<(), Error> {
    for j in 0..sets.len() as u64 {
        let field = sets[j as usize].field;
        let old_ty = rec.types[field as usize];
        let ty = match plan {
            FdPlan::SameWidth(tys, hoffs) => {
                let nt = tys[j as usize];
                if nt != old_ty {
                    let src = out.bytes.len() as u64;
                    put_varint(&mut out.bytes, nt);
                    out.ops.push(Op::Copy(
                        (payload_off + hoffs[j as usize] as u64) as u32,
                        src as u32,
                        (out.bytes.len() as u64 - src) as u32,
                    ));
                }
                nt
            }
            _ => old_ty,
        };
        let w = serial_len(ty)?;
        if w == 0 {
            continue;
        }
        let at = rec.offs[field as usize];
        if let FastArg::Slot(slot) = new_args[j as usize] {
            let mut handled = false;
            match &values[slot as usize] {
                OwnedVal::Text(b) | OwnedVal::Blob(b) => {
                    let raw = b;
                    if !matches!(
                        cmp_bytes(&record[at as usize..(at + w) as usize], raw),
                        Ordering::Equal
                    ) {
                        let src = out.bytes.len() as u64;
                        out.bytes.extend_from_slice(raw);
                        out.ops
                            .push(Op::Copy((payload_off + at) as u32, src as u32, w as u32));
                    }
                    handled = true;
                }
                _ => {}
            }
            if handled {
                continue;
            }
        }
        let src = out.bytes.len() as u64;
        fa_put(
            new_args[j as usize],
            ty,
            defaults,
            values,
            fields,
            owned,
            &mut out.bytes,
        );
        if matches!(
            cmp_bytes(
                &record[at as usize..(at + w) as usize],
                &out.bytes[src as usize..(src + w) as usize]
            ),
            Ordering::Equal
        ) {
            out.bytes.truncate(src as usize);
        } else {
            out.ops
                .push(Op::Copy((payload_off + at) as u32, src as u32, w as u32));
        }
    }
    Ok(())
}

pub fn fd_upsert_account(
    facts: &mut Evidence,
    table: TableId,
    sets: &[FastUpsertSet],
    new_args: [FastArg; 8],
    defaults: &[OwnedVal],
    values: &[OwnedVal],
    fields: &[ValueField],
    old_row: &mut WriteRow,
) {
    mu_account(facts, table, old_row, false);
    for j in 0..sets.len() as u64 {
        let col = sets[j as usize].col;
        if (col as u64) < old_row.vals.len() as u64 {
            old_row.vals[col as usize] = fa_class(new_args[j as usize], defaults, values, fields);
        }
    }
    mu_account(facts, table, old_row, true);
}

/// Apply an already-proved in-place patch (`Same` / `SameWidth` via `s.tree.out`, or
/// equal-length `Spliced` via `s.insert.record.bytes`). Returns refreshed ticket if edited.
pub fn fd_apply_inplace(
    s: &mut Session,
    page_id: PageId,
    ticket: Ticket,
    off: u64,
    kind: InplaceKind,
    diff_first: u64,
    diff_last: u64,
) -> Result<(bool, Option<Ticket>), Error> {
    if matches!(kind, InplaceKind::Program) {
        if s.tree.out.ops.is_empty() {
            return Ok((false, Some(ticket)));
        }
        tr_maybe_materialize(&mut s.pager)?;
        let w = {
            let permit = permit_page(&s.pager, page_id, WriteCause::Existing)?;
            writable_known(&mut s.pager, permit, ticket)
        }?;
        let (ws, wt, wi) = (w.frame.slot, w.frame.tag, w.frame.incarnation);
        {
            let patch = Patch::Program(&s.tree.out.ops, &s.tree.out.bytes);
            patch_page(&mut s.pager, w, patch)
        }?;
        return Ok((true, tr_ticket_after_patch(&s.pager, ws, wt, wi)));
    }
    let next = &s.insert.record.bytes;
    let nt = fd_replace_page(
        &mut s.pager,
        page_id,
        ticket,
        (off + diff_first) as u32,
        &next[diff_first as usize..(diff_last + 1) as usize],
    )?;
    Ok((true, nt))
}

/// Patch one landed local rowid cell for UPSERT DO UPDATE.
pub fn fd_upsert_patch_rowid(
    s: &mut Session,
    table: TableId,
    t: &Table,
    rules: &Rules,
    primary: &TreeSpec,
    sets: &[FastUpsertSet],
    id: i64,
    hit: RowidHit,
    ticket: Ticket,
    args: [FastArg; 32],
    defaults: &[OwnedVal],
    values: &[OwnedVal],
    fields: &[ValueField],
) -> Result<PatchOutcome, Error> {
    let usable = s.pager.pool.geometry.usable;
    let off = hit.off as u64;
    let total = hit.total;
    let tracked = fd_tracked_upsert(&s.facts, table, sets);
    let was_virtual =
        matches!(s.pager.edits.live, Some(lv) if matches!(lv.extent, Extent::Virtual));
    let keep_free = if hit.has_free {
        Some(hit.free_bytes)
    } else {
        None
    };
    let mut new_args = [FastArg::Null; 8];
    let mut old_row = WriteRow {
        id,
        vals: Vec::new(),
    };
    let (mut is_spliced, mut resized, mut has_diff, mut df, mut dl) =
        (false, false, false, 0u64, 0u64);
    {
        let page = page_view(&s.pager, ticket)?;
        if off > page.len() as u64 || total > page.len() as u64 - off {
            return Err(Error::Corrupt);
        }
        let record = &page[off as usize..(off + total) as usize];
        checked_record(record, total, &mut s.exec.decode.left)?;
        if s.exec.decode.left.types.len() != primary.slots.len() {
            return Ok(PatchOutcome::Reject);
        }
        let plan = fd_upsert_splice(
            sets,
            rules,
            args,
            record,
            &s.exec.decode.left,
            defaults,
            values,
            fields,
            usable - 35,
            &mut s.insert.row.vals,
            &mut new_args,
            &mut s.insert.record.bytes,
        )?;
        if matches!(plan, FdPlan::Reject) {
            return Ok(PatchOutcome::Reject);
        }
        if tracked
            && !fd_class_row(
                &s.facts,
                t,
                primary,
                table,
                id,
                record,
                &s.exec.decode.left,
                &mut old_row,
            )?
        {
            return Ok(PatchOutcome::Reject);
        }
        if !matches!(plan, FdPlan::Spliced) {
            s.tree.out.ops.clear();
            s.tree.out.bytes.clear();
            fd_upsert_emit_same(
                sets,
                new_args,
                &s.exec.decode.left,
                record,
                off,
                plan,
                defaults,
                values,
                fields,
                &s.insert.row.vals,
                &mut s.tree.out,
            )?;
        } else {
            is_spliced = true;
            let next = &s.insert.record.bytes;
            if next.len() as u64 != total {
                resized = true;
            } else if let Some((a, b)) = fd_diff(record, next) {
                has_diff = true;
                df = a;
                dl = b;
            }
        }
    }
    let mut outcome = PatchOutcome::Applied;
    if !resized {
        if !is_spliced || has_diff {
            let (edited, nt) = fd_apply_inplace(
                s,
                hit.leaf,
                ticket,
                off,
                if is_spliced {
                    InplaceKind::Slice
                } else {
                    InplaceKind::Program
                },
                df,
                dl,
            )?;
            if edited {
                {
                    let mutation = s.pager.mutation;
                    fd_lc_finish(&mut s.tree, hit.leaf, nt, was_virtual, keep_free, mutation)
                };
            }
        }
    } else {
        let payload = &s.insert.record.bytes;
        let mut next_t: Option<Ticket> = None;
        if tr_local_leaf_swap(
            &mut s.pager,
            primary,
            hit.leaf,
            ticket,
            hit.node,
            hit.slot,
            hit.begin as u64,
            (hit.end - hit.begin) as u64,
            id,
            payload,
            &mut s.tree,
            &mut next_t,
        )? {
            {
                let mutation = s.pager.mutation;
                fd_lc_finish(&mut s.tree, hit.leaf, next_t, was_virtual, None, mutation)
            };
        } else {
            cell_body(
                NodeKind::TableLeaf,
                Some(id),
                payload,
                None,
                usable,
                &mut s.tree.cell,
            )?;
            s.tree.pending_replace = None;
            tr_regroup(
                &mut s.pager,
                primary,
                hit.leaf,
                hit.slot,
                Some(id),
                &mut s.tree,
            )?;
            balance(&mut s.pager, primary, hit.depth, None, &mut s.tree)?;
            outcome = PatchOutcome::Rebalanced;
        }
    }
    if tracked {
        fd_upsert_account(
            &mut s.facts,
            table,
            sets,
            new_args,
            defaults,
            values,
            fields,
            &mut old_row,
        );
    }
    Ok(outcome)
}

/// Patch one landed local WITHOUT ROWID cell (leaf or branch) for UPSERT DO UPDATE.
pub fn fd_upsert_patch_record(
    s: &mut Session,
    table: TableId,
    t: &Table,
    rules: &Rules,
    primary: &TreeSpec,
    sets: &[FastUpsertSet],
    page_id: PageId,
    slot: u32,
    depth: u32,
    node: Node,
    ticket: Ticket,
    off: u64,
    total: u64,
    max_local: u64,
    args: [FastArg; 32],
    defaults: &[OwnedVal],
    values: &[OwnedVal],
    fields: &[ValueField],
) -> Result<bool, Error> {
    let tracked = fd_tracked_upsert(&s.facts, table, sets);
    let mut new_args = [FastArg::Null; 8];
    let mut old_row = WriteRow {
        id: 0,
        vals: Vec::new(),
    };
    let (mut is_spliced, mut resized, mut has_diff, mut df, mut dl) =
        (false, false, false, 0u64, 0u64);
    {
        let page = page_view(&s.pager, ticket)?;
        if off > page.len() as u64 || total > page.len() as u64 - off {
            return Err(Error::Corrupt);
        }
        let record = &page[off as usize..(off + total) as usize];
        checked_record(record, total, &mut s.exec.decode.left)?;
        if s.exec.decode.left.types.len() != primary.slots.len() {
            return Ok(false);
        }
        let plan = fd_upsert_splice(
            sets,
            rules,
            args,
            record,
            &s.exec.decode.left,
            defaults,
            values,
            fields,
            max_local,
            &mut s.insert.row.vals,
            &mut new_args,
            &mut s.insert.record.bytes,
        )?;
        if matches!(plan, FdPlan::Reject) {
            return Ok(false);
        }
        if tracked
            && !fd_class_row(
                &s.facts,
                t,
                primary,
                table,
                0,
                record,
                &s.exec.decode.left,
                &mut old_row,
            )?
        {
            return Ok(false);
        }
        if !matches!(plan, FdPlan::Spliced) {
            s.tree.out.ops.clear();
            s.tree.out.bytes.clear();
            fd_upsert_emit_same(
                sets,
                new_args,
                &s.exec.decode.left,
                record,
                off,
                plan,
                defaults,
                values,
                fields,
                &s.insert.row.vals,
                &mut s.tree.out,
            )?;
        } else {
            is_spliced = true;
            let next = &s.insert.record.bytes;
            if next.len() as u64 != total {
                resized = true;
            } else if let Some((a, b)) = fd_diff(record, next) {
                has_diff = true;
                df = a;
                dl = b;
            }
        }
    }
    s.insert.mark = None;
    if !resized {
        if !is_spliced || has_diff {
            let _ = fd_apply_inplace(
                s,
                page_id,
                ticket,
                off,
                if is_spliced {
                    InplaceKind::Slice
                } else {
                    InplaceKind::Program
                },
                df,
                dl,
            )?;
        }
    } else if matches!(node.kind, NodeKind::IndexLeaf) {
        let payload = &s.insert.record.bytes;
        tr_cell_body_local(
            NodeKind::IndexLeaf,
            None,
            payload,
            payload.len() as u64,
            None,
            &mut s.tree.cell,
        )?;
        if !tr_local_node(
            &mut s.pager,
            primary,
            page_id,
            ticket,
            node,
            LocalEdit::Swap(slot),
            &mut s.tree,
        )? {
            s.tree.pending_replace = None;
            tr_regroup(&mut s.pager, primary, page_id, slot, None, &mut s.tree)?;
            balance(&mut s.pager, primary, depth, None, &mut s.tree)?;
        }
    } else {
        // Spliced record preserves all non-SET fields, including the exact stored PK.
        let payload = &s.insert.record.bytes;
        let key = Key::Record(payload, primary.order.len() as u64 as u32);
        match tr_record_hint_of(&s.pager, primary, true, node, ticket, &s.tree.path) {
            Some(hint) => change_cell_at(
                &mut s.pager,
                primary,
                Change::Replace(key, payload),
                &hint,
                &mut s.tree,
            )?,
            None => change_cell(
                &mut s.pager,
                primary,
                Change::Replace(key, payload),
                &mut s.tree,
            )?,
        }
    }
    if tracked {
        fd_upsert_account(
            &mut s.facts,
            table,
            sets,
            new_args,
            defaults,
            values,
            fields,
            &mut old_row,
        );
    }
    Ok(true)
}

// ---- Fast UPSERT dispatch and three target modes -----------------------------
pub fn fast_upsert(
    s: &mut Session,
    fast: &FastUpsert,
    plan: &InsertProgram,
    values: &[OwnedVal],
) -> Result<bool, Error> {
    let result: Result<_, Error> = (|| match fast.kind {
        UpsertKind::Ipk => fast_upsert_ipk(s, fast, plan, values),
        UpsertKind::Unique => fast_upsert_unique(s, fast, plan, values),
        UpsertKind::Wr => fast_upsert_wr(s, fast, plan, values),
    })();
    if !s.work.key_buf.bytes.is_empty() {
        s.work.key_buf.bytes.clear();
    }
    result
}

pub fn fast_upsert_ipk(
    s: &mut Session,
    fast: &FastUpsert,
    plan: &InsertProgram,
    values: &[OwnedVal],
) -> Result<bool, Error> {
    if !fd_ready_kind(s, fast.table, TableShape::Rowid) {
        return Ok(false);
    }
    s.rules.schema_used = true;
    let Some(held) = s.catalog.clone() else {
        return Ok(false);
    };
    let cat = &*held;
    let epoch = cat.epoch;
    let t = &cat.schema.tables[fast.table.raw as usize];
    let rules = &cat.tables[fast.table.raw as usize];
    let primary = &cat.trees[rules.primary.raw as usize];
    let ncols = fast.defaults.len() as u64;
    if t.cols.len() as u64 != ncols || ncols > FD_MAX_COLS || !rules.secondaries.is_empty() {
        return Ok(false);
    }
    if !rules.strict.is_empty() && rules.strict.len() as u64 != ncols {
        return Ok(false);
    }
    let usable = s.pager.pool.geometry.usable;
    if usable < 35 {
        return Ok(false);
    }
    let max_local = usable - 35;
    let mut args = [FastArg::Null; 32];
    let mut hidden: Option<i64> = None;
    if !fd_coerce_insert(
        t,
        plan,
        ncols,
        values,
        &mut args,
        &mut hidden,
        &mut s.insert.row.vals,
    ) {
        return Ok(false);
    }
    if let Some(ci) = t.rowid_alias
        && !matches!(args[ci as usize], FastArg::Default(_))
    {
        return Ok(false);
    }
    let defaults = &fast.defaults;
    let fields = &plan.tuples.fields;
    let mut codes = [0u64; 32];
    let cached_edge = fast_edge(s, fast.table, epoch);
    let before = s.pager.mutation;
    let result: Result<_, Error> = (|| {
        let Some(id) = hidden else {
            // Auto-assigned rowid cannot conflict; append directly at the right edge.
            let edge = match cached_edge {
                Some(e) => e,
                None => {
                    s.insert.mark = None;
                    tr_right_lazy(&mut s.pager, primary, &mut s.insert.image, &mut s.tree)?
                }
            };
            let new_id = match edge.last {
                Some(last) => {
                    if last == i64::MAX {
                        return Ok(false);
                    } else {
                        last + 1
                    }
                }
                None => 1,
            };
            if let Some(ci) = t.rowid_alias {
                args[ci as usize] = FastArg::Int(new_id);
            }
            if !fd_col_codes(
                ncols,
                args,
                defaults,
                values,
                fields,
                &s.insert.row.vals,
                rules,
                &mut codes,
            ) {
                return Ok(false);
            }
            if !fd_encode_slots(
                &primary.slots,
                ncols,
                args,
                codes,
                new_id,
                serial_int(new_id),
                defaults,
                values,
                fields,
                &s.insert.row.vals,
                max_local,
                &mut s.insert.record.bytes,
            ) {
                return Ok(false);
            }
            let _ = fd_append_rowid(s, fast.table, epoch, primary, edge, new_id)?;
            fd_finish_rowid_insert(
                s, fast.table, epoch, before, ncols, new_id, args, defaults, values, fields,
            );
            return Ok(true);
        };
        if let Some(ci) = t.rowid_alias {
            args[ci as usize] = FastArg::Int(id);
        }
        if !fd_col_codes(
            ncols,
            args,
            defaults,
            values,
            fields,
            &s.insert.row.vals,
            rules,
            &mut codes,
        ) {
            return Ok(false);
        }
        if !fd_slots_within_budget(&primary.slots, ncols, codes, 6) {
            return Ok(false);
        }
        if let Some(edge) = cached_edge
            && let Some(last) = edge.last
            && id > last
        {
            let rowid_code = serial_int(id);
            if !fd_slots_fit(&primary.slots, ncols, codes, rowid_code, max_local) {
                return Ok(false);
            }
            if !fd_encode_slots(
                &primary.slots,
                ncols,
                args,
                codes,
                id,
                rowid_code,
                defaults,
                values,
                fields,
                &s.insert.row.vals,
                max_local,
                &mut s.insert.record.bytes,
            ) {
                return Ok(false);
            }
            let _ = fd_append_rowid(s, fast.table, epoch, primary, edge, id)?;
            fd_finish_rowid_insert(
                s, fast.table, epoch, before, ncols, id, args, defaults, values, fields,
            );
            return Ok(true);
        }
        let was_virtual =
            matches!(s.pager.edits.live, Some(lv) if matches!(lv.extent, Extent::Virtual));
        let mut hit = empty_rowid_hit();
        match tr_rowid_lookup(&mut s.pager, primary, id, &mut s.tree, &mut hit)? {
            Some(ticket) => match &fast.action {
                UpsertAction::Nothing => {
                    s.pager.err_ext = 0;
                    fd_finish(s, epoch, before, 0);
                    Ok(true)
                }
                UpsertAction::Assign(sets) => {
                    if fast.has_do_update_ops && !fd_upsert_within_arena(plan, values) {
                        return Ok(false);
                    }
                    if hit.has_overflow {
                        return Ok(false);
                    }
                    let res = fd_upsert_patch_rowid(
                        s, fast.table, t, rules, primary, sets, id, hit, ticket, args, defaults,
                        values, fields,
                    )?;
                    if matches!(res, PatchOutcome::Reject) {
                        return Ok(false);
                    }
                    if s.pager.mutation != before {
                        s.insert.mark = None;
                        if matches!(res, PatchOutcome::Applied)
                            && !was_virtual
                            && let Some(edge) = cached_edge
                        {
                            fd_keep_edge(s, fast.table, epoch, edge, hit.leaf, before);
                        }
                    }
                    fd_finish(s, epoch, before, 1);
                    Ok(true)
                }
            },
            None => {
                let rowid_code = serial_int(id);
                if !fd_slots_fit(&primary.slots, ncols, codes, rowid_code, max_local) {
                    return Ok(false);
                }
                if s.tree.path.is_empty() {
                    return Err(Error::Corrupt);
                }
                let depth = s.tree.path.len() as u64 - 1;
                let leaf = s.tree.path[depth as usize].page;
                let slot = s.tree.path[depth as usize].child;
                let mut fb = LC_NO_FREE;
                let sl = tr_lc_slot(&mut s.pager, leaf, &mut s.tree, &mut fb)?;
                let node = tr_table_head(
                    slot_bytes(&s.pager.pool, FrameId { raw: sl }),
                    leaf,
                    s.pager.pool.geometry,
                    primary,
                )?;
                if !matches!(node.kind, NodeKind::TableLeaf) {
                    return Err(Error::Corrupt);
                }
                let ticket = tr_slot_ticket(&s.pager.pool, sl)?;
                if !fd_encode_slots(
                    &primary.slots,
                    ncols,
                    args,
                    codes,
                    id,
                    rowid_code,
                    defaults,
                    values,
                    fields,
                    &s.insert.row.vals,
                    max_local,
                    &mut s.insert.record.bytes,
                ) {
                    return Ok(false);
                }
                s.insert.mark = None;
                let payload = &s.insert.record.bytes;
                let mut next_t: Option<Ticket> = None;
                let fits = tr_local_leaf_next(
                    &mut s.pager,
                    primary,
                    leaf,
                    ticket,
                    node,
                    LocalEdit::Insert(slot),
                    id,
                    payload,
                    &mut s.tree,
                    &mut next_t,
                )?;
                if fits {
                    if !was_virtual {
                        {
                            let mutation = s.pager.mutation;
                            fd_lc_finish(&mut s.tree, leaf, next_t, false, None, mutation)
                        };
                        if let Some(edge) = cached_edge {
                            fd_keep_edge(s, fast.table, epoch, edge, leaf, before);
                        }
                    }
                } else {
                    cell_body(
                        NodeKind::TableLeaf,
                        Some(id),
                        payload,
                        None,
                        usable,
                        &mut s.tree.cell,
                    )?;
                    s.tree.pending_replace = None;
                    tr_add_group(&mut s.pager, primary, leaf, slot, Some(id), &mut s.tree)?;
                    balance(&mut s.pager, primary, depth as u32, None, &mut s.tree)?;
                }
                fd_finish_rowid_insert(
                    s, fast.table, epoch, before, ncols, id, args, defaults, values, fields,
                );
                Ok(true)
            }
        }
    })();
    if result.is_err() && s.pager.mutation != before {
        s.pager.phase = Phase::Poisoned;
    }
    result
}

/// Decode the trailing `.Rowid` integer of a local secondary-index entry.
#[inline]
pub fn fd_sec_trailing_rowid(entry: &[u8], nslots: u64, rec: &mut Rec) -> Result<i64, Error> {
    if nslots == 2 && entry.len() >= 3 && entry[0] == 3 {
        let ty0 = entry[1] as u64;
        let ty1 = entry[2] as u64;
        if ty0 < 0x80 && ty0 != 10 && ty0 != 11 && serial_is_int(ty1) {
            let w0 = fd_small_serial_len(ty0);
            let w1 = tr_int_width(ty1);
            if 3 + w0 + w1 == entry.len() as u64 {
                return Ok(fd_int_be(entry, 3 + w0, ty1));
            }
        }
    }
    checked_record(entry, entry.len() as u64, rec)?;
    if rec.types.len() as u64 != nslots {
        return Err(Error::Corrupt);
    }
    let Val::Int(vid) = rec_val(entry, rec, nslots - 1)? else {
        return Err(Error::Corrupt);
    };
    Ok(vid)
}
