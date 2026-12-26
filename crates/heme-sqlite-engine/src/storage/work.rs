use crate::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MetaKind {
    Radix,
    Bits,
    Versions,
    Recycled,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Residency {
    Clean,
    Modified,
}

#[derive(Clone, Copy, Debug)]
pub struct MetaTag {
    pub id: BlockId,
    pub kind: MetaKind,
    pub state: Residency,
    pub use_at: Epoch,
}

#[derive(Debug)]
pub struct MetaCache {
    pub bytes: Vec<Bytes>,
    pub tags: Vec<Option<MetaTag>>,
    pub buckets: Vec<Option<MetaSlotId>>,
    pub high: u64,
    pub free: Option<BlockId>,
}

#[derive(Clone, Copy, Debug)]
pub struct PrivateFile {
    pub id: FileId,
    pub read: i32,
    pub write: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScratchRole {
    Metadata,
    Bodies,
    Spool,
}

/// Memory: a private volume's scratch stays in this process, one buffer per role.
#[derive(Debug)]
pub enum ScratchPolicy {
    ReadOnly,
    Directory(String),
    Memory,
}

#[derive(Clone, Copy, Debug)]
pub struct WorkLimits {
    pub flat_keys: u32,
    pub hot_versions: u32,
    pub claim_blocks: u32,
    pub meta_tiles: u32,
}

/// Private I/O counters: body and metadata-tile records actually read or
/// written. Committed-file reads are counted by Pager.bytes_read instead.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PrivateIo {
    pub body_reads: u64,
    pub body_writes: u64,
    pub tile_reads: u64,
    pub tile_writes: u64,
}

#[derive(Debug)]
pub struct Workspace {
    pub policy: ScratchPolicy,
    pub limits: WorkLimits,
    pub io: PrivateIo,
    pub meta: MetaCache,
    pub transfer: Bytes,
    pub meta_file: Option<PrivateFile>,
    pub bodies: Option<PrivateFile>,
    pub spool_file: Option<PrivateFile>,
    pub spool_top: u64,
    pub body_high: u64,
    pub heads: FlatTable,
    pub source: FlatTable,
    pub nodes: Vec<Version>,
    pub bits: ClaimBank,
    /// The Memory policy's role buffers, indexed by ws_role once ensured.
    pub scratch: Vec<Bytes>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DirectoryKind {
    Heads,
    Frames,
    UndoOffsets,
}

#[derive(Clone, Copy, Debug)]
pub enum Entry {
    Head(VersionId),
    Frame(WalFrame),
    UndoOffset(u64),
}

#[derive(Clone, Copy, Debug)]
pub enum DirMode {
    Flat,
    Tiled(BlockId),
}

#[derive(Clone, Copy, Debug)]
pub struct Directory {
    pub kind: DirectoryKind,
    pub mode: DirMode,
    pub count: u64,
}

#[derive(Clone, Copy, Debug)]
pub struct FlatSlot {
    pub key: Option<PageId>,
    pub code: u64,
}

#[derive(Debug)]
pub struct FlatTable {
    pub slots: Vec<FlatSlot>,
    pub ordered: Vec<PageId>,
}

#[derive(Clone, Copy, Debug)]
pub struct RadixScan {
    pub stack: [Option<BlockId>; 4],
    pub next: [u32; 4],
    pub level: u32,
    pub prefix: u32,
}

#[derive(Clone, Copy, Debug)]
pub enum DirScan {
    Flat(u32),
    Tiled(RadixScan),
}

#[derive(Clone, Copy, Debug)]
pub enum PageLookup {
    Indexed(Directory),
    Replay(u64),
}

#[derive(Clone, Copy, Debug)]
pub enum ClaimPart {
    Empty,
    Hot(ClaimSlotId),
    Cold(BlockId),
}

#[derive(Debug)]
pub struct ClaimBank {
    pub chunks: Vec<ClaimPart>,
    pub blocks: Vec<[u64; 512]>,
}

#[derive(Clone, Copy, Debug)]
pub struct Claims {
    pub count: u64,
}

// ---------------------------------------------------------------------------
// Bounded metadata and private storage
//
// Spill uses one lazily opened, verified, unlinked descriptor pair per
// role. No tile view survives another workspace call.
// ---------------------------------------------------------------------------
/// The 32-byte envelope: LE32 kind at 0, LE32 size at 4, LE64 physical id at 8,
/// LE64 identity at 16, LE32 checksum pair at 24/28 over the first 24 bytes
/// continued over the exact payload.
pub const WS_META_HEAD: u64 = 32;

/// One resident metadata tile: a 4096-byte payload behind the envelope.
pub const WS_META_TILE: u64 = 4096;

/// A whole metadata record: envelope plus tile.
pub const WS_META_RECORD: u64 = WS_META_HEAD + WS_META_TILE;

/// Page bodies carry kind 6 (`MetaKind` occupies 1..4).
pub const WS_BODY_KIND: u32 = 6;

/// A radix tile holds 512 little-endian 64-bit words; the top tile uses its first 32.
pub const WS_TILE_WORDS: u64 = WS_META_TILE / 8;

pub const WS_TOP_WORDS: u32 = 32;

/// `WalFrame` is one-based and never the protocol's 0xffff_ffff sentinel.
pub const WS_FRAME_MAX: u64 = FRAME_LIMIT as u64;

/// Every direct claim group in the 32-bit page domain: 2^32 / 2^15.
pub const WS_CLAIM_GROUPS: u64 = 131_072;

/// The most direct `[u64; 512]` bit blocks one proof may hold.
pub const WS_CLAIM_DIRECT: u64 = 512;

/// The smallest flat table: 16 open-addressed slots at half load.
pub const WS_FIRST_SLOTS: u64 = 16;

/// Scratch files are created with owner-only permission bits (0o600).
pub const WS_SCRATCH_MODE: u32 = 384;

/// Opens the private file `role` needs and adopts it exactly once. The name is
/// removed before the first data write, so no durable scratch name survives.
pub fn ensure_private(w: &mut Workspace, role: ScratchRole) -> Result<(), Error> {
    if matches!(w.policy, ScratchPolicy::Memory) {
        while w.scratch.len() < 3 {
            w.scratch.push(Bytes::new());
        }
        return Ok(());
    }
    if ws_slot(w, role).is_some() {
        return Ok(());
    }
    let made = ws_open_role(w, role)?;
    match role {
        ScratchRole::Metadata => {
            w.meta_file = Some(made);
            Ok(())
        }
        ScratchRole::Bodies => {
            w.bodies = Some(made);
            Ok(())
        }
        ScratchRole::Spool => {
            w.spool_file = Some(made);
            Ok(())
        }
    }
}

/// Releases every private descriptor the workspace still owns, reader first.
pub fn close_workspace(mut w: Workspace) {
    ws_close_slot(&mut w.spool_file);
    ws_close_slot(&mut w.bodies);
    ws_close_slot(&mut w.meta_file);
}

/// Fresh and recycled slots start dirty. No write/read round trip to
/// establish a zero tile; only a modified victim needs backing storage.
pub fn alloc_block(w: &mut Workspace, kind: MetaKind) -> Result<BlockId, Error> {
    if matches!(kind, MetaKind::Recycled) {
        return Err(Error::Corrupt);
    }
    if matches!(w.policy, ScratchPolicy::ReadOnly) {
        return Err(Error::ResourceLimit);
    }
    if let Some(head) = w.meta.free {
        let slot = ws_meta_slot(w, head)?;
        let Some(tag) = w.meta.tags[slot.raw as usize] else {
            return Err(Error::Corrupt);
        };
        if !matches!(tag.kind, MetaKind::Recycled) {
            return Err(Error::Corrupt);
        }
        let link = load_u64_le(&w.meta.bytes[slot.raw as usize], 0);
        if link == head.raw || link > w.meta.high {
            return Err(Error::Corrupt);
        }
        ws_reset(w, slot, head, kind)?;
        w.meta.free = if link == 0 {
            None
        } else {
            Some(BlockId { raw: link })
        };
        return Ok(head);
    }
    if w.meta.high >= MAX_FILE_LEN / WS_META_RECORD {
        return Err(Error::ResourceLimit);
    }
    let id = BlockId {
        raw: w.meta.high + 1,
    };
    let slot = ws_meta_reserve(w)?;
    ws_reset(w, slot, id, kind)?;
    ws_meta_link(w, slot, id)?;
    w.meta.high = id.raw;
    Ok(id)
}

/// A verified fault stays clean on reads. Mutators mark the slot before
/// releasing it; no tile borrow may survive the next workspace operation.
pub fn load_block(w: &mut Workspace, id: BlockId, kind: MetaKind) -> Result<MetaSlotId, Error> {
    if matches!(kind, MetaKind::Recycled) {
        return Err(Error::Corrupt);
    }
    let slot = ws_meta_slot(w, id)?;
    let Some(tag) = w.meta.tags[slot.raw as usize] else {
        return Err(Error::Corrupt);
    };
    if tag.kind != kind {
        return Err(Error::Corrupt);
    }
    Ok(slot)
}

pub fn free_block(w: &mut Workspace, id: BlockId) -> Result<(), Error> {
    let slot = ws_meta_slot(w, id)?;
    let Some(tag) = w.meta.tags[slot.raw as usize] else {
        return Err(Error::Corrupt);
    };
    if matches!(tag.kind, MetaKind::Recycled) {
        return Err(Error::Corrupt);
    }
    ws_reset(w, slot, id, MetaKind::Recycled)?;
    if let Some(prior) = w.meta.free {
        store_u64_le(&mut w.meta.bytes[slot.raw as usize], 0, prior.raw);
    }
    w.meta.free = Some(id);
    Ok(())
}

pub fn flat_get(t: &FlatTable, key: PageId) -> Option<u64> {
    let Some(i) = ws_flat_index(&t.slots, key) else {
        return None;
    };
    Some(t.slots[i as usize].code)
}

/// A hit in the flat representation is one table lookup; a tiled one walks four
/// radix digits, faulting at most one tile per level.
pub fn lookup_entry(w: &mut Workspace, d: Directory, key: PageId) -> Result<Option<Entry>, Error> {
    if key.raw == 0 || key.raw as u64 > MAX_DB_PAGES {
        return Err(Error::Corrupt);
    }
    let mode = d.mode;
    match mode {
        DirMode::Flat => match ws_flat_get(w, d.kind, key) {
            Some(code) => Ok(Some(ws_decode(d.kind, code)?)),
            None => Ok(None),
        },
        DirMode::Tiled(root) => match ws_radix_lookup(w, root, key)? {
            Some(code) => Ok(Some(ws_decode(d.kind, code)?)),
            None => Ok(None),
        },
    }
}

/// Inserts, updates or deletes one key. A new distinct key past the flat cap
/// converts the directory once; an overwrite at the cap stays flat, and a
/// read-only workspace reports `ResourceLimit` without touching the map.
pub fn set_entry(
    w: &mut Workspace,
    d: &mut Directory,
    key: PageId,
    value: Option<Entry>,
) -> Result<(), Error> {
    if key.raw == 0 || key.raw as u64 > MAX_DB_PAGES {
        return Err(Error::Corrupt);
    }
    let code = match value {
        Some(entry) => ws_encode(d.kind, entry)?,
        None => 0,
    };
    let mode = d.mode;
    match mode {
        DirMode::Flat => ws_flat_store(w, d, key, code),
        DirMode::Tiled(root) => ws_tiled_store(w, d, root, key, code),
    }
}

/// Flat directories gather keys once after a key-set change. A tiled
/// directory is already ordered and has no resident key list.
pub fn order_dir(w: &mut Workspace, d: Directory) -> Result<(), Error> {
    if matches!(d.mode, DirMode::Tiled(_)) {
        return Ok(());
    }
    if matches!(d.kind, DirectoryKind::Heads) {
        ws_order_gather(&mut w.heads, d.count)
    } else {
        ws_order_gather(&mut w.source, d.count)
    }
}

pub fn radix_start(root: BlockId) -> RadixScan {
    RadixScan {
        stack: [Some(root), None, None, None],
        next: [0, 0, 0, 0],
        level: 0,
        prefix: 0,
    }
}

pub fn scan_dir(d: Directory) -> DirScan {
    match d.mode {
        DirMode::Flat => DirScan::Flat(0),
        DirMode::Tiled(root) => DirScan::Tiled(radix_start(root)),
    }
}

/// Yields the next key in strictly increasing order, repeatably, advancing the
/// caller's cursor in place.
pub fn next_entry(
    w: &mut Workspace,
    d: Directory,
    scan: &mut DirScan,
) -> Result<Option<(PageId, Entry)>, Error> {
    let start = *scan;
    match start {
        DirScan::Flat(pos) => {
            let step = ws_next_flat(w, d, pos)?;
            *scan = DirScan::Flat(step.1);
            Ok(step.0)
        }
        DirScan::Tiled(radix) => {
            let step = ws_next_tiled(w, d, radix)?;
            *scan = DirScan::Tiled(step.1);
            Ok(step.0)
        }
    }
}

/// Yields the next entry in arbitrary order (no gather/sort on flat directories),
/// advancing the caller's cursor in place.
pub fn next_entry_raw(
    w: &mut Workspace,
    d: Directory,
    scan: &mut DirScan,
) -> Result<Option<(PageId, Entry)>, Error> {
    let start = *scan;
    match start {
        DirScan::Flat(pos) => {
            let slots = if matches!(d.kind, DirectoryKind::Heads) {
                &w.heads.slots
            } else {
                &w.source.slots
            };
            let mut i = pos as u64;
            while i < slots.len() as u64 {
                let s = slots[i as usize];
                i += 1;
                if let Some(k) = s.key {
                    *scan = DirScan::Flat(i as u32);
                    return Ok(Some((k, ws_decode(d.kind, s.code)?)));
                }
            }
            *scan = DirScan::Flat(i as u32);
            Ok(None)
        }
        DirScan::Tiled(radix) => {
            let step = ws_next_tiled(w, d, radix)?;
            *scan = DirScan::Tiled(step.1);
            Ok(step.0)
        }
    }
}

/// Drops a whole directory: every tile bottom-up, then both backings, and the
/// descriptor returns to the empty flat shape.
pub fn drop_dir(w: &mut Workspace, d: &mut Directory) -> Result<(), Error> {
    let mode = d.mode;
    match mode {
        DirMode::Flat => {
            // Each commit drops its heads: they keep their slots for the next.
            if matches!(d.kind, DirectoryKind::Heads) {
                ws_flat_reset(&mut w.heads);
            } else {
                ws_flat_clear(w, d.kind);
            }
        }
        DirMode::Tiled(root) => {
            ws_radix_free(w, root)?;
            ws_flat_clear(w, d.kind);
        }
    }
    d.mode = DirMode::Flat;
    d.count = 0;
    Ok(())
}

/// Claims one incoming edge: `b = page-1`, group `b>>15`, word `(b>>6)&511`,
/// bit `b&63`. A second incoming edge is `Corrupt`; only the first increments
/// the count. The first 512 groups stay in place as resident bit blocks.
pub fn claim(w: &mut Workspace, c: &mut Claims, page: PageId) -> Result<(), Error> {
    if !claim_first(w, c, page)? {
        return Err(Error::Corrupt);
    };
    Ok(())
}

/// Claims `page` only when its bit is absent, returning true when it was new
/// and false for a duplicate without changing any bit or the count. Callers
/// that count distinct pages over repeats use this; admission uses [[claim]].
pub fn claim_first(w: &mut Workspace, c: &mut Claims, page: PageId) -> Result<bool, Error> {
    if page.raw == 0 || page.raw as u64 > MAX_DB_PAGES {
        return Err(Error::Corrupt);
    }
    let b = page.raw as u64 - 1;
    let group = b >> 15;
    if group >= WS_CLAIM_GROUPS {
        return Err(Error::Corrupt);
    }
    let word = (b >> 6) & 511;
    let mask = 1u64 << (b & 63);
    if (w.bits.chunks.len() as u64) <= group {
        w.bits
            .chunks
            .reserve((group + 1 - w.bits.chunks.len() as u64) as usize);
        while (w.bits.chunks.len() as u64) <= group {
            w.bits.chunks.push(ClaimPart::Empty);
        }
    }
    let part = w.bits.chunks[group as usize];
    match part {
        ClaimPart::Hot(slot) => Ok(ws_claim_block(w, c, slot, word, mask)),
        ClaimPart::Cold(id) => ws_claim_tile(w, c, id, word, mask),
        ClaimPart::Empty => {
            if (w.bits.blocks.len() as u64) < w.limits.claim_blocks as u64 {
                if w.bits.blocks.len() as u64 >= WS_CLAIM_DIRECT {
                    return Err(Error::ResourceLimit);
                }
                let slot = ClaimSlotId {
                    raw: w.bits.blocks.len() as u64 as u32,
                };
                w.bits.blocks.push([0; 512]);
                w.bits.chunks[group as usize] = ClaimPart::Hot(slot);
                Ok(ws_claim_block(w, c, slot, word, mask))
            } else {
                let id = alloc_block(w, MetaKind::Bits)?;
                w.bits.chunks[group as usize] = ClaimPart::Cold(id);
                ws_claim_tile(w, c, id, word, mask)
            }
        }
    }
}

/// Releases both claim vectors, recycles every cold block and resets the
/// descriptor. The proof's edge count is certified by its caller first.
pub fn finish_claims(w: &mut Workspace, c: &mut Claims) -> Result<(), Error> {
    for i in 0..w.bits.chunks.len() as u64 {
        if let ClaimPart::Cold(id) = w.bits.chunks[i as usize] {
            let block = id;
            free_block(w, block)?;
            w.bits.chunks[i as usize] = ClaimPart::Empty;
        }
    }
    w.bits = ClaimBank {
        chunks: Vec::new(),
        blocks: Vec::new(),
    };
    c.count = 0;
    Ok(())
}

/// Writes one page body at a fixed `(BodyId-1)*(32+len)` slot: envelope, then the
/// exact payload. A spare body is overwritten in place and never grows the high
/// water mark; a new body's locator moves only after every byte landed.
pub fn spill_body(
    w: &mut Workspace,
    spare: Option<BodyId>,
    id: PageId,
    page: &[u8],
) -> Result<BodyId, Error> {
    if id.raw == 0 {
        return Err(Error::Corrupt);
    }
    let size = page.len() as u64;
    if !page_size_valid(size) || id.raw as u64 > MAX_DB_PAGES {
        return Err(Error::Corrupt);
    }
    ensure_private(w, ScratchRole::Bodies)?;
    let body = match spare {
        Some(kept) => {
            if kept.raw == 0 || kept.raw > w.body_high {
                return Err(Error::Corrupt);
            }
            kept
        }
        None => {
            if w.body_high >= MAX_FILE_LEN / (size + WS_META_HEAD) {
                return Err(Error::ResourceLimit);
            }
            BodyId {
                raw: w.body_high + 1,
            }
        }
    };
    let stride = size + WS_META_HEAD;
    if body.raw > MAX_FILE_LEN / stride {
        return Err(Error::ResourceLimit);
    }
    let at = (body.raw - 1) * stride;
    ws_seal(WS_BODY_KIND, body.raw, id.raw as u64, page, &mut w.transfer)?;
    let file = ws_slot(w, ScratchRole::Bodies);
    ws_put(file, &mut w.scratch, ScratchRole::Bodies, at, &w.transfer)?;
    w.io.body_writes += 1;
    if spare.is_none() {
        w.body_high = body.raw;
    }
    Ok(body)
}

/// Transaction teardown: forgets every spilled body and gives the unlinked
/// spill file's (or memory buffer's) bytes back. Truncation only reclaims
/// space; a failure leaves stale records no locator can reach, so it never
/// fails the commit or rollback that tears the transaction down.
pub fn reset_bodies(w: &mut Workspace) {
    if w.body_high != 0 {
        if !w.scratch.is_empty() {
            w.scratch[ws_role(ScratchRole::Bodies) as usize] = Bytes::new();
        } else if let Some(file) = w.bodies {
            let _ = fd_io(file.write, |fd| fs::truncate(fd, 0));
        }
    }
    w.body_high = 0;
}

/// Rewinds the spool watermark to `floor`, trimming an oversized in-memory
/// spool buffer back to empty once the outermost consumer finishes with it.
pub fn rewind_spool(w: &mut Workspace, floor: u64) {
    w.spool_top = floor;
    if floor == 0 && !w.scratch.is_empty() {
        let i = ws_role(ScratchRole::Spool);
        if w.scratch[i as usize].capacity() as u64 > SS_KEEP_BYTES {
            w.scratch[i as usize] = Bytes::new();
        }
        w.scratch[i as usize].clear();
    }
}

/// Reads one body back, proving kind, size, both identities and both checksums
/// before a byte reaches `dst`. Any disagreement is `Io`, never a zero page.
pub fn read_body(
    w: &mut Workspace,
    body: BodyId,
    id: PageId,
    size: u64,
    dst: &mut Bytes,
) -> Result<(), Error> {
    if id.raw == 0 || body.raw == 0 || body.raw > w.body_high {
        return Err(Error::Io);
    }
    if !page_size_valid(size) || id.raw as u64 > MAX_DB_PAGES {
        return Err(Error::Io);
    }
    let file = ws_slot(w, ScratchRole::Bodies);
    let stride = size + WS_META_HEAD;
    if body.raw > MAX_FILE_LEN / stride {
        return Err(Error::Io);
    }
    let at = (body.raw - 1) * stride;
    w.io.body_reads += 1;
    ws_get(
        file,
        &w.scratch,
        ScratchRole::Bodies,
        at,
        stride,
        &mut w.transfer,
    )?;
    ws_verify(&w.transfer, WS_BODY_KIND, size, body.raw, id.raw as u64)?;
    dst.clear();
    dst.extend_from_slice(&w.transfer[WS_META_HEAD as usize..stride as usize]);
    Ok(())
}

// ---- private scratch descriptors ------------------------------------------
pub fn ws_slot(w: &Workspace, role: ScratchRole) -> Option<PrivateFile> {
    match role {
        ScratchRole::Metadata => w.meta_file,
        ScratchRole::Bodies => w.bodies,
        ScratchRole::Spool => w.spool_file,
    }
}

pub fn ws_need(w: &Workspace, role: ScratchRole) -> Result<PrivateFile, Error> {
    match ws_slot(w, role) {
        Some(file) => Ok(file),
        None => Err(Error::Io),
    }
}

#[inline]
pub fn ws_role(role: ScratchRole) -> u64 {
    match role {
        ScratchRole::Metadata => 0,
        ScratchRole::Bodies => 1,
        ScratchRole::Spool => 2,
    }
}

/// Writes `src` at `at` in a role's scratch: its Memory buffer once
/// ensured, else its unlinked file.
pub fn ws_put(
    file: Option<PrivateFile>,
    mem: &mut Vec<Bytes>,
    role: ScratchRole,
    at: u64,
    src: &[u8],
) -> Result<(), Error> {
    if mem.is_empty() {
        let Some(f) = file else {
            return Err(Error::Io);
        };
        ws_write(f, at, src)?;
        return Ok(());
    }
    let i = ws_role(role);
    if (mem[i as usize].len() as u64) < at + src.len() as u64 {
        mem[i as usize].resize((at + src.len() as u64) as usize, 0);
    }
    copy_bytes(&mut mem[i as usize], at, src, 0, src.len() as u64);
    Ok(())
}

/// Replaces `dst` with exactly `len` bytes at `at` of a role's scratch.
pub fn ws_get(
    file: Option<PrivateFile>,
    mem: &Vec<Bytes>,
    role: ScratchRole,
    at: u64,
    len: u64,
    dst: &mut Bytes,
) -> Result<(), Error> {
    if mem.is_empty() {
        let Some(f) = file else {
            return Err(Error::Io);
        };
        ws_read(f, at, len, dst)?;
        return Ok(());
    }
    let held = &mem[ws_role(role) as usize];
    if at > held.len() as u64 || len > held.len() as u64 - at {
        return Err(Error::Io);
    }
    dst.clear();
    dst.extend_from_slice(&held[at as usize..(at + len) as usize]);
    Ok(())
}

pub fn ws_close_slot(slot: &mut Option<PrivateFile>) {
    let prior = *slot;
    *slot = None;
    if let Some(held) = prior {
        let mut file = held;
        close_fd(&mut file.read);
        close_fd(&mut file.write);
    }
}

pub fn ws_leaf(role: ScratchRole) -> String {
    match role {
        ScratchRole::Metadata => "bsqlite-meta".to_string(),
        ScratchRole::Bodies => "bsqlite-body".to_string(),
        ScratchRole::Spool => "bsqlite-spool".to_string(),
    }
}

pub fn ws_open_role(w: &Workspace, role: ScratchRole) -> Result<PrivateFile, Error> {
    let ScratchPolicy::Directory(dir) = &w.policy else {
        return Err(Error::Unsupported);
    };
    ws_unlinked(dir, &ws_leaf(role))
}

/// Never clean up a substituted name, including on an open failure.
pub fn ws_unlink(name: &str, id: FileId) -> Result<(), Error> {
    let Some(st) = regular_stat(name)? else {
        return Err(Error::Io);
    };
    if st.file_id() != Some(id) {
        return Err(Error::Io);
    }
    fs::remove(name).map_err(|e| io_to_err(&e))?;
    Ok(())
}

pub fn ws_unlinked(dir: &str, leaf: &str) -> Result<PrivateFile, Error> {
    let (pid, seed) = fs::temp_seed(leaf);
    for attempt in 0u64..64 {
        let name = fs::temp_name(dir, leaf, pid, seed.wrapping_add(attempt));
        let wfd = match fs::open_mode_os(&name, OpenHow::CreateNew, WS_SCRATCH_MODE) {
            Ok(v) => v,
            Err(e) => {
                if matches!(e.kind, IoKind::Exists) {
                    continue;
                }
                return Err(io_to_err(&e));
            }
        };
        let result: Result<_, Error> = (|| {
            let created = match verify_locked_path(&name, wfd, LinkPolicy::AllowAliases) {
                Ok(v) => v,
                Err(e) => {
                    let made = fs::stat_fd(wfd).map_err(|_| e)?;
                    if let Some(held_id) = made.file_id() {
                        let _ = ws_unlink(&name, held_id).ok();
                    }
                    return Err(e);
                }
            };
            let Some(id) = created.file_id() else {
                return Err(Error::Io);
            };
            let rfd = match fs::open(&name, OpenHow::Read) {
                Ok(v) => v,
                Err(e) => {
                    ws_unlink(&name, id)?;
                    return Err(io_to_err(&e));
                }
            };
            let result: Result<_, Error> = (|| {
                let reader = match verify_locked_path(&name, rfd, LinkPolicy::AllowAliases) {
                    Ok(v) => v,
                    Err(e) => {
                        ws_unlink(&name, id)?;
                        return Err(e);
                    }
                };
                if !same_regular_file(created, reader) {
                    let _ = ws_unlink(&name, id).ok();
                    return Err(Error::Io);
                }
                ws_unlink(&name, id)?;
                Ok(PrivateFile {
                    id,
                    read: adopt_fd(rfd),
                    write: adopt_fd(wfd),
                })
            })();
            if result.is_err() {
                close_quiet(rfd);
            }
            result
        })();
        if result.is_err() {
            close_quiet(wfd);
        }
        return result;
    }
    Err(Error::Io)
}

pub fn ws_read(file: PrivateFile, at: u64, len: u64, dst: &mut Bytes) -> Result<(), Error> {
    if file.read < 0 {
        return Err(Error::Io);
    }
    match fd_io(file.read, |fd| read_exact(fd, at, len, dst)) {
        Ok(_) => Ok(()),
        Err(e) => {
            if matches!(e, Error::Full) {
                Err(Error::Full)
            } else {
                Err(Error::Io)
            }
        }
    }
}

pub fn ws_write(file: PrivateFile, at: u64, src: &[u8]) -> Result<(), Error> {
    if file.write < 0 {
        return Err(Error::Io);
    }
    match fd_io(file.write, |fd| write_exact(fd, at, src)) {
        Ok(_) => Ok(()),
        Err(e) => {
            if matches!(e, Error::Full) {
                Err(Error::Full)
            } else {
                Err(Error::Io)
            }
        }
    }
}

// ---- the 32-byte private envelope ------------------------------------------
#[inline]
pub fn ws_kind_code(kind: MetaKind) -> u32 {
    match kind {
        MetaKind::Radix => 1,
        MetaKind::Bits => 2,
        MetaKind::Versions => 3,
        MetaKind::Recycled => 4,
    }
}

/// Stage a complete envelope and payload in the workspace transfer buffer,
/// written whole by ws_put. A partial private write cannot publish a locator.
pub fn ws_seal(
    kind: u32,
    physical: u64,
    identity: u64,
    page: &[u8],
    raw: &mut Bytes,
) -> Result<(), Error> {
    if page.len() as u64 > MAX_PAGE_SIZE {
        return Err(Error::Corrupt);
    }
    raw.clear();
    raw.resize(WS_META_HEAD as usize, 0);
    store_u32_le(raw, 0, kind);
    store_u32_le(raw, 4, page.len() as u64 as u32);
    store_u64_le(raw, 8, physical);
    store_u64_le(raw, 16, identity);
    let seed = wal_cksum(&raw[..24], 0, 0, false);
    let sums = wal_cksum(page, seed.0, seed.1, false);
    store_u32_le(raw, 24, sums.0);
    store_u32_le(raw, 28, sums.1);
    raw.extend_from_slice(page);
    Ok(())
}

pub fn ws_verify(
    raw: &[u8],
    kind: u32,
    size: u64,
    physical: u64,
    identity: u64,
) -> Result<(), Error> {
    if size > u32::MAX as u64 {
        return Err(Error::Io);
    }
    let total = size + WS_META_HEAD;
    if total > MAX_FILE_LEN || raw.len() as u64 != total {
        return Err(Error::Io);
    }
    if load_u32_le(raw, 0) != kind {
        return Err(Error::Io);
    }
    if load_u32_le(raw, 4) as u64 != size {
        return Err(Error::Io);
    }
    if load_u64_le(raw, 8) != physical {
        return Err(Error::Io);
    }
    if load_u64_le(raw, 16) != identity {
        return Err(Error::Io);
    }
    let seed = wal_cksum(&raw[..24], 0, 0, false);
    let sums = wal_cksum(
        &raw[WS_META_HEAD as usize..total as usize],
        seed.0,
        seed.1,
        false,
    );
    if sums.0 != load_u32_le(raw, 24) || sums.1 != load_u32_le(raw, 28) {
        return Err(Error::Io);
    };
    Ok(())
}

// ---- metadata tiles --------------------------------------------------------
pub fn ws_meta_offset(id: BlockId) -> Result<u64, Error> {
    if id.raw == 0 {
        return Err(Error::Corrupt);
    }
    if id.raw > MAX_FILE_LEN / WS_META_RECORD {
        return Err(Error::ResourceLimit);
    }
    Ok((id.raw - 1) * WS_META_RECORD)
}

#[inline]
pub fn ws_meta_home(id: BlockId) -> u64 {
    id.raw.wrapping_mul(0x9E37_79B9_7F4A_7C15)
}

pub fn ws_meta_find(w: &Workspace, id: BlockId) -> Option<MetaSlotId> {
    let n = w.meta.buckets.len() as u64;
    if n == 0 {
        return None;
    }
    let mask = n - 1;
    let mut i = ws_meta_home(id) & mask;
    for _probe in 0..n {
        let Some(slot) = w.meta.buckets[i as usize] else {
            return None;
        };
        let Some(tag) = w.meta.tags[slot.raw as usize] else {
            return None;
        };
        if tag.id == id {
            return Some(slot);
        }
        i = (i + 1) & mask;
    }
    None
}

/// Insertion order is enough for bounded replacement. Hits, in particular
/// scans of several words of one tile, never scan the tag array for an age.
pub fn ws_stamp(w: &Workspace) -> Result<Epoch, Error> {
    let mut clock = Epoch { raw: 0 };
    for &slot in w.meta.tags.iter() {
        if let Some(tag) = slot
            && tag.use_at.raw > clock.raw
        {
            clock = tag.use_at;
        }
    }
    tick(&mut clock)
}

pub fn ws_reset(
    w: &mut Workspace,
    slot: MetaSlotId,
    id: BlockId,
    kind: MetaKind,
) -> Result<(), Error> {
    let stamp = ws_stamp(w)?;
    w.meta.bytes[slot.raw as usize].clear();
    w.meta.bytes[slot.raw as usize].resize(WS_META_TILE as usize, 0);
    w.meta.tags[slot.raw as usize] = Some(MetaTag {
        id,
        kind,
        state: Residency::Modified,
        use_at: stamp,
    });
    Ok(())
}

pub fn ws_meta_link(w: &mut Workspace, slot: MetaSlotId, id: BlockId) -> Result<(), Error> {
    // The cache cap is fixed before first use. Reserve the hash directory
    // lazily, not 512 tile payloads. Each physical slot has exactly one link.
    if w.meta.buckets.is_empty() {
        let mut n = WS_FIRST_SLOTS;
        while n < 2 * w.limits.meta_tiles as u64 {
            n *= 2;
        }
        let empty: Option<MetaSlotId> = None;
        w.meta.buckets = vec![empty; n as usize];
    }
    let n = w.meta.buckets.len() as u64;
    let mask = n - 1;
    let mut i = ws_meta_home(id) & mask;
    for _ in 0..n {
        if w.meta.buckets[i as usize].is_none() {
            w.meta.buckets[i as usize] = Some(slot);
            return Ok(());
        }
        i = (i + 1) & mask;
    }
    Err(Error::Corrupt)
}

pub fn ws_meta_unlink(w: &mut Workspace, id: BlockId) {
    let n = w.meta.buckets.len() as u64;
    if n == 0 {
        return;
    }
    let mask = n - 1;
    let mut i = ws_meta_home(id) & mask;
    let mut at = 0u64;
    let found = 'find_1: {
        for _probe in 0..n {
            let Some(slot) = w.meta.buckets[i as usize] else {
                return;
            };
            let Some(tag) = w.meta.tags[slot.raw as usize] else {
                return;
            };
            if tag.id == id {
                at = i;
                break 'find_1 true;
            }
            i = (i + 1) & mask;
        }
        false
    };
    if !found {
        return;
    }
    let mut hole = at;
    let mut j = (hole + 1) & mask;
    for _step in 0..n {
        let Some(slot) = w.meta.buckets[j as usize] else {
            break;
        };
        let Some(tag) = w.meta.tags[slot.raw as usize] else {
            break;
        };
        let home = ws_meta_home(tag.id) & mask;
        if (hole.wrapping_sub(home) & mask) < (j.wrapping_sub(home) & mask) {
            w.meta.buckets[hole as usize] = Some(slot);
            hole = j;
        }
        j = (j + 1) & mask;
    }
    w.meta.buckets[hole as usize] = None;
}

pub fn ws_meta_dirty(w: &mut Workspace, slot: MetaSlotId) -> Result<(), Error> {
    let Some(tag) = w.meta.tags[slot.raw as usize] else {
        return Err(Error::Corrupt);
    };
    let mut next = tag;
    next.state = Residency::Modified;
    w.meta.tags[slot.raw as usize] = Some(next);
    Ok(())
}

pub fn ws_meta_flush(w: &mut Workspace, slot: MetaSlotId, tag: MetaTag) -> Result<(), Error> {
    if matches!(tag.state, Residency::Clean) {
        return Ok(());
    }
    ensure_private(w, ScratchRole::Metadata)?;
    let at = ws_meta_offset(tag.id)?;
    ws_seal(
        ws_kind_code(tag.kind),
        tag.id.raw,
        tag.id.raw,
        &w.meta.bytes[slot.raw as usize],
        &mut w.transfer,
    )?;
    let file = ws_slot(w, ScratchRole::Metadata);
    ws_put(file, &mut w.scratch, ScratchRole::Metadata, at, &w.transfer)?;
    w.io.tile_writes += 1;
    Ok(())
}

pub fn ws_meta_reserve(w: &mut Workspace) -> Result<MetaSlotId, Error> {
    let cap = w.limits.meta_tiles as u64;
    if cap == 0 || cap > WS_TILE_WORDS {
        return Err(Error::ResourceLimit);
    }
    let live = w.meta.bytes.len() as u64;
    if live < cap {
        w.meta.bytes.push(Bytes::new());
        w.meta.tags.push(None);
        return Ok(MetaSlotId { raw: live as u32 });
    }
    let mut low = u64::MAX;
    let mut victim = MetaSlotId { raw: 0 };
    for i in 0..live {
        let slot = MetaSlotId { raw: i as u32 };
        let Some(tag) = w.meta.tags[i as usize] else {
            return Ok(slot);
        };
        if tag.use_at.raw <= low {
            low = tag.use_at.raw;
            victim = slot;
        }
    }
    let Some(tag) = w.meta.tags[victim.raw as usize] else {
        return Err(Error::Corrupt);
    };
    ws_meta_flush(w, victim, tag)?;
    ws_meta_unlink(w, tag.id);
    w.meta.tags[victim.raw as usize] = None;
    Ok(victim)
}

pub fn ws_meta_slot(w: &mut Workspace, id: BlockId) -> Result<MetaSlotId, Error> {
    if id.raw == 0 || id.raw > w.meta.high {
        return Err(Error::Corrupt);
    }
    if let Some(slot) = ws_meta_find(w, id) {
        return Ok(slot);
    }
    if w.scratch.is_empty() && ws_slot(w, ScratchRole::Metadata).is_none() {
        return Err(Error::Io);
    }
    let slot = ws_meta_reserve(w)?;
    w.io.tile_reads += 1;
    let file = ws_slot(w, ScratchRole::Metadata);
    ws_get(
        file,
        &w.scratch,
        ScratchRole::Metadata,
        ws_meta_offset(id)?,
        WS_META_RECORD,
        &mut w.transfer,
    )?;
    let code = load_u32_le(&w.transfer, 0);
    let kind = match code {
        1 => MetaKind::Radix,
        2 => MetaKind::Bits,
        3 => MetaKind::Versions,
        4 => MetaKind::Recycled,
        _ => return Err(Error::Io),
    };
    ws_verify(&w.transfer, code, WS_META_TILE, id.raw, id.raw)?;
    let stamp = ws_stamp(w)?;
    w.meta.bytes[slot.raw as usize].clear();
    w.meta.bytes[slot.raw as usize]
        .extend_from_slice(&w.transfer[WS_META_HEAD as usize..WS_META_RECORD as usize]);
    w.meta.tags[slot.raw as usize] = Some(MetaTag {
        id,
        kind,
        state: Residency::Clean,
        use_at: stamp,
    });
    ws_meta_link(w, slot, id)?;
    Ok(slot)
}

// ---- directory codec -------------------------------------------------------
/// `DirectoryKind` alone selects the value codec. Version ids keep all 64 bits,
/// frames stay inside the protocol range, and no code is ever zero.
pub fn ws_encode(kind: DirectoryKind, entry: Entry) -> Result<u64, Error> {
    match kind {
        DirectoryKind::Heads => match entry {
            Entry::Head(v) => {
                if v.raw == 0 {
                    return Err(Error::Corrupt);
                }
                Ok(v.raw)
            }
            Entry::Frame(_) => Err(Error::Corrupt),
            Entry::UndoOffset(_) => Err(Error::Corrupt),
        },
        DirectoryKind::Frames => match entry {
            Entry::Frame(f) => {
                if f.raw == 0 || f.raw as u64 > WS_FRAME_MAX {
                    return Err(Error::Corrupt);
                }
                Ok(f.raw as u64)
            }
            Entry::Head(_) => Err(Error::Corrupt),
            Entry::UndoOffset(_) => Err(Error::Corrupt),
        },
        DirectoryKind::UndoOffsets => match entry {
            Entry::UndoOffset(at) => {
                if at == 0 || at > MAX_FILE_LEN {
                    return Err(Error::Corrupt);
                }
                Ok(at)
            }
            Entry::Head(_) => Err(Error::Corrupt),
            Entry::Frame(_) => Err(Error::Corrupt),
        },
    }
}

pub fn ws_decode(kind: DirectoryKind, code: u64) -> Result<Entry, Error> {
    if code == 0 {
        return Err(Error::Corrupt);
    }
    match kind {
        DirectoryKind::Heads => Ok(Entry::Head(VersionId { raw: code })),
        DirectoryKind::Frames => {
            if code > WS_FRAME_MAX {
                return Err(Error::Corrupt);
            }
            Ok(Entry::Frame(WalFrame { raw: code as u32 }))
        }
        DirectoryKind::UndoOffsets => {
            if code > MAX_FILE_LEN {
                return Err(Error::Corrupt);
            }
            Ok(Entry::UndoOffset(code))
        }
    }
}

// ---- the bounded flat table ------------------------------------------------
#[inline]
pub fn ws_flat_home(key: PageId) -> u64 {
    key.raw.wrapping_mul(2654435761) as u64
}

pub fn ws_flat_index(v: &Vec<FlatSlot>, key: PageId) -> Option<u64> {
    let n = v.len() as u64;
    if n == 0 {
        return None;
    }
    let mask = n - 1;
    let mut i = ws_flat_home(key) & mask;
    for _probe in 0..n {
        match v[i as usize].key {
            None => return None,
            Some(k) => {
                if k == key {
                    return Some(i);
                }
            }
        }
        i = (i + 1) & mask;
    }
    None
}

pub fn ws_flat_place(v: &mut Vec<FlatSlot>, key: PageId, code: u64) -> Result<(), Error> {
    let n = v.len() as u64;
    if n == 0 {
        return Err(Error::Corrupt);
    }
    let mask = n - 1;
    let mut i = ws_flat_home(key) & mask;
    for _probe in 0..n {
        if v[i as usize].key.is_none() {
            v[i as usize] = FlatSlot {
                key: Some(key),
                code,
            };
            return Ok(());
        }
        i = (i + 1) & mask;
    }
    Err(Error::Corrupt)
}

pub fn ws_flat_grow(t: &mut FlatTable) -> Result<(), Error> {
    let want = if t.slots.is_empty() {
        WS_FIRST_SLOTS
    } else {
        t.slots.len() as u64 * 2
    };
    if want <= t.slots.len() as u64 {
        return Err(Error::ResourceLimit);
    }
    let mut fresh = vec![FlatSlot { key: None, code: 0 }; want as usize];
    for i in 0..t.slots.len() as u64 {
        let old = t.slots[i as usize];
        match old.key {
            Some(k) => ws_flat_place(&mut fresh, k, old.code)?,
            None => {}
        }
    }
    t.slots = fresh;
    t.ordered.clear();
    Ok(())
}

/// Backward-shift deletion: move a key only when its probe crosses the hole.
pub fn ws_flat_remove(v: &mut Vec<FlatSlot>, at: u64) {
    let mask = v.len() as u64 - 1;
    let mut hole = at;
    let mut j = (hole + 1) & mask;
    for _ in 0..v.len() as u64 {
        let Some(k) = v[j as usize].key else {
            break;
        };
        let home = ws_flat_home(k) & mask;
        if (hole.wrapping_sub(home) & mask) < (j.wrapping_sub(home) & mask) {
            v[hole as usize] = v[j as usize];
            hole = j;
        }
        j = (j + 1) & mask;
    }
    v[hole as usize] = FlatSlot { key: None, code: 0 };
}

pub fn ws_flat_get(w: &Workspace, kind: DirectoryKind, key: PageId) -> Option<u64> {
    if matches!(kind, DirectoryKind::Heads) {
        return flat_get(&w.heads, key);
    }
    flat_get(&w.source, key)
}

/// Release a flat table: a promoted directory keeps no key mirror.
pub fn ws_flat_clear(w: &mut Workspace, kind: DirectoryKind) {
    let empty = FlatTable {
        slots: Vec::new(),
        ordered: Vec::new(),
    };
    if matches!(kind, DirectoryKind::Heads) {
        w.heads = empty;
    } else {
        w.source = empty;
    }
}

pub const WS_KEPT_SLOTS: u64 = 256;

/// Empty a dropped heads table in place: a commit's few keys keep their
/// slots for the next transaction, while a table grown past WS_KEPT_SLOTS is
/// released.
pub fn ws_flat_reset(t: &mut FlatTable) {
    if t.slots.len() as u64 > WS_KEPT_SLOTS {
        *t = FlatTable {
            slots: Vec::new(),
            ordered: Vec::new(),
        };
        return;
    }
    for slot in t.slots.iter_mut() {
        *slot = FlatSlot { key: None, code: 0 };
    }
    t.ordered.clear();
}

pub fn ws_order_gather(t: &mut FlatTable, count: u64) -> Result<(), Error> {
    if t.ordered.len() as u64 == count {
        return Ok(());
    }
    t.ordered.clear();
    for &slot in t.slots.iter() {
        if let Some(k) = slot.key {
            t.ordered.push(k);
        }
    }
    if t.ordered.len() as u64 != count {
        return Err(Error::Corrupt);
    }
    t.ordered.sort();
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlatChange {
    Applied,
    Promote,
}

pub fn ws_flat_change(
    t: &mut FlatTable,
    d: &mut Directory,
    key: PageId,
    code: u64,
    limit: u64,
) -> Result<FlatChange, Error> {
    if let Some(i) = ws_flat_index(&t.slots, key) {
        if code != 0 {
            t.slots[i as usize].code = code;
            return Ok(FlatChange::Applied);
        }
        ws_flat_remove(&mut t.slots, i);
        d.count -= 1;
    } else {
        if code == 0 {
            return Ok(FlatChange::Applied);
        }
        if d.count >= limit {
            return Ok(FlatChange::Promote);
        }
        if (d.count + 1) * 2 > t.slots.len() as u64 {
            ws_flat_grow(t)?;
        }
        ws_flat_place(&mut t.slots, key, code)?;
        d.count += 1;
    }
    t.ordered.clear();
    Ok(FlatChange::Applied)
}

pub fn ws_flat_store(
    w: &mut Workspace,
    d: &mut Directory,
    key: PageId,
    code: u64,
) -> Result<(), Error> {
    let limit = w.limits.flat_keys as u64;
    let change = if matches!(d.kind, DirectoryKind::Heads) {
        ws_flat_change(&mut w.heads, d, key, code, limit)?
    } else {
        ws_flat_change(&mut w.source, d, key, code, limit)?
    };
    if matches!(change, FlatChange::Applied) {
        return Ok(());
    }
    if matches!(w.policy, ScratchPolicy::ReadOnly) {
        return Err(Error::ResourceLimit);
    }
    // Leave the flat authority intact until every insertion has succeeded.
    let root = alloc_block(w, MetaKind::Radix)?;
    if let Err(e) = ws_tree_fill(w, root, *d, key, code) {
        ws_radix_free(w, root)?;
        return Err(e);
    }
    ws_flat_clear(w, d.kind);
    d.mode = DirMode::Tiled(root);
    d.count += 1;
    Ok(())
}

pub fn ws_tree_fill(
    w: &mut Workspace,
    root: BlockId,
    d: Directory,
    key: PageId,
    code: u64,
) -> Result<(), Error> {
    let n = if matches!(d.kind, DirectoryKind::Heads) {
        w.heads.slots.len() as u64
    } else {
        w.source.slots.len() as u64
    };
    let mut inserted = 0u64;
    for i in 0..n {
        // Copy one coordinate, not a second table, before possible eviction.
        let slot = if matches!(d.kind, DirectoryKind::Heads) {
            w.heads.slots[i as usize]
        } else {
            w.source.slots[i as usize]
        };
        let Some(k) = slot.key else {
            continue;
        };
        if !ws_radix_insert(w, root, k, slot.code)? {
            return Err(Error::Corrupt);
        }
        inserted += 1;
    }
    if inserted != d.count || !ws_radix_insert(w, root, key, code)? {
        return Err(Error::Corrupt);
    };
    Ok(())
}

pub fn ws_tiled_store(
    w: &mut Workspace,
    d: &mut Directory,
    root: BlockId,
    key: PageId,
    code: u64,
) -> Result<(), Error> {
    if code != 0 {
        if ws_radix_insert(w, root, key, code)? {
            d.count += 1;
        }
    } else if ws_radix_remove(w, root, key)? {
        d.count -= 1;
        if d.count == 0 {
            free_block(w, root)?;
            d.mode = DirMode::Flat;
        }
    };
    Ok(())
}

pub fn ws_next_flat(
    w: &mut Workspace,
    d: Directory,
    pos: u32,
) -> Result<(Option<(PageId, Entry)>, u32), Error> {
    if !matches!(d.mode, DirMode::Flat) {
        return Err(Error::Corrupt);
    }
    if pos as u64 >= d.count {
        return Ok((None, pos));
    }
    if pos == 0 {
        order_dir(w, d)?;
    }
    let ordered = if matches!(d.kind, DirectoryKind::Heads) {
        &w.heads.ordered
    } else {
        &w.source.ordered
    };
    if ordered.len() as u64 != d.count {
        return Err(Error::Corrupt);
    }
    let key = ordered[pos as usize];
    let Some(code) = ws_flat_get(w, d.kind, key) else {
        return Err(Error::Corrupt);
    };
    Ok((Some((key, ws_decode(d.kind, code)?)), pos + 1))
}

// ---- tiled direct radix ----------------------------------------------------
#[inline]
pub fn ws_width(level: u32) -> u32 {
    if level == 0 {
        return WS_TOP_WORDS;
    }
    512
}

#[inline]
pub fn ws_shift(level: u32) -> u32 {
    27 - 9 * level
}

/// Digits of the exact page number: 5 bits, then three groups of 9.
#[inline]
pub fn ws_digit(key: PageId, level: u32) -> u32 {
    (key.raw >> ws_shift(level)) & (ws_width(level) - 1)
}

#[inline]
pub fn ws_prefix_mask(level: u32) -> u32 {
    let bits = ws_width(level) - 1;
    !(bits << ws_shift(level))
}

pub fn ws_tile_word(w: &mut Workspace, id: BlockId, at: u64) -> Result<u64, Error> {
    if at >= WS_TILE_WORDS {
        return Err(Error::Corrupt);
    }
    let slot = load_block(w, id, MetaKind::Radix)?;
    Ok(load_u64_le(&w.meta.bytes[slot.raw as usize], at * 8))
}

pub fn ws_tile_put(w: &mut Workspace, id: BlockId, at: u64, value: u64) -> Result<(), Error> {
    if at >= WS_TILE_WORDS {
        return Err(Error::Corrupt);
    }
    let slot = load_block(w, id, MetaKind::Radix)?;
    store_u64_le(&mut w.meta.bytes[slot.raw as usize], at * 8, value);
    ws_meta_dirty(w, slot)
}

pub fn ws_radix_lookup(
    w: &mut Workspace,
    root: BlockId,
    key: PageId,
) -> Result<Option<u64>, Error> {
    let mut node = root;
    for level in 0u64..3 {
        let word = ws_tile_word(w, node, ws_digit(key, level as u32) as u64)?;
        if word == 0 {
            return Ok(None);
        }
        node = BlockId { raw: word };
    }
    let code = ws_tile_word(w, node, ws_digit(key, 3) as u64)?;
    if code == 0 {
        return Ok(None);
    }
    Ok(Some(code))
}

pub fn ws_radix_insert(
    w: &mut Workspace,
    root: BlockId,
    key: PageId,
    code: u64,
) -> Result<bool, Error> {
    let mut node = root;
    for level in 0u64..3 {
        let at = ws_digit(key, level as u32) as u64;
        let word = ws_tile_word(w, node, at)?;
        if word == 0 {
            let child = alloc_block(w, MetaKind::Radix)?;
            ws_tile_put(w, node, at, child.raw)?;
            node = child;
        } else {
            node = BlockId { raw: word };
        }
    }
    let at = ws_digit(key, 3) as u64;
    let old = ws_tile_word(w, node, at)?;
    ws_tile_put(w, node, at, code)?;
    Ok(old == 0)
}

pub fn ws_radix_remove(w: &mut Workspace, root: BlockId, key: PageId) -> Result<bool, Error> {
    let mut path: [Option<BlockId>; 4] = [None, None, None, None];
    let mut step: [u32; 4] = [0, 0, 0, 0];
    path[0] = Some(root);
    step[0] = ws_digit(key, 0);
    let mut level = 0u64;
    let mut node = root;
    while level < 3 {
        let word = ws_tile_word(w, node, step[level as usize] as u64)?;
        if word == 0 {
            return Ok(false);
        }
        node = BlockId { raw: word };
        level += 1;
        path[level as usize] = Some(node);
        step[level as usize] = ws_digit(key, level as u32);
    }
    let at = step[3] as u64;
    if ws_tile_word(w, node, at)? == 0 {
        return Ok(false);
    }
    ws_tile_put(w, node, at, 0)?;
    let mut up = 3u64;
    while up > 0 {
        let Some(tile) = path[up as usize] else {
            return Err(Error::Corrupt);
        };
        if ws_next_word(w, tile, 0, ws_width(up as u32))?.is_some() {
            break;
        }
        free_block(w, tile)?;
        let Some(parent) = path[(up - 1) as usize] else {
            return Err(Error::Corrupt);
        };
        ws_tile_put(w, parent, step[(up - 1) as usize] as u64, 0)?;
        up -= 1;
    }
    Ok(true)
}

/// One search within one tile. Return only the coordinates that survive a
/// child fault. Numeric digit order is already page order.
pub fn ws_next_word(
    w: &mut Workspace,
    id: BlockId,
    start: u32,
    width: u32,
) -> Result<Option<(u32, u64)>, Error> {
    let slot = load_block(w, id, MetaKind::Radix)?;
    let tile = &w.meta.bytes[slot.raw as usize];
    for i in start as u64..width as u64 {
        let word = load_u64_le(tile, i * 8);
        if word != 0 {
            return Ok(Some((i as u32, word)));
        }
    }
    Ok(None)
}

pub fn ws_radix_free(w: &mut Workspace, root: BlockId) -> Result<(), Error> {
    let mut s = radix_start(root);
    loop {
        let d = s.level;
        let Some(id) = s.stack[d as usize] else {
            return Err(Error::Corrupt);
        };
        if d < 3
            && let Some((i, child)) = ws_next_word(w, id, s.next[d as usize], ws_width(d))?
        {
            s.next[d as usize] = i + 1;
            s.level += 1;
            s.stack[s.level as usize] = Some(BlockId { raw: child });
            s.next[s.level as usize] = 0;
            continue;
        }
        free_block(w, id)?;
        if d == 0 {
            return Ok(());
        }
        s.level -= 1;
    }
}

pub fn ws_next_tiled(
    w: &mut Workspace,
    d: Directory,
    start: RadixScan,
) -> Result<(Option<(PageId, Entry)>, RadixScan), Error> {
    let DirMode::Tiled(root) = d.mode else {
        return Err(Error::Corrupt);
    };
    let mut s = start;
    if s.level > 3 || s.stack[0] != Some(root) {
        return Err(Error::Corrupt);
    }
    loop {
        let level = s.level;
        let Some(tile) = s.stack[level as usize] else {
            return Err(Error::Corrupt);
        };
        let Some((i, word)) = ws_next_word(w, tile, s.next[level as usize], ws_width(level))?
        else {
            if level == 0 {
                return Ok((None, s));
            }
            s.level -= 1;
            s.prefix &= ws_prefix_mask(s.level);
            continue;
        };
        s.next[level as usize] = i + 1;
        if level == 3 {
            let key = PageId { raw: s.prefix | i };
            if key.raw == 0 || key.raw as u64 > MAX_DB_PAGES {
                return Err(Error::Corrupt);
            }
            return Ok((Some((key, ws_decode(d.kind, word)?)), s));
        }
        s.level += 1;
        s.prefix |= i << ws_shift(level);
        s.stack[s.level as usize] = Some(BlockId { raw: word });
        s.next[s.level as usize] = 0;
    }
}

pub fn ws_claim_block(
    w: &mut Workspace,
    c: &mut Claims,
    slot: ClaimSlotId,
    word: u64,
    mask: u64,
) -> bool {
    let current = w.bits.blocks[slot.raw as usize][word as usize];
    if current & mask != 0 {
        return false;
    }
    w.bits.blocks[slot.raw as usize][word as usize] = current | mask;
    c.count += 1;
    true
}

pub fn ws_claim_tile(
    w: &mut Workspace,
    c: &mut Claims,
    id: BlockId,
    word: u64,
    mask: u64,
) -> Result<bool, Error> {
    let slot = load_block(w, id, MetaKind::Bits)?;
    let at = word * 8;
    let current = load_u64_le(&w.meta.bytes[slot.raw as usize], at);
    if current & mask != 0 {
        return Ok(false);
    }
    store_u64_le(&mut w.meta.bytes[slot.raw as usize], at, current | mask);
    ws_meta_dirty(w, slot)?;
    c.count += 1;
    Ok(true)
}
