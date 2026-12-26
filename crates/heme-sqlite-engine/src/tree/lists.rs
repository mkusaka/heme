use crate::*;

// ---- logical cell lists ------------------------------------------------------
pub fn nb_clear(nb: &mut Neighborhood) {
    nb.pages.clear();
    nb.cells.clear();
    nb.bytes.clear();
    nb.right = None;
    nb.cuts.clear();
    nb.costs.clear();
}

pub fn nb_cell(
    nb: &mut Neighborhood,
    body: &[u8],
    left: Option<PageId>,
    rowid: Option<i64>,
) -> Result<LocalCell, Error> {
    let begin = nb.bytes.len() as u64;
    nb.bytes.extend_from_slice(body);
    let end = nb.bytes.len() as u64;
    if end > 0xffff_ffff {
        return Err(Error::ResourceLimit);
    }
    Ok(LocalCell {
        begin: begin as u32,
        end: end as u32,
        left,
        rowid,
    })
}

pub fn nb_push(
    nb: &mut Neighborhood,
    body: &[u8],
    left: Option<PageId>,
    rowid: Option<i64>,
) -> Result<(), Error> {
    let c = nb_cell(nb, body, left, rowid)?;
    nb.cells.push(c);
    Ok(())
}

pub fn nb_insert(
    nb: &mut Neighborhood,
    at: u64,
    body: &[u8],
    left: Option<PageId>,
    rowid: Option<i64>,
) -> Result<(), Error> {
    if at > nb.cells.len() as u64 {
        return Err(Error::Corrupt);
    }
    let c = nb_cell(nb, body, left, rowid)?;
    insert_at(&mut nb.cells, at, c).map_err(|_| Error::Corrupt)?;
    Ok(())
}

pub fn nb_replace(
    nb: &mut Neighborhood,
    at: u64,
    body: &[u8],
    left: Option<PageId>,
    rowid: Option<i64>,
) -> Result<(), Error> {
    if at >= nb.cells.len() as u64 {
        return Err(Error::Corrupt);
    }
    let c = nb_cell(nb, body, left, rowid)?;
    nb.cells[at as usize] = c;
    Ok(())
}

pub fn nb_remove(nb: &mut Neighborhood, at: u64) -> Result<(), Error> {
    if at >= nb.cells.len() as u64 {
        return Err(Error::Corrupt);
    }
    let _ = remove_at(&mut nb.cells, at).map_err(|_| Error::Corrupt)?;
    Ok(())
}

pub fn nb_body(nb: &Neighborhood, i: u64) -> Result<&[u8], Error> {
    if i >= nb.cells.len() as u64 {
        return Err(Error::Corrupt);
    }
    let c = nb.cells[i as usize];
    Ok(&nb.bytes[c.begin as u64 as usize..c.end as u64 as usize])
}

/// Append the cells of a proven node to nb; left overrides cell k's link when given.
pub fn nb_take(
    page: &[u8],
    id: PageId,
    g: Geometry,
    n: Node,
    k: u32,
    nb: &mut Neighborhood,
    left: Option<PageId>,
) -> Result<(), Error> {
    let (cell, data) = tr_cell_at(page, id, g, n, k)?;
    let (start, stop) = tr_body(page, cell, data)?;
    let link = if left.is_some() { left } else { cell.left };
    nb_push(nb, &page[start as usize..stop as usize], link, cell.rowid)
}

/// Append cells [from, to) of a proven node; left overrides the link of
/// cell from. The page and geometry are checked once, each cell in full.
/// The cell content area is copied once and each cell spans its body in it.
pub fn nb_take_run(
    page: &[u8],
    id: PageId,
    g: Geometry,
    n: Node,
    from: u32,
    to: u32,
    nb: &mut Neighborhood,
    left: Option<PageId>,
) -> Result<(), Error> {
    if from > to || to > n.count {
        return Err(Error::Corrupt);
    }
    if from == to {
        return Ok(());
    }
    if !valid_geometry(g) || g.usable > MAX_PAGE_SIZE || g.usable > page.len() as u64 {
        return Err(Error::Corrupt);
    }
    let _ = page_id(g, id.raw as u64, MAX_DB_PAGES)?;
    let u = g.usable;
    let bytes = &page[..u as usize];
    let content = n.content as u64;
    if content > u {
        return Err(Error::Corrupt);
    }
    let base = nb.bytes.len() as u64;
    if base.wrapping_add(u.wrapping_sub(content)) > 0xffff_ffff {
        return Err(Error::ResourceLimit);
    }
    nb.bytes
        .extend_from_slice(&bytes[content as usize..u as usize]);
    nb.cells.reserve(to.wrapping_sub(from) as u64 as usize);
    if matches!(n.kind, NodeKind::TableLeaf) {
        let first = n.first as u64;
        if first > u || to as u64 > u.wrapping_sub(first) >> 1 {
            return Err(Error::Corrupt);
        }
        // Wrapping bias: for pos in content..=u, shift + pos == base + (pos - content) <= 0xffff_ffff.
        // valid_geometry ensures u >= MIN_USABLE_SIZE (480), so fast_short_leaf_cell's
        // 1..=127 total always fits inside max_local (u - 35) with off + 4 <= u.
        let max_local = u.wrapping_sub(35);
        let shift = base.wrapping_sub(content);
        let start_len = nb.cells.len() as u64;
        let mut at = first.wrapping_add((from as u64) << 1);
        let at_end = first.wrapping_add((to as u64) << 1);
        while at < at_end {
            let off = load_u16_be(bytes, at) as u64;
            at = at.wrapping_add(2);
            if off < content || off >= u {
                return Err(Error::Corrupt);
            }
            let (mut total, mut rowid, mut body) = (0u64, 0u64, 0u64);
            let stop = if fast_short_leaf_cell(bytes, u, off, &mut total, &mut rowid, &mut body) {
                body.wrapping_add(total)
            } else {
                let (cell_total, rowid_at) = page_varint(bytes, off);
                if rowid_at == 0 || cell_total == 0 || u.wrapping_sub(off) < 4 {
                    return Err(Error::Corrupt);
                }
                let (cell_rowid, cell_body) = page_varint(bytes, rowid_at);
                if cell_body == 0 {
                    return Err(Error::Corrupt);
                }
                rowid = cell_rowid;
                if cell_total <= max_local {
                    if cell_total > u.wrapping_sub(cell_body) {
                        return Err(Error::Corrupt);
                    }
                    cell_body.wrapping_add(cell_total)
                } else {
                    let (payload_stop, _) =
                        node_payload(bytes, id, g, PayloadKind::Table, cell_body, cell_total)?;
                    payload_stop
                }
            };
            nb.cells.push(LocalCell {
                begin: shift.wrapping_add(off) as u32,
                end: shift.wrapping_add(stop) as u32,
                left: None,
                rowid: Some(rowid as i64),
            });
        }
        if left.is_some() {
            nb.cells[start_len as usize].left = left;
        }
        return Ok(());
    }
    let is_ix_branch = matches!(n.kind, NodeKind::IndexBranch);
    if matches!(n.kind, NodeKind::IndexLeaf) || is_ix_branch {
        let max_loc = tr_index_max_local(g);
        let (first, hdr_skip) = (n.first as u64, if is_ix_branch { 4u64 } else { 0 });
        for k in from..to {
            let at = first.wrapping_add((k as u64) << 1);
            if at.wrapping_add(2) > u {
                return Err(Error::Corrupt);
            }
            let off = load_u16_be(bytes, at) as u64;
            let p0 = off.wrapping_add(hdr_skip);
            if off < content || p0 >= u {
                return Err(Error::Corrupt);
            }
            let b0 = bytes[p0 as usize];
            if b0 != 0 && b0 < 0x80 {
                let total = b0 as u64;
                let stop = p0.wrapping_add(1).wrapping_add(total);
                let min_end = if off.wrapping_add(4) > stop {
                    off.wrapping_add(4)
                } else {
                    stop
                };
                if total <= max_loc && min_end <= u {
                    let link = if is_ix_branch {
                        let own = node_page_ref(g, id, load_u32_be(bytes, off))?;
                        if k == from && left.is_some() {
                            left
                        } else {
                            Some(own)
                        }
                    } else if k == from && left.is_some() {
                        left
                    } else {
                        None
                    };
                    nb.cells.push(LocalCell {
                        begin: base.wrapping_add(p0).wrapping_sub(content) as u32,
                        end: base.wrapping_add(stop).wrapping_sub(content) as u32,
                        left: link,
                        rowid: None,
                    });
                    continue;
                }
            }
            let (cell, data) = node_cell(bytes, id, g, n.kind, off as u32)?;
            let (start, stop) = tr_body(bytes, cell, data)?;
            let link = if k == from && left.is_some() {
                left
            } else {
                cell.left
            };
            nb.cells.push(LocalCell {
                begin: base.wrapping_add(start).wrapping_sub(content) as u32,
                end: base.wrapping_add(stop).wrapping_sub(content) as u32,
                left: link,
                rowid: cell.rowid,
            });
        }
        return Ok(());
    }
    for k in from..to {
        let off = be16(
            bytes,
            (n.first as u64).wrapping_add(2u64.wrapping_mul(k as u64)),
        )? as u64;
        if off < content || off >= u {
            return Err(Error::Corrupt);
        }
        let (cell, data) = node_cell(bytes, id, g, n.kind, off as u32)?;
        let (start, stop) = tr_body(bytes, cell, data)?;
        let link = if k == from && left.is_some() {
            left
        } else {
            cell.left
        };
        nb.cells.push(LocalCell {
            begin: base.wrapping_add(start).wrapping_sub(content) as u32,
            end: base.wrapping_add(stop).wrapping_sub(content) as u32,
            left: link,
            rowid: cell.rowid,
        });
    }
    Ok(())
}

/// Append every cell of src with one byte copy, keeping links and rowids.
pub fn nb_append(dst: &mut Neighborhood, src: &Neighborhood) -> Result<(), Error> {
    let base = dst.bytes.len() as u64;
    if base + src.bytes.len() as u64 > 0xffff_ffff {
        return Err(Error::ResourceLimit);
    }
    dst.bytes.extend_from_slice(&src.bytes);
    let shift = base as u32;
    for &c in src.cells.iter() {
        dst.cells.push(LocalCell {
            begin: c.begin + shift,
            end: c.end + shift,
            left: c.left,
            rowid: c.rowid,
        });
    }
    Ok(())
}

pub fn nb_fill(
    p: &Pager,
    t: Ticket,
    id: PageId,
    spec: &TreeSpec,
    nb: &mut Neighborhood,
    check: &mut LayoutScratch,
) -> Result<Node, Error> {
    let page = page_view(p, t)?;
    let g = p.pool.geometry;
    let n = if matches!(p.phase, Phase::Editing) && vs_proven(p) {
        tr_head(page, id, g, spec)?
    } else {
        check_node(page, id, g, spec, check)?
    };
    nb_take_run(page, id, g, n, 0, n.count, nb, None)?;
    nb.right = n.right;
    Ok(n)
}

/// Append each checked cell, reusing the layout proof within an admitted edit.
pub fn nb_load(
    p: &mut Pager,
    spec: &TreeSpec,
    id: PageId,
    nb: &mut Neighborhood,
    check: &mut LayoutScratch,
) -> Result<Node, Error> {
    let t = fetch(p, id, VisibilityAt::Current, ReadHint::Seek)?;
    nb_fill(p, t, id, spec, nb, check)
}

pub fn nb_take_one(
    p: &Pager,
    t: Ticket,
    id: PageId,
    n: Node,
    k: u32,
    nb: &mut Neighborhood,
    left: Option<PageId>,
) -> Result<(), Error> {
    nb_take(page_view(p, t)?, id, p.pool.geometry, n, k, nb, left)
}

/// Append cells [from, to) of a proven node (fetched again by id); left
/// overrides the link of cell from.
pub fn nb_load_run(
    p: &mut Pager,
    id: PageId,
    n: Node,
    from: u32,
    to: u32,
    nb: &mut Neighborhood,
    left: Option<PageId>,
) -> Result<(), Error> {
    if from == to {
        return Ok(());
    }
    let t = fetch(p, id, VisibilityAt::Current, ReadHint::Seek)?;
    nb_take_run(page_view(p, t)?, id, p.pool.geometry, n, from, to, nb, left)
}

/// Append cell k of a proven node (fetched again by id) with an optional link override.
pub fn nb_load_cell(
    p: &mut Pager,
    id: PageId,
    n: Node,
    k: u32,
    nb: &mut Neighborhood,
    left: Option<PageId>,
) -> Result<(), Error> {
    let t = fetch(p, id, VisibilityAt::Current, ReadHint::Seek)?;
    nb_take_one(p, t, id, n, k, nb, left)
}
