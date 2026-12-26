use crate::*;

pub fn fast_upsert_unique(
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
    if t.cols.len() as u64 != ncols || ncols > FD_MAX_COLS {
        return Ok(false);
    }
    if rules.secondaries.len() != 1 || rules.secondaries[0] != fast.unique_tree {
        return Ok(false);
    }
    if !rules.strict.is_empty() && rules.strict.len() as u64 != ncols {
        return Ok(false);
    }
    let sec = &cat.trees[fast.unique_tree.raw as usize];
    let UniquePrefix::Terms(n_terms) = sec.unique else {
        return Ok(false);
    };
    if sec.partial.is_some() || !mu_coverage_exact(cat, &s.pager, &s.facts, sec) {
        return Ok(false);
    }
    let usable = s.pager.pool.geometry.usable;
    let sec_max = tr_index_max_local(s.pager.pool.geometry);
    if usable < 35 || sec_max == 0 {
        return Ok(false);
    }
    let pri_max = usable - 35;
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
    if let Some(ci) = t.rowid_alias {
        if !matches!(args[ci as usize], FastArg::Default(_)) {
            return Ok(false);
        }
        args[ci as usize] = FastArg::Int(1);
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
    if !fd_slots_within_budget(&primary.slots, ncols, codes, 6)
        || !fd_slots_within_budget(&sec.slots, ncols, codes, 6)
    {
        return Ok(false);
    }
    for k in 0..n_terms as u64 {
        let Field::Column(c) = sec.slots[k as usize] else {
            return Ok(false);
        };
        if codes[c.raw as usize] == 0 {
            return Ok(false);
        }
    }
    let before = s.pager.mutation;
    let result: Result<_, Error> = (|| {
        let mut probed: Option<(bool, Node, Ticket)> = None;
        let mut tried_int = false;
        if n_terms == 1
            && sec.order.len() >= 1
            && sec.order[0].field == 0
            && let Field::Column(c0) = sec.slots[0]
        {
            let c0_code = codes[c0.raw as usize];
            let flags = if matches!(sec.order[0].direction, Direction::Desc) {
                2u8
            } else {
                0
            };
            if c0_code >= 1 && c0_code <= 9 && c0_code != 7 {
                if let Some(Some(ki)) = fd_arg_int(args[c0.raw as usize], defaults, values, fields)
                {
                    tried_int = true;
                    probed = fd_find_index_int1(&mut s.pager, sec, ki, flags, &mut s.tree)?;
                }
            } else if c0_code >= 13
                && c0_code < 0x80
                && (c0_code & 1) == 1
                && matches!(sec.order[0].coll, Collation::Binary)
                && let FastArg::Slot(si) = args[c0.raw as usize]
                && let OwnedVal::Text(tb) = &values[si as usize]
            {
                tried_int = true;
                probed = fd_find_index_text1(&mut s.pager, sec, tb, flags, &mut s.tree)?;
            }
        }
        let (hit, snode, sticket) = match probed {
            Some(found) => found,
            None => {
                let prefix = &(&sec.slots)[..n_terms as u64 as usize];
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
                    sec_max,
                    &mut s.work.key_buf.bytes,
                ) {
                    return Ok(false);
                }
                if tried_int {
                    tr_find_record(
                        &mut s.pager,
                        sec,
                        &s.work.key_buf.bytes,
                        n_terms,
                        &mut s.tree,
                    )?
                } else {
                    fd_find_record_fast_inner(
                        &mut s.pager,
                        sec,
                        &s.work.key_buf.bytes,
                        n_terms,
                        true,
                        &mut s.tree,
                    )?
                }
            }
        };
        if hit {
            if s.tree.path.is_empty() {
                return Err(Error::Corrupt);
            }
            let top = s.tree.path[s.tree.path.len() - 1];
            let (_, sdata) = tr_cell_view(&s.pager, sticket, top.page, snode, top.child)?;
            let Some(sd) = sdata else {
                return Err(Error::Corrupt);
            };
            if sd.first.is_some() || sd.total > MAX_BUFFERED_RECORD {
                return Ok(false);
            }
            let victim_id = {
                let spage = page_view(&s.pager, sticket)?;
                let soff = sd.off as u64;
                let slen = sd.local as u64;
                if soff > spage.len() as u64 || slen > spage.len() as u64 - soff {
                    return Err(Error::Corrupt);
                }
                fd_sec_trailing_rowid(
                    &spage[soff as usize..(soff + slen) as usize],
                    sec.slots.len() as u64,
                    &mut s.exec.decode.right,
                )?
            };
            let mut rhit = empty_rowid_hit();
            let Some(rticket) =
                tr_rowid_lookup(&mut s.pager, primary, victim_id, &mut s.tree, &mut rhit)?
            else {
                return Err(Error::Corrupt);
            };
            // Ordinary upsert_unique_hit / mu_unique_hit resolves the primary row before
            // returning .Ignore for DO NOTHING; delegate overflowed or >64 MiB victims.
            if rhit.has_overflow || rhit.total > MAX_BUFFERED_RECORD {
                return Ok(false);
            }
            match &fast.action {
                UpsertAction::Nothing => {
                    s.pager.err_ext = 0;
                    fd_finish(s, epoch, before, 0);
                    return Ok(true);
                }
                UpsertAction::Assign(sets) => {
                    if fast.has_do_update_ops && !fd_upsert_within_arena(plan, values) {
                        return Ok(false);
                    }
                    let was_virtual = matches!(s.pager.edits.live, Some(lv) if matches!(lv.extent, Extent::Virtual));
                    let cached_edge = fast_edge(s, fast.table, epoch);
                    let res = fd_upsert_patch_rowid(
                        s, fast.table, t, rules, primary, sets, victim_id, rhit, rticket, args,
                        defaults, values, fields,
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
                            fd_keep_edge(s, fast.table, epoch, edge, rhit.leaf, before);
                        }
                    }
                    fd_finish(s, epoch, before, 1);
                    return Ok(true);
                }
            }
        }
        if !fd_slots_fit(&primary.slots, ncols, codes, 6, pri_max) {
            return Ok(false);
        }
        if !matches!(snode.kind, NodeKind::IndexLeaf) || s.tree.path.is_empty() {
            return Err(Error::Corrupt);
        }
        let sleaf = s.tree.path[s.tree.path.len() - 1].page;
        let cached_edge = fast_edge(s, fast.table, epoch);
        let last_opt = match cached_edge {
            Some(e) => e.last,
            None => tr_max_rowid(&mut s.pager, primary)?,
        };
        let new_id = match last_opt {
            Some(last) => {
                if last == i64::MAX {
                    return Ok(false);
                } else {
                    last + 1
                }
            }
            None => 1,
        };
        let rowid_code = serial_int(new_id);
        if let Some(ci) = t.rowid_alias {
            args[ci as usize] = FastArg::Int(new_id);
            codes[ci as usize] = rowid_code;
        }
        if !fd_encode_slots(
            &sec.slots,
            ncols,
            args,
            codes,
            new_id,
            rowid_code,
            defaults,
            values,
            fields,
            &s.insert.row.vals,
            sec_max,
            &mut s.work.key_buf.bytes,
        ) {
            return Ok(false);
        }
        if !fd_encode_slots(
            &primary.slots,
            ncols,
            args,
            codes,
            new_id,
            rowid_code,
            defaults,
            values,
            fields,
            &s.insert.row.vals,
            pri_max,
            &mut s.insert.record.bytes,
        ) {
            return Ok(false);
        }
        let live_sticket = if cached_edge.is_none() && !tr_ticket_live(&s.pager, sticket, sleaf) {
            fetch(&mut s.pager, sleaf, VisibilityAt::Current, ReadHint::Seek)?
        } else {
            sticket
        };
        let was_virtual =
            matches!(s.pager.edits.live, Some(lv) if matches!(lv.extent, Extent::Virtual));
        let lc_hot = !was_virtual && s.tree.lc_gen != 0 && s.tree.lc_mutation == before;
        s.insert.mark = None;
        let mut sec_nt: Option<Ticket> = None;
        let sec_local = fd_insert_index_landed_next(
            &mut s.pager,
            sec,
            snode,
            live_sticket,
            &s.work.key_buf.bytes,
            &mut s.tree,
            &mut sec_nt,
        )?;
        let edge = if let Some(e) = cached_edge
            && sec_local
            && !was_virtual
            && sleaf != e.page
            && e.initial == e.count
        {
            let live_et = match e.ticket {
                Some(et) => {
                    if tr_ticket_live(&s.pager, et, e.page) {
                        Some(et)
                    } else {
                        None
                    }
                }
                None => None,
            };
            RightEdge {
                page: e.page,
                initial: e.count,
                count: e.count,
                last: e.last,
                revision: s.pager.mutation,
                ticket: live_et,
            }
        } else {
            tr_right_lazy(&mut s.pager, primary, &mut s.insert.image, &mut s.tree)?
        };
        let next_edge = fd_append_rowid(s, fast.table, epoch, primary, edge, new_id)?;
        if lc_hot
            && sec_local
            && let Some(ne) = next_edge
        {
            match sec_nt {
                Some(st) => {
                    let mutation = s.pager.mutation;
                    tr_lc_update(&mut s.tree, sleaf, st, false, 0, mutation)
                }
                None => {
                    let mutation = s.pager.mutation;
                    tr_lc_drop(&mut s.tree, sleaf, mutation)
                }
            }
            match ne.ticket {
                Some(nt) => {
                    let mutation = s.pager.mutation;
                    tr_lc_update(&mut s.tree, ne.page, nt, false, 0, mutation)
                }
                None => {
                    let mutation = s.pager.mutation;
                    tr_lc_drop(&mut s.tree, ne.page, mutation)
                }
            }
        }
        fd_finish_rowid_insert(
            s, fast.table, epoch, before, ncols, new_id, args, defaults, values, fields,
        );
        Ok(true)
    })();
    if result.is_err() && s.pager.mutation != before {
        s.pager.phase = Phase::Poisoned;
    }
    result
}

pub fn fast_upsert_wr(
    s: &mut Session,
    fast: &FastUpsert,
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
    if t.cols.len() as u64 != ncols || ncols > FD_MAX_COLS || !rules.secondaries.is_empty() {
        return Ok(false);
    }
    if !rules.strict.is_empty() && rules.strict.len() as u64 != ncols {
        return Ok(false);
    }
    let max_local = tr_index_max_local(s.pager.pool.geometry);
    if max_local == 0 {
        return Ok(false);
    }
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
    let before = s.pager.mutation;
    let result: Result<_, Error> = (|| {
        let (hit, node, ticket) = fd_find_record_fast_inner(
            &mut s.pager,
            primary,
            &s.insert.record.bytes,
            primary.order.len() as u64 as u32,
            true,
            &mut s.tree,
        )?;
        if !hit {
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
            if fd_stage_insert_classes(s, fast.table, ncols, 0, args, defaults, values, fields) {
                mu_account(&mut s.facts, fast.table, &s.insert.row, true);
            }
            fd_finish(s, epoch, before, 1);
            return Ok(true);
        }
        match &fast.action {
            UpsertAction::Nothing => {
                s.pager.err_ext = 0;
                fd_finish(s, epoch, before, 0);
                Ok(true)
            }
            UpsertAction::Assign(sets) => {
                if fast.has_do_update_ops && !fd_upsert_within_arena(plan, values) {
                    return Ok(false);
                }
                if s.tree.path.is_empty() {
                    return Err(Error::Corrupt);
                }
                let depth = s.tree.path.len() as u64 - 1;
                let top = s.tree.path[depth as usize];
                let (_, data) = tr_cell_view(&s.pager, ticket, top.page, node, top.child)?;
                let Some(d) = data else {
                    return Err(Error::Corrupt);
                };
                if d.first.is_some() {
                    return Ok(false);
                }
                if !fd_upsert_patch_record(
                    s,
                    fast.table,
                    t,
                    rules,
                    primary,
                    sets,
                    top.page,
                    top.child,
                    depth as u32,
                    node,
                    ticket,
                    d.off as u64,
                    d.total,
                    max_local,
                    args,
                    defaults,
                    values,
                    fields,
                )? {
                    return Ok(false);
                }
                fd_finish(s, epoch, before, 1);
                Ok(true)
            }
        }
    })();
    if result.is_err() && s.pager.mutation != before {
        s.pager.phase = Phase::Poisoned;
    }
    result
}

// ---- Fast checked rowid UPDATE (CHECK, secondary index, rowid FK, trigger) --
#[inline]
pub fn fd_is_cmp_op(op: u8) -> bool {
    op == CMP_EQ || op == CMP_NE || op == CMP_LT || op == CMP_LE || op == CMP_GT || op == CMP_GE
}

#[inline]
pub fn fd_flip_cmp(op: u8) -> u8 {
    if op == CMP_LT {
        CMP_GT
    } else if op == CMP_LE {
        CMP_GE
    } else if op == CMP_GT {
        CMP_LT
    } else if op == CMP_GE {
        CMP_LE
    } else {
        op
    }
}

#[inline]
pub fn fd_eval_cmp_i64(a: i64, op: u8, b: i64) -> bool {
    if op == CMP_EQ {
        a == b
    } else if op == CMP_NE {
        a != b
    } else if op == CMP_LT {
        a < b
    } else if op == CMP_LE {
        a <= b
    } else if op == CMP_GT {
        a > b
    } else {
        a >= b
    }
}

pub fn fd_check_int_lit(q: &Query, e: ExprId) -> Option<i64> {
    match q.exprs[e.raw as usize].kind {
        ExprKind::Lit(Val::Int(n)) => Some(n),
        ExprKind::Neg(inner) => match q.exprs[inner.raw as usize].kind {
            ExprKind::Lit(Val::Int(n)) => {
                if n == i64::MIN {
                    None
                } else {
                    Some(-n)
                }
            }
            _ => None,
        },
        _ => None,
    }
}

pub fn fd_collect_checks(
    q: &Query,
    e: ExprId,
    ncols: u64,
    rowid_alias: Option<u32>,
    checks: &mut [FastCheck; 4],
    nchecks: &mut u8,
) -> bool {
    match q.exprs[e.raw as usize].kind {
        ExprKind::And(a, b) => {
            fd_collect_checks(q, a, ncols, rowid_alias, checks, nchecks)
                && fd_collect_checks(q, b, ncols, rowid_alias, checks, nchecks)
        }
        ExprKind::CmpCol(cmp) => {
            if *nchecks as u64 >= FD_MAX_CHECKS || !fd_is_cmp_op(cmp.op) {
                return false;
            }
            let Val::Int(rhs) = cmp.lit else {
                return false;
            };
            if cmp.col as u64 >= ncols || rowid_alias == Some(cmp.col) {
                return false;
            }
            checks[*nchecks as usize] = FastCheck {
                col: cmp.col,
                op: cmp.op,
                rhs,
            };
            *nchecks += 1;
            true
        }
        ExprKind::Bin(bn) => {
            if *nchecks as u64 >= FD_MAX_CHECKS || !fd_is_cmp_op(bn.op) {
                return false;
            }
            if let ExprKind::Col(c) = q.exprs[bn.lhs.raw as usize].kind {
                if c as u64 >= ncols || rowid_alias == Some(c) {
                    return false;
                }
                let Some(rhs) = fd_check_int_lit(q, bn.rhs) else {
                    return false;
                };
                checks[*nchecks as usize] = FastCheck {
                    col: c,
                    op: bn.op,
                    rhs,
                };
                *nchecks += 1;
                return true;
            }
            if let ExprKind::Col(c) = q.exprs[bn.rhs.raw as usize].kind {
                if c as u64 >= ncols || rowid_alias == Some(c) {
                    return false;
                }
                let Some(rhs) = fd_check_int_lit(q, bn.lhs) else {
                    return false;
                };
                checks[*nchecks as usize] = FastCheck {
                    col: c,
                    op: fd_flip_cmp(bn.op),
                    rhs,
                };
                *nchecks += 1;
                return true;
            }
            false
        }
        _ => false,
    }
}

pub fn fd_compile_trig_insert(
    cat: &Catalog,
    owner_id: TableId,
    owner: &Table,
    step: &TriggerStep,
) -> Option<FastTrigInsert> {
    if step.verb != TriggerVerb::Insert || trigger_single_values_kind(step) != 1 {
        return None;
    }
    if !(step.mode.is_none() || step.mode == Some(ConflictPolicy::Abort)) {
        return None;
    }
    let Some(ChangeTarget::Table(ti)) = step.target else {
        return None;
    };
    if ti == owner_id
        || ti.raw as u64 >= cat.tables.len() as u64
        || ti.raw as u64 >= cat.schema.tables.len() as u64
    {
        return None;
    }
    let at = &cat.schema.tables[ti.raw as usize];
    let arules = &cat.tables[ti.raw as usize];
    let ancols = at.cols.len() as u64;
    if ancols == 0
        || ancols > FD_MAX_TRIG_COLS
        || at.without_rowid
        || !at.generated.is_empty()
        || !at.generated_order.is_empty()
    {
        return None;
    }
    if !arules.secondaries.is_empty() || !arules.checks.is_empty() || arules.has_references {
        return None;
    }
    if !arules.strict.is_empty() && arules.strict.len() as u64 != ancols {
        return None;
    }
    let Some(at_obj) = table_object(cat, ti).ok() else {
        return None;
    };
    if trigger_target_has_trigger(cat, at_obj) {
        return None;
    }
    let aprim = &cat.trees[arules.primary.raw as usize];
    if !matches!(aprim.kind, TreeKind::Rowids(_)) {
        return None;
    }
    let aslots = &aprim.slots;
    if aslots.len() as u64 != ancols {
        return None;
    }
    for i in 0..ancols {
        let col = &at.cols[i as usize];
        if !matches!(col.dflt, Dflt::None | Dflt::Null)
            || !matches!(col.visibility, Visibility::Visible)
            || col.generated
        {
            return None;
        }
        if !aslots.is_empty() {
            match aslots[i as usize] {
                Field::Column(c) => {
                    if c.raw as u64 != i {
                        return None;
                    }
                }
                Field::NullAlias => {
                    if at.rowid_alias != Some(i as u32) {
                        return None;
                    }
                }
                Field::Rowid => return None,
            }
        }
    }
    let q = &step.arena;
    if q.value_rows.len() != 1
        || q.value_rows[0].len() as u64 != step.width
        || step.targets.len() as u64 != step.width
    {
        return None;
    }
    let mut args = [FastTrigArg::Null; 16];
    let mut seen = [false; 16];
    let exprs = &q.value_rows[0];
    for k in 0..step.width {
        let Target::Column(dst) = step.targets[k as usize] else {
            return None;
        };
        let di = dst.raw as u64;
        if di >= ancols || at.rowid_alias == Some(dst.raw) || seen[di as usize] {
            return None;
        }
        seen[di as usize] = true;
        let arg = match q.exprs[exprs[k as usize].raw as usize].kind {
            ExprKind::Extension(site) => {
                if site as u64 >= q.operands.len() as u64 {
                    return None;
                }
                let rslot = q.operands[site as usize].slot.raw as u64;
                if rslot >= step.reads.len() as u64 {
                    return None;
                }
                let rd = step.reads[rslot as usize];
                match rd.target {
                    Target::Rowid => {
                        if matches!(rd.side, RegisterSide::Old) {
                            FastTrigArg::OldRowid
                        } else if matches!(rd.side, RegisterSide::New) {
                            FastTrigArg::NewRowid
                        } else {
                            return None;
                        }
                    }
                    Target::Column(sc) => {
                        if sc.raw as u64 >= owner.cols.len() as u64 {
                            return None;
                        }
                        if owner.rowid_alias == Some(sc.raw) {
                            if matches!(rd.side, RegisterSide::Old) {
                                FastTrigArg::OldRowid
                            } else if matches!(rd.side, RegisterSide::New) {
                                FastTrigArg::NewRowid
                            } else {
                                return None;
                            }
                        } else if matches!(rd.side, RegisterSide::Old) {
                            FastTrigArg::OldCol(sc.raw)
                        } else if matches!(rd.side, RegisterSide::New) {
                            FastTrigArg::NewCol(sc.raw)
                        } else {
                            return None;
                        }
                    }
                }
            }
            ExprKind::Lit(Val::Null) => FastTrigArg::Null,
            ExprKind::Lit(Val::Int(v)) => FastTrigArg::Int(v),
            ExprKind::Truth(b) => FastTrigArg::Int(if b { 1 } else { 0 }),
            _ => return None,
        };
        args[di as usize] = arg;
    }
    for i in 0..ancols {
        if arules.required[i as usize] && at.rowid_alias != Some(i as u32) && !seen[i as usize] {
            return None;
        }
    }
    Some(FastTrigInsert {
        active: true,
        target: ti,
        ncols: ancols,
        autoinc: at.autoincrement.is_some(),
        args,
    })
}

/// Prepared single-row `UPDATE t SET ... WHERE rowid = k` supporting simple
/// integer CHECKs, at most one non-partial secondary index, up to four
/// immediate rowid parent FKs (no incoming FKs), and at most one unconditional
/// single-INSERT AFTER UPDATE trigger into a leaf table.
pub fn fast_update_checked_plan(
    cat: &Catalog,
    m: &Mutation,
    units: &[TriggerUnit],
) -> Option<FastDml> {
    let ChangeTarget::Table(table) = m.target else {
        return None;
    };
    if table.raw as u64 >= cat.tables.len() as u64
        || table.raw as u64 >= cat.schema.tables.len() as u64
    {
        return None;
    }
    if m.returning.is_some() || m.deferred || !m.query.subqueries.is_empty() {
        return None;
    }
    if !(m.policy.is_none() || m.policy == Some(ConflictPolicy::Abort)) {
        return None;
    }
    let t = &cat.schema.tables[table.raw as usize];
    let rules = &cat.tables[table.raw as usize];
    let primary = &cat.trees[rules.primary.raw as usize];
    let ncols = t.cols.len() as u64;
    if t.without_rowid
        || !matches!(primary.kind, TreeKind::Rowids(_))
        || !t.generated.is_empty()
        || t.autoincrement.is_some()
    {
        return None;
    }
    if ncols == 0 || ncols > FD_MAX_COLS {
        return None;
    }
    if !rules.strict.is_empty() && rules.strict.len() as u64 != ncols {
        return None;
    }
    let q = &m.query;
    if m.targets.is_empty()
        || m.targets.len() as u64 > FD_MAX_SETS
        || q.cols.len() != m.targets.len()
    {
        return None;
    }
    if m.indexes.len() > 1 {
        return None;
    }
    let Some(key) = fd_key(q, t) else {
        return None;
    };
    let mut sets: Vec<FastSet> = Vec::new();
    for i in 0..m.targets.len() as u64 {
        let Target::Column(col) = m.targets[i as usize] else {
            return None;
        };
        if col.raw as u64 >= ncols
            || t.rowid_alias == Some(col.raw)
            || t.cols[col.raw as usize].generated
        {
            return None;
        }
        for prev in 0..i {
            if sets[prev as usize].col == col.raw {
                return None;
            }
        }
        let Some(field) = fd_field(primary, col.raw) else {
            return None;
        };
        let Some(rhs) = fd_rhs(q, t, primary, q.cols[i as usize].expr) else {
            return None;
        };
        sets.push(FastSet {
            col: col.raw,
            field,
            rhs,
        });
    }
    let mut checks = [FastCheck {
        col: 0,
        op: 0,
        rhs: 0,
    }; 4];
    let mut nchecks = 0u8;
    for cq in rules.checks.iter() {
        if cq.cols.len() != 1 {
            return None;
        }
        if !fd_collect_checks(
            cq,
            cq.cols[0].expr,
            ncols,
            t.rowid_alias,
            &mut checks,
            &mut nchecks,
        ) {
            return None;
        }
    }
    for ci in 0..nchecks {
        if matches!(
            t.cols[checks[ci as usize].col as usize].affinity,
            Affinity::Real
        ) {
            return None;
        }
    }
    let mut has_sec = false;
    let mut sec_tree = TreeId { raw: 0 };
    let mut sec_unique_terms = 0u32;
    let mut sec_ncols = 0u8;
    let mut sec_cols = [0u32; 8];
    if m.indexes.len() == 1 {
        let sid = m.indexes[0];
        if sid.raw as u64 >= cat.trees.len() as u64 {
            return None;
        }
        let in_rules = 'find_1: {
            for &rs in rules.secondaries.iter() {
                if rs == sid {
                    break 'find_1 true;
                }
            }
            false
        };
        if !in_rules {
            return None;
        }
        let sec = &cat.trees[sid.raw as usize];
        if !matches!(sec.kind, TreeKind::Secondary(_)) || sec.partial.is_some() {
            return None;
        }
        let sslots = &sec.slots;
        if sslots.len() < 2 || sslots.len() as u64 - 1 > FD_MAX_SEC_COLS {
            return None;
        }
        if !matches!(sslots[sslots.len() - 1], Field::Rowid) {
            return None;
        }
        let nc = sslots.len() as u64 - 1;
        for k in 0..nc {
            let Field::Column(c) = sslots[k as usize] else {
                return None;
            };
            if c.raw as u64 >= ncols {
                return None;
            }
            sec_cols[k as usize] = c.raw;
        }
        let ut = match sec.unique {
            UniquePrefix::Terms(nt) => {
                if nt == 0 || nt as u64 > nc {
                    return None;
                }
                nt
            }
            _ => 0,
        };
        has_sec = true;
        sec_tree = sid;
        sec_unique_terms = ut;
        sec_ncols = nc as u8;
    }
    let mut fks = [FastFk {
        set_idx: 0,
        parent_tree: TreeId { raw: 0 },
    }; 4];
    let mut nfks = 0u8;
    let mut trig = FastTrigInsert {
        active: false,
        target: TableId { raw: 0 },
        ncols: 0,
        autoinc: false,
        args: [FastTrigArg::Null; 16],
    };
    if let Some(objects) = &cat.objects {
        for r in objects.references.iter() {
            if let Some(pk) = &r.resolved
                && pk.table == table
            {
                return None;
            }
            if r.owner == table {
                let Some(pk) = &r.resolved else {
                    return None;
                };
                if r.timing != RefTime::Immediate || pk.table == table || pk.pairs.len() != 1 {
                    return None;
                }
                if pk.tree.raw as u64 >= cat.trees.len() as u64 {
                    return None;
                }
                if !matches!(cat.trees[pk.tree.raw as usize].kind, TreeKind::Rowids(_)) {
                    return None;
                }
                let child_col = pk.pairs[0].child.raw;
                for si in 0..sets.len() as u64 {
                    if sets[si as usize].col == child_col {
                        if nfks as u64 >= FD_MAX_FKS {
                            return None;
                        }
                        fks[nfks as usize] = FastFk {
                            set_idx: si as u8,
                            parent_tree: pk.tree,
                        };
                        nfks += 1;
                    }
                }
            }
        }
        if !objects.triggers.is_empty() {
            let Some(obj) = table_object(cat, table).ok() else {
                return None;
            };
            let mut trig_count = 0u64;
            for rule in objects.triggers.iter() {
                if !fires_for(rule, obj, RowVerb::Update, &m.mentioned) {
                    continue;
                }
                if rule.timing != FireAt::After
                    || !rule.guard.is_empty()
                    || rule.body.len() != 1
                    || trig_count != 0
                {
                    return None;
                }
                let matched_unit = 'find_2: {
                    for unit in units.iter() {
                        if unit.line == rule.line {
                            if unit.condition.is_some() || unit.steps.len() != 1 {
                                return None;
                            }
                            let Some(compiled) =
                                fd_compile_trig_insert(cat, table, t, &unit.steps[0])
                            else {
                                return None;
                            };
                            trig = compiled;
                            break 'find_2 true;
                        }
                    }
                    false
                };
                if !matched_unit {
                    return None;
                }
                trig_count += 1;
            }
        }
    }
    if nchecks == 0 && !has_sec && nfks == 0 && !trig.active {
        return None;
    }
    Some(FastDml::UpdateChecked(Box::new(FastUpdateChecked {
        table,
        key,
        sets,
        nchecks,
        checks,
        has_sec,
        sec_tree,
        sec_unique_terms,
        sec_ncols,
        sec_cols,
        nfks,
        fks,
        trig,
    })))
}

#[inline]
pub fn fd_find_set(sets: &[FastSet], col: u32) -> u8 {
    for i in 0..sets.len() as u64 {
        if sets[i as usize].col == col {
            return i as u8;
        }
    }
    255
}

/// Read an integer or NULL column from either `cells[set_idx]` (when `is_new`
/// and present in `sets`) or the decoded `record`. Returns `.None` for any
/// non-integer, non-NULL value.
#[inline]
pub fn fd_col_int_or_null(
    record: &[u8],
    rec: &Rec,
    sets: &[FastSet],
    cells: &[FastCell],
    primary: &TreeSpec,
    col: u32,
    is_new: bool,
) -> Result<Option<Option<i64>>, Error> {
    if is_new {
        let si = fd_find_set(sets, col);
        if si != 255 {
            return Ok(match cells[si as usize] {
                FastCell::Null => Some(None),
                FastCell::Int(v) => Some(Some(v)),
                _ => None,
            });
        }
    }
    let Some(f) = fd_field(primary, col) else {
        return Ok(None);
    };
    fd_stored(record, rec, f)
}

pub fn fd_encode_sec_from(
    sec_cols: [u32; 8],
    sec_ncols: u64,
    id: i64,
    record: &[u8],
    rec: &Rec,
    sets: &[FastSet],
    cells: &[FastCell],
    values: &[OwnedVal],
    lits: &[u8],
    t: &Table,
    primary: &TreeSpec,
    is_new: bool,
    max_local: u64,
    non_null_terms: u64,
    out: &mut Bytes,
) -> Result<bool, Error> {
    let mut tys = [0u64; 9];
    let mut srcs = [255u8; 8];
    let mut fields = [0u32; 8];
    let mut serials = 0u64;
    let mut body = 0u64;
    let id_ty = serial_int(id);
    for k in 0..sec_ncols {
        let c = sec_cols[k as usize];
        let ty = if is_new && fd_find_set(sets, c) != 255 {
            let si = fd_find_set(sets, c);
            srcs[k as usize] = si;
            fd_serial(cells[si as usize], values)?
        } else if t.rowid_alias == Some(c) {
            srcs[k as usize] = 254;
            id_ty
        } else {
            let Some(f) = fd_field(primary, c) else {
                return Ok(false);
            };
            if f as u64 >= rec.types.len() as u64 {
                return Ok(false);
            }
            fields[k as usize] = f;
            rec.types[f as usize]
        };
        if k < non_null_terms && ty == 0 {
            return Ok(false);
        }
        if ty == 10 || ty == 11 {
            return Ok(false);
        }
        tys[k as usize] = ty;
        serials += varint_len(ty);
        let w = serial_len(ty)?;
        if w > max_local - body {
            return Ok(false);
        }
        body += w;
    }
    tys[sec_ncols as usize] = id_ty;
    serials += varint_len(id_ty);
    let id_w = tr_int_width(id_ty);
    if id_w > max_local - body {
        return Ok(false);
    }
    body += id_w;
    let h = serial_header_len(serials);
    if h > max_local - body || h + body == 0 {
        return Ok(false);
    }
    out.clear();
    out.reserve((h + body) as usize);
    put_varint(out, h);
    for k in 0..(sec_ncols + 1) {
        put_varint(out, tys[k as usize]);
    }
    for k in 0..sec_ncols {
        let tag = srcs[k as usize];
        if tag < 254 {
            fd_put_with(cells[tag as usize], tys[k as usize], values, lits, out);
        } else if tag == 254 {
            tr_put_int(out, id, id_w);
        } else {
            let w = serial_len(tys[k as usize])?;
            if w != 0 {
                let off = rec.offs[fields[k as usize] as usize];
                if off > record.len() as u64 || w > record.len() as u64 - off {
                    return Err(Error::Corrupt);
                }
                fd_append_small(out, &record[off as usize..(off + w) as usize]);
            }
        }
    }
    tr_put_int(out, id, id_w);
    Ok(true)
}

pub fn fd_aff_allows_serial(aff: Affinity, ty: u64) -> bool {
    if ty == 0 {
        return true;
    }
    if matches!(aff, Affinity::Blob | Affinity::None) {
        return true;
    }
    if matches!(aff, Affinity::Integer | Affinity::Numeric) {
        return serial_is_int(ty);
    }
    if matches!(aff, Affinity::Real) {
        return ty == 7;
    }
    if matches!(aff, Affinity::Text) {
        return ty >= 13 && (ty & 1) == 1;
    }
    false
}

pub fn fd_encode_trig_rec(
    trig: &FastTrigInsert,
    owner: &Table,
    at: &Table,
    arules: &Rules,
    id: i64,
    record: &[u8],
    rec: &Rec,
    sets: &[FastSet],
    cells: &[FastCell],
    values: &[OwnedVal],
    lits: &[u8],
    primary: &TreeSpec,
    max_local: u64,
    out: &mut Bytes,
) -> Result<bool, Error> {
    if trig.ncols > 16 || max_local > MAX_PAGE_SIZE || record.len() as u64 > MAX_PAGE_SIZE {
        return Ok(false);
    }
    let mut tys = [0u64; 16];
    let mut kinds = [0u8; 16]; // 0=null, 1=int(iv), 2=cell(si), 3=raw(rf)
    let mut ivs = [0i64; 16];
    let mut rfs = [0u32; 16];
    let mut serials = 0u64;
    let mut body = 0u64;
    let has_strict = !arules.strict.is_empty();
    for i in 0..trig.ncols {
        if at.rowid_alias == Some(i as u32) {
            tys[i as usize] = 0;
            serials = serials.wrapping_add(1);
            continue;
        }
        let aff = at.cols[i as usize].affinity;
        let ty = match trig.args[i as usize] {
            FastTrigArg::Null => 0u64,
            FastTrigArg::Int(v) => {
                kinds[i as usize] = 1;
                ivs[i as usize] = v;
                serial_int(v)
            }
            FastTrigArg::OldRowid | FastTrigArg::NewRowid => {
                kinds[i as usize] = 1;
                ivs[i as usize] = id;
                serial_int(id)
            }
            FastTrigArg::OldCol(c) => {
                let Some(f) = fd_field(primary, c) else {
                    return Ok(false);
                };
                if c as u64 >= owner.cols.len() as u64 || f as u64 >= rec.types.len() as u64 {
                    return Ok(false);
                }
                let raw_ty = rec.types[f as usize];
                if raw_ty == 7
                    || (matches!(owner.cols[c as usize].affinity, Affinity::Real)
                        && serial_is_int(raw_ty))
                {
                    return Ok(false);
                }
                kinds[i as usize] = 3;
                rfs[i as usize] = f;
                raw_ty
            }
            FastTrigArg::NewCol(c) => {
                let si = fd_find_set(sets, c);
                if si != 255 {
                    if c as u64 >= owner.cols.len() as u64 {
                        return Ok(false);
                    }
                    if let FastCell::Real(fv) = cells[si as usize]
                        && fv.is_nan()
                    {
                        return Ok(false);
                    }
                    let set_ty = fd_serial(cells[si as usize], values)?;
                    if matches!(owner.cols[c as usize].affinity, Affinity::Real)
                        && serial_is_int(set_ty)
                    {
                        return Ok(false);
                    }
                    kinds[i as usize] = 2;
                    rfs[i as usize] = si as u32;
                    set_ty
                } else {
                    let Some(f) = fd_field(primary, c) else {
                        return Ok(false);
                    };
                    if c as u64 >= owner.cols.len() as u64 || f as u64 >= rec.types.len() as u64 {
                        return Ok(false);
                    }
                    let raw_ty = rec.types[f as usize];
                    if raw_ty == 7
                        || (matches!(owner.cols[c as usize].affinity, Affinity::Real)
                            && serial_is_int(raw_ty))
                    {
                        return Ok(false);
                    }
                    kinds[i as usize] = 3;
                    rfs[i as usize] = f;
                    raw_ty
                }
            }
        };
        if ty == 0 && arules.required[i as usize] {
            return Ok(false);
        }
        if ty == 10 || ty == 11 {
            return Ok(false);
        }
        if !fd_aff_allows_serial(aff, ty) {
            return Ok(false);
        }
        if has_strict && !strict_admits(arules.strict[i as usize], ty) {
            return Ok(false);
        }
        tys[i as usize] = ty;
        let w = if ty < 0x80 {
            serials = serials.wrapping_add(1);
            fast_serial_len(ty as u8)
        } else {
            serials = serials.wrapping_add(varint_len(ty));
            serial_len(ty)?
        };
        if w > max_local.wrapping_sub(body) {
            return Ok(false);
        }
        body = body.wrapping_add(w);
    }
    let h = serial_header_len(serials);
    if h > max_local.wrapping_sub(body) || h.wrapping_add(body) == 0 {
        return Ok(false);
    }
    out.clear();
    out.reserve(h.wrapping_add(body) as usize);
    put_varint(out, h);
    for i in 0..trig.ncols {
        put_varint(out, tys[i as usize]);
    }
    for i in 0..trig.ncols {
        let kd = kinds[i as usize];
        if kd == 0 {
            continue;
        }
        let ty = tys[i as usize];
        if kd == 1 {
            tr_put_int(out, ivs[i as usize], tr_int_width(ty));
        } else if kd == 2 {
            fd_put_with(cells[rfs[i as usize] as usize], ty, values, lits, out);
        } else {
            let w = if ty < 0x80 {
                fast_serial_len(ty as u8)
            } else {
                serial_len(ty)?
            };
            if w != 0 {
                let off = rec.offs[rfs[i as usize] as usize];
                if off > record.len() as u64 || w > (record.len() as u64).wrapping_sub(off) {
                    return Err(Error::Corrupt);
                }
                fd_append_small(out, &record[off as usize..off.wrapping_add(w) as usize]);
            }
        }
    }
    Ok(true)
}

/// Check whether either adjacent slot (`uslot - 1` or `uslot`) on index leaf `uleaf`
/// holds a wholly local payload byte-identical to `old_sec`. Returns its page-relative
/// payload byte offset when found.
pub fn fd_find_adj_index_cell(
    p: &Pager,
    ticket: Ticket,
    uleaf: PageId,
    unode: Node,
    uslot: u32,
    old_sec: &[u8],
) -> Option<u64> {
    if !matches!(unode.kind, NodeKind::IndexLeaf) || old_sec.is_empty() {
        return None;
    }
    let Ok(page) = page_view(p, ticket) else {
        return None;
    };
    let plen = page.len() as u64;
    let target_len = old_sec.len() as u64;
    if uslot > 0 && uslot - 1 < unode.count {
        let Ok((_, data_opt)) = tr_cell_view(p, ticket, uleaf, unode, uslot - 1) else {
            return None;
        };
        if let Some(d) = data_opt
            && d.first.is_none()
            && d.local as u64 == target_len
        {
            let off = d.off as u64;
            if off <= plen
                && target_len <= plen - off
                && mu_bytes(&page[off as usize..(off + target_len) as usize], old_sec)
            {
                return Some(off);
            }
        }
    }
    if uslot < unode.count {
        let Ok((_, data_opt)) = tr_cell_view(p, ticket, uleaf, unode, uslot) else {
            return None;
        };
        if let Some(d) = data_opt
            && d.first.is_none()
            && d.local as u64 == target_len
        {
            let off = d.off as u64;
            if off <= plen
                && target_len <= plen - off
                && mu_bytes(&page[off as usize..(off + target_len) as usize], old_sec)
            {
                return Some(off);
            }
        }
    }
    None
}

pub fn fast_update_checked(
    s: &mut Session,
    fast: &FastUpdateChecked,
    lits: &[u8],
    values: &[OwnedVal],
) -> Result<bool, Error> {
    if !fd_ready_session(s) {
        return Ok(false);
    }
    let Some(held) = s.catalog.clone() else {
        return Ok(false);
    };
    let cat = &*held;
    let epoch = cat.epoch;
    if epoch != s.pager.schema_epoch {
        return Ok(false);
    }
    if fast.table.raw as u64 >= cat.tables.len() as u64
        || fast.table.raw as u64 >= cat.schema.tables.len() as u64
    {
        return Ok(false);
    }
    let t = &cat.schema.tables[fast.table.raw as usize];
    let rules = &cat.tables[fast.table.raw as usize];
    let primary = &cat.trees[rules.primary.raw as usize];
    if t.without_rowid || !matches!(primary.kind, TreeKind::Rowids(_)) || !t.generated.is_empty() {
        return Ok(false);
    }
    let sets = &fast.sets;
    let child_tracked = fd_tracked(&s.facts, fast.table, sets, false);
    let usable = s.pager.pool.geometry.usable;
    if usable < 35 {
        return Ok(false);
    }
    let max_local = usable - 35;
    if fast.has_sec {
        let sec = &cat.trees[fast.sec_tree.raw as usize];
        if sec.partial.is_some() || !mu_coverage_exact(cat, &s.pager, &s.facts, sec) {
            return Ok(false);
        }
        if tr_index_max_local(s.pager.pool.geometry) == 0 {
            return Ok(false);
        }
    }
    let none_sets: [FastSet; 0] = [];
    let audit_tracked =
        fast.trig.active && fd_tracked(&s.facts, fast.trig.target, &none_sets, true);
    let result: Result<_, Error> = (|| {
        s.rules.schema_used = true;
        let Some(key_opt) = fd_integer(fast.key, values) else {
            return Ok(false);
        };
        let before = s.pager.mutation;
        let Some(id) = key_opt else {
            fd_finish(s, epoch, before, 0);
            return Ok(true);
        };
        let mut hit = empty_rowid_hit();
        let Some(cticket) = tr_rowid_lookup(&mut s.pager, primary, id, &mut s.tree, &mut hit)?
        else {
            fd_finish(s, epoch, before, 0);
            return Ok(true);
        };
        if hit.has_overflow {
            return Ok(false);
        }
        let off = hit.off as u64;
        let total = hit.total;
        let pslots_len = primary.slots.len() as u64;
        let leaf = hit.leaf;
        let slot = hit.slot;
        let node = hit.node;
        let mut fk_vals = [None; 4];
        let plan: FdPlan;
        {
            let page = page_view(&s.pager, cticket)?;
            if off > page.len() as u64 || total > page.len() as u64 - off {
                return Err(Error::Corrupt);
            }
            let record = &page[off as usize..(off + total) as usize];
            checked_record(record, total, &mut s.exec.decode.left)?;
            if s.exec.decode.left.types.len() as u64 != pslots_len {
                return Ok(false);
            }
            plan = fd_splice(
                sets,
                t,
                rules,
                record,
                &s.exec.decode.left,
                values,
                lits,
                max_local,
                true,
                &mut s.insert.cells,
                &mut s.insert.record.bytes,
            )?;
            if matches!(plan, FdPlan::Reject) {
                return Ok(false);
            }
            let cells = &s.insert.cells;
            for ci in 0..fast.nchecks as u64 {
                let ck = fast.checks[ci as usize];
                let Some(vo) = fd_col_int_or_null(
                    record,
                    &s.exec.decode.left,
                    sets,
                    cells,
                    primary,
                    ck.col,
                    true,
                )?
                else {
                    return Ok(false);
                };
                if let Some(v) = vo
                    && !fd_eval_cmp_i64(v, ck.op, ck.rhs)
                {
                    return Ok(false);
                }
            }
            if s.rules.foreign_keys {
                for fi in 0..fast.nfks as u64 {
                    let si = fast.fks[fi as usize].set_idx;
                    match cells[si as usize] {
                        FastCell::Null => {
                            fk_vals[fi as usize] = None;
                        }
                        FastCell::Int(pid) => {
                            fk_vals[fi as usize] = Some(pid);
                        }
                        _ => return Ok(false),
                    }
                }
            }
            if fast.has_sec {
                let sec_max = tr_index_max_local(s.pager.pool.geometry);
                let nc = fast.sec_ncols as u64;
                if !fd_encode_sec_from(
                    fast.sec_cols,
                    nc,
                    id,
                    record,
                    &s.exec.decode.left,
                    sets,
                    cells,
                    values,
                    lits,
                    t,
                    primary,
                    false,
                    sec_max,
                    0,
                    &mut s.work.val_buf.bytes,
                )? {
                    return Ok(false);
                }
                if !fd_encode_sec_from(
                    fast.sec_cols,
                    nc,
                    id,
                    record,
                    &s.exec.decode.left,
                    sets,
                    cells,
                    values,
                    lits,
                    t,
                    primary,
                    true,
                    sec_max,
                    fast.sec_unique_terms as u64,
                    &mut s.work.key_buf.bytes,
                )? {
                    return Ok(false);
                }
            }
            if fast.trig.active {
                let at = &cat.schema.tables[fast.trig.target.raw as usize];
                let arules = &cat.tables[fast.trig.target.raw as usize];
                if !fd_encode_trig_rec(
                    &fast.trig,
                    t,
                    at,
                    arules,
                    id,
                    record,
                    &s.exec.decode.left,
                    sets,
                    cells,
                    values,
                    lits,
                    primary,
                    max_local,
                    &mut s.exec.decode.bytes,
                )? {
                    return Ok(false);
                }
            }
            if child_tracked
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
                return Ok(false);
            }
        }
        let sec_changed = fast.has_sec && !mu_bytes(&s.work.val_buf.bytes, &s.work.key_buf.bytes);
        let mut u_land: Option<(Node, Ticket, PageId, u32)> = None;
        if sec_changed && fast.sec_unique_terms != 0 {
            let sec = &cat.trees[fast.sec_tree.raw as usize];
            let (uhit, unode, uticket) = fd_find_record_fast(
                &mut s.pager,
                sec,
                &s.work.key_buf.bytes,
                fast.sec_unique_terms,
                &mut s.tree,
            )?;
            if uhit {
                return Ok(false);
            }
            let plen = s.tree.path.len() as u64;
            if plen != 0
                && matches!(unode.kind, NodeKind::IndexLeaf)
                && s.tree.path[(plen - 1) as usize].page != leaf
            {
                let st = s.tree.path[(plen - 1) as usize];
                u_land = Some((unode, uticket, st.page, st.child));
            }
        }
        if s.rules.foreign_keys {
            for fi in 0..fast.nfks as u64 {
                if let Some(pid) = fk_vals[fi as usize] {
                    let ptree = &cat.trees[fast.fks[fi as usize].parent_tree.raw as usize];
                    let mut fhit = empty_rowid_hit();
                    if fd_fk_lookup_rowid(
                        &mut s.pager,
                        ptree,
                        pid,
                        primary.root.raw,
                        &mut s.tree,
                        &mut fhit,
                    )?
                    .is_none()
                    {
                        return Ok(false);
                    }
                }
            }
        }
        let was_virtual =
            matches!(s.pager.edits.live, Some(lv) if matches!(lv.extent, Extent::Virtual));
        let audit_cached = if fast.trig.active {
            fast_edge(s, fast.trig.target, epoch)
        } else {
            None
        };
        let mut audit_edge_ok = !was_virtual
            && matches!(audit_cached, Some(ae) if ae.initial == ae.count && ae.page != leaf);
        let mut audit_id = 0i64;
        let mut seq_cache: SeqCache = SeqCache::Unknown;
        let mut seq_fast: Option<(PageId, u64, u32, u64)> = None;
        if fast.trig.active {
            let at = &cat.schema.tables[fast.trig.target.raw as usize];
            let aprim = &cat.trees[cat.tables[fast.trig.target.raw as usize].primary.raw as usize];
            let last_opt = match audit_cached {
                Some(e) => e.last,
                None => tr_max_rowid(&mut s.pager, aprim)?,
            };
            if fast.trig.autoinc {
                let Some(si) = seq_table(cat) else {
                    return Ok(false);
                };
                if si >= cat.tables.len() as u64 {
                    return Ok(false);
                }
                let seq_root = cat.trees[cat.tables[si as usize].primary.raw as usize].root;
                let Some(old_seq) = seq_cached(&mut s.pager, cat, &at.name, &mut seq_cache)? else {
                    return Ok(false);
                };
                let base_id = match last_opt {
                    Some(l) => {
                        if l > old_seq.seq {
                            l
                        } else {
                            old_seq.seq
                        }
                    }
                    None => {
                        if old_seq.seq > 0 {
                            old_seq.seq
                        } else {
                            0
                        }
                    }
                };
                if base_id == i64::MAX {
                    return Ok(false);
                }
                audit_id = base_id + 1;
                if let Some(ae) = audit_cached
                    && ae.page == seq_root
                {
                    audit_edge_ok = false;
                }
                let want_serial = serial_int(audit_id);
                if seq_cache_can_use(&s.pager, cat, seq_root)
                    && seq_cache_matches(&s.pager, cat, seq_root)
                    && s.pager.edits.seq.complete
                    && let Some(ei) = seq_cache_find(&s.pager.edits.seq, &at.name)
                {
                    let entry = &s.pager.edits.seq.entries[ei as usize];
                    if entry.rowid == old_seq.rowid
                        && entry.seq_off != 0
                        && entry.serial as u64 == want_serial
                    {
                        seq_fast = Some((seq_root, ei, entry.seq_off, tr_int_width(want_serial)));
                    }
                }
                if audit_edge_ok && seq_fast.is_none() {
                    audit_edge_ok = false;
                }
            } else {
                audit_id = match last_opt {
                    Some(l) => {
                        if l == i64::MAX {
                            return Ok(false);
                        } else {
                            l + 1
                        }
                    }
                    None => 1,
                };
            }
            if s.exec.decode.bytes.len() as u64 > max_local {
                return Ok(false);
            }
        }
        // All constraints, checks, FKs, unique keys, and trigger limits succeeded.
        let live_ct = if tr_ticket_live(&s.pager, cticket, leaf) {
            cticket
        } else {
            fetch(&mut s.pager, leaf, VisibilityAt::Current, ReadHint::Seek)?
        };
        let keep_free = if hit.has_free {
            Some(hit.free_bytes)
        } else {
            None
        };
        let result: Result<_, Error> = (|| {
            s.insert.mark = None;
            if !matches!(plan, FdPlan::Spliced) {
                s.tree.out.ops.clear();
                s.tree.out.bytes.clear();
                {
                    let page = page_view(&s.pager, live_ct)?;
                    if off > page.len() as u64 || total > page.len() as u64 - off {
                        return Err(Error::Corrupt);
                    }
                    let record = &page[off as usize..(off + total) as usize];
                    fd_emit_same(
                        sets,
                        &s.insert.cells,
                        &s.exec.decode.left,
                        record,
                        off,
                        plan,
                        values,
                        lits,
                        &mut s.tree.out,
                    )?;
                }
                if !s.tree.out.ops.is_empty() {
                    tr_maybe_materialize(&mut s.pager)?;
                    let w = {
                        let permit = permit_page(&s.pager, leaf, WriteCause::Existing)?;
                        writable_known(&mut s.pager, permit, live_ct)
                    }?;
                    let (ws, wt, wi) = (w.frame.slot, w.frame.tag, w.frame.incarnation);
                    {
                        let patch = Patch::Program(&s.tree.out.ops, &s.tree.out.bytes);
                        patch_page(&mut s.pager, w, patch)
                    }?;
                    if !was_virtual {
                        match tr_ticket_after_patch(&s.pager, ws, wt, wi) {
                            Some(nt) => {
                                let mutation = s.pager.mutation;
                                tr_lc_update(
                                    &mut s.tree,
                                    leaf,
                                    nt,
                                    hit.has_free,
                                    hit.free_bytes,
                                    mutation,
                                )
                            }
                            None => {
                                let mutation = s.pager.mutation;
                                tr_lc_drop(&mut s.tree, leaf, mutation)
                            }
                        }
                    }
                }
            } else if s.insert.record.bytes.len() as u64 == total {
                let diff_opt = {
                    let page = page_view(&s.pager, live_ct)?;
                    if off > page.len() as u64 || total > page.len() as u64 - off {
                        return Err(Error::Corrupt);
                    }
                    fd_diff(
                        &page[off as usize..(off + total) as usize],
                        &s.insert.record.bytes,
                    )
                };
                if let Some((first, last)) = diff_opt {
                    let next = &s.insert.record.bytes;
                    let nt = fd_replace_page(
                        &mut s.pager,
                        leaf,
                        live_ct,
                        (off + first) as u32,
                        &next[first as usize..(last + 1) as usize],
                    )?;
                    {
                        let mutation = s.pager.mutation;
                        fd_lc_finish(&mut s.tree, leaf, nt, was_virtual, keep_free, mutation)
                    };
                }
            } else {
                let payload = &s.insert.record.bytes;
                let mut next_t: Option<Ticket> = None;
                if tr_local_leaf_swap(
                    &mut s.pager,
                    primary,
                    leaf,
                    live_ct,
                    node,
                    slot,
                    hit.begin as u64,
                    (hit.end - hit.begin) as u64,
                    id,
                    payload,
                    &mut s.tree,
                    &mut next_t,
                )? {
                    {
                        let mutation = s.pager.mutation;
                        fd_lc_finish(&mut s.tree, leaf, next_t, was_virtual, None, mutation)
                    };
                } else {
                    audit_edge_ok = false;
                    u_land = None;
                    change_cell(
                        &mut s.pager,
                        primary,
                        Change::Replace(Key::Rowid(id), payload),
                        &mut s.tree,
                    )?;
                }
            }
            if sec_changed {
                let sec = &cat.trees[fast.sec_tree.raw as usize];
                let old_sec = &s.work.val_buf.bytes;
                let new_sec = &s.work.key_buf.bytes;
                let mut swapped_in_place = false;
                if fast.sec_unique_terms != 0
                    && old_sec.len() == new_sec.len()
                    && !old_sec.is_empty()
                    && let Some((unode, uticket, uleaf, uslot)) = u_land
                    && uleaf != leaf
                    && matches!(unode.kind, NodeKind::IndexLeaf)
                    && tr_ticket_live(&s.pager, uticket, uleaf)
                    && let Some(poff) =
                        fd_find_adj_index_cell(&s.pager, uticket, uleaf, unode, uslot, old_sec)
                    && let Some((first, last)) = fd_diff(old_sec, new_sec)
                {
                    let sec_mut = s.pager.mutation;
                    let nt = fd_replace_page(
                        &mut s.pager,
                        uleaf,
                        uticket,
                        (poff + first) as u32,
                        &new_sec[first as usize..(last + 1) as usize],
                    )?;
                    if s.tree.lc_mutation == sec_mut {
                        {
                            let mutation = s.pager.mutation;
                            fd_lc_finish(&mut s.tree, uleaf, nt, was_virtual, None, mutation)
                        };
                    }
                    if audit_edge_ok
                        && let Some(ae) = audit_cached
                        && uleaf == ae.page
                    {
                        audit_edge_ok = false;
                    }
                    swapped_in_place = true;
                }
                if !swapped_in_place {
                    let rem_mut = s.pager.mutation;
                    remove_certified(&mut s.pager, t, sec, old_sec, &mut s.tree)?;
                    let rem_single =
                        s.pager.mutation.raw == rem_mut.raw + 1 && !s.tree.path.is_empty();
                    let rem_page = if rem_single {
                        s.tree.path[s.tree.path.len() - 1].page
                    } else {
                        PageId { raw: 0 }
                    };
                    if audit_edge_ok {
                        if !rem_single {
                            audit_edge_ok = false;
                        } else if let Some(ae) = audit_cached
                            && rem_page == ae.page
                        {
                            audit_edge_ok = false;
                        }
                    }
                    let mut inserted = false;
                    let mut ileaf = PageId { raw: 0 };
                    let mut sec_local = false;
                    if rem_single
                        && let Some((unode, uticket, uleaf, uslot)) = u_land
                        && rem_page != uleaf
                        && tr_ticket_live(&s.pager, uticket, uleaf)
                        && tr_local_index_add(
                            &mut s.pager,
                            sec,
                            uleaf,
                            uticket,
                            unode,
                            uslot,
                            new_sec,
                            &mut s.tree,
                        )?
                    {
                        inserted = true;
                        ileaf = uleaf;
                        sec_local = true;
                    }
                    if !inserted {
                        let terms = sec.order.len() as u64 as u32;
                        let (ihit, inode, iticket) =
                            tr_find_record(&mut s.pager, sec, new_sec, terms, &mut s.tree)?;
                        if ihit || s.tree.path.is_empty() {
                            return Err(Error::Corrupt);
                        }
                        ileaf = s.tree.path[s.tree.path.len() - 1].page;
                        sec_local = fd_insert_index_landed(
                            &mut s.pager,
                            sec,
                            inode,
                            iticket,
                            new_sec,
                            &mut s.tree,
                        )?;
                    }
                    if audit_edge_ok {
                        if !sec_local {
                            audit_edge_ok = false;
                        } else if let Some(ae) = audit_cached
                            && ileaf == ae.page
                        {
                            audit_edge_ok = false;
                        }
                    }
                }
            }
            let mut nested = 0i64;
            if fast.trig.active {
                let at = &cat.schema.tables[fast.trig.target.raw as usize];
                let aprim =
                    &cat.trees[cat.tables[fast.trig.target.raw as usize].primary.raw as usize];
                if fast.trig.autoinc {
                    let mut patched = false;
                    if audit_id > 0
                        && let Some((seq_root, ei, seq_off, w)) = seq_fast
                        && seq_cache_can_use(&s.pager, cat, seq_root)
                        && seq_cache_matches(&s.pager, cat, seq_root)
                        && s.pager.edits.seq.complete
                        && ei < s.pager.edits.seq.entries.len() as u64
                    {
                        let t_opt = match s.pager.edits.seq.ticket {
                            Some(st) => {
                                if tr_ticket_live(&s.pager, st, seq_root) {
                                    Some(st)
                                } else {
                                    None
                                }
                            }
                            None => None,
                        };
                        let mut buf = [0; 8];
                        let bits = audit_id as u64;
                        for k in 0..w {
                            buf[k as usize] = ((bits >> ((w - 1 - k) * 8)) & 0xff) as u8;
                        }
                        let seq_mut = s.pager.mutation;
                        let next_t = seq_patch_value(
                            &mut s.pager,
                            seq_root,
                            t_opt,
                            seq_off,
                            &buf[..w as usize],
                        )?;
                        if s.tree.lc_mutation == seq_mut {
                            {
                                let mutation = s.pager.mutation;
                                fd_lc_finish(
                                    &mut s.tree,
                                    seq_root,
                                    next_t,
                                    was_virtual,
                                    None,
                                    mutation,
                                )
                            };
                        }
                        s.pager.edits.seq.entries[ei as usize].seq = audit_id;
                        s.pager.edits.seq.ticket = next_t;
                        s.pager.edits.seq.complete = true;
                        s.pager.edits.seq.root = seq_root.raw;
                        patched = true;
                    }
                    if !patched {
                        audit_edge_ok = false;
                        seq_advance_cached(&mut s.pager, cat, &at.name, audit_id, &mut seq_cache)?;
                    }
                }
                s.insert.record.bytes.clear();
                s.insert
                    .record
                    .bytes
                    .extend_from_slice(&s.exec.decode.bytes);
                let edge = if audit_edge_ok {
                    if let Some(ae) = audit_cached {
                        let live_et = match ae.ticket {
                            Some(et) => {
                                if tr_ticket_live(&s.pager, et, ae.page) {
                                    Some(et)
                                } else {
                                    None
                                }
                            }
                            None => None,
                        };
                        RightEdge {
                            page: ae.page,
                            initial: ae.count,
                            count: ae.count,
                            last: ae.last,
                            revision: s.pager.mutation,
                            ticket: live_et,
                        }
                    } else {
                        tr_right_lazy(&mut s.pager, aprim, &mut s.insert.image, &mut s.tree)?
                    }
                } else {
                    tr_right_lazy(&mut s.pager, aprim, &mut s.insert.image, &mut s.tree)?
                };
                let aud_mut = s.pager.mutation;
                let next_aud = fd_append_rowid(s, fast.trig.target, epoch, aprim, edge, audit_id)?;
                if audit_edge_ok
                    && s.tree.lc_mutation == aud_mut
                    && let Some(ne) = next_aud
                {
                    {
                        let mutation = s.pager.mutation;
                        fd_lc_finish(&mut s.tree, ne.page, ne.ticket, was_virtual, None, mutation)
                    };
                }
                nested = 1;
            }
            if child_tracked {
                fd_account(
                    &mut s.facts,
                    fast.table,
                    sets,
                    &s.insert.cells,
                    &mut s.insert.row,
                );
            }
            if audit_tracked {
                let at = &cat.schema.tables[fast.trig.target.raw as usize];
                let aprim =
                    &cat.trees[cat.tables[fast.trig.target.raw as usize].primary.raw as usize];
                let abytes = &s.exec.decode.bytes;
                checked_record(abytes, abytes.len() as u64, &mut s.exec.decode.right)?;
                if !fd_class_row(
                    &s.facts,
                    at,
                    aprim,
                    fast.trig.target,
                    audit_id,
                    abytes,
                    &s.exec.decode.right,
                    &mut s.insert.row,
                )? {
                    return Err(Error::Corrupt);
                }
                mu_account(&mut s.facts, fast.trig.target, &s.insert.row, true);
            }
            fd_finish_nested(s, epoch, before, 1, nested);
            Ok(true)
        })();
        if result.is_err() && s.pager.mutation != before {
            s.pager.phase = Phase::Poisoned;
        }
        result
    })();
    {
        if !s.work.key_buf.bytes.is_empty() {
            s.work.key_buf.bytes.clear();
        }
        if !s.work.val_buf.bytes.is_empty() {
            s.work.val_buf.bytes.clear();
        }
        if !s.exec.decode.bytes.is_empty() {
            s.exec.decode.bytes.clear();
        }
    }
    result
}
