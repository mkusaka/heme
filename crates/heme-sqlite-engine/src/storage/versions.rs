pub mod seal;
pub use seal::*;

use crate::*;

// The private version engine: resident and cold version records, the write
// barrier, nested levels, seal and the dispatch to the two publishers.
// Versions.live is the sole authority for page 1 [0..100) while editing.
#[derive(Clone, Copy, Debug)]
pub enum Body {
    Resident(Option<BodyId>),
    Spilled(BodyId),
}

#[derive(Clone, Copy, Debug)]
pub struct VersionNode {
    pub page: PageId,
    pub owner: LevelId,
    pub prior: Option<VersionId>,
    pub next: Option<VersionId>,
    pub body: Body,
    pub proven_changed: bool,
}

#[derive(Clone, Copy, Debug)]
pub enum Version {
    Live(VersionNode),
    Free(Option<VersionId>, Option<BodyId>),
}

#[derive(Clone, Copy, Debug)]
pub struct VersionStore {
    pub tail: Option<BlockId>,
    pub used: u32,
    pub recycled: Option<VersionId>,
}

#[derive(Debug)]
pub enum LevelName {
    Root,
    Named(String),
    Statement,
}

#[derive(Debug)]
pub struct Level {
    pub name: LevelName,
    pub first: Option<VersionId>,
    pub start: Head,
    pub schema: Epoch,
    pub prev_named: u32,
    pub name_bucket: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct Superseded {
    pub page: u32,
    pub slot: u32,
    pub incarnation: Epoch,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Transaction {
    Auto,
    Explicit,
    OuterSavepoint,
}

#[derive(Debug)]
pub struct Versions {
    pub tx: Transaction,
    pub live: Option<Head>,
    pub heads: Directory,
    pub store: VersionStore,
    pub levels: Vec<Level>,
    pub superseded: Vec<Superseded>,
    pub named_marks: u64,
    pub named_heads: Vec<u32>,
    pub wrote: bool,
    pub seq: SeqTxCache,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WriteCause {
    Existing,
    Reuse,
    Extend,
    FirstPage,
}

#[derive(Debug)]
pub struct Permit {
    pub page: PageId,
    pub cause: WriteCause,
    pub revision: Epoch,
}

#[derive(Debug)]
pub struct WriteTicket {
    pub frame: Ticket,
    pub version: VersionId,
}

#[derive(Clone, Copy, Debug)]
pub enum Patch<'a> {
    Replace(u32, &'a [u8]),
    Shift(u32, u32, u32),
    Fill(u32, u32, u8),
    Program(&'a [Op], &'a [u8]),
}

#[derive(Clone, Copy, Debug)]
pub enum Op {
    Copy(u32, u32, u32),
    Shift(u32, u32, u32),
    Fill(u32, u32, u8),
}

#[derive(Debug)]
pub struct Sealed {
    pub lease: Epoch,
    pub snapshot: Epoch,
    pub revision: Epoch,
    pub from: Head,
    pub to: Head,
    pub changed: u64,
    pub header_only_page1: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct DirtyScan {
    pub iter: DirScan,
    pub last: Option<VersionId>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReleaseAction {
    Continue,
    Commit,
}

#[derive(Clone, Copy, Debug)]
pub struct Recovery {
    pub original: u32,
    pub size: u64,
    pub bytes: u64,
    pub map: PageLookup,
}

/// A cold .Versions tile holds 128 records of 32 bytes. Slot 0 is the
/// tile's link to the previous cold tile, never a version address.
pub const VS_COLD_SLOTS: u64 = 128;

pub const VS_RECORD: u64 = 32;

pub const VS_SPILLED: u64 = 0x8000_0000_0000_0000;

/// Named marks open at once (transaction:156–175); root and statement levels are separate.
pub const VS_NAMED_MARKS: u64 = 64;

/// Activate the chained name-hash index once the level stack exceeds this depth.
pub const VS_NAME_INDEX_MIN: u64 = 16;

/// Power-of-two bucket count for the named-mark index (load factor <= 0.5 at VS_NAMED_MARKS).
pub const VS_NAME_BUCKETS: u64 = 128;

/// The writer stamp at header offset 96 (journal:374–380).
pub const VS_WRITER: u32 = 3_055_000;

pub fn empty_versions() -> Versions {
    Versions {
        tx: Transaction::Auto,
        live: None,
        heads: empty_directory(DirectoryKind::Heads),
        levels: Vec::new(),
        store: VersionStore {
            tail: None,
            used: 0,
            recycled: None,
        },
        superseded: Vec::new(),
        named_marks: 0,
        named_heads: Vec::new(),
        wrote: false,
        seq: SeqTxCache {
            root: 0,
            complete: false,
            schema: Epoch { raw: 0 },
            snap: Epoch { raw: 0 },
            lease: Epoch { raw: 0 },
            ticket: None,
            entries: Vec::new(),
        },
    }
}

// ---- version records ------------------------------------------------------
#[cold]
pub fn clear_proven_changed_at(w: &mut Workspace, idx: u64) {
    if let Version::Live(node) = w.nodes[idx as usize] {
        let mut cleared = node;
        cleared.proven_changed = false;
        w.nodes[idx as usize] = Version::Live(cleared);
    }
}

#[inline(always)]
pub fn clear_proven_changed(w: &mut Workspace, v: VersionId) {
    if v.raw != 0 && v.raw <= w.limits.hot_versions as u64 && v.raw <= w.nodes.len() as u64 {
        let idx = v.raw - 1;
        if let Version::Live(node) = w.nodes[idx as usize]
            && node.proven_changed
        {
            clear_proven_changed_at(w, idx);
        }
    }
}

#[inline]
pub fn set_proven_changed(p: &mut Pager, page: PageId, v: VersionId) {
    if page.raw == 1 || p.edits.levels.len() != 1 {
        return;
    }
    if v.raw != 0
        && v.raw <= p.work.limits.hot_versions as u64
        && v.raw <= p.work.nodes.len() as u64
        && let Version::Live(node) = p.work.nodes[(v.raw - 1) as usize]
        && node.page.raw == page.raw
        && node.owner.raw == 0
        && node.prior.is_none()
    {
        let mut next = node;
        next.proven_changed = true;
        p.work.nodes[(v.raw - 1) as usize] = Version::Live(next);
    }
}

pub fn resident_node(nodes: &[Version], id: VersionId) -> Result<VersionNode, Error> {
    if id.raw == 0 || id.raw > nodes.len() as u64 {
        return Err(Error::Corrupt);
    }
    let Version::Live(v) = nodes[(id.raw - 1) as usize] else {
        return Err(Error::Corrupt);
    };
    Ok(v)
}

pub fn vs_hot(w: &Workspace, id: VersionId) -> Result<bool, Error> {
    if id.raw == 0 {
        return Err(Error::Corrupt);
    }
    Ok(id.raw <= w.limits.hot_versions as u64)
}

/// id = V+1+128·(block−1)+slot; the byte offset of its record in that tile.
pub fn vs_cold_at(w: &Workspace, id: VersionId) -> Result<(BlockId, u64), Error> {
    let base = w.limits.hot_versions as u64 + 1;
    if id.raw < base {
        return Err(Error::Corrupt);
    }
    let k = id.raw - base;
    let block = k / VS_COLD_SLOTS + 1;
    let slot = k % VS_COLD_SLOTS;
    if slot == 0 || block > w.meta.high {
        return Err(Error::Corrupt);
    }
    Ok((BlockId { raw: block }, slot * VS_RECORD))
}

pub fn vs_cold_id(w: &Workspace, block: BlockId, slot: u64) -> Result<VersionId, Error> {
    let v = w.limits.hot_versions as u64;
    if block.raw == 0 || slot == 0 || slot >= VS_COLD_SLOTS {
        return Err(Error::Corrupt);
    }
    if v > u64::MAX - VS_COLD_SLOTS
        || block.raw - 1 > (u64::MAX - v - VS_COLD_SLOTS) / VS_COLD_SLOTS
    {
        return Err(Error::ResourceLimit);
    }
    Ok(VersionId {
        raw: v + 1 + VS_COLD_SLOTS * (block.raw - 1) + slot,
    })
}

#[inline]
pub fn vs_word(id: Option<VersionId>) -> u64 {
    match id {
        Some(v) => v.raw,
        None => 0,
    }
}

#[inline]
pub fn vs_link(raw: u64) -> Option<VersionId> {
    if raw == 0 {
        return None;
    }
    Some(VersionId { raw })
}

pub fn vs_body_raw(b: BodyId) -> Result<u64, Error> {
    if b.raw == 0 || b.raw >= VS_SPILLED {
        return Err(Error::Corrupt);
    }
    Ok(b.raw)
}

pub fn vs_spare_word(spare: Option<BodyId>) -> Result<u64, Error> {
    match spare {
        Some(b) => vs_body_raw(b),
        None => Ok(0),
    }
}

/// Bit 63 set: spilled at the low 63 bits. Clear: resident, low bits a
/// reserved slot or zero. The mutable level is never in a body envelope.
pub fn vs_body_word(b: Body) -> Result<u64, Error> {
    match b {
        Body::Resident(spare) => vs_spare_word(spare),
        Body::Spilled(x) => Ok(vs_body_raw(x)? | VS_SPILLED),
    }
}

pub fn vs_body_of(word: u64) -> Result<Body, Error> {
    if word >= VS_SPILLED {
        let raw = word - VS_SPILLED;
        if raw == 0 {
            return Err(Error::Corrupt);
        }
        return Ok(Body::Spilled(BodyId { raw }));
    }
    if word == 0 {
        return Ok(Body::Resident(None));
    }
    Ok(Body::Resident(Some(BodyId { raw: word })))
}

pub fn vs_cold_get(w: &mut Workspace, id: VersionId) -> Result<Version, Error> {
    let (block, at) = vs_cold_at(w, id)?;
    let slot = load_block(w, block, MetaKind::Versions)?;
    let tile = &w.meta.bytes[slot.raw as usize];
    let page = load_u32_le(tile, at);
    let owner = load_u32_le(tile, at + 4);
    let prior = load_u64_le(tile, at + 8);
    let next = load_u64_le(tile, at + 16);
    let body = load_u64_le(tile, at + 24);
    if page == 0 {
        if owner != 0 || prior != 0 || body >= VS_SPILLED {
            return Err(Error::Corrupt);
        }
        let spare = if body == 0 {
            None
        } else {
            Some(BodyId { raw: body })
        };
        return Ok(Version::Free(vs_link(next), spare));
    }
    Ok(Version::Live(VersionNode {
        page: PageId { raw: page },
        owner: LevelId { raw: owner },
        prior: vs_link(prior),
        next: vs_link(next),
        body: vs_body_of(body)?,
        proven_changed: false,
    }))
}

pub fn vs_cold_put(w: &mut Workspace, id: VersionId, v: Version) -> Result<(), Error> {
    let (block, at) = vs_cold_at(w, id)?;
    let mut page = 0u32;
    let mut owner = 0u32;
    let mut prior = 0u64;
    let next: u64;
    let body: u64;
    match v {
        Version::Live(n) => {
            if n.page.raw == 0 {
                return Err(Error::Corrupt);
            }
            page = n.page.raw;
            owner = n.owner.raw;
            prior = vs_word(n.prior);
            next = vs_word(n.next);
            body = vs_body_word(n.body)?;
        }
        Version::Free(link, spare) => {
            next = vs_word(link);
            body = vs_spare_word(spare)?;
        }
    }
    let slot = load_block(w, block, MetaKind::Versions)?;
    store_u32_le(&mut w.meta.bytes[slot.raw as usize], at, page);
    store_u32_le(&mut w.meta.bytes[slot.raw as usize], at + 4, owner);
    store_u64_le(&mut w.meta.bytes[slot.raw as usize], at + 8, prior);
    store_u64_le(&mut w.meta.bytes[slot.raw as usize], at + 16, next);
    store_u64_le(&mut w.meta.bytes[slot.raw as usize], at + 24, body);
    ws_meta_dirty(w, slot)
}

pub fn vs_read(w: &mut Workspace, id: VersionId) -> Result<Version, Error> {
    if vs_hot(w, id)? {
        if id.raw > w.nodes.len() as u64 {
            return Err(Error::Corrupt);
        }
        return Ok(w.nodes[(id.raw - 1) as usize]);
    }
    vs_cold_get(w, id)
}

pub fn vs_write(w: &mut Workspace, id: VersionId, v: Version) -> Result<(), Error> {
    if vs_hot(w, id)? {
        if id.raw > w.nodes.len() as u64 {
            return Err(Error::Corrupt);
        }
        w.nodes[(id.raw - 1) as usize] = v;
        return Ok(());
    }
    vs_cold_put(w, id, v)
}

/// Hot ids are a direct vector index: no codec, tile or Fs call.
pub fn get_version(w: &mut Workspace, id: VersionId) -> Result<VersionNode, Error> {
    if vs_hot(w, id)? {
        return resident_node(&w.nodes, id);
    }
    let Version::Live(v) = vs_cold_get(w, id)? else {
        return Err(Error::Corrupt);
    };
    Ok(v)
}

pub fn put_version(w: &mut Workspace, id: VersionId, v: VersionNode) -> Result<(), Error> {
    let old = get_version(w, id)?;
    if old.page != v.page {
        return Err(Error::Corrupt);
    }
    vs_write(w, id, Version::Live(v))
}

/// Recycled slots first, then the hot vector up to V, then cold tiles. A
/// recycled slot hands its spare body slot to the new resident version.
pub fn add_version(
    w: &mut Workspace,
    store: &mut VersionStore,
    v: VersionNode,
) -> Result<VersionId, Error> {
    if v.page.raw == 0 || !matches!(v.body, Body::Resident(_)) {
        return Err(Error::Corrupt);
    }
    let mut node = v;
    if let Some(head) = store.recycled {
        let id = head;
        let Version::Free(link, spare) = vs_read(w, id)? else {
            return Err(Error::Corrupt);
        };
        let own = match node.body {
            Body::Resident(x) => x,
            Body::Spilled(_) => return Err(Error::Corrupt),
        };
        if own.is_some() && spare.is_some() {
            return Err(Error::Corrupt);
        }
        if own.is_none() {
            node.body = Body::Resident(spare);
        }
        vs_write(w, id, Version::Live(node))?;
        store.recycled = link;
        return Ok(id);
    }
    if (w.nodes.len() as u64) < w.limits.hot_versions as u64 {
        w.nodes.push(Version::Live(node));
        return Ok(VersionId {
            raw: w.nodes.len() as u64,
        });
    }
    let full = match store.tail {
        None => true,
        Some(_) => store.used as u64 >= VS_COLD_SLOTS,
    };
    if full {
        let prev = vs_tile_word(store.tail);
        let block = alloc_block(w, MetaKind::Versions)?;
        let slot = load_block(w, block, MetaKind::Versions)?;
        store_u64_le(&mut w.meta.bytes[slot.raw as usize], 16, prev);
        ws_meta_dirty(w, slot)?;
        store.tail = Some(block);
        store.used = 1;
    }
    let Some(block) = store.tail else {
        return Err(Error::Corrupt);
    };
    let id = vs_cold_id(w, block, store.used as u64)?;
    vs_write(w, id, Version::Live(node))?;
    store.used += 1;
    Ok(id)
}

#[inline]
pub fn vs_tile_word(b: Option<BlockId>) -> u64 {
    match b {
        Some(x) => x.raw,
        None => 0,
    }
}

#[inline]
pub fn body_slot(b: Body) -> Option<BodyId> {
    match b {
        Body::Resident(spare) => spare,
        Body::Spilled(x) => Some(x),
    }
}

pub fn vs_free(
    w: &mut Workspace,
    store: &mut VersionStore,
    id: VersionId,
    spare: Option<BodyId>,
) -> Result<(), Error> {
    vs_write(w, id, Version::Free(store.recycled, spare))?;
    store.recycled = Some(id);
    Ok(())
}

pub fn recycle_version(
    w: &mut Workspace,
    store: &mut VersionStore,
    id: VersionId,
) -> Result<(), Error> {
    let node = get_version(w, id)?;
    vs_free(w, store, id, body_slot(node.body))
}

/// Teardown follows the tile chain, not the version graph, so a damaged
/// record can never keep a tile alive.
pub fn vs_drop_tiles(w: &mut Workspace, store: &mut VersionStore) -> Result<(), Error> {
    let mut cur = store.tail;
    let mut seen = 0u64;
    loop {
        let Some(block) = cur else {
            break;
        };
        if seen >= w.meta.high {
            return Err(Error::Corrupt);
        }
        seen += 1;
        let slot = load_block(w, block, MetaKind::Versions)?;
        let prev = load_u64_le(&w.meta.bytes[slot.raw as usize], 16);
        free_block(w, block)?;
        cur = if prev == 0 {
            None
        } else {
            Some(BlockId { raw: prev })
        };
    }
    store.tail = None;
    store.used = 0;
    store.recycled = None;
    Ok(())
}

// ---- frames owned by private versions ---------------------------------------
#[inline]
pub fn private_tag(page: PageId, v: VersionId) -> Tag {
    Tag {
        page,
        version: VersionKey::Private(v),
    }
}

pub fn restamp(p: &mut Pager, slot: FrameId) -> Result<Ticket, Error> {
    let stamp = tick(&mut p.clock)?;
    let Some(old) = p.pool.frames[slot.raw as usize] else {
        return Err(Error::Corrupt);
    };
    let f = stamped_unchecked_frame(old, stamp);
    p.pool.frames[slot.raw as usize] = Some(f);
    Ok(ticket_for(slot, f))
}

/// Rename a resident frame in place with a fresh incarnation. The bytes
/// stay; every older ticket for either tag dies.
pub fn retag_frame(p: &mut Pager, from: Tag, to: Tag) -> Result<bool, Error> {
    let Some(at) = bucket(&p.pool, from) else {
        return Ok(false);
    };
    if p.pool.buckets[at as usize].frame.raw == NO_FRAME {
        return Ok(false);
    }
    let h = tag_hash(to);
    let Some(chk) = probe(&p.pool, to, h) else {
        return Err(Error::Corrupt);
    };
    if p.pool.buckets[chk as usize].frame.raw != NO_FRAME {
        return Err(Error::Corrupt);
    }
    let stamp = tick(&mut p.clock)?;
    retag_bucket_hashed(&mut p.pool, at, to, h, stamp, true)
}

/// Install p.io.fork as the bytes of a fresh private tag.
pub fn place_fork(p: &mut Pager, page: PageId, v: VersionId) -> Result<Ticket, Error> {
    let tag = private_tag(page, v);
    if p.io.fork.len() as u64 != p.pool.geometry.size || resident(&p.pool, tag).is_some() {
        return Err(Error::Corrupt);
    }
    let slot = reserve_frame(p)?;
    let stamp = tick(&mut p.clock)?;
    load_bytes(&mut p.pool, slot, tag, stamp, &p.io.fork)
}

/// Overwrite a current private frame with p.io.fork.
pub fn store_fork(p: &mut Pager, t: Ticket) -> Result<Ticket, Error> {
    require_current(&p.pool, t)?;
    let size = p.pool.geometry.size;
    if p.io.fork.len() as u64 != size || !matches!(t.tag.version, VersionKey::Private(_)) {
        return Err(Error::Corrupt);
    }
    let (slab, base) = slab_address(p.pool.geometry, t.slot);
    copy_bytes(
        &mut p.pool.slabs[slab.raw as usize],
        base,
        &p.io.fork,
        0,
        size,
    );
    restamp(p, t.slot)
}

/// The initial bytes of a non-Existing write, staged in p.io.fork.
/// Reuse keeps the trailer and clears the reusable area; Extend clears
/// everything except the trailer of a still committed physical address.
pub fn stage_init(p: &mut Pager, page: PageId, cause: WriteCause) -> Result<(), Error> {
    let g = p.pool.geometry;
    p.io.fork.clear();
    match cause {
        WriteCause::Existing => Err(Error::Corrupt),
        WriteCause::Reuse => {
            let t = fetch(p, page, VisibilityAt::Current, ReadHint::Seek)?;
            p.io.fork.extend_from_slice(frame_view(&p.pool, t)?);
            for i in page_header_off(page.raw)..g.usable {
                p.io.fork[i as usize] = 0;
            }
            Ok(())
        }
        WriteCause::Extend => {
            if (page.raw as u64) <= extent_pages(p.snap.head)
                && !matches!(p.snap.head.extent, Extent::Virtual)
            {
                let t = fetch(p, page, VisibilityAt::Committed, ReadHint::Seek)?;
                p.io.fork.extend_from_slice(frame_view(&p.pool, t)?);
                for i in 0..g.usable {
                    p.io.fork[i as usize] = 0;
                }
                Ok(())
            } else {
                p.io.fork.resize(g.size as usize, 0);
                Ok(())
            }
        }
        WriteCause::FirstPage => {
            let t = fetch(p, page, VisibilityAt::Current, ReadHint::Seek)?;
            p.io.fork.extend_from_slice(frame_view(&p.pool, t)?);
            Ok(())
        }
    }
}

// ---- transaction levels -----------------------------------------------------
pub fn top_level(p: &Pager) -> Result<LevelId, Error> {
    let n = p.edits.levels.len() as u64;
    if n == 0 {
        return Err(Error::Transaction);
    }
    Ok(LevelId {
        raw: (n - 1) as u32,
    })
}

pub fn vs_genesis(p: &Pager) -> bool {
    matches!(p.snap.base, Base::Virtual) && matches!(p.snap.head.extent, Extent::Virtual)
}

pub fn vs_proven(p: &Pager) -> bool {
    match p.proof {
        Proof::Closed(lease, snap) => lease == p.lease.id && snap == p.snap.id,
        _ => false,
    }
}

/// ASCII case-folded FNV-1a hash matching `std.text.eq_ignore_ascii_case`.
pub fn ident_hash(s: &str) -> u64 {
    let mut h = FNV_BASIS;
    for i in 0..s.len() as u64 {
        h = (h ^ s.as_bytes()[i as usize].to_ascii_lowercase() as u64).wrapping_mul(FNV_PRIME);
    }
    h
}

pub fn level_name_bucket(name: &LevelName, mask: u64) -> Option<u64> {
    if let LevelName::Named(n) = name {
        return Some(ident_hash(n) & mask);
    }
    None
}

/// Build the descending LIFO bucket chains for all existing named levels.
/// Index 0 is always the root level, so 0 acts as the empty-chain sentinel.
pub fn index_named_levels(edits: &mut Versions) {
    let mut heads = vec![0; VS_NAME_BUCKETS as usize];
    let mask = VS_NAME_BUCKETS - 1;
    for i in 1..edits.levels.len() as u64 {
        let Some(b) = level_name_bucket(&edits.levels[i as usize].name, mask) else {
            continue;
        };
        edits.levels[i as usize].prev_named = heads[b as usize];
        edits.levels[i as usize].name_bucket = b as u32;
        heads[b as usize] = i as u32;
    }
    edits.named_heads = heads;
}

pub fn truncate_levels(edits: &mut Versions, target: u64) {
    let mut k = edits.levels.len() as u64;
    if k <= target {
        return;
    }
    let indexed = !edits.named_heads.is_empty();
    while k > target {
        k -= 1;
        if matches!(edits.levels[k as usize].name, LevelName::Named(_)) {
            edits.named_marks -= 1;
            if indexed {
                let b = edits.levels[k as usize].name_bucket as u64;
                edits.named_heads[b as usize] = edits.levels[k as usize].prev_named;
            }
        }
    }
    edits.levels.truncate(target as usize);
}

pub fn clear_levels(edits: &mut Versions) {
    edits.levels.clear();
    edits.named_marks = 0;
    edits.wrote = false;
    if !edits.named_heads.is_empty() {
        edits.named_heads = Vec::new();
    }
}

pub fn poison(p: &mut Pager) {
    p.phase = Phase::Poisoned;
}

/// Transition `p.phase` while keeping `.Poisoned` absorbing so no caller can
/// clear a poisoned pager back to a live phase.
pub fn set_phase(p: &mut Pager, next: Phase) -> Result<(), Error> {
    if matches!(p.phase, Phase::Poisoned) {
        return Err(Error::Io);
    }
    p.phase = next;
    Ok(())
}

/// A read-only connection keeps `Phase.Snapshot` and `edits.live == .None`
/// while tracking its explicit transaction and savepoint stack in `levels`.
pub fn in_read_tx(p: &Pager) -> bool {
    !writer_access(p.lease.access)
        && matches!(p.phase, Phase::Snapshot)
        && !p.edits.levels.is_empty()
        && p.edits.live.is_none()
}

/// No file is written on BEGIN. A writer needs the closed proof of this
/// lease and snapshot, or the checked virtual genesis. A reader opens an
/// explicit or outer-savepoint snapshot transaction without entering Editing.
pub fn begin(p: &mut Pager, kind: Transaction) -> Result<(), Error> {
    if !matches!(p.phase, Phase::Snapshot) || !p.edits.levels.is_empty() || p.edits.live.is_some() {
        return Err(Error::Transaction);
    }
    if p.edits.heads.count != 0
        || !p.work.nodes.is_empty()
        || p.edits.store.tail.is_some()
        || p.edits.named_marks != 0
        || !p.edits.named_heads.is_empty()
        || p.edits.wrote
    {
        return Err(Error::Corrupt);
    }
    let start = p.snap.head;
    if !writer_access(p.lease.access) {
        if matches!(kind, Transaction::Auto) {
            p.err_primary = ABI_READONLY;
            return Err(Error::Transaction);
        }
        p.edits.levels.push(Level {
            name: LevelName::Root,
            first: None,
            start,
            schema: p.schema_epoch,
            prev_named: 0,
            name_bucket: 0,
        });
        p.edits.tx = kind;
        return Ok(());
    }
    if !vs_proven(p) {
        if !vs_genesis(p) {
            return Err(Error::Transaction);
        }
        p.proof = Proof::Closed(p.lease.id, p.snap.id);
    }
    p.edits.levels.push(Level {
        name: LevelName::Root,
        first: None,
        start,
        schema: p.schema_epoch,
        prev_named: 0,
        name_bucket: 0,
    });
    p.edits.live = Some(start);
    p.edits.tx = kind;
    p.io.proof_run = None;
    edit_memo_reset(p);
    seq_cache_clear(&mut p.edits.seq);
    set_phase(p, Phase::Editing)
}

/// A mark saves the live head by value and the schema epoch. O(1)
/// excluding the name; no page, image or file is touched.
pub fn push_mark(p: &mut Pager, name: LevelName) -> Result<LevelId, Error> {
    let start = if in_read_tx(p) {
        if !matches!(name, LevelName::Named(_)) {
            return Err(Error::Transaction);
        }
        p.snap.head
    } else {
        if !matches!(p.phase, Phase::Editing) {
            return Err(Error::Transaction);
        }
        let Some(live) = p.edits.live else {
            return Err(Error::Corrupt);
        };
        if matches!(name, LevelName::Root) {
            return Err(Error::Transaction);
        }
        live
    };
    let is_named = matches!(name, LevelName::Named(_));
    if is_named && p.edits.named_marks >= VS_NAMED_MARKS {
        return Err(Error::ResourceLimit);
    }
    let idx = p.edits.levels.len() as u64;
    if idx == 0 {
        return Err(Error::Corrupt);
    }
    if idx > u32::MAX as u64 {
        return Err(Error::ResourceLimit);
    }
    if is_named && p.edits.named_heads.is_empty() && idx >= VS_NAME_INDEX_MIN {
        index_named_levels(&mut p.edits);
    }
    let mut prev_named: u32 = 0;
    let mut name_bucket: u32 = 0;
    let buckets = p.edits.named_heads.len() as u64;
    if is_named
        && buckets != 0
        && let Some(b) = level_name_bucket(&name, buckets - 1)
    {
        prev_named = p.edits.named_heads[b as usize];
        name_bucket = b as u32;
        p.edits.named_heads[b as usize] = idx as u32;
    }
    p.edits.levels.push(Level {
        name,
        first: None,
        start,
        schema: p.schema_epoch,
        prev_named,
        name_bucket,
    });
    if is_named {
        p.edits.named_marks += 1;
    }
    Ok(LevelId { raw: idx as u32 })
}

/// The latest identifier-equal name wins.
pub fn mark_named(p: &Pager, name: &str) -> Result<LevelId, Error> {
    if !matches!(p.phase, Phase::Editing) && !in_read_tx(p) {
        return Err(Error::Transaction);
    }
    if p.edits.named_marks == 0 {
        return Err(Error::Transaction);
    }
    let buckets = p.edits.named_heads.len() as u64;
    if buckets != 0 {
        let mut cur = p.edits.named_heads[(ident_hash(name) & (buckets - 1)) as usize];
        while cur != 0 {
            if let LevelName::Named(n) = &p.edits.levels[cur as usize].name
                && n.eq_ignore_ascii_case(name)
            {
                return Ok(LevelId { raw: cur });
            }
            cur = p.edits.levels[cur as usize].prev_named;
        }
        return Err(Error::Transaction);
    }
    let mut i = p.edits.levels.len() as u64;
    while i > 0 {
        i -= 1;
        if let LevelName::Named(n) = &p.edits.levels[i as usize].name
            && n.eq_ignore_ascii_case(name)
        {
            return Ok(LevelId { raw: i as u32 });
        }
    }
    Err(Error::Transaction)
}

pub fn head_of(p: &mut Pager, page: PageId) -> Result<Option<VersionId>, Error> {
    if p.edits.heads.count == 0 {
        return Ok(None);
    }
    let d = p.edits.heads;
    match lookup_entry(&mut p.work, d, page)? {
        Some(e) => match e {
            Entry::Head(v) => Ok(Some(v)),
            _ => Err(Error::Corrupt),
        },
        None => Ok(None),
    }
}

pub fn set_head(p: &mut Pager, page: PageId, v: Option<VersionId>) -> Result<(), Error> {
    edit_memo_drop(p, page.raw);
    let value = match v {
        Some(id) => Some(Entry::Head(id)),
        None => None,
    };
    set_entry(&mut p.work, &mut p.edits.heads, page, value)
}

#[inline]
pub fn next_page(g: Geometry, n: u64) -> u64 {
    if n + 1 == lock_page(g) {
        return n + 2;
    }
    n + 1
}

/// Mints the right to write one page. [[permit_new]] mints the same right from a detached grant.
pub fn permit_page(p: &Pager, id: PageId, cause: WriteCause) -> Result<Permit, Error> {
    require_edit(p)?;
    let Some(live) = p.edits.live else {
        return Err(Error::Corrupt);
    };
    let g = p.pool.geometry;
    let n = extent_pages(live);
    let _ = page_id(g, id.raw as u64, MAX_DB_PAGES)?;
    let ok = match cause {
        WriteCause::Existing => !matches!(live.extent, Extent::Virtual) && (id.raw as u64) <= n,
        WriteCause::Reuse => {
            !matches!(live.extent, Extent::Virtual) && (id.raw as u64) <= n && id.raw != 1
        }
        WriteCause::Extend => {
            !matches!(live.extent, Extent::Virtual) && id.raw as u64 == next_page(g, n)
        }
        WriteCause::FirstPage => matches!(live.extent, Extent::Virtual) && id.raw == 1,
    };
    if !ok {
        return Err(Error::Corrupt);
    }
    Ok(Permit {
        page: id,
        cause,
        revision: p.mutation,
    })
}

/// The only write barrier. Reuse the current level's version, or link a
/// new node above the previous head and fork; never overwrite the sole
/// protected copy of an older private or committed page.
pub fn writable(p: &mut Pager, permit: Permit) -> Result<WriteTicket, Error> {
    let Permit {
        page,
        cause,
        revision,
    } = permit;
    require_edit(p)?;
    if revision != p.mutation {
        return Err(Error::Corrupt);
    }
    seq_cache_touch(&mut p.edits.seq, page);
    let level = top_level(p)?;
    let Some(live) = p.edits.live else {
        return Err(Error::Corrupt);
    };
    let result: Result<_, Error> = (|| {
        let head = head_of(p, page)?;
        if let Some(h) = head {
            let v = h;
            let node = get_version(&mut p.work, v)?;
            if node.page != page {
                return Err(Error::Corrupt);
            }
            if node.owner == level {
                if node.proven_changed {
                    let mut cleared = node;
                    cleared.proven_changed = false;
                    put_version(&mut p.work, v, cleared)?;
                }
                if !matches!(cause, WriteCause::Existing) {
                    stage_init(p, page, cause)?;
                    vs_extend(p, page, cause)?;
                }
                let t = fetch(p, page, VisibilityAt::Current, ReadHint::Seek)?;
                if t.tag.version != VersionKey::Private(v) {
                    return Err(Error::Corrupt);
                }
                let ticket = if matches!(cause, WriteCause::Existing) {
                    t
                } else {
                    store_fork(p, t)?
                };
                p.mutation = tick(&mut p.clock)?;
                return Ok(WriteTicket {
                    frame: ticket,
                    version: v,
                });
            }
        }
        let first = p.edits.levels[level.raw as usize].first;
        let id = add_version(
            &mut p.work,
            &mut p.edits.store,
            VersionNode {
                page,
                owner: level,
                prior: head,
                next: first,
                body: Body::Resident(None),
                proven_changed: false,
            },
        )?;
        let ticket = if matches!(cause, WriteCause::Existing) {
            let src = fetch(p, page, VisibilityAt::Current, ReadHint::Seek)?;
            fork_frame(p, src, id)?
        } else {
            stage_init(p, page, cause)?;
            place_fork(p, page, id)?
        };
        set_head(p, page, Some(id))?;
        p.edits.levels[level.raw as usize].first = Some(id);
        vs_extend(p, page, cause)?;
        edit_memo_note(p, ticket);
        p.mutation = tick(&mut p.clock)?;
        let _ = live;
        Ok(WriteTicket {
            frame: ticket,
            version: id,
        })
    })();
    if result.is_err() {
        p.phase = Phase::Poisoned;
    }
    result
}
