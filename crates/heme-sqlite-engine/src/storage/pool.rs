pub mod pages;
pub use pages::*;

use crate::*;

#[derive(Clone, Copy, Debug)]
pub enum VersionKey {
    Virtual(Epoch),
    Main(Epoch),
    Hot(Epoch, u64),
    Wal(Epoch, WalFrame),
    Private(VersionId),
}

#[derive(Clone, Copy, Debug)]
pub struct Tag {
    pub page: PageId,
    pub version: VersionKey,
}

pub fn version_eq_rare(a: VersionKey, b: VersionKey) -> bool {
    match a {
        VersionKey::Virtual(ae) => matches!(b, VersionKey::Virtual(be) if ae.raw == be.raw),
        VersionKey::Hot(ae, ao) => {
            matches!(b, VersionKey::Hot(be, bo) if ae.raw == be.raw && ao == bo)
        }
        _ => false,
    }
}

#[inline(always)]
pub fn version_eq(a: VersionKey, b: VersionKey) -> bool {
    if let VersionKey::Private(av) = a {
        return matches!(b, VersionKey::Private(bv) if av.raw == bv.raw);
    }
    if let VersionKey::Main(ae) = a {
        return matches!(b, VersionKey::Main(be) if ae.raw == be.raw);
    }
    if let VersionKey::Wal(ae, af) = a {
        return matches!(b, VersionKey::Wal(be, bf) if ae.raw == be.raw && af.raw == bf.raw);
    }
    version_eq_rare(a, b)
}

#[inline]
pub fn is_private_version(v: VersionKey, want: VersionId) -> bool {
    matches!(v, VersionKey::Private(got) if got.raw == want.raw)
}

impl PartialEq for VersionKey {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        version_eq(*self, *other)
    }
}
impl Eq for VersionKey {}

impl PartialEq for Tag {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.page.raw == other.page.raw && version_eq(self.version, other.version)
    }
}
impl Eq for Tag {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Heat {
    Stream,
    Cold,
    Referenced,
    Branch,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayoutProof {
    Unchecked,
    Checked(TreeId, Epoch, Epoch),
    Table(Epoch, SeekLayout),
}

#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub tag: Tag,
    pub incarnation: Epoch,
    pub content: Epoch,
    pub heat: Heat,
    pub layout: LayoutProof,
    pub memory_dirty: bool,
    // True only when `layout` is a current `.Table` leaf proof whose every cell is wholly local (`1 <= total <= usable - 35`).
    pub layout_local: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Ticket {
    pub slot: FrameId,
    pub tag: Tag,
    pub incarnation: Epoch,
    pub content: Epoch,
}

#[derive(Clone, Copy, Debug)]
pub enum ReadRun {
    Start,
    Last(PageId),
    Run(PageId, i32, u32),
}

/// A seek layout proven for one committed version. Never a private one.
#[derive(Clone, Copy, Debug)]
pub struct ProvenLayout {
    pub tag: Tag,
    pub layout: SeekLayout,
}

/// The low 32 bits of the tag hash ride along with the frame, so a probe
/// or a backward shift loads a frame only for a plausible match. A vacant
/// bucket names no frame; this keeps a bucket at 8 bytes, where an Option
/// would take 12.
#[derive(Clone, Copy, Debug)]
pub struct Bucket {
    pub frame: FrameId,
    pub hash: u32,
}

pub const NO_FRAME: u32 = 0xffff_ffff;

#[inline]
pub fn vacant() -> Bucket {
    Bucket {
        frame: FrameId { raw: NO_FRAME },
        hash: 0,
    }
}

#[derive(Debug)]
pub struct BufferPool {
    pub geometry: Geometry,
    pub ceiling: u32,
    // One page buffer per frame, indexed by FrameId. A single-page miss
    // reads straight into the buffer of its reserved frame.
    pub slabs: Vec<Bytes>,
    pub frames: Vec<Option<Frame>>,
    pub buckets: Vec<Bucket>,
    pub hand: u32,
    pub recent: Vec<Option<PageId>>,
    pub prior: ReadRun,
    pub scratch: LayoutScratch,
    // Per-generation 1-bit verified-page bitmaps (Main by page; WAL keyed by
    // (epoch, frame) for page > 1, relying on the Pager invariant that each
    // (epoch, frame) maps to at most one page).
    pub proven_main: ProvenBits,
    pub proven_wal: ProvenBits,
    // Lazily allocated 256-slot write-through cache for non-private tags with
    // 1 <= page < PROVEN_MAX_PAGES (preserves exact-Tag proven_layout lookup
    // and supports Hot, Virtual, WAL page 1, and prior epochs).
    pub proven: Vec<Option<ProvenLayout>>,
    // Vacant frames below frames.len(): a full pool skips the vacancy scan.
    pub free: u64,
    // The slots most recently marked Branch, oldest first from branch_at.
    pub branches: Vec<u32>,
    pub branch_at: u64,
    // Every slot that took a private tag since the last clear_private. A
    // duplicate or a slot vacated since is skipped there (note_private).
    pub private_slots: Vec<u32>,
    // Exact count of resident frames with memory_dirty == true.
    pub memory_dirty_count: u64,
}

#[derive(Clone, Copy, Debug)]
pub struct ProofRun {
    pub first: Tag,
    pub stamp: Epoch,
    pub offset: u64,
    pub stride: u32,
    pub count: u32,
}

#[derive(Clone, Copy, Debug)]
pub enum ProofPage {
    Pooled(Ticket),
    Window(Tag, Epoch, Span),
}

/// S is immutable for the lifetime of a pool. Allocate no pages for open().
pub fn pool_new(g: Geometry, byte_limit: u64) -> Result<BufferPool, Error> {
    if !valid_geometry(g) {
        return Err(Error::InvalidHeader);
    }
    let n = (byte_limit / g.size).min(32768);
    if n < 4 {
        return Err(Error::ResourceLimit);
    }
    Ok(BufferPool {
        geometry: g,
        ceiling: n as u32,
        slabs: Vec::new(),
        frames: Vec::new(),
        buckets: Vec::new(),
        hand: 0,
        recent: Vec::new(),
        prior: ReadRun::Start,
        scratch: LayoutScratch {
            occupied: Vec::new(),
            starts: Vec::new(),
            ends: Vec::new(),
        },
        proven: Vec::new(),
        proven_main: ProvenBits {
            owner: 0,
            gen_: 0,
            active: false,
            block_gen: Vec::new(),
            bits: Vec::new(),
        },
        proven_wal: ProvenBits {
            owner: 0,
            gen_: 0,
            active: false,
            block_gen: Vec::new(),
            bits: Vec::new(),
        },
        free: 0,
        branches: Vec::new(),
        branch_at: 0,
        private_slots: Vec::new(),
        memory_dirty_count: 0,
    })
}

/// The first chunk of frames is small, so a short-lived handle zeroes
/// 64 KiB rather than a whole window.
pub const FIRST_FRAME_BYTES: u64 = 65_536;

/// Bounded 32 KiB read-ahead window for stride-2 chains and reader scans.
pub const CHAIN_WINDOW_BYTES: u64 = 32_768;

// Ghost history for CLOCK: half the frames, at least 8 and at most 2048.
pub fn ghost_slots(ceiling: u32) -> u64 {
    let want = (ceiling as u64 / 2).max(8);
    let mut n = 8u64;
    while n < want && n < 2048 {
        n *= 2;
    }
    n
}

// One bit per page for the active committed generation, grouped into
// 512-page (64-byte) blocks with a u32 generation tag for O(1) clears.
// Capped at 4,194,304 pages (16 GiB at 4 KiB pages; 544 KiB max per map).
pub const PROVEN_BLOCK_SHIFT: u64 = 9;

pub const PROVEN_WORDS_PER_BLOCK: u64 = 8;

pub const PROVEN_MAX_PAGES: u64 = 4_194_304;

pub const PROVEN_MAX_BLOCKS: u64 = PROVEN_MAX_PAGES >> PROVEN_BLOCK_SHIFT;

// Lazily allocated 256-slot write-through cache for non-private tags with
// 1 <= page < PROVEN_MAX_PAGES (preserves exact-Tag proven_layout lookup
// and supports Hot, Virtual, WAL page 1, and prior epochs).
pub const PROVEN_OVERFLOW_SLOTS: u64 = 256;

#[derive(Debug)]
pub struct ProvenBits {
    pub owner: u64,
    pub gen_: u32,
    pub active: bool,
    pub block_gen: Vec<u32>,
    pub bits: Vec<u64>,
}

pub fn proven_bits_bump(m: &mut ProvenBits) {
    if m.gen_ == u32::MAX {
        for item in m.block_gen.iter_mut() {
            *item = 0;
        }
        m.gen_ = 1;
    } else {
        m.gen_ += 1;
    }
}

pub fn proven_bits_clear(m: &mut ProvenBits) {
    m.active = false;
}

#[inline]
pub fn proven_bits_has(m: &ProvenBits, owner: u64, page: u64) -> bool {
    if !m.active || page == 0 || m.owner != owner {
        return false;
    }
    let blk = page >> PROVEN_BLOCK_SHIFT;
    if blk >= m.block_gen.len() as u64 || m.block_gen[blk as usize] != m.gen_ {
        return false;
    }
    let word = page >> 6;
    if word >= m.bits.len() as u64 {
        return false;
    }
    (m.bits[word as usize] & (1 << (page & 63))) != 0
}

#[cold]
pub fn proven_bits_grow(m: &mut ProvenBits, need: u64) {
    let cur = m.block_gen.len() as u64;
    let mut next = if cur == 0 { 1u64 } else { cur * 2 };
    while next < need && next < PROVEN_MAX_BLOCKS {
        next *= 2;
    }
    if next > PROVEN_MAX_BLOCKS {
        next = PROVEN_MAX_BLOCKS;
    }
    for _ in cur..next {
        m.block_gen.push(0);
    }
    for _ in (cur * PROVEN_WORDS_PER_BLOCK)..(next * PROVEN_WORDS_PER_BLOCK) {
        m.bits.push(0);
    }
}

#[cold]
pub fn proven_bits_set_slow(m: &mut ProvenBits, owner: u64, page: u64) {
    if !m.active || m.owner != owner {
        proven_bits_bump(m);
        m.owner = owner;
        m.active = true;
    }
    let blk = page >> PROVEN_BLOCK_SHIFT;
    if blk >= m.block_gen.len() as u64 {
        proven_bits_grow(m, blk + 1);
    }
    if blk >= m.block_gen.len() as u64 {
        return;
    }
    let base = blk * PROVEN_WORDS_PER_BLOCK;
    if base + PROVEN_WORDS_PER_BLOCK > m.bits.len() as u64 {
        return;
    }
    if m.block_gen[blk as usize] != m.gen_ {
        for k in 0..PROVEN_WORDS_PER_BLOCK {
            m.bits[(base + k) as usize] = 0;
        }
        m.block_gen[blk as usize] = m.gen_;
    }
    let word = page >> 6;
    if word < m.bits.len() as u64 {
        m.bits[word as usize] |= 1 << (page & 63);
    }
}

#[inline]
pub fn proven_bits_set(m: &mut ProvenBits, owner: u64, page: u64) {
    if page == 0 || page >= PROVEN_MAX_PAGES {
        return;
    }
    let blk = page >> PROVEN_BLOCK_SHIFT;
    let word = page >> 6;
    if m.active
        && m.owner == owner
        && blk < m.block_gen.len() as u64
        && m.block_gen[blk as usize] == m.gen_
        && word < m.bits.len() as u64
    {
        let bit = 1u64 << (page & 63);
        if (m.bits[word as usize] & bit) == 0 {
            m.bits[word as usize] |= bit;
        }
        return;
    }
    proven_bits_set_slow(m, owner, page);
}

pub fn proven_bits_forget(m: &mut ProvenBits, owner: u64, page: u64) {
    if !m.active || page == 0 || m.owner != owner {
        return;
    }
    let blk = page >> PROVEN_BLOCK_SHIFT;
    if blk >= m.block_gen.len() as u64 || m.block_gen[blk as usize] != m.gen_ {
        return;
    }
    let word = page >> 6;
    if word < m.bits.len() as u64 {
        m.bits[word as usize] &= u64::MAX ^ (1 << (page & 63));
    }
}

/// Whether `tag` is certified in the active per-generation page bitmap.
#[inline]
pub fn proven_page(pool: &BufferPool, tag: Tag) -> bool {
    if tag.page.raw == 0 || tag.page.raw as u64 > MAX_DB_PAGES {
        return false;
    }
    match tag.version {
        VersionKey::Main(e) => proven_bits_has(&pool.proven_main, e.raw, tag.page.raw as u64),
        VersionKey::Wal(e, f) => {
            tag.page.raw > 1
                && (tag.page.raw as u64) < PROVEN_MAX_PAGES
                && proven_bits_has(&pool.proven_wal, e.raw, f.raw as u64)
        }
        _ => false,
    }
}

/// A cached seek layout for exactly this committed tag, or none.
#[inline]
pub fn proven_layout(pool: &BufferPool, tag: Tag) -> Option<SeekLayout> {
    if tag.page.raw == 0 || tag.page.raw as u64 > MAX_DB_PAGES {
        return None;
    }
    let n = pool.proven.len() as u64;
    if n == 0 || matches!(tag.version, VersionKey::Private(_)) {
        return None;
    }
    let Some(known) = pool.proven[(tag.page.raw as u64 & (n - 1)) as usize] else {
        return None;
    };
    if known.tag != tag {
        return None;
    }
    Some(known.layout)
}

pub fn forget_proven(pool: &mut BufferPool, tag: Tag) {
    if tag.page.raw == 0 || tag.page.raw as u64 > MAX_DB_PAGES {
        return;
    }
    match tag.version {
        VersionKey::Main(e) => {
            proven_bits_forget(&mut pool.proven_main, e.raw, tag.page.raw as u64)
        }
        VersionKey::Wal(e, f) => {
            if tag.page.raw > 1 && (tag.page.raw as u64) < PROVEN_MAX_PAGES {
                proven_bits_forget(&mut pool.proven_wal, e.raw, f.raw as u64);
            }
        }
        _ => {}
    }
    let n = pool.proven.len() as u64;
    if n != 0 {
        let slot = tag.page.raw as u64 & (n - 1);
        if let Some(known) = pool.proven[slot as usize]
            && known.tag == tag
        {
            pool.proven[slot as usize] = None;
        }
    }
}

pub fn clear_proven(pool: &mut BufferPool) {
    proven_bits_clear(&mut pool.proven_main);
    proven_bits_clear(&mut pool.proven_wal);
    pool.proven.clear();
}

#[cold]
pub fn remember_layout_init(pool: &mut BufferPool) {
    for _ in 0..PROVEN_OVERFLOW_SLOTS {
        pool.proven.push(None);
    }
}

pub fn remember_layout(pool: &mut BufferPool, tag: Tag, layout: SeekLayout) {
    if tag.page.raw == 0 || tag.page.raw as u64 > MAX_DB_PAGES {
        return;
    }
    if tag.page.raw as u64 >= PROVEN_MAX_PAGES {
        return;
    }
    match tag.version {
        VersionKey::Private(_) => return,
        VersionKey::Main(e) => proven_bits_set(&mut pool.proven_main, e.raw, tag.page.raw as u64),
        VersionKey::Wal(e, f) => {
            if tag.page.raw > 1 {
                proven_bits_set(&mut pool.proven_wal, e.raw, f.raw as u64);
            }
        }
        _ => {}
    }
    if pool.proven.is_empty() {
        remember_layout_init(pool);
    }
    let n = pool.proven.len() as u64;
    pool.proven[(tag.page.raw as u64 & (n - 1)) as usize] = Some(ProvenLayout { tag, layout });
}

// Mix whole version coordinates; exact Tag equality still decides a hit.
// An odd page multiplier permutes consecutive pages of a single generation.
#[inline]
pub fn tag_hash(t: Tag) -> u64 {
    let generation = match t.version {
        VersionKey::Virtual(e) => e.raw ^ 0x243f_6a88_85a3_08d3,
        VersionKey::Main(e) => e.raw,
        VersionKey::Hot(e, at) => {
            e.raw ^ at.wrapping_mul(0xbf58_476d_1ce4_e5b9) ^ 0x1319_8a2e_0370_7344
        }
        VersionKey::Wal(e, f) => {
            e.raw ^ (f.raw as u64).wrapping_mul(0x94d0_49bb_1331_11eb) ^ 0xa409_3822_299f_31d0
        }
        VersionKey::Private(v) => v.raw ^ 0x082e_fa98_ec4e_6c89,
    };
    let salt = (generation ^ (generation >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    let page = t.page.raw as u64;
    let h = (page ^ (page >> 16)).wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ salt ^ (salt >> 31);
    h ^ (h >> 32)
}

#[inline]
pub fn hash_key(h: u64) -> u32 {
    (h & 0xffff_ffff) as u32
}

// A bucket answers either an exact tag or the first vacant position. There
// are no tombstones. The returned index never survives a resize or deletion.
#[inline]
pub fn bucket(pool: &BufferPool, tag: Tag) -> Option<u64> {
    probe(pool, tag, tag_hash(tag))
}

#[inline(always)]
pub fn probe(pool: &BufferPool, tag: Tag, h: u64) -> Option<u64> {
    let n = pool.buckets.len() as u64;
    if n == 0 {
        return None;
    }
    let key = hash_key(h);
    let mut i = h & n.wrapping_sub(1);
    for _probe in 0..n {
        let b = pool.buckets[i as usize];
        if b.frame.raw == NO_FRAME {
            return Some(i);
        }
        if b.hash == key {
            let Some(f) = pool.frames[b.frame.raw as usize] else {
                return None;
            };
            if f.tag.page.raw == tag.page.raw && version_eq(f.tag.version, tag.version) {
                return Some(i);
            }
        }
        i = i.wrapping_add(1) & n.wrapping_sub(1);
    }
    None
}

pub fn link_frame(pool: &mut BufferPool, id: FrameId, tag: Tag) -> Result<(), Error> {
    let h = tag_hash(tag);
    let Some(i) = probe(pool, tag, h) else {
        return Err(Error::Corrupt);
    };
    if pool.buckets[i as usize].frame.raw != NO_FRAME {
        return Err(Error::Corrupt);
    }
    pool.buckets[i as usize] = Bucket {
        frame: id,
        hash: hash_key(h),
    };
    Ok(())
}

#[inline]
pub fn ticket_for(slot: FrameId, f: Frame) -> Ticket {
    Ticket {
        slot,
        tag: f.tag,
        incarnation: f.incarnation,
        content: f.content,
    }
}

#[inline]
pub fn resident(pool: &BufferPool, tag: Tag) -> Option<Ticket> {
    let Some(i) = bucket(pool, tag) else {
        return None;
    };
    let b = pool.buckets[i as usize];
    if b.frame.raw == NO_FRAME {
        return None;
    }
    let Some(f) = pool.frames[b.frame.raw as usize] else {
        return None;
    };
    Some(ticket_for(b.frame, f))
}

pub fn unlink_bucket(pool: &mut BufferPool, at: u64) {
    let mut hole = at;
    let mask = pool.buckets.len() as u64 - 1;
    let mut j = (hole + 1) & mask;
    for _ in 0..pool.buckets.len() as u64 {
        let b = pool.buckets[j as usize];
        if b.frame.raw == NO_FRAME {
            break;
        }
        let home = b.hash as u64 & mask;
        if (hole.wrapping_sub(home) & mask) < (j.wrapping_sub(home) & mask) {
            pool.buckets[hole as usize] = b;
            hole = j;
        }
        j = (j + 1) & mask;
    }
    pool.buckets[hole as usize] = vacant();
}

/// Remove the resident frame matching `tag` from `pool` without flushing it.
/// Discards any pending `memory_dirty` bytes and decrements `memory_dirty_count`;
/// callers must flush dirty `.Main` frames first unless explicitly discarding them.
pub fn invalidate(pool: &mut BufferPool, tag: Tag) {
    let Some(at) = bucket(pool, tag) else {
        return;
    };
    let gone = pool.buckets[at as usize];
    if gone.frame.raw == NO_FRAME {
        return;
    }
    if let Some(f) = pool.frames[gone.frame.raw as usize]
        && f.memory_dirty
        && pool.memory_dirty_count > 0
    {
        pool.memory_dirty_count -= 1;
    }
    unlink_bucket(pool, at);
    pool.frames[gone.frame.raw as usize] = None;
    pool.free += 1;
    pool.hand = gone.frame.raw;
}

/// Move a resident frame from `from` to `to` with a fresh stamp without touching
/// its bytes. When `to` is already resident, invalidates `from` if `drop_if_present`,
/// else fails `Corrupt` leaving `from` intact.
pub fn retag_bucket_hashed(
    pool: &mut BufferPool,
    at: u64,
    to: Tag,
    h: u64,
    stamp: Epoch,
    drop_if_present: bool,
) -> Result<bool, Error> {
    let gone = pool.buckets[at as usize];
    if gone.frame.raw == NO_FRAME {
        return Ok(false);
    }
    if !drop_if_present {
        let Some(chk) = probe(pool, to, h) else {
            return Err(Error::Corrupt);
        };
        if pool.buckets[chk as usize].frame.raw != NO_FRAME {
            return Err(Error::Corrupt);
        }
    }
    let Some(old) = pool.frames[gone.frame.raw as usize] else {
        return Err(Error::Corrupt);
    };
    unlink_bucket(pool, at);
    let Some(dst) = probe(pool, to, h) else {
        return Err(Error::Corrupt);
    };
    if old.memory_dirty {
        if pool.memory_dirty_count == 0 {
            return Err(Error::Corrupt);
        }
        pool.memory_dirty_count -= 1;
    }
    if pool.buckets[dst as usize].frame.raw != NO_FRAME {
        pool.frames[gone.frame.raw as usize] = None;
        pool.free += 1;
        pool.hand = gone.frame.raw;
        return Ok(true);
    }
    pool.buckets[dst as usize] = Bucket {
        frame: gone.frame,
        hash: hash_key(h),
    };
    pool.frames[gone.frame.raw as usize] = Some(Frame {
        tag: to,
        incarnation: stamp,
        content: stamp,
        heat: old.heat,
        layout: LayoutProof::Unchecked,
        memory_dirty: false,
        layout_local: false,
    });
    if matches!(to.version, VersionKey::Private(_)) {
        note_private(pool, gone.frame);
    } else {
        forget_proven(pool, to);
    }
    Ok(true)
}

pub fn retag_slot(
    pool: &mut BufferPool,
    from: Tag,
    to: Tag,
    stamp: Epoch,
    drop_if_present: bool,
) -> Result<bool, Error> {
    let Some(at) = bucket(pool, from) else {
        return Ok(false);
    };
    retag_bucket_hashed(pool, at, to, tag_hash(to), stamp, drop_if_present)
}

#[inline]
pub fn require_current(pool: &BufferPool, t: Ticket) -> Result<(), Error> {
    let slot = t.slot.raw as u64;
    if slot >= pool.frames.len() as u64 {
        return Err(Error::Corrupt);
    }
    let Some(f) = pool.frames[slot as usize] else {
        return Err(Error::Corrupt);
    };
    if f.incarnation.raw != t.incarnation.raw
        || f.content.raw != t.content.raw
        || f.tag.page.raw != t.tag.page.raw
        || !version_eq(f.tag.version, t.tag.version)
    {
        return Err(Error::Corrupt);
    };
    Ok(())
}

#[inline]
pub fn require_private_frame(
    pool: &BufferPool,
    frame: Ticket,
    version: VersionId,
) -> Result<Frame, Error> {
    if !is_private_version(frame.tag.version, version) {
        return Err(Error::Corrupt);
    }
    let slot = frame.slot.raw as u64;
    if slot >= pool.frames.len() as u64 {
        return Err(Error::Corrupt);
    }
    let Some(f) = pool.frames[slot as usize] else {
        return Err(Error::Corrupt);
    };
    if f.incarnation.raw != frame.incarnation.raw
        || f.content.raw != frame.content.raw
        || f.tag.page.raw != frame.tag.page.raw
        || !is_private_version(f.tag.version, version)
    {
        return Err(Error::Corrupt);
    }
    Ok(f)
}

/// Every frame has its own buffer, so a frame's bytes start at offset 0.
#[inline]
pub fn slab_address(g: Geometry, slot: FrameId) -> (SlabId, u64) {
    let _ = g;
    (SlabId::of(slot.raw as u64), 0)
}

#[inline]
pub fn frame_view(pool: &BufferPool, t: Ticket) -> Result<&[u8], Error> {
    require_current(pool, t)?;
    Ok(slot_bytes(pool, t.slot))
}

/// Every slab is allocated and maintained at `pool.geometry.size` bytes, so
/// `view_of` exposes the full page without reloading or re-checking `size`.
#[inline(always)]
pub fn slot_bytes(pool: &BufferPool, slot: FrameId) -> &[u8] {
    &pool.slabs[slot.raw as usize]
}

pub fn reset_ghosts(pool: &mut BufferPool) {
    pool.recent.clear();
    for _i in 0..ghost_slots(pool.ceiling) {
        pool.recent.push(None);
    }
}

pub fn grow_pool(pool: &mut BufferPool) -> Result<FrameId, Error> {
    let first = pool.frames.len() as u64;
    let size = pool.geometry.size;
    let chunk = if first == 0 {
        FIRST_FRAME_BYTES / size
    } else {
        WINDOW_BYTES / size
    };
    let n = (pool.ceiling as u64).min(first + chunk.max(1));
    if first >= n {
        return Err(Error::ResourceLimit);
    }
    if first == 0 {
        pool.scratch.occupied = Vec::with_capacity(((pool.geometry.usable + 63) / 64) as usize);
    }
    if pool.recent.is_empty() {
        reset_ghosts(pool);
    }
    for _i in first..n {
        pool.slabs.push(vec![0; size as usize]);
        pool.frames.push(None);
    }
    pool.free += n - first;
    // At most a quarter full: a miss probes about one bucket.
    if (pool.buckets.len() as u64) < n * 4 {
        let mut m = 8u64;
        while m < n * 4 {
            m *= 2;
        }
        pool.buckets.clear();
        for _i in 0..m {
            pool.buckets.push(vacant());
        }
        for i in 0..first {
            if let Some(f) = pool.frames[i as usize] {
                let tag = f.tag;
                link_frame(pool, FrameId::of(i), tag)?;
            }
        }
    }
    Ok(FrameId::of(first))
}

pub fn vacancy(pool: &BufferPool) -> Option<FrameId> {
    if pool.free == 0 {
        return None;
    }
    let n = pool.frames.len() as u64;
    for k in 0..n {
        let i = (pool.hand as u64 + k) % n;
        if pool.frames[i as usize].is_none() {
            return Some(FrameId::of(i));
        }
    }
    None
}

/// At most `cap` frames hold Branch heat: marking one more demotes the
/// oldest marked slot still at Branch heat. A ring, not a frame scan. A slot
/// marked again, after the clock demoted it or a reuse, keeps only its
/// newest entry, so the old one's expiry cannot demote the new mark.
#[inline]
pub fn note_branch(pool: &mut BufferPool, slot: FrameId) {
    let psz = pool.geometry.size;
    let cap = if psz <= 4096 {
        16u64
    } else if psz <= 8192 {
        8
    } else if psz <= 16384 {
        4
    } else if psz <= 32768 {
        2
    } else {
        1
    };
    for branche in pool.branches.iter_mut() {
        if *branche == slot.raw {
            *branche = NO_FRAME;
            break;
        }
    }
    if (pool.branches.len() as u64) < cap {
        pool.branches.push(slot.raw);
        return;
    }
    let mask = cap - 1;
    let at = pool.branch_at & mask;
    let old = pool.branches[at as usize];
    pool.branches[at as usize] = slot.raw;
    pool.branch_at = (at + 1) & mask;
    if old as u64 >= pool.frames.len() as u64 {
        return;
    }
    let Some(f) = pool.frames[old as usize] else {
        return;
    };
    if !matches!(f.heat, Heat::Branch) {
        return;
    }
    let mut demoted = f;
    demoted.heat = Heat::Referenced;
    pool.frames[old as usize] = Some(demoted);
}

#[inline]
pub fn frame_needs_touch(heat: Heat, hint: ReadHint) -> bool {
    if matches!(heat, Heat::Branch) || matches!(hint, ReadHint::ProofStream) {
        return false;
    }
    if matches!(heat, Heat::Referenced) && !matches!(hint, ReadHint::Branch) {
        return false;
    }
    true
}

#[inline]
pub fn touch_frame(pool: &mut BufferPool, slot: FrameId, hint: ReadHint) {
    let Some(found) = pool.frames[slot.raw as usize] else {
        return;
    };
    if !frame_needs_touch(found.heat, hint) {
        return;
    }
    touch_frame_slow(pool, slot, hint);
}

pub fn touch_frame_slow(pool: &mut BufferPool, slot: FrameId, hint: ReadHint) {
    let Some(found) = pool.frames[slot.raw as usize] else {
        return;
    };
    let mut next = found.heat;
    if matches!(hint, ReadHint::Branch) {
        note_branch(pool, slot);
        next = Heat::Branch;
    } else {
        // History tracks page numbers, independently of the version bucket.
        let j = found.tag.page.raw as u64 & (pool.recent.len() as u64 - 1);
        if let Some(seen) = pool.recent[j as usize]
            && seen.raw == found.tag.page.raw
        {
            next = Heat::Referenced;
        } else {
            if matches!(hint, ReadHint::Seek) {
                next = Heat::Cold;
            }
            pool.recent[j as usize] = Some(found.tag.page);
        }
    }
    if next != found.heat {
        let mut f = found;
        f.heat = next;
        pool.frames[slot.raw as usize] = Some(f);
    }
}

/// An invalidation parks the hand on its free slot. Branches survive one
/// more sweep than referenced pages; a scan has no protection on first touch.
pub fn victim(pool: &mut BufferPool) -> Result<FrameId, Error> {
    if let Some(free) = vacancy(pool) {
        return Ok(free);
    }
    let n = pool.frames.len() as u64;
    if n < pool.ceiling as u64 {
        return grow_pool(pool);
    }
    if n == 0 {
        return Err(Error::ResourceLimit);
    }
    // Each sweep demotes what it passes, so the third one always ends.
    for _pass in 0u64..3 {
        for _i in 0..n {
            let slot = FrameId { raw: pool.hand };
            pool.hand = ((pool.hand as u64 + 1) % n) as u32;
            let Some(hit) = pool.frames[slot.raw as usize] else {
                return Ok(slot);
            };
            let mut f = hit;
            match f.heat {
                Heat::Stream | Heat::Cold => return Ok(slot),
                Heat::Referenced => {
                    f.heat = Heat::Cold;
                }
                Heat::Branch => {
                    f.heat = Heat::Referenced;
                }
            }
            pool.frames[slot.raw as usize] = Some(f);
        }
    }
    Err(Error::Corrupt)
}

pub fn save_victim(p: &mut Pager, t: Ticket, v: VersionId) -> Result<(), Error> {
    let mut node = get_version(&mut p.work, v)?;
    let Body::Resident(spare) = node.body else {
        return Err(Error::Corrupt);
    };
    if node.page != t.tag.page {
        return Err(Error::Corrupt);
    }
    let page = frame_view(&p.pool, t)?;
    let body = spill_body(&mut p.work, spare, node.page, page)?;
    node.body = Body::Spilled(body);
    put_version(&mut p.work, v, node)
}

pub fn evict(p: &mut Pager, slot: FrameId) -> Result<(), Error> {
    if slot.raw as u64 >= p.pool.frames.len() as u64 {
        return Err(Error::Corrupt);
    }
    let Some(f) = p.pool.frames[slot.raw as usize] else {
        return Ok(());
    };
    let tag = f.tag;
    if let VersionKey::Private(v) = tag.version {
        let ticket = ticket_for(slot, f);
        if let Err(e) = save_victim(p, ticket, v) {
            p.phase = Phase::Poisoned;
            return Err(e);
        }
    } else if f.memory_dirty && matches!(p.lease.scope, LeaseScope::PrivateVolume) {
        flush_memory_frame(p, slot)?;
    }
    invalidate(&mut p.pool, tag);
    if p.pool.frames[slot.raw as usize].is_some() {
        return Err(Error::Corrupt);
    };
    Ok(())
}

pub fn reserve_frame(p: &mut Pager) -> Result<FrameId, Error> {
    let limit = p.pool.ceiling;
    if matches!(p.proof, Proof::Checking) {
        p.pool.ceiling = (limit as u64).min(WINDOW_BYTES / p.pool.geometry.size) as u32;
    }
    let slot = match victim(&mut p.pool) {
        Ok(v) => v,
        Err(e) => {
            p.pool.ceiling = limit;
            return Err(e);
        }
    };
    p.pool.ceiling = limit;
    evict(p, slot)?;
    Ok(slot)
}

pub fn assign_frame(
    pool: &mut BufferPool,
    slot: FrameId,
    tag: Tag,
    stamp: Epoch,
) -> Result<Ticket, Error> {
    if pool.frames[slot.raw as usize].is_some() {
        return Err(Error::Corrupt);
    }
    let f = Frame {
        tag,
        incarnation: stamp,
        content: stamp,
        heat: Heat::Stream,
        layout: LayoutProof::Unchecked,
        memory_dirty: false,
        layout_local: false,
    };
    link_frame(pool, slot, tag)?;
    pool.frames[slot.raw as usize] = Some(f);
    pool.free -= 1;
    pool.hand = ((slot.raw as u64 + 1) % pool.frames.len() as u64) as u32;
    if matches!(tag.version, VersionKey::Private(_)) {
        note_private(pool, slot);
    }
    Ok(ticket_for(slot, f))
}
