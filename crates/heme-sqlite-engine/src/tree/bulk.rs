pub mod build;
pub mod compact;
pub mod pack;
pub use build::*;
pub use compact::*;
pub use pack::*;

use crate::*;

// Leaf: spool runs, ordered merge, the streaming bottom-up builder, the
// public pure pack sink and VACUUM MAIN compaction. Every public operation is
// locked. The builder uses the spine's partition and
// encode_node; the database sinks write only through allocate_page,
// permit_new / writable and patch_page.
/// The largest image the pure pack sink will produce: 512 MiB.
pub const MAX_PACK_IMAGE: u64 = 536_870_912;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StreamKind {
    Targets,
    Input,
    SecondaryChanges,
    BuildKeys,
    VerifyKeys,
}

#[derive(Clone, Copy, Debug)]
pub struct RunItem {
    pub tree: TreeId,
    pub kind: ChangeKind,
    pub sequence: u64,
    pub at: u64,
    pub len: u64,
}

#[derive(Clone, Copy, Debug)]
pub struct SpillRange {
    pub start: u64,
    pub len: u64,
}

#[derive(Clone, Copy, Debug)]
pub struct RunStream {
    pub span: SpillRange,
    pub runs: u64,
}

#[derive(Clone, Copy, Debug)]
pub struct RunHead {
    pub id: RunId,
    pub next: u64,
    pub end: u64,
    pub item: Option<RunItem>,
}

#[derive(Debug)]
pub struct Sorter {
    pub mode: StreamKind,
    pub data: Bytes,
    pub items: Vec<RunItem>,
    pub input: RunStream,
    pub output: RunStream,
    pub heads: Vec<RunHead>,
    pub position: u64,
    pub bk_buf_at: u64,
}

#[derive(Debug)]
pub struct Spool {
    pub memory: Bytes,
    pub span: Option<SpillRange>,
    pub pos: u64,
    pub bk_mode: BkSpoolMode,
    pub bk_buf_at: u64,
}

#[derive(Debug)]
pub struct BuilderLevel {
    pub height: u32,
    pub used: u64,
    pub left: Neighborhood,
    pub right: Neighborhood,
}

// ---- leaf-local state (bk_ prefixed) ---------------------------------------
/// Bytes of buffered keys before a sort run spills.
pub const BK_SORT_MEM: u64 = 65_536;

/// Bytes of buffered spool rows before the arrival-order spool spills.
pub const BK_SPOOL_MEM: u64 = 65_536;

/// Per-head sequential read-ahead during k-way merge (8 * 16 KiB = 128 KiB).
pub const BK_HEAD_BUF: u64 = 16_384;

/// Sequential read-ahead for a single sealed sorter or spilled spool stream.
pub const BK_STREAM_BUF: u64 = 65_536;

/// The merge fan-in.
pub const BK_HEADS: u64 = 8;

/// A run's count/byte prefix and one record's tree/change/sequence/len prefix.
pub const BK_RUN_HEAD: u64 = 16;

pub const BK_REC_HEAD: u64 = 24;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BkPhase {
    Input,
    Chain,
    Flush,
    Finish,
    Root,
    Done,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BkWait {
    Idle,
    Address,
    Written,
}

#[derive(Debug)]
pub struct Builder {
    pub root: PageId,
    pub kind: NodeKind,
    pub geometry: Geometry,
    pub levels: Vec<BuilderLevel>,
    pub pending: Encoded,
    pub previous: Option<SavedKey>,
    pub bk_phase: BkPhase,
    pub bk_wait: BkWait,
    /// The input cell in flight, its encoded body and its overflow walk.
    pub bk_rowid: i64,
    pub bk_payload: Bytes,
    pub bk_body: Bytes,
    pub bk_local: u64,
    pub bk_need: u64,
    pub bk_done: u64,
    pub bk_cur: Option<PageId>,
    pub bk_next: Option<PageId>,
    pub bk_first: Option<PageId>,
    /// The level being emitted, the finishing part and part count.
    pub bk_level: u64,
    pub bk_part: u64,
    pub bk_parts: u64,
    /// The staged streaming page and the divider that follows it.
    pub bk_job: Neighborhood,
    pub bk_div: Bytes,
    pub bk_div_rowid: Option<i64>,
}

#[derive(Clone, Copy, Debug)]
pub enum Feed<'a> {
    Cell(i64, &'a [u8]),
    Finish,
    Address(PageId),
    Written,
}

#[derive(Clone, Copy, Debug)]
pub enum Demand {
    More,
    Allocate(u32),
    Emit(PageId),
    Done,
}

pub fn bk_stream() -> RunStream {
    RunStream {
        span: SpillRange { start: 0, len: 0 },
        runs: 0,
    }
}

// ---- private spool I/O ------------------------------------------------------
pub fn bk_spool_write(w: &mut Workspace, at: u64, src: &[u8]) -> Result<(), Error> {
    if at > MAX_FILE_LEN || src.len() as u64 > MAX_FILE_LEN - at {
        return Err(Error::ResourceLimit);
    }
    ensure_private(w, ScratchRole::Spool)?;
    let file = ws_slot(w, ScratchRole::Spool);
    ws_put(file, &mut w.scratch, ScratchRole::Spool, at, src)
}

pub fn bk_spool_read(w: &mut Workspace, at: u64, len: u64, out: &mut Bytes) -> Result<(), Error> {
    if at > MAX_FILE_LEN || len > MAX_FILE_LEN - at {
        return Err(Error::Io);
    }
    let file = ws_slot(w, ScratchRole::Spool);
    ws_get(file, &w.scratch, ScratchRole::Spool, at, len, out)
}

/// How a spilled spool is currently using its `memory` buffer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BkSpoolMode {
    Idle,
    Write,
    Read,
}

/// Bounded sequential read-ahead window covering `[at, at + buf.len())`.
/// An empty `buf` represents an empty window regardless of `at`.
#[derive(Debug)]
pub struct BkReadBuf {
    pub buf: Bytes,
    pub at: u64,
    pub cap: u64,
}

pub fn bk_read_buf(cap: u64) -> BkReadBuf {
    BkReadBuf {
        buf: Bytes::new(),
        at: 0,
        cap,
    }
}

/// Clear `buf`, dropping its heap allocation if it grew past twice `limit`.
pub fn bk_reset_buf(buf: &mut Bytes, limit: u64) {
    if buf.capacity() as u64 > limit * 2 {
        *buf = Bytes::new();
    } else {
        buf.clear();
    }
}

/// Ensure `buf` (holding `[buf_at, buf_at + buf.len())`) contains `[at, at + len)`
/// within `[0, end]` when `len <= cap`, refilling up to `cap` bytes on a miss.
/// Returns `at - buf_at`.
pub fn bk_buf_window(
    w: &mut Workspace,
    buf: &mut Bytes,
    buf_at: &mut u64,
    at: u64,
    len: u64,
    end: u64,
    cap: u64,
) -> Result<u64, Error> {
    if at > end || len > end - at || len > cap {
        return Err(Error::Corrupt);
    }
    if len == 0 {
        return Ok(0);
    }
    let have = buf.len() as u64;
    if have > 0 && at >= *buf_at && at - *buf_at < have {
        let off = at - *buf_at;
        if len <= have - off {
            return Ok(off);
        }
    }
    let want = cap.min(end - at);
    *buf_at = at;
    buf.clear();
    let ran = bk_spool_read(w, at, want, buf);
    if let Err(e) = ran {
        buf.clear();
        return Err(e);
    }
    Ok(0)
}

/// Copy `[at, at + len)` within `[0, end]` into `out` (cleared first), serving
/// from `buf` when buffered and bypassing `buf` without growing it when `len > cap`.
pub fn bk_buf_copy(
    w: &mut Workspace,
    buf: &mut Bytes,
    buf_at: &mut u64,
    at: u64,
    len: u64,
    end: u64,
    cap: u64,
    out: &mut Bytes,
) -> Result<(), Error> {
    if at > end || len > end - at {
        return Err(Error::Corrupt);
    }
    out.clear();
    if len == 0 {
        return Ok(());
    }
    if len > cap {
        let ran = bk_spool_read(w, at, len, out);
        if let Err(e) = ran {
            out.clear();
            return Err(e);
        }
        return Ok(());
    }
    let off = bk_buf_window(w, buf, buf_at, at, len, end, cap)?;
    out.extend_from_slice(&buf[off as usize..(off + len) as usize]);
    Ok(())
}

// ---- sorter ----------------------------------------------------------------
pub fn sort_new(kind: StreamKind) -> Sorter {
    Sorter {
        mode: kind,
        data: Bytes::new(),
        items: Vec::new(),
        input: bk_stream(),
        output: bk_stream(),
        heads: Vec::new(),
        position: 0,
        bk_buf_at: 0,
    }
}

pub fn bk_change_code(kind: ChangeKind) -> u32 {
    match kind {
        ChangeKind::Add => 1,
        ChangeKind::Remove => 2,
        ChangeKind::Replace => 3,
    }
}

pub fn bk_change_of(code: u32) -> Result<ChangeKind, Error> {
    if code == 1 {
        return Ok(ChangeKind::Add);
    }
    if code == 2 {
        return Ok(ChangeKind::Remove);
    }
    if code == 3 {
        return Ok(ChangeKind::Replace);
    }
    Err(Error::Corrupt)
}

pub fn bk_rank(kind: ChangeKind) -> u64 {
    match kind {
        ChangeKind::Remove => 0,
        ChangeKind::Add => 1,
        ChangeKind::Replace => 2,
    }
}

/// tree, then the tree's full semantic key, then SecondaryChanges removal
/// before insertion, then sequence.
pub fn bk_cmp(
    cat: &Catalog,
    mode: StreamKind,
    a: RunItem,
    ka: &[u8],
    b: RunItem,
    kb: &[u8],
    l: &mut Rec,
    r: &mut Rec,
) -> Result<Ordering, Error> {
    if a.tree.raw < b.tree.raw {
        return Ok(Ordering::Less);
    }
    if a.tree.raw > b.tree.raw {
        return Ok(Ordering::Greater);
    }
    let ti = a.tree.raw as u64;
    if ti >= cat.trees.len() as u64 {
        return Err(Error::Corrupt);
    }
    let spec = &cat.trees[ti as usize];
    let terms = spec.order.len() as u64 as u32;
    let ord = if terms == 0 {
        cmp_bytes(ka, kb)
    } else {
        compare_split(spec, ka, kb, terms, l, r)?
    };
    if !matches!(ord, Ordering::Equal) {
        return Ok(ord);
    }
    if matches!(mode, StreamKind::SecondaryChanges) {
        let ra = bk_rank(a.kind);
        let rb = bk_rank(b.kind);
        if ra < rb {
            return Ok(Ordering::Less);
        }
        if ra > rb {
            return Ok(Ordering::Greater);
        }
    }
    if a.sequence < b.sequence {
        return Ok(Ordering::Less);
    }
    if a.sequence > b.sequence {
        return Ok(Ordering::Greater);
    }
    Ok(Ordering::Equal)
}

pub fn bk_item_cmp(
    cat: &Catalog,
    mode: StreamKind,
    data: &Bytes,
    a: RunItem,
    b: RunItem,
    l: &mut Rec,
    r: &mut Rec,
) -> Result<Ordering, Error> {
    let ka = &data[a.at as usize..(a.at + a.len) as usize];
    let kb = &data[b.at as usize..(b.at + b.len) as usize];
    bk_cmp(cat, mode, a, ka, b, kb, l, r)
}

/// Stable bottom-up merge sort of the batch descriptors (keys stay in data).
pub fn bk_sort_items(
    items: &mut Vec<RunItem>,
    cat: &Catalog,
    mode: StreamKind,
    data: &Bytes,
) -> Result<(), Error> {
    let n = items.len() as u64;
    if n < 2 {
        return Ok(());
    }
    let mut tmp = vec![items[0]; n as usize];
    let mut l = Rec {
        types: Vec::new(),
        offs: Vec::new(),
        body: 0,
    };
    let mut r = Rec {
        types: Vec::new(),
        offs: Vec::new(),
        body: 0,
    };
    let mut width = 1u64;
    while width < n {
        let mut lo = 0u64;
        while lo < n {
            let mid = (lo + width).min(n);
            let hi = if width >= n - mid { n } else { mid + width };
            let mut i = lo;
            let mut j = mid;
            let mut k = lo;
            while i < mid && j < hi {
                let c = bk_item_cmp(
                    cat,
                    mode,
                    data,
                    items[i as usize],
                    items[j as usize],
                    &mut l,
                    &mut r,
                )?;
                if matches!(c, Ordering::Greater) {
                    tmp[k as usize] = items[j as usize];
                    j += 1;
                } else {
                    tmp[k as usize] = items[i as usize];
                    i += 1;
                }
                k += 1;
            }
            while i < mid {
                tmp[k as usize] = items[i as usize];
                i += 1;
                k += 1;
            }
            while j < hi {
                tmp[k as usize] = items[j as usize];
                j += 1;
                k += 1;
            }
            lo = hi;
        }
        for x in 0..n {
            items[x as usize] = tmp[x as usize];
        }
        width += width;
    }
    Ok(())
}

/// Append one serialized run record: tree, change, sequence, length, key.
pub fn bk_put_record(out: &mut Bytes, it: RunItem, key: &[u8]) {
    let base = out.len() as u64;
    out.resize((base + BK_REC_HEAD) as usize, 0);
    store_u32_le(out, base, it.tree.raw);
    store_u32_le(out, base + 4, bk_change_code(it.kind));
    store_u64_le(out, base + 8, it.sequence);
    store_u64_le(out, base + 16, it.len);
    out.extend_from_slice(key);
}

/// Sort the buffered batch and append it as one run in the input stream.
pub fn bk_flush(w: &mut Workspace, r: &mut Sorter, cat: &Catalog) -> Result<(), Error> {
    if r.items.is_empty() {
        return Ok(());
    }
    {
        let mode = r.mode;
        bk_sort_items(&mut r.items, cat, mode, &r.data)
    }?;
    let at0 = if r.input.runs == 0 {
        w.spool_top
    } else {
        if r.input.span.start > MAX_FILE_LEN || r.input.span.len > MAX_FILE_LEN - r.input.span.start
        {
            return Err(Error::Corrupt);
        }
        r.input.span.start + r.input.span.len
    };
    if r.input.runs != 0 && at0 != w.spool_top {
        return Err(Error::Corrupt);
    }
    let mut bytes = 0u64;
    for &it in r.items.iter() {
        if it.len > MAX_FILE_LEN - BK_REC_HEAD || bytes > MAX_FILE_LEN - (BK_REC_HEAD + it.len) {
            return Err(Error::ResourceLimit);
        }
        bytes += BK_REC_HEAD + it.len;
    }
    if bytes > MAX_FILE_LEN - BK_RUN_HEAD {
        return Err(Error::ResourceLimit);
    }
    let total = BK_RUN_HEAD + bytes;
    if at0 > MAX_FILE_LEN || total > MAX_FILE_LEN - at0 {
        return Err(Error::ResourceLimit);
    }
    // One write per run: the count/length prefix, then every record.
    let mut buf = Bytes::with_capacity(total as usize);
    buf.resize(BK_RUN_HEAD as usize, 0);
    store_u64_le(&mut buf, 0, r.items.len() as u64);
    store_u64_le(&mut buf, 8, bytes);
    for &it in r.items.iter() {
        bk_put_record(
            &mut buf,
            it,
            &r.data[it.at as usize..(it.at + it.len) as usize],
        );
    }
    bk_spool_write(w, at0, &buf)?;
    let at = at0 + total;
    if r.input.runs == 0 {
        r.input.span = SpillRange {
            start: at0,
            len: total,
        };
    } else {
        r.input.span.len += total;
    }
    r.input.runs += 1;
    w.spool_top = at;
    r.items.clear();
    bk_reset_buf(&mut r.data, BK_STREAM_BUF);
    Ok(())
}

/// Read a run header at `at` (within `[at, limit] <= w.spool_top`), unconditionally
/// clearing `buf` first so alternating merge passes never read stale bytes, and
/// clamp the buffered window to the run's exact end.
pub fn bk_load_head_buf(
    w: &mut Workspace,
    at: u64,
    limit: u64,
    cap: u64,
    buf: &mut Bytes,
    buf_at: &mut u64,
) -> Result<RunHead, Error> {
    buf.clear();
    *buf_at = 0;
    if at > limit || limit > w.spool_top || limit - at < BK_RUN_HEAD {
        return Err(Error::Corrupt);
    }
    let off = bk_buf_window(w, buf, buf_at, at, BK_RUN_HEAD, limit, cap)?;
    let bytes = load_u64_le(&buf[off as usize..(off + BK_RUN_HEAD) as usize], 8);
    let start = at + BK_RUN_HEAD;
    if bytes > limit - start {
        return Err(Error::Corrupt);
    }
    let end = start + bytes;
    if *buf_at <= end && buf.len() as u64 > end - *buf_at {
        buf.truncate((end - *buf_at) as usize);
    }
    Ok(RunHead {
        id: RunId { raw: at + 1 },
        next: start,
        end,
        item: None,
    })
}

/// Read one serialized run record at `at` within `[at, end]` using the cached
/// window `[buf_at, buf_at + buf.len())`, copying the key into `key`.
pub fn bk_read_record(
    w: &mut Workspace,
    at: u64,
    end: u64,
    cap: u64,
    buf: &mut Bytes,
    buf_at: &mut u64,
    key: &mut Bytes,
) -> Result<RunItem, Error> {
    if at > end || end - at < BK_REC_HEAD {
        return Err(Error::Corrupt);
    }
    let off = bk_buf_window(w, buf, buf_at, at, BK_REC_HEAD, end, cap)?;
    let h = &buf[off as usize..(off + BK_REC_HEAD) as usize];
    let tree = load_u32_le(h, 0);
    let change = load_u32_le(h, 4);
    let seq = load_u64_le(h, 8);
    let len = load_u64_le(h, 16);
    if len > end - at - BK_REC_HEAD {
        return Err(Error::Corrupt);
    }
    let kind = bk_change_of(change)?;
    bk_buf_copy(w, buf, buf_at, at + BK_REC_HEAD, len, end, cap, key)?;
    Ok(RunItem {
        tree: TreeId { raw: tree },
        kind,
        sequence: seq,
        at,
        len,
    })
}

pub fn bk_advance_head(
    w: &mut Workspace,
    head: &mut RunHead,
    rb: &mut BkReadBuf,
    key: &mut Bytes,
) -> Result<(), Error> {
    if head.next >= head.end {
        head.item = None;
        key.clear();
        return Ok(());
    }
    let item = {
        let cap = rb.cap;
        bk_read_record(w, head.next, head.end, cap, &mut rb.buf, &mut rb.at, key)
    }?;
    head.item = Some(item);
    Ok(())
}

/// Merge adjacent runs with at most BK_HEADS heads per pass until one run
/// remains. A pass's output (the same records, fewer run headers) never
/// exceeds the input span, so passes alternate between one second range of
/// that size above the input and the input's own range: the spool grows by at
/// most the input once, however many passes run.
pub fn bk_merge(
    w: &mut Workspace,
    cat: &Catalog,
    mode: StreamKind,
    input: RunStream,
) -> Result<RunStream, Error> {
    let cap = input.span.len;
    let home = input.span.start;
    if home > MAX_FILE_LEN || cap > MAX_FILE_LEN - home {
        return Err(Error::Corrupt);
    }
    let aux = w.spool_top.max(home + cap);
    if cap > MAX_FILE_LEN - aux {
        return Err(Error::ResourceLimit);
    }
    if w.spool_top < aux + cap {
        w.spool_top = aux + cap;
    }
    let mut cur = input;
    let mut dst = aux;
    let mut l = Rec {
        types: Vec::new(),
        offs: Vec::new(),
        body: 0,
    };
    let mut r = Rec {
        types: Vec::new(),
        offs: Vec::new(),
        body: 0,
    };
    let mut heads: Vec<RunHead> = Vec::new();
    let mut keys: Vec<Bytes> = Vec::new();
    let mut rbufs: Vec<BkReadBuf> = Vec::new();
    let mut out = Bytes::with_capacity((BK_SORT_MEM + 256) as usize);
    while cur.runs > 1 {
        if cur.span.start > MAX_FILE_LEN || cur.span.len > MAX_FILE_LEN - cur.span.start {
            return Err(Error::Corrupt);
        }
        let cur_end = cur.span.start + cur.span.len;
        let mut out_runs = 0u64;
        let mut pos = cur.span.start;
        let mut opos = dst;
        let dst_end = dst + cap;
        let mut left = cur.runs;
        while left > 0 {
            let take = BK_HEADS.min(left);
            heads.clear();
            let mut p = pos;
            for i in 0..take {
                if i == rbufs.len() as u64 {
                    rbufs.push(bk_read_buf(BK_HEAD_BUF));
                }
                let rb = &mut rbufs[i as usize];
                let h = bk_load_head_buf(w, p, cur_end, BK_HEAD_BUF, &mut rb.buf, &mut rb.at)?;
                heads.push(h);
                if i == keys.len() as u64 {
                    keys.push(Bytes::new());
                } else {
                    bk_reset_buf(&mut keys[i as usize], BK_SORT_MEM);
                }
                p = h.end;
            }
            for i in 0..take {
                bk_advance_head(
                    w,
                    &mut heads[i as usize],
                    &mut rbufs[i as usize],
                    &mut keys[i as usize],
                )?;
            }
            let run_at = opos;
            bk_reset_buf(&mut out, BK_SORT_MEM);
            out.resize(BK_RUN_HEAD as usize, 0);
            let mut at = run_at;
            let mut done = 0u64;
            let mut byt = 0u64;
            loop {
                let mut best = 0u64;
                let mut have = false;
                for i in 0..take {
                    if let Some(ai) = heads[i as usize].item {
                        if !have {
                            best = i;
                            have = true;
                        } else {
                            let Some(bi) = heads[best as usize].item else {
                                return Err(Error::Corrupt);
                            };
                            let c = bk_cmp(
                                cat,
                                mode,
                                ai,
                                &keys[i as usize],
                                bi,
                                &keys[best as usize],
                                &mut l,
                                &mut r,
                            )?;
                            if matches!(c, Ordering::Less) {
                                best = i;
                            }
                        }
                    }
                }
                if !have {
                    break;
                }
                let Some(it) = heads[best as usize].item else {
                    return Err(Error::Corrupt);
                };
                bk_put_record(&mut out, it, &keys[best as usize]);
                byt += BK_REC_HEAD + it.len;
                done += 1;
                if out.len() as u64 >= BK_SORT_MEM {
                    let n = out.len() as u64;
                    if at > dst_end || n > dst_end - at {
                        return Err(Error::Corrupt);
                    }
                    bk_spool_write(w, at, &out)?;
                    at += n;
                    bk_reset_buf(&mut out, BK_SORT_MEM);
                }
                heads[best as usize].next += BK_REC_HEAD + it.len;
                heads[best as usize].item = None;
                if heads[best as usize].next < heads[best as usize].end {
                    bk_advance_head(
                        w,
                        &mut heads[best as usize],
                        &mut rbufs[best as usize],
                        &mut keys[best as usize],
                    )?;
                }
            }
            if at > dst_end || out.len() as u64 > dst_end - at {
                return Err(Error::Corrupt);
            }
            if at == run_at {
                store_u64_le(&mut out, 0, done);
                store_u64_le(&mut out, 8, byt);
                bk_spool_write(w, at, &out)?;
            } else {
                if !out.is_empty() {
                    bk_spool_write(w, at, &out)?;
                }
                let mut oh = [0; 16];
                store_u64_le(&mut oh, 0, done);
                store_u64_le(&mut oh, 8, byt);
                bk_spool_write(w, run_at, &oh)?;
            }
            opos = run_at + BK_RUN_HEAD + byt;
            out_runs += 1;
            pos = p;
            left -= take;
        }
        cur = RunStream {
            span: SpillRange {
                start: dst,
                len: opos - dst,
            },
            runs: out_runs,
        };
        dst = if dst == aux { home } else { aux };
    }
    Ok(cur)
}

/// Finish input: sort the tail and merge spilled runs (<= 8 heads per pass) to one stream.
pub fn sort_seal(w: &mut Workspace, r: &mut Sorter, cat: &Catalog) -> Result<(), Error> {
    if r.input.runs == 0 {
        // Bounded: sort the batch in memory and serve it from items and data
        // (output.runs stays 0); the spool is never opened.
        {
            let mode = r.mode;
            bk_sort_items(&mut r.items, cat, mode, &r.data)
        }?;
        r.output = bk_stream();
        r.position = 0;
        r.bk_buf_at = 0;
        return Ok(());
    }
    bk_flush(w, r, cat)?;
    bk_reset_buf(&mut r.data, BK_STREAM_BUF);
    r.bk_buf_at = 0;
    let one = if r.input.runs == 1 {
        r.input
    } else {
        bk_merge(w, cat, r.mode, r.input)?
    };
    if one.runs != 1
        || one.span.start > MAX_FILE_LEN
        || one.span.len > MAX_FILE_LEN - one.span.start
    {
        return Err(Error::Corrupt);
    }
    let one_end = one.span.start + one.span.len;
    // The sealed stream is one run: read past its prefix and prime r.data for sort_next.
    let head = bk_load_head_buf(
        w,
        one.span.start,
        one_end,
        BK_STREAM_BUF,
        &mut r.data,
        &mut r.bk_buf_at,
    )?;
    if head.end != one_end {
        return Err(Error::Corrupt);
    }
    r.output = one;
    r.position = head.next;
    Ok(())
}

/// Queue one keyed change. Order is by tree, then the tree's full semantic
/// key (cat.trees[tree]), then sequence. Spills sorted runs to the workspace
/// spool at the memory budget.
pub fn sort_add(
    w: &mut Workspace,
    r: &mut Sorter,
    cat: &Catalog,
    tree: TreeId,
    kind: ChangeKind,
    seq: u64,
    key: &[u8],
) -> Result<(), Error> {
    if tree.raw as u64 >= cat.trees.len() as u64 {
        return Err(Error::Corrupt);
    }
    if r.items.len() >= 1
        && (r.data.len() as u64 >= BK_SORT_MEM
            || key.len() as u64 >= BK_SORT_MEM
            || r.items.len() >= 2048)
    {
        bk_flush(w, r, cat)?;
    }
    let at = r.data.len() as u64;
    let len = key.len() as u64;
    r.data.extend_from_slice(key);
    r.items.push(RunItem {
        tree,
        kind,
        sequence: seq,
        at,
        len,
    });
    Ok(())
}

/// The next item in order with its key copied into key (cleared first); .None at the end.
pub fn sort_next(
    w: &mut Workspace,
    r: &mut Sorter,
    key: &mut Bytes,
) -> Result<Option<RunItem>, Error> {
    if r.output.runs == 0 {
        key.clear();
        if r.position >= r.items.len() as u64 {
            return Ok(None);
        }
        let it = r.items[r.position as usize];
        if it.at > r.data.len() as u64 || it.len > r.data.len() as u64 - it.at {
            return Err(Error::Corrupt);
        }
        key.extend_from_slice(&r.data[it.at as usize..(it.at + it.len) as usize]);
        r.position += 1;
        return Ok(Some(it));
    }
    if r.output.span.start > MAX_FILE_LEN || r.output.span.len > MAX_FILE_LEN - r.output.span.start
    {
        return Err(Error::Corrupt);
    }
    let end = r.output.span.start + r.output.span.len;
    if r.position < r.output.span.start {
        return Err(Error::Corrupt);
    }
    if r.position >= end {
        key.clear();
        return Ok(None);
    }
    let item = {
        let at = r.position;
        bk_read_record(
            w,
            at,
            end,
            BK_STREAM_BUF,
            &mut r.data,
            &mut r.bk_buf_at,
            key,
        )
    }?;
    r.position += BK_REC_HEAD + item.len;
    Ok(Some(item))
}

// ---- arrival-order spool ---------------------------------------------------
pub fn spool_new() -> Spool {
    Spool {
        memory: Bytes::new(),
        span: None,
        pos: 0,
        bk_mode: BkSpoolMode::Idle,
        bk_buf_at: 0,
    }
}

/// Write a spilled spool's buffered rows into the tail of its span, which
/// spool_row reserved when it buffered them.
pub fn bk_spool_flush(w: &mut Workspace, s: &mut Spool) -> Result<(), Error> {
    if !matches!(s.bk_mode, BkSpoolMode::Write) {
        return Ok(());
    }
    let len = s.memory.len() as u64;
    if len > 0 {
        let Some(sp) = s.span else {
            return Err(Error::Corrupt);
        };
        if sp.start > MAX_FILE_LEN || sp.len > MAX_FILE_LEN - sp.start || len > sp.len {
            return Err(Error::Corrupt);
        }
        let end = sp.start + sp.len;
        if end > w.spool_top {
            return Err(Error::Corrupt);
        }
        bk_spool_write(w, end - len, &s.memory)?;
        bk_reset_buf(&mut s.memory, BK_SPOOL_MEM);
    }
    s.bk_mode = BkSpoolMode::Idle;
    Ok(())
}

/// Append one row in arrival order (LE64 length + bytes), spilling past the memory budget.
pub fn spool_row(w: &mut Workspace, s: &mut Spool, bytes: &[u8]) -> Result<(), Error> {
    if bytes.len() as u64 > MAX_FILE_LEN - 8 {
        return Err(Error::ResourceLimit);
    }
    let need = 8 + bytes.len() as u64;
    if s.span.is_none() {
        let fits = need <= BK_SPOOL_MEM - BK_SPOOL_MEM.min(s.memory.len() as u64);
        if fits {
            push_counted(&mut s.memory, &(bytes.len() as u64).to_le_bytes());
            push_counted(&mut s.memory, bytes);
            return Ok(());
        }
        ensure_private(w, ScratchRole::Spool)?;
        let start = w.spool_top;
        let len = s.memory.len() as u64;
        if start > MAX_FILE_LEN || len > MAX_FILE_LEN - start {
            return Err(Error::ResourceLimit);
        }
        if len > 0 {
            bk_spool_write(w, start, &s.memory)?;
        }
        s.span = Some(SpillRange { start, len });
        w.spool_top = start + len;
        bk_reset_buf(&mut s.memory, BK_SPOOL_MEM);
        s.bk_mode = BkSpoolMode::Idle;
        s.bk_buf_at = 0;
    } else if matches!(s.bk_mode, BkSpoolMode::Read) {
        bk_reset_buf(&mut s.memory, BK_SPOOL_MEM);
        s.bk_mode = BkSpoolMode::Idle;
        s.bk_buf_at = 0;
    }
    let Some(sp) = s.span else {
        return Err(Error::Corrupt);
    };
    if sp.start > MAX_FILE_LEN || sp.len > MAX_FILE_LEN - sp.start {
        return Err(Error::Corrupt);
    }
    let at = sp.start + sp.len;
    if at != w.spool_top {
        return Err(Error::Corrupt);
    }
    if need > MAX_FILE_LEN - at {
        return Err(Error::ResourceLimit);
    }
    let pending = if matches!(s.bk_mode, BkSpoolMode::Write) {
        s.memory.len() as u64
    } else {
        0
    };
    if need > BK_SPOOL_MEM - BK_SPOOL_MEM.min(pending) {
        bk_spool_flush(w, s)?;
    }
    if need <= BK_SPOOL_MEM {
        push_counted(&mut s.memory, &(bytes.len() as u64).to_le_bytes());
        push_counted(&mut s.memory, bytes);
        s.bk_mode = BkSpoolMode::Write;
    } else {
        let mut hdr = [0; 8];
        store_u64_le(&mut hdr, 0, bytes.len() as u64);
        bk_spool_write(w, at, &hdr)?;
        bk_spool_write(w, at + 8, bytes)?;
    }
    // Reserve the row's range now, buffered or not, so another spool's later
    // appends land above it.
    s.span = Some(SpillRange {
        start: sp.start,
        len: sp.len + need,
    });
    w.spool_top = at + need;
    Ok(())
}

/// Read the next row into row (cleared first); false at the logical end.
pub fn spool_next(w: &mut Workspace, s: &mut Spool, row: &mut Bytes) -> Result<bool, Error> {
    spool_take(w, s, row, MAX_FILE_LEN)
}

pub fn spool_take(
    w: &mut Workspace,
    s: &mut Spool,
    row: &mut Bytes,
    cap: u64,
) -> Result<bool, Error> {
    if s.span.is_none() {
        let total = s.memory.len() as u64;
        if s.pos > total {
            return Err(Error::Corrupt);
        }
        if s.pos == total {
            row.clear();
            return Ok(false);
        }
        if total - s.pos < 8 {
            return Err(Error::Corrupt);
        }
        let hdr = &s.memory[s.pos as usize..(s.pos + 8) as usize];
        let len = load_u64_le(hdr, 0);
        if len > cap || len > total - s.pos - 8 {
            return Err(Error::Corrupt);
        }
        row.clear();
        row.extend_from_slice(&s.memory[(s.pos + 8) as usize..(s.pos + 8 + len) as usize]);
        s.pos += 8 + len;
        return Ok(true);
    }
    bk_spool_flush(w, s)?;
    let Some(sp) = s.span else {
        return Err(Error::Corrupt);
    };
    if sp.start > w.spool_top || sp.len > w.spool_top - sp.start {
        return Err(Error::Corrupt);
    }
    if sp.start > MAX_FILE_LEN || sp.len > MAX_FILE_LEN - sp.start {
        return Err(Error::Corrupt);
    }
    if s.pos > sp.len {
        return Err(Error::Corrupt);
    }
    if s.pos == sp.len {
        row.clear();
        return Ok(false);
    }
    if sp.len - s.pos < 8 {
        return Err(Error::Corrupt);
    }
    if !matches!(s.bk_mode, BkSpoolMode::Read) {
        // Size the read window once, to the capacity spool_retained charges.
        let held = s.memory.capacity() as u64;
        if held < BK_STREAM_BUF || held > BK_STREAM_BUF * 2 {
            s.memory = Bytes::with_capacity(BK_STREAM_BUF as usize);
        } else {
            s.memory.clear();
        }
        s.bk_buf_at = 0;
        s.bk_mode = BkSpoolMode::Read;
    }
    let end = sp.start + sp.len;
    let at = sp.start + s.pos;
    let off = bk_buf_window(
        w,
        &mut s.memory,
        &mut s.bk_buf_at,
        at,
        8,
        end,
        BK_STREAM_BUF,
    )?;
    let len = load_u64_le(&s.memory[off as usize..(off + 8) as usize], 0);
    if len > cap || len > sp.len - s.pos - 8 {
        return Err(Error::Corrupt);
    }
    bk_buf_copy(
        w,
        &mut s.memory,
        &mut s.bk_buf_at,
        at + 8,
        len,
        end,
        BK_STREAM_BUF,
        row,
    )?;
    s.pos += 8 + len;
    Ok(true)
}

/// The most memory a spool holds from now until it is dropped: a spilled
/// spool's first read sizes its window to BK_STREAM_BUF.
pub fn spool_retained(s: &Spool) -> u64 {
    if s.span.is_some() {
        (s.memory.capacity() as u64).max(BK_STREAM_BUF)
    } else {
        s.memory.capacity() as u64
    }
}
