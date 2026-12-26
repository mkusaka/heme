use crate::*;

// One byte-partition engine for all four node kinds. The edited node arrives
// as a logical cell list in TreeWork.group; one bottom-up pass writes legal
// nodes only. A table leaf group copies its last rowid up as a fence; every
// other kind promotes one real cell between groups (an index divider record or
// a table branch key), whose left link becomes the lower group's page.
#[inline]
pub fn bl_branch(kind: NodeKind) -> bool {
    matches!(kind, NodeKind::TableBranch) || matches!(kind, NodeKind::IndexBranch)
}

#[inline]
pub fn bl_promotes(kind: NodeKind) -> bool {
    !matches!(kind, NodeKind::TableLeaf)
}

pub fn bl_parent_kind(kind: NodeKind) -> NodeKind {
    match kind {
        NodeKind::TableLeaf | NodeKind::TableBranch => NodeKind::TableBranch,
        NodeKind::IndexLeaf | NodeKind::IndexBranch => NodeKind::IndexBranch,
    }
}

pub fn bl_low(site: NodeSite) -> u64 {
    match site {
        NodeSite::Root(id) => page_header_off(id.raw),
        NodeSite::Child => 0,
    }
}

/// Bytes a node of this kind at this site has for its cell pointers and cells.
pub fn node_capacity(kind: NodeKind, usable: u64, site: NodeSite) -> Result<u64, Error> {
    let head = bl_low(site) + (if bl_branch(kind) { 12 } else { 8 });
    if usable < MIN_USABLE_SIZE || usable > MAX_PAGE_SIZE || head >= usable {
        return Err(Error::Corrupt);
    }
    Ok(usable - head)
}

/// Pointer slot plus the stored cell (child link, body, minimum-size padding).
#[inline]
pub fn bl_cost(c: LocalCell, kind: NodeKind) -> u64 {
    let body = (c.end - c.begin) as u64 + (if bl_branch(kind) { 4 } else { 0 });
    2 + body.max(4)
}

pub fn bl_used(nb: &Neighborhood, kind: NodeKind) -> u64 {
    let mut total = 0u64;
    for &c in nb.cells.iter() {
        total += bl_cost(c, kind);
    }
    total
}

/// Largest end e <= n with costs[e] - costs[s] <= limit (s when nothing fits).
#[inline]
pub fn bl_reach(costs: &[u64], n: u64, s: u64, limit: u64) -> u64 {
    let mut lo = s;
    let mut hi = n;
    while lo < hi {
        let mid = lo + (hi - lo + 1) / 2;
        if costs[mid as usize] - costs[s as usize] <= limit {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    lo
}

/// Can k nonempty groups starting at s end exactly at n under limit? Reachable
/// ends after j groups form one interval because every single item fits.
pub fn bl_feasible(costs: &[u64], n: u64, s: u64, k: u64, limit: u64, promote: bool) -> bool {
    if k == 0 {
        return s == n;
    }
    let least = s + (if promote { 2 * k - 1 } else { k });
    if least > n {
        return false;
    }
    bl_covers(costs, n, s, k, limit, promote)
}

/// Whether k greedy groups from s reach n. The greedy reach never falls as
/// s grows, so this is monotone in s: false, then true.
#[inline]
pub fn bl_covers(costs: &[u64], n: u64, s: u64, k: u64, limit: u64, promote: bool) -> bool {
    let mut hi = s;
    for j in 0..k {
        let start = if j == 0 {
            s
        } else if promote {
            hi + 1
        } else {
            hi
        };
        hi = if start >= n {
            n
        } else {
            bl_reach(costs, n, start, limit)
        };
    }
    hi >= n
}

/// The earliest end e of the group starting at s that fits limit and leaves
/// [e (+1 when promoting), n) to rest feasible groups. Feasibility is
/// bl_covers (monotone in e) plus a lower bound on what remains, which only
/// later ends can break, so a binary search finds the cut a linear scan would.
pub fn bl_cut(
    costs: &[u64],
    n: u64,
    s: u64,
    rest: u64,
    limit: u64,
    promote: bool,
) -> Result<u64, Error> {
    let top = bl_reach(costs, n, s, limit);
    if top < s + 1 {
        return Err(Error::Corrupt);
    }
    let step = if promote { 1u64 } else { 0 };
    if !bl_covers(costs, n, top + step, rest, limit, promote) {
        return Err(Error::Corrupt);
    }
    let mut lo = s + 1;
    let mut hi = top;
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        if bl_covers(costs, n, mid + step, rest, limit, promote) {
            hi = mid;
        } else {
            lo = mid + 1;
        }
    }
    if !bl_feasible(costs, n, lo + step, rest, limit, promote) {
        return Err(Error::Corrupt);
    }
    Ok(lo)
}

/// Split group.cells into the fewest legal groups, then the smallest largest
/// group, then the earliest cuts. cuts[t] is the exclusive end of group t; with
/// promotion the cell at cuts[t] (t < last) moves up between groups.
pub fn partition(
    group: &mut Neighborhood,
    kind: NodeKind,
    usable: u32,
    site: NodeSite,
) -> Result<(), Error> {
    let n = group.cells.len() as u64;
    let cap = node_capacity(kind, usable as u64, site)?;
    let promote = bl_promotes(kind);
    group.costs.clear();
    group.cuts.clear();
    group.costs.push(0);
    let mut widest = 0u64;
    for i in 0..n {
        let c = bl_cost(group.cells[i as usize], kind);
        if c > cap {
            return Err(Error::Corrupt);
        }
        widest = widest.max(c);
        group.costs.push(group.costs[i as usize] + c);
    }
    if n == 0 {
        if !count_ok(site, kind, 0) {
            return Err(Error::Corrupt);
        }
        group.cuts.push(0);
        return Ok(());
    }
    let costs = &group.costs;
    let mut m = 1u64;
    while !bl_feasible(costs, n, 0, m, cap, promote) {
        m += 1;
        if m > n {
            return Err(Error::Corrupt);
        }
    }
    let mut lo = widest;
    let mut hi = cap;
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        if bl_feasible(costs, n, 0, m, mid, promote) {
            hi = mid;
        } else {
            lo = mid + 1;
        }
    }
    let limit = lo;
    let mut s = 0u64;
    for t in 0..m {
        let rest = m - t - 1;
        if rest == 0 {
            if costs[n as usize] - costs[s as usize] > limit {
                return Err(Error::Corrupt);
            }
            group.cuts.push(n as u32);
            break;
        }
        let e = bl_cut(costs, n, s, rest, limit, promote)?;
        group.cuts.push(e as u32);
        s = if promote { e + 1 } else { e };
    }
    for t in 0..group.cuts.len() as u64 {
        let (a, b) = bl_span(group, t, promote)?;
        if !count_ok(site, kind, (b - a) as u32) {
            return Err(Error::Corrupt);
        }
    }
    Ok(())
}

/// [start, end) cells of group part.
pub fn bl_span(group: &Neighborhood, part: u64, promote: bool) -> Result<(u64, u64), Error> {
    if part >= group.cuts.len() as u64 {
        return Err(Error::Corrupt);
    }
    let end = group.cuts[part as usize] as u64;
    let start = if part == 0 {
        0u64
    } else {
        let prev = group.cuts[(part - 1) as usize] as u64;
        if promote { prev + 1 } else { prev }
    };
    if start > end || end > group.cells.len() as u64 {
        return Err(Error::Corrupt);
    }
    Ok((start, end))
}

/// Encode group part as the node image [low, usable) into out.bytes: sorted
/// directory, cells packed high to low from the usable end, no freeblocks or
/// fragments. The caller patches it at low, so page 1's prefix and the [U, S)
/// trailer are never touched.
pub fn encode_node(
    group: &Neighborhood,
    part: u32,
    kind: NodeKind,
    usable: u32,
    site: NodeSite,
    out: &mut Encoded,
) -> Result<(), Error> {
    let u = usable as u64;
    let cap = node_capacity(kind, u, site)?;
    let promote = bl_promotes(kind);
    let branch = bl_branch(kind);
    let (start, end) = bl_span(group, part as u64, promote)?;
    let count = end.wrapping_sub(start);
    if !count_ok(site, kind, count as u32) {
        return Err(Error::Corrupt);
    }
    if count == 0 && matches!(kind, NodeKind::TableBranch) && !matches!(site, NodeSite::Root(_)) {
        return Err(Error::Corrupt);
    }
    let mut used = 0u64;
    for i in start..end {
        used = used.wrapping_add(bl_cost(group.cells[i as usize], kind));
    }
    if used > cap {
        return Err(Error::Corrupt);
    }
    let low = bl_low(site);
    let head = if branch { 12u64 } else { 8 };
    let need = u.wrapping_sub(low);
    if (out.bytes.len() as u64) < need {
        out.bytes.resize(need as usize, 0);
    } else if out.bytes.len() as u64 > need {
        out.bytes.truncate(need as usize);
    }
    out.offsets.clear();
    out.ops.clear();
    let mark: u8 = match kind {
        NodeKind::TableLeaf => PAGE_LEAF_TABLE,
        NodeKind::TableBranch => PAGE_INTERIOR_TABLE,
        NodeKind::IndexLeaf => PAGE_LEAF_INDEX,
        NodeKind::IndexBranch => PAGE_INTERIOR_INDEX,
    };
    let dst = &mut out.bytes[..need as usize];
    let src = &group.bytes;
    let cells = &group.cells;
    dst[0] = mark;
    store_u16_le(dst, 1, 0);
    store_u16_be(dst, 3, count as u16);
    dst[7] = 0;
    if branch {
        let right = if promote && (part as u64).wrapping_add(1) < group.cuts.len() as u64 {
            cells[end as usize].left
        } else {
            group.right
        };
        let Some(r) = right else {
            return Err(Error::Corrupt);
        };
        if r.raw < 2 {
            return Err(Error::Corrupt);
        }
        store_u32_be(dst, 8, r.raw);
    }
    let mut top = u;
    let slen = src.len() as u64;
    let dir_end = head.wrapping_add(count << 1u64);
    let mut i = start;
    while i < end {
        let c = cells[i as usize];
        let cb = c.begin as u64;
        let ce = c.end as u64;
        if cb > ce || ce > slen {
            return Err(Error::Corrupt);
        }
        let blen = ce.wrapping_sub(cb);
        let raw_sz = blen.wrapping_add(if branch { 4 } else { 0 });
        let size = if raw_sz < 4 { 4u64 } else { raw_sz };
        if size > top.wrapping_sub(low) {
            return Err(Error::Corrupt);
        }
        top = top.wrapping_sub(size);
        let at = top.wrapping_sub(low);
        let mut from = at;
        if branch {
            let Some(left) = c.left else {
                return Err(Error::Corrupt);
            };
            if left.raw < 2 {
                return Err(Error::Corrupt);
            }
            store_u32_be(dst, at, left.raw);
            from = at.wrapping_add(4);
        }
        if blen > 0 {
            let _ = copy_into(
                &mut dst[from as usize..from.wrapping_add(blen) as usize],
                &src[cb as usize..ce as usize],
            );
        }
        let mut k = raw_sz;
        while k < size {
            dst[at.wrapping_add(k) as usize] = 0;
            k = k.wrapping_add(1);
        }
        store_u16_be(
            dst,
            head.wrapping_add(i.wrapping_sub(start) << 1u64),
            top as u16,
        );
        i = i.wrapping_add(1);
    }
    let (mut z, zend) = (dir_end, top.wrapping_sub(low));
    while z.wrapping_add(8) <= zend {
        store_u64_le(dst, z, 0);
        z = z.wrapping_add(8);
    }
    while z < zend {
        dst[z as usize] = 0;
        z = z.wrapping_add(1);
    }
    // A full 65,536-byte content area is spelled zero.
    store_u16_be(dst, 5, (if top == 65536 { 0u64 } else { top }) as u16);
    Ok(())
}

/// Encode and install one part at a page through the write barrier.
pub fn bl_write(
    p: &mut Pager,
    id: PageId,
    kind: NodeKind,
    site: NodeSite,
    group: &Neighborhood,
    part: u32,
    out: &mut Encoded,
) -> Result<(), Error> {
    let g = p.pool.geometry;
    encode_node(group, part, kind, g.usable as u32, site, out)?;
    materialize_first(p)?;
    let permit = permit_page(p, id, WriteCause::Existing)?;
    let w = writable(p, permit)?;
    patch_page(p, w, Patch::Replace(bl_low(site) as u32, &out.bytes))
}

pub fn bl_single(nb: &mut Neighborhood) {
    nb.cuts.clear();
    nb.cuts.push(nb.cells.len() as u64 as u32);
}

pub fn bl_kind_of(p: &Pager, t: Ticket, id: PageId) -> Result<NodeKind, Error> {
    let page = page_view(p, t)?;
    let h = page_header_off(id.raw);
    if !span_ok(page, h, 1) {
        return Err(Error::Corrupt);
    }
    node_kind(page[h as usize])
}

pub fn bl_kind(p: &mut Pager, id: PageId) -> Result<NodeKind, Error> {
    let t = fetch(p, id, VisibilityAt::Current, ReadHint::Seek)?;
    bl_kind_of(p, t, id)
}

/// Append the divider that joins part t to part t + 1, with left link page:
/// the promoted cell itself, or a fresh rowid fence after a table leaf group.
pub fn bl_divider(
    src: &Neighborhood,
    t: u64,
    kind: NodeKind,
    page: PageId,
    dst: &mut Neighborhood,
) -> Result<(), Error> {
    if t + 1 >= src.cuts.len() as u64 {
        return Err(Error::Corrupt);
    }
    let cut = src.cuts[t as usize] as u64;
    if bl_promotes(kind) {
        if cut >= src.cells.len() as u64 {
            return Err(Error::Corrupt);
        }
        let c = src.cells[cut as usize];
        nb_push(
            dst,
            &src.bytes[c.begin as u64 as usize..c.end as u64 as usize],
            Some(page),
            c.rowid,
        )?;
        return Ok(());
    }
    if cut == 0 {
        return Err(Error::Corrupt);
    }
    let Some(r) = src.cells[(cut - 1) as usize].rowid else {
        return Err(Error::Corrupt);
    };
    let (fence, len) = encode_varint(r as u64);
    nb_push(dst, &fence[..len as usize], Some(page), Some(r))
}

/// A strictly ascending table append never changes a left sibling or
/// moves its overflow chains. Only the new leaf and its ancestors change.
pub fn bl_grow_right(
    p: &mut Pager,
    spec: &TreeSpec,
    edge: RightEdge,
    id: i64,
    tmp: &mut TreeWork,
) -> Result<(), Error> {
    let Some(fence) = edge.last else {
        return Err(Error::Corrupt);
    };
    if tmp.path.len() < 2 {
        return Err(Error::Corrupt);
    }
    let depth = tmp.path.len() as u64 - 2;
    let parent = tmp.path[depth as usize];
    let grant = allocate_page(p, PageUse::Node(spec.id))?;
    let page = detached_page(&grant);
    attach_page(p, grant, parent.page, parent.child + 1)?;
    nb_clear(&mut tmp.group);
    nb_push(&mut tmp.group, &tmp.cell, None, Some(id))?;
    bl_single(&mut tmp.group);
    bl_write(
        p,
        page,
        NodeKind::TableLeaf,
        NodeSite::Child,
        &tmp.group,
        0,
        &mut tmp.out,
    )?;
    let ticket = fetch(p, parent.page, VisibilityAt::Current, ReadHint::Seek)?;
    let bytes = page_view(p, ticket)?;
    let n = tr_head(bytes, parent.page, p.pool.geometry, spec)?;
    if !matches!(n.kind, NodeKind::TableBranch)
        || n.right != Some(edge.page)
        || parent.child != n.count
    {
        return Err(Error::Corrupt);
    }
    tmp.divider.clear();
    push_be32(&mut tmp.divider, edge.page.raw);
    put_varint(&mut tmp.divider, fence as u64);
    // Append the divider and redirect the right child in one patch.
    if plan_node(
        bytes,
        parent.page,
        p.pool.geometry,
        spec,
        n,
        LocalEdit::Insert(n.count),
        &tmp.divider,
        &mut tmp.out,
    )? {
        let src = tmp.out.bytes.len() as u64 as u32;
        push_be32(&mut tmp.out.bytes, page.raw);
        tmp.out.ops.push(Op::Copy(
            (page_header_off(parent.page.raw) + 8) as u32,
            src,
            4,
        ));
        let permit = permit_page(p, parent.page, WriteCause::Existing)?;
        let w = writable(p, permit)?;
        patch_page(p, w, Patch::Program(&tmp.out.ops, &tmp.out.bytes))?;
        return Ok(());
    }
    nb_clear(&mut tmp.group);
    let _ = nb_load(p, spec, parent.page, &mut tmp.group, &mut tmp.check)?;
    nb_push(
        &mut tmp.group,
        &tmp.divider[4..],
        Some(edge.page),
        Some(fence),
    )?;
    tmp.group.right = Some(page);
    balance(p, spec, depth as u32, None, tmp)
}

/// Bottom-up repair from tmp.path[level], whose logical content is in tmp.group.
/// A pending interior divider is substituted exactly once at its original
/// depth and slot. A chain transferred with the donor is consumed at the end.
pub fn balance(
    p: &mut Pager,
    spec: &TreeSpec,
    level: u32,
    transfer: Option<Chain>,
    tmp: &mut TreeWork,
) -> Result<(), Error> {
    let ran = bl_pass(p, spec, level as u64, tmp);
    let failed = match ran {
        Ok(_) => {
            if tmp.pending_replace.is_some() {
                Some(Error::Corrupt)
            } else {
                None
            }
        }
        Err(e) => Some(e),
    };
    match transfer {
        Some(chain) => {
            if let Some(e) = failed {
                abort_chain(p, chain);
                return Err(e);
            }
            finish_chain(p, chain, spec.root, 0)
        }
        None => {
            if let Some(e) = failed {
                p.phase = Phase::Poisoned;
                return Err(e);
            };
            Ok(())
        }
    }
}

pub fn bl_pass(
    p: &mut Pager,
    spec: &TreeSpec,
    level: u64,
    tmp: &mut TreeWork,
) -> Result<(), Error> {
    require_edit(p)?;
    let u = p.pool.geometry.usable;
    if level >= tmp.path.len() as u64 {
        return Err(Error::Corrupt);
    }
    let mut d = level;
    let mut kind = bl_kind(p, tmp.path[d as usize].page)?;
    loop {
        if d == 0 {
            bl_root(p, spec, kind, tmp)?;
            return Ok(());
        }
        let cap = node_capacity(kind, u, NodeSite::Child)?;
        let used = bl_used(&tmp.group, kind);
        let settled = used <= cap && !tmp.group.cells.is_empty() && (cap - used) * 3 <= cap * 2;
        if settled {
            bl_single(&mut tmp.group);
            {
                let id = tmp.path[d as usize].page;
                bl_write(p, id, kind, NodeSite::Child, &tmp.group, 0, &mut tmp.out)
            }?;
            let Some(pd) = tmp.pending_replace else {
                return Ok(());
            };
            let up = pd.depth as u64;
            if up >= d {
                return Err(Error::Corrupt);
            }
            d = up;
            kind = bl_reload(p, spec, d, tmp)?;
            continue;
        }
        if used > cap
            && tmp.pending_replace.is_none()
            && let Some(parent) = bl_split_overflow(p, spec, d, kind, tmp)?
        {
            kind = parent;
            d -= 1;
            continue;
        }
        match bl_neighbors(p, spec, d, kind, tmp)? {
            Some(parent) => {
                kind = parent;
                d -= 1;
            }
            None => return Ok(()),
        }
    }
}

pub fn bl_take(slot: &mut Neighborhood) -> Neighborhood {
    let mut nb = std::mem::replace(slot, neighborhood_new());
    nb_clear(&mut nb);
    nb
}

pub fn bl_splice_parent(
    p: &mut Pager,
    parent: PageId,
    pn: Node,
    lo: u32,
    hi: u32,
    kind: NodeKind,
    pending: Option<PendingDivider>,
    divider: &Bytes,
    src: &Neighborhood,
    pages: &[PageId],
    next: &mut Neighborhood,
) -> Result<(), Error> {
    if pending.is_none() {
        nb_load_run(p, parent, pn, 0, lo, next, None)?;
    } else {
        for k in 0..lo {
            bl_parent_cell(p, parent, pn, k, pending, divider, next, None)?;
        }
    }
    for t in 0..pages.len() as u64 - 1 {
        bl_divider(src, t, kind, pages[t as usize], next)?;
    }
    let tail = pages[pages.len() - 1];
    if pending.is_none() {
        nb_load_run(p, parent, pn, hi, pn.count, next, Some(tail))?;
    } else {
        for k in hi..pn.count {
            bl_parent_cell(
                p,
                parent,
                pn,
                k,
                pending,
                divider,
                next,
                if k == hi { Some(tail) } else { None },
            )?;
        }
    }
    next.right = if hi == pn.count { Some(tail) } else { pn.right };
    Ok(())
}

/// A new last cell can also be a replacement, or sit at the right edge
/// of an interior subtree. Check the old leaf count and the path above
/// the parent before leaving all the free space on the new page.
pub fn bl_right_append(
    p: &mut Pager,
    spec: &TreeSpec,
    path: &[Step],
    d: u64,
    tail: u64,
) -> Result<bool, Error> {
    if path[d as usize].child as u64 != tail {
        return Ok(false);
    }
    let leaf = tr_node(p, spec, VisibilityAt::Current, path[d as usize].page)?;
    if leaf.count as u64 != tail {
        return Ok(false);
    }
    for i in 0..d - 1 {
        let ancestor = tr_node(p, spec, VisibilityAt::Current, path[i as usize].page)?;
        if path[i as usize].child != ancestor.count {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Pure overflow with no pending divider: split tmp.group directly into two
/// pages without gathering siblings, or return .None for bl_neighbors.
pub fn bl_split_overflow(
    p: &mut Pager,
    spec: &TreeSpec,
    d: u64,
    kind: NodeKind,
    tmp: &mut TreeWork,
) -> Result<Option<NodeKind>, Error> {
    let (parent, c) = (
        tmp.path[(d - 1) as usize].page,
        tmp.path[(d - 1) as usize].child,
    );
    let pn = tr_node(p, spec, VisibilityAt::Current, parent)?;
    if c > pn.count || (pn.count == 0 && d - 1 != 0) {
        return Err(Error::Corrupt);
    }
    partition(
        &mut tmp.group,
        kind,
        p.pool.geometry.usable as u32,
        NodeSite::Child,
    )?;
    if tmp.group.cuts.len() != 2 {
        return Ok(None);
    }
    // Sequential inserts never revisit the left leaf. A table copies its
    // fence; an index promotes the previous last entry and leaves the new
    // entry alone on the right. Both sides fit: the left was a valid leaf.
    let tail = tmp.group.cells.len() as u64 - 1;
    let secondary =
        matches!(kind, NodeKind::IndexLeaf) && matches!(spec.kind, TreeKind::Secondary(_));
    if (matches!(kind, NodeKind::TableLeaf) || secondary)
        && c == pn.count
        && bl_right_append(p, spec, &tmp.path, d, tail)?
    {
        tmp.group.cuts[0] = if secondary {
            (tail - 1) as u32
        } else {
            tail as u32
        };
    }
    let p0 = tr_child(p, VisibilityAt::Current, parent, pn, c)?;
    let grant = allocate_page(p, PageUse::Node(spec.id))?;
    let p1 = detached_page(&grant);
    attach_page(p, grant, parent, c + 1)?;
    bl_write(p, p0, kind, NodeSite::Child, &tmp.group, 0, &mut tmp.out)?;
    bl_write(p, p1, kind, NodeSite::Child, &tmp.group, 1, &mut tmp.out)?;
    tmp.gather.pages.clear();
    tmp.gather.pages.push(p0);
    tmp.gather.pages.push(p1);
    let mut next = bl_take(&mut tmp.next);
    bl_splice_parent(
        p,
        parent,
        pn,
        c,
        c,
        kind,
        None,
        &tmp.divider,
        &tmp.group,
        &tmp.gather.pages,
        &mut next,
    )?;
    tmp.next = std::mem::replace(&mut tmp.group, next);
    Ok(Some(pn.kind))
}

/// Load path[d] into group, substituting the pending divider at its slot.
pub fn bl_reload(
    p: &mut Pager,
    spec: &TreeSpec,
    d: u64,
    tmp: &mut TreeWork,
) -> Result<NodeKind, Error> {
    let Some(pd) = tmp.pending_replace else {
        return Err(Error::Corrupt);
    };
    if pd.depth as u64 != d {
        return Err(Error::Corrupt);
    }
    nb_clear(&mut tmp.group);
    let n = {
        let id = tmp.path[d as usize].page;
        nb_load(p, spec, id, &mut tmp.group, &mut tmp.check)
    }?;
    let slot = pd.slot.raw as u64;
    if slot >= tmp.group.cells.len() as u64 {
        return Err(Error::Corrupt);
    }
    let left = tmp.group.cells[slot as usize].left;
    nb_replace(
        &mut tmp.group,
        slot,
        view_span(&tmp.divider, pd.span),
        left,
        None,
    )?;
    tmp.pending_replace = None;
    Ok(n.kind)
}

/// Append parent cell k, substituting the pending divider when it sits at k.
pub fn bl_parent_cell(
    p: &mut Pager,
    id: PageId,
    n: Node,
    k: u32,
    pending: Option<PendingDivider>,
    divider: &Bytes,
    nb: &mut Neighborhood,
    left: Option<PageId>,
) -> Result<(), Error> {
    if let Some(pd) = pending
        && pd.slot.raw == k
    {
        let (cell, _) = tr_cell(p, VisibilityAt::Current, id, n, k)?;
        let link = if left.is_some() { left } else { cell.left };
        nb_push(nb, view_span(divider, pd.span), link, None)?;
        return Ok(());
    }
    nb_load_cell(p, id, n, k, nb, left)
}

/// Rebalance path[d] with up to two nearest siblings of the same parent and
/// splice the result into the parent's logical content, which is left in
/// tmp.group. Returns the parent's kind, or .None when the pass is complete.
pub fn bl_neighbors(
    p: &mut Pager,
    spec: &TreeSpec,
    d: u64,
    kind: NodeKind,
    tmp: &mut TreeWork,
) -> Result<Option<NodeKind>, Error> {
    let g = p.pool.geometry;
    let u = g.usable;
    let parent = tmp.path[(d - 1) as usize].page;
    let c = tmp.path[(d - 1) as usize].child;
    let pn = tr_node(p, spec, VisibilityAt::Current, parent)?;
    let pending = match tmp.pending_replace {
        Some(pd) => {
            if pd.depth as u64 == d - 1 {
                Some(pd)
            } else {
                None
            }
        }
        None => None,
    };
    if c > pn.count {
        return Err(Error::Corrupt);
    }
    if pn.count == 0 {
        // A single child below the root is handled at the root.
        if d - 1 != 0 || pending.is_some() {
            return Err(Error::Corrupt);
        }
        let site: NodeSite = NodeSite::Root(parent);
        if bl_used(&tmp.group, kind) <= node_capacity(kind, u, site)? {
            bl_single(&mut tmp.group);
            bl_write(p, parent, kind, site, &tmp.group, 0, &mut tmp.out)?;
            let pos = Place {
                page: parent,
                slot: CellId { raw: 0 },
                side: Side::At,
                height: 1,
                revision: p.mutation,
            };
            let gone = take_edge(p, spec, pos, tmp.path[d as usize].page)?;
            free_page(p, gone)?;
            return Ok(None);
        }
    }
    let lo: u32 = if pn.count == 0 || c == 0 {
        0
    } else if c == pn.count {
        if c >= 2 { c - 2 } else { 0 }
    } else {
        c - 1
    };
    let hi: u32 = if pn.count == 0 {
        0
    } else if c == 0 {
        pn.count.min(2)
    } else if c == pn.count {
        c
    } else {
        c + 1
    };
    let mut gather = bl_take(&mut tmp.gather);
    let mut last_right: Option<PageId> = None;
    for j in lo..hi + 1 {
        let page = tr_child(p, VisibilityAt::Current, parent, pn, j)?;
        gather.pages.push(page);
        let right = if j == c {
            nb_append(&mut gather, &tmp.group)?;
            tmp.group.right
        } else {
            let sn = nb_load(p, spec, page, &mut gather, &mut tmp.check)?;
            if sn.kind != kind {
                return Err(Error::Corrupt);
            }
            sn.right
        };
        last_right = right;
        if j < hi {
            match kind {
                NodeKind::TableLeaf => {}
                NodeKind::IndexLeaf => {
                    let before = gather.cells.len() as u64;
                    bl_parent_cell(p, parent, pn, j, pending, &tmp.divider, &mut gather, None)?;
                    gather.cells[before as usize].left = None;
                }
                NodeKind::TableBranch | NodeKind::IndexBranch => {
                    if right.is_none() {
                        return Err(Error::Corrupt);
                    }
                    bl_parent_cell(p, parent, pn, j, pending, &tmp.divider, &mut gather, right)?;
                }
            }
        }
    }
    gather.right = if bl_branch(kind) { last_right } else { None };
    partition(&mut gather, kind, u as u32, NodeSite::Child)?;
    let m = gather.cuts.len() as u64;
    let old = (hi - lo + 1) as u64;
    tmp.group.pages.clear();
    for t in 0..m {
        if t < old {
            tmp.group.pages.push(gather.pages[t as usize]);
        } else {
            let grant = allocate_page(p, PageUse::Node(spec.id))?;
            let id = detached_page(&grant);
            attach_page(p, grant, parent, (lo as u64 + t) as u32)?;
            tmp.group.pages.push(id);
        }
    }
    for t in 0..m {
        {
            let id = tmp.group.pages[t as usize];
            bl_write(
                p,
                id,
                kind,
                NodeSite::Child,
                &gather,
                t as u32,
                &mut tmp.out,
            )
        }?;
    }
    let mut next = bl_take(&mut tmp.next);
    bl_splice_parent(
        p,
        parent,
        pn,
        lo,
        hi,
        kind,
        pending,
        &tmp.divider,
        &gather,
        &tmp.group.pages,
        &mut next,
    )?;
    for t in m..old {
        let pos = Place {
            page: parent,
            slot: CellId { raw: lo },
            side: Side::At,
            height: 1,
            revision: p.mutation,
        };
        let gone = take_edge(p, spec, pos, gather.pages[t as usize])?;
        free_page(p, gone)?;
    }
    if pending.is_some() {
        tmp.pending_replace = None;
    }
    tmp.gather = gather;
    tmp.next = std::mem::replace(&mut tmp.group, next);
    Ok(Some(pn.kind))
}

/// The fixed root: write it if it fits; collapse a one-child branch when the
/// child fits the root; otherwise form legal lower pages and write the new top
/// at the same address. Page 1 alone may keep a zero-cell 0x05 top.
pub fn bl_root(
    p: &mut Pager,
    spec: &TreeSpec,
    kind: NodeKind,
    tmp: &mut TreeWork,
) -> Result<(), Error> {
    let root = spec.root;
    let u = p.pool.geometry.usable;
    let site: NodeSite = NodeSite::Root(root);
    let mut k = kind;
    // bl_reload or bl_neighbors substitutes a pending divider before its depth is reached.
    if tmp.pending_replace.is_some() {
        return Err(Error::Corrupt);
    }
    for _round in 0..MAX_BTREE_DEPTH {
        let n = tmp.group.cells.len() as u64;
        if bl_branch(k) && n == 0 {
            let Some(child) = tmp.group.right else {
                return Err(Error::Corrupt);
            };
            let mut below = bl_take(&mut tmp.next);
            let result: Result<_, Error> = (|| {
                let cn = nb_load(p, spec, child, &mut below, &mut tmp.check)?;
                if bl_used(&below, cn.kind) <= node_capacity(cn.kind, u, site)? {
                    bl_single(&mut below);
                    bl_write(p, root, cn.kind, site, &below, 0, &mut tmp.out)?;
                    let pos = Place {
                        page: root,
                        slot: CellId { raw: 0 },
                        side: Side::At,
                        height: 1,
                        revision: p.mutation,
                    };
                    let gone = take_edge(p, spec, pos, child)?;
                    free_page(p, gone)?;
                    return Ok(());
                }
                if root.raw != 1 || !matches!(k, NodeKind::TableBranch) {
                    return Err(Error::Corrupt);
                }
                bl_single(&mut tmp.group);
                bl_write(p, root, k, site, &tmp.group, 0, &mut tmp.out)?;
                Ok(())
            })();
            tmp.next = below;
            return result;
        }
        if bl_used(&tmp.group, k) <= node_capacity(k, u, site)? {
            bl_single(&mut tmp.group);
            bl_write(p, root, k, site, &tmp.group, 0, &mut tmp.out)?;
            return Ok(());
        }
        partition(&mut tmp.group, k, u as u32, NodeSite::Child)?;
        let m = tmp.group.cuts.len() as u64;
        tmp.gather.pages.clear();
        for t in 0..m {
            let grant = allocate_page(p, PageUse::Node(spec.id))?;
            let id = detached_page(&grant);
            attach_page(p, grant, root, t as u32)?;
            tmp.gather.pages.push(id);
        }
        for t in 0..m {
            {
                let id = tmp.gather.pages[t as usize];
                bl_write(
                    p,
                    id,
                    k,
                    NodeSite::Child,
                    &tmp.group,
                    t as u32,
                    &mut tmp.out,
                )
            }?;
        }
        let mut top = bl_take(&mut tmp.next);
        for t in 0..m - 1 {
            bl_divider(&tmp.group, t, k, tmp.gather.pages[t as usize], &mut top)?;
        }
        top.right = Some(tmp.gather.pages[(m - 1) as usize]);
        tmp.next = std::mem::replace(&mut tmp.group, top);
        k = bl_parent_kind(k);
    }
    Err(Error::Corrupt)
}
