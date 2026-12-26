use crate::*;

// Transactional space: freelist grants and frees, overflow chains, and the
// physical trailer rule. Every page write goes through writable; a granted
// page is initialized by its WriteCause there (Reuse keeps the destination's
// [U, S) trailer and zeroes the reusable area; Extend zeroes a genuinely new
// address). Freelist head and count live only in the live header and are
// encoded at seal.
#[derive(Clone, Copy, Debug)]
pub enum PageUse {
    Root(TreeId),
    Node(TreeId),
    Overflow(TreeId),
    FreeTrunk,
}

#[derive(Debug)]
pub struct Detached {
    pub page: PageId,
    pub use_as: PageUse,
}

#[derive(Debug)]
pub struct Chain {
    pub first: PageId,
    pub bytes: u64,
}

pub fn detached_page(d: &Detached) -> PageId {
    d.page
}

pub fn chain_first(c: &Chain) -> PageId {
    c.first
}

pub fn chain_bytes(c: &Chain) -> u64 {
    c.bytes
}

/// Leaves a trunk may hold on input, and the stricter SQLite-compatible output cap.
pub fn trunk_capacity(g: Geometry) -> u64 {
    g.usable / 4 - 2
}

pub fn trunk_fill_limit(g: Geometry) -> u64 {
    g.usable / 4 - 8
}

/// A big-endian 32-bit word on the stack: freelist and chain edits never
/// allocate.
pub fn sp_be32(v: u32) -> [u8; 4] {
    [
        ((v >> 24) & 0xff) as u8,
        ((v >> 16) & 0xff) as u8,
        ((v >> 8) & 0xff) as u8,
        (v & 0xff) as u8,
    ]
}

pub fn sp_write(
    p: &mut Pager,
    id: PageId,
    cause: WriteCause,
    patch: Patch<'_>,
) -> Result<(), Error> {
    let permit = permit_page(p, id, cause)?;
    let w = writable(p, permit)?;
    patch_page(p, w, patch)
}

/// Before the first physical write a virtual database turns its internal page 1
/// into a real dirty header and schema root (WriteCause.FirstPage); no-op after.
pub fn materialize_first(p: &mut Pager) -> Result<(), Error> {
    let Some(live) = p.edits.live else {
        return Err(Error::Corrupt);
    };
    if !matches!(live.extent, Extent::Virtual) {
        return Ok(());
    }
    let one = page_id(p.pool.geometry, 1, MAX_DB_PAGES)?;
    sp_write(
        p,
        one,
        WriteCause::FirstPage,
        Patch::Fill(DB_HEADER_LEN as u32, 0, 0),
    )
}

/// A free-page reference: inside the live extent, never page 1 nor the lock page.
pub fn sp_ref(p: &Pager, raw: u32) -> Result<PageId, Error> {
    let g = p.pool.geometry;
    let n = page_count(p);
    if raw < 2 || raw as u64 > n || raw as u64 == lock_page(g) {
        return Err(Error::Corrupt);
    }
    page_id(g, raw as u64, n)
}

pub fn sp_counts(p: &mut Pager, trunk: u32, pages: u32) -> Result<(), Error> {
    let mut h = header(p);
    h.freelist_trunk = trunk;
    h.freelist_pages = pages;
    edit_header(p, h)
}

/// (next trunk, leaf count) of one trunk.
pub fn sp_trunk_words(p: &Pager, t: Ticket) -> Result<(u32, u64), Error> {
    let page = page_view(p, t)?;
    Ok((be32(page, 0)?, be32(page, 4)? as u64))
}

pub fn sp_trunk_leaf(p: &Pager, t: Ticket, k: u64) -> Result<u32, Error> {
    be32(page_view(p, t)?, 8 + 4 * k)
}

/// A right to a page the operation itself proved free of every other link.
pub fn sp_detach(page: PageId, use_as: PageUse) -> Detached {
    Detached { page, use_as }
}

/// Grant one page: the head trunk's last leaf, else the empty head trunk itself,
/// else the next address past the extent (skipping the lock page). The count
/// drops once per grant. The page is initialized before it is returned.
pub fn allocate_page(p: &mut Pager, use_as: PageUse) -> Result<Detached, Error> {
    require_edit(p)?;
    let result: Result<_, Error> = (|| {
        materialize_first(p)?;
        let h = header(p);
        let g = p.pool.geometry;
        if h.freelist_trunk != 0 {
            let trunk = sp_ref(p, h.freelist_trunk)?;
            let t = fetch(p, trunk, VisibilityAt::Current, ReadHint::Seek)?;
            let (next, k) = sp_trunk_words(p, t)?;
            if k > trunk_capacity(g) {
                return Err(Error::Corrupt);
            }
            if k > 0 {
                let leaf = {
                    let raw = sp_trunk_leaf(p, t, k - 1)?;
                    sp_ref(p, raw)
                }?;
                if leaf == trunk || h.freelist_pages < 2 {
                    return Err(Error::Corrupt);
                }
                let count = sp_be32((k - 1) as u32);
                sp_write(
                    p,
                    trunk,
                    WriteCause::Existing,
                    Patch::Replace(4, &count[..4]),
                )?;
                sp_counts(p, h.freelist_trunk, h.freelist_pages - 1)?;
                sp_write(p, leaf, WriteCause::Reuse, Patch::Fill(0, 0, 0))?;
                return Ok(Detached { page: leaf, use_as });
            }
            if h.freelist_pages < 1 {
                return Err(Error::Corrupt);
            }
            if next != 0 {
                let _ = sp_ref(p, next)?;
            }
            if next == trunk.raw {
                return Err(Error::Corrupt);
            }
            sp_counts(p, next, h.freelist_pages - 1)?;
            sp_write(p, trunk, WriteCause::Reuse, Patch::Fill(0, 0, 0))?;
            return Ok(Detached {
                page: trunk,
                use_as,
            });
        }
        if h.freelist_pages != 0 {
            return Err(Error::Corrupt);
        }
        let id = page_id(g, next_page(g, page_count(p)), MAX_DB_PAGES)?;
        sp_write(p, id, WriteCause::Extend, Patch::Fill(0, 0, 0))?;
        Ok(Detached { page: id, use_as })
    })();
    if result.is_err() {
        p.phase = Phase::Poisoned;
    }
    result
}

/// The write right for a granted page; the grant itself stays outstanding.
pub fn permit_new(p: &Pager, grant: &Detached) -> Result<Permit, Error> {
    permit_page(p, grant.page, WriteCause::Existing)
}

/// Prove a current link is being removed: the page is a non-root node of the tree.
pub fn take_edge(
    p: &mut Pager,
    spec: &TreeSpec,
    pos: Place,
    page: PageId,
) -> Result<Detached, Error> {
    require_edit(p)?;
    if pos.revision != p.mutation || page == spec.root || page.raw == 1 || page == pos.page {
        return Err(Error::Corrupt);
    }
    let _ = sp_ref(p, page.raw)?;
    Ok(Detached {
        page,
        use_as: PageUse::Node(spec.id),
    })
}

/// Postcondition after the parent link is installed; no I/O.
pub fn attach_page(p: &mut Pager, page: Detached, parent: PageId, slot: u32) -> Result<(), Error> {
    let Detached { page: id, use_as } = page;
    let _ = use_as;
    let _ = slot;
    if id == parent || id.raw == 1 {
        p.phase = Phase::Poisoned;
        return Err(Error::Corrupt);
    };
    Ok(())
}

/// Return one page to the freelist: append a leaf to the head trunk while it is
/// below the output cap, else make the page a fresh empty head trunk.
pub fn free_page(p: &mut Pager, page: Detached) -> Result<(), Error> {
    let Detached { page: id, use_as } = page;
    let _ = use_as;
    let result: Result<_, Error> = (|| {
        require_edit(p)?;
        let _ = sp_ref(p, id.raw)?;
        let h = header(p);
        let g = p.pool.geometry;
        if h.freelist_pages == u32::MAX {
            return Err(Error::Corrupt);
        }
        if h.freelist_trunk != 0 {
            let trunk = sp_ref(p, h.freelist_trunk)?;
            if trunk == id {
                return Err(Error::Corrupt);
            }
            let t = fetch(p, trunk, VisibilityAt::Current, ReadHint::Seek)?;
            let (_, k) = sp_trunk_words(p, t)?;
            if k > trunk_capacity(g) {
                return Err(Error::Corrupt);
            }
            if k < trunk_fill_limit(g) {
                let leaf = sp_be32(id.raw);
                let count = sp_be32((k + 1) as u32);
                sp_write(
                    p,
                    trunk,
                    WriteCause::Existing,
                    Patch::Replace((8 + 4 * k) as u32, &leaf[..4]),
                )?;
                sp_write(
                    p,
                    trunk,
                    WriteCause::Existing,
                    Patch::Replace(4, &count[..4]),
                )?;
                sp_counts(p, h.freelist_trunk, h.freelist_pages + 1)?;
                return Ok(());
            }
        } else if h.freelist_pages != 0 {
            return Err(Error::Corrupt);
        }
        let link = sp_be32(h.freelist_trunk);
        let head: [u8; 8] = [link[0], link[1], link[2], link[3], 0, 0, 0, 0];
        sp_write(p, id, WriteCause::Existing, Patch::Replace(0, &head[..8]))?;
        sp_counts(p, id.raw, h.freelist_pages + 1)
    })();
    if result.is_err() {
        p.phase = Phase::Poisoned;
    }
    result
}

pub const FREELIST_RESERVE_CAP: u64 = 4096;

pub fn sp_record_free(
    out: &mut Vec<u32>,
    seen: &mut SecureMap<u32, bool>,
    raw: u32,
) -> Result<(), Error> {
    seen.insert(raw, true);
    if seen.len() == out.len() as u64 {
        return Err(Error::Corrupt);
    }
    out.push(raw);
    Ok(())
}

/// Every page on the live freelist, trunks first in chain order, each followed by its leaves.
/// Checks counts, bounds, duplicates by order of visit and the terminal link.
pub fn freelist_pages(p: &mut Pager) -> Result<Vec<u32>, Error> {
    let h = header(p);
    let g = p.pool.geometry;
    let expected = h.freelist_pages as u64;
    let mut raw = h.freelist_trunk;
    if raw == 0 {
        if expected != 0 {
            return Err(Error::Corrupt);
        }
        return Ok(Vec::new());
    }
    let pages = page_count(p);
    let max_free = if pages > 1 { pages - 1 } else { 0 };
    if expected == 0 || expected > max_free {
        return Err(Error::Corrupt);
    }
    let cap = expected.min(FREELIST_RESERVE_CAP);
    let mut out = Vec::with_capacity(cap as usize);
    let mut seen = SecureMap::with_key_and_capacity(p.hash_key, cap);
    while raw != 0 {
        if out.len() as u64 >= expected {
            return Err(Error::Corrupt);
        }
        let trunk = sp_ref(p, raw)?;
        let t = fetch(p, trunk, VisibilityAt::Current, ReadHint::Seek)?;
        let (next, k) = sp_trunk_words(p, t)?;
        if k > trunk_capacity(g) || k > expected - out.len() as u64 - 1 {
            return Err(Error::Corrupt);
        }
        sp_record_free(&mut out, &mut seen, raw)?;
        for i in 0..k {
            let leaf = sp_trunk_leaf(p, t, i)?;
            let _ = sp_ref(p, leaf)?;
            sp_record_free(&mut out, &mut seen, leaf)?;
        }
        raw = next;
    }
    if out.len() as u64 != expected {
        return Err(Error::Corrupt);
    }
    Ok(out)
}

// ---- overflow chains -----------------------------------------------------------
/// Overflow bytes one page carries: the usable size less its BE32 next link.
pub fn overflow_capacity(g: Geometry) -> u64 {
    g.usable - 4
}

/// Write bytes as a fresh chain of exactly ceil(len / (U - 4)) pages with a final zero link.
pub fn write_chain(p: &mut Pager, spec: &TreeSpec, bytes: &[u8]) -> Result<Chain, Error> {
    let result: Result<_, Error> = (|| {
        let g = p.pool.geometry;
        let cap = overflow_capacity(g);
        if bytes.is_empty() || bytes.len() > 2_147_483_647 {
            return Err(Error::Corrupt);
        }
        let count = (bytes.len() as u64 + cap - 1) / cap;
        let first = sp_grant(p, PageUse::Overflow(spec.id))?;
        let mut cur = first;
        for i in 0..count {
            let from = i * cap;
            let take = cap.min(bytes.len() as u64 - from);
            sp_write(
                p,
                cur,
                WriteCause::Existing,
                Patch::Replace(4, &bytes[from as usize..(from + take) as usize]),
            )?;
            if i + 1 < count {
                let next = sp_grant(p, PageUse::Overflow(spec.id))?;
                let link = sp_be32(next.raw);
                sp_write(p, cur, WriteCause::Existing, Patch::Replace(0, &link[..4]))?;
                cur = next;
            }
        }
        Ok(Chain {
            first,
            bytes: bytes.len() as u64,
        })
    })();
    if result.is_err() {
        p.phase = Phase::Poisoned;
    }
    result
}

/// Allocate one page whose only edge is staged by this operation (a chain link).
pub fn sp_grant(p: &mut Pager, use_as: PageUse) -> Result<PageId, Error> {
    let d = allocate_page(p, use_as)?;
    let Detached { page, use_as: _ } = d;
    Ok(page)
}

/// The chain of a cell's payload, taken once as a right.
pub fn take_chain(
    p: &mut Pager,
    spec: &TreeSpec,
    pos: Place,
    data: Payload,
) -> Result<Option<Chain>, Error> {
    require_edit(p)?;
    if pos.page != data.page {
        return Err(Error::Corrupt);
    }
    let local = data.local as u64;
    match data.first {
        None => {
            if local != data.total {
                return Err(Error::Corrupt);
            }
            Ok(None)
        }
        Some(first) => {
            if local >= data.total
                || pos.revision != p.mutation
                || first == pos.page
                || first == spec.root
            {
                return Err(Error::Corrupt);
            }
            let _ = sp_ref(p, first.raw)?;
            Ok(Some(Chain {
                first,
                bytes: data.total - local,
            }))
        }
    }
}

pub const CHAIN_INLINE_CAP: u64 = 16;

/// Read and validate one overflow page's link; returns `.None` on the terminal page.
pub fn sp_chain_next(p: &mut Pager, cur: PageId, last: bool) -> Result<Option<PageId>, Error> {
    let t = fetch(p, cur, VisibilityAt::Current, ReadHint::Seek)?;
    let (raw, _) = sp_trunk_words(p, t)?;
    if last != (raw == 0) {
        return Err(Error::Corrupt);
    }
    if last {
        Ok(None)
    } else {
        Ok(Some(sp_ref(p, raw)?))
    }
}

/// Free a chain: validate every link, the exact byte budget, the terminal zero
/// link, and absence of cycles before freeing any page.
pub fn free_chain(p: &mut Pager, chain: Chain) -> Result<(), Error> {
    let Chain { first, bytes } = chain;
    let result: Result<_, Error> = (|| {
        require_edit(p)?;
        let cap = overflow_capacity(p.pool.geometry);
        if bytes == 0 {
            return Err(Error::Corrupt);
        }
        let count = (bytes - 1) / cap + 1;
        let pages = page_count(p);
        let max_free = if pages > 1 { pages - 1 } else { 0 };
        if count > max_free {
            return Err(Error::Corrupt);
        }
        let mut cur = sp_ref(p, first.raw)?;
        if count <= CHAIN_INLINE_CAP {
            let mut small = [cur; 16];
            for i in 0..count {
                for j in 0..i {
                    if small[j as usize].raw == cur.raw {
                        return Err(Error::Corrupt);
                    }
                }
                small[i as usize] = cur;
                if let Some(next) = sp_chain_next(p, cur, i + 1 == count)? {
                    cur = next;
                }
            }
            for i in 0..count {
                free_page(
                    p,
                    Detached {
                        page: small[i as usize],
                        use_as: PageUse::FreeTrunk,
                    },
                )?;
            }
            return Ok(());
        }
        let reserve = count.min(FREELIST_RESERVE_CAP);
        let mut ids = Vec::with_capacity(reserve as usize);
        let mut seen = SecureMap::with_key_and_capacity(p.hash_key, reserve);
        for i in 0..count {
            sp_record_free(&mut ids, &mut seen, cur.raw)?;
            if let Some(next) = sp_chain_next(p, cur, i + 1 == count)? {
                cur = next;
            }
        }
        for &raw in ids.iter() {
            free_page(
                p,
                Detached {
                    page: PageId { raw },
                    use_as: PageUse::FreeTrunk,
                },
            )?;
        }
        Ok(())
    })();
    if result.is_err() {
        p.phase = Phase::Poisoned;
    }
    result
}

/// Postcondition after the owning cell is installed; no I/O.
pub fn finish_chain(p: &mut Pager, chain: Chain, owner: PageId, link: u32) -> Result<(), Error> {
    let Chain { first, bytes } = chain;
    let _ = link;
    if first == owner || bytes == 0 {
        p.phase = Phase::Poisoned;
        return Err(Error::Corrupt);
    };
    Ok(())
}

pub fn abort_detached(p: &mut Pager, page: Detached) {
    let Detached { page: _, use_as: _ } = page;
    p.phase = Phase::Poisoned;
}

pub fn abort_chain(p: &mut Pager, chain: Chain) {
    let Chain { first: _, bytes: _ } = chain;
    p.phase = Phase::Poisoned;
}
