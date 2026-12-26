use crate::*;

pub fn ne_cell_eq(page: &[u8], begin: u64, src: CellSrc, data: &[u8]) -> bool {
    match src {
        CellSrc::Raw => matches!(
            cmp_bytes(
                &page[begin as usize..(begin + data.len() as u64) as usize],
                data
            ),
            Ordering::Equal
        ),
        CellSrc::Leaf(rowid) => {
            let (t, p1) = page_varint(page, begin);
            if p1 == 0 || t != data.len() as u64 {
                return false;
            }
            let (r, p2) = page_varint(page, p1);
            if p2 == 0 || r != rowid as u64 || p2 + data.len() as u64 > page.len() as u64 {
                return false;
            }
            matches!(
                cmp_bytes(&page[p2 as usize..(p2 + data.len() as u64) as usize], data),
                Ordering::Equal
            )
        }
        CellSrc::Index => {
            let (t, p1) = page_varint(page, begin);
            if p1 == 0 || t != data.len() as u64 || p1 + data.len() as u64 > page.len() as u64 {
                return false;
            }
            matches!(
                cmp_bytes(&page[p1 as usize..(p1 + data.len() as u64) as usize], data),
                Ordering::Equal
            )
        }
    }
}

#[inline]
pub fn free_plan_ok(fp: FreePlan, low: u64, usable: u64, slab_len: u64, base: u64) -> bool {
    if base > slab_len
        || usable > slab_len.wrapping_sub(base)
        || usable < 8
        || low > usable.wrapping_sub(8)
    {
        return false;
    }
    if fp.write_frags && fp.frags as u64 > MAX_FRAG_BYTES {
        return false;
    }
    let after = fp.after as u64;
    if after > 0xffff {
        return false;
    }
    if fp.size == 0 {
        let end = fp.first as u64;
        return end >= low
            && end <= usable
            && (end <= 0xffff || end == MAX_PAGE_SIZE)
            && (after == 0 || (after > end && after.wrapping_add(4) <= usable));
    }
    let (link, first, size) = (fp.link as u64, fp.first as u64, fp.size as u64);
    let link_ok = link == low.wrapping_add(1)
        || (link >= low.wrapping_add(8) && (link == first || link.wrapping_add(4) <= first));
    let after_ok =
        after == 0 || (after >= first.wrapping_add(size) && after.wrapping_add(4) <= usable);
    link_ok
        && after_ok
        && first >= low.wrapping_add(8)
        && first <= 0xffff
        && size >= 4
        && size <= 0xffff
        && first.wrapping_add(size) <= usable
}

#[inline]
pub fn slab_apply_free(b: &mut Bytes, base: u64, low: u64, fp: FreePlan) {
    let blen = b.len() as u64;
    let dst = &mut b[base as usize..blen as usize];
    slab_apply_free_slice(dst, low, fp);
}

/// Read (next, size) of a freeblock header at `cur` where `cur + 4 <= page.len` is proved.
#[inline(always)]
pub fn ne_fb_pair(page: &[u8], cur: u64) -> (u64, u64) {
    let w = load_u32_be(page, cur) as u64;
    (w >> 16, w & 0xffff)
}

/// Read and validate one freeblock header `(next, size)` at `cur > prev` within `usable`.
#[inline(always)]
pub fn ne_fb_read(page: &[u8], cur: u64, prev: u64, usable: u64) -> Result<(u64, u64), Error> {
    if cur <= prev || usable < 4 || cur > usable.wrapping_sub(4) {
        return Err(Error::Corrupt);
    }
    let (nxt, sz) = ne_fb_pair(page, cur);
    if sz < 4 || sz > usable.wrapping_sub(cur) {
        return Err(Error::Corrupt);
    }
    if nxt != 0 && (nxt < cur.wrapping_add(sz) || nxt > usable.wrapping_sub(4)) {
        return Err(Error::Corrupt);
    }
    Ok((nxt, sz))
}

/// Read and validate one freeblock header and enforce the chain-length cycle guard.
#[inline(always)]
pub fn ne_fb_step(
    page: &[u8],
    cur: u64,
    prev: u64,
    usable: u64,
    seen: &mut u64,
    max_seen: u64,
) -> Result<(u64, u64), Error> {
    let pair = ne_fb_read(page, cur, prev, usable)?;
    *seen = (*seen).wrapping_add(1);
    if *seen > max_seen {
        return Err(Error::Corrupt);
    }
    Ok(pair)
}

/// First-fit tracking for SQLite's `pageFindSlot` across ascending post-drop freeblocks:
/// `Split` leaves >= 4 B (ignores `frags > MAX_FRAG_FAST`); `Small` leaves < 4 B.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FirstFit {
    NoFit,
    Split,
    Small,
}

#[inline]
pub fn ne_ff_step(ff: FirstFit, pc: u64, sz: u64, nbyte: u64, max_pc: u64) -> FirstFit {
    if !matches!(ff, FirstFit::NoFit) || pc == 0 || pc > max_pc || sz < nbyte {
        return ff;
    }
    if sz.wrapping_sub(nbyte) >= 4 {
        FirstFit::Split
    } else {
        FirstFit::Small
    }
}

#[inline]
pub fn ne_ff_fits(ff: FirstFit, allow_small: bool) -> bool {
    matches!(ff, FirstFit::Split) || (matches!(ff, FirstFit::Small) && allow_small)
}

/// Result of coalescing a freed span with its bracketing freeblocks.
#[derive(Clone, Copy, Debug)]
pub struct FreeMerge {
    pub plan: FreePlan,
    pub top: u32,
    pub nfrag: u8,
    pub after_kept: bool,
    pub link_merged: bool,
}

/// Bracketed free-space walk, merge, and first-fit state up to the first block >= `start`.
#[derive(Clone, Copy, Debug)]
pub struct FreeWalkFf {
    pub merge: FreeMerge,
    pub free_sum: u32,
    pub after: u32,
    pub after_nxt: u32,
    pub prev: u32,
    pub seen: u32,
    pub ff: FirstFit,
    pub ff_self: bool,
}

/// Validate and build a `FreePlan` and resulting content top from a resolved span `[first, end)`.
#[inline(always)]
pub fn ne_free_plan_of(
    low: u64,
    usable: u64,
    content: u64,
    link: u64,
    first: u64,
    end: u64,
    next_after: u64,
    frags: u64,
    nfrag: u64,
) -> Result<(FreePlan, u64), Error> {
    let rem_frags = (frags - nfrag) as u8;
    let write_frags = nfrag != 0;
    if first <= content {
        if first < content || link != low + 1 || end > usable {
            return Err(Error::Corrupt);
        }
        return Ok((
            FreePlan {
                link: 0,
                first: end as u32,
                after: next_after as u32,
                size: 0,
                frags: rem_frags,
                write_frags,
                alloc_kind: 0,
            },
            end,
        ));
    }
    let merged = end - first;
    if first < low + 8 || first + 4 > usable || merged < 4 || merged > 0xffff {
        return Err(Error::Corrupt);
    }
    Ok((
        FreePlan {
            link: link as u32,
            first: first as u32,
            after: next_after as u32,
            size: merged as u32,
            frags: rem_frags,
            write_frags,
            alloc_kind: 0,
        },
        content,
    ))
}

/// Coalesce `[start, start + len)` with its adjacent `link` / `after` freeblocks
/// (absorbing up to 3 fragment bytes on each side) and build the validated `FreePlan`.
#[inline(always)]
pub fn ne_merge_free(
    low: u64,
    usable: u64,
    content: u64,
    frags: u64,
    start: u64,
    len: u64,
    link: u64,
    link_sz: u64,
    after: u64,
    after_sz: u64,
    after_nxt: u64,
) -> Result<FreeMerge, Error> {
    let (mut first, mut end) = (start, start.wrapping_add(len));
    let (mut nfrag, mut after_kept, mut link_merged) = (0u64, false, false);
    if after != 0 && end.wrapping_add(3) >= after {
        if end > after {
            return Err(Error::Corrupt);
        }
        nfrag = after.wrapping_sub(end);
        end = after.wrapping_add(after_sz);
    } else if after != 0 {
        after_kept = true;
    }
    if link > low.wrapping_add(1) && link.wrapping_add(link_sz).wrapping_add(3) >= first {
        if link.wrapping_add(link_sz) > first {
            return Err(Error::Corrupt);
        }
        nfrag = nfrag.wrapping_add(first.wrapping_sub(link.wrapping_add(link_sz)));
        first = link;
        link_merged = true;
    }
    if nfrag > frags || frags.wrapping_sub(nfrag) > MAX_FRAG_BYTES {
        return Err(Error::Corrupt);
    }
    let next_after = if after_kept { after } else { after_nxt };
    let (plan, top) = ne_free_plan_of(
        low, usable, content, link, first, end, next_after, frags, nfrag,
    )?;
    Ok(FreeMerge {
        plan,
        top: top as u32,
        nfrag: nfrag as u8,
        after_kept,
        link_merged,
    })
}

/// Walk the freeblock chain from `head` through the first block >= `start`, coalesce
/// `[start, start + len)`, and track ascending first-fit slack for `nbyte`.
#[inline]
pub fn ne_free_walk_ff(
    page: &[u8],
    low: u64,
    usable: u64,
    content: u64,
    frags: u64,
    head: u64,
    start: u64,
    len: u64,
    nbyte: u64,
    max_pc: u64,
) -> Result<FreeWalkFf, Error> {
    if usable > MAX_PAGE_SIZE
        || low > usable
        || head > usable
        || start > usable
        || len > usable
        || nbyte > usable
    {
        return Err(Error::Corrupt);
    }
    let (mut free_sum, mut link, mut link_sz, mut after, mut after_sz, mut after_nxt) =
        (0u64, low.wrapping_add(1), 0u64, 0u64, 0u64, 0u64);
    let (mut prev, mut seen, max_seen) = (low.wrapping_add(1), 0u64, usable >> 2);
    let mut ff_tag = 0u8;
    let mut cur = head;
    while cur != 0 && cur < start {
        let (nxt, sz) = ne_fb_step(page, cur, prev, usable, &mut seen, max_seen)?;
        free_sum = free_sum.wrapping_add(sz);
        if ff_tag == 0 && link > low.wrapping_add(1) && link_sz >= nbyte && link <= max_pc {
            ff_tag = if link_sz.wrapping_sub(nbyte) >= 4 {
                1
            } else {
                2
            };
        }
        link = cur;
        link_sz = sz;
        prev = cur;
        cur = nxt;
    }
    if cur != 0 {
        let (nxt, sz) = ne_fb_step(page, cur, prev, usable, &mut seen, max_seen)?;
        after = cur;
        after_sz = sz;
        after_nxt = nxt;
        free_sum = free_sum.wrapping_add(sz);
        prev = cur;
    }
    let merge = ne_merge_free(
        low, usable, content, frags, start, len, link, link_sz, after, after_sz, after_nxt,
    )?;
    let mut ff = if ff_tag == 1 {
        FirstFit::Split
    } else if ff_tag == 2 {
        FirstFit::Small
    } else {
        FirstFit::NoFit
    };
    if link > low.wrapping_add(1) && !merge.link_merged {
        ff = ne_ff_step(ff, link, link_sz, nbyte, max_pc);
    }
    let mut ff_self = false;
    if merge.plan.size != 0 && matches!(ff, FirstFit::NoFit) {
        ff = ne_ff_step(
            FirstFit::NoFit,
            merge.plan.first as u64,
            merge.plan.size as u64,
            nbyte,
            max_pc,
        );
        if !matches!(ff, FirstFit::NoFit) {
            ff_self = true;
        }
    }
    if merge.after_kept {
        ff = ne_ff_step(ff, after, after_sz, nbyte, max_pc);
    }
    Ok(FreeWalkFf {
        merge,
        free_sum: free_sum as u32,
        after: after as u32,
        after_nxt: after_nxt as u32,
        prev: prev as u32,
        seen: seen as u32,
        ff,
        ff_self,
    })
}

/// Copy `src` into `b[dst..dst + src.len()]` through a single mutable slice borrow.
#[inline]
pub fn slab_copy_bytes(b: &mut Bytes, dst: u64, src: &[u8]) {
    let n = src.len() as u64;
    if n == 0 {
        return;
    }
    let out = &mut b[dst as usize..(dst + n) as usize];
    copy_bytes_exact(out, src);
}

/// Read-only validation of node_free_space(start, len) over the freeblock chain,
/// stopping right after validating the first block >= start (matching SQLite's
/// freeSpace walk). Fails Corrupt before any slab byte changes.
pub fn ne_check_free(
    page: &[u8],
    low: u64,
    usable: u64,
    gap: u64,
    content: u64,
    start: u64,
    len: u64,
) -> Result<SlabFree, Error> {
    let end = start + len;
    if start < low
        || end > usable
        || usable > page.len() as u64
        || low + 8 > usable
        || content < gap
    {
        return Err(Error::Corrupt);
    }
    let (frags, head) = (
        page[(low + 7) as usize] as u64,
        load_u16_be(page, low + 1) as u64,
    );
    let mut free = content - gap + frags;
    if head == 0 {
        let (plan, top) = ne_free_plan_of(low, usable, content, low + 1, start, end, 0, frags, 0)?;
        return Ok(SlabFree {
            top,
            nfrag: 0,
            merged: plan.size as u64,
            max_fb: 0,
            free,
            cur: 0,
            prev: low + 1,
            seen: 0,
            after_kept: false,
            plan,
        });
    }
    let (mut link, mut link_sz, mut after, mut after_sz, mut after_nxt) =
        (low + 1, 0u64, 0u64, 0u64, 0u64);
    let (mut max_fb, mut prev, mut seen, max_seen) = (0u64, low + 1, 0u64, usable >> 2);
    let mut cur = head;
    while cur != 0 && cur < start {
        let (nxt, sz) = ne_fb_step(page, cur, prev, usable, &mut seen, max_seen)?;
        free += sz;
        if link_sz > max_fb {
            max_fb = link_sz;
        }
        link = cur;
        link_sz = sz;
        prev = cur;
        cur = nxt;
    }
    if cur != 0 {
        let (nxt, sz) = ne_fb_step(page, cur, prev, usable, &mut seen, max_seen)?;
        after = cur;
        after_sz = sz;
        after_nxt = nxt;
        free += sz;
        prev = cur;
    }
    let m = ne_merge_free(
        low, usable, content, frags, start, len, link, link_sz, after, after_sz, after_nxt,
    )?;
    if m.after_kept && after_sz > max_fb {
        max_fb = after_sz;
    }
    if !m.link_merged && link_sz > max_fb {
        max_fb = link_sz;
    }
    Ok(SlabFree {
        top: m.top as u64,
        nfrag: m.nfrag as u64,
        merged: m.plan.size as u64,
        max_fb,
        free,
        cur: after_nxt,
        prev,
        seen,
        after_kept: m.after_kept,
        plan: m.plan,
    })
}

/// 16-bucket index `0..=15` covering `[0, usable)` (`off >> 8` for standard 4 KiB pages).
#[inline(always)]
pub fn fb_hint16_bucket(off: u64, usable: u64) -> u64 {
    if usable == 4096 {
        let b = off >> 8u64;
        if b < 16 { b } else { 15 }
    } else if usable == 0 {
        0
    } else {
        let b = (off << 4u64) / usable;
        if b < 16 { b } else { 15 }
    }
}

/// Record freeblock offset `off` (in `1..65536`) as the rightmost hint in its bucket.
#[inline(always)]
pub fn fb_hint16_record(hints: &mut [u16], usable: u64, off: u64) {
    if off == 0 || off >= 0x1_0000 || hints.len() != 16 {
        return;
    }
    let b = fb_hint16_bucket(off, usable);
    if off > hints[b as usize] as u64 {
        hints[b as usize] = off as u16;
    }
}

/// Record into a fixed 16-lane stack array during a cold full freeblock walk.
#[inline(always)]
pub fn fb_hint16_seed_rec(seed: &mut [u16; 16], usable: u64, off: u64) {
    if off == 0 || off >= 0x1_0000 {
        return;
    }
    let b = fb_hint16_bucket(off, usable);
    if off > seed[b as usize] as u64 {
        seed[b as usize] = off as u16;
    }
}

/// Largest nonzero hint strictly less than `begin` in a 16-lane bucket array, or `0`.
#[inline(always)]
pub fn fb_hint16_pick(hints: &[u16], begin: u64, usable: u64) -> u64 {
    if hints.len() != 16 || begin == 0 {
        return 0;
    }
    let mut b = fb_hint16_bucket(begin.wrapping_sub(1), usable);
    loop {
        let h = hints[b as usize] as u64;
        if h != 0 && h < begin {
            return h;
        }
        if b == 0 {
            return 0;
        }
        b = b.wrapping_sub(1);
    }
}

/// Update a 16-lane hint slice in place after `slab_remove` applied `fp` (`count > 1`).
/// Every nonzero lane remains the exact offset of a live freeblock in the chain.
#[inline(always)]
pub fn fb_hint16_after_remove(hints: &mut [u16], usable: u64, fp: FreePlan) {
    if hints.len() != 16 {
        return;
    }
    let first = fp.first as u64;
    let after = fp.after as u64;
    let b_end = if after == 0 {
        15u64
    } else {
        fb_hint16_bucket(after.wrapping_sub(1), usable)
    };
    if fp.size == 0 {
        let mut b = 0u64;
        while b <= b_end {
            let h = hints[b as usize] as u64;
            if h != 0 && (after == 0 || h < after) {
                hints[b as usize] = 0;
            }
            b = b.wrapping_add(1);
        }
        return;
    }
    let b_start = fb_hint16_bucket(first, usable);
    let mut b = b_start;
    while b <= b_end {
        let h = hints[b as usize] as u64;
        if h > first && (after == 0 || h < after) {
            hints[b as usize] = 0;
        }
        b = b.wrapping_add(1);
    }
    if first > 0 && first < 0x1_0000 && first > hints[b_start as usize] as u64 {
        hints[b_start as usize] = first as u16;
    }
}

/// Fast-path leaf remove check when the exact pre-remove free-byte count `kf` is
/// already known from an earlier full walk of this exact frame version.
/// Caller precondition: every nonzero entry in `hints` (when `hints.len == 16`)
/// is the exact offset of a live freeblock in `page`'s validated chain.
/// Writes the bracketing predecessor offset (> `low + 1`) to `out_link` (else `0`).
pub fn slab_check_remove_known(
    page: &[u8],
    id: PageId,
    g: Geometry,
    spec: &TreeSpec,
    node: Node,
    slot: u32,
    begin: u64,
    stored: u64,
    kf: u32,
    hints: &[u16],
    out_link: &mut u32,
) -> Result<Option<FreePlan>, Error> {
    *out_link = 0;
    let (low, usable, width) = (page_header_off(id.raw), g.usable, ne_width(node.kind));
    if low.wrapping_add(width) > usable
        || usable > page.len() as u64
        || usable > MAX_PAGE_SIZE
        || slot >= node.count
    {
        return Err(Error::Corrupt);
    }
    let (count, content) = (node.count as u64, node.content as u64);
    if begin < content || stored < 4 || stored > usable || begin > usable.wrapping_sub(stored) {
        return Err(Error::Corrupt);
    }
    if count == 1 {
        let site = if spec.root == id {
            NodeSite::Root(id)
        } else {
            NodeSite::Child
        };
        if !count_ok(site, node.kind, 0)
            || (matches!(node.kind, NodeKind::TableBranch)
                && !matches!(spec.kind, TreeKind::Schema))
        {
            return Ok(None);
        }
    }
    let check_quiet = id != spec.root;
    let gap = low.wrapping_add(width).wrapping_add(count << 1u64);
    if content < gap {
        return Err(Error::Corrupt);
    }
    let frags = page[low.wrapping_add(7) as usize] as u64;
    if check_quiet {
        let cap = usable.wrapping_mul(2) / 3;
        if stored.wrapping_add(2) > cap {
            return Ok(None);
        }
        let limit = cap.wrapping_sub(stored).wrapping_sub(1);
        if kf as u64 >= limit || content.wrapping_sub(gap).wrapping_add(frags) >= limit {
            return Ok(None);
        }
    }
    let head = load_u16_be(page, low.wrapping_add(1)) as u64;
    if head == 0 {
        let (plan, _) = ne_free_plan_of(
            low,
            usable,
            content,
            low.wrapping_add(1),
            begin,
            begin.wrapping_add(stored),
            0,
            frags,
            0,
        )?;
        return Ok(Some(plan));
    }
    let max_cur = usable.wrapping_sub(4);
    if head <= content || head > max_cur {
        return Err(Error::Corrupt);
    }
    let (mut link, mut link_sz, mut after, mut after_sz, mut after_nxt) =
        (low.wrapping_add(1), 0u64, 0u64, 0u64, 0u64);
    let mut cur = head;
    if hints.len() == 16 {
        let h_start = fb_hint16_pick(hints, begin, usable);
        if h_start >= head && h_start <= max_cur {
            let (hnxt, hsz) = ne_fb_pair(page, h_start);
            if hsz < 4 {
                return Err(Error::Corrupt);
            }
            let hend = h_start.wrapping_add(hsz);
            if hnxt == 0 {
                if hend > usable {
                    return Err(Error::Corrupt);
                }
                link = h_start;
                link_sz = hsz;
                cur = 0;
            } else {
                if hnxt < hend || hnxt > max_cur {
                    return Err(Error::Corrupt);
                }
                link = h_start;
                link_sz = hsz;
                cur = hnxt;
            }
        }
    }
    while cur != 0 && cur < begin {
        let (nxt, sz) = ne_fb_pair(page, cur);
        if sz < 4 {
            return Err(Error::Corrupt);
        }
        let end_c = cur.wrapping_add(sz);
        if nxt == 0 {
            if end_c > usable {
                return Err(Error::Corrupt);
            }
            link = cur;
            link_sz = sz;
            cur = 0;
            break;
        }
        if nxt < end_c || nxt > max_cur {
            return Err(Error::Corrupt);
        }
        link = cur;
        link_sz = sz;
        cur = nxt;
    }
    if cur != 0 {
        let (nxt, sz) = ne_fb_pair(page, cur);
        if sz < 4 || sz > usable.wrapping_sub(cur) {
            return Err(Error::Corrupt);
        }
        if nxt != 0 && (nxt < cur.wrapping_add(sz) || nxt > max_cur) {
            return Err(Error::Corrupt);
        }
        after = cur;
        after_sz = sz;
        after_nxt = nxt;
    }
    let plan = ne_merge_free(
        low, usable, content, frags, begin, stored, link, link_sz, after, after_sz, after_nxt,
    )?
    .plan;
    if link > low.wrapping_add(1) {
        *out_link = link as u32;
    }
    Ok(Some(plan))
}

/// Cold-path leaf remove check when `known_free` is unavailable: walks the full
/// chain (for non-root pages), writes the post-remove exact free-byte count to
/// `out_free` whenever known, and seeds `out_seed` (with `out_seeded = true`)
/// with valid pre-remove freeblock-offset hints (caller applies `fb_hint16_after_remove`).
#[cold]
pub fn slab_check_remove_uncached(
    page: &[u8],
    id: PageId,
    g: Geometry,
    spec: &TreeSpec,
    node: Node,
    slot: u32,
    begin: u64,
    stored: u64,
    out_free: &mut Option<u32>,
    out_seed: &mut [u16; 16],
    out_seeded: &mut bool,
) -> Result<Option<FreePlan>, Error> {
    *out_free = None;
    *out_seeded = false;
    let (low, usable, width) = (page_header_off(id.raw), g.usable, ne_width(node.kind));
    if low.wrapping_add(width) > usable
        || usable > page.len() as u64
        || usable > MAX_PAGE_SIZE
        || slot >= node.count
    {
        return Err(Error::Corrupt);
    }
    let (count, content) = (node.count as u64, node.content as u64);
    if begin < content || stored < 4 || stored > usable || begin > usable.wrapping_sub(stored) {
        return Err(Error::Corrupt);
    }
    if count == 1 {
        let site = if spec.root == id {
            NodeSite::Root(id)
        } else {
            NodeSite::Child
        };
        if !count_ok(site, node.kind, 0)
            || (matches!(node.kind, NodeKind::TableBranch)
                && !matches!(spec.kind, TreeKind::Schema))
        {
            return Ok(None);
        }
    }
    let check_quiet = id != spec.root;
    let mut limit = u64::MAX;
    if check_quiet {
        let cap = usable.wrapping_mul(2) / 3;
        if stored.wrapping_add(2) > cap {
            return Ok(None);
        }
        limit = cap.wrapping_sub(stored).wrapping_sub(1);
    }
    let gap = low.wrapping_add(width).wrapping_add(count << 1u64);
    if content < gap {
        return Err(Error::Corrupt);
    }
    let (frags, head) = (
        page[low.wrapping_add(7) as usize] as u64,
        load_u16_be(page, low.wrapping_add(1)) as u64,
    );
    let mut free = content.wrapping_sub(gap).wrapping_add(frags);
    if check_quiet && free >= limit {
        return Ok(None);
    }
    *out_seed = [0; 16];
    if head == 0 {
        let (plan, _) = ne_free_plan_of(
            low,
            usable,
            content,
            low.wrapping_add(1),
            begin,
            begin.wrapping_add(stored),
            0,
            frags,
            0,
        )?;
        *out_free = Some(
            (if count == 1 {
                usable.wrapping_sub(low).wrapping_sub(width)
            } else {
                free.wrapping_add(stored).wrapping_add(2)
            }) as u32,
        );
        if count > 1 && plan.size != 0 {
            *out_seeded = true;
        }
        return Ok(Some(plan));
    }
    let max_cur = usable.wrapping_sub(4);
    if head <= content || head > max_cur {
        return Err(Error::Corrupt);
    }
    let (mut link, mut link_sz, mut after, mut after_sz, mut after_nxt) =
        (low.wrapping_add(1), 0u64, 0u64, 0u64, 0u64);
    let mut cur = head;
    while cur != 0 && cur < begin {
        let (nxt, sz) = ne_fb_pair(page, cur);
        if sz < 4 || sz > usable.wrapping_sub(cur) {
            return Err(Error::Corrupt);
        }
        if nxt != 0 && (nxt < cur.wrapping_add(sz) || nxt > max_cur) {
            return Err(Error::Corrupt);
        }
        free = free.wrapping_add(sz);
        if check_quiet && free >= limit {
            return Ok(None);
        }
        fb_hint16_seed_rec(out_seed, usable, cur);
        link = cur;
        link_sz = sz;
        cur = nxt;
    }
    if cur != 0 {
        let (nxt, sz) = ne_fb_pair(page, cur);
        if sz < 4 || sz > usable.wrapping_sub(cur) {
            return Err(Error::Corrupt);
        }
        if nxt != 0 && (nxt < cur.wrapping_add(sz) || nxt > max_cur) {
            return Err(Error::Corrupt);
        }
        fb_hint16_seed_rec(out_seed, usable, cur);
        after = cur;
        after_sz = sz;
        after_nxt = nxt;
        free = free.wrapping_add(sz);
    }
    let plan = ne_merge_free(
        low, usable, content, frags, begin, stored, link, link_sz, after, after_sz, after_nxt,
    )?
    .plan;
    if check_quiet {
        if free >= limit {
            return Ok(None);
        }
        let mut tail = after_nxt;
        while tail != 0 {
            let (nxt, sz) = ne_fb_pair(page, tail);
            if sz < 4 || sz > usable.wrapping_sub(tail) {
                return Err(Error::Corrupt);
            }
            if nxt != 0 && (nxt < tail.wrapping_add(sz) || nxt > max_cur) {
                return Err(Error::Corrupt);
            }
            free = free.wrapping_add(sz);
            if free >= limit {
                return Ok(None);
            }
            fb_hint16_seed_rec(out_seed, usable, tail);
            tail = nxt;
        }
        *out_free = Some(
            (if count == 1 {
                usable.wrapping_sub(low).wrapping_sub(width)
            } else {
                free.wrapping_add(stored).wrapping_add(2)
            }) as u32,
        );
    } else if after_nxt == 0 {
        *out_free = Some(
            (if count == 1 {
                usable.wrapping_sub(low).wrapping_sub(width)
            } else {
                free.wrapping_add(stored).wrapping_add(2)
            }) as u32,
        );
    }
    if (*out_free).is_some() && count > 1 && (plan.size != 0 || plan.after != 0) {
        *out_seeded = true;
    }
    Ok(Some(plan))
}

/// Fused single-walk validation of a leaf Remove and (for non-root pages) SQLite's
/// 2/3-free quiet threshold. When `known_free` is `.Some(f)` (already validated by
/// an earlier full walk of this exact frame version), the tail past `first` is
/// skipped. Writes the post-remove exact free-byte count into `out_free` whenever known.
pub fn slab_check_remove_counted(
    page: &[u8],
    id: PageId,
    g: Geometry,
    spec: &TreeSpec,
    node: Node,
    slot: u32,
    begin: u64,
    stored: u64,
    known_free: Option<u32>,
    out_free: &mut Option<u32>,
) -> Result<Option<FreePlan>, Error> {
    *out_free = None;
    if let Some(kf) = known_free {
        let mut link = 0u32;
        let fp = slab_check_remove_known(
            page,
            id,
            g,
            spec,
            node,
            slot,
            begin,
            stored,
            kf,
            &[],
            &mut link,
        )?;
        if fp.is_some() {
            let (low, width) = (page_header_off(id.raw), ne_width(node.kind));
            *out_free = Some(
                (if node.count == 1 {
                    g.usable - low - width
                } else {
                    kf as u64 + stored + 2
                }) as u32,
            );
        }
        return Ok(fp);
    }
    let mut seed = [0; 16];
    let mut seeded = false;
    slab_check_remove_uncached(
        page,
        id,
        g,
        spec,
        node,
        slot,
        begin,
        stored,
        out_free,
        &mut seed,
        &mut seeded,
    )
}

/// Validate a leaf Remove and (for non-root pages) SQLite's 2/3-free quiet
/// threshold in one freeblock walk. Returns .None when the leaf must rebalance.
pub fn slab_check_remove(
    page: &[u8],
    id: PageId,
    g: Geometry,
    spec: &TreeSpec,
    node: Node,
    slot: u32,
    begin: u64,
    stored: u64,
) -> Result<Option<FreePlan>, Error> {
    let mut f: Option<u32> = None;
    slab_check_remove_counted(page, id, g, spec, node, slot, begin, stored, None, &mut f)
}

#[derive(Clone, Copy, Debug)]
pub enum FitMode {
    Defrag,
    Gap,
    Freeblock,
    Both,
}

pub const SWAP_NOOP: u8 = 0;

pub const SWAP_SAME: u8 = 1;

pub const SWAP_DIRECT: u8 = 2;

pub const SWAP_REJECT: u8 = 3;

pub const SWAP_FALLBACK: u8 = 4;

#[derive(Clone, Copy, Debug)]
pub enum NeSelfFit {
    Other,
    Merged,
    Unmerged,
}

#[inline]
pub fn ne_set_alloc(plan: &mut FreePlan, ff: FirstFit, allow_small: bool, fit: NeSelfFit) {
    if matches!(ff, FirstFit::Split) {
        if !matches!(fit, NeSelfFit::Other) {
            plan.alloc_kind = plan_alloc_tag(PlanAlloc::SelfShrink);
        }
    } else if matches!(ff, FirstFit::Small) && allow_small {
        if matches!(fit, NeSelfFit::Unmerged) {
            plan.alloc_kind = plan_alloc_tag(PlanAlloc::SelfUnlink);
        }
    } else {
        plan.alloc_kind = plan_alloc_tag(PlanAlloc::Gap);
    }
}

/// Single owner of the `head == 0` in-place `.SelfUnlink` rule shared by
/// `slab_check_swap_into` and `fd_update_row`. Returns the updated
/// fragmented-byte count when a cell at `[begin, begin + old_len)` can be
/// rewritten in place as `new_len` bytes (0 to 3 bytes shorter, at least 4)
/// without touching the freeblock list, cell pointer, or content start;
/// requires `count > 1`, `begin > content`, `head == 0`, and
/// `frags <= MAX_FRAG_FAST`.
#[inline(always)]
pub fn slab_shrink_in_place_frags(
    page: &[u8],
    low: u64,
    usable: u64,
    count: u64,
    content: u64,
    begin: u64,
    old_len: u64,
    new_len: u64,
) -> Option<u8> {
    if count <= 1 || new_len < 4 || new_len > old_len || old_len - new_len >= 4 {
        return None;
    }
    if usable > MAX_PAGE_SIZE
        || low + 8 > usable
        || usable > page.len() as u64
        || content < low + 8
        || begin <= content
        || old_len > usable
        || begin > usable - old_len
    {
        return None;
    }
    if load_u16_be(page, low + 1) != 0 {
        return None;
    }
    let frags = page[(low + 7) as usize] as u64;
    if frags > MAX_FRAG_FAST {
        return None;
    }
    Some((frags + (old_len - new_len)) as u8)
}

/// Fused swap check writing its 20-byte `FreePlan` (including fused self/gap allocation hint)
/// into `out_fp` and returning a compact `SWAP_*` tag to avoid a 48-byte `SlabCheck` sret copy.
pub fn slab_check_swap_into(
    page: &[u8],
    low: u64,
    usable: u64,
    width: u64,
    count: u64,
    content: u64,
    begin: u64,
    old_len: u64,
    src: CellSrc,
    data: &[u8],
    cell_len: u64,
    out_fp: &mut FreePlan,
) -> Result<u8, Error> {
    if usable > MAX_PAGE_SIZE
        || count > 0xffff
        || low > usable
        || width > usable.wrapping_sub(low)
        || cell_len > usable
    {
        return Err(Error::Corrupt);
    }
    let gap = low.wrapping_add(width).wrapping_add(count << 1);
    if low.wrapping_add(width) > usable
        || usable > page.len() as u64
        || low.wrapping_add(8) > usable
        || content < gap
        || content > usable
        || begin < content
        || old_len < 4
        || old_len > usable
        || begin > usable.wrapping_sub(old_len)
        || (matches!(src, CellSrc::Raw) && data.len() as u64 > usable.wrapping_sub(begin))
    {
        return Err(Error::Corrupt);
    }
    let nbyte = cell_len.max(4u64);
    if nbyte == old_len && cell_len == nbyte {
        return Ok(if ne_cell_eq(page, begin, src, data) {
            SWAP_NOOP
        } else {
            SWAP_SAME
        });
    }
    let (frags, head) = (
        page[low.wrapping_add(7) as usize] as u64,
        load_u16_be(page, low.wrapping_add(1)) as u64,
    );
    if frags > MAX_FRAG_BYTES {
        return Err(Error::Corrupt);
    }
    let end = begin.wrapping_add(old_len);
    let max_pc = if nbyte <= usable {
        usable.wrapping_sub(nbyte)
    } else {
        0
    };
    if head == 0 {
        let (mut plan, _) = ne_free_plan_of(
            low,
            usable,
            content,
            low.wrapping_add(1),
            begin,
            end,
            0,
            frags,
            0,
        )?;
        if count == 1 {
            if low.wrapping_add(width).wrapping_add(2).wrapping_add(nbyte) <= usable {
                *out_fp = plan;
                return Ok(SWAP_DIRECT);
            }
            return Ok(SWAP_REJECT);
        }
        if plan.size == 0 {
            if end.wrapping_sub(gap).wrapping_add(frags) < nbyte {
                return Ok(SWAP_REJECT);
            }
            if end >= nbyte && gap <= end.wrapping_sub(nbyte) {
                plan.alloc_kind = plan_alloc_tag(PlanAlloc::Gap);
                *out_fp = plan;
                return Ok(SWAP_DIRECT);
            }
            return Ok(SWAP_FALLBACK);
        }
        if slab_shrink_in_place_frags(page, low, usable, count, content, begin, old_len, nbyte)
            .is_some()
        {
            plan.alloc_kind = plan_alloc_tag(PlanAlloc::SelfUnlink);
            *out_fp = plan;
            return Ok(SWAP_DIRECT);
        }
        if content
            .wrapping_sub(gap)
            .wrapping_add(frags)
            .wrapping_add(old_len)
            < nbyte
        {
            return Ok(SWAP_REJECT);
        }
        let can_gap = content >= nbyte && gap <= content.wrapping_sub(nbyte);
        let ff = ne_ff_step(FirstFit::NoFit, begin, old_len, nbyte, max_pc);
        if can_gap || matches!(ff, FirstFit::Split) {
            ne_set_alloc(&mut plan, ff, false, NeSelfFit::Unmerged);
            *out_fp = plan;
            return Ok(SWAP_DIRECT);
        }
        return Ok(SWAP_FALLBACK);
    }
    let w = ne_free_walk_ff(
        page, low, usable, content, frags, head, begin, old_len, nbyte, max_pc,
    )?;
    let mut plan = w.merge.plan;
    if count == 1 {
        if low.wrapping_add(width).wrapping_add(2).wrapping_add(nbyte) <= usable {
            *out_fp = plan;
            return Ok(SWAP_DIRECT);
        }
        return Ok(SWAP_REJECT);
    }
    let top = w.merge.top as u64;
    let can_gap = top >= nbyte && gap <= top.wrapping_sub(nbyte);
    let allow_small = frags.wrapping_sub(w.merge.nfrag as u64) <= MAX_FRAG_FAST;
    let self_fit = if !w.ff_self {
        NeSelfFit::Other
    } else if w.merge.link_merged {
        NeSelfFit::Merged
    } else {
        NeSelfFit::Unmerged
    };
    let mut ff = w.ff;
    let mut total = content
        .wrapping_sub(gap)
        .wrapping_add(frags)
        .wrapping_add(w.free_sum as u64)
        .wrapping_add(old_len);
    let max_seen = usable >> 2;
    let (mut tail, mut prev, mut seen, mut past) = (
        w.after_nxt as u64,
        w.prev as u64,
        w.seen as u64,
        w.merge.after_kept,
    );
    loop {
        if total >= nbyte {
            if ne_ff_fits(ff, allow_small) {
                ne_set_alloc(&mut plan, ff, allow_small, self_fit);
                *out_fp = plan;
                return Ok(SWAP_DIRECT);
            }
            if matches!(ff, FirstFit::Small) || (past && prev > max_pc) {
                if can_gap {
                    plan.alloc_kind = plan_alloc_tag(PlanAlloc::Gap);
                    *out_fp = plan;
                    return Ok(SWAP_DIRECT);
                }
                return Ok(SWAP_FALLBACK);
            }
        }
        if tail == 0 {
            break;
        }
        let (nxt, sz) = ne_fb_step(page, tail, prev, usable, &mut seen, max_seen)?;
        total = total.wrapping_add(sz);
        ff = ne_ff_step(ff, tail, sz, nbyte, max_pc);
        prev = tail;
        tail = nxt;
        past = true;
    }
    if total < nbyte {
        Ok(SWAP_REJECT)
    } else if can_gap || ne_ff_fits(ff, allow_small) {
        ne_set_alloc(&mut plan, ff, allow_small, self_fit);
        *out_fp = plan;
        Ok(SWAP_DIRECT)
    } else {
        Ok(SWAP_FALLBACK)
    }
}

/// Fused swap check for an already-decoded wholly local cell (`begin`, `old_len`).
/// Avoids re-decoding `ne_span` and returning a 96-byte `SlabFree` struct, and tracks
/// exact first-fit slack so `frags > 57` still takes a `>= nbyte + 4` freeblock directly.
pub fn slab_check_swap_known(
    page: &[u8],
    low: u64,
    usable: u64,
    width: u64,
    count: u64,
    content: u64,
    begin: u64,
    old_len: u64,
    src: CellSrc,
    data: &[u8],
    cell_len: u64,
) -> Result<SlabCheck, Error> {
    let mut fp = empty_free_plan();
    let k = slab_check_swap_into(
        page, low, usable, width, count, content, begin, old_len, src, data, cell_len, &mut fp,
    )?;
    if k == SWAP_NOOP {
        Ok(SlabCheck::Noop)
    } else if k == SWAP_SAME {
        Ok(SlabCheck::Direct(begin, true, empty_free_plan()))
    } else if k == SWAP_DIRECT {
        Ok(SlabCheck::Direct(begin, false, fp))
    } else if k == SWAP_REJECT {
        Ok(SlabCheck::Reject)
    } else {
        Ok(SlabCheck::Fallback)
    }
}

/// Walk the freeblock tail from (cur, prev) until Direct, Reject or Fallback is proved.
pub fn ne_scan_fit(
    page: &[u8],
    usable: u64,
    nbyte: u64,
    need: u64,
    mode: FitMode,
    sf: SlabFree,
    free0: u64,
    max0: u64,
    begin: u64,
) -> Result<SlabCheck, Error> {
    let can_gap = matches!(mode, FitMode::Gap | FitMode::Both);
    let can_fb = matches!(mode, FitMode::Freeblock | FitMode::Both);
    let max_pc = if nbyte <= usable { usable - nbyte } else { 0 };
    let max_seen = usable >> 2;
    let (mut cur, mut prev, mut seen, mut free, mut max_fb, mut past) =
        (sf.cur, sf.prev, sf.seen, free0, max0, sf.after_kept);
    loop {
        if free >= need {
            if can_fb && max_fb >= nbyte {
                return Ok(SlabCheck::Direct(begin, false, sf.plan));
            }
            if past && prev > max_pc {
                return Ok(if can_gap {
                    SlabCheck::Direct(begin, false, sf.plan)
                } else {
                    SlabCheck::Fallback
                });
            }
            if matches!(mode, FitMode::Defrag) {
                return Ok(SlabCheck::Fallback);
            }
        }
        if cur == 0 {
            break;
        }
        let (nxt, sz) = ne_fb_step(page, cur, prev, usable, &mut seen, max_seen)?;
        free += sz;
        if sz > max_fb {
            max_fb = sz;
        }
        prev = cur;
        cur = nxt;
        past = true;
    }
    if free < need {
        Ok(SlabCheck::Reject)
    } else if can_gap || (can_fb && max_fb >= nbyte) {
        Ok(SlabCheck::Direct(begin, false, sf.plan))
    } else {
        Ok(SlabCheck::Fallback)
    }
}

/// Direct full-repack defragmentation outcome for `tr_defrag_patch`.
#[derive(Clone, Copy, Debug)]
pub enum DefragPlan {
    Packed,
    NoRoom,
    Slide,
}

#[cold]
pub fn ne_repack_end_slow(
    page: &[u8],
    low: u64,
    usable: u64,
    is_table_leaf: bool,
    max_local: u64,
    pc: u64,
) -> Result<u64, Error> {
    if is_table_leaf {
        let (total, p1) = page_varint(page, pc);
        if p1 != 0 && total != 0 && total <= max_local {
            let (_, body) = page_varint(page, p1);
            if body != 0 {
                let stop = body + total;
                let last = if pc + 4 > stop { pc + 4 } else { stop };
                if last <= usable {
                    return Ok(last);
                }
            }
        }
    }
    let (_, stop, _) = ne_span(&page[low as usize..usable as usize], low, pc, usable)?;
    Ok(stop)
}

/// Stored cell end offset (including 4-byte minimum padding) for a table-leaf cell at `pc`.
/// Falls back to `ne_repack_end_slow` on multi-byte lengths, wide rowids, overflow, or non-table-leaf nodes.
#[inline(always)]
pub fn ne_repack_end(
    page: &[u8],
    low: u64,
    usable: u64,
    is_table_leaf: bool,
    max_local: u64,
    pc: u64,
) -> Result<u64, Error> {
    if is_table_leaf
        && usable >= 4
        && usable <= MAX_PAGE_SIZE
        && pc <= usable.wrapping_sub(4)
        && max_local >= 127
    {
        let w = load_u32_be(page, pc);
        let b0 = (w >> 24) as u64;
        if b0 != 0 && b0 < 0x80 && (w & 0x0080_8080) != 0x0080_8080 {
            let s1 = (w >> 23) & 1;
            let s2 = (w >> 15) & 1;
            let stop = pc
                .wrapping_add(2)
                .wrapping_add(s1 as u64)
                .wrapping_add((s1 & s2) as u64)
                .wrapping_add(b0);
            let last = if pc.wrapping_add(4) > stop {
                pc.wrapping_add(4)
            } else {
                stop
            };
            if last <= usable {
                return Ok(last);
            }
        }
    }
    ne_repack_end_slow(page, low, usable, is_table_leaf, max_local, pc)
}

/// Repack a full-defragment Insert/Swap directly from `page[low..usable]` into `out`
/// (reusing `out`'s buffer with zero heap allocation and coalesced contiguous copies),
/// producing bytes identical to `ne_defragment` + `ne_place` + `ne_insert_slot`.
/// Returns `.Slide` when SQLite's <=2-freeblock fast slide applies (or `count == 1`),
/// so the caller delegates to `plan_node`.
pub fn plan_defrag_image(
    page: &[u8],
    id: PageId,
    g: Geometry,
    node: Node,
    edit: LocalEdit,
    src: CellSrc,
    data: &[u8],
    out: &mut Bytes,
) -> Result<DefragPlan, Error> {
    let (low, usable, width) = (page_header_off(id.raw), g.usable, ne_width(node.kind));
    if usable > MAX_PAGE_SIZE
        || low.wrapping_add(width) > usable
        || usable > page.len() as u64
        || data.is_empty()
        || data.len() as u64 > usable
        || node.count > 0xffff
    {
        return Err(Error::Corrupt);
    }
    let (slot, drops) = match edit {
        LocalEdit::Insert(s) => {
            if s > node.count {
                return Err(Error::Corrupt);
            }
            (s as u64, false)
        }
        LocalEdit::Swap(s) => {
            if s >= node.count {
                return Err(Error::Corrupt);
            }
            (s as u64, true)
        }
        LocalEdit::Remove(_) => return Ok(DefragPlan::Slide),
    };
    let (count, content) = (node.count as u64, node.content as u64);
    if drops && count <= 1 {
        return Ok(DefragPlan::Slide);
    }
    let cell_len = cell_src_len(src, data);
    let nbyte = cell_len.max(4u64);
    let gap = low
        .wrapping_add(width)
        .wrapping_add(2u64.wrapping_mul(count));
    if content < gap {
        return Err(Error::Corrupt);
    }
    let frags = page[low.wrapping_add(7) as usize] as u64;
    let head = load_u16_be(page, low.wrapping_add(1)) as u64;
    let max_seen = usable >> 2;
    let mut start = content;
    let mut nfree = content.wrapping_sub(gap).wrapping_add(frags);
    let mut frags_after = frags;
    let mut ff: FirstFit = FirstFit::NoFit;
    let max_pc = if nbyte <= usable {
        usable.wrapping_sub(nbyte)
    } else {
        0
    };
    let first = if drops { gap.wrapping_sub(2) } else { gap };
    let (mut cur, mut prev, mut seen) = (head, low.wrapping_add(1), 0u64);
    let (mut fb_absorbed, mut fb_added) = (0u64, 0u64);
    let (mut m_first, mut m_size, mut m_after) = (0u64, 0u64, 0u64);
    let (mut m_link_merged, mut m_after_kept) = (false, false);
    if drops {
        let begin = load_u16_be(
            page,
            (node.first as u64).wrapping_add(2u64.wrapping_mul(slot)),
        ) as u64;
        if begin < content || begin >= usable {
            return Err(Error::Corrupt);
        }
        let is_tl = matches!(node.kind, NodeKind::TableLeaf);
        let max_loc = if usable >= 35 {
            usable.wrapping_sub(35)
        } else {
            0
        };
        let old_len = ne_repack_end(page, low, usable, is_tl, max_loc, begin)?.wrapping_sub(begin);
        let w = ne_free_walk_ff(
            page, low, usable, content, frags, head, begin, old_len, nbyte, max_pc,
        )?;
        nfree = nfree.wrapping_add((w.free_sum as u64).wrapping_add(old_len).wrapping_add(2));
        frags_after = frags.wrapping_sub(w.merge.nfrag as u64);
        start = w.merge.top as u64;
        ff = w.ff;
        cur = w.after_nxt as u64;
        prev = w.prev as u64;
        seen = w.seen as u64;
        m_first = w.merge.plan.first as u64;
        m_size = w.merge.plan.size as u64;
        m_after = w.after as u64;
        m_link_merged = w.merge.link_merged;
        m_after_kept = w.merge.after_kept;
        if m_after != 0 && !m_after_kept {
            fb_absorbed = fb_absorbed.wrapping_add(1);
        }
        if m_link_merged {
            fb_absorbed = fb_absorbed.wrapping_add(1);
        }
        if m_size != 0 {
            fb_added = 1;
        }
    }
    while cur != 0 {
        let (nxt, sz) = ne_fb_step(page, cur, prev, usable, &mut seen, max_seen)?;
        nfree = nfree.wrapping_add(sz);
        ff = ne_ff_step(ff, cur, sz, nbyte, max_pc);
        prev = cur;
        cur = nxt;
    }
    let fb_after = seen.wrapping_sub(fb_absorbed).wrapping_add(fb_added);
    if nfree < nbyte.wrapping_add(2) {
        return Ok(DefragPlan::NoRoom);
    }
    if start >= nbyte && first.wrapping_add(2) <= start.wrapping_sub(nbyte) {
        return Ok(DefragPlan::Slide);
    }
    if ne_ff_fits(ff, frags_after <= MAX_FRAG_FAST) {
        return Ok(DefragPlan::Slide);
    }
    let spare = nfree.wrapping_sub(nbyte.wrapping_add(2));
    let nmax = if spare < 4 { spare } else { 4 };
    if frags_after <= nmax && fb_after >= 1 && fb_after <= 2 {
        let (mut f1, mut sz1, mut f2, mut sz2, mut fc) = (0u64, 0u64, 0u64, 0u64, 0u64);
        let mut inserted = m_size == 0;
        let mut c = head;
        let mut ok_slide = true;
        while c != 0 {
            let (nxt, sz) = ne_fb_pair(page, c);
            if !inserted && m_first < c {
                if fc == 0 {
                    f1 = m_first;
                    sz1 = m_size;
                } else if fc == 1 {
                    f2 = m_first;
                    sz2 = m_size;
                } else {
                    ok_slide = false;
                    break;
                }
                fc = fc.wrapping_add(1);
                inserted = true;
            }
            let skip = (drops && m_link_merged && c == m_first)
                || (drops && m_after != 0 && !m_after_kept && c == m_after);
            if !skip {
                if fc == 0 {
                    f1 = c;
                    sz1 = sz;
                } else if fc == 1 {
                    f2 = c;
                    sz2 = sz;
                } else {
                    ok_slide = false;
                    break;
                }
                fc = fc.wrapping_add(1);
            }
            c = nxt;
        }
        if ok_slide && !inserted {
            if fc == 0 {
                f1 = m_first;
                sz1 = m_size;
            } else if fc == 1 {
                f2 = m_first;
                sz2 = m_size;
            } else {
                ok_slide = false;
            }
            fc = fc.wrapping_add(1);
        }
        if ok_slide && fc == fb_after && f1 != 0 && f1 <= usable.wrapping_sub(4) && start < f1 {
            let bounds_ok = if f2 != 0 {
                f2 <= usable.wrapping_sub(4)
                    && f1.wrapping_add(sz1) <= f2
                    && f2.wrapping_add(sz2) <= usable
            } else {
                f1.wrapping_add(sz1) <= usable
            };
            if bounds_ok {
                let sz = if f2 != 0 { sz1.wrapping_add(sz2) } else { sz1 };
                let brk = start.wrapping_add(sz);
                if brk >= first
                    && frags_after.wrapping_add(brk) >= first
                    && frags_after.wrapping_add(brk).wrapping_sub(first) == nfree
                    && brk >= nbyte
                {
                    let at = brk.wrapping_sub(nbyte);
                    let left = if drops { count.wrapping_sub(1) } else { count };
                    let mut z = width.wrapping_add(2u64.wrapping_mul(left.wrapping_add(1)));
                    if at >= low && z <= at.wrapping_sub(low) {
                        let need = usable.wrapping_sub(low);
                        if (out.len() as u64) < need {
                            out.resize(need as usize, 0);
                        } else if out.len() as u64 > need {
                            out.truncate(need as usize);
                        }
                        let dst = &mut out[..need as usize];
                        let _ = copy_into(
                            &mut dst[..width as usize],
                            &page[low as usize..low.wrapping_add(width) as usize],
                        );
                        store_u16_be(dst, 1, 0);
                        dst[7] = frags_after as u8;
                        let mut tail = f1.wrapping_add(sz1);
                        if f2 != 0 {
                            let mid_len = f2.wrapping_sub(tail);
                            if mid_len != 0 {
                                let _ = copy_into(
                                    &mut dst[tail.wrapping_add(sz2).wrapping_sub(low) as usize
                                        ..tail
                                            .wrapping_add(sz2)
                                            .wrapping_sub(low)
                                            .wrapping_add(mid_len)
                                            as usize],
                                    &page[tail as usize..tail.wrapping_add(mid_len) as usize],
                                );
                            }
                            tail = f2.wrapping_add(sz2);
                        }
                        let tail_len = usable.wrapping_sub(tail);
                        if tail_len != 0 {
                            let _ = copy_into(
                                &mut dst[tail.wrapping_sub(low) as usize
                                    ..tail.wrapping_sub(low).wrapping_add(tail_len) as usize],
                                &page[tail as usize..tail.wrapping_add(tail_len) as usize],
                            );
                        }
                        let top_len = f1.wrapping_sub(start);
                        if top_len != 0 {
                            let _ = copy_into(
                                &mut dst[brk.wrapping_sub(low) as usize
                                    ..brk.wrapping_sub(low).wrapping_add(top_len) as usize],
                                &page[start as usize..start.wrapping_add(top_len) as usize],
                            );
                        }
                        let dir = low.wrapping_add(width);
                        let mut out_i = 0u64;
                        for i in 0..count {
                            if drops && i == slot {
                                continue;
                            }
                            if out_i == slot {
                                out_i = out_i.wrapping_add(1);
                            }
                            let pc = load_u16_be(page, dir.wrapping_add(i << 1)) as u64;
                            if pc < start || pc > usable.wrapping_sub(4) {
                                return Ok(DefragPlan::Slide);
                            }
                            let npc = if pc < f1 {
                                pc.wrapping_add(sz)
                            } else if f2 != 0 && pc < f2 {
                                pc.wrapping_add(sz2)
                            } else {
                                pc
                            };
                            if npc > usable.wrapping_sub(4) {
                                return Ok(DefragPlan::Slide);
                            }
                            store_u16_be(dst, width.wrapping_add(out_i << 1), npc as u16);
                            out_i = out_i.wrapping_add(1);
                        }
                        let zend = at.wrapping_sub(low);
                        while z.wrapping_add(8) <= zend {
                            store_u64_le(dst, z, 0);
                            z = z.wrapping_add(8);
                        }
                        while z < zend {
                            dst[z as usize] = 0;
                            z = z.wrapping_add(1);
                        }
                        slab_write_cell_slice(dst, at.wrapping_sub(low), src, data, cell_len);
                        store_u16_be(dst, width.wrapping_add(slot << 1), at as u16);
                        store_u16_be(dst, 3, left.wrapping_add(1) as u16);
                        store_u16_be(dst, 5, (if at == MAX_PAGE_SIZE { 0u64 } else { at }) as u16);
                        return Ok(DefragPlan::Packed);
                    }
                }
            }
        }
        return Ok(DefragPlan::Slide);
    }
    let need = usable.wrapping_sub(low);
    if (out.len() as u64) < need {
        out.resize(need as usize, 0);
    } else if out.len() as u64 > need {
        out.truncate(need as usize);
    }
    let dst = &mut out[..need as usize];
    let _ = copy_into(
        &mut dst[..width as usize],
        &page[low as usize..low.wrapping_add(width) as usize],
    );
    store_u16_be(dst, 1, 0);
    dst[7] = 0;
    let left = if drops { count.wrapping_sub(1) } else { count };
    let is_tl = matches!(node.kind, NodeKind::TableLeaf);
    let max_loc = if usable >= 35 {
        usable.wrapping_sub(35)
    } else {
        0
    };
    let (mut brk, mut run_src, mut run_len) = (usable, 0u64, 0u64);
    let (bytes, dir, max_pc_cell) = (
        &page[..usable as usize],
        low.wrapping_add(width),
        usable.wrapping_sub(4),
    );
    for i in 0..count {
        if drops && i == slot {
            continue;
        }
        let out_slot = if !drops && i >= slot {
            i.wrapping_add(1)
        } else {
            i
        };
        let pc = load_u16_be(bytes, dir.wrapping_add(i << 1)) as u64;
        if pc < start || pc > max_pc_cell {
            return Err(Error::Corrupt);
        }
        let stop = ne_repack_end(bytes, low, usable, is_tl, max_loc, pc)?;
        let size = stop.wrapping_sub(pc);
        if size > brk || brk.wrapping_sub(size) < start {
            return Err(Error::Corrupt);
        }
        brk = brk.wrapping_sub(size);
        store_u16_be(dst, width.wrapping_add(out_slot << 1), brk as u16);
        if run_len != 0 && stop == run_src {
            run_src = pc;
            run_len = run_len.wrapping_add(size);
        } else {
            if run_len != 0 {
                let o = brk.wrapping_add(size).wrapping_sub(low);
                let _ = copy_into(
                    &mut dst[o as usize..o.wrapping_add(run_len) as usize],
                    &bytes[run_src as usize..run_src.wrapping_add(run_len) as usize],
                );
            }
            run_src = pc;
            run_len = size;
        }
    }
    if run_len != 0 {
        let o = brk.wrapping_sub(low);
        let _ = copy_into(
            &mut dst[o as usize..o.wrapping_add(run_len) as usize],
            &page[run_src as usize..run_src.wrapping_add(run_len) as usize],
        );
    }
    if brk < first || brk.wrapping_sub(first) != nfree {
        return Err(Error::Corrupt);
    }
    let at = brk.wrapping_sub(nbyte);
    let (mut z, zend) = (
        width.wrapping_add(left.wrapping_add(1) << 1),
        at.wrapping_sub(low),
    );
    if z > zend {
        return Err(Error::Corrupt);
    }
    while z.wrapping_add(8) <= zend {
        store_u64_le(dst, z, 0);
        z = z.wrapping_add(8);
    }
    while z < zend {
        dst[z as usize] = 0;
        z = z.wrapping_add(1);
    }
    slab_write_cell_slice(dst, at.wrapping_sub(low), src, data, cell_len);
    store_u16_be(dst, width.wrapping_add(slot << 1), at as u16);
    store_u16_be(dst, 3, left.wrapping_add(1) as u16);
    store_u16_be(dst, 5, (if at == MAX_PAGE_SIZE { 0u64 } else { at }) as u16);
    Ok(DefragPlan::Packed)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlabAlloc {
    Gap,
    Unlink,
    Shrink,
}

/// Direct `node_alloc_proved` over a frame slab (caller already validated `base + usable <= b.len()`,
/// `low + width <= usable`, and `free >= nbyte + 2`). Uses single 32-bit loads for freeblock headers.
#[inline]
pub fn slab_alloc_proved(
    b: &mut Bytes,
    base: u64,
    low: u64,
    usable: u64,
    width: u64,
    count: u64,
    nbyte: u64,
) -> Result<u64, Error> {
    if usable > MAX_PAGE_SIZE
        || base > b.len() as u64
        || usable > (b.len() as u64).wrapping_sub(base)
        || low > usable
        || width > usable.wrapping_sub(low)
        || count > 0xffff
        || nbyte > usable
    {
        return Err(Error::Corrupt);
    }
    let gap = low
        .wrapping_add(width)
        .wrapping_add(2u64.wrapping_mul(count));
    let mut kind: SlabAlloc = SlabAlloc::Gap;
    let (mut at, mut w_pos, mut w_val, mut new_frags) = (0u64, 0u64, 0u64, 0u64);
    {
        let bv = &b[base as usize..base.wrapping_add(usable) as usize];
        let raw_top = load_u16_be(bv, low.wrapping_add(5)) as u64;
        let top = if raw_top != 0 {
            raw_top
        } else if usable == MAX_PAGE_SIZE {
            MAX_PAGE_SIZE
        } else {
            return Err(Error::Corrupt);
        };
        let head = load_u16_be(bv, low.wrapping_add(1)) as u64;
        if head != 0 && gap.wrapping_add(2) <= top {
            let max_pc = usable.wrapping_sub(nbyte);
            let mut link = low.wrapping_add(1);
            let mut pc = head;
            while pc <= max_pc {
                if pc < low || pc.wrapping_add(4) > usable {
                    return Err(Error::Corrupt);
                }
                let (after, size) = ne_fb_pair(bv, pc);
                if size >= nbyte {
                    let x = size.wrapping_sub(nbyte);
                    if x < 4 {
                        let frags = bv[low.wrapping_add(7) as usize] as u64;
                        if frags <= MAX_FRAG_FAST {
                            if pc <= gap {
                                return Err(Error::Corrupt);
                            }
                            kind = SlabAlloc::Unlink;
                            at = pc;
                            w_pos = link;
                            w_val = after;
                            new_frags = frags.wrapping_add(x);
                        }
                    } else {
                        let pos = pc.wrapping_add(x);
                        if pos > max_pc || pos <= gap {
                            return Err(Error::Corrupt);
                        }
                        kind = SlabAlloc::Shrink;
                        at = pos;
                        w_pos = pc;
                        w_val = (after << 16) | x;
                    }
                    break;
                }
                link = pc;
                if after <= link {
                    if after != 0 {
                        return Err(Error::Corrupt);
                    }
                    break;
                }
                pc = after;
            }
            if matches!(kind, SlabAlloc::Gap) && pc > max_pc && pc.wrapping_add(4) > usable {
                return Err(Error::Corrupt);
            }
        }
        if matches!(kind, SlabAlloc::Gap) {
            if gap.wrapping_add(2).wrapping_add(nbyte) > top {
                return Err(Error::Corrupt);
            }
            at = top.wrapping_sub(nbyte);
        }
    }
    let dst = &mut b[base as usize..base.wrapping_add(usable) as usize];
    match kind {
        SlabAlloc::Unlink => {
            store_u16_be(dst, w_pos, w_val as u16);
            dst[low.wrapping_add(7) as usize] = new_frags as u8;
        }
        SlabAlloc::Shrink => store_u32_be(dst, w_pos, w_val as u32),
        SlabAlloc::Gap => store_u16_be(
            dst,
            low.wrapping_add(5),
            (if at == MAX_PAGE_SIZE { 0u64 } else { at }) as u16,
        ),
    }
    Ok(at)
}

/// Decide before writable_known whether edit runs directly on the slab.
pub fn slab_check_edit(
    page: &[u8],
    id: PageId,
    g: Geometry,
    spec: &TreeSpec,
    node: Node,
    edit: LocalEdit,
    src: CellSrc,
    data: &[u8],
) -> Result<SlabCheck, Error> {
    let (low, usable, width) = (page_header_off(id.raw), g.usable, ne_width(node.kind));
    if usable > MAX_PAGE_SIZE
        || low > usable
        || width > usable.wrapping_sub(low)
        || usable > page.len() as u64
        || node.count > 0xffff
        || data.len() as u64 > usable
    {
        return Err(Error::Corrupt);
    }
    let (count, content) = (node.count as u64, node.content as u64);
    let cell_len = if matches!(edit, LocalEdit::Remove(_)) {
        0u64
    } else {
        cell_src_len(src, data)
    };
    let (gap, nbyte, frags) = (
        low.wrapping_add(width)
            .wrapping_add(2u64.wrapping_mul(count)),
        cell_len.max(4u64),
        page[low.wrapping_add(7) as usize] as u64,
    );
    if let LocalEdit::Insert(s) = edit {
        if s > node.count || data.is_empty() {
            return Err(Error::Corrupt);
        }
        let head = load_u16_be(page, low.wrapping_add(1)) as u64;
        let can_gap = nbyte <= content && gap.wrapping_add(2) <= content.wrapping_sub(nbyte);
        if head == 0 {
            return Ok(if can_gap {
                SlabCheck::DirectGap(content.wrapping_sub(nbyte), cell_len)
            } else if frags == 0 {
                SlabCheck::Reject
            } else {
                SlabCheck::Fallback
            });
        }
        if content < gap {
            return Err(Error::Corrupt);
        }
        let sf = SlabFree {
            top: content,
            nfrag: 0,
            merged: 0,
            max_fb: 0,
            free: 0,
            cur: head,
            prev: low.wrapping_add(1),
            seen: 0,
            after_kept: false,
            plan: empty_free_plan(),
        };
        let mode = match (
            can_gap,
            gap.wrapping_add(2) <= content && frags <= MAX_FRAG_FAST,
        ) {
            (true, true) => FitMode::Both,
            (true, false) => FitMode::Gap,
            (false, true) => FitMode::Freeblock,
            (false, false) => FitMode::Defrag,
        };
        return ne_scan_fit(
            page,
            usable,
            nbyte,
            nbyte.wrapping_add(2),
            mode,
            sf,
            content.wrapping_sub(gap).wrapping_add(frags),
            0,
            0,
        );
    }
    let (s, is_swap) = match edit {
        LocalEdit::Remove(s) => (s, false),
        LocalEdit::Swap(s) => (s, true),
        _ => return Err(Error::Corrupt),
    };
    if s >= node.count || (is_swap && data.is_empty()) {
        return Err(Error::Corrupt);
    }
    let site = if spec.root == id {
        NodeSite::Root(id)
    } else {
        NodeSite::Child
    };
    if !is_swap
        && count == 1
        && (!count_ok(site, node.kind, 0)
            || (matches!(node.kind, NodeKind::TableBranch)
                && !matches!(spec.kind, TreeKind::Schema)))
    {
        return Ok(SlabCheck::Reject);
    }
    let begin = be16(
        page,
        (node.first as u64).wrapping_add(2u64.wrapping_mul(s as u64)),
    )? as u64;
    if begin < content || begin >= usable {
        return Err(Error::Corrupt);
    }
    let (_, end, whole) = ne_span(&page[low as usize..usable as usize], low, begin, usable)?;
    let old_len = end.wrapping_sub(begin);
    if is_swap && whole && nbyte == old_len && cell_len == nbyte {
        return Ok(if ne_cell_eq(page, begin, src, data) {
            SlabCheck::Noop
        } else {
            SlabCheck::Direct(begin, true, empty_free_plan())
        });
    }
    let sf = ne_check_free(page, low, usable, gap, content, begin, old_len)?;
    if !is_swap {
        return Ok(SlabCheck::Direct(begin, false, sf.plan));
    }
    if count == 1 {
        return Ok(
            if low.wrapping_add(width).wrapping_add(2).wrapping_add(nbyte) <= usable {
                SlabCheck::Direct(begin, false, sf.plan)
            } else {
                SlabCheck::Reject
            },
        );
    }
    let mode = match (
        sf.top >= nbyte && gap <= sf.top.wrapping_sub(nbyte),
        frags.wrapping_sub(sf.nfrag) <= MAX_FRAG_FAST,
    ) {
        (true, true) => FitMode::Both,
        (true, false) => FitMode::Gap,
        (false, true) => FitMode::Freeblock,
        (false, false) => FitMode::Defrag,
    };
    ne_scan_fit(
        page,
        usable,
        nbyte,
        nbyte,
        mode,
        sf,
        sf.free.wrapping_add(old_len),
        sf.max_fb.max(sf.merged),
        begin,
    )
}

#[inline]
pub fn slab_write_cell(
    b: &mut Bytes,
    base: u64,
    at: u64,
    src: CellSrc,
    data: &[u8],
    cell_len: u64,
) {
    let nbyte = cell_len.max(4);
    let start = base + at;
    let dst = &mut b[start as usize..(start + nbyte) as usize];
    slab_write_cell_slice(dst, 0, src, data, cell_len);
}

/// Write a local table-leaf cell directly onto a frame slab from its raw payload
/// (varint len, varint rowid, payload, 4-byte minimum pad) and update the header.
#[inline(always)]
pub fn slice_put_varint(dst: &mut [u8], pos: u64, v: u64) -> u64 {
    if v < 0x80 {
        dst[pos as usize] = v as u8;
        return pos.wrapping_add(1);
    }
    if v < 0x4000 {
        store_u16_be(dst, pos, (((v >> 7u64) | 0x80) << 8u64 | (v & 0x7f)) as u16);
        return pos.wrapping_add(2);
    }
    if v < 0x20_0000 {
        dst[pos as usize] = ((v >> 14u64) | 0x80) as u8;
        dst[pos.wrapping_add(1) as usize] = (((v >> 7u64) & 0x7f) | 0x80) as u8;
        dst[pos.wrapping_add(2) as usize] = (v & 0x7f) as u8;
        return pos.wrapping_add(3);
    }
    let (buf, n) = encode_varint_wide(v);
    let _ = copy_into(
        &mut dst[pos as usize..pos.wrapping_add(n) as usize],
        &buf[..n as usize],
    );
    pos.wrapping_add(n)
}

#[inline(always)]
pub fn slab_write_cell_slice(dst: &mut [u8], at: u64, src: CellSrc, data: &[u8], cell_len: u64) {
    match src {
        CellSrc::Raw => copy_bytes_exact(
            &mut dst[at as usize..at.wrapping_add(data.len() as u64) as usize],
            data,
        ),
        CellSrc::Leaf(rowid) => {
            let p1 = slice_put_varint(dst, at, data.len() as u64);
            let p2 = slice_put_varint(dst, p1, rowid as u64);
            copy_bytes_exact(
                &mut dst[p2 as usize..p2.wrapping_add(data.len() as u64) as usize],
                data,
            );
        }
        CellSrc::Index => {
            let p1 = slice_put_varint(dst, at, data.len() as u64);
            copy_bytes_exact(
                &mut dst[p1 as usize..p1.wrapping_add(data.len() as u64) as usize],
                data,
            );
        }
    }
    let mut k = cell_len;
    while k < 4 {
        dst[at.wrapping_add(k) as usize] = 0;
        k = k.wrapping_add(1);
    }
}

#[inline(always)]
pub fn slab_append_leaf_sized(
    b: &mut Bytes,
    base: u64,
    low: u64,
    usable: u64,
    at: u64,
    gap: u64,
    count: u64,
    rowid: i64,
    payload: &[u8],
    cell_len: u64,
    nbyte: u64,
) -> Result<(), Error> {
    let total = payload.len() as u64;
    if usable > MAX_PAGE_SIZE
        || total == 0
        || total > usable
        || base > b.len() as u64
        || usable > (b.len() as u64).wrapping_sub(base)
        || low != 0
        || count > 0xffff
    {
        return Err(Error::Corrupt);
    }
    if nbyte < 4
        || cell_len > nbyte
        || nbyte > usable
        || at > usable.wrapping_sub(nbyte)
        || at < 10
        || gap < 8
        || gap > at.wrapping_sub(2)
    {
        return Err(Error::Corrupt);
    }
    let dst = &mut b[base as usize..base.wrapping_add(usable) as usize];
    slab_write_cell_slice(dst, at, CellSrc::Leaf(rowid), payload, cell_len);
    store_u16_be(dst, gap, at as u16);
    // `nbyte >= 4` and `at <= usable - nbyte <= MAX_PAGE_SIZE - 4`, so `at` fits in `u16` and is never 65536.
    store_u32_be(dst, 3, ((count << 16) | at) as u32);
    Ok(())
}

#[inline(always)]
pub fn slab_append_leaf(
    b: &mut Bytes,
    base: u64,
    low: u64,
    usable: u64,
    at: u64,
    gap: u64,
    count: u64,
    rowid: i64,
    payload: &[u8],
) -> Result<(), Error> {
    let cell_len = cell_src_len(CellSrc::Leaf(rowid), payload);
    let nbyte = cell_len.max(4);
    slab_append_leaf_sized(
        b, base, low, usable, at, gap, count, rowid, payload, cell_len, nbyte,
    )
}

/// Insert one cell into an unfragmented gap at `at`, shifting the directory tail.
pub fn slab_insert_gap(
    b: &mut Bytes,
    base: u64,
    low: u64,
    usable: u64,
    at: u64,
    width: u64,
    count: u64,
    slot: u64,
    cell_len: u64,
    src: CellSrc,
    data: &[u8],
) -> Result<(), Error> {
    if usable > MAX_PAGE_SIZE
        || low > usable
        || width > usable.wrapping_sub(low)
        || count >= 0xffff
        || slot > count
        || data.is_empty()
        || data.len() as u64 > usable
        || base > b.len() as u64
        || usable > (b.len() as u64).wrapping_sub(base)
        || cell_len != cell_src_len(src, data)
    {
        return Err(Error::Corrupt);
    }
    let nbyte = cell_len.max(4u64);
    let gap = low.wrapping_add(width).wrapping_add(count << 1);
    if nbyte > usable || at > usable.wrapping_sub(nbyte) || gap.wrapping_add(2) > at {
        return Err(Error::Corrupt);
    }
    let ptr = low.wrapping_add(width).wrapping_add(slot << 1);
    if slot < count {
        copy_within(
            b,
            base.wrapping_add(ptr).wrapping_add(2),
            base.wrapping_add(ptr),
            count.wrapping_sub(slot) << 1,
        );
    }
    let dst = &mut b[base as usize..base.wrapping_add(usable) as usize];
    slab_write_cell_slice(dst, at, src, data, cell_len);
    store_u16_be(dst, ptr, at as u16);
    store_u16_be(dst, low.wrapping_add(3), count.wrapping_add(1) as u16);
    store_u16_be(
        dst,
        low.wrapping_add(5),
        (if at == MAX_PAGE_SIZE { 0u64 } else { at }) as u16,
    );
    Ok(())
}

#[inline(always)]
pub fn slab_reset_empty_slice(dst: &mut [u8], low: u64, usable: u64) {
    store_u16_be(dst, low.wrapping_add(1), 0);
    store_u16_be(dst, low.wrapping_add(3), 0);
    dst[low.wrapping_add(7) as usize] = 0;
    store_u16_be(
        dst,
        low.wrapping_add(5),
        (if usable == MAX_PAGE_SIZE {
            0u64
        } else {
            usable
        }) as u16,
    );
}

#[inline]
pub fn slab_reset_empty(b: &mut Bytes, base: u64, low: u64, usable: u64) {
    let dst = &mut b[base as usize..(base + usable) as usize];
    slab_reset_empty_slice(dst, low, usable);
}

/// Apply a pre-validated Remove using its FreePlan (zero freeblock walks).
pub fn slab_remove(
    b: &mut Bytes,
    base: u64,
    low: u64,
    usable: u64,
    width: u64,
    count: u64,
    slot: u64,
    fp: FreePlan,
) -> Result<(), Error> {
    if usable > MAX_PAGE_SIZE
        || base > b.len() as u64
        || usable > (b.len() as u64).wrapping_sub(base)
        || low > usable
        || width > usable.wrapping_sub(low)
        || !free_plan_ok(fp, low, usable, b.len() as u64, base)
        || count == 0
        || count > 0xffff
        || slot >= count
        || low.wrapping_add(width).wrapping_add(count << 1) > usable
    {
        return Err(Error::Corrupt);
    }
    let left = count.wrapping_sub(1);
    {
        let dst = &mut b[base as usize..base.wrapping_add(usable) as usize];
        slab_apply_free_slice(dst, low, fp);
        if count == 1 {
            slab_reset_empty_slice(dst, low, usable);
            return Ok(());
        }
        store_u16_be(dst, low.wrapping_add(3), left as u16);
    }
    let ptr = low
        .wrapping_add(width)
        .wrapping_add(2u64.wrapping_mul(slot));
    let n = 2u64.wrapping_mul(left.wrapping_sub(slot));
    if n != 0 {
        copy_within(
            b,
            base.wrapping_add(ptr),
            base.wrapping_add(ptr).wrapping_add(2),
            n,
        );
    };
    Ok(())
}

/// Fused free + O(1) allocation when the newly freed block itself is reused (`SelfUnlink`/`SelfShrink`)
/// or allocation comes directly from the unallocated gap (`Gap`), avoiding both a second
/// freeblock-list walk and store-to-load forwarding stalls on the just-written header.
#[inline(always)]
pub fn slab_apply_free_slice(dst: &mut [u8], low: u64, fp: FreePlan) {
    if fp.write_frags {
        dst[low.wrapping_add(7) as usize] = fp.frags;
    }
    if fp.size == 0 {
        let end = fp.first as u64;
        store_u16_be(dst, low.wrapping_add(1), fp.after as u16);
        store_u16_be(
            dst,
            low.wrapping_add(5),
            (if end == MAX_PAGE_SIZE { 0u64 } else { end }) as u16,
        );
        return;
    }
    let (link, first) = (fp.link as u64, fp.first as u64);
    if first != link {
        store_u16_be(dst, link, fp.first as u16);
    }
    store_u32_be(dst, first, (fp.after << 16u32) | fp.size);
}

#[inline]
pub fn slab_free_and_alloc(
    b: &mut Bytes,
    base: u64,
    low: u64,
    usable: u64,
    width: u64,
    left: u64,
    nbyte: u64,
    fp: FreePlan,
) -> Result<u64, Error> {
    let kind = decode_plan_alloc(fp.alloc_kind)?;
    if usable > MAX_PAGE_SIZE
        || base > b.len() as u64
        || usable > (b.len() as u64).wrapping_sub(base)
        || low.wrapping_add(8) > usable
        || width > usable.wrapping_sub(low)
        || left > 0xffff
        || nbyte > usable
        || matches!(kind, PlanAlloc::Walk)
    {
        return Err(Error::Corrupt);
    }
    if fp.write_frags && fp.frags as u64 > MAX_FRAG_BYTES {
        return Err(Error::Corrupt);
    }
    let gap = low.wrapping_add(width).wrapping_add(left << 1);
    let dst = &mut b[base as usize..base.wrapping_add(usable) as usize];
    if matches!(kind, PlanAlloc::Gap) {
        if fp.size == 0 {
            let top = fp.first as u64;
            if top > usable || gap.wrapping_add(2).wrapping_add(nbyte) > top {
                return Err(Error::Corrupt);
            }
            let at = top.wrapping_sub(nbyte);
            if fp.write_frags {
                dst[low.wrapping_add(7) as usize] = fp.frags;
            }
            store_u16_be(dst, low.wrapping_add(1), fp.after as u16);
            store_u16_be(
                dst,
                low.wrapping_add(5),
                (if at == MAX_PAGE_SIZE { 0u64 } else { at }) as u16,
            );
            return Ok(at);
        }
        slab_apply_free_slice(dst, low, fp);
        let raw_top = load_u16_be(dst, low.wrapping_add(5)) as u64;
        let top = if raw_top != 0 {
            raw_top
        } else if usable == MAX_PAGE_SIZE {
            MAX_PAGE_SIZE
        } else {
            return Err(Error::Corrupt);
        };
        if top > usable || gap.wrapping_add(2).wrapping_add(nbyte) > top {
            return Err(Error::Corrupt);
        }
        let at = top.wrapping_sub(nbyte);
        store_u16_be(
            dst,
            low.wrapping_add(5),
            (if at == MAX_PAGE_SIZE { 0u64 } else { at }) as u16,
        );
        return Ok(at);
    }
    let (link, first, size) = (fp.link as u64, fp.first as u64, fp.size as u64);
    let max_pc = usable.wrapping_sub(nbyte);
    if size == 0
        || size < nbyte
        || first < low.wrapping_add(8)
        || first > max_pc
        || first.wrapping_add(size) > usable
        || first < gap.wrapping_add(2)
    {
        return Err(Error::Corrupt);
    }
    let x = size.wrapping_sub(nbyte);
    if matches!(kind, PlanAlloc::SelfUnlink) {
        let cur_frags = if fp.write_frags {
            fp.frags as u64
        } else {
            dst[low.wrapping_add(7) as usize] as u64
        };
        if x >= 4
            || cur_frags > MAX_FRAG_FAST
            || first == link
            || (link != low.wrapping_add(1)
                && (link < low.wrapping_add(8) || link.wrapping_add(4) > usable))
        {
            return Err(Error::Corrupt);
        }
        store_u16_be(dst, link, fp.after as u16);
        if x != 0 || fp.write_frags {
            dst[low.wrapping_add(7) as usize] = cur_frags.wrapping_add(x) as u8;
        }
        return Ok(first);
    }
    if x < 4 {
        return Err(Error::Corrupt);
    }
    let pos = first.wrapping_add(x);
    if pos > max_pc
        || pos < gap.wrapping_add(2)
        || (first != link
            && link != low.wrapping_add(1)
            && (link < low.wrapping_add(8) || link.wrapping_add(4) > usable))
    {
        return Err(Error::Corrupt);
    }
    if fp.write_frags {
        dst[low.wrapping_add(7) as usize] = fp.frags;
    }
    if first != link {
        store_u16_be(dst, link, fp.first as u16);
    }
    store_u32_be(dst, first, (fp.after << 16u32) | x as u32);
    Ok(pos)
}

/// Apply one pre-validated local SlabOp directly in place on the slab.
pub fn slab_apply(
    io: &mut SlabBytes,
    low: u64,
    usable: u64,
    op: SlabOp,
    cell: &[u8],
) -> Result<(), Error> {
    if usable > MAX_PAGE_SIZE
        || io.base > io.bytes.len() as u64
        || usable > (io.bytes.len() as u64).wrapping_sub(io.base)
        || low >= usable
    {
        return Err(Error::Corrupt);
    }
    match op {
        SlabOp::Append(at, gap, count, rowid) => {
            let base = io.base;
            slab_append_leaf(
                &mut io.bytes,
                base,
                low,
                usable,
                at,
                gap,
                count,
                rowid,
                cell,
            )
        }
        SlabOp::Remove(node, slot, fp) => {
            let base = io.base;
            slab_remove(
                &mut io.bytes,
                base,
                low,
                usable,
                ne_width(node.kind),
                node.count as u64,
                slot as u64,
                fp,
            )
        }
        SlabOp::InsertGap(at, width, count, slot, cell_len, src) => {
            let base = io.base;
            slab_insert_gap(
                &mut io.bytes,
                base,
                low,
                usable,
                at,
                width,
                count,
                slot,
                cell_len,
                src,
                cell,
            )
        }
        SlabOp::Local(node, edit, begin, same_span, fp, src) => {
            if let LocalEdit::Remove(s) = edit {
                {
                    let base = io.base;
                    slab_remove(
                        &mut io.bytes,
                        base,
                        low,
                        usable,
                        ne_width(node.kind),
                        node.count as u64,
                        s as u64,
                        fp,
                    )
                }?;
                return Ok(());
            }
            if cell.is_empty() {
                return Err(Error::Corrupt);
            }
            let cell_len = cell_src_len(src, cell);
            let nbyte = cell_len.max(4u64);
            if same_span {
                if begin < low || nbyte > usable || begin > usable.wrapping_sub(nbyte) {
                    return Err(Error::Corrupt);
                }
                {
                    let base = io.base;
                    slab_write_cell(&mut io.bytes, base, begin, src, cell, cell_len)
                };
                return Ok(());
            }
            let (slot, drops) = match edit {
                LocalEdit::Insert(s) => (s as u64, false),
                LocalEdit::Swap(s) => (s as u64, true),
                _ => return Err(Error::Corrupt),
            };
            let (width, count) = (ne_width(node.kind), node.count as u64);
            if low
                .wrapping_add(width)
                .wrapping_add(2u64.wrapping_mul(count))
                > usable
                || (drops
                    && (count == 0
                        || slot >= count
                        || !free_plan_ok(fp, low, usable, io.bytes.len() as u64, io.base)))
                || (!drops && slot > count)
            {
                return Err(Error::Corrupt);
            }
            let left = if drops { count.wrapping_sub(1) } else { count };
            let at = if drops && count != 1 && fp.alloc_kind != plan_alloc_tag(PlanAlloc::Walk) {
                {
                    let base = io.base;
                    slab_free_and_alloc(&mut io.bytes, base, low, usable, width, left, nbyte, fp)
                }?
            } else {
                if drops {
                    {
                        let base = io.base;
                        slab_apply_free(&mut io.bytes, base, low, fp)
                    };
                    if count == 1 {
                        {
                            let base = io.base;
                            slab_reset_empty(&mut io.bytes, base, low, usable)
                        };
                    }
                }
                {
                    let base = io.base;
                    slab_alloc_proved(&mut io.bytes, base, low, usable, width, left, nbyte)
                }?
            };
            if at < low.wrapping_add(width)
                || nbyte > usable
                || at > usable.wrapping_sub(nbyte)
                || low
                    .wrapping_add(width)
                    .wrapping_add(2u64.wrapping_mul(left.wrapping_add(1)))
                    > usable
            {
                return Err(Error::Corrupt);
            }
            let ptr = ne_slot(low, width, slot);
            {
                let base = io.base;
                slab_write_cell(&mut io.bytes, base, at, src, cell, cell_len)
            };
            if !drops && slot < count {
                copy_within(
                    &mut io.bytes,
                    io.base.wrapping_add(ptr).wrapping_add(2),
                    io.base.wrapping_add(ptr),
                    2u64.wrapping_mul(count.wrapping_sub(slot)),
                );
            }
            store_u16_be(&mut io.bytes, io.base.wrapping_add(ptr), at as u16);
            if !drops || count == 1 {
                store_u16_be(
                    &mut io.bytes,
                    io.base.wrapping_add(low).wrapping_add(3),
                    left.wrapping_add(1) as u16,
                );
            };
            Ok(())
        }
    }
}

/// Plan a whole-node compaction of a checked node: cells repacked in directory
/// order from the usable end (cell 0 highest), no freeblocks, zero fragments and
/// a zeroed gap between the directory and the content area.
pub fn plan_defragment(
    page: &[u8],
    id: PageId,
    g: Geometry,
    spec: &TreeSpec,
    tmp: &mut LayoutScratch,
    out: &mut Encoded,
) -> Result<(), Error> {
    out.bytes.clear();
    out.offsets.clear();
    out.ops.clear();
    let _ = check_node(page, id, g, spec, tmp)?;
    let low = page_header_off(id.raw);
    let usable = g.usable;
    if low >= usable || usable > page.len() as u64 {
        return Err(Error::Corrupt);
    }
    out.bytes
        .extend_from_slice(&page[low as usize..usable as usize]);
    ne_defragment(&mut out.bytes, low, usable, false, 0)?;
    ne_diff(page, low, usable, out);
    Ok(())
}

/// The complete table-leaf cell for one row when its payload is wholly local
/// (varint payload length, varint rowid, payload), or [] when it must overflow.
/// slots: [] writes every value; -1 writes NULL; -2 writes the rowid; k >= 0 column k.
pub fn pack_small_leaf(row: &WriteRow, slots: &Vec<i64>, usable: u64) -> Result<Vec<u8>, Error> {
    if usable < MIN_USABLE_SIZE || usable > MAX_PAGE_SIZE {
        return Err(Error::Usage);
    }
    let mut fields: Vec<Field> = Vec::new();
    let picks = slots;
    for i in 0..picks.len() as u64 {
        let k = picks[i as usize];
        if k == -1 {
            fields.push(Field::NullAlias);
        } else if k == -2 {
            fields.push(Field::Rowid);
        } else if k < 0 {
            return Err(Error::Usage);
        } else {
            if k > 0xffff_ffff {
                return Err(Error::Usage);
            }
            fields.push(Field::Column(ColumnId { raw: k as u32 }));
        }
    }
    let mut record = Bytes::new();
    put_record(&row.vals, row.id, &fields, &mut record)?;
    let total = record.len() as u64;
    if total > 2_147_483_647 {
        return Err(Error::ResourceLimit);
    }
    if total > usable - 35 {
        let none: Vec<u8> = Vec::new();
        return Ok(none);
    }
    let mut packed: Vec<u8> = Vec::new();
    push_varint(&mut packed, total);
    push_varint(&mut packed, row.id as u64);
    packed.extend_from_slice(&record);
    Ok(packed)
}
