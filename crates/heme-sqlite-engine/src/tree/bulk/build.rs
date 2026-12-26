use crate::*;

// ---- pure streaming builder ------------------------------------------------
//
// Level 0 holds leaf cells, level h > 0 the dividers for level h - 1. Each
// level keeps its pending cells in BuilderLevel.left (right is scratch). A
// level whose pending cells exceed two pages emits its fullest legal first
// page at once and moves that page's divider up, so a level never holds more
// than about two pages of cells. Finish partitions every level bottom-up with
// the spine's partition, which rebalances the last groups, and the fixed root
// is formed last. Overflow chains stream page by page with at most two
// addresses outstanding.
/// A pure streaming builder for one tree whose fixed root is root.
pub fn builder(root: PageId, kind: PayloadKind, g: Geometry) -> Builder {
    let leaf = if matches!(kind, PayloadKind::Table) {
        NodeKind::TableLeaf
    } else {
        NodeKind::IndexLeaf
    };
    let first = BuilderLevel {
        height: 1,
        used: 0,
        left: neighborhood_new(),
        right: neighborhood_new(),
    };
    Builder {
        root,
        kind: leaf,
        geometry: g,
        levels: vec![first],
        pending: encoded_new(),
        previous: None,
        bk_phase: BkPhase::Input,
        bk_wait: BkWait::Idle,
        bk_rowid: 0,
        bk_payload: Bytes::new(),
        bk_body: Bytes::new(),
        bk_local: 0,
        bk_need: 0,
        bk_done: 0,
        bk_cur: None,
        bk_next: None,
        bk_first: None,
        bk_level: 0,
        bk_part: 0,
        bk_parts: 0,
        bk_job: neighborhood_new(),
        bk_div: Bytes::new(),
        bk_div_rowid: None,
    }
}

pub fn bk_kind(b: &Builder, level: u64) -> NodeKind {
    if level == 0 {
        b.kind
    } else {
        bl_parent_kind(b.kind)
    }
}

pub fn bk_copy_cell(src: &Neighborhood, i: u64, dst: &mut Neighborhood) -> Result<(), Error> {
    if i >= src.cells.len() as u64 {
        return Err(Error::Corrupt);
    }
    let c = src.cells[i as usize];
    nb_push(dst, nb_body(src, i)?, c.left, c.rowid)
}

/// Drop the first k pending cells of a level, keeping its right child.
pub fn bk_drop(lv: &mut BuilderLevel, k: u64) -> Result<(), Error> {
    let n = lv.left.cells.len() as u64;
    if k > n {
        return Err(Error::Corrupt);
    }
    let keep = lv.left.right;
    nb_clear(&mut lv.right);
    for i in k..n {
        bk_copy_cell(&lv.left, i, &mut lv.right)?;
    }
    std::mem::swap(&mut lv.left, &mut lv.right);
    lv.left.right = keep;
    nb_clear(&mut lv.right);
    Ok(())
}

pub fn bk_ensure_level(b: &mut Builder, level: u64) {
    while (b.levels.len() as u64) <= level {
        let h = b.levels.len() as u64 + 1;
        b.levels.push(BuilderLevel {
            height: h as u32,
            used: 0,
            left: neighborhood_new(),
            right: neighborhood_new(),
        });
    }
}

/// Save the divider that follows a page ending before cell end: a table
/// leaf's fence (its last rowid), or the promoted cell at end.
pub fn bk_save_divider(b: &mut Builder, level: u64, end: u64) -> Result<(), Error> {
    let kind = bk_kind(b, level);
    b.bk_div.clear();
    if matches!(kind, NodeKind::TableLeaf) {
        if end == 0 {
            return Err(Error::Corrupt);
        }
        let Some(r) = b.levels[level as usize].left.cells[(end - 1) as usize].rowid else {
            return Err(Error::Corrupt);
        };
        put_varint(&mut b.bk_div, r as u64);
        b.bk_div_rowid = Some(r);
        return Ok(());
    }
    if end >= b.levels[level as usize].left.cells.len() as u64 {
        return Err(Error::Corrupt);
    }
    b.bk_div
        .extend_from_slice(nb_body(&b.levels[level as usize].left, end)?);
    b.bk_div_rowid = b.levels[level as usize].left.cells[end as usize].rowid;
    Ok(())
}

/// Install the saved divider one level up with its left child.
pub fn bk_push_divider(b: &mut Builder, level: u64, child: PageId) -> Result<(), Error> {
    bk_ensure_level(b, level + 1);
    {
        let kind = bl_parent_kind(b.kind);
        let key = b.bk_div_rowid;
        bk_add(
            &mut b.levels[(level + 1) as usize],
            kind,
            &b.bk_div,
            Some(child),
            key,
        )
    }
}

/// Maintain the exact cost at the only two append sites. A flush removes
/// its prefix (including any promoted divider) before the next append.
pub fn bk_add(
    lv: &mut BuilderLevel,
    kind: NodeKind,
    body: &[u8],
    child: Option<PageId>,
    key: Option<i64>,
) -> Result<(), Error> {
    let c = nb_cell(&mut lv.left, body, child, key)?;
    lv.used += bl_cost(c, kind);
    lv.left.cells.push(c);
    Ok(())
}

/// A local payload is borrowed directly; overflow keeps its owner
/// until the last link has been written.
pub fn bk_push_leaf(
    lv: &mut BuilderLevel,
    kind: NodeKind,
    rowid: i64,
    payload: &[u8],
    first: Option<PageId>,
    u: u64,
    body: &mut Bytes,
) -> Result<(), Error> {
    let key = if matches!(kind, NodeKind::TableLeaf) {
        Some(rowid)
    } else {
        None
    };
    cell_body(kind, key, payload, first, u, body)?;
    bk_add(lv, kind, body, None, key)
}

/// The lowest level whose pending cells exceed two child pages.
pub fn bk_overfull(b: &Builder) -> Result<Option<u64>, Error> {
    let u = b.geometry.usable;
    for l in 0..b.levels.len() as u64 {
        let kind = bk_kind(b, l);
        let cap = node_capacity(kind, u, NodeSite::Child)?;
        if b.levels[l as usize].used > 2 * cap {
            return Ok(Some(l));
        }
    }
    Ok(None)
}

/// Stage the fullest legal first page of an overfull level as the job and ask
/// for its address.
pub fn bk_greedy(b: &mut Builder, level: u64) -> Result<Demand, Error> {
    let u = b.geometry.usable;
    let kind = bk_kind(b, level);
    let cap = node_capacity(kind, u, NodeSite::Child)?;
    let promote = bl_promotes(kind);
    let n = b.levels[level as usize].left.cells.len() as u64;
    let mut used = 0u64;
    let mut e = 0u64;
    while e < n {
        let c = bl_cost(b.levels[level as usize].left.cells[e as usize], kind);
        if used + c > cap {
            break;
        }
        used += c;
        e += 1;
    }
    if e == 0 || e >= n {
        return Err(Error::Corrupt);
    }
    nb_clear(&mut b.bk_job);
    for i in 0..e {
        bk_copy_cell(&b.levels[level as usize].left, i, &mut b.bk_job)?;
    }
    b.bk_job.right = if promote {
        b.levels[level as usize].left.cells[e as usize].left
    } else {
        None
    };
    b.bk_job.cuts.push(e as u32);
    bk_save_divider(b, level, e)?;
    if promote {
        used += bl_cost(b.levels[level as usize].left.cells[e as usize], kind);
    }
    b.levels[level as usize].used -= used;
    bk_drop(
        &mut b.levels[level as usize],
        if promote { e + 1 } else { e },
    )?;
    b.bk_level = level;
    b.bk_wait = BkWait::Address;
    Ok(Demand::Allocate((level + 1) as u32))
}

/// Split a group that fits one child page but not the fixed root into two
/// parts around the most even cut, so the root keeps a real divider.
pub fn bk_halve(nb: &mut Neighborhood, kind: NodeKind) -> Result<(), Error> {
    let promote = bl_promotes(kind);
    let n = nb.cells.len() as u64;
    let mut costs: Vec<u64> = vec![0];
    for i in 0..n {
        costs.push(costs[i as usize] + bl_cost(nb.cells[i as usize], kind));
    }
    let mut best = 0u64;
    let mut worst = costs[n as usize];
    let last = if promote { n - 1 } else { n };
    for e in 1..last {
        let rest_start = if promote { e + 1 } else { e };
        let w = costs[e as usize].max(costs[n as usize] - costs[rest_start as usize]);
        if best == 0 || w < worst {
            best = e;
            worst = w;
        }
    }
    if best == 0 {
        return Err(Error::Corrupt);
    }
    nb.cuts.clear();
    nb.cuts.push(best as u32);
    nb.cuts.push(n as u32);
    Ok(())
}

/// Plan the next finishing level, or move to the root. .None means the state
/// advanced without a demand.
pub fn bk_finish(b: &mut Builder) -> Result<Option<Demand>, Error> {
    let u = b.geometry.usable;
    let l = b.bk_level;
    let top = b.levels.len() as u64 - 1;
    if l > top {
        return Err(Error::Corrupt);
    }
    let kind = bk_kind(b, l);
    if b.bk_parts == 0 {
        let n = b.levels[l as usize].left.cells.len() as u64;
        if l == top {
            let site: NodeSite = NodeSite::Root(b.root);
            if bl_used(&b.levels[l as usize].left, kind) <= node_capacity(kind, u, site)?
                && count_ok(site, kind, n as u32)
            {
                b.bk_phase = BkPhase::Root;
                return Ok(None);
            }
        }
        partition(
            &mut b.levels[l as usize].left,
            kind,
            u as u32,
            NodeSite::Child,
        )?;
        if l == top && b.levels[l as usize].left.cuts.len() == 1 {
            let promote = bl_promotes(kind);
            if n >= (if promote { 3 } else { 2 }) {
                bk_halve(&mut b.levels[l as usize].left, kind)?;
            } else if promote || b.root.raw != 1 {
                // Only page 1 lacks room for one ordinary cell; it takes a
                // zero-cell table top over that single child.
                return Err(Error::ResourceLimit);
            }
        }
        b.bk_parts = b.levels[l as usize].left.cuts.len() as u64;
        b.bk_part = 0;
        bk_ensure_level(b, l + 1);
    }
    if b.bk_part < b.bk_parts {
        b.bk_wait = BkWait::Address;
        return Ok(Some(Demand::Allocate((l + 1) as u32)));
    }
    nb_clear(&mut b.levels[l as usize].left);
    b.levels[l as usize].used = 0;
    b.bk_level = l + 1;
    b.bk_parts = 0;
    Ok(None)
}

/// Encode the job page (streaming) or the next finishing part at id, and move
/// its divider (or, for a level's last part, the right child) up.
pub fn bk_place(b: &mut Builder, id: PageId) -> Result<Demand, Error> {
    if id.raw < 2 || id == b.root {
        return Err(Error::Corrupt);
    }
    let u = b.geometry.usable;
    let l = b.bk_level;
    let kind = bk_kind(b, l);
    if matches!(b.bk_phase, BkPhase::Flush) {
        encode_node(
            &b.bk_job,
            0,
            kind,
            u as u32,
            NodeSite::Child,
            &mut b.pending,
        )?;
        bk_push_divider(b, l, id)?;
        nb_clear(&mut b.bk_job);
    } else {
        let t = b.bk_part;
        encode_node(
            &b.levels[l as usize].left,
            t as u32,
            kind,
            u as u32,
            NodeSite::Child,
            &mut b.pending,
        )?;
        if t + 1 < b.bk_parts {
            {
                let end = b.levels[l as usize].left.cuts[t as usize] as u64;
                bk_save_divider(b, l, end)
            }?;
            bk_push_divider(b, l, id)?;
        } else {
            bk_ensure_level(b, l + 1);
            b.levels[(l + 1) as usize].left.right = Some(id);
        }
    }
    if b.pending.bytes.len() as u64 != u {
        return Err(Error::Corrupt);
    }
    b.bk_wait = BkWait::Written;
    Ok(Demand::Emit(id))
}

/// Encode the fixed root from the top level into the usable image.
pub fn bk_root(b: &mut Builder) -> Result<Demand, Error> {
    let u = b.geometry.usable;
    let top = b.levels.len() as u64 - 1;
    let kind = bk_kind(b, top);
    let n = b.levels[top as usize].left.cells.len() as u64;
    b.levels[top as usize].left.cuts.clear();
    b.levels[top as usize].left.cuts.push(n as u32);
    {
        let site = NodeSite::Root(b.root);
        encode_node(
            &b.levels[top as usize].left,
            0,
            kind,
            u as u32,
            site,
            &mut b.pending,
        )
    }?;
    let low = page_header_off(b.root.raw);
    if low > u || b.pending.bytes.len() as u64 != u - low {
        return Err(Error::Corrupt);
    }
    b.bk_body.clear();
    b.bk_body.extend_from_slice(&b.pending.bytes);
    b.pending.bytes.clear();
    b.pending.bytes.resize(u as usize, 0);
    copy_bytes(&mut b.pending.bytes, low, &b.bk_body, 0, u - low);
    b.bk_wait = BkWait::Written;
    Ok(Demand::Emit(b.root))
}

/// The next overflow page of the cell in flight: its address, its successor's
/// address when one follows, then the page itself.
pub fn bk_chain(b: &mut Builder) -> Result<Demand, Error> {
    let u = b.geometry.usable;
    if b.bk_cur.is_none() || (b.bk_done + 1 < b.bk_need && b.bk_next.is_none()) {
        b.bk_wait = BkWait::Address;
        return Ok(Demand::Allocate(0));
    }
    let Some(cur) = b.bk_cur else {
        return Err(Error::Corrupt);
    };
    let cap = u - 4;
    let from = b.bk_local + b.bk_done * cap;
    let total = b.bk_payload.len() as u64;
    if from >= total {
        return Err(Error::Corrupt);
    }
    let take = cap.min(total - from);
    let link: u32 = match b.bk_next {
        Some(n) => n.raw,
        None => 0,
    };
    b.pending.bytes.clear();
    b.pending.bytes.resize(u as usize, 0);
    store_u32_be(&mut b.pending.bytes, 0, link);
    copy_bytes(&mut b.pending.bytes, 4, &b.bk_payload, from, take);
    b.bk_wait = BkWait::Written;
    Ok(Demand::Emit(cur))
}

pub fn bk_step(b: &mut Builder) -> Result<Demand, Error> {
    loop {
        match b.bk_phase {
            BkPhase::Input => return Ok(Demand::More),
            BkPhase::Done => return Ok(Demand::Done),
            BkPhase::Chain => return bk_chain(b),
            BkPhase::Root => return bk_root(b),
            BkPhase::Flush => match bk_overfull(b)? {
                Some(l) => return bk_greedy(b, l),
                None => {
                    b.bk_phase = BkPhase::Input;
                }
            },
            BkPhase::Finish => {
                if let Some(d) = bk_finish(b)? {
                    return Ok(d);
                }
            }
        }
    }
}

/// Advance the builder protocol. More accepts the next Cell (rowid, payload;
/// the rowid is ignored for index trees) or Finish. Allocate(height) asks for
/// one page (0 overflow, 1 leaf, then higher), answered by Address. Emit(id)
/// lends pending_page until Written. Done is terminal; the fixed root is last.
pub fn feed(b: &mut Builder, input: Feed<'_>) -> Result<Demand, Error> {
    match input {
        Feed::Cell(rowid, payload) => {
            if !matches!(b.bk_phase, BkPhase::Input) || !matches!(b.bk_wait, BkWait::Idle) {
                return Err(Error::Corrupt);
            }
            if payload.is_empty() {
                return Err(Error::Corrupt);
            }
            if matches!(b.kind, NodeKind::TableLeaf) {
                if let Some(prev) = &b.previous {
                    let SavedKey::Rowid(r) = prev else {
                        return Err(Error::Corrupt);
                    };
                    if rowid <= *r {
                        return Err(Error::Corrupt);
                    }
                }
                b.previous = Some(SavedKey::Rowid(rowid));
            }
            let u = b.geometry.usable;
            let pk = if matches!(b.kind, NodeKind::TableLeaf) {
                PayloadKind::Table
            } else {
                PayloadKind::Index
            };
            b.bk_rowid = rowid;
            b.bk_local = local_payload_size(pk, payload.len() as u64, u);
            b.bk_need = if b.bk_local < payload.len() as u64 {
                (payload.len() as u64 - b.bk_local + u - 5) / (u - 4)
            } else {
                0
            };
            b.bk_done = 0;
            b.bk_cur = None;
            b.bk_next = None;
            b.bk_first = None;
            if b.bk_need == 0 {
                {
                    let kind = b.kind;
                    bk_push_leaf(
                        &mut b.levels[0],
                        kind,
                        rowid,
                        payload,
                        None,
                        u,
                        &mut b.bk_body,
                    )
                }?;
                // Only the leaf changed since the previous More.
                if b.levels[0].used <= 2 * node_capacity(b.kind, u, NodeSite::Child)? {
                    return Ok(Demand::More);
                }
                b.bk_phase = BkPhase::Flush;
            } else {
                b.bk_payload.clear();
                b.bk_payload.extend_from_slice(payload);
                b.bk_phase = BkPhase::Chain;
            }
            bk_step(b)
        }
        Feed::Finish => {
            if !matches!(b.bk_phase, BkPhase::Input) || !matches!(b.bk_wait, BkWait::Idle) {
                return Err(Error::Corrupt);
            }
            b.bk_phase = BkPhase::Finish;
            b.bk_level = 0;
            b.bk_parts = 0;
            bk_step(b)
        }
        Feed::Address(id) => {
            if !matches!(b.bk_wait, BkWait::Address) {
                return Err(Error::Corrupt);
            }
            b.bk_wait = BkWait::Idle;
            if matches!(b.bk_phase, BkPhase::Chain) {
                if id.raw < 2 || id == b.root {
                    return Err(Error::Corrupt);
                }
                if b.bk_cur.is_none() {
                    b.bk_cur = Some(id);
                    b.bk_first = Some(id);
                } else {
                    b.bk_next = Some(id);
                }
                return bk_step(b);
            }
            if matches!(b.bk_phase, BkPhase::Flush) || matches!(b.bk_phase, BkPhase::Finish) {
                return bk_place(b, id);
            }
            Err(Error::Corrupt)
        }
        Feed::Written => {
            if !matches!(b.bk_wait, BkWait::Written) {
                return Err(Error::Corrupt);
            }
            b.bk_wait = BkWait::Idle;
            match b.bk_phase {
                BkPhase::Chain => {
                    b.bk_done += 1;
                    b.bk_cur = b.bk_next;
                    b.bk_next = None;
                    if b.bk_done == b.bk_need {
                        if b.bk_cur.is_some() {
                            return Err(Error::Corrupt);
                        }
                        {
                            let kind = b.kind;
                            let rowid = b.bk_rowid;
                            let first = b.bk_first;
                            let u = b.geometry.usable;
                            bk_push_leaf(
                                &mut b.levels[0],
                                kind,
                                rowid,
                                &b.bk_payload,
                                first,
                                u,
                                &mut b.bk_body,
                            )
                        }?;
                        b.bk_payload.clear();
                        b.bk_phase = BkPhase::Flush;
                    }
                }
                BkPhase::Finish => {
                    b.bk_part += 1;
                }
                BkPhase::Root => {
                    b.bk_phase = BkPhase::Done;
                    b.pending.bytes.clear();
                    return Ok(Demand::Done);
                }
                BkPhase::Flush => {}
                _ => return Err(Error::Corrupt),
            }
            bk_step(b)
        }
    }
}

/// The usable image [0, U) of the page being emitted. For page 1 bytes
/// [0, 100) are not part of the node: a sink keeps its own header there.
pub fn pending_page(b: &Builder) -> &[u8] {
    &b.pending.bytes
}

// ---- database sinks --------------------------------------------------------
/// Write one emitted image [low, U) into a page through the write barrier.
pub fn bk_write(p: &mut Pager, id: PageId, cause: WriteCause, view: &[u8]) -> Result<(), Error> {
    let u = p.pool.geometry.usable;
    let low = page_header_off(id.raw);
    if view.len() as u64 != u || low > u {
        return Err(Error::Corrupt);
    }
    let permit = permit_page(p, id, cause)?;
    let w = writable(p, permit)?;
    patch_page(
        p,
        w,
        Patch::Replace(low as u32, &view[low as usize..u as usize]),
    )
}

pub fn bk_payload_kind(spec: &TreeSpec) -> PayloadKind {
    if node_table_tree(spec.kind) {
        PayloadKind::Table
    } else {
        PayloadKind::Index
    }
}

/// Grant one builder page. allocate_page initializes it through the write
/// barrier; the builder now owns the address, so the right is consumed at once
/// (a failed build poisons the pager and nothing is published).
pub fn bk_grant(p: &mut Pager, spec: &TreeSpec, height: u32) -> Result<PageId, Error> {
    let use_as = if height == 0 {
        PageUse::Overflow(spec.id)
    } else {
        PageUse::Node(spec.id)
    };
    let grant = allocate_page(p, use_as)?;
    let id = detached_page(&grant);
    attach_page(p, grant, spec.root, 0)?;
    Ok(id)
}

/// Does any of the first n key terms of record key hold NULL?
pub fn bk_null_prefix(spec: &TreeSpec, key: &[u8], n: u32, rec: &mut Rec) -> Result<bool, Error> {
    rec_fill(key, spec.slots.len() as u64, rec)?;
    for t in 0..n as u64 {
        if matches!(
            rec_val(key, rec, spec.order[t as usize].field as u64)?,
            Val::Null
        ) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// One read-only pass over the sealed stream, rewound afterwards: every item
/// is an Add for spec in strictly ascending order (else Corrupt); a WITHOUT
/// ROWID primary term is never NULL, and a unique prefix repeats only when it
/// holds a NULL, which never conflicts (else Constraint).
pub fn bk_sorted_check(
    p: &mut Pager,
    spec: &TreeSpec,
    rows: &mut Sorter,
    unique: u32,
    tmp: &mut TreeWork,
) -> Result<(), Error> {
    let start = rows.position;
    let terms = spec.order.len() as u64 as u32;
    let clustered = matches!(spec.kind, TreeKind::Clustered(_));
    let mut key = Bytes::new();
    let mut prev = Bytes::new();
    let mut have = false;
    while let Some(it) = sort_next(&mut p.work, rows, &mut key)? {
        if it.tree != spec.id || !matches!(it.kind, ChangeKind::Add) {
            return Err(Error::Corrupt);
        }
        if clustered && bk_null_prefix(spec, &key, terms, &mut tmp.decode.right)? {
            fail_constraint(p, EXT_CONSTRAINT_NOTNULL)?;
        }
        if have {
            let ord = compare_split(
                spec,
                &prev,
                &key,
                terms,
                &mut tmp.decode.left,
                &mut tmp.decode.right,
            )?;
            if matches!(ord, Ordering::Greater) {
                return Err(Error::Corrupt);
            }
            if unique != 0 && !bk_null_prefix(spec, &key, unique, &mut tmp.decode.right)? {
                let head = compare_split(
                    spec,
                    &prev,
                    &key,
                    unique,
                    &mut tmp.decode.left,
                    &mut tmp.decode.right,
                )?;
                if matches!(head, Ordering::Equal) {
                    fail_constraint(
                        p,
                        if clustered {
                            EXT_CONSTRAINT_PRIMARYKEY
                        } else {
                            EXT_CONSTRAINT_UNIQUE
                        },
                    )?;
                }
            }
            if matches!(ord, Ordering::Equal) {
                return Err(Error::Corrupt);
            }
        }
        prev.clear();
        prev.extend_from_slice(&key);
        have = true;
    }
    rows.position = start;
    Ok(())
}

/// Build the sealed sorter's items for spec.id into spec's empty index-format
/// root, in order, through allocate_page and the write barrier. A declared
/// unique prefix (spec.unique) that repeats without a NULL, or a NULL WITHOUT
/// ROWID primary term, is Constraint; disorder is Corrupt. Both are found
/// before any page is written, leaving the pager editable.
pub fn build_sorted(
    p: &mut Pager,
    spec: &TreeSpec,
    rows: &mut Sorter,
    tmp: &mut TreeWork,
) -> Result<(), Error> {
    require_edit(p)?;
    if node_table_tree(spec.kind) {
        return Err(Error::Unsupported);
    }
    let terms = spec.order.len() as u64 as u32;
    if terms == 0 {
        return Err(Error::Unsupported);
    }
    let unique: u32 = match spec.unique {
        UniquePrefix::Terms(n) => {
            if n == 0 || n > terms {
                return Err(Error::Corrupt);
            }
            n
        }
        UniquePrefix::None => 0,
    };
    let empty = tr_node(p, spec, VisibilityAt::Current, spec.root)?;
    if empty.count != 0 || !matches!(empty.kind, NodeKind::IndexLeaf) {
        return Err(Error::Corrupt);
    }
    // Every SQL error is found before the first page moves, so it leaves the
    // transaction live for ROLLBACK TO; only a later failure is close-only.
    bk_sorted_check(p, spec, rows, unique, tmp)?;
    let result: Result<_, Error> = (|| {
        let mut b = builder(spec.root, PayloadKind::Index, p.pool.geometry);
        let mut key = Bytes::new();
        let mut input: Feed<'_> = Feed::Finish;
        if sort_next(&mut p.work, rows, &mut key)?.is_some() {
            input = Feed::Cell(0, &key);
        }
        loop {
            match feed(&mut b, input)? {
                Demand::More => {
                    input = Feed::Finish;
                    if sort_next(&mut p.work, rows, &mut key)?.is_some() {
                        input = Feed::Cell(0, &key);
                    }
                }
                Demand::Allocate(h) => {
                    input = Feed::Address(bk_grant(p, spec, h)?);
                }
                Demand::Emit(id) => {
                    overwrite_usable(p, id, pending_page(&b))?;
                    input = Feed::Written;
                }
                Demand::Done => return Ok(()),
            }
        }
    })();
    if result.is_err() {
        p.phase = Phase::Poisoned;
    }
    result
}

/// Logical-plus-radix-scratch byte cap (16 MiB) for in-memory index builds
/// (`IntKeys` and `IndexKeys`). Includes the transient 8 B/row scratch buffer
/// allocated by `std.slice.sort_u64` on large unordered inputs, and excludes
/// geometric `Vec`/`Bytes` growth slack.
pub const BK_INT_KEY_MEM: u64 = 16 << PACK_IDX_BITS;

/// Per-row budget for narrow-span `IntKeys`: 8B key + 8B rowid + 8B `sort_u64` scratch.
pub const INT_KEY_NARROW_ROW_BYTES: u64 = 24;

/// Per-row budget for wide-span `IntKeys`: 8B key + 8B rowid + 8B bucket + 8B `sort_u64` scratch.
pub const INT_KEY_WIDE_ROW_BYTES: u64 = 32;

/// Per-row budget for NULL entries in `IntKeys`: 8B rowid.
pub const INT_KEY_NULL_ROW_BYTES: u64 = 8;

/// Per-row metadata budget for `IndexKeys`: 8B span + 24B `IntSortSlot` + 8B packed
/// radix slot + 8B transient `sort_u64` scratch (sub-slice MSD passes run sequentially
/// after `pack_radix_slots` releases its scratch buffer).
pub const INDEX_KEY_ROW_BYTES: u64 = 48;

/// Fixed slot capacity of the stack scratch arrays in `append_local_index_key`.
pub const MAX_INDEX_KEY_SLOTS: u64 = 32;

#[derive(Debug)]
pub enum IntKeyOrder {
    Packed(u64),
    Wide(Vec<u64>),
}

/// The entries of a (key, rowid) index whose keys are integers or NULL, in
/// index order: NULL rows' rowids, and the others' rowids sorted by
/// direction-encoded key and then row index (packed in place when the span
/// fits in `64 - PACK_IDX_BITS` bits, otherwise ordered by `Wide`).
#[derive(Debug)]
pub struct IntKeys {
    pub nulls: Vec<i64>,
    pub rowids: Vec<i64>,
    pub keys: Vec<u64>,
    pub order: IntKeyOrder,
    pub desc: bool,
}

/// Outcome of scanning for `IntKeys`, distinguishing an index that can still
/// use the general in-memory key builder from one that must spill to `Sorter`.
#[derive(Debug)]
pub enum IntKeyScan {
    Ready(IntKeys),
    TryGeneral,
    Spill,
}

pub fn table_has_unsupported_short_default(t: &Table) -> bool {
    for col in t.cols.iter() {
        if dflt_short_unsupported(&col.dflt) {
            return true;
        }
    }
    false
}

/// Scan a plain single-column BINARY integer/NULL index into memory within
/// `mem_cap` logical-plus-scratch bytes, handling both narrow-span and
/// wide-span integer ranges in a single table walk.
pub fn scan_int_keys(
    p: &mut Pager,
    cat: &Catalog,
    ti: u64,
    tree: TreeId,
    mem_cap: u64,
) -> Result<IntKeyScan, Error> {
    let t = &cat.schema.tables[ti as usize];
    let primary = &cat.trees[cat.tables[ti as usize].primary.raw as usize];
    let spec = &cat.trees[tree.raw as usize];
    if !matches!(primary.kind, TreeKind::Rowids(_))
        || !matches!(spec.kind, TreeKind::Secondary(_))
        || spec.partial.is_some()
        || !t.generated.is_empty()
    {
        return Ok(IntKeyScan::Spill);
    }
    if table_has_unsupported_short_default(t) {
        return Ok(IntKeyScan::Spill);
    }
    if spec.slots.len() != 2
        || spec.order.len() != 2
        || !matches!(spec.slots[1], Field::Rowid)
        || !matches!(spec.order[0].coll, Collation::Binary)
    {
        return Ok(IntKeyScan::TryGeneral);
    }
    if spec.order[0].field != 0
        || spec.order[1].field != 1
        || !matches!(spec.order[1].direction, Direction::Asc)
    {
        return Ok(IntKeyScan::Spill);
    }
    if !matches!(spec.unique, UniquePrefix::None | UniquePrefix::Terms(1)) {
        return Ok(IntKeyScan::Spill);
    }
    let Field::Column(c) = spec.slots[0] else {
        return Ok(IntKeyScan::Spill);
    };
    let Some((col, _)) = local_col(writable_ref(t), c.raw) else {
        return Ok(IntKeyScan::Spill);
    };
    let desc = matches!(spec.order[0].direction, Direction::Desc);
    let mut nulls: Vec<i64> = Vec::new();
    let mut rowids: Vec<i64> = Vec::new();
    let mut keys: Vec<u64> = Vec::new();
    let mut used = 0u64;
    let mut lo = u64::MAX;
    let mut hi = 0u64;
    let mut f = LocalFields::empty();
    let mut cur = TableCursor::open(p, primary.root.raw, false);
    while let Some(leaf) = next_leaf(&mut cur, p)? {
        let page = leaf.view(p)?;
        for i in 0..leaf.layout.count {
            let ScanCell::Row(rowid, payload) = cur.local_cell(page, leaf.layout, i)? else {
                return Ok(IntKeyScan::Spill);
            };
            if col.need() > 0 {
                f.read(payload, col.need())?;
            }
            match f.num(payload, rowid, col) {
                LocalNum::Int(v) => {
                    if keys.len() as u64 >= (1 << PACK_IDX_BITS)
                        || INT_KEY_NARROW_ROW_BYTES > mem_cap - used
                    {
                        return Ok(IntKeyScan::Spill);
                    }
                    used += INT_KEY_NARROW_ROW_BYTES;
                    let u = encode_int_sort_key(v, desc);
                    lo = lo.min(u);
                    hi = hi.max(u);
                    keys.push(u);
                    rowids.push(rowid);
                }
                LocalNum::Null => {
                    if INT_KEY_NULL_ROW_BYTES > mem_cap - used {
                        return Ok(IntKeyScan::Spill);
                    }
                    used += INT_KEY_NULL_ROW_BYTES;
                    nulls.push(rowid);
                }
                LocalNum::Other => return Ok(IntKeyScan::TryGeneral),
            }
        }
    }
    let n = keys.len() as u64;
    if lo <= hi && hi - lo >= 1 << (64 - PACK_IDX_BITS) {
        let extra = INT_KEY_WIDE_ROW_BYTES - INT_KEY_NARROW_ROW_BYTES;
        if n > (mem_cap - used) / extra {
            return Ok(IntKeyScan::Spill);
        }
        let mut buckets = Vec::with_capacity(n as usize);
        for i in 0..n {
            buckets.push(((keys[i as usize] >> PACK_IDX_BITS) << PACK_IDX_BITS) | i);
        }
        buckets.sort_unstable();
        let key_view = &keys;
        let mut rlo = 0u64;
        while rlo < n {
            let rhi = next_packed_run(&buckets, rlo, n);
            if rhi - rlo > 1 {
                let run = &mut buckets[rlo as usize..rhi as usize];
                run.sort_unstable_by(|&a, &b| {
                    let ai = a & PACK_IDX_MASK;
                    let bi = b & PACK_IDX_MASK;
                    let ka = key_view[ai as usize];
                    let kb = key_view[bi as usize];
                    if ka != kb { ka.cmp(&kb) } else { ai.cmp(&bi) }
                });
            }
            rlo = rhi;
        }
        return Ok(IntKeyScan::Ready(IntKeys {
            nulls,
            rowids,
            keys,
            order: IntKeyOrder::Wide(buckets),
            desc,
        }));
    }
    for i in 0..n {
        keys[i as usize] = ((keys[i as usize] - lo) << PACK_IDX_BITS) | i;
    }
    keys.sort_unstable();
    Ok(IntKeyScan::Ready(IntKeys {
        nulls,
        rowids,
        keys,
        order: IntKeyOrder::Packed(lo),
        desc,
    }))
}

impl IntKeys {
    #[inline]
    pub fn entry(&self, pos: u64) -> (u64, i64) {
        match &self.order {
            IntKeyOrder::Packed(lo) => {
                let x = self.keys[pos as usize];
                (
                    (x >> PACK_IDX_BITS) + *lo,
                    self.rowids[(x & PACK_IDX_MASK) as usize],
                )
            }
            IntKeyOrder::Wide(ord) => {
                let idx = ord[pos as usize] & PACK_IDX_MASK;
                (self.keys[idx as usize], self.rowids[idx as usize])
            }
        }
    }
}

impl IntKeys {
    /// Encode entry `at` in index order into rec: NULLs first ascending, last
    /// descending, equal keys in rowid order. False past the last entry.
    pub fn record(&self, at: u64, rec: &mut Bytes) -> bool {
        let lead = if self.desc {
            0
        } else {
            self.nulls.len() as u64
        };
        if at >= lead && at - lead < self.keys.len() as u64 {
            let (enc, rowid) = self.entry(at - lead);
            let key = encode_int_sort_key(enc as i64, self.desc) as i64;
            put_index_int_record(Some(key), rowid, rec);
            return true;
        }
        let j = if self.desc {
            at - self.keys.len() as u64
        } else {
            at
        };
        if j >= self.nulls.len() as u64 {
            return false;
        }
        put_index_int_record(None, self.nulls[j as usize], rec);
        true
    }
}

/// build_sorted for keys already sorted in memory: a repeated non-NULL key
/// under a unique prefix is Constraint before any page is written.
pub fn build_sorted_int_keys(p: &mut Pager, spec: &TreeSpec, k: &IntKeys) -> Result<(), Error> {
    require_edit(p)?;
    let empty = tr_node(p, spec, VisibilityAt::Current, spec.root)?;
    if empty.count != 0 || !matches!(empty.kind, NodeKind::IndexLeaf) {
        return Err(Error::Corrupt);
    }
    if matches!(spec.unique, UniquePrefix::Terms(1)) {
        let code = if matches!(spec.kind, TreeKind::Clustered(_)) {
            EXT_CONSTRAINT_PRIMARYKEY
        } else {
            EXT_CONSTRAINT_UNIQUE
        };
        for i in 1..k.keys.len() as u64 {
            if k.entry(i).0 == k.entry(i - 1).0 {
                fail_constraint(p, code)?;
            }
        }
    }
    let result: Result<_, Error> = (|| {
        let mut b = builder(spec.root, PayloadKind::Index, p.pool.geometry);
        let mut rec = Bytes::new();
        let mut at: u64 = 0;
        let mut input: Feed<'_> = Feed::Finish;
        if k.record(at, &mut rec) {
            input = Feed::Cell(0, &rec);
        }
        loop {
            match feed(&mut b, input)? {
                Demand::More => {
                    at += 1;
                    input = Feed::Finish;
                    if k.record(at, &mut rec) {
                        input = Feed::Cell(0, &rec);
                    }
                }
                Demand::Allocate(h) => {
                    input = Feed::Address(bk_grant(p, spec, h)?);
                }
                Demand::Emit(id) => {
                    overwrite_usable(p, id, pending_page(&b))?;
                    input = Feed::Written;
                }
                Demand::Done => return Ok(()),
            }
        }
    })();
    if result.is_err() {
        p.phase = Phase::Poisoned;
    }
    result
}

#[derive(Clone, Copy, Debug)]
pub struct IndexKeySpan {
    pub off: u32,
    pub len: u32,
}

/// Canonical encoded index records stored in one flat arena, ordered by
/// `order[i].idx` after `sort_radix_entries`.
#[derive(Debug)]
pub struct IndexKeys {
    pub arena: Bytes,
    pub spans: Vec<IndexKeySpan>,
    pub order: Vec<IntSortSlot>,
}

impl IndexKeys {
    #[inline]
    pub fn record(&self, at: u64) -> &[u8] {
        let sp = self.spans[self.order[at as usize].idx as u64 as usize];
        let off = sp.off as u64;
        &self.arena[off as usize..(off + sp.len as u64) as usize]
    }
}

#[derive(Clone, Copy, Debug)]
pub struct IndexKeyOrder<'a> {
    pub arena: &'a [u8],
    pub spans: &'a [IndexKeySpan],
    pub trees: &'a [TreeSpec],
    pub tree_idx: u64,
    pub key_terms: u32,
}

impl<'a> IndexKeyOrder<'a> {
    #[inline]
    pub fn rec(self, idx: u64) -> &'a [u8] {
        let sp = self.spans[idx as usize];
        let off = sp.off as u64;
        &self.arena[off as usize..(off + sp.len as u64) as usize]
    }
}

impl RadixSortOrder for IndexKeyOrder<'_> {
    #[inline]
    fn chunk40_0(&self, idx: u64, coll: Collation, depth: u64) -> (u64, u64) {
        let rec = self.rec(idx);
        let (hlen, first) = if rec[0] < 0x80 {
            (rec[0] as u64, 1u64)
        } else {
            page_varint(rec, 0)
        };
        let (st, _) = if rec[first as usize] < 0x80 {
            (rec[first as usize] as u64, first + 1)
        } else {
            page_varint(rec, first)
        };
        let w = (st - 12) >> 1;
        bytes_chunk40(&rec[hlen as usize..(hlen + w) as usize], coll, depth)
    }
    #[inline]
    fn cmp_term0_body(&self, ai: u64, bi: u64, _pa: u64, _pb: u64) -> Ordering {
        let mut l = rec_new();
        let mut r = rec_new();
        compare_split(
            &self.trees[self.tree_idx as usize],
            self.rec(ai),
            self.rec(bi),
            1,
            &mut l,
            &mut r,
        )
        .ok()
        .unwrap_or(Ordering::Equal)
    }
    #[inline]
    fn cmp_tail(&self, a: IntSortSlot, b: IntSortSlot) -> Ordering {
        let mut l = rec_new();
        let mut r = rec_new();
        let ord = compare_split(
            &self.trees[self.tree_idx as usize],
            self.rec(a.idx as u64),
            self.rec(b.idx as u64),
            self.key_terms,
            &mut l,
            &mut r,
        )
        .ok()
        .unwrap_or(Ordering::Equal);
        if !matches!(ord, Ordering::Equal) {
            return ord;
        }
        a.idx.cmp(&b.idx)
    }
    #[inline]
    fn cmp_tie(&self, a: IntSortSlot, b: IntSortSlot) -> Ordering {
        a.idx.cmp(&b.idx)
    }
}

/// Coarse monotonic sort slot for the first canonical key field of an index record.
#[inline]
pub fn leading_index_slot(
    code: u64,
    word: u64,
    payload: &[u8],
    term0: SortTerm,
    row_idx: u64,
) -> IntSortSlot {
    let desc = matches!(term0.direction, Direction::Desc);
    let (tag, prefix) = if code == 0 {
        (KEY_NULL, 0u64)
    } else if code == 7 {
        (KEY_REAL, encode_f64_order(f64::from_bits(word)))
    } else if code <= 9 {
        (KEY_INT, encode_f64_order(word as i64 as f64))
    } else {
        let w = (code - 12) >> 1;
        let bytes = &payload[word as usize..(word + w) as usize];
        if (code & 1) == 1 {
            (KEY_TEXT, text_prefix_be(bytes, term0.coll).0)
        } else {
            (KEY_BLOB, bytes_prefix_be(bytes, w))
        }
    };
    let rank = class_rank_of(tag, NullPlacement::Native, desc);
    let sort_key = if desc && tag != KEY_NULL {
        prefix ^ u64::MAX
    } else {
        prefix
    };
    IntSortSlot {
        sort_key,
        ord: row_idx,
        idx: row_idx as u32,
        null_rank: rank,
    }
}

/// Append one canonical index record directly from borrowed local fields into
/// `arena` and return its leading sort slot, or `.None` when `mem_cap` is hit.
/// `words[s]` holds the decoded `i64` bits for INT, raw BE `f64` bits for REAL,
/// or the payload byte offset for TEXT/BLOB; stored `NaN` normalizes to NULL.
#[inline]
pub fn append_local_index_key(
    cols: &[LocalCol],
    f: LocalFields,
    payload: &[u8],
    rowid: i64,
    term0: SortTerm,
    row_idx: u64,
    mem_cap: u64,
    used: &mut u64,
    arena: &mut Bytes,
    spans: &mut Vec<IndexKeySpan>,
) -> Option<IntSortSlot> {
    let nkeys = cols.len() as u64;
    let nslots = nkeys + 1;
    if nslots > MAX_INDEX_KEY_SLOTS {
        return None;
    }
    let mut codes = [0u64; 32];
    let mut words = [0u64; 32];
    let mut serials = 0u64;
    let mut body = 0u64;
    for s in 0..nkeys {
        match cols[s as usize] {
            LocalCol::Rowid => {
                let c = serial_int(rowid);
                codes[s as usize] = c;
                words[s as usize] = rowid as u64;
                serials += 1;
                body += tr_int_width(c);
            }
            LocalCol::Field(fi) => {
                if fi >= f.count || f.types[fi as usize] == 0 {
                    codes[s as usize] = 0;
                    serials += 1;
                } else {
                    let st = f.types[fi as usize];
                    let off = f.offs[fi as usize];
                    if serial_is_int(st) {
                        let iv = local_page_int(payload, off, st as u8);
                        let c = serial_int(iv);
                        codes[s as usize] = c;
                        words[s as usize] = iv as u64;
                        serials += 1;
                        body += tr_int_width(c);
                    } else if st == 7 {
                        let bits = load_u64_be(payload, off);
                        if f64::from_bits(bits).is_nan() {
                            codes[s as usize] = 0;
                            serials += 1;
                        } else {
                            codes[s as usize] = 7;
                            words[s as usize] = bits;
                            serials += 1;
                            body += 8;
                        }
                    } else {
                        let w = (st - 12) >> 1;
                        codes[s as usize] = st;
                        words[s as usize] = off;
                        serials += varint_len(st);
                        body += w;
                    }
                }
            }
        }
    }
    let rc = serial_int(rowid);
    codes[nkeys as usize] = rc;
    words[nkeys as usize] = rowid as u64;
    serials += 1;
    body += tr_int_width(rc);
    let h = serial_header_len(serials);
    let rec_len = h + body;
    if rec_len > mem_cap || INDEX_KEY_ROW_BYTES > mem_cap - rec_len {
        return None;
    }
    let need = rec_len + INDEX_KEY_ROW_BYTES;
    if *used > mem_cap - need || row_idx >= (1 << PACK_IDX_BITS) {
        return None;
    }
    let start = arena.len() as u64;
    if start > 0xffff_ffff || rec_len > 0xffff_ffff - start {
        return None;
    }
    *used += need;
    arena.reserve(rec_len as usize);
    put_varint(arena, h);
    for s in 0..nslots {
        put_varint(arena, codes[s as usize]);
    }
    for s in 0..nslots {
        let c = codes[s as usize];
        if c == 0 {
        } else if c == 7 {
            arena.extend_from_slice(&words[s as usize].to_be_bytes());
        } else if c <= 9 {
            tr_put_int(arena, words[s as usize] as i64, tr_int_width(c));
        } else {
            let off = words[s as usize];
            let w = (c - 12) >> 1;
            arena.extend_from_slice(&payload[off as usize..(off + w) as usize]);
        }
    }
    spans.push(IndexKeySpan {
        off: start as u32,
        len: rec_len as u32,
    });
    Some(leading_index_slot(
        codes[0], words[0], payload, term0, row_idx,
    ))
}

/// Collect and sort all canonical records of a secondary index on a rowid table
/// inside `mem_cap` bytes without copying unindexed columns. Returns `.None`
/// (having written nothing) when the index or any row must use the general path.
pub fn collect_index_keys(
    p: &mut Pager,
    cat: &Catalog,
    ti: u64,
    tree: TreeId,
    mem_cap: u64,
) -> Result<Option<IndexKeys>, Error> {
    let t = &cat.schema.tables[ti as usize];
    let primary = &cat.trees[cat.tables[ti as usize].primary.raw as usize];
    let spec = &cat.trees[tree.raw as usize];
    if !matches!(primary.kind, TreeKind::Rowids(_)) || !matches!(spec.kind, TreeKind::Secondary(_))
    {
        return Ok(None);
    }
    if spec.partial.is_some() || !t.generated.is_empty() || table_has_unsupported_short_default(t) {
        return Ok(None);
    }
    let nslots = spec.slots.len() as u64;
    if nslots < 2
        || nslots > LOCAL_FIELDS
        || nslots > MAX_INDEX_KEY_SLOTS
        || spec.order.len() as u64 != nslots
    {
        return Ok(None);
    }
    let nkeys = nslots - 1;
    if !matches!(spec.slots[nkeys as usize], Field::Rowid)
        || !matches!(spec.order[nkeys as usize].direction, Direction::Asc)
    {
        return Ok(None);
    }
    if let UniquePrefix::Terms(u) = spec.unique
        && (u == 0 || u as u64 > nslots)
    {
        return Ok(None);
    }
    for i in 0..nslots {
        if spec.order[i as usize].field as u64 != i
            || matches!(spec.order[i as usize].coll, Collation::Unknown)
        {
            return Ok(None);
        }
    }
    let tref = writable_ref(t);
    let mut cols = Vec::with_capacity(nkeys as usize);
    let mut max_need = 0u64;
    for i in 0..nkeys {
        let Field::Column(c) = spec.slots[i as usize] else {
            return Ok(None);
        };
        let Some((col, _)) = local_col(tref, c.raw) else {
            return Ok(None);
        };
        max_need = max_need.max(col.need());
        cols.push(col);
    }
    let term0 = spec.order[0];
    let mut arena = Bytes::new();
    let mut spans: Vec<IndexKeySpan> = Vec::new();
    let mut order: Vec<IntSortSlot> = Vec::new();
    let mut used = 0u64;
    let mut f = LocalFields::empty();
    let mut cur = TableCursor::open(p, primary.root.raw, false);
    while let Some(leaf) = next_leaf(&mut cur, p)? {
        let page = leaf.view(p)?;
        for i in 0..leaf.layout.count {
            let ScanCell::Row(rowid, payload) = cur.local_cell(page, leaf.layout, i)? else {
                return Ok(None);
            };
            if max_need > 0 {
                f.read(payload, max_need)?;
            }
            let row_idx = spans.len() as u64;
            let Some(slot) = append_local_index_key(
                &cols, f, payload, rowid, term0, row_idx, mem_cap, &mut used, &mut arena,
                &mut spans,
            ) else {
                return Ok(None);
            };
            order.push(slot);
        }
    }
    if order.len() >= 2 {
        let ctx = IndexKeyOrder {
            arena: &arena,
            spans: &spans,
            trees: &cat.trees,
            tree_idx: tree.raw as u64,
            key_terms: nkeys as u32,
        };
        let opts = RadixSortOptions {
            desc0: matches!(term0.direction, Direction::Desc),
            coll0: term0.coll,
            single: nkeys == 1,
            ords_nd: true,
        };
        let _ = sort_radix_entries(&ctx, opts, &mut order);
    }
    Ok(Some(IndexKeys {
        arena,
        spans,
        order,
    }))
}

/// Build an empty secondary index root from sorted in-memory `IndexKeys`.
/// Validates any `UNIQUE` prefix (allowing repeated prefixes containing NULL)
/// before touching any page so a conflict leaves the transaction editable.
pub fn build_sorted_index_keys(p: &mut Pager, spec: &TreeSpec, k: &IndexKeys) -> Result<(), Error> {
    require_edit(p)?;
    let empty = tr_node(p, spec, VisibilityAt::Current, spec.root)?;
    if empty.count != 0 || !matches!(empty.kind, NodeKind::IndexLeaf) {
        return Err(Error::Corrupt);
    }
    let n = k.order.len() as u64;
    if let UniquePrefix::Terms(u) = spec.unique {
        let mut lrec = rec_new();
        let mut rrec = rec_new();
        for i in 1..n {
            let prev = k.record(i - 1);
            let cur = k.record(i);
            if matches!(
                compare_split(spec, prev, cur, u, &mut lrec, &mut rrec)?,
                Ordering::Equal
            ) && !bk_null_prefix(spec, cur, u, &mut rrec)?
            {
                fail_constraint(p, EXT_CONSTRAINT_UNIQUE)?;
            }
        }
    }
    let result: Result<_, Error> = (|| {
        let mut b = builder(spec.root, PayloadKind::Index, p.pool.geometry);
        let mut at = 0u64;
        let mut input = if at < n {
            Feed::Cell(0, k.record(at))
        } else {
            Feed::Finish
        };
        loop {
            match feed(&mut b, input)? {
                Demand::More => {
                    at += 1;
                    input = if at < n {
                        Feed::Cell(0, k.record(at))
                    } else {
                        Feed::Finish
                    };
                }
                Demand::Allocate(h) => {
                    input = Feed::Address(bk_grant(p, spec, h)?);
                }
                Demand::Emit(id) => {
                    overwrite_usable(p, id, pending_page(&b))?;
                    input = Feed::Written;
                }
                Demand::Done => return Ok(()),
            }
        }
    })();
    if result.is_err() {
        p.phase = Phase::Poisoned;
    }
    result
}
