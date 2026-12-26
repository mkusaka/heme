use crate::*;

// ---- cursor ------------------------------------------------------------------
pub fn open_cursor(p: &Pager, spec: &TreeSpec, at: VisibilityAt, dir: Direction) -> Cursor {
    Cursor {
        tree: spec.id,
        schema: p.schema_epoch,
        revision: p.mutation,
        at,
        path: Vec::new(),
        here: None,
        resume: None,
        direction: dir,
    }
}

pub fn tr_set(c: &mut Cursor, p: &Pager, page: PageId, slot: u32, height: u32) -> Option<Place> {
    let here = Place {
        page,
        slot: CellId { raw: slot },
        side: Side::At,
        height,
        revision: p.mutation,
    };
    c.here = Some(here);
    Some(here)
}

pub fn tr_last(c: &Cursor) -> Result<u64, Error> {
    if c.path.is_empty() {
        return Err(Error::Corrupt);
    }
    Ok(c.path.len() as u64 - 1)
}

/// Descend from a page to its first (or last) leaf entry, extending the path.
pub fn tr_extreme(
    p: &mut Pager,
    spec: &TreeSpec,
    c: &mut Cursor,
    from: PageId,
    last: bool,
) -> Result<Option<Place>, Error> {
    let mut id = from;
    loop {
        if c.path.len() as u64 >= MAX_BTREE_DEPTH {
            return Err(Error::Corrupt);
        }
        let n = tr_node(p, spec, c.at, id)?;
        if tr_leaf(n.kind) {
            if n.count == 0 {
                if !c.path.is_empty() {
                    return Err(Error::Corrupt);
                }
                c.here = None;
                return Ok(None);
            }
            let slot = if last { n.count - 1 } else { 0 };
            c.path.push(Step {
                page: id,
                child: slot,
            });
            return Ok(tr_set(c, p, id, slot, 0));
        }
        let k = if last { n.count } else { 0 };
        c.path.push(Step { page: id, child: k });
        id = tr_child(p, c.at, id, n, k)?;
    }
}

pub fn tr_fresh(p: &Pager, spec: &TreeSpec, c: &Cursor) -> Result<(), Error> {
    if c.tree != spec.id || c.revision != p.mutation || c.schema != p.schema_epoch {
        return Err(Error::Corrupt);
    };
    Ok(())
}

/// In-order successor: table trees visit leaf rows only; index trees visit
/// child0, key0, ..., key(n-1), childN.
pub fn tr_next(p: &mut Pager, spec: &TreeSpec, c: &mut Cursor) -> Result<Option<Place>, Error> {
    let Some(here) = c.here else {
        return Ok(None);
    };
    let index = !node_table_tree(spec.kind);
    let last = tr_last(c)?;
    if here.height != 0 {
        let top = c.path[last as usize];
        let n = tr_node(p, spec, c.at, top.page)?;
        if top.child >= n.count {
            return Err(Error::Corrupt);
        }
        c.path[last as usize].child = top.child + 1;
        let child = tr_child(p, c.at, top.page, n, top.child + 1)?;
        return tr_extreme(p, spec, c, child, false);
    }
    let n = tr_node(p, spec, c.at, here.page)?;
    let s = here.slot.raw;
    if s + 1 < n.count {
        c.path[last as usize].child = s + 1;
        return Ok(tr_set(c, p, here.page, s + 1, 0));
    }
    let leaf_depth = last;
    loop {
        c.path.truncate(c.path.len() - 1);
        if c.path.is_empty() {
            c.here = None;
            return Ok(None);
        }
        let at = c.path.len() as u64 - 1;
        let top = c.path[at as usize];
        let pn = tr_node(p, spec, c.at, top.page)?;
        if top.child < pn.count {
            if index {
                return Ok(tr_set(c, p, top.page, top.child, (leaf_depth - at) as u32));
            }
            c.path[at as usize].child = top.child + 1;
            let child = tr_child(p, c.at, top.page, pn, top.child + 1)?;
            return tr_extreme(p, spec, c, child, false);
        }
    }
}

/// In-order predecessor, the mirror of tr_next.
pub fn tr_prev(p: &mut Pager, spec: &TreeSpec, c: &mut Cursor) -> Result<Option<Place>, Error> {
    let Some(here) = c.here else {
        return Ok(None);
    };
    let index = !node_table_tree(spec.kind);
    let last = tr_last(c)?;
    if here.height != 0 {
        let top = c.path[last as usize];
        let n = tr_node(p, spec, c.at, top.page)?;
        let child = tr_child(p, c.at, top.page, n, top.child)?;
        return tr_extreme(p, spec, c, child, true);
    }
    let s = here.slot.raw;
    if s > 0 {
        c.path[last as usize].child = s - 1;
        return Ok(tr_set(c, p, here.page, s - 1, 0));
    }
    let leaf_depth = last;
    loop {
        c.path.truncate(c.path.len() - 1);
        if c.path.is_empty() {
            c.here = None;
            return Ok(None);
        }
        let at = c.path.len() as u64 - 1;
        let top = c.path[at as usize];
        if top.child > 0 {
            c.path[at as usize].child = top.child - 1;
            if index {
                return Ok(tr_set(
                    c,
                    p,
                    top.page,
                    top.child - 1,
                    (leaf_depth - at) as u32,
                ));
            }
            let pn = tr_node(p, spec, c.at, top.page)?;
            let child = tr_child(p, c.at, top.page, pn, top.child - 1)?;
            return tr_extreme(p, spec, c, child, true);
        }
    }
}

/// Lower is first >= and Upper first > in tree order; a Desc cursor takes
/// the mirror: Lower is last <= and Upper last <. EOF is .None.
pub fn seek(
    p: &mut Pager,
    spec: &TreeSpec,
    c: &mut Cursor,
    key: Key<'_>,
    bound: BoundKind,
    tmp: &mut Decode,
) -> Result<Option<Place>, Error> {
    if c.tree != spec.id {
        return Err(Error::Corrupt);
    }
    tr_key_fits(spec, key)?;
    c.path.clear();
    c.here = None;
    c.resume = None;
    c.revision = p.mutation;
    c.schema = p.schema_epoch;
    let desc = matches!(c.direction, Direction::Desc);
    let strict = if desc {
        matches!(bound, BoundKind::Lower)
    } else {
        matches!(bound, BoundKind::Upper)
    };
    let mut id = spec.root;
    if let Key::Record(right, terms) = key {
        let probe = key_probe_new(spec, right, terms);
        let g = p.pool.geometry;
        let u = g.usable;
        let geom_ok = valid_geometry(g);
        let max_local = if geom_ok { (u - 12) * 64 / 255 - 23 } else { 0 };
        let lock_pg = if geom_ok { lock_page(g) as u32 } else { 0 };
        loop {
            if c.path.len() as u64 >= MAX_BTREE_DEPTH {
                return Err(Error::Corrupt);
            }
            let mut t = fetch(p, id, c.at, ReadHint::Seek)?;
            let mut lo = 0u32;
            let mut hi: u32;
            let mut eq_slot = NO_FRAME;
            let mut done = false;
            let mut next_id = PageId { raw: 0 };
            let n = {
                let page = page_view(p, t)?;
                let nd = tr_index_head(page, id, g, spec)?;
                hi = nd.count;
                if geom_ok
                    && probe.valid
                    && id.raw != 0
                    && (id.raw as u64) <= MAX_DB_PAGES
                    && id.raw != lock_pg
                {
                    let bytes = &page[..u as usize];
                    let sk = if matches!(nd.kind, NodeKind::IndexBranch) {
                        SlotKind::Branch
                    } else {
                        SlotKind::Leaf
                    };
                    done = tr_record_slot(
                        bytes,
                        id.raw,
                        lock_pg,
                        nd.first as u64,
                        nd.content as u64,
                        nd.count,
                        sk,
                        max_local,
                        &probe,
                        right,
                        strict,
                        &mut lo,
                        &mut hi,
                        &mut eq_slot,
                    );
                    if done && matches!(nd.kind, NodeKind::IndexBranch) {
                        next_id = tr_index_child_fast(bytes, id, g, nd, lo, max_local, lock_pg)?;
                    }
                }
                nd
            };
            if done {
                if tr_leaf(n.kind) {
                    return tr_seek_leaf(p, spec, c, id, n, lo, desc);
                }
                c.path.push(Step {
                    page: id,
                    child: lo,
                });
                id = next_id;
                continue;
            }
            let (i, _) = tr_search_record_slow(
                p,
                spec,
                c.at,
                id,
                &mut t,
                n,
                &probe,
                right,
                terms,
                strict,
                &mut lo,
                &mut hi,
                &mut eq_slot,
                tmp,
            )?;
            if tr_leaf(n.kind) {
                return tr_seek_leaf(p, spec, c, id, n, i, desc);
            }
            c.path.push(Step { page: id, child: i });
            id = tr_child_view(p, t, id, n, i)?;
        }
    }
    let Key::Rowid(target) = key else {
        return Err(Error::Corrupt);
    };
    loop {
        if c.path.len() as u64 >= MAX_BTREE_DEPTH {
            return Err(Error::Corrupt);
        }
        let t = fetch(p, id, c.at, ReadHint::Seek)?;
        let n = tr_view_head(p, t, id, spec)?;
        let i = tr_rowid_slot(
            page_view(p, t)?,
            id,
            p.pool.geometry,
            n,
            target,
            strict,
            Probe::Cell,
        )?;
        if tr_leaf(n.kind) {
            return tr_seek_leaf(p, spec, c, id, n, i, desc);
        }
        c.path.push(Step { page: id, child: i });
        id = tr_child_view(p, t, id, n, i)?;
    }
}

pub fn tr_seek_leaf(
    p: &mut Pager,
    spec: &TreeSpec,
    c: &mut Cursor,
    id: PageId,
    n: Node,
    i: u32,
    desc: bool,
) -> Result<Option<Place>, Error> {
    if n.count == 0 {
        if !c.path.is_empty() {
            return Err(Error::Corrupt);
        }
        return Ok(None);
    }
    if !desc {
        if i < n.count {
            c.path.push(Step { page: id, child: i });
            return Ok(tr_set(c, p, id, i, 0));
        }
        // Past the final leaf entry: walk directly up the path without re-fetching `id`.
        let leaf_depth = c.path.len() as u64;
        let index = !node_table_tree(spec.kind);
        while !c.path.is_empty() {
            let at = c.path.len() as u64 - 1;
            let top = c.path[at as usize];
            let t = fetch(p, top.page, c.at, ReadHint::Seek)?;
            let pn = tr_view_head(p, t, top.page, spec)?;
            if top.child < pn.count {
                if index {
                    return Ok(tr_set(c, p, top.page, top.child, (leaf_depth - at) as u32));
                }
                c.path[at as usize].child = top.child + 1;
                let child = tr_child_view(p, t, top.page, pn, top.child + 1)?;
                return tr_extreme(p, spec, c, child, false);
            }
            c.path.truncate(at as usize);
        }
        c.here = None;
        return Ok(None);
    }
    if i > 0 {
        c.path.push(Step {
            page: id,
            child: i - 1,
        });
        return Ok(tr_set(c, p, id, i - 1, 0));
    }
    c.path.push(Step { page: id, child: 0 });
    let _ = tr_set(c, p, id, 0, 0);
    tr_prev(p, spec, c)
}

/// The first entry in cursor order.
pub fn first(p: &mut Pager, spec: &TreeSpec, c: &mut Cursor) -> Result<Option<Place>, Error> {
    if c.tree != spec.id {
        return Err(Error::Corrupt);
    }
    c.path.clear();
    c.here = None;
    c.revision = p.mutation;
    c.schema = p.schema_epoch;
    {
        let last = matches!(c.direction, Direction::Desc);
        tr_extreme(p, spec, c, spec.root, last)
    }
}

pub fn advance(
    p: &mut Pager,
    spec: &TreeSpec,
    c: &mut Cursor,
    tmp: &mut Decode,
) -> Result<Option<Place>, Error> {
    tr_fresh(p, spec, c)?;
    let _ = tmp;
    if matches!(c.direction, Direction::Desc) {
        tr_prev(p, spec, c)
    } else {
        tr_next(p, spec, c)
    }
}

pub fn tr_here(p: &Pager, spec: &TreeSpec, c: &Cursor, pos: Place) -> Result<(), Error> {
    tr_fresh(p, spec, c)?;
    let Some(h) = c.here else {
        return Err(Error::Corrupt);
    };
    if pos.revision != p.mutation
        || h.page != pos.page
        || h.slot != pos.slot
        || h.height != pos.height
    {
        return Err(Error::Corrupt);
    };
    Ok(())
}

pub fn payload_at(
    p: &mut Pager,
    spec: &TreeSpec,
    c: &Cursor,
    pos: Place,
) -> Result<Payload, Error> {
    tr_here(p, spec, c, pos)?;
    let t = fetch(p, pos.page, c.at, ReadHint::Seek)?;
    let page = page_view(p, t)?;
    let g = p.pool.geometry;
    let n = if node_table_tree(spec.kind) {
        tr_head(page, pos.page, g, spec)?
    } else {
        tr_index_head(page, pos.page, g, spec)?
    };
    let (_, data) = tr_cell_at(page, pos.page, g, n, pos.slot.raw)?;
    let Some(d) = data else {
        return Err(Error::Corrupt);
    };
    Ok(d)
}

/// The rowid of a table leaf entry.
pub fn place_rowid(p: &mut Pager, spec: &TreeSpec, c: &Cursor, pos: Place) -> Result<i64, Error> {
    tr_here(p, spec, c, pos)?;
    let t = fetch(p, pos.page, c.at, ReadHint::Seek)?;
    let page = page_view(p, t)?;
    let g = p.pool.geometry;
    let n = tr_head(page, pos.page, g, spec)?;
    if !matches!(n.kind, NodeKind::TableLeaf) {
        return Err(Error::Corrupt);
    }
    let (cell, _) = tr_cell_at(page, pos.page, g, n, pos.slot.raw)?;
    let Some(r) = cell.rowid else {
        return Err(Error::Corrupt);
    };
    Ok(r)
}

// ---- payload streaming -------------------------------------------------------
pub fn walk_payload(data: Payload) -> Result<Walk, Error> {
    let local = data.local as u64;
    if local > data.total || (local < data.total) != data.first.is_some() {
        return Err(Error::Corrupt);
    }
    Ok(Walk {
        data,
        next: data.first,
        remaining: data.total,
        consumed: 0,
        tortoise: 0,
        visited: 0,
    })
}

/// Append the next bytes of the payload to out, crossing overflow links as
/// they are reached. Each link is checked before its page is used; the last is zero.
pub fn pull_payload(
    p: &mut Pager,
    at: VisibilityAt,
    walk: &mut Walk,
    bytes: u64,
    out: &mut Bytes,
) -> Result<(), Error> {
    if bytes > walk.remaining {
        return Err(Error::Corrupt);
    }
    let g = p.pool.geometry;
    let cap = g.usable - 4;
    let mut need = bytes;
    let local = walk.data.local as u64;
    if walk.data.total > local {
        let need_pages: u64 = 1 + (walk.data.total - local - 1) / cap;
        let vis = visible_count(p, at);
        let reserved: u64 = if walk.data.page.raw == 1 { 1 } else { 2 };
        let max_ovf: u64 = if vis > reserved { vis - reserved } else { 0 };
        if need_pages > max_ovf {
            return Err(Error::Corrupt);
        }
    }
    if need != 0 && walk.consumed < local {
        let take = need.min(local - walk.consumed);
        let t = fetch(p, walk.data.page, at, ReadHint::Seek)?;
        tr_copy(p, t, walk.data.off as u64 + walk.consumed, take, out)?;
        walk.consumed += take;
        walk.remaining -= take;
        need -= take;
    }
    while need != 0 {
        let Some(page) = walk.next else {
            return Err(Error::Corrupt);
        };
        let within = (walk.consumed - local) % cap;
        if within == 0 {
            if page.raw == 1 || page.raw == walk.data.page.raw || page.raw == walk.tortoise {
                return Err(Error::Corrupt);
            }
            walk.visited += 1;
            if (walk.visited & (walk.visited - 1)) == 0 {
                walk.tortoise = page.raw;
            }
        }
        let take = need.min(cap - within);
        let t = fetch(p, page, at, ReadHint::Seek)?;
        let raw = tr_copy_link(p, t, 4 + within, take, out)?;
        walk.consumed += take;
        walk.remaining -= take;
        need -= take;
        if walk.remaining == 0 {
            if raw != 0 {
                return Err(Error::Corrupt);
            }
            walk.next = None;
        } else if within + take == cap {
            if raw == 0 {
                return Err(Error::Corrupt);
            }
            walk.next = Some(node_page_ref(g, page, raw)?);
        }
    }
    Ok(())
}
