use crate::*;

pub fn index_cursor_keys(schema: &Schema, src: &ScanSpec) -> Option<Vec<IndexKey>> {
    let mut keys: Vec<IndexKey> = Vec::new();
    if let Some(plan) = src.index
        && !matches!(plan.tail, IndexTail::Clustered(_))
    {
        let found = 'find_1: {
            for ix in schema.indexes.iter() {
                if ix.root == plan.root {
                    // Expression, partial, or unparsed indexes omit layout keys; refuse
                    // to reposition without a complete, known-collation key order.
                    if ix.layout.keys.is_empty() || ix.layout.keys.len() as u64 != ix.layout.arity {
                        return None;
                    }
                    for &k in ix.layout.keys.iter() {
                        if matches!(k.coll, Collation::Unknown) {
                            return None;
                        }
                        keys.push(k);
                    }
                    break 'find_1 true;
                }
            }
            false
        };
        if !found {
            return None;
        }
        if matches!(plan.tail, IndexTail::Rowid) {
            keys.push(IndexKey {
                column: 0,
                coll: Collation::Binary,
                desc: false,
            });
        }
        return Some(keys);
    }
    let Some(ti) = src.table else {
        return None;
    };
    if ti >= schema.tables.len() as u64 {
        return None;
    }
    let Some(cluster) = &schema.tables[ti as usize].cluster else {
        return None;
    };
    if !cluster.ordered || cluster.terms.is_empty() {
        return None;
    }
    for &k in cluster.terms.iter() {
        if matches!(k.coll, Collation::Unknown) {
            return None;
        }
        keys.push(k);
    }
    Some(keys)
}

pub fn index_frames_current(p: &mut Pager, frames: &[IndexFrame]) -> bool {
    for i in 0..frames.len() as u64 {
        let Some(tk) = frames[i as usize].ticket else {
            return false;
        };
        let cur = match fetch(
            p,
            PageId {
                raw: frames[i as usize].pgno,
            },
            VisibilityAt::Current,
            ReadHint::Seek,
        ) {
            Ok(t) => t,
            Err(_) => return false,
        };
        if cur.tag != tk.tag || cur.content != tk.content {
            return false;
        }
    }
    true
}

#[inline]
pub fn phase_seek(index: Option<IndexPlan>, phase: u8) -> Option<IndexPlan> {
    match index {
        Some(plan) => Some(plan_for_phase(&plan, phase)),
        None => None,
    }
}

pub fn cursor_next_lits(
    ic: &mut IndexCursor,
    p: &mut Pager,
    use_bound: bool,
    bound: &Bytes,
    q_lits: &[u8],
) -> Result<Option<u64>, Error> {
    if use_bound {
        ic.next(p, bound)
    } else {
        ic.next(p, q_lits)
    }
}

pub fn read_cursor_entry(
    ic: &mut IndexCursor,
    p: &mut Pager,
    u: u64,
    i: u64,
    eff: &IndexPlan,
    use_bound: bool,
    bound: &Bytes,
    q_lits: &[u8],
    save_key: bool,
    idx_key: &mut Bytes,
    rec: &mut Rec,
    slots: &[u64],
    target: &mut Vec<OwnedVal>,
) -> Result<(Ordering, Option<i64>), Error> {
    let lits = if use_bound { bound } else { q_lits };
    let top = ic.frames.len() as u64 - 1;
    let h = ic.frames[top as usize].layout;
    if ic.frames[top as usize].bytes.is_empty() {
        let hint = if !matches!(eff.access, IndexAccess::All) {
            ReadHint::Seek
        } else {
            ReadHint::Scan
        };
        let tk = ensure_ticket(p, &mut ic.frames[top as usize], hint)?;
        let page = &page_view(p, tk)?[..u as usize];
        let cell = index_cell(page, h, i)?;
        if cell.local == cell.total {
            let payload =
                &page[cell.payload_off as usize..(cell.payload_off + cell.local) as usize];
            let (ord, id) = index_entry(payload, eff, lits, rec)?;
            if matches!(ord, Ordering::Equal) {
                if !slots.is_empty() {
                    index_locator(slots, payload, rec, target)?;
                }
                if save_key {
                    idx_key.clear();
                    idx_key.push_bytes(payload);
                }
            }
            return Ok((ord, id));
        }
        ic.frames[top as usize].bytes = take_page(p, tk, &mut ic.spare)?;
    }
    let page = &ic.frames[top as usize].bytes[..u as usize];
    let (ord, id) = index_at(p, h, page, i, eff, lits, idx_key, rec)?;
    if matches!(ord, Ordering::Equal) && !slots.is_empty() {
        index_locator(slots, idx_key, rec, target)?;
    }
    Ok((ord, id))
}

/// Revalidate or reposition an active index cursor after a same-connection
/// mutation. Unmodified index paths pay only O(depth) ticket comparisons; a
/// modified tree re-opens and scans strictly past the last visited entry.
pub fn ensure_index_current(
    p: &mut Pager,
    schema: &Schema,
    root: u32,
    q_lits: &[u8],
    c: &mut ReadCursor,
) -> Result<(), Error> {
    if c.mutation == Some(p.mutation) || c.ordered.is_empty() {
        return Ok(());
    }
    let ph = c.ordered[0].phase;
    let was_borrowed = c.ordered[0].borrowed;
    if c.ordered[0].frames.is_empty() {
        {
            let seek = phase_seek(c.source.index, ph);
            c.ordered[0].reopen(p, root, seek, was_borrowed, ph)
        };
        c.mutation = Some(p.mutation);
        return Ok(());
    }
    if index_frames_current(p, &c.ordered[0].frames) {
        c.ordered[0].refresh_budget(p);
        c.mutation = Some(p.mutation);
        return Ok(());
    }
    let top = c.ordered[0].frames.len() as u64 - 1;
    let last_at = c.ordered[0].frames[top as usize].at;
    if last_at == 0 {
        {
            let seek = phase_seek(c.source.index, ph);
            c.ordered[0].reopen(p, root, seek, was_borrowed, ph)
        };
        c.mutation = Some(p.mutation);
        return Ok(());
    }
    let Some(keys) = index_cursor_keys(schema, &c.source) else {
        p.err_primary = ABI_BUSY;
        return Err(Error::Busy);
    };
    let u = usable(p);
    let mut prev_vals: Vec<OwnedVal> = Vec::new();
    if !c.ordered[0].frames[top as usize].bytes.is_empty() {
        let page = &c.ordered[0].frames[top as usize].bytes[..u as usize];
        let cell = index_cell(page, c.ordered[0].frames[top as usize].layout, last_at - 1)?;
        let is_clustered =
            matches!(c.source.index, Some(ip) if matches!(ip.tail, IndexTail::Clustered(_)));
        if cell.local == cell.total {
            decode_owned(
                &page[cell.payload_off as usize..(cell.payload_off + cell.local) as usize],
                keys.len() as u64,
                &mut prev_vals,
            )?;
        } else if c.idx_key.len() as u64 == cell.total
            || (is_clustered && !c.idx_key.is_empty() && (c.idx_key.len() as u64) <= cell.total)
        {
            decode_owned(&c.idx_key, keys.len() as u64, &mut prev_vals)?;
        } else {
            p.err_primary = ABI_BUSY;
            return Err(Error::Busy);
        }
    } else if !c.idx_key.is_empty() {
        decode_owned(&c.idx_key, keys.len() as u64, &mut prev_vals)?;
    } else {
        p.err_primary = ABI_BUSY;
        return Err(Error::Busy);
    }
    if !c.idx_key.is_empty() {
        c.idx_key.clear();
    }
    if prev_vals.len() < keys.len() {
        return Err(Error::Corrupt);
    }
    {
        let seek = phase_seek(c.source.index, ph);
        c.ordered[0].reopen(p, root, seek, was_borrowed, ph)
    };
    c.ordered[0].no_shortcut = true;
    let result: Result<_, Error> = (|| {
        let mut rec = Rec {
            types: Vec::new(),
            offs: Vec::new(),
            body: 0,
        };
        loop {
            let Some(i) = {
                let use_bound = c.use_bound_lits;
                cursor_next_lits(&mut c.ordered[0], p, use_bound, &c.bound_lits, q_lits)
            }?
            else {
                if let Some(plan) = c.source.index
                    && c.ordered[0].advance_phase(p, &plan)
                {
                    continue;
                }
                c.resume = ScanResume::End;
                break;
            };
            let d = c.ordered[0].frames.len() as u64 - 1;
            let h = c.ordered[0].frames[d as usize].layout;
            if c.ordered[0].frames[d as usize].bytes.is_empty() {
                let tk = ensure_ticket(p, &mut c.ordered[0].frames[d as usize], ReadHint::Seek)?;
                let spill = {
                    let page = &page_view(p, tk)?[..u as usize];
                    let cell = index_cell(page, h, i)?;
                    if cell.local == cell.total {
                        let ord = index_record_cmp(
                            &page[cell.payload_off as usize
                                ..(cell.payload_off + cell.local) as usize],
                            &keys,
                            &prev_vals,
                            &mut rec,
                        )?;
                        if matches!(ord, Ordering::Greater) {
                            c.ordered[0].frames[d as usize].at = i;
                            c.ordered[0].frames[d as usize].child_next = false;
                            break;
                        }
                        false
                    } else {
                        true
                    }
                };
                if !spill {
                    continue;
                }
                c.ordered[0].frames[d as usize].bytes = take_page(p, tk, &mut c.ordered[0].spare)?;
            }
            let ord = {
                let page = &c.ordered[0].frames[d as usize].bytes[..u as usize];
                let cell = index_cell(page, h, i)?;
                if cell.local == cell.total {
                    index_record_cmp(
                        &page[cell.payload_off as usize..(cell.payload_off + cell.local) as usize],
                        &keys,
                        &prev_vals,
                        &mut rec,
                    )?
                } else if let Some(ip) = c.source.index
                    && matches!(ip.tail, IndexTail::Clustered(_))
                {
                    if cell.total > reachable_pages(p) * u {
                        return Err(Error::Corrupt);
                    }
                    let head =
                        &page[cell.payload_off as usize..(cell.payload_off + cell.local) as usize];
                    let cap = c.cap.min(MAX_BUFFERED_RECORD);
                    let mut res: Ordering = Ordering::Equal;
                    for k in 1u64..(keys.len() as u64 + 1) {
                        let step = if let Some(need) = local_key_prefix_len(head, cell.total, k)? {
                            index_record_cmp(
                                &head[..need as usize],
                                &(&keys)[..k as usize],
                                &(&prev_vals)[..k as usize],
                                &mut rec,
                            )?
                        } else {
                            if let Ok((h_len, first)) = varint(head, 0)
                                && h_len >= first
                                && h_len <= cell.local
                                && h_len <= cell.total
                                && h_len <= 98_307
                                && key_prefix_end(head, cell.total, k)? > cap
                            {
                                p.err_primary = ABI_BUSY;
                                return Err(Error::Busy);
                            }
                            if let Err(e) = assemble_key_prefix(
                                p,
                                page,
                                cell.payload_off,
                                cell.total,
                                cell.local,
                                k,
                                &mut c.tmp,
                            ) {
                                if matches!(e, Error::Unsupported) {
                                    p.err_primary = ABI_BUSY;
                                    return Err(Error::Busy);
                                }
                                return Err(e);
                            }
                            if c.tmp.len() as u64 > cap {
                                p.err_primary = ABI_BUSY;
                                return Err(Error::Busy);
                            }
                            index_record_cmp(
                                &c.tmp,
                                &(&keys)[..k as usize],
                                &(&prev_vals)[..k as usize],
                                &mut rec,
                            )?
                        };
                        if !matches!(step, Ordering::Equal) {
                            res = step;
                            break;
                        }
                    }
                    res
                } else {
                    assemble_upto(
                        p,
                        page,
                        cell.payload_off,
                        cell.total,
                        cell.local,
                        cell.total,
                        &mut c.tmp,
                    )?;
                    index_record_cmp(&c.tmp, &keys, &prev_vals, &mut rec)?
                }
            };
            if matches!(ord, Ordering::Greater) {
                c.ordered[0].frames[d as usize].at = i;
                c.ordered[0].frames[d as usize].child_next = false;
                break;
            }
        }
        c.mutation = Some(p.mutation);
        Ok(())
    })();
    c.ordered[0].no_shortcut = false;
    result
}

pub fn pull_index(
    p: &mut Pager,
    schema: &Schema,
    q: &Query,
    args: RowArgs<'_>,
    t: TableRef<'_>,
    c: &mut ReadCursor,
    cells: &mut Vec<OwnedVal>,
    sql: SqlState,
) -> Result<bool, Error> {
    if c.remaining == 0 || matches!(c.resume, ScanResume::End) {
        c.resume = ScanResume::End;
        return Ok(false);
    }
    let q_lits = &q.lits;
    let idx_root = if let Some(plan) = c.source.index {
        plan.root
    } else {
        t.root
    };
    ensure_index_current(p, schema, idx_root, q_lits, c)?;
    if matches!(c.resume, ScanResume::End) {
        return Ok(false);
    }
    let Some(i) = {
        let use_bound = c.use_bound_lits;
        cursor_next_lits(&mut c.ordered[0], p, use_bound, &c.bound_lits, q_lits)
    }?
    else {
        if let Some(plan) = c.source.index {
            if c.ordered[0].advance_phase(p, &plan) {
                c.idx_key.clear();
                return Ok(false);
            }
            c.resume = ScanResume::End;
            return Ok(false);
        }
        c.resume = ScanResume::End;
        return Ok(false);
    };
    let u = c.usable;
    let Some(plan) = c.source.index else {
        let depth = c.ordered[0].frames.len() as u64;
        let frame = &c.ordered[0].frames[(depth - 1) as usize];
        let page = &frame.bytes[..u as usize];
        let cell = index_cell(page, frame.layout, i)?;
        if cell.local < cell.total {
            if cell.total <= c.cap {
                if assemble_upto(
                    p,
                    page,
                    cell.payload_off,
                    cell.total,
                    cell.local,
                    cell.total,
                    &mut c.idx_key,
                )
                .is_err()
                {
                    c.idx_key.clear();
                }
            } else if !c.idx_key.is_empty() {
                c.idx_key.clear();
            }
        } else if !c.idx_key.is_empty() {
            c.idx_key.clear();
        }
        let record = TableCell {
            rowid: 0,
            payload_off: cell.payload_off,
            total: cell.total,
            local: cell.local,
        };
        return pull_record(
            p,
            q,
            args,
            t,
            page,
            record,
            &mut c.buf.rec,
            &mut c.buf.bytes,
            &mut c.skip,
            &mut c.tmp,
            cells,
            sql,
        );
    };
    let eff = plan_for_phase(&plan, c.ordered[0].phase);
    let save_key = c.skip == 0 && c.remaining > 1;
    if matches!(plan.tail, IndexTail::Clustered(_)) {
        let unique_eq = is_full_clustered_eq(&plan);
        let top = c.ordered[0].frames.len() as u64 - 1;
        let h = c.ordered[0].frames[top as usize].layout;
        if c.ordered[0].frames[top as usize].bytes.is_empty() {
            let hint = if !matches!(eff.access, IndexAccess::All) {
                ReadHint::Seek
            } else {
                ReadHint::Scan
            };
            let tk = ensure_ticket(p, &mut c.ordered[0].frames[top as usize], hint)?;
            let spill = {
                let page = &page_view(p, tk)?[..u as usize];
                let cell = index_cell(page, h, i)?;
                if cell.local == cell.total {
                    let payload =
                        &page[cell.payload_off as usize..(cell.payload_off + cell.local) as usize];
                    let lits = if c.use_bound_lits {
                        &c.bound_lits
                    } else {
                        q_lits
                    };
                    let ord = clustered_order(payload, &eff, lits)?;
                    if matches!(ord, Ordering::Greater) {
                        if c.ordered[0].advance_phase(p, &plan) {
                            c.idx_key.clear();
                        } else {
                            c.resume = ScanResume::End;
                        }
                        return Ok(false);
                    }
                    if matches!(ord, Ordering::Less) {
                        return Err(Error::Corrupt);
                    }
                    let emitted = pull_local(
                        q,
                        args,
                        t,
                        0,
                        payload,
                        &mut c.buf.rec,
                        &mut c.fields,
                        &mut c.skip,
                        &mut c.tmp,
                        cells,
                        sql,
                    )?;
                    if unique_eq {
                        c.resume = ScanResume::End;
                    } else if emitted && c.remaining > 1 {
                        c.idx_key.clear();
                        c.idx_key.push_bytes(payload);
                    }
                    return Ok(emitted);
                }
                true
            };
            if spill {
                c.ordered[0].frames[top as usize].bytes =
                    take_page(p, tk, &mut c.ordered[0].spare)?;
            }
        }
        let ord0 = &mut c.ordered[0];
        let page = &ord0.frames[top as usize].bytes[..u as usize];
        let cell = index_cell(page, h, i)?;
        let lits = if c.use_bound_lits {
            &c.bound_lits
        } else {
            q_lits
        };
        let head = &page[cell.payload_off as usize..(cell.payload_off + cell.local) as usize];
        let cmp_cols = access_cols(&eff.access);
        let mut local_need: Option<u64> = None;
        let ord = if cell.local == cell.total {
            clustered_order(head, &eff, lits)?
        } else {
            if cell.total > reachable_pages(p) * u {
                return Err(Error::Corrupt);
            }
            local_need = local_key_prefix_len(head, cell.total, cmp_cols)?;
            if let Some(need) = local_need {
                clustered_order_prefix(&head[..need as usize], cell.total, &eff, lits)?
            } else {
                assemble_key_prefix(
                    p,
                    page,
                    cell.payload_off,
                    cell.total,
                    cell.local,
                    cmp_cols,
                    &mut ord0.scratch,
                )?;
                clustered_order_prefix(&ord0.scratch, cell.total, &eff, lits)?
            }
        };
        if matches!(ord, Ordering::Greater) {
            if c.ordered[0].advance_phase(p, &plan) {
                c.idx_key.clear();
            } else {
                c.resume = ScanResume::End;
            }
            return Ok(false);
        }
        if matches!(ord, Ordering::Less) {
            return Err(Error::Corrupt);
        }
        if cell.local < cell.total && save_key && !unique_eq {
            let cap = c.cap.min(MAX_BUFFERED_RECORD);
            let (avail, full_need) = if local_need.is_some() {
                (cell.local, key_prefix_end(head, cell.total, eff.arity)?)
            } else {
                let src = &ord0.scratch;
                let n: u64 = if eff.arity <= cmp_cols {
                    src.len() as u64
                } else {
                    key_prefix_end(src, cell.total, eff.arity)?
                };
                (src.len() as u64, n)
            };
            if full_need <= cap {
                if full_need <= avail {
                    c.idx_key.clear();
                    if local_need.is_some() {
                        c.idx_key.push_bytes(&head[..full_need as usize]);
                    } else {
                        c.idx_key.push_bytes(&ord0.scratch[..full_need as usize]);
                    }
                } else {
                    assemble_upto(
                        p,
                        page,
                        cell.payload_off,
                        cell.total,
                        cell.local,
                        full_need,
                        &mut c.idx_key,
                    )?;
                }
            } else if !c.idx_key.is_empty() {
                c.idx_key.clear();
            }
        } else if !c.idx_key.is_empty() {
            c.idx_key.clear();
        }
        let record = TableCell {
            rowid: 0,
            payload_off: cell.payload_off,
            total: cell.total,
            local: cell.local,
        };
        let emitted = pull_record(
            p,
            q,
            args,
            t,
            page,
            record,
            &mut c.buf.rec,
            &mut c.buf.bytes,
            &mut c.skip,
            &mut c.tmp,
            cells,
            sql,
        )?;
        if unique_eq {
            c.resume = ScanResume::End;
        }
        return Ok(emitted);
    }
    let slots_view: &[u64] = if matches!(plan.tail, IndexTail::Primary(_)) {
        &c.slots
    } else {
        &[]
    };
    let (ord, id) = {
        let use_bound = c.use_bound_lits;
        read_cursor_entry(
            &mut c.ordered[0],
            p,
            u,
            i,
            &eff,
            use_bound,
            &c.bound_lits,
            q_lits,
            save_key,
            &mut c.idx_key,
            &mut c.buf.rec,
            slots_view,
            &mut c.target,
        )
    }?;
    if matches!(ord, Ordering::Greater) {
        if c.ordered[0].advance_phase(p, &plan) {
            c.idx_key.clear();
        } else {
            c.resume = ScanResume::End;
        }
        return Ok(false);
    }
    if matches!(ord, Ordering::Less) {
        return Err(Error::Corrupt);
    }
    if let Some(key) = id {
        // A plan may have dropped a rowid bound from its filter; its range enforces it.
        if key < c.walk.range.lo || key > c.walk.range.hi {
            return Ok(false);
        }
        let allow_fast = p.fast_paths;
        return Ok(match seek_local_rowid(p, t.root, key)? {
            LocalRow::Missing => return Err(Error::Corrupt),
            LocalRow::Local(payload) => {
                if allow_fast && c.fast.count != 0 && c.skip == 0 {
                    {
                        let fast = c.fast;
                        let cap = c.cap;
                        emit_range_fields(fast, payload, key, cap, &mut c.fields, cells)
                    }?;
                    true
                } else {
                    pull_local(
                        q,
                        args,
                        t,
                        key,
                        payload,
                        &mut c.buf.rec,
                        &mut c.fields,
                        &mut c.skip,
                        &mut c.tmp,
                        cells,
                        sql,
                    )?
                }
            }
            LocalRow::Overflow(hit) => {
                c.buf.page.clear();
                c.buf.page.push_bytes(page_view(p, hit.ticket)?);
                pull_record(
                    p,
                    q,
                    args,
                    t,
                    &c.buf.page[..u as usize],
                    hit.cell,
                    &mut c.buf.rec,
                    &mut c.buf.bytes,
                    &mut c.skip,
                    &mut c.tmp,
                    cells,
                    sql,
                )?
            }
        });
    }
    let record = primary_hit(p, t, &c.primary, &c.target, &mut c.buf)?;
    pull_record(
        p,
        q,
        args,
        t,
        &c.buf.page[..u as usize],
        record,
        &mut c.buf.rec,
        &mut c.buf.bytes,
        &mut c.skip,
        &mut c.tmp,
        cells,
        sql,
    )
}

pub fn pull_index_plan(
    p: &mut Pager,
    schema: &Schema,
    plan: &SelectPlan,
    ix: &IndexPlan,
    values: &[OwnedVal],
    c: &mut ReadCursor,
    cells: &mut Vec<OwnedVal>,
) -> Result<StepResult, Error> {
    if c.remaining == 0 || matches!(c.resume, ScanResume::End) {
        c.resume = ScanResume::End;
        return Ok(StepResult::Done);
    }
    let q_lits = &plan.query.lits;
    let u = c.usable;
    ensure_index_current(p, schema, ix.root, q_lits, c)?;
    if matches!(c.resume, ScanResume::End) {
        return Ok(StepResult::Done);
    }
    while c.remaining > 0 {
        let Some(i) = {
            let use_bound = c.use_bound_lits;
            cursor_next_lits(&mut c.ordered[0], p, use_bound, &c.bound_lits, q_lits)
        }?
        else {
            if c.ordered[0].advance_phase(p, ix) {
                c.idx_key.clear();
                continue;
            }
            c.resume = ScanResume::End;
            return Ok(StepResult::Done);
        };
        let eff = plan_for_phase(ix, c.ordered[0].phase);
        let (ord, id) = {
            let use_bound = c.use_bound_lits;
            let save_key = c.remaining > 1;
            read_cursor_entry(
                &mut c.ordered[0],
                p,
                u,
                i,
                &eff,
                use_bound,
                &c.bound_lits,
                q_lits,
                save_key,
                &mut c.idx_key,
                &mut c.buf.rec,
                &[],
                &mut c.target,
            )
        }?;
        if matches!(ord, Ordering::Greater) {
            if c.ordered[0].advance_phase(p, ix) {
                c.idx_key.clear();
                continue;
            }
            c.resume = ScanResume::End;
            return Ok(StepResult::Done);
        }
        if matches!(ord, Ordering::Less) {
            return Err(Error::Corrupt);
        }
        let Some(key) = id else {
            return Err(Error::Corrupt);
        };
        if key < c.walk.range.lo || key > c.walk.range.hi {
            continue;
        }
        match seek_local_rowid(p, plan.range.root, key)? {
            LocalRow::Missing => return Err(Error::Corrupt),
            LocalRow::Local(payload) => {
                {
                    let cap = c.cap;
                    emit_range_fields(plan.range, payload, key, cap, &mut c.fields, cells)
                }?;
                c.remaining -= 1;
                if c.remaining == 0 {
                    c.resume = ScanResume::End;
                }
                return Ok(StepResult::Row);
            }
            LocalRow::Overflow(hit) => {
                c.buf.page.clear();
                c.buf.page.push_bytes(page_view(p, hit.ticket)?);
                let t = cursor_table(schema, &plan.source, &plan.storage)?;
                let args = RowArgs {
                    values,
                    line: None,
                    cap: c.cap,
                };
                if {
                    let sql = live_sql(p);
                    pull_record(
                        p,
                        &plan.query,
                        args,
                        t,
                        &c.buf.page[..u as usize],
                        hit.cell,
                        &mut c.buf.rec,
                        &mut c.buf.bytes,
                        &mut c.skip,
                        &mut c.tmp,
                        cells,
                        sql,
                    )
                }? {
                    c.remaining -= 1;
                    if c.remaining == 0 {
                        c.resume = ScanResume::End;
                    }
                    return Ok(StepResult::Row);
                }
            }
        }
    }
    c.resume = ScanResume::End;
    Ok(StepResult::Done)
}

/// Fast borrowed-leaf point read: zero 4 KiB page copy on local hits, and
/// zero Rec vector churn on single-column non-default local projections.
pub fn pull_point(
    p: &mut Pager,
    q: &Query,
    args: RowArgs<'_>,
    t: TableRef<'_>,
    key: i64,
    c: &mut ReadCursor,
    cells: &mut Vec<OwnedVal>,
    sql: SqlState,
    require_present: bool,
) -> Result<bool, Error> {
    let allow_fast = p.fast_paths;
    match seek_local_rowid(p, t.root, key)? {
        LocalRow::Missing => {
            if require_present {
                Err(Error::Corrupt)
            } else {
                Ok(false)
            }
        }
        LocalRow::Local(payload) => {
            if allow_fast && q.filter.is_none() && c.skip == 0 && q.cols.len() == 1 {
                let kind = q.exprs[q.cols[0].expr.raw as usize].kind;
                if let ExprKind::Col(ci) = kind {
                    if ci == ROWID_COL || is_rowid_col(t, ci) {
                        cells.push(OwnedVal::Int(key));
                        return Ok(true);
                    }
                    if (ci as u64) < t.cols.len() as u64 {
                        let col = &t.cols[ci as usize];
                        if col.slot >= 0 && matches!(col.dflt, Dflt::None) {
                            let v = decode_local_col(
                                payload,
                                col.slot as u64,
                                col.affinity,
                                Val::Null,
                            )?;
                            let buf = Buf {
                                row: payload,
                                lits: &q.lits,
                                agg: &[],
                            };
                            let vn = val_bytes(v, buf).len() as u64;
                            if vn > args.cap {
                                return Err(Error::ResourceLimit);
                            }
                            let mut bytes = 0u64;
                            charge(&mut bytes, 32 + vn)?;
                            cells.push(owned_of(v, buf));
                            return Ok(true);
                        }
                    }
                }
            }
            pull_local(
                q,
                args,
                t,
                key,
                payload,
                &mut c.buf.rec,
                &mut c.fields,
                &mut c.skip,
                &mut c.tmp,
                cells,
                sql,
            )
        }
        LocalRow::Overflow(hit) => {
            c.buf.page.clear();
            c.buf.page.push_bytes(page_view(p, hit.ticket)?);
            pull_record(
                p,
                q,
                args,
                t,
                &c.buf.page[..usable(p) as usize],
                hit.cell,
                &mut c.buf.rec,
                &mut c.buf.bytes,
                &mut c.skip,
                &mut c.tmp,
                cells,
                sql,
            )
        }
    }
}

pub fn next_ordered_leaf(
    p: &mut Pager,
    u: u64,
    c: &mut ReadCursor,
) -> Result<Option<CursorLeaf>, Error> {
    c.usable = u;
    if matches!(c.resume, ScanResume::End) {
        return Ok(None);
    }
    if c.mutation != Some(p.mutation) {
        c.leaf = None;
        c.at = 0;
        let rev = c.walk.reverse;
        let mut range = c.walk.range;
        let prev = c.walk.last;
        if let Some(last) = prev {
            if !rev {
                if last == i64::MAX || last + 1 > range.hi {
                    c.mutation = Some(p.mutation);
                    c.resume = ScanResume::End;
                    return Ok(None);
                }
                if last + 1 > range.lo {
                    range.lo = last + 1;
                }
            } else {
                if last == i64::MIN || last - 1 < range.lo {
                    c.mutation = Some(p.mutation);
                    c.resume = ScanResume::End;
                    return Ok(None);
                }
                if last - 1 < range.hi {
                    range.hi = last - 1;
                }
            }
        }
        c.walk = TableCursor::open(p, c.source.root, rev);
        c.walk.range = range;
        c.mutation = Some(p.mutation);
    }
    loop {
        if let Some(cur) = c.leaf
            && c.at >= cur.end
        {
            if cur.proven && cur.layout.count > 0 {
                c.walk.last = Some(cur.high);
            }
            c.leaf = None;
        }
        if let Some(cur) = c.leaf {
            let stale = match cur.src {
                LeafBytes::Owned => None,
                LeafBytes::Pooled(tk) => {
                    if require_current(&p.pool, tk).is_ok() {
                        None
                    } else {
                        Some(tk.tag.page.raw)
                    }
                }
                LeafBytes::Window(pg, stamp, span) => match p.io.proof_run {
                    Some(run)
                        if run.stamp == stamp
                            && span.len as u64 >= u
                            && (span.off as u64 + span.len as u64) <= p.io.read.len() as u64 =>
                    {
                        None
                    }
                    _ => Some(pg),
                },
            };
            if let Some(pg) = stale {
                page_into(p, pg, &mut c.buf.page)?;
                let next = CursorLeaf {
                    layout: cur.layout,
                    src: LeafBytes::Owned,
                    end: cur.layout.count,
                    proven: false,
                    high: 0,
                };
                c.leaf = Some(next);
                return Ok(Some(next));
            }
            return Ok(Some(cur));
        }
        let Some(got) = next_leaf(&mut c.walk, p)? else {
            c.resume = ScanResume::End;
            return Ok(None);
        };
        let src = match got.page {
            ScanPage::Pooled(tk) => LeafBytes::Pooled(tk),
            ScanPage::Window(span) => match p.io.proof_run {
                Some(run)
                    if run.stride != 0
                        && span.off % run.stride == 0
                        && span.off / run.stride < run.count =>
                {
                    LeafBytes::Window(run.first.page.raw + span.off / run.stride, run.stamp, span)
                }
                _ => {
                    c.buf.page.clear();
                    c.buf.page.push_bytes(scan_view(p, got.page)?);
                    LeafBytes::Owned
                }
            },
        };
        let mut start = 0u64;
        let mut end = got.layout.count;
        let mut proven = false;
        let mut high = 0i64;
        if p.fast_paths
            && let LeafBytes::Pooled(tk) = src
            && !c.walk.reverse
            && got.layout.count > 0
            && u == p.pool.geometry.usable
        {
            let bounded = c.walk.range.lo != i64::MIN || c.walk.range.hi != i64::MAX;
            let sl = if bounded {
                Some(seek_layout(&mut p.pool, tk)?)
            } else {
                cached_seek_layout(&p.pool, tk)
            };
            if let Some(s) = sl {
                if let Some(prev) = c.walk.last
                    && s.low <= prev
                {
                    return Err(Error::Corrupt);
                }
                let page = &slot_bytes(&p.pool, tk.slot)[..u as usize];
                start = if c.walk.range.lo == i64::MIN {
                    0
                } else {
                    leaf_floor(page, got.layout, s, c.walk.range.lo)?
                };
                end = if c.walk.range.hi == i64::MAX {
                    got.layout.count
                } else {
                    leaf_floor(page, got.layout, s, c.walk.range.hi + 1)?
                };
                proven = true;
                high = s.high;
            }
        }
        if start >= end {
            if proven && got.layout.count > 0 {
                c.walk.last = Some(high);
            }
            continue;
        }
        let next = CursorLeaf {
            layout: got.layout,
            src,
            end,
            proven,
            high,
        };
        c.leaf = Some(next);
        c.at = start;
        return Ok(Some(next));
    }
}

pub fn spill_ordered_leaf(p: &Pager, leaf: CursorLeaf, c: &mut ReadCursor) {
    if matches!(leaf.src, LeafBytes::Owned) {
        return;
    }
    c.buf.page.clear();
    match leaf.src {
        LeafBytes::Owned => {}
        LeafBytes::Pooled(tk) => c.buf.page.push_bytes(slot_bytes(&p.pool, tk.slot)),
        LeafBytes::Window(_, _, span) => c.buf.page.push_bytes(view_span(&p.io.read, span)),
    }
    c.leaf = Some(CursorLeaf {
        layout: leaf.layout,
        src: LeafBytes::Owned,
        end: leaf.layout.count,
        proven: false,
        high: 0,
    });
}

pub fn pull_ordered(
    p: &mut Pager,
    q: &Query,
    args: RowArgs<'_>,
    t: TableRef<'_>,
    c: &mut ReadCursor,
    cells: &mut Vec<OwnedVal>,
    sql: SqlState,
) -> Result<bool, Error> {
    if matches!(p.phase, Phase::Opening) || matches!(p.phase, Phase::Poisoned) {
        return Err(Error::Corrupt);
    }
    let u = usable(p);
    let Some(leaf) = next_ordered_leaf(p, u, c)? else {
        return Ok(false);
    };
    let spill = {
        let page = match leaf.src {
            LeafBytes::Owned => &c.buf.page[..u as usize],
            LeafBytes::Pooled(tk) => &slot_bytes(&p.pool, tk.slot)[..u as usize],
            LeafBytes::Window(_, _, span) => &view_span(&p.io.read, span)[..u as usize],
        };
        let mut found_spill: Option<TableCell> = None;
        while c.at < leaf.end {
            let i = if c.walk.reverse {
                leaf.layout.count - c.at - 1
            } else {
                c.at
            };
            c.at += 1;
            let cell = c.walk.cell(page, leaf.layout, i)?;
            if cell.rowid < c.walk.range.lo || cell.rowid > c.walk.range.hi {
                continue;
            }
            if cell.local == cell.total {
                if pull_local(
                    q,
                    args,
                    t,
                    cell.rowid,
                    &page[cell.payload_off as usize..(cell.payload_off + cell.total) as usize],
                    &mut c.buf.rec,
                    &mut c.fields,
                    &mut c.skip,
                    &mut c.tmp,
                    cells,
                    sql,
                )? {
                    return Ok(true);
                }
                continue;
            }
            found_spill = Some(cell);
            break;
        }
        found_spill
    };
    let Some(cell) = spill else {
        return Ok(false);
    };
    spill_ordered_leaf(p, leaf, c);
    pull_record(
        p,
        q,
        args,
        t,
        &c.buf.page[..u as usize],
        cell,
        &mut c.buf.rec,
        &mut c.buf.bytes,
        &mut c.skip,
        &mut c.tmp,
        cells,
        sql,
    )
}

#[inline]
pub fn pull_range_plan(
    p: &mut Pager,
    cat: &Catalog,
    plan: &SelectPlan,
    values: &[OwnedVal],
    c: &mut ReadCursor,
    cells: &mut Vec<OwnedVal>,
) -> Result<StepResult, Error> {
    if matches!(p.phase, Phase::Opening) || matches!(p.phase, Phase::Poisoned) {
        return Err(Error::Corrupt);
    }
    if c.schema_epoch != Some(cat.epoch) {
        if plan.range.table >= cat.schema.tables.len() as u64
            || cat.schema.tables[plan.range.table as usize].root != plan.range.root
        {
            return Err(Error::Corrupt);
        }
        c.schema_epoch = Some(cat.epoch);
    }
    if c.remaining > 0
        && c.mutation == Some(p.mutation)
        && let Some(cur) = c.leaf
        && cur.proven
        && c.at < cur.end
        && let LeafBytes::Pooled(tk) = cur.src
        && require_current(&p.pool, tk).is_ok()
    {
        let u = c.usable;
        let page = &slot_bytes(&p.pool, tk.slot)[..u as usize];
        let ptr = cur.layout.first + 2 * c.at;
        let off = ((page[ptr as usize] as u64) << 8) | page[(ptr + 1) as usize] as u64;
        let (total, key_at) = page_varint(page, off);
        let (raw_id, body) = page_varint(page, key_at);
        if key_at != 0
            && body != 0
            && total > 0
            && u >= MIN_USABLE_SIZE
            && total <= u - 35
            && body <= u
            && total <= u - body
        {
            let rowid = raw_id as i64;
            c.at += 1;
            c.walk.last = Some(rowid);
            {
                let cap = c.cap;
                emit_range_fields(
                    plan.range,
                    &page[body as usize..(body + total) as usize],
                    rowid,
                    cap,
                    &mut c.fields,
                    cells,
                )
            }?;
            c.remaining -= 1;
            if c.remaining == 0 {
                c.leaf = None;
                c.resume = ScanResume::End;
            } else if c.at >= cur.end {
                c.leaf = None;
            }
            return Ok(StepResult::Row);
        }
    }
    pull_range_slow(p, &cat.schema, plan, values, c, cells)
}

pub fn pull_range_slow(
    p: &mut Pager,
    schema: &Schema,
    plan: &SelectPlan,
    values: &[OwnedVal],
    c: &mut ReadCursor,
    cells: &mut Vec<OwnedVal>,
) -> Result<StepResult, Error> {
    let u = usable(p);
    while c.remaining > 0 {
        let Some(leaf) = next_ordered_leaf(p, u, c)? else {
            return Ok(StepResult::Done);
        };
        if c.at >= leaf.end {
            continue;
        }
        let i = if c.walk.reverse {
            leaf.layout.count - c.at - 1
        } else {
            c.at
        };
        c.at += 1;
        let spill = {
            let page = match leaf.src {
                LeafBytes::Owned => &c.buf.page[..u as usize],
                LeafBytes::Pooled(tk) => &slot_bytes(&p.pool, tk.slot)[..u as usize],
                LeafBytes::Window(_, _, span) => &view_span(&p.io.read, span)[..u as usize],
            };
            let cell = c.walk.cell(page, leaf.layout, i)?;
            if cell.rowid >= c.walk.range.lo && cell.rowid <= c.walk.range.hi {
                if cell.local == cell.total {
                    let payload =
                        &page[cell.payload_off as usize..(cell.payload_off + cell.total) as usize];
                    {
                        let cap = c.cap;
                        emit_range_fields(
                            plan.range,
                            payload,
                            cell.rowid,
                            cap,
                            &mut c.fields,
                            cells,
                        )
                    }?;
                    c.remaining -= 1;
                    return Ok(StepResult::Row);
                }
                Some(cell)
            } else {
                None
            }
        };
        let Some(cell) = spill else {
            continue;
        };
        spill_ordered_leaf(p, leaf, c);
        let t = cursor_table(schema, &plan.source, &plan.storage)?;
        let args = RowArgs {
            values,
            line: None,
            cap: c.cap,
        };
        if {
            let sql = live_sql(p);
            pull_record(
                p,
                &plan.query,
                args,
                t,
                &c.buf.page[..u as usize],
                cell,
                &mut c.buf.rec,
                &mut c.buf.bytes,
                &mut c.skip,
                &mut c.tmp,
                cells,
                sql,
            )
        }? {
            c.remaining -= 1;
            return Ok(StepResult::Row);
        }
    }
    Ok(StepResult::Done)
}

/// Emit one pre-sorted row, materializing each compact cell from `order_rows.arena`.
#[inline]
pub fn pull_flat(c: &mut ReadCursor, cells: &mut Vec<OwnedVal>) -> bool {
    if c.order_rows.pos >= c.order_rows.end {
        c.resume = ScanResume::End;
        return false;
    }
    let w = c.order_rows.width;
    let base = c.order_rows.slots[c.order_rows.pos as usize].idx as u64 * w;
    c.order_rows.pos += 1;
    if c.order_rows.pos == c.order_rows.end {
        c.resume = ScanResume::End;
    }
    let arena = &c.order_rows.arena;
    for j in 0..w {
        let cell = order_cell_to_owned(c.order_rows.vals[(base + j) as usize], arena);
        cells.push(cell);
    }
    true
}

pub fn pull_next_clocked(
    p: &mut Pager,
    schema: &Schema,
    q0: &Query,
    values: &[OwnedVal],
    t: TableRef<'_>,
    c: &mut ReadCursor,
    cells: &mut Vec<OwnedVal>,
    live: SqlState,
) -> Result<StepResult, Error> {
    let mut cq = std::mem::take(&mut c.clocked_query);
    let result: Result<_, Error> = (|| {
        let fresh = cq.is_empty();
        if fresh {
            cq.reserve(1);
            cq.push(q0.clone());
        }
        let prev_ns = cq[0].sql.now_ns;
        cq[0].sql = live;
        if fresh || prev_ns != live.now_ns {
            refresh_defaults(&mut cq[0], t, live.now_ns);
        }
        pull_next_live(p, schema, &cq[0], values, t, c, cells, live)
    })();
    c.clocked_query = cq;
    result
}

pub fn pull_next(
    p: &mut Pager,
    schema: &Schema,
    q0: &Query,
    values: &[OwnedVal],
    t: TableRef<'_>,
    c: &mut ReadCursor,
    cells: &mut Vec<OwnedVal>,
) -> Result<StepResult, Error> {
    let live = live_sql(p);
    if has_clock_defaults(q0, t) {
        return pull_next_clocked(p, schema, q0, values, t, c, cells, live);
    }
    pull_next_live(p, schema, q0, values, t, c, cells, live)
}

pub fn pull_next_live(
    p: &mut Pager,
    schema: &Schema,
    q: &Query,
    values: &[OwnedVal],
    t: TableRef<'_>,
    c: &mut ReadCursor,
    cells: &mut Vec<OwnedVal>,
    live: SqlState,
) -> Result<StepResult, Error> {
    let args = RowArgs {
        values,
        line: None,
        cap: c.cap,
    };
    while c.remaining > 0 {
        let visible = match c.resume {
            ScanResume::End => return Ok(StepResult::Done),
            ScanResume::Stored => {
                let Some(r) = c.rows.pop().ok_or(NotFound {}).ok() else {
                    return Ok(StepResult::Done);
                };
                *cells = r.vals;
                true
            }
            ScanResume::Flat => {
                if pull_flat(c, cells) {
                    true
                } else {
                    return Ok(StepResult::Done);
                }
            }
            ScanResume::Singleton => {
                let line = if !q.value_rows.is_empty() {
                    if c.at == q.value_rows.len() as u64 {
                        return Ok(StepResult::Done);
                    }
                    c.at += 1;
                    Some(c.at - 1)
                } else {
                    c.resume = ScanResume::End;
                    None
                };
                let row = RowView {
                    table: t,
                    payload: b"",
                    types: &[],
                    offsets: &[],
                    values: &[],
                    aggs: &[],
                    rowid: 0,
                    sql: live,
                    wins: None,
                    missing: false,
                };
                {
                    let args = RowArgs {
                        values,
                        line,
                        cap: c.cap,
                    };
                    pull_row(q, &row, args, &mut c.skip, &mut c.tmp, cells)
                }?
            }
            ScanResume::Index => pull_index(p, schema, q, args, t, c, cells, live)?,
            ScanResume::Point(key) => {
                c.resume = ScanResume::End;
                pull_point(p, q, args, t, key, c, cells, live, false)?
            }
            ScanResume::Rowids => {
                if c.at >= c.rowids.len() as u64 {
                    c.resume = ScanResume::End;
                    return Ok(StepResult::Done);
                }
                let key = c.rowids[c.at as usize];
                c.at += 1;
                let forced =
                    !q.sources.is_empty() && matches!(q.sources[0].hint, IndexHint::Force(_));
                if !forced && (key < c.walk.range.lo || key > c.walk.range.hi) {
                    false
                } else {
                    {
                        let require_present = c.rowids_presence == RowidsPresence::Required
                            && c.mutation == Some(p.mutation);
                        pull_point(p, q, args, t, key, c, cells, live, require_present)
                    }?
                }
            }
            ScanResume::Ordered => pull_ordered(p, q, args, t, c, cells, live)?,
        };
        if visible {
            c.remaining -= 1;
            return Ok(StepResult::Row);
        }
    }
    Ok(StepResult::Done)
}

pub fn resume_read_in(
    s: &mut Session,
    reading: &mut Vec<PendingRead>,
    cells: &mut Vec<OwnedVal>,
) -> Result<StepResult, Error> {
    if reading.is_empty() {
        return Ok(StepResult::Done);
    }
    if !catalog_current(s) {
        s.pager.err_primary = ABI_BUSY;
        return Err(Error::Busy);
    }
    let Some(cat) = &s.catalog else {
        return Err(Error::Corrupt);
    };
    resume_cursor(&mut s.pager, &cat.schema, &mut reading[0], cells)
}

pub fn resume_cursor(
    p: &mut Pager,
    schema: &Schema,
    active: &mut PendingRead,
    cells: &mut Vec<OwnedVal>,
) -> Result<StepResult, Error> {
    if matches!(active.cursor.resume, ScanResume::End) || active.cursor.remaining == 0 {
        return Ok(StepResult::Done);
    }
    if matches!(active.cursor.resume, ScanResume::Flat) {
        if !pull_flat(&mut active.cursor, cells) {
            return Ok(StepResult::Done);
        }
        active.cursor.remaining -= 1;
        return Ok(StepResult::Row);
    }
    if matches!(active.cursor.resume, ScanResume::Stored) {
        let Some(r) = active.cursor.rows.pop().ok_or(NotFound {}).ok() else {
            return Ok(StepResult::Done);
        };
        *cells = r.vals;
        active.cursor.remaining -= 1;
        return Ok(StepResult::Row);
    }
    let Some(qb) = &active.query else {
        return Err(Error::Corrupt);
    };
    let t = cursor_table(schema, &active.cursor.source, &active.columns)?;
    pull_next(p, schema, qb, &[], t, &mut active.cursor, cells)
}

// ---- batched FFI drain helpers ------------------------------------------------
pub const DRAIN_ROW_OK: u8 = 0;

pub const DRAIN_ROW_FULL: u8 = 1;

pub const DRAIN_ROW_TOO_BIG: u8 = 2;

pub const DRAIN_ROW_BAIL: u8 = 3;

pub const DRAIN_BATCH_MAX: u64 = 129;

pub const DRAIN_MAX_BYTES: u64 = 0x07ff_0000;

#[inline(always)]
pub fn drain_read_int(page: &[u8], u: u64, body: u64, total: u64, off: u64, st: u8) -> i64 {
    if st >= 8 {
        return st.wrapping_sub(8) as i64;
    }
    if body.wrapping_add(off).wrapping_add(8) <= u {
        return fast_page_int8(page, body.wrapping_add(off), st);
    }
    page_int(
        &page[body as usize..body.wrapping_add(total) as usize],
        off,
        st,
    )
}

#[inline]
pub fn drain_emit_packed_col(
    rf: RangeField,
    rowid: i64,
    page: &[u8],
    u: u64,
    body: u64,
    total: u64,
    fcount: u64,
    types: u64,
    offs: u64,
    out_idx: u64,
    tags: &mut [u8],
    vals: &mut [u64],
    bytes: &mut [u8],
    byte_cap: u64,
    bp: &mut u64,
    row_bytes: &mut u64,
) -> u8 {
    if rf.slot == RANGE_ROWID {
        tags[out_idx as usize] = ABI_INTEGER as u8;
        vals[out_idx as usize] = rowid as u64;
        return DRAIN_ROW_OK;
    }
    let si = rf.slot as u64;
    if si >= fcount {
        tags[out_idx as usize] = ABI_NULL as u8;
        vals[out_idx as usize] = 0;
        return DRAIN_ROW_OK;
    }
    let sh = (si & 7) << 3;
    let st = (types.wrapping_shr(sh as u32) & 0xff) as u8;
    if st == 0 {
        tags[out_idx as usize] = ABI_NULL as u8;
        vals[out_idx as usize] = 0;
        return DRAIN_ROW_OK;
    }
    let off = offs.wrapping_shr(sh as u32) & 0xff;
    if st <= 9 && st != 7 {
        let iv = drain_read_int(page, u, body, total, off, st);
        if matches!(rf.affinity, Affinity::Real) {
            tags[out_idx as usize] = ABI_FLOAT as u8;
            vals[out_idx as usize] = (iv as f64).to_bits();
        } else {
            tags[out_idx as usize] = ABI_INTEGER as u8;
            vals[out_idx as usize] = iv as u64;
        }
        return DRAIN_ROW_OK;
    }
    if st == 7 {
        if off.wrapping_add(8) > total {
            return DRAIN_ROW_BAIL;
        }
        let bits = load_u64_le(page, body.wrapping_add(off)).swap_bytes();
        if f64::from_bits(bits).is_nan() {
            tags[out_idx as usize] = ABI_NULL as u8;
            vals[out_idx as usize] = 0;
        } else {
            tags[out_idx as usize] = ABI_FLOAT as u8;
            vals[out_idx as usize] = bits;
        }
        return DRAIN_ROW_OK;
    }
    let slen = st.wrapping_sub(12) as u64 >> 1;
    let tag = if (st & 1) != 0 {
        ABI_TEXT as u8
    } else {
        ABI_BLOB as u8
    };
    if slen == 0 {
        tags[out_idx as usize] = tag;
        vals[out_idx as usize] = 0;
        return DRAIN_ROW_OK;
    }
    *row_bytes = (*row_bytes).wrapping_add(slen.wrapping_add(1));
    if slen >= byte_cap.wrapping_sub(*bp) {
        return if *row_bytes > byte_cap {
            DRAIN_ROW_TOO_BIG
        } else {
            DRAIN_ROW_FULL
        };
    }
    let end_b = (*bp).wrapping_add(slen);
    let src_off = body.wrapping_add(off);
    copy_bytes_exact(
        &mut bytes[*bp as usize..end_b as usize],
        &page[src_off as usize..src_off.wrapping_add(slen) as usize],
    );
    bytes[end_b as usize] = 0;
    tags[out_idx as usize] = tag;
    vals[out_idx as usize] = (*bp << 32) | slen;
    *bp = end_b.wrapping_add(1);
    DRAIN_ROW_OK
}
