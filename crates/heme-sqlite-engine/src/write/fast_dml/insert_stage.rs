use crate::*;

/// Runs a bulk UPDATE scan inside an open `begin_statement` boundary (script
/// `Database.exec` or deferred/autocommit `start_change`). Leaves `s.pager.sql`
/// untouched so the caller publishes counts only after `accept_statement`.
pub fn try_bound_update_scan(
    s: &mut Session,
    cat: &Catalog,
    prog: &Program,
    values: &[OwnedVal],
) -> Result<Option<Outcome>, Error> {
    if !s.pager.fast_paths {
        return Ok(None);
    }
    if !s.draining.is_empty()
        || !in_transaction(&s.pager)
        || !matches!(s.pager.phase, Phase::Editing)
    {
        return Ok(None);
    }
    if !writer_access(s.pager.lease.access)
        || (matches!(s.pager.lease.access, Access::SharedWriter) && !s.pager.tx_write_lock)
    {
        return Ok(None);
    }
    if s.rules.foreign_keys && s.rules.log.live.len() != 0 {
        return Ok(None);
    }
    if prog.epoch != cat.epoch
        || cat.epoch != s.pager.schema_epoch
        || !prog.holes.is_empty()
        || values.len() as u64 != prog.parameter_count as u64
    {
        return Ok(None);
    }
    let ProgramBody::Update(m) = &prog.body else {
        return Ok(None);
    };
    if m.deferred || !fd_within_arena(&m.query, values) {
        return Ok(None);
    }
    let Some(FastDml::UpdateScan(fast)) = fast_update_plan(cat, m) else {
        return Ok(None);
    };
    if !fd_table(cat, fast.table) || needs_events(cat, &s.rules, fast.table) {
        return Ok(None);
    }
    if s.rules.foreign_keys && validate_references(cat, prog, b"").is_err() {
        return Ok(None);
    }
    let result: Result<_, Error> = (|| {
        s.rules.callbacks = false;
        s.rules.repair = false;
        seed_attempt(&mut s.pager);
        stamp_sql_clock(&mut s.pager);
        let before = s.pager.mutation;
        let Some(n) = run_update_scan(s, cat, &fast, &m.query, values, before, false)? else {
            return Ok(None);
        };
        if n != 0 && matches!(s.facts.current, ClassWork::Unavailable) {
            s.facts.current = ClassWork::Active(Vec::new());
        }
        {
            let current = s.pager.mutation;
            mu_advance(&mut s.facts, cat.epoch, before, current)
        };
        let base_total = s.pager.sql.total_changes;
        let total = base_total + n;
        let attempt = DmlAttempt {
            changes: n,
            total_changes: total,
            aborted_total: base_total,
            last_insert_rowid: s.pager.sql.last_insert_rowid,
        };
        s.pager.attempt = attempt;
        Ok(Some(Outcome {
            rows: 0,
            peak_rows: 0,
            plan: Plan::NoTable,
            changes: n,
            total_changes: total,
            last_insert_rowid: attempt.last_insert_rowid,
            used_outer: false,
            used_non_trig_outer: false,
            ran: false,
        }))
    })();
    {
        s.insert.row.vals.clear();
        s.insert.cells.clear();
        ss_clear_encoded(&mut s.insert.record);
    }
    result
}

pub fn run_update_scan(
    s: &mut Session,
    cat: &Catalog,
    fast: &FastUpdateScan,
    q: &Query,
    values: &[OwnedVal],
    before: Epoch,
    poison_on_err: bool,
) -> Result<Option<i64>, Error> {
    s.rules.schema_used = true;
    // local_filter drops a bound rowid comparison as exact; its operand
    // narrows the walk only now.
    let mut range = RowRange {
        lo: i64::MIN,
        hi: i64::MAX,
    };
    if let Some(e) = q.filter {
        narrow_bound(
            q,
            writable_ref(&cat.schema.tables[fast.table.raw as usize]),
            e,
            values,
            &mut range,
        );
    }
    let tracked = fd_tracked(&s.facts, fast.table, &fast.sets, false);
    let result: Result<_, Error> = (|| {
        let (n, used_arith) = if range.lo > range.hi {
            (0, false)
        } else {
            match fd_try_arith1(s, cat, fast, values, tracked, range, FdPass::Prove)? {
                ArithWalk::Done(count) => (count, true),
                ArithWalk::Reject => return Ok(None),
                ArithWalk::Fallback => {
                    let Some((count, _)) =
                        fd_walk(s, fast, q, range, values, tracked, FdPass::Prove)?
                    else {
                        return Ok(None);
                    };
                    (count, false)
                }
            }
        };
        s.insert.mark = None;
        if used_arith {
            if n > 0 {
                match fd_try_arith1(s, cat, fast, values, tracked, range, FdPass::Write)? {
                    ArithWalk::Done(k) => {
                        if k != n {
                            return Err(Error::Corrupt);
                        }
                    }
                    ArithWalk::Reject | ArithWalk::Fallback => return Err(Error::Corrupt),
                }
            }
            return Ok(Some(n));
        }
        let mut done = 0i64;
        while done < n {
            let Some((k, resized)) = fd_walk(s, fast, q, range, values, tracked, FdPass::Write)?
            else {
                return Err(Error::Corrupt);
            };
            done += k;
            let Some(id) = resized else {
                break;
            };
            if fd_update_row(s, fast.table, &fast.sets, id, values, &q.lits, tracked)? != Some(1) {
                return Err(Error::Corrupt);
            }
            done += 1;
            if id == i64::MAX {
                break;
            }
            range.lo = id + 1;
        }
        if done != n {
            return Err(Error::Corrupt);
        }
        Ok(Some(n))
    })();
    if result.is_err() && poison_on_err && s.pager.mutation != before {
        s.pager.phase = Phase::Poisoned;
    }
    result
}

/// Validate the full local record header into stack `fields` (ncols <= 32).
/// Returns false when the field count differs from `ncols`; trailing invalid
/// serial types or length mismatches still fail Error.
#[inline]
pub fn fd_decode_full(record: &[u8], ncols: u64, fields: &mut LocalFields) -> Result<bool, Error> {
    let mut c = SerialCursor::open(record, record.len() as u64).map_err(|e| layout_error(e))?;
    let hdr = &record[..c.len as usize];
    fields.count = 0;
    while c.at < c.len {
        let off = c.body;
        let (serial, _) = c.field(hdr).map_err(|e| layout_error(e))?;
        if fields.count < ncols {
            fields.offs[fields.count as usize] = off;
            fields.types[fields.count as usize] = serial;
        }
        fields.count += 1;
    }
    c.finish().map_err(|e| layout_error(e))?;
    Ok(fields.count == ncols)
}

#[inline]
pub fn fd_value_local(
    rhs: FastRhs,
    aff: Affinity,
    record: &[u8],
    fields: &LocalFields,
    values: &[OwnedVal],
    lits: &[u8],
) -> Option<FastCell> {
    match rhs {
        FastRhs::Value(v) => match v {
            FastValue::Slot(n) => {
                if (n as u64) < values.len() as u64 {
                    fd_coerce(&values[n as usize], n, aff)
                } else {
                    None
                }
            }
            FastValue::Int(i) => fd_number(Val::Int(i), aff, AffinitySource::Real),
            FastValue::Real(r) => fd_number(Val::Real(r), aff, AffinitySource::Real),
            FastValue::Null => Some(FastCell::Null),
            FastValue::LitText(off, len) => fd_coerce_lit_text(off, len, lits, aff),
            FastValue::LitBlob(off, len) => fd_coerce_lit_blob(off, len, lits),
        },
        FastRhs::Arith(field, op, k) => {
            let sf = field as u64;
            if sf >= fields.count {
                return None;
            }
            let ty = fields.types[sf as usize];
            if !serial_is_int(ty) {
                return None;
            }
            let Some(Some(b)) = fd_integer(k, values) else {
                return None;
            };
            let a = page_int(record, fields.offs[sf as usize], ty as u8);
            let r = if op == OP_ADD {
                add_i(a, b)
            } else if op == OP_SUB {
                sub_i(a, b)
            } else {
                mul_i(a, b)
            };
            let Some(i) = r else {
                return None;
            };
            fd_number(Val::Int(i), aff, AffinitySource::Real)
        }
    }
}

/// Narrow same-serial integer fast path (caller proved no duplicate SET fields).
/// Returns false without modifying `out` on any width change, NULL, TEXT, REAL,
/// overflow, or STRICT refusal so the caller falls back to fd_splice.
#[inline]
pub fn fd_try_same_int(
    sets: &[FastSet],
    t: &Table,
    rules: &Rules,
    record: &[u8],
    fields: &LocalFields,
    values: &[OwnedVal],
    lits: &[u8],
    emit: bool,
    payload_off: u64,
    out: &mut Encoded,
) -> bool {
    let has_strict = !rules.strict.is_empty();
    let mut vals = [0i64; 8];
    let mut tys = [0u64; 8];
    for j in 0..sets.len() as u64 {
        let set = sets[j as usize];
        let f = set.field as u64;
        if f >= fields.count {
            return false;
        }
        let old_ty = fields.types[f as usize];
        if !serial_is_int(old_ty) {
            return false;
        }
        let Some(FastCell::Int(v)) = fd_value_local(
            set.rhs,
            t.cols[set.col as usize].affinity,
            record,
            fields,
            values,
            lits,
        ) else {
            return false;
        };
        let ty = serial_int(v);
        if ty != old_ty {
            return false;
        }
        if has_strict && !strict_admits(rules.strict[set.col as usize], ty) {
            return false;
        }
        vals[j as usize] = v;
        tys[j as usize] = ty;
    }
    if !emit {
        return true;
    }
    for j in 0..sets.len() as u64 {
        let ty = tys[j as usize];
        let w = tr_int_width(ty);
        if w == 0 {
            continue;
        }
        let at = fields.offs[sets[j as usize].field as u64 as usize];
        if fd_int_be(record, at, ty) == vals[j as usize] {
            continue;
        }
        let src = out.bytes.len() as u64;
        tr_put_int(&mut out.bytes, vals[j as usize], w);
        out.ops
            .push(Op::Copy((payload_off + at) as u32, src as u32, w as u32));
    }
    true
}

/// Whether a scan walk proves its rows or writes them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FdPass {
    Prove,
    Write,
}

#[derive(Clone, Copy, Debug)]
pub enum ArithWalk {
    Done(i64),
    Reject,
    Fallback,
}

/// Specialized scan walk for unfiltered `UPDATE t SET c = c op k` on a non-REAL,
/// non-TEXT column where every matching row has a 1-byte header, small serial types,
/// an integer value, and unchanged serial type (`nt == f_ty`). Writes each dirty leaf
/// with a single `Patch.Replace` over `[content, usable)` instead of per-row `Op.Copy`
/// programs. `run_update_scan` only runs `.Write` here when `.Prove` returned `.Done`;
/// `.Fallback` routes both passes through the general `fd_walk`.
pub fn fd_walk_arith1(
    s: &mut Session,
    primary: &TreeSpec,
    range: RowRange,
    ncols: u64,
    field: u64,
    op: u8,
    bv: i64,
    pass: FdPass,
) -> Result<ArithWalk, Error> {
    let usable = s.pager.pool.geometry.usable;
    if usable < 35 {
        return Ok(ArithWalk::Fallback);
    }
    let max_local = usable - 35;
    let is_write = matches!(pass, FdPass::Write);
    let bounded_lo = range.lo > i64::MIN;
    let bounded_hi = range.hi < i64::MAX;
    let mut n = 0i64;
    let mut c = TableCursor::open(&s.pager, primary.root.raw, false);
    c.range = range;
    while let Some(node) = c.pending.pop().ok_or(NotFound {}).ok() {
        c.visit(node)?;
        let leaf = PageId { raw: node.pgno };
        let ticket = fetch(&mut s.pager, leaf, VisibilityAt::Current, ReadHint::Scan)?;
        let (mut dirty, mut dirty_base, mut fallback) = (false, 0, false);
        let mut is_branch = false;
        {
            let page = &page_view(&s.pager, ticket)?[..usable as usize];
            let h = page_layout(page, page_header_off(node.pgno))?;
            if h.kind != PAGE_LEAF_TABLE {
                c.expand(page, node, h)?;
                is_branch = true;
            } else {
                let first = h.first;
                let content = h.content;
                for i in 0..h.count {
                    let off = load_u16_be(page, first + 2 * i) as u64;
                    if off < content || off >= usable {
                        return Err(Error::Corrupt);
                    }
                    let (total, p1) = page_varint(page, off);
                    if p1 == 0 {
                        return Err(Error::Truncated);
                    }
                    let (raw_id, p2) = page_varint(page, p1);
                    if p2 == 0 {
                        return Err(Error::Truncated);
                    }
                    if total == 0 {
                        return Err(Error::Corrupt);
                    }
                    if total > max_local {
                        let _ = local_extent(page, p2, total, usable, PayloadKind::Table)?;
                    } else if p2 > usable || total > usable - p2 {
                        return Err(Error::Corrupt);
                    }
                    let id = raw_id as i64;
                    match c.last {
                        Some(prev) => {
                            if id <= prev {
                                return Err(Error::Corrupt);
                            }
                        }
                        None => {}
                    }
                    c.last = Some(id);
                    if bounded_lo && id < range.lo {
                        continue;
                    }
                    if bounded_hi && id > range.hi {
                        continue;
                    }
                    if total > max_local {
                        if is_write {
                            return Err(Error::Corrupt);
                        }
                        return Ok(ArithWalk::Reject);
                    }
                    let hdr_len = page[p2 as usize] as u64;
                    if hdr_len >= 0x80 {
                        fallback = true;
                        break;
                    }
                    if hdr_len == 0 || hdr_len > total {
                        return Err(Error::Corrupt);
                    }
                    let (mut body, mut col, mut f_ty, mut f_off) = (hdr_len, 0u64, 0u64, 0u64);
                    let small = 'find_1: {
                        for k in 1..hdr_len {
                            let b = page[(p2 + k) as usize] as u64;
                            if b >= 0x80 {
                                break 'find_1 false;
                            }
                            if b == 10 || b == 11 {
                                return Err(Error::Unsupported);
                            }
                            let w = fd_small_serial_len(b);
                            if w > total - body {
                                return Err(Error::Corrupt);
                            }
                            if col == field {
                                f_ty = b;
                                f_off = body;
                            }
                            body += w;
                            col += 1;
                        }
                        true
                    };
                    if !small {
                        fallback = true;
                        break;
                    }
                    if body != total {
                        return Err(Error::Corrupt);
                    }
                    if col != ncols {
                        if is_write {
                            return Err(Error::Corrupt);
                        }
                        return Ok(ArithWalk::Reject);
                    }
                    if !serial_is_int(f_ty) {
                        fallback = true;
                        break;
                    }
                    let av = fd_int_be(page, p2 + f_off, f_ty);
                    let r = if op == OP_ADD {
                        add_i(av, bv)
                    } else if op == OP_SUB {
                        sub_i(av, bv)
                    } else {
                        mul_i(av, bv)
                    };
                    let Some(nv) = r else {
                        return Ok(ArithWalk::Reject);
                    };
                    let nt = serial_int(nv);
                    if nt != f_ty {
                        fallback = true;
                        break;
                    }
                    n += 1;
                    if is_write && nv != av {
                        let w = tr_int_width(nt);
                        if w != 0 {
                            if !dirty {
                                dirty = true;
                                dirty_base = content;
                                let span = usable - content;
                                if (s.tree.out.bytes.len() as u64) < span {
                                    s.tree.out.bytes.resize(span as usize, 0);
                                } else if s.tree.out.bytes.len() as u64 > span {
                                    s.tree.out.bytes.truncate(span as usize);
                                }
                                copy_bytes(&mut s.tree.out.bytes, 0, page, content, span);
                            }
                            fd_put_int_at(&mut s.tree.out.bytes, p2 + f_off - dirty_base, nv, w);
                        }
                    }
                }
            }
        }
        if is_branch {
            continue;
        }
        if dirty {
            tr_maybe_materialize(&mut s.pager)?;
            let permit = permit_page(&s.pager, leaf, WriteCause::Existing)?;
            let w = writable_known(&mut s.pager, permit, ticket)?;
            {
                let patch = Patch::Replace(dirty_base as u32, &s.tree.out.bytes);
                patch_page(&mut s.pager, w, patch)
            }?;
        }
        if fallback {
            if is_write {
                return Err(Error::Corrupt);
            }
            return Ok(ArithWalk::Fallback);
        }
    }
    Ok(ArithWalk::Done(n))
}

/// Dispatch `fd_walk_arith1` when `fast` is an unfiltered single-column `c = c op k`
/// integer update; otherwise return `.Fallback` for the general `fd_walk`.
pub fn fd_try_arith1(
    s: &mut Session,
    cat: &Catalog,
    fast: &FastUpdateScan,
    values: &[OwnedVal],
    tracked: bool,
    range: RowRange,
    pass: FdPass,
) -> Result<ArithWalk, Error> {
    let sets = &fast.sets;
    if tracked || sets.len() != 1 || !fast.filter.preds.is_empty() || !fast.filter.sets.is_empty() {
        return Ok(ArithWalk::Fallback);
    }
    let rules = &cat.tables[fast.table.raw as usize];
    if !rules.strict.is_empty() {
        return Ok(ArithWalk::Fallback);
    }
    let primary = &cat.trees[rules.primary.raw as usize];
    let ncols = primary.slots.len() as u64;
    let set = sets[0];
    let f = set.field as u64;
    if ncols > 32 || f >= ncols {
        return Ok(ArithWalk::Fallback);
    }
    let aff = cat.schema.tables[fast.table.raw as usize].cols[set.col as usize].affinity;
    if matches!(aff, Affinity::Text) || matches!(aff, Affinity::Real) {
        return Ok(ArithWalk::Fallback);
    }
    let FastRhs::Arith(sf, op, kv) = set.rhs else {
        return Ok(ArithWalk::Fallback);
    };
    if sf != set.field {
        return Ok(ArithWalk::Fallback);
    }
    let Some(Some(bv)) = fd_integer(kv, values) else {
        return Ok(ArithWalk::Fallback);
    };
    fd_walk_arith1(s, primary, range, ncols, f, op, bv, pass)
}

/// One forward walk over the rows of range the filter keeps: how many, and
/// the first that changes size when writing, which ends the walk uncounted
/// for the caller to rewrite. .None needs ordinary DML. A writing walk
/// patches each leaf's equal-size rewrites in one program.
pub fn fd_walk(
    s: &mut Session,
    fast: &FastUpdateScan,
    q: &Query,
    range: RowRange,
    values: &[OwnedVal],
    tracked: bool,
    pass: FdPass,
) -> Result<Option<(i64, Option<i64>)>, Error> {
    let Some(cat) = &s.catalog else {
        return Ok(None);
    };
    let t = &cat.schema.tables[fast.table.raw as usize];
    let rules = &cat.tables[fast.table.raw as usize];
    let primary = &cat.trees[rules.primary.raw as usize];
    let usable = s.pager.pool.geometry.usable;
    let sets = &fast.sets;
    let ncols = primary.slots.len() as u64;
    let mut set_need = 0u64;
    let mut can_slim = !tracked && ncols <= 32 && (sets.len() as u64) <= FD_MAX_SETS;
    if can_slim {
        for j in 0..sets.len() as u64 {
            let f = sets[j as usize].field as u64;
            if f + 1 > set_need {
                set_need = f + 1;
            }
            if let FastRhs::Arith(sf, _, _) = sets[j as usize].rhs
                && sf as u64 + 1 > set_need
            {
                set_need = sf as u64 + 1;
            }
            for prev in 0..j {
                if sets[prev as usize].field == sets[j as usize].field {
                    can_slim = false;
                }
            }
        }
        if set_need > ncols {
            can_slim = false;
        }
    }
    let mut fields = LocalFields::empty();
    let mut n = 0i64;
    if range.lo > range.hi {
        return Ok(Some((0, None)));
    }
    let mut c = TableCursor::open(&s.pager, primary.root.raw, false);
    c.range = range;
    while let Some(node) = c.pending.pop().ok_or(NotFound {}).ok() {
        c.visit(node)?;
        let leaf = PageId { raw: node.pgno };
        let ticket = fetch(&mut s.pager, leaf, VisibilityAt::Current, ReadHint::Scan)?;
        let page = &page_view(&s.pager, ticket)?[..usable as usize];
        let h = page_layout(page, page_header_off(node.pgno))?;
        if h.kind != PAGE_LEAF_TABLE {
            c.expand(page, node, h)?;
            continue;
        }
        s.tree.out.ops.clear();
        s.tree.out.bytes.clear();
        let mut resized: Option<i64> = None;
        for i in 0..h.count {
            let cell = c.cell(page, h, i)?;
            if cell.rowid < range.lo || cell.rowid > range.hi {
                continue;
            }
            if cell.local != cell.total {
                return Ok(None);
            }
            let id = cell.rowid;
            let record = &page[cell.payload_off as usize..(cell.payload_off + cell.total) as usize];
            if fast.filter.need > 0 {
                fields.read(record, fast.filter.need)?;
            }
            match fast.filter.test(q, &fields, record, id)? {
                Some(true) => {}
                Some(false) => continue,
                None => return Ok(None),
            }
            if can_slim {
                if matches!(pass, FdPass::Prove) {
                    if !fd_decode_full(record, ncols, &mut fields)? {
                        return Ok(None);
                    }
                    if fd_try_same_int(
                        sets,
                        t,
                        rules,
                        record,
                        &fields,
                        values,
                        &q.lits,
                        false,
                        0,
                        &mut s.tree.out,
                    ) {
                        n += 1;
                        continue;
                    }
                } else {
                    if set_need > fast.filter.need {
                        fields.read(record, set_need).map_err(|e| layout_error(e))?;
                    }
                    if fd_try_same_int(
                        sets,
                        t,
                        rules,
                        record,
                        &fields,
                        values,
                        &q.lits,
                        true,
                        cell.payload_off,
                        &mut s.tree.out,
                    ) {
                        n += 1;
                        continue;
                    }
                }
            }
            checked_record(record, cell.total, &mut s.exec.decode.left)?;
            if s.exec.decode.left.types.len() as u64 != ncols {
                return Ok(None);
            }
            let plan = fd_splice(
                sets,
                t,
                rules,
                record,
                &s.exec.decode.left,
                values,
                &q.lits,
                usable - 35,
                matches!(pass, FdPass::Write),
                &mut s.insert.cells,
                &mut s.insert.record.bytes,
            )?;
            if matches!(plan, FdPlan::Reject) {
                return Ok(None);
            }
            if tracked
                && !fd_class_row(
                    &s.facts,
                    t,
                    primary,
                    fast.table,
                    id,
                    record,
                    &s.exec.decode.left,
                    &mut s.insert.row,
                )?
            {
                return Ok(None);
            }
            if matches!(pass, FdPass::Prove) {
                n += 1;
                continue;
            }
            if !matches!(plan, FdPlan::Spliced) {
                n += 1;
                fd_emit_same(
                    sets,
                    &s.insert.cells,
                    &s.exec.decode.left,
                    record,
                    cell.payload_off,
                    plan,
                    values,
                    &q.lits,
                    &mut s.tree.out,
                )?;
                if tracked {
                    fd_account(
                        &mut s.facts,
                        fast.table,
                        sets,
                        &s.insert.cells,
                        &mut s.insert.row,
                    );
                }
                continue;
            }
            let next = &s.insert.record.bytes;
            if next.len() as u64 != cell.total {
                resized = Some(id);
                break;
            }
            n += 1;
            if let Some((first, last)) = fd_diff(record, next) {
                s.tree.out.ops.push(Op::Copy(
                    (cell.payload_off + first) as u32,
                    s.tree.out.bytes.len() as u64 as u32,
                    (last + 1 - first) as u32,
                ));
                s.tree
                    .out
                    .bytes
                    .push_bytes(&next[first as usize..(last + 1) as usize]);
            }
            if tracked {
                fd_account(
                    &mut s.facts,
                    fast.table,
                    &fast.sets,
                    &s.insert.cells,
                    &mut s.insert.row,
                );
            }
        }
        if !s.tree.out.ops.is_empty() {
            materialize_first(&mut s.pager)?;
            let permit = permit_page(&s.pager, leaf, WriteCause::Existing)?;
            let w = writable_known(&mut s.pager, permit, ticket)?;
            {
                let patch = Patch::Program(&s.tree.out.ops, &s.tree.out.bytes);
                patch_page(&mut s.pager, w, patch)
            }?;
        }
        if let Some(id) = resized {
            return Ok(Some((n, Some(id))));
        }
    }
    Ok(Some((n, None)))
}

/// Extract packed `(class_idx << 16) | bucket_slot` entries for all active `.Ready`
/// integer class histograms of `table` from a 1-byte-header local record (<= 8 fields)
/// without decoding into `Rec` or `WriteRow`. Returns `0..=8` on success, or `-1` to fall
/// back to `checked_record` + `fd_class_row` + `mu_account` (including on `.Same`/
/// `.Delta`/`.Unavailable`, `.Collecting`, non-integer retirement, missing trailing
/// columns on tracked `.Ready` fields,
/// multi-byte varints, >8 fields, >8 tracked classes, or any corrupt/reserved tag).
#[inline(always)]
pub fn fd_delete_class_slots(
    facts: &Evidence,
    t: &Table,
    primary: &TreeSpec,
    table: TableId,
    id: i64,
    record: &[u8],
    slots: &mut [u32; 8],
) -> i32 {
    if CLASS_BUCKETS < 2
        || CLASS_BUCKETS > 65536
        || (CLASS_BUCKETS & CLASS_BUCKETS.wrapping_sub(1)) != 0
    {
        return -1;
    }
    let ClassWork::Active(active) = &facts.current else {
        return -1;
    };
    if record.is_empty() || record.len() as u64 >= MAX_PAGE_SIZE {
        return -1;
    }
    let hdr_len = record[0] as u64;
    if hdr_len < 1 || hdr_len > 9 || hdr_len > record.len() as u64 {
        return -1;
    }
    let nfields = hdr_len.wrapping_sub(1);
    // Pack `(body_off << 16) | (width << 8) | serial_type` per field in one 32-byte array.
    let mut fmeta = [0; 8];
    let mut body = hdr_len;
    for k in 1u64..hdr_len {
        let b = record[k as usize];
        if b >= 0x80 || b == 10 || b == 11 {
            return -1;
        }
        let w = serial_width_1b(b);
        if w > (record.len() as u64).wrapping_sub(body) {
            return -1;
        }
        fmeta[k.wrapping_sub(1) as usize] =
            ((body as u32) << 16u32) | ((w as u32) << 8u32) | b as u32;
        body = body.wrapping_add(w);
    }
    if body != record.len() as u64 {
        return -1;
    }
    let mask = CLASS_BUCKETS.wrapping_sub(1);
    let committed = &facts.committed;
    let classes = active;
    let ncols = t.cols.len() as u64;
    let pslots = &primary.slots;
    let mut n = 0u64;
    for ci in 0u64..classes.len() as u64 {
        let cls = &classes[ci as usize];
        if cls.table != table {
            continue;
        }
        match class_entry_kind(committed, &cls.state) {
            ClassSlotKind::Unavailable => continue,
            ClassSlotKind::Ready => {
                if ci >= 65536 {
                    return -1;
                }
            }
            ClassSlotKind::Collecting => return -1,
        }
        let col = cls.column.raw;
        if col as u64 >= ncols {
            return -1;
        }
        let bucket = if t.rowid_alias == Some(col) {
            id as u64 & mask
        } else {
            let field = if (col as u64) < pslots.len() as u64
                && let Field::Column(cc) = pslots[col as usize]
                && cc.raw == col
            {
                col
            } else {
                let Some(ff) = fd_field(primary, col) else {
                    return -1;
                };
                ff
            };
            if field as u64 >= nfields {
                return -1;
            }
            let meta = fmeta[field as usize] as u64;
            let ty = meta & 0xff;
            if ty == 0 {
                continue;
            }
            if ty == 8 {
                0
            } else if ty == 9 {
                1
            } else if ty == 1 {
                record[(meta >> 16u64) as usize] as i8 as i64 as u64 & mask
            } else if ty >= 2 && ty <= 6 {
                // `CLASS_BUCKETS == 1 << 14`: the trailing 2 big-endian bytes of any
                // 2..8-byte two's-complement integer hold its exact signed low 14 bits.
                let fo = meta >> 16u64;
                let fw = (meta >> 8u64) & 0xff;
                load_u16_be(record, fo.wrapping_add(fw).wrapping_sub(2)) as u64 & mask
            } else {
                return -1;
            }
        };
        if n >= 8 {
            return -1;
        }
        slots[n as usize] = ((ci as u32) << 16u32) | bucket as u32;
        n = n.wrapping_add(1);
    }
    n as i32
}

/// Fast DELETE of one rowid. One descent lands on the leaf slot; a local cell
/// drops in place where tr_delete_quiet allows, any other leaf rebalances as
/// change_cell does. An overflow chain needs ordinary DML.
pub fn fast_delete(s: &mut Session, fast: FastDelete, values: &[OwnedVal]) -> Result<bool, Error> {
    if !fd_ready(s, fast.table) {
        return Ok(false);
    }
    s.rules.schema_used = true;
    let Some(held) = s.catalog.clone() else {
        return Ok(false);
    };
    let cat = &*held;
    if !cat.tables[fast.table.raw as usize].secondaries.is_empty() {
        return Ok(false);
    }
    let none: [FastSet; 0] = [];
    let tracked = fd_tracked(&s.facts, fast.table, &none, true);
    let Some(key) = fd_integer(fast.key, values) else {
        return Ok(false);
    };
    let before = s.pager.mutation;
    let result: Result<_, Error> = (|| {
        let Some(id) = key else {
            fd_finish(s, cat.epoch, before, 0);
            return Ok(true);
        };
        let primary = &cat.trees[cat.tables[fast.table.raw as usize].primary.raw as usize];
        let mut hit = empty_rowid_hit();
        let Some(ticket) = tr_rowid_lookup(&mut s.pager, primary, id, &mut s.tree, &mut hit)?
        else {
            fd_finish(s, cat.epoch, before, 0);
            return Ok(true);
        };
        if hit.has_overflow {
            return Ok(false);
        }
        let leaf = hit.leaf;
        let slot = hit.slot;
        let n = hit.node;
        require_edit(&s.pager)?;
        let g = s.pager.pool.geometry;
        let stored = (hit.end - hit.begin) as u64;
        let mut new_free: Option<u32> = None;
        let fp: Option<FreePlan>;
        let mut fb_link: u32 = 0;
        let fb_had_known = hit.has_free;
        let mut fb_had_hints = false;
        let mut fb_seed = [0; 16];
        let mut fb_seeded = false;
        let mut del_slots = [0; 8];
        let mut del_nslots: i32 = -1;
        {
            let page = slot_bytes(&s.pager.pool, ticket.slot);
            if fb_had_known {
                let hints = tr_lc_fb_view(&s.tree, leaf);
                fb_had_hints = hints.len() as u64 == LC_FB_LANES;
                fp = slab_check_remove_known(
                    page,
                    leaf,
                    g,
                    primary,
                    n,
                    slot,
                    hit.begin as u64,
                    stored,
                    hit.free_bytes,
                    hints,
                    &mut fb_link,
                )?;
                if fp.is_some() {
                    let (low, width) = (page_header_off(leaf.raw), ne_width(n.kind));
                    new_free = Some(
                        (if n.count == 1 {
                            g.usable - low - width
                        } else {
                            hit.free_bytes as u64 + stored + 2
                        }) as u32,
                    );
                }
            } else {
                fp = slab_check_remove_uncached(
                    page,
                    leaf,
                    g,
                    primary,
                    n,
                    slot,
                    hit.begin as u64,
                    stored,
                    &mut new_free,
                    &mut fb_seed,
                    &mut fb_seeded,
                )?;
            }
            if tracked {
                let t = &cat.schema.tables[fast.table.raw as usize];
                let off = hit.off as u64;
                if off > page.len() as u64 || hit.total > page.len() as u64 - off {
                    return Err(Error::Corrupt);
                }
                let record = &page[off as usize..(off + hit.total) as usize];
                del_nslots = fd_delete_class_slots(
                    &s.facts,
                    t,
                    primary,
                    fast.table,
                    id,
                    record,
                    &mut del_slots,
                );
                if del_nslots < 0 {
                    checked_record(record, hit.total, &mut s.exec.decode.left)?;
                    if !fd_class_row(
                        &s.facts,
                        t,
                        primary,
                        fast.table,
                        id,
                        record,
                        &s.exec.decode.left,
                        &mut s.insert.row,
                    )? {
                        return Ok(false);
                    }
                }
            }
        }
        s.insert.mark = None;
        s.tree.pending_replace = None;
        match fp {
            Some(plan) => {
                let was_virtual =
                    matches!(s.pager.edits.live, Some(lv) if matches!(lv.extent, Extent::Virtual));
                let next_t = tr_remove_slab_next(&mut s.pager, leaf, ticket, n, slot, plan)?;
                {
                    let mutation = s.pager.mutation;
                    fd_lc_finish(
                        &mut s.tree,
                        leaf,
                        Some(next_t),
                        was_virtual,
                        new_free,
                        mutation,
                    )
                };
                if !was_virtual {
                    if fb_had_known && fb_had_hints {
                        tr_lc_fb_apply(&mut s.tree, leaf, g.usable, n.count as u64, plan, fb_link);
                    } else if !fb_had_known && fb_seeded {
                        tr_lc_fb_seed(&mut s.tree, leaf, fb_seed, g.usable, plan);
                    }
                }
            }
            None => {
                s.tree.cell.clear();
                tr_drop_group(&mut s.pager, primary, leaf, slot, &mut s.tree)?;
                balance(&mut s.pager, primary, hit.depth, None, &mut s.tree)?;
            }
        }
        if tracked {
            if del_nslots >= 0 {
                mu_unaccount_slots(&mut s.facts, del_slots, del_nslots as u64);
            } else {
                mu_account(&mut s.facts, fast.table, &s.insert.row, false);
            }
        }
        fd_finish(s, cat.epoch, before, 1);
        Ok(true)
    })();
    if result.is_err() && s.pager.mutation != before {
        s.pager.phase = Phase::Poisoned;
    }
    result
}

// ---- WITHOUT ROWID INSERT and single-arm UPSERT ------------------------------
/// Shared prepare-time validation for single-row WITHOUT ROWID INSERT and UPSERT.
pub fn fd_insert_head(cat: &Catalog, ins: &InsertProgram) -> Option<(TableId, Vec<OwnedVal>)> {
    let ChangeTarget::Table(table) = ins.target else {
        return None;
    };
    if !matches!(ins.input, InsertSource::Values) || ins.returning.is_some() {
        return None;
    }
    if !(ins.policy.is_none()
        || ins.policy == Some(ConflictPolicy::Abort)
        || ins.policy == Some(ConflictPolicy::Ignore))
    {
        return None;
    }
    if ins.targets.is_empty() || ins.tuples.fields.len() != ins.targets.len() {
        return None;
    }
    for field in ins.tuples.fields.iter() {
        if matches!(field, ValueField::Scalar(_)) {
            return None;
        }
    }
    if table.raw as u64 >= cat.tables.len() as u64 {
        return None;
    }
    let t = &cat.schema.tables[table.raw as usize];
    let rules = &cat.tables[table.raw as usize];
    let primary = &cat.trees[rules.primary.raw as usize];
    if t.autoincrement.is_some() || !t.generated.is_empty() || !rules.checks.is_empty() {
        return None;
    }
    if t.cols.is_empty()
        || t.cols.len() as u64 > FD_MAX_COLS
        || primary.slots.len() as u64 > FD_MAX_COLS
    {
        return None;
    }
    for i in 0..ins.targets.len() as u64 {
        match ins.targets[i as usize] {
            Target::Column(c) => {
                if c.raw as u64 >= t.cols.len() as u64 || t.rowid_alias == Some(c.raw) {
                    return None;
                }
            }
            Target::Rowid => {
                if t.without_rowid {
                    return None;
                }
            }
        }
        for j in 0..i {
            if ins.targets[i as usize] == ins.targets[j as usize] {
                return None;
            }
        }
    }
    for c in t.cols.iter() {
        if dflt_is_dynamic(&c.dflt) {
            return None;
        }
    }
    let Ok(defaults) = ss_defaults_at(t, 0) else {
        return None;
    };
    Some((table, defaults))
}

pub fn fd_col_slots_ok(spec: &TreeSpec, ncols: u64) -> bool {
    if spec.slots.is_empty() || spec.slots.len() as u64 > FD_MAX_COLS {
        return false;
    }
    if spec.order.is_empty() || spec.order.len() > spec.slots.len() {
        return false;
    }
    for &slot in spec.slots.iter() {
        let Field::Column(c) = slot else {
            return false;
        };
        if c.raw as u64 >= ncols {
            return false;
        }
    }
    for &term in spec.order.iter() {
        if term.field as u64 >= spec.slots.len() as u64 {
            return false;
        }
    }
    true
}

pub fn fast_wr_insert_plan(cat: &Catalog, ins: &InsertProgram) -> Option<FastDml> {
    let Some((table, defaults)) = fd_insert_head(cat, ins) else {
        return None;
    };
    let t = &cat.schema.tables[table.raw as usize];
    let rules = &cat.tables[table.raw as usize];
    let primary = &cat.trees[rules.primary.raw as usize];
    if !t.without_rowid || !matches!(primary.kind, TreeKind::Clustered(_)) {
        return None;
    }
    if !fd_col_slots_ok(primary, t.cols.len() as u64)
        || rules.secondaries.len() as u64 > FD_MAX_SECS
    {
        return None;
    }
    let mut secondaries: Vec<TreeId> = Vec::new();
    let mut has_unique_sec = false;
    for &sid in rules.secondaries.iter() {
        let ix = &cat.trees[sid.raw as usize];
        if !matches!(ix.kind, TreeKind::Secondary(_))
            || ix.partial.is_some()
            || !fd_col_slots_ok(ix, t.cols.len() as u64)
        {
            return None;
        }
        if let UniquePrefix::Terms(n) = ix.unique {
            if n == 0 || n as u64 > ix.order.len() as u64 || !tr_order_is_prefix(ix, n) {
                return None;
            }
            has_unique_sec = true;
        }
        secondaries.push(sid);
    }
    Some(FastDml::WrInsert(FastWrInsert {
        table,
        defaults,
        secondaries,
        has_unique_sec,
    }))
}

pub fn fd_upsert_atom(
    terms: &BoundTerms,
    t: &Table,
    primary: &TreeSpec,
    e: ExprId,
    mode: AtomMode,
) -> Option<FastAtom> {
    let q = &terms.arena;
    if e.raw as u64 >= q.exprs.len() as u64 {
        return None;
    }
    let node = q.exprs[e.raw as usize];
    if node.collate.is_some() {
        return None;
    }
    match node.kind {
        ExprKind::Extension(id) => {
            let k = id as u64;
            let n_ops = q.operands.len() as u64;
            if k < n_ops {
                if q.operands[k as usize].node != e {
                    return None;
                }
                return Some(FastAtom::Slot(q.operands[k as usize].slot.raw));
            }
            let r = k - n_ops;
            if r >= terms.reads.len() as u64 {
                return None;
            }
            let read = terms.reads[r as usize];
            let Target::Column(c) = read.target else {
                return None;
            };
            if c.raw as u64 >= t.cols.len() as u64 {
                return None;
            }
            let is_real = matches!(t.cols[c.raw as usize].affinity, Affinity::Real)
                || matches!(q.facts[e.raw as usize].aff, Affinity::Real);
            match read.side {
                RegisterSide::Proposed => {
                    if matches!(mode, AtomMode::Arith) && is_real {
                        return None;
                    }
                    Some(FastAtom::Excluded(c.raw))
                }
                RegisterSide::Target => {
                    if is_real || t.rowid_alias == Some(c.raw) {
                        return None;
                    }
                    let Some(f) = fd_field(primary, c.raw) else {
                        return None;
                    };
                    Some(FastAtom::Stored(f))
                }
                RegisterSide::Old | RegisterSide::New => None,
            }
        }
        ExprKind::Lit(v) => match v {
            Val::Int(n) => Some(FastAtom::Int(n)),
            Val::Real(f) => {
                if matches!(mode, AtomMode::Value) {
                    Some(FastAtom::Real(f))
                } else {
                    None
                }
            }
            Val::Null => Some(FastAtom::Null),
            _ => None,
        },
        _ => None,
    }
}

pub fn fd_upsert_rhs(
    terms: &BoundTerms,
    t: &Table,
    primary: &TreeSpec,
    e: ExprId,
    dst_aff: Affinity,
) -> Option<FastUpsertRhs> {
    let q = &terms.arena;
    if e.raw as u64 >= q.exprs.len() as u64 {
        return None;
    }
    let node = q.exprs[e.raw as usize];
    if node.collate.is_some() {
        return None;
    }
    if let ExprKind::Bin(bn) = node.kind {
        if bn.op != OP_ADD && bn.op != OP_SUB && bn.op != OP_MUL {
            return None;
        }
        let Some(lhs) = fd_upsert_atom(terms, t, primary, bn.lhs, AtomMode::Arith) else {
            return None;
        };
        let Some(rhs) = fd_upsert_atom(terms, t, primary, bn.rhs, AtomMode::Arith) else {
            return None;
        };
        return Some(FastUpsertRhs::Arith(lhs, bn.op, rhs));
    }
    let Some(atom) = fd_upsert_atom(terms, t, primary, e, AtomMode::Value) else {
        return None;
    };
    if let FastAtom::Excluded(c) = atom {
        if t.cols[c as usize].affinity != dst_aff {
            return None;
        }
        if matches!(q.facts[e.raw as usize].aff, Affinity::Real)
            && !matches!(dst_aff, Affinity::Real)
        {
            return None;
        }
    }
    Some(FastUpsertRhs::Atom(atom))
}

pub fn fd_unique_sec_ok(sec: &TreeSpec, ncols: u64) -> Option<u32> {
    if !matches!(sec.kind, TreeKind::Secondary(_)) || sec.partial.is_some() {
        return None;
    }
    let UniquePrefix::Terms(n) = sec.unique else {
        return None;
    };
    if n == 0 || n as u64 >= sec.slots.len() as u64 || sec.slots.len() as u64 > FD_MAX_COLS {
        return None;
    }
    if sec.order.len() != sec.slots.len() || !tr_order_is_prefix(sec, n) {
        return None;
    }
    let last = sec.slots.len() as u64 - 1;
    for i in 0..last {
        let Field::Column(c) = sec.slots[i as usize] else {
            return None;
        };
        if c.raw as u64 >= ncols {
            return None;
        }
    }
    if !matches!(sec.slots[last as usize], Field::Rowid) {
        return None;
    }
    Some(n)
}

pub fn fast_upsert_plan(cat: &Catalog, ins: &InsertProgram) -> Option<FastDml> {
    let Some(up) = &ins.upsert else {
        return None;
    };
    if up.arms.len() != 1 {
        return None;
    }
    let Some((table, defaults)) = fd_insert_head(cat, ins) else {
        return None;
    };
    let t = &cat.schema.tables[table.raw as usize];
    let rules = &cat.tables[table.raw as usize];
    let primary = &cat.trees[rules.primary.raw as usize];
    let arm = &up.arms[0];
    let (kind, unique_tree) = if t.without_rowid {
        if !matches!(primary.kind, TreeKind::Clustered(_)) || !rules.secondaries.is_empty() {
            return None;
        }
        if !fd_col_slots_ok(primary, t.cols.len() as u64) {
            return None;
        }
        if up.order.len() != 1 || up.order[0] != rules.primary {
            return None;
        }
        if !(arm.unique.is_none() || arm.unique == Some(rules.primary)) {
            return None;
        }
        (UpsertKind::Wr, rules.primary)
    } else if rules.secondaries.is_empty() {
        if !matches!(primary.kind, TreeKind::Rowids(_))
            || up.order.len() != 1
            || up.order[0] != rules.primary
        {
            return None;
        }
        if !(arm.unique.is_none() || arm.unique == Some(rules.primary)) {
            return None;
        }
        (UpsertKind::Ipk, rules.primary)
    } else if rules.secondaries.len() == 1 {
        let sec_id = rules.secondaries[0];
        if !matches!(primary.kind, TreeKind::Rowids(_)) || up.reads_proposed_rowid {
            return None;
        }
        if up.order.len() != 2 || up.order[0] != rules.primary || up.order[1] != sec_id {
            return None;
        }
        if !(arm.unique.is_none() || arm.unique == Some(sec_id)) {
            return None;
        }
        let sec = &cat.trees[sec_id.raw as usize];
        if fd_unique_sec_ok(sec, t.cols.len() as u64).is_none() {
            return None;
        }
        // Explicit .Column(rowid_alias) targets are rejected in fd_insert_head.
        for &tgt in ins.targets.iter() {
            if matches!(tgt, Target::Rowid) {
                return None;
            }
        }
        if let Some(ci) = t.rowid_alias {
            if !matches!(defaults[ci as usize], OwnedVal::Null) {
                return None;
            }
            for &sl in sec.slots.iter() {
                if let Field::Column(c) = sl
                    && c.raw == ci
                {
                    return None;
                }
            }
        }
        (UpsertKind::Unique, sec_id)
    } else {
        return None;
    };
    let mut has_do_update_ops = false;
    let action = match &arm.effect {
        UpsertEffect::Nothing => UpsertAction::Nothing,
        UpsertEffect::Assign(targets, terms, filter) => {
            if (*filter).is_some() || arm.touches_pk || !arm.indexes.is_empty() || !arm.fast_terms {
                return None;
            }
            if targets.is_empty()
                || targets.len() as u64 > FD_MAX_SETS
                || arm.mentioned.len() != targets.len()
                || terms.roots.len() != targets.len()
                || terms.affinities.len() != targets.len()
            {
                return None;
            }
            let q = &terms.arena;
            if q.facts.len() != q.exprs.len() {
                return None;
            }
            has_do_update_ops = !q.operands.is_empty() || !q.lits.is_empty();
            let mut sets: Vec<FastUpsertSet> = Vec::new();
            for i in 0..targets.len() as u64 {
                let Target::Column(col) = targets[i as usize] else {
                    return None;
                };
                if col.raw as u64 >= t.cols.len() as u64
                    || t.rowid_alias == Some(col.raw)
                    || t.cols[col.raw as usize].generated
                {
                    return None;
                }
                for j in 0..i {
                    if targets[i as usize] == targets[j as usize] {
                        return None;
                    }
                }
                if matches!(kind, UpsertKind::Unique) {
                    let sec = &cat.trees[unique_tree.raw as usize];
                    if let UniquePrefix::Terms(nt) = sec.unique {
                        for k in 0..nt as u64 {
                            if sec.slots[k as usize] == Field::Column(col) {
                                return None;
                            }
                        }
                    }
                } else if matches!(kind, UpsertKind::Wr) {
                    for &term in primary.order.iter() {
                        if primary.slots[term.field as usize] == Field::Column(col) {
                            return None;
                        }
                    }
                }
                let Some(field) = fd_field(primary, col.raw) else {
                    return None;
                };
                let dst_aff = terms.affinities[i as usize];
                let Some(rhs) = fd_upsert_rhs(terms, t, primary, terms.roots[i as usize], dst_aff)
                else {
                    return None;
                };
                sets.push(FastUpsertSet {
                    col: col.raw,
                    field,
                    rhs,
                    dst_aff,
                });
            }
            UpsertAction::Assign(sets)
        }
    };
    Some(FastDml::Upsert(FastUpsert {
        kind,
        table,
        unique_tree,
        defaults,
        action,
        has_do_update_ops,
    }))
}

/// Coerce a prepared single-row VALUES tuple into stack `args[0..ncols]`.
#[inline]
pub fn fd_coerce_insert(
    t: &Table,
    plan: &InsertProgram,
    ncols: u64,
    values: &[OwnedVal],
    args: &mut [FastArg; 32],
    hidden: &mut Option<i64>,
    owned: &mut Vec<OwnedVal>,
) -> bool {
    let fields = &plan.tuples.fields;
    for i in 0..ncols {
        args[i as usize] = FastArg::Default(i as u32);
    }
    owned.clear();
    *hidden = None;
    let mut raw_bytes = 0u64;
    for j in 0..plan.targets.len() as u64 {
        let tgt = plan.targets[j as usize];
        match &fields[j as usize] {
            ValueField::Slot(id) => {
                if id.raw as u64 >= values.len() as u64 {
                    return false;
                }
                let n = fd_len(values, id.raw);
                if n > MAX_BUFFERED_RECORD - raw_bytes {
                    return false;
                }
                raw_bytes += n;
                match tgt {
                    Target::Column(col) => {
                        args[col.raw as usize] = fa_coerce(
                            &values[id.raw as usize],
                            FastArg::Slot(id.raw),
                            t.cols[col.raw as usize].affinity,
                            owned,
                        );
                    }
                    Target::Rowid => {
                        let Some(h) = fa_coerce_rowid(&values[id.raw as usize]) else {
                            return false;
                        };
                        *hidden = h;
                    }
                }
            }
            ValueField::Literal(v) => {
                let n = binding_bytes(v);
                if n > MAX_BUFFERED_RECORD - raw_bytes {
                    return false;
                }
                raw_bytes += n;
                match tgt {
                    Target::Column(col) => {
                        args[col.raw as usize] = fa_coerce(
                            v,
                            FastArg::Lit(j as u32),
                            t.cols[col.raw as usize].affinity,
                            owned,
                        );
                    }
                    Target::Rowid => {
                        let Some(h) = fa_coerce_rowid(v) else {
                            return false;
                        };
                        *hidden = h;
                    }
                }
            }
            ValueField::Scalar(_) => return false,
        }
    }
    true
}

/// Compute SQLite serial codes for `0..ncols`, checking NOT NULL, STRICT, and NaN.
#[inline]
pub fn fd_col_codes(
    ncols: u64,
    args: [FastArg; 32],
    defaults: &[OwnedVal],
    values: &[OwnedVal],
    fields: &[ValueField],
    owned: &[OwnedVal],
    rules: &Rules,
    codes: &mut [u64; 32],
) -> bool {
    let has_strict = !rules.strict.is_empty();
    for i in 0..ncols {
        if let FastArg::Real(r) = args[i as usize]
            && r.is_nan()
        {
            return false;
        }
        let Ok(c) = fa_serial(args[i as usize], defaults, values, fields, owned) else {
            return false;
        };
        if c == 0 && rules.required[i as usize] {
            return false;
        }
        if has_strict && !strict_admits(rules.strict[i as usize], c) {
            return false;
        }
        codes[i as usize] = c;
    }
    true
}

#[inline]
pub fn fd_slots_fit(
    slots: &[Field],
    ncols: u64,
    codes: [u64; 32],
    rowid_code: u64,
    max_local: u64,
) -> bool {
    let nfields = if slots.is_empty() {
        ncols
    } else {
        slots.len() as u64
    };
    if nfields > FD_MAX_COLS {
        return false;
    }
    let mut serials = 0u64;
    let mut body = 0u64;
    for i in 0..nfields {
        let c: u64 = if slots.is_empty() {
            codes[i as usize]
        } else {
            match slots[i as usize] {
                Field::Column(col) => {
                    if (col.raw as u64) < ncols {
                        codes[col.raw as usize]
                    } else {
                        return false;
                    }
                }
                Field::NullAlias => 0,
                Field::Rowid => rowid_code,
            }
        };
        let w = if c < 0x80 && c != 10 && c != 11 {
            serials = serials.wrapping_add(1);
            fast_serial_len(c as u8)
        } else {
            serials = serials.wrapping_add(varint_len(c));
            let Ok(sw) = serial_len(c) else {
                return false;
            };
            sw
        };
        if w > max_local.wrapping_sub(body) {
            return false;
        }
        body = body.wrapping_add(w);
    }
    let h = if serials < 0x7f {
        serials.wrapping_add(1)
    } else {
        serial_header_len(serials)
    };
    h <= max_local.wrapping_sub(body) && h.wrapping_add(body) != 0
}

/// Conservative `MAX_BUFFERED_RECORD` (64 MiB) check matching `record_budget` before conflict probing.
#[inline(always)]
pub fn fd_slots_within_budget(
    slots: &[Field],
    ncols: u64,
    codes: [u64; 32],
    rowid_code: u64,
) -> bool {
    let nfields = if slots.is_empty() {
        ncols
    } else {
        slots.len() as u64
    };
    if ncols > FD_MAX_COLS || nfields > FD_MAX_COLS {
        return false;
    }
    let mut hi = rowid_code;
    for i in 0..ncols {
        hi |= codes[i as usize];
    }
    // Code < 0x10_0000 => <= 524_281 body B; 9 B hdr + 32 * (9 + 524_281) B = 16_777_289 B < 64 MiB.
    if hi < 0x10_0000 {
        return true;
    }
    fd_slots_fit(slots, ncols, codes, rowid_code, MAX_BUFFERED_RECORD)
}

#[inline]
pub fn fd_put_int_slice(buf: &mut [u8], at: u64, v: i64, w: u64) -> u64 {
    let fail_pos = (buf.len() as u64).wrapping_add(1);
    if at > buf.len() as u64 || w > (buf.len() as u64).wrapping_sub(at) {
        return fail_pos;
    }
    if put_int_be_slice(buf, at, v, w) {
        at.wrapping_add(w)
    } else {
        fail_pos
    }
}

#[inline]
pub fn fd_put_arg_slice(
    a: FastArg,
    code: u64,
    defaults: &[OwnedVal],
    values: &[OwnedVal],
    fields: &[ValueField],
    owned: &[OwnedVal],
    buf: &mut [u8],
    at: u64,
) -> u64 {
    let fail_pos = (buf.len() as u64).wrapping_add(1);
    if at > buf.len() as u64 {
        return fail_pos;
    }
    if code == 0 || code == 8 || code == 9 {
        return at;
    }
    if code >= 12 {
        let s = match a {
            FastArg::Slot(i) => {
                if (i as u64) < values.len() as u64 {
                    match &values[i as usize] {
                        OwnedVal::Text(b) | OwnedVal::Blob(b) => b,
                        _ => return fail_pos,
                    }
                } else {
                    return fail_pos;
                }
            }
            FastArg::Default(i) => {
                if (i as u64) < defaults.len() as u64 {
                    match &defaults[i as usize] {
                        OwnedVal::Text(b) | OwnedVal::Blob(b) => b,
                        _ => return fail_pos,
                    }
                } else {
                    return fail_pos;
                }
            }
            FastArg::Lit(i) => {
                if (i as u64) < fields.len() as u64 {
                    match &fields[i as usize] {
                        ValueField::Literal(v) => match v {
                            OwnedVal::Text(b) | OwnedVal::Blob(b) => b,
                            _ => return fail_pos,
                        },
                        _ => return fail_pos,
                    }
                } else {
                    return fail_pos;
                }
            }
            FastArg::Owned(i) => {
                if (i as u64) < owned.len() as u64 {
                    match &owned[i as usize] {
                        OwnedVal::Text(b) | OwnedVal::Blob(b) => b,
                        _ => return fail_pos,
                    }
                } else {
                    return fail_pos;
                }
            }
            _ => return fail_pos,
        };
        let n = s.len() as u64;
        if n != (code.wrapping_sub(12) >> 1u64) || n > (buf.len() as u64).wrapping_sub(at) {
            return fail_pos;
        }
        if n != 0 {
            copy_bytes_exact(&mut buf[at as usize..at.wrapping_add(n) as usize], s);
        }
        return at.wrapping_add(n);
    }
    if code == 7 {
        let bits = match a {
            FastArg::Real(f) => f.to_bits(),
            FastArg::Int(v) => (v as f64).to_bits(),
            FastArg::Slot(i) => {
                if (i as u64) < values.len() as u64 {
                    match &values[i as usize] {
                        OwnedVal::Real(f) => (*f).to_bits(),
                        OwnedVal::Int(v) => (*v as f64).to_bits(),
                        _ => return fail_pos,
                    }
                } else {
                    return fail_pos;
                }
            }
            FastArg::Default(i) => {
                if (i as u64) < defaults.len() as u64 {
                    match &defaults[i as usize] {
                        OwnedVal::Real(f) => (*f).to_bits(),
                        OwnedVal::Int(v) => (*v as f64).to_bits(),
                        _ => return fail_pos,
                    }
                } else {
                    return fail_pos;
                }
            }
            FastArg::Lit(i) => {
                if (i as u64) < fields.len() as u64 {
                    match &fields[i as usize] {
                        ValueField::Literal(v) => match v {
                            OwnedVal::Real(f) => (*f).to_bits(),
                            OwnedVal::Int(x) => (*x as f64).to_bits(),
                            _ => return fail_pos,
                        },
                        _ => return fail_pos,
                    }
                } else {
                    return fail_pos;
                }
            }
            FastArg::Owned(i) => {
                if (i as u64) < owned.len() as u64 {
                    match &owned[i as usize] {
                        OwnedVal::Real(f) => (*f).to_bits(),
                        OwnedVal::Int(v) => (*v as f64).to_bits(),
                        _ => return fail_pos,
                    }
                } else {
                    return fail_pos;
                }
            }
            _ => return fail_pos,
        };
        if 8 > (buf.len() as u64).wrapping_sub(at) {
            return fail_pos;
        }
        store_u64_be(buf, at, bits);
        return at.wrapping_add(8);
    }
    if code < 1 || code > 6 {
        return fail_pos;
    }
    let iv = match a {
        FastArg::Int(v) => v,
        FastArg::Slot(i) => {
            if (i as u64) < values.len() as u64 {
                match &values[i as usize] {
                    OwnedVal::Int(v) => *v,
                    _ => return fail_pos,
                }
            } else {
                return fail_pos;
            }
        }
        FastArg::Default(i) => {
            if (i as u64) < defaults.len() as u64 {
                match &defaults[i as usize] {
                    OwnedVal::Int(v) => *v,
                    _ => return fail_pos,
                }
            } else {
                return fail_pos;
            }
        }
        FastArg::Lit(i) => {
            if (i as u64) < fields.len() as u64 {
                match &fields[i as usize] {
                    ValueField::Literal(v) => match v {
                        OwnedVal::Int(x) => *x,
                        _ => return fail_pos,
                    },
                    _ => return fail_pos,
                }
            } else {
                return fail_pos;
            }
        }
        FastArg::Owned(i) => {
            if (i as u64) < owned.len() as u64 {
                match &owned[i as usize] {
                    OwnedVal::Int(v) => *v,
                    _ => return fail_pos,
                }
            } else {
                return fail_pos;
            }
        }
        _ => return fail_pos,
    };
    fd_put_int_slice(buf, at, iv, tr_int_width(code))
}

#[inline]
pub fn fd_encode_slots(
    slots: &[Field],
    ncols: u64,
    args: [FastArg; 32],
    codes: [u64; 32],
    rowid: i64,
    rowid_code: u64,
    defaults: &[OwnedVal],
    values: &[OwnedVal],
    fields: &[ValueField],
    owned: &[OwnedVal],
    max_local: u64,
    out: &mut Bytes,
) -> bool {
    let nfields = if slots.is_empty() {
        ncols
    } else {
        slots.len() as u64
    };
    if nfields > FD_MAX_COLS || max_local > MAX_PAGE_SIZE {
        return false;
    }
    let mut out_codes = [0u64; 32];
    let mut serials = 0u64;
    let mut body = 0u64;
    let mut all_short = true;
    for i in 0..nfields {
        let c: u64 = if slots.is_empty() {
            codes[i as usize]
        } else {
            match slots[i as usize] {
                Field::Column(col) => {
                    if (col.raw as u64) < ncols {
                        codes[col.raw as usize]
                    } else {
                        return false;
                    }
                }
                Field::NullAlias => 0,
                Field::Rowid => rowid_code,
            }
        };
        out_codes[i as usize] = c;
        if c < 0x80 && c != 10 && c != 11 {
            serials = serials.wrapping_add(1);
            let w = fast_serial_len(c as u8);
            if w > max_local.wrapping_sub(body) {
                return false;
            }
            body = body.wrapping_add(w);
        } else {
            all_short = false;
            serials = serials.wrapping_add(varint_len(c));
            let Ok(w) = serial_len(c) else {
                return false;
            };
            if w > max_local.wrapping_sub(body) {
                return false;
            }
            body = body.wrapping_add(w);
        }
    }
    let h = if all_short && serials < 127 {
        serials.wrapping_add(1)
    } else {
        serial_header_len(serials)
    };
    if h > max_local.wrapping_sub(body) || h.wrapping_add(body) == 0 {
        return false;
    }
    let total = h.wrapping_add(body);
    if all_short && h < 0x80 && total <= 64 {
        let mut buf = [0u8; 64];
        buf[0] = h as u8;
        for i in 0..nfields {
            buf[1u64.wrapping_add(i) as usize] = out_codes[i as usize] as u8;
        }
        let mut pos = h;
        if slots.is_empty() {
            for i in 0..ncols {
                pos = fd_put_arg_slice(
                    args[i as usize],
                    out_codes[i as usize],
                    defaults,
                    values,
                    fields,
                    owned,
                    &mut buf,
                    pos,
                );
                if pos > 64 {
                    break;
                }
            }
        } else {
            for i in 0..nfields {
                match slots[i as usize] {
                    Field::Column(col) => {
                        pos = fd_put_arg_slice(
                            args[col.raw as usize],
                            out_codes[i as usize],
                            defaults,
                            values,
                            fields,
                            owned,
                            &mut buf,
                            pos,
                        );
                    }
                    Field::NullAlias => {}
                    Field::Rowid => {
                        pos = fd_put_int_slice(&mut buf, pos, rowid, tr_int_width(rowid_code));
                    }
                }
                if pos > 64 {
                    break;
                }
            }
        }
        if pos == total {
            out.clear();
            out.push_bytes(&buf[..total as usize]);
            return true;
        }
    }
    out.clear();
    out.make_room(total);
    put_varint(out, h);
    for i in 0..nfields {
        put_varint(out, out_codes[i as usize]);
    }
    if slots.is_empty() {
        for i in 0..ncols {
            fa_put(
                args[i as usize],
                out_codes[i as usize],
                defaults,
                values,
                fields,
                owned,
                out,
            );
        }
    } else {
        for i in 0..nfields {
            match slots[i as usize] {
                Field::Column(col) => fa_put(
                    args[col.raw as usize],
                    out_codes[i as usize],
                    defaults,
                    values,
                    fields,
                    owned,
                    out,
                ),
                Field::NullAlias => {}
                Field::Rowid => tr_put_int(out, rowid, tr_int_width(rowid_code)),
            }
        }
    }
    true
}

/// `fd_insert_index_landed` returning the refreshed leaf ticket in `out_ticket` when local.
#[inline]
pub fn fd_insert_index_landed_next(
    p: &mut Pager,
    spec: &TreeSpec,
    node: Node,
    ticket: Ticket,
    payload: &[u8],
    tmp: &mut TreeWork,
    out_ticket: &mut Option<Ticket>,
) -> Result<bool, Error> {
    *out_ticket = None;
    if !matches!(node.kind, NodeKind::IndexLeaf) || tmp.path.is_empty() {
        return Err(Error::Corrupt);
    }
    let depth = tmp.path.len() as u64 - 1;
    let leaf = tmp.path[depth as usize].page;
    let slot = tmp.path[depth as usize].child;
    if tr_local_index_add_next(p, spec, leaf, ticket, node, slot, payload, tmp, out_ticket)? {
        return Ok(true);
    }
    tmp.pending_replace = None;
    tr_add_group(p, spec, leaf, slot, None, tmp)?;
    balance(p, spec, depth as u32, None, tmp)?;
    Ok(false)
}

/// Insert a wholly local index/WITHOUT ROWID cell at the leaf currently atop `tmp.path`.
/// Returns true if the insert stayed local without rebalancing.
#[inline]
pub fn fd_insert_index_landed(
    p: &mut Pager,
    spec: &TreeSpec,
    node: Node,
    ticket: Ticket,
    payload: &[u8],
    tmp: &mut TreeWork,
) -> Result<bool, Error> {
    let mut next_t: Option<Ticket> = None;
    fd_insert_index_landed_next(p, spec, node, ticket, payload, tmp, &mut next_t)
}

/// Append `s.insert.record.bytes` at the right edge of `primary`.
/// Returns `.Some(next)` when the append stayed on the same leaf without splitting.
#[inline]
pub fn fd_append_rowid(
    s: &mut Session,
    table: TableId,
    epoch: Epoch,
    primary: &TreeSpec,
    edge: RightEdge,
    id: i64,
) -> Result<Option<RightEdge>, Error> {
    let payload = &s.insert.record.bytes;
    s.insert.mark = None;
    match tr_append_now(
        &mut s.pager,
        edge,
        id,
        payload,
        &mut s.insert.image,
        &mut s.tree,
    )? {
        Some(next) => {
            s.insert.mark = Some(fast_mark(s, table, epoch, next));
            Ok(Some(next))
        }
        None => {
            let fresh = tr_right(&mut s.pager, primary, &mut s.insert.image, &mut s.tree)?;
            if let Some(open) = tr_append(
                &mut s.pager,
                primary,
                fresh,
                id,
                payload,
                &mut s.insert.image,
                &mut s.tree,
            )? {
                tr_flush_right(&mut s.pager, open, &s.insert.image)?;
            }
            Ok(None)
        }
    }
}

/// Preserve a cached rowid right-edge mark when a single-page edit touched a different leaf.
#[inline]
pub fn fd_keep_edge(
    s: &mut Session,
    table: TableId,
    epoch: Epoch,
    edge: RightEdge,
    touched: PageId,
    before: Epoch,
) {
    if touched != edge.page && edge.revision == before && edge.initial == edge.count {
        let live = match edge.ticket {
            Some(t) => {
                if tr_ticket_live(&s.pager, t, edge.page) {
                    Some(t)
                } else {
                    None
                }
            }
            None => None,
        };
        let kept = RightEdge {
            page: edge.page,
            initial: edge.count,
            count: edge.count,
            last: edge.last,
            revision: s.pager.mutation,
            ticket: live,
        };
        s.insert.mark = Some(fast_mark(s, table, epoch, kept));
    }
}

#[inline(always)]
pub fn fd_stage_insert_classes(
    s: &mut Session,
    table: TableId,
    ncols: u64,
    id: i64,
    args: [FastArg; 32],
    defaults: &[OwnedVal],
    values: &[OwnedVal],
    fields: &[ValueField],
) -> bool {
    let none_sets: [FastSet; 0] = [];
    s.insert.row.id = id;
    if matches!(s.facts.current, ClassWork::Unavailable)
        || !fd_tracked(&s.facts, table, &none_sets, true)
    {
        return false;
    }
    if s.insert.row.vals.len() as u64 == ncols {
        for i in 0..ncols {
            s.insert.row.vals[i as usize] = fa_class(args[i as usize], defaults, values, fields);
        }
    } else {
        s.insert.row.vals.clear();
        for i in 0..ncols {
            s.insert
                .row
                .vals
                .push(fa_class(args[i as usize], defaults, values, fields));
        }
    }
    true
}
