pub mod sidecars;
pub use sidecars::*;

use crate::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct PageId {
    pub raw: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameId {
    pub raw: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SlabId {
    pub raw: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MetaSlotId {
    pub raw: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClaimSlotId {
    pub raw: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BlockId {
    pub raw: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VersionId {
    pub raw: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BodyId {
    pub raw: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LevelId {
    pub raw: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TreeId {
    pub raw: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TableId {
    pub raw: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IndexId {
    pub raw: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ColumnId {
    pub raw: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CellId {
    pub raw: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProgramId {
    pub raw: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParamId {
    pub raw: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RunId {
    pub raw: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct WalFrame {
    pub raw: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Epoch {
    pub raw: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Geometry {
    pub size: u64,
    pub usable: u64,
}

impl DenseId for FrameId {
    fn of(value: u64) -> FrameId {
        FrameId { raw: value as u32 }
    }
    fn index(&self) -> u64 {
        self.raw as u64
    }
}

impl DenseId for SlabId {
    fn of(value: u64) -> SlabId {
        SlabId { raw: value as u32 }
    }
    fn index(&self) -> u64 {
        self.raw as u64
    }
}

impl DenseId for MetaSlotId {
    fn of(value: u64) -> MetaSlotId {
        MetaSlotId { raw: value as u32 }
    }
    fn index(&self) -> u64 {
        self.raw as u64
    }
}

impl DenseId for ClaimSlotId {
    fn of(value: u64) -> ClaimSlotId {
        ClaimSlotId { raw: value as u32 }
    }
    fn index(&self) -> u64 {
        self.raw as u64
    }
}

impl DenseId for LevelId {
    fn of(value: u64) -> LevelId {
        LevelId { raw: value as u32 }
    }
    fn index(&self) -> u64 {
        self.raw as u64
    }
}

impl DenseId for TreeId {
    fn of(value: u64) -> TreeId {
        TreeId { raw: value as u32 }
    }
    fn index(&self) -> u64 {
        self.raw as u64
    }
}

impl DenseId for TableId {
    fn of(value: u64) -> TableId {
        TableId { raw: value as u32 }
    }
    fn index(&self) -> u64 {
        self.raw as u64
    }
}

impl DenseId for IndexId {
    fn of(value: u64) -> IndexId {
        IndexId { raw: value as u32 }
    }
    fn index(&self) -> u64 {
        self.raw as u64
    }
}

impl DenseId for ColumnId {
    fn of(value: u64) -> ColumnId {
        ColumnId { raw: value as u32 }
    }
    fn index(&self) -> u64 {
        self.raw as u64
    }
}

impl DenseId for CellId {
    fn of(value: u64) -> CellId {
        CellId { raw: value as u32 }
    }
    fn index(&self) -> u64 {
        self.raw as u64
    }
}

impl DenseId for ProgramId {
    fn of(value: u64) -> ProgramId {
        ProgramId { raw: value as u32 }
    }
    fn index(&self) -> u64 {
        self.raw as u64
    }
}

impl DenseId for ParamId {
    fn of(value: u64) -> ParamId {
        ParamId { raw: value as u32 }
    }
    fn index(&self) -> u64 {
        self.raw as u64
    }
}

pub const WINDOW_BYTES: u64 = 262_144;

pub const MAX_DB_PAGES: u64 = 0xffff_fffe;

pub fn geometry(size: u64, reserved: u8) -> Result<Geometry, Error> {
    if !page_size_valid(size) || (size - reserved as u64) < MIN_USABLE_SIZE {
        return Err(Error::InvalidHeader);
    }
    Ok(Geometry {
        size,
        usable: size - reserved as u64,
    })
}

#[inline]
pub fn valid_geometry(g: Geometry) -> bool {
    g.size >= MIN_PAGE_SIZE
        && g.size <= MAX_PAGE_SIZE
        && (g.size & (g.size - 1)) == 0
        && g.usable >= MIN_USABLE_SIZE
        && g.usable <= g.size
        && g.size - g.usable <= 255
}

pub const PENDING_BYTE: u64 = 0x4000_0000;

#[inline]
pub fn lock_page(g: Geometry) -> u64 {
    PENDING_BYTE / g.size + 1
}

/// Whether page n holds the pending byte. Callers pass n <= MAX_DB_PAGES and
/// a power-of-two g.size <= MAX_PAGE_SIZE (or 0). For valid page sizes, g.size
/// divides PENDING_BYTE (2^30) and (n - 1) * g.size < 2^48 when n >= 1, so
/// equality holds iff n == lock_page(g); n == 0 wraps to 2^64 - g.size (or 0),
/// which never equals PENDING_BYTE.
#[inline(always)]
pub fn is_lock_page(g: Geometry, n: u64) -> bool {
    n.wrapping_sub(1).wrapping_mul(g.size) == PENDING_BYTE
}

pub fn page_id(g: Geometry, n: u64, limit: u64) -> Result<PageId, Error> {
    if !valid_geometry(g) || n == 0 || n > limit || n > MAX_DB_PAGES || is_lock_page(g, n) {
        return Err(Error::Corrupt);
    }
    Ok(PageId { raw: n as u32 })
}

pub fn page_offset(g: Geometry, id: PageId) -> Result<u64, Error> {
    let _ = page_id(g, id.raw as u64, MAX_DB_PAGES)?;
    Ok((id.raw as u64 - 1) * g.size)
}

pub fn frame_offset(g: Geometry, frame: WalFrame) -> Result<u64, Error> {
    if !valid_geometry(g) || frame.raw == 0 || frame.raw == 0xffff_ffff {
        return Err(Error::Corrupt);
    }
    Ok(WAL_HEADER_LEN + (frame.raw as u64 - 1) * (WAL_FRAME_HEADER_LEN + g.size))
}

pub fn tick(clock: &mut Epoch) -> Result<Epoch, Error> {
    if clock.raw == u64::MAX {
        return Err(Error::ResourceLimit);
    }
    clock.raw += 1;
    Ok(*clock)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    Reader,
    Exclusive,
    SharedWriter,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MainLock {
    None,
    Shared,
    Exclusive,
}

pub fn writer_access(access: Access) -> bool {
    matches!(access, Access::Exclusive) || matches!(access, Access::SharedWriter)
}

/// Named main and read-only log inputs may have aliases; any sidecar granted
/// mutations must have exactly one link on both its descriptor and its name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkPolicy {
    AllowAliases,
    Single,
}

pub fn input_links(access: Access) -> LinkPolicy {
    if writer_access(access) {
        LinkPolicy::Single
    } else {
        LinkPolicy::AllowAliases
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MainMode {
    Rollback,
    Wal,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SyncPolicy {
    Default,
    WalPending,
    AppleWal,
    Off,
    Normal,
    Full,
    Extra,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Checkpoint {
    Passive,
    Full,
    Restart,
    Truncate,
}

#[derive(Clone, Copy, Debug)]
pub struct Settings {
    pub sync: SyncPolicy,
    pub threshold: u64,
    pub fullfsync: bool,
    pub exclusive: bool,
    pub temp_store: u8,
}

#[derive(Clone, Copy, Debug)]
pub struct FileRef {
    pub id: FileId,
    pub raw: i32,
    pub reader: i32,
}

#[derive(Debug)]
pub struct Files {
    pub path: Str,
    // The sidecar names, spelled once per lease: a watched check allocates nothing.
    pub wal_name: Str,
    pub shm_name: Str,
    pub journal_name: Str,
    pub main: Option<FileRef>,
    pub wal: Option<FileRef>,
    pub journal: Option<FileRef>,
    pub shm: Option<FileRef>,
    // The main descriptor was opened read-write and can drain via sync on all targets.
    pub main_rw: bool,
    // The index descriptor can write marks; this lease created the index name.
    pub shm_rw: bool,
    pub made_shm: bool,
    // This lease rebuilt the index from the log, so its pin races no writer.
    pub recovered: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReadSlot {
    Zero,
    Positive(u32, u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Published {
    pub change: u32,
    pub end: u32,
    pub pages: u32,
    pub size: u64,
    pub big: bool,
    pub salt1: u32,
    pub salt2: u32,
    pub sum1: u32,
    pub sum2: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct LivePin {
    pub published: Published,
    pub slot: ReadSlot,
    pub backfill: u32,
    pub attempted: u32,
}

#[derive(Clone, Copy, Debug)]
pub enum Guard {
    Absent,
    Private,
    Watch,
    IdleLocked,
    Live(LivePin),
}

/// Who can reach the names. A private volume lives in this connection's own
/// memory (MemoryBase): it has no name for another owner to rename, replace
/// or create, so its leases never look one up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LeaseScope {
    Named,
    PrivateVolume,
}

#[derive(Clone, Copy, Debug)]
pub struct Lease {
    pub id: Epoch,
    pub access: Access,
    pub guard: Guard,
    pub scope: LeaseScope,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Extent {
    Virtual,
    Stored(u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CountWord {
    Valid,
    Stale(u32, u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HeaderRest {
    pub cache_hint: u32,
    pub largest_root: u32,
    pub incremental: u32,
    pub reserved72: u64,
    pub reserved80: u64,
    pub reserved88: u32,
    pub writer: u32,
    pub count: CountWord,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Head {
    pub header: DbHeader,
    pub extent: Extent,
    pub rest: HeaderRest,
}

#[derive(Clone, Copy, Debug)]
pub enum PageSource {
    Virtual,
    Main,
    Hot(u64),
    Log(WalFrame),
    Private(VersionId),
}

#[derive(Clone, Copy, Debug)]
pub enum Base {
    Virtual,
    Main,
    Recovered(Recovery),
    Wal(WalState),
}

#[derive(Clone, Copy, Debug)]
pub struct Snapshot {
    pub id: Epoch,
    pub main_epoch: Epoch,
    pub head: Head,
    pub main_bytes: u64,
    pub base: Base,
}

#[derive(Clone, Copy, Debug)]
pub enum Proof {
    Reader,
    Needed,
    Checking,
    Closed(Epoch, Epoch),
}

#[derive(Clone, Copy, Debug)]
pub enum Phase {
    Opening,
    Snapshot,
    Editing,
    Sealed,
    Appending,
    Armed,
    Installing,
    Published,
    Checkpointing,
    Poisoned,
}

/// Cumulative work on this lease, not a property inferred from the
/// current extent. None of these observations grants permission to write.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProofWork {
    pub admissions: u64,
    pub closed: u64,
    pub visits: u64,
    pub claims: u64,
    pub successors: u64,
    pub catalogs: u64,
    pub compiles: u64,
}

/// An IdleLocked hold's last append: the log ends exactly at its frontier of
/// that generation, and both header copies of the held index, `index` bytes
/// long, read zero. Claiming the index or entering a new hold forgets it.
#[derive(Clone, Copy, Debug)]
pub struct IdleAppend {
    pub gen_: Epoch,
    pub frames: u32,
    pub index: u64,
}

#[derive(Debug)]
pub struct Pager {
    // Only a stepped execution must cap every fully owned record. The
    // legacy streaming interfaces can still visit larger payloads.
    pub stepped: bool,
    pub observed: ProofWork,
    // PRAGMA cache_size as last set: pages when positive, KiB when negative.
    pub cache_size: Option<i64>,
    pub files: Files,
    pub lease: Lease,
    pub snap: Snapshot,
    pub pool: BufferPool,
    pub work: Workspace,
    pub edits: Versions,
    pub proof: Proof,
    pub phase: Phase,
    pub clock: Epoch,
    pub mutation: Epoch,
    pub schema_epoch: Epoch,
    pub io: IoBuffers,
    /// A private volume's committed bytes; empty for a named database.
    pub memory: MemoryBase,
    pub sql: SqlState,
    pub live_sql: Option<SqlState>,
    pub(crate) rng_slot: crate::random::RngSlot,
    pub attempt: DmlAttempt,
    pub clock_wall_ns: Option<i64>,
    pub zone_offset_s: Option<i64>,
    /// When true and `clock_wall_ns` is unset, statements flagged `uses_clock` read the host wall clock.
    pub real_clock: bool,
    /// When false, bypasses Fast* execution and prepare shortcuts in favor of canonical paths.
    pub fast_paths: bool,
    /// Per-call wall-clock reading injected by an entry point when `real_clock` is active.
    pub real_now_ns: Option<i64>,
    /// True when the active explicit transaction started as IMMEDIATE or EXCLUSIVE.
    pub tx_eager: bool,
    /// Connection-local `PRAGMA trusted_schema` flag (SQLite default `true`).
    /// Enforced for non-INNOCUOUS `bm25()` in views, triggers, and `CHECK` constraints.
    pub trusted_schema: bool,
    /// SipHash key inherited from the owning `Session` (or all-zero for bare pagers).
    pub hash_key: SipKey,
    /// Optional primary ABI status override recorded right before failing (e.g. READONLY = -8).
    pub err_primary: i32,
    /// Optional SQLite extended error code recorded right before failing (e.g. UNIQUE = 2067).
    pub err_ext: i32,
    /// PRAGMA busy_timeout in milliseconds (0..2^31-1).
    pub busy_timeout_ms: i64,
    /// The last published WAL index header this connection's snapshot follows.
    pub wal_token: Option<Published>,
    /// The header at the start of a deferred read snapshot, checked on first write.
    pub tx_snap: Option<Published>,
    /// What this IdleLocked hold's last append left behind.
    pub idle_append: Option<IdleAppend>,
    /// Whether this connection holds GUARD_WAL_WRITE_LOCK for its transaction.
    pub tx_write_lock: bool,
    /// Whether this connection holds its read-mark slot lock (WAL) or shared main lock (rollback).
    pub read_lock_held: bool,
    /// Advisory main-file lock currently held in rollback mode.
    pub main_lock: MainLock,
    /// Whether this session releases rollback-mode main locks when idle.
    pub rollback_dynamic: bool,
    /// Mirrors PRAGMA locking_mode=EXCLUSIVE so idle rollback locks stay held.
    pub lock_exclusive_mode: bool,
    /// Index file identity created or probed before sole main ownership was proved.
    pub shm_needs_sole_owner: Option<FileId>,
    /// Committed page and last-leaf landings, valid for one origin key.
    pub memo: SeekMemo,
    pub requests: u64,
    pub bytes_read: u64,
}

#[derive(Debug)]
pub struct IoBuffers {
    pub read: Bytes,
    pub fork: Bytes,
    pub batch: Bytes,
    // The live index regions a shared WAL map resolves pages through.
    pub shm: Bytes,
    // One borrowed physical run, shared by proof and copy-out cursors.
    pub proof_run: Option<ProofRun>,
    // The sampled and confirming index prefixes of a live pin.
    pub index: Bytes,
    pub confirm: Bytes,
    // The staged WAL frames and page numbers of one append, and a weak handle
    // to the writable index map.
    pub wal_buf: Bytes,
    pub frame_pages: Vec<u32>,
    pub shm_rw: Option<ShmRw>,
    // Reused bounded DFS stack for count_cells (at most MAX_BTREE_DEPTH frames).
    pub count_stack: Vec<CountFrame>,
    // Cached raw 100-byte DB header matching (head_raw_snap, head_raw_mut, head_raw_len).
    pub head_raw: Bytes,
    pub head_raw_snap: Epoch,
    pub head_raw_mut: Epoch,
    pub head_raw_len: u64,
}

#[derive(Clone, Copy, Debug)]
pub struct CountFrame {
    pub pgno: u32,
    pub hdr: u64,
    pub next: u64,
    pub ticket: Ticket,
    pub layout: PageLayout,
}

#[derive(Clone, Copy, Debug)]
pub enum ReadHint {
    Seek,
    Branch,
    Scan,
    ProofStream,
    Chain(i32, u64),
}

#[derive(Clone, Copy, Debug)]
pub enum VisibilityAt {
    Current,
    Committed,
}

#[inline]
pub fn fd_io<R>(raw: i32, mut body: impl FnMut(Fd) -> R) -> R {
    let fd = Fd { raw };
    body(fd)
}

pub fn adopt_fd(fd: Fd) -> i32 {
    fd.raw
}

pub fn close_fd(raw: &mut i32) {
    if *raw < 0 {
        return;
    }
    let held = *raw;
    *raw = -1;
    close_quiet(Fd { raw: held });
}

pub fn read_slot(f: FileRef, at: u64, len: u64, dst: &mut Bytes) -> Result<(), Error> {
    let raw = if f.reader >= 0 { f.reader } else { f.raw };
    if raw < 0 {
        return Err(Error::Io);
    }
    match fd_io(raw, |fd| read_exact(fd, at, len, dst)) {
        Ok(_) => Ok(()),
        Err(e) => Err(e),
    }
}

pub fn has_file_identity(st: Stat) -> bool {
    matches!(st.kind, FileKind::File) && st.file_id().is_some()
}

pub fn same_regular_file(a: Stat, b: Stat) -> bool {
    let Some(id) = a.file_id() else {
        return false;
    };
    matches!(a.kind, FileKind::File) && matches!(b.kind, FileKind::File) && b.file_id() == Some(id)
}

/// Revalidates after acquiring a lock on `fd` that `fd` is a regular file with a known file ID
/// and `path` still resolves (`lstat`) to that same device and full file number.
/// Missing file identity or non-regular files fail `Error.Io`; concurrent unlink
/// or replacement by another known regular file fails `Error.Busy`. Mutable
/// sidecars require exactly one link on both the descriptor and the name.
pub fn verify_locked_path(path: &str, fd: Fd, links: LinkPolicy) -> Result<Stat, Error> {
    let got = fs::stat_fd(fd).map_err(|e| io_to_err(&e))?;
    if !has_file_identity(got) {
        return Err(Error::Io);
    }
    let cur = match fs::stat(path) {
        Ok(v) => v,
        Err(e) => {
            if matches!(e.kind, IoKind::NotFound) {
                return Err(Error::Busy);
            }
            return Err(io_to_err(&e));
        }
    };
    if !has_file_identity(cur) {
        return Err(Error::Io);
    }
    if !same_regular_file(cur, got) {
        return Err(Error::Busy);
    }
    if matches!(links, LinkPolicy::Single) && (got.nlink != 1 || cur.nlink != 1) {
        return Err(Error::Io);
    }
    Ok(got)
}

/// Remove a pathname this call just created when later validation fails. Only
/// call this for private names (such as spill files) or while holding the
/// exclusive locks that bar concurrent openers from adopting the same inode.
/// Unlinks only when the created inode supplied a usable identity and the path
/// still names that exact inode; a mutable sidecar must still have one link.
pub fn cleanup_created_file(path: &str, made: Option<Stat>, links: LinkPolicy) {
    let Some(created) = made else {
        return;
    };
    if !has_file_identity(created) {
        return;
    }
    let current = match fs::stat(path) {
        Ok(st) => st,
        Err(_) => return,
    };
    if !same_regular_file(current, created) {
        return;
    }
    if matches!(links, LinkPolicy::Single) && (created.nlink != 1 || current.nlink != 1) {
        return;
    }
    if let Err(e) = fs::remove(path) {
        let _ = e;
    }
}

/// Whether a file reopened right after exclusive creation was still empty or
/// already written by a concurrent opener of the published name.
#[derive(Clone, Copy, Debug)]
pub enum ClaimedFile {
    Empty(FileRef),
    Populated(FileRef),
}

/// Default POSIX permission bits (masked by umask) for a newly created main
/// database file, and for sidecars on virtual filesystems reporting `Stat.mode == 0`.
pub const DEFAULT_FILE_MODE: u32 = 0o644;

/// Owner read/write bits kept on created sidecars so a read-only database
/// (such as 0o444 or 0o400) does not break the read-write reopen in `finish_claimed_file`.
pub const OWNER_RW_MODE: u32 = 0o600;

/// POSIX `rwxrwxrwx` mask; strips file-type and setuid/setgid/sticky bits.
pub const FILE_PERM_MASK: u32 = 0o777;

/// Derive sidecar creation permission bits from the main database's raw
/// `Stat.mode` word. Returns `DEFAULT_FILE_MODE` (0o644) when `raw_mode == 0`
/// (virtual/in-memory layers without POSIX mode bits; real POSIX regular files
/// always set `S_IFREG`, so even a 0o000 file is non-zero and yields 0o600).
pub fn sidecar_mode_of(raw_mode: u16) -> u32 {
    if raw_mode == 0 {
        return DEFAULT_FILE_MODE;
    }
    (raw_mode as u32 & FILE_PERM_MASK) | OWNER_RW_MODE
}

/// Creation permission bits for a new `-journal`, `-wal`, or `-shm` sidecar,
/// read from the already-open main database descriptor (never by path).
pub fn sidecar_mode(main: Option<FileRef>) -> Result<u32, Error> {
    let Some(f) = main else {
        return Err(Error::Io);
    };
    Ok(sidecar_mode_of(slot_stat(f)?.mode))
}

/// Claim a missing main or sidecar name with O_EXCL and explicit creation
/// `mode` (masked by umask), then reopen the same inode for reading and writing.
/// The caller drains the name. CreateNew is write-only. The reopened descriptor
/// must be the empty file we created; both descriptors and the name must show a
/// single link for a sidecar. Once published, the name is never unlinked on
/// failure because a peer may hold it.
pub fn create_exclusive_file(path: &str, links: LinkPolicy, mode: u32) -> Result<FileRef, Error> {
    let claim = match fs::open_mode_os(path, OpenHow::CreateNew, mode) {
        Ok(v) => v,
        Err(e) => {
            if matches!(e.kind, IoKind::Exists) {
                return Err(Error::Busy);
            }
            return Err(io_to_err(&e));
        }
    };
    match finish_claimed_file(path, claim, links)? {
        ClaimedFile::Empty(file) => Ok(file),
        ClaimedFile::Populated(file) => {
            let mut slot: Option<FileRef> = Some(file);
            close_slot(&mut slot);
            Err(Error::Busy)
        }
    }
}

/// Reopen a freshly created O_EXCL file read-write and verify it still names
/// the same regular inode. Once the exclusive open succeeds, the name is
/// visible to peers, so this helper never unlinks it on failure, and metadata
/// or identity failures are never mistaken for an inability to create it.
pub fn finish_claimed_file(path: &str, claim: Fd, links: LinkPolicy) -> Result<ClaimedFile, Error> {
    let _claim_guard = Scoped::new(claim, close_quiet);
    let made = fs::stat_fd(claim).map_err(|e| io_to_err(&e))?;
    if !has_file_identity(made) || (matches!(links, LinkPolicy::Single) && made.nlink != 1) {
        return Err(Error::Io);
    }
    let fd = match fs::open(path, OpenHow::ReadWrite) {
        Ok(v) => v,
        Err(e) => {
            if matches!(e.kind, IoKind::NotFound) {
                return Err(Error::Busy);
            }
            return Err(io_to_err(&e));
        }
    };
    let result: Result<_, Error> = (|| {
        let st = verify_locked_path(path, fd, links)?;
        if !same_regular_file(st, made) {
            return Err(Error::Busy);
        }
        let Some(id) = st.file_id() else {
            return Err(Error::Io);
        };
        let file = FileRef {
            id,
            raw: adopt_fd(fd),
            reader: -1,
        };
        if made.len == 0 && st.len == 0 {
            Ok(ClaimedFile::Empty(file))
        } else {
            Ok(ClaimedFile::Populated(file))
        }
    })();
    if result.is_err() {
        close_quiet(fd);
    }
    result
}

pub fn regular_stat(path: &str) -> Result<Option<Stat>, Error> {
    let st = match fs::stat(path) {
        Ok(v) => v,
        Err(e) => {
            if matches!(e.kind, IoKind::NotFound) {
                return Ok(None);
            }
            return Err(io_to_err(&e));
        }
    };
    if !matches!(st.kind, FileKind::File) {
        return Err(Error::Io);
    }
    Ok(Some(st))
}

pub fn read_exact(fd: Fd, offset: u64, n: u64, dst: &mut Bytes) -> Result<(), Error> {
    dst.clear();
    if offset > MAX_FILE_LEN || n > MAX_FILE_LEN - offset {
        return Err(Error::ResourceLimit);
    }
    while (dst.len() as u64) < n {
        let at = dst.len() as u64;
        let got = fs::read_at(fd, offset + at, n - at, dst).map_err(|e| io_to_err(&e))?;
        if got == 0 {
            return Err(Error::Truncated);
        }
        if got > n - at || dst.len() as u64 - at != got {
            return Err(Error::Io);
        }
    }
    Ok(())
}

/// Writes all of `src` at `offset`. Package-private: every descriptor this
/// package writes is opened Read, ReadWrite or CreateNew and never given
/// O_APPEND later, so its current flags carry none and a write skips the
/// per-call append probe.
pub fn write_exact(fd: Fd, offset: u64, src: &[u8]) -> Result<(), Error> {
    if offset > MAX_FILE_LEN || src.len() as u64 > MAX_FILE_LEN - offset {
        return Err(Error::ResourceLimit);
    }
    let n = fs::write_at(fd, offset, src).map_err(|e| io_to_err(&e))?;
    if n != src.len() as u64 {
        return Err(Error::Io);
    };
    Ok(())
}

pub fn close_slot(slot: &mut Option<FileRef>) {
    let prior = *slot;
    *slot = None;
    if let Some(held) = prior {
        let mut f = held;
        close_fd(&mut f.reader);
        close_fd(&mut f.raw);
    }
}

pub fn close_files(mut f: Files) {
    close_slot(&mut f.journal);
    close_slot(&mut f.wal);
    close_slot(&mut f.shm);
    close_slot(&mut f.main);
}

/// Read metadata for an open `FileRef` by descriptor and confirm it still names
/// the same regular inode.
pub fn slot_stat(f: FileRef) -> Result<Stat, Error> {
    if f.raw < 0 {
        return Err(Error::Io);
    }
    let st = match fd_io(f.raw, |fd| fs::stat_fd(fd)) {
        Ok(s) => s,
        Err(e) => return Err(io_to_err(&e)),
    };
    if !matches!(st.kind, FileKind::File) || st.file_id() != Some(f.id) {
        return Err(Error::Io);
    }
    Ok(st)
}

pub fn slot_len(slot: Option<FileRef>) -> Result<u64, Error> {
    let Some(f) = slot else {
        return Ok(0);
    };
    Ok(slot_stat(f)?.len)
}

pub fn check_name(path: &str, f: FileRef, links: LinkPolicy) -> Result<(), Error> {
    if f.raw < 0 {
        return Err(Error::Io);
    }
    if matches!(links, LinkPolicy::Single) {
        let st = guard_verify_slot(f.raw, path, LinkPolicy::Single)?;
        if st.file_id() != Some(f.id) {
            return Err(Error::Busy);
        }
        return Ok(());
    }
    let Some(st) = regular_stat(path)? else {
        return Err(Error::Busy);
    };
    if !has_file_identity(st) {
        return Err(Error::Io);
    }
    if st.file_id() != Some(f.id) {
        return Err(Error::Busy);
    };
    Ok(())
}

/// The one sidecar rule: a held slot still names its very file, and an empty
/// slot still has no file behind its name. Anything else is another owner.
pub fn check_slot(name: &str, slot: Option<FileRef>, links: LinkPolicy) -> Result<(), Error> {
    match slot {
        Some(f) => check_name(name, f, links),
        None => {
            if regular_stat(name)?.is_some() {
                return Err(Error::Busy);
            };
            Ok(())
        }
    }
}

/// Check the protected names even on hits. Appends beyond a live pin are legal.
/// A descriptor-pinned WAL lease is the exception: like stock SQLite it holds
/// the main range and the DMS on these descriptors (a live pin also a read
/// mark, an EXCLUSIVE lease every lock), so no peer can retire its log or
/// index, and it reads and writes whatever its descriptors name.
pub fn check_lease(p: &Pager) -> Result<(), Error> {
    if matches!(p.phase, Phase::Poisoned) {
        return Err(Error::Io);
    }
    if matches!(p.lease.guard, Guard::Live(_)) {
        return pinned_files(p);
    }
    if exclusive_wal(p) && p.files.wal.is_some() {
        return pinned_files(p);
    }
    if is_rollback_dynamic(p)
        && matches!(p.lease.guard, Guard::Private | Guard::Watch)
        && matches!(p.main_lock, MainLock::None)
        && !matches!(p.phase, Phase::Editing | Phase::Sealed | Phase::Armed)
    {
        let Some(main) = p.files.main else {
            return Err(Error::Io);
        };
        return check_name(&p.files.path, main, LinkPolicy::AllowAliases);
    }
    check_lease_names(p)
}

/// The full name proof, kept at open, adoption, retirement, a mode change
/// and every lease that pins no WAL descriptor.
pub fn check_lease_names(p: &Pager) -> Result<(), Error> {
    if matches!(p.phase, Phase::Poisoned) {
        return Err(Error::Io);
    }
    if matches!(p.lease.scope, LeaseScope::PrivateVolume) {
        return Ok(());
    }
    if matches!(p.lease.guard, Guard::Absent) {
        if p.files.main.is_some()
            || regular_stat(&p.files.path)?.is_some()
            || regular_stat(&p.files.shm_name)?.is_some()
        {
            return Err(Error::Busy);
        }
        // Empty WAL/journal names sampled at acquisition stay those very files
        // and stay empty; a new or replaced name belongs to another creator.
        check_slot(
            &p.files.journal_name,
            p.files.journal,
            input_links(p.lease.access),
        )?;
        check_slot(&p.files.wal_name, p.files.wal, input_links(p.lease.access))?;
        if slot_len(p.files.journal)? != 0 || slot_len(p.files.wal)? != 0 {
            return Err(Error::Busy);
        }
        return Ok(());
    }
    let Some(main) = p.files.main else {
        return Err(Error::Io);
    };
    check_name(&p.files.path, main, LinkPolicy::AllowAliases)?;
    if p.files.shm.is_none()
        && (matches!(p.lease.guard, Guard::IdleLocked) || matches!(p.lease.guard, Guard::Live(_)))
    {
        return Err(Error::Busy);
    }
    check_slot(&p.files.shm_name, p.files.shm, LinkPolicy::Single)?;
    check_slot(&p.files.wal_name, p.files.wal, input_links(p.lease.access))?;
    check_slot(
        &p.files.journal_name,
        p.files.journal,
        input_links(p.lease.access),
    )
}

/// PRAGMA locking_mode=EXCLUSIVE on a WAL database: the lease holds every
/// kernel lock on its open descriptors for as long as it lasts.
pub fn exclusive_wal(p: &Pager) -> bool {
    matches!(p.lease.access, Access::Exclusive)
        && matches!(p.lease.guard, Guard::IdleLocked)
        && matches!(p.snap.base, Base::Wal(_))
}

/// A named WAL lease whose writes and commits trust its held descriptors
/// (see check_lease); a missing -wal is still adopted by name.
pub fn descriptor_pinned_wal(p: &Pager) -> bool {
    matches!(p.lease.scope, LeaseScope::Named)
        && matches!(p.snap.base, Base::Wal(_))
        && p.files.wal.is_some()
        && (matches!(p.lease.guard, Guard::Live(_)) || exclusive_wal(p))
}

/// Whether the current target supports atomic OFD byte-range upgrades and
/// downgrades on one descriptor (Linux and Darwin), matching `posix_range_lock`.
pub fn rollback_dynamic_supported() -> bool {
    matches!(target_os(), Os::Linux | Os::MacOs)
}

/// Whether this pager manages rollback-mode main locks per statement/transaction.
pub fn is_rollback_dynamic(p: &Pager) -> bool {
    p.rollback_dynamic
        && matches!(p.lease.scope, LeaseScope::Named)
        && !matches!(p.lease.guard, Guard::Live(_) | Guard::IdleLocked)
        && !matches!(p.snap.base, Base::Wal(_))
}

/// A named rollback-mode lease actively holding a shared main lock: its main
/// identity, journal absence and header were proved when the lock was taken.
#[inline(always)]
pub fn pinned_rollback_read(p: &Pager) -> bool {
    is_rollback_dynamic(p)
        && matches!(p.lease.guard, Guard::Private)
        && matches!(p.main_lock, MainLock::Shared)
}

/// A prepared write can keep editing private pages through the locked
/// main descriptor. We check all four names on lock acquisition (BEGIN
/// IMMEDIATE or EXCLUSIVE), on upgrade, or at transaction entry when
/// locking_mode=EXCLUSIVE retains the lock.
/// verify_commit_names checks them again before any journal or main-file
/// write. Never use this proof to open a sidecar or publish a transaction.
pub fn pinned_rollback_edit(p: &Pager) -> bool {
    is_rollback_dynamic(p)
        && matches!(p.lease.guard, Guard::Private)
        && matches!(p.lease.access, Access::Exclusive)
        && matches!(p.main_lock, MainLock::Exclusive)
        && matches!(p.phase, Phase::Editing)
        && in_transaction(p)
        && matches!(p.snap.base, Base::Main)
        && matches!(p.files.main, Some(main) if main.raw >= 0 && p.files.journal.is_none() && p.files.wal.is_none() && p.files.shm.is_none())
}

/// Idle dynamic rollback lease whose main-file name proof runs immediately
/// when the caller enters `ensure_fresh_session_in`.
pub fn rollback_deferred_lease_check(p: &Pager) -> bool {
    is_rollback_dynamic(p)
        && matches!(p.lease.guard, Guard::Private)
        && matches!(p.main_lock, MainLock::None)
        && !matches!(p.phase, Phase::Editing | Phase::Armed)
}

/// A Windows WAL writer without a shared index holds the exclusive main
/// lock until close. Skip the four path lookups at statement boundaries
/// only: the lock permits renames, so physical reads, commits, checkpoints
/// and sidecar changes keep their existing identity checks.
pub fn windows_wal_statement_pinned(p: &Pager) -> bool {
    if matches!(target_os(), Os::Windows)
        && matches!(p.lease.scope, LeaseScope::Named)
        && matches!(p.lease.access, Access::Exclusive)
        && matches!(p.main_lock, MainLock::Exclusive)
        && matches!(p.lease.guard, Guard::Private | Guard::Watch)
        && matches!(p.snap.base, Base::Wal(_))
        && p.files.shm.is_none()
        && let Some(main) = p.files.main
        && main.raw >= 0
        && let Some(wal) = p.files.wal
        && wal.raw >= 0
        && !matches!(p.phase, Phase::Poisoned)
    {
        true
    } else {
        false
    }
}

/// A private main lock cannot pin a named WAL: after a rename, another
/// owner can reuse its frames even while this writer is editing.
#[inline]
pub fn private_edit_pinned(p: &Pager) -> bool {
    matches!(p.lease.guard, Guard::Private)
        && (matches!(p.lease.scope, LeaseScope::PrivateVolume)
            || !matches!(p.snap.base, Base::Wal(_)))
}

/// The lease a read proves at the API boundary and after unpinned fills.
/// EXCLUSIVE WAL and live pins trust their held descriptors; pinned shared
/// rollback reads prove names and header on lock acquisition instead of on
/// every read or cache miss. Unlocked and active exclusive rollback leases
/// still prove names through check_lease.
pub fn check_read_lease(p: &Pager) -> Result<(), Error> {
    if exclusive_wal(p) {
        if matches!(p.phase, Phase::Poisoned) {
            return Err(Error::Io);
        }
        return pinned_files(p);
    }
    if pinned_rollback_read(p) {
        if matches!(p.phase, Phase::Poisoned) {
            return Err(Error::Io);
        }
        if p.files.main.is_none() {
            return Err(Error::Io);
        }
        return Ok(());
    }
    check_lease(p)
}

/// A descriptor-pinned lease still holds the descriptors it pins.
pub fn pinned_files(p: &Pager) -> Result<(), Error> {
    if p.files.main.is_none() {
        return Err(Error::Io);
    }
    if p.files.shm.is_none() {
        return Err(Error::Busy);
    };
    Ok(())
}

pub fn virtual_head() -> Head {
    Head {
        header: DbHeader {
            page_size: 4096,
            reserved: 0,
            write_version: 1,
            read_version: 1,
            change_counter: 0,
            page_count: 1,
            freelist_trunk: 0,
            freelist_pages: 0,
            schema_cookie: 0,
            schema_format: 4,
            text_encoding: SQLITE_TEXT_UTF8,
            user_version: 0,
            application_id: 0,
        },
        extent: Extent::Virtual,
        rest: HeaderRest {
            cache_hint: 0,
            largest_root: 0,
            incremental: 0,
            reserved72: 0,
            reserved80: 0,
            reserved88: 0,
            writer: 0,
            count: CountWord::Valid,
        },
    }
}

pub fn decode_head(prefix: &[u8], bytes: u64) -> Result<Head, Error> {
    let h = parse_header(prefix)?;
    if bytes > MAX_DB_PAGES * h.page_size || h.page_count > MAX_DB_PAGES {
        return Err(Error::Truncated);
    }
    let pages = if h.page_count != 0 {
        h.page_count
    } else {
        bytes / h.page_size
    };
    let valid = be32(prefix, 92)?;
    let rest = HeaderRest {
        cache_hint: be32(prefix, 48)?,
        largest_root: be32(prefix, 52)?,
        incremental: be32(prefix, 64)?,
        reserved72: be64(prefix, 72)?,
        reserved80: be64(prefix, 80)?,
        reserved88: be32(prefix, 88)?,
        writer: be32(prefix, 96)?,
        count: if valid == h.change_counter {
            CountWord::Valid
        } else {
            CountWord::Stale(be32(prefix, 28)?, valid)
        },
    };
    Ok(Head {
        header: h,
        extent: Extent::Stored(pages as u32),
        rest,
    })
}

pub fn encode_head(h: Head, dst: &mut Bytes) -> Result<(), Error> {
    let x = h.header;
    let r = h.rest;
    let _ = geometry(x.page_size, x.reserved)?;
    if (dst.len() as u64) < DB_HEADER_LEN || x.page_count > MAX_DB_PAGES {
        return Err(Error::Corrupt);
    }
    copy_bytes(dst, 0, &DB_MAGIC, 0, DB_MAGIC_LEN);
    let size = if x.page_size == MAX_PAGE_SIZE {
        1u16
    } else {
        x.page_size as u16
    };
    store_u16_le(dst, 16, size.swap_bytes());
    dst[18] = x.write_version;
    dst[19] = x.read_version;
    dst[20] = x.reserved;
    copy_bytes(dst, 21, b"@  ", 0, 3);
    let (count, valid) = match r.count {
        CountWord::Valid => (x.page_count as u32, x.change_counter),
        CountWord::Stale(n, v) => (n, v),
    };
    store_u32_le(dst, 24, x.change_counter.swap_bytes());
    store_u32_le(dst, 28, count.swap_bytes());
    store_u32_le(dst, 32, x.freelist_trunk.swap_bytes());
    store_u32_le(dst, 36, x.freelist_pages.swap_bytes());
    store_u32_le(dst, 40, x.schema_cookie.swap_bytes());
    store_u32_le(dst, 44, x.schema_format.swap_bytes());
    store_u32_le(dst, 48, r.cache_hint.swap_bytes());
    store_u32_le(dst, 52, r.largest_root.swap_bytes());
    store_u32_le(dst, 56, x.text_encoding.swap_bytes());
    store_u32_le(dst, 60, x.user_version.swap_bytes());
    store_u32_le(dst, 64, r.incremental.swap_bytes());
    store_u32_le(dst, 68, x.application_id.swap_bytes());
    store_u64_le(dst, 72, r.reserved72.swap_bytes());
    store_u64_le(dst, 80, r.reserved80.swap_bytes());
    store_u32_le(dst, 88, r.reserved88.swap_bytes());
    store_u32_le(dst, 92, valid.swap_bytes());
    store_u32_le(dst, 96, r.writer.swap_bytes());
    Ok(())
}

pub fn make_virtual_page(head: Head, dst: &mut Bytes) -> Result<(), Error> {
    let g = geometry(head.header.page_size, head.header.reserved)?;
    dst.clear();
    dst.resize(g.size as usize, 0);
    encode_head(head, dst)?;
    dst[DB_HEADER_LEN as usize] = PAGE_LEAF_TABLE;
    if g.usable != MAX_PAGE_SIZE {
        store_u16_le(dst, 105, (g.usable as u16).swap_bytes());
    };
    Ok(())
}

pub fn current_head(p: &Pager) -> Head {
    if let Some(h) = p.edits.live {
        return h;
    }
    p.snap.head
}

pub fn extent_pages(h: Head) -> u64 {
    match h.extent {
        Extent::Virtual => 1,
        Extent::Stored(n) => n as u64,
    }
}

pub fn header(p: &Pager) -> DbHeader {
    current_head(p).header
}

pub fn page_size(p: &Pager) -> u64 {
    header(p).page_size
}

pub fn usable(p: &Pager) -> u64 {
    usable_size(header(p))
}

pub fn page_count(p: &Pager) -> u64 {
    extent_pages(current_head(p))
}

pub fn wal_pages(p: &Pager) -> u64 {
    if let Base::Wal(w) = p.snap.base {
        return w.committed.frames as u64;
    }
    0
}

pub fn reachable_pages(p: &Pager) -> u64 {
    if matches!(p.phase, Phase::Editing)
        || matches!(p.snap.base, Base::Virtual)
        || matches!(p.snap.base, Base::Recovered(_))
    {
        return page_count(p);
    }
    // The index does not count distinct pages; the committed extent bounds them.
    if let Base::Wal(w) = p.snap.base
        && w.shared.is_some()
    {
        return page_count(p);
    }
    let mut n = p.snap.main_bytes / page_size(p);
    if matches!(p.lease.guard, Guard::Live(_)) {
        n = n.min(page_count(p));
    }
    if let Base::Wal(w) = p.snap.base
        && w.committed.frames != 0
    {
        n += match w.map {
            PageLookup::Indexed(d) => d.count,
            PageLookup::Replay(count) => count,
        };
    }
    n
}

pub fn page_header_off(pgno: u32) -> u64 {
    if pgno == 1 { DB_HEADER_LEN } else { 0 }
}

pub fn journal_mode(h: DbHeader) -> MainMode {
    if h.write_version == 2 && h.read_version == 2 {
        MainMode::Wal
    } else {
        MainMode::Rollback
    }
}

pub fn empty_directory(kind: DirectoryKind) -> Directory {
    Directory {
        kind,
        mode: DirMode::Flat,
        count: 0,
    }
}

pub fn workspace_new(policy: ScratchPolicy) -> Workspace {
    Workspace {
        policy,
        limits: WorkLimits {
            flat_keys: 32768,
            hot_versions: 32768,
            claim_blocks: 512,
            meta_tiles: 512,
        },
        io: PrivateIo {
            body_reads: 0,
            body_writes: 0,
            tile_reads: 0,
            tile_writes: 0,
        },
        meta: MetaCache {
            bytes: Vec::new(),
            tags: Vec::new(),
            buckets: Vec::new(),
            high: 0,
            free: None,
        },
        transfer: Bytes::new(),
        meta_file: None,
        bodies: None,
        spool_file: None,
        spool_top: 0,
        body_high: 0,
        nodes: Vec::new(),
        bits: ClaimBank {
            chunks: Vec::new(),
            blocks: Vec::new(),
        },
        heads: FlatTable {
            slots: Vec::new(),
            ordered: Vec::new(),
        },
        source: FlatTable {
            slots: Vec::new(),
            ordered: Vec::new(),
        },
        scratch: Vec::new(),
    }
}

pub fn empty_log() -> WalState {
    WalState {
        generation: None,
        committed: Frontier {
            frames: 0,
            pages: 0,
            sum: Pair { a: 0, b: 0 },
        },
        map: PageLookup::Indexed(empty_directory(DirectoryKind::Frames)),
        handoff: Handoff::Inherited,
        stable: Durability::Unknown,
        installed: Install::Unknown,
        restart: Restart::Continuing,
        shared: None,
    }
}

pub fn data_budget(access: Access) -> u64 {
    if matches!(access, Access::Reader) {
        8_388_608
    } else {
        16_777_216
    }
}

/// Preserve a custom PRAGMA cache_size ceiling across snapshot refreshes and
/// page-size changes; an unset connection uses the access default budget.
pub fn pool_for(g: Geometry, cache: Option<i64>, access: Access) -> Result<BufferPool, Error> {
    let limit = match cache {
        Some(setting) => cache_frames(setting, g.size) * g.size,
        None => data_budget(access),
    };
    pool_new(g, limit)
}

// No descriptors or backing storage yet. All error exits from acquire can
// now unwind the same two owners, including a partially acquired file set.
/// Whether an existing regular database file is already in WAL mode. Used
/// only to choose the writer's lock level before opening the file.
pub fn main_is_wal(path: &str) -> bool {
    // A hot rollback journal may still hold the real page one while main carries
    // an uncommitted WAL version header; recovery needs the exclusive writer.
    let hot = match regular_stat(&heme_rt::text(&[&path, &"-journal"])) {
        Ok(Some(j)) => j.len != 0,
        Ok(None) => false,
        Err(_) => false,
    };
    if hot {
        return false;
    }
    let fd = match fs::open(path, OpenHow::Read) {
        Ok(v) => v,
        Err(e) => {
            let _ = e;
            return false;
        }
    };
    let _fd_guard = Scoped::new(fd, close_quiet);
    let st = match fs::stat_fd(fd) {
        Ok(v) => v,
        Err(e) => {
            let _ = e;
            return false;
        }
    };
    if !matches!(st.kind, FileKind::File) || st.len < DB_HEADER_LEN {
        return false;
    }
    let mut buf = vec![0; DB_HEADER_LEN as usize];
    let _read = match 'try_1: {
        match read_exact(fd, 0, DB_HEADER_LEN, &mut buf) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(true)
    } {
        Ok(v) => v,
        Err(e) => {
            let _ = e;
            return false;
        }
    };
    let b = &buf;
    b[18] == 2 && b[19] == 2
}

pub fn opening_pager(path: &str, access: Access, scratch: &str) -> Result<Pager, Error> {
    if path.is_empty() || until_nul(path.as_bytes()).len() != path.len() {
        return Err(Error::Io);
    }
    // The retained file name and scratch directory must outlive both caller borrows.
    let policy = if matches!(access, Access::Reader) {
        ScratchPolicy::ReadOnly
    } else if !scratch.is_empty() {
        ScratchPolicy::Directory(scratch.to_text())
    } else {
        ScratchPolicy::Directory(fs::parent(path).unwrap_or_else(|| ".").to_text())
    };
    let head = virtual_head();
    let g = geometry(head.header.page_size, head.header.reserved)?;
    Ok(Pager {
        files: Files {
            path: path.to_text(),
            wal_name: heme_rt::text(&[&path, &"-wal"]),
            shm_name: heme_rt::text(&[&path, &"-shm"]),
            journal_name: heme_rt::text(&[&path, &"-journal"]),
            main: None,
            wal: None,
            shm: None,
            journal: None,
            main_rw: false,
            shm_rw: false,
            made_shm: false,
            recovered: false,
        },
        lease: Lease {
            access,
            guard: Guard::Absent,
            id: Epoch { raw: 1 },
            scope: LeaseScope::Named,
        },
        snap: Snapshot {
            id: Epoch { raw: 2 },
            main_epoch: Epoch { raw: 3 },
            head,
            base: Base::Virtual,
            main_bytes: 0,
        },
        pool: pool_new(g, data_budget(access))?,
        work: workspace_new(policy),
        edits: empty_versions(),
        proof: if matches!(access, Access::Reader) {
            Proof::Reader
        } else {
            Proof::Needed
        },
        phase: Phase::Opening,
        clock: Epoch { raw: 5 },
        mutation: Epoch { raw: 4 },
        schema_epoch: Epoch { raw: 5 },
        io: IoBuffers {
            read: Bytes::new(),
            fork: Bytes::new(),
            batch: Bytes::new(),
            shm: Bytes::new(),
            proof_run: None,
            index: Bytes::new(),
            confirm: Bytes::new(),
            wal_buf: Bytes::new(),
            frame_pages: Vec::new(),
            shm_rw: None,
            count_stack: Vec::new(),
            head_raw: Bytes::new(),
            head_raw_snap: Epoch { raw: 0 },
            head_raw_mut: Epoch { raw: 0 },
            head_raw_len: 0,
        },
        hash_key: default_hash_key(),
        requests: 0,
        bytes_read: 0,
        stepped: false,
        observed: ProofWork {
            admissions: 0,
            closed: 0,
            visits: 0,
            claims: 0,
            successors: 0,
            catalogs: 0,
            compiles: 0,
        },
        cache_size: None,
        memory: MemoryBase {
            bytes: Bytes::new(),
        },
        rng_slot: Default::default(),
        sql: SqlState {
            rng: 0,
            changes: 0,
            total_changes: 0,
            last_insert_rowid: 0,
            now_ns: 0,
            now_set: false,
            zone_offset_s: 0,
            schema: false,
        },
        live_sql: None,
        attempt: DmlAttempt {
            changes: 0,
            total_changes: 0,
            aborted_total: 0,
            last_insert_rowid: 0,
        },
        clock_wall_ns: None,
        zone_offset_s: None,
        real_clock: false,
        fast_paths: true,
        real_now_ns: None,
        tx_eager: false,
        trusted_schema: true,
        err_primary: 0,
        err_ext: 0,
        busy_timeout_ms: 0,
        wal_token: None,
        tx_snap: None,
        idle_append: None,
        tx_write_lock: false,
        read_lock_held: false,
        main_lock: MainLock::None,
        rollback_dynamic: false,
        lock_exclusive_mode: false,
        shm_needs_sole_owner: None,
        memo: SeekMemo {
            key: OriginKey {
                snap: Epoch { raw: 0 },
                main: Epoch { raw: 0 },
                main_bytes: 0,
                extent: 0,
                visible: 0,
                base: 0,
                log: Epoch { raw: 0 },
                frames: 0,
                pages: 0,
                shared: false,
            },
            gen_: 0,
            edit_gen: 0,
            edit_snap: Epoch { raw: 0 },
            pages: Vec::new(),
            leaf: LeafMemo {
                gen_: 0,
                root: 0,
                page: 0,
                slot: 0,
                incarnation: Epoch { raw: 0 },
                low: 0,
                high: -1,
            },
        },
    })
}

pub fn read_head(p: &mut Pager, file: FileRef, offset: u64) -> Result<Head, Error> {
    read_slot(file, offset, DB_HEADER_LEN, &mut p.io.read)?;
    decode_head(&p.io.read, p.snap.main_bytes)
}

pub fn install_log(p: &mut Pager, bytes: u64, pin: Option<LivePin>) -> Result<(), Error> {
    let g = p.pool.geometry;
    let log = scan_wal(p, bytes, pin)?;
    let n = log.committed.pages;
    // A rollback main never adopts a log as its base: with no commit a
    // reader keeps main and a writer refuses the leftover (P10); a commit
    // beside it is a contradiction.
    let rollback = !matches!(journal_mode(p.snap.head.header), MainMode::Wal);
    if log.committed.frames == 0 {
        if pin.is_some() {
            return Err(Error::Busy);
        }
        if !rollback {
            p.snap.base = Base::Wal(log);
        }
        return Ok(());
    }
    if n == 0 || n == 0xffff_ffff || log.generation.is_none() {
        return Err(Error::Corrupt);
    }
    if rollback {
        return Err(Error::Truncated);
    }
    p.snap.base = Base::Wal(log);
    p.snap.head.extent = Extent::Stored(n);
    let first = PageId { raw: 1 };
    if let Some(f) = committed_frame(p, first)? {
        let Some(wal) = p.files.wal else {
            return Err(Error::Io);
        };
        let head = read_head(p, wal, frame_offset(g, f)? + WAL_FRAME_HEADER_LEN)?;
        if head.header.page_size != g.size || usable_size(head.header) != g.usable {
            return Err(Error::Corrupt);
        }
        p.snap.head = head;
        p.snap.head.extent = Extent::Stored(n);
    }
    let h = p.snap.head.header;
    if !matches!(journal_mode(h), MainMode::Wal) || (h.page_count != 0 && h.page_count != n as u64)
    {
        return Err(Error::Truncated);
    }
    check_extent(p)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnlinkPolicy {
    Required,
    BestEffort,
}

pub fn unlink_denied(err: &IoError) -> bool {
    match err.kind {
        IoKind::Denied | IoKind::NotPermitted => true,
        IoKind::Other(code) => code == libc::EROFS,
        _ => false,
    }
}

/// Verify `main` and a pinned sidecar still resolve to their open descriptors,
/// then unlink the sidecar name. Returns true when removed; the caller closes
/// the slot immediately and drains the parent directory.
pub fn remove_stale_sidecar(
    main_path: &str,
    main: FileRef,
    name: &str,
    slot: Option<FileRef>,
    policy: UnlinkPolicy,
) -> Result<bool, Error> {
    let Some(file) = slot else {
        return Ok(false);
    };
    check_name(main_path, main, LinkPolicy::AllowAliases)?;
    check_name(name, file, LinkPolicy::Single)?;
    match fs::remove(name) {
        Ok(_) => Ok(true),
        Err(err) => {
            if matches!(err.kind, IoKind::NotFound) {
                return Err(Error::Busy);
            }
            if matches!(policy, UnlinkPolicy::BestEffort) && unlink_denied(&err) {
                return Ok(false);
            }
            Err(io_to_err(&err))
        }
    }
}

/// Discard stale non-empty sidecars beside a zero-length main file, keeping
/// zero-byte sidecars as SQLite 3.55.0 does on open and read. `main` is drained
/// before any unlink so an unsynced truncate from an interrupted genesis
/// rollback cannot revert across power loss. Readers and writers remove a
/// non-empty `-wal`; only writers remove a non-empty `-journal`, keeping it
/// pinned when the directory refuses unlink.
///
/// Lock contract (stricter than SQLite 3.55.0, which removes both sidecars
/// under a peer's `SHARED` lock and defers `-journal` only on `RESERVED`): on
/// non-Windows a `.Shared` main lock is upgraded to `.Exclusive` before
/// unlinking so active `.Watch` peers keep valid pinned names; a shared peer
/// causes `-wal` to fail `Error.Busy` and `-journal` to stay deferred, and a
/// read-only `main` handle fails `Error.Io` (including on Windows, where
/// syncing a read-only handle cannot drain `main`). An unlocked `.None` main
/// fails `Error.Busy`. Windows cannot upgrade a shared range in place, so
/// readers with a writable handle unlink `-wal` under `.Shared` while writers
/// already open exclusively.
pub fn discard_stale_sidecars(p: &mut Pager, wal_bytes: u64) -> Result<(), Error> {
    let drop_wal = wal_bytes != 0;
    let drop_journal = writer_access(p.lease.access) && slot_len(p.files.journal)? != 0;
    if !drop_wal && !drop_journal {
        return Ok(());
    }
    let Some(main) = p.files.main else {
        return Err(Error::Busy);
    };
    let mut upgraded = false;
    match p.main_lock {
        MainLock::None => return Err(Error::Busy),
        MainLock::Exclusive => {}
        MainLock::Shared => {
            if !matches!(target_os(), Os::Windows) {
                match guard_try_upgrade_main_exclusive(main.raw)? {
                    MainUpgrade::Upgraded => {
                        p.main_lock = MainLock::Exclusive;
                        upgraded = true;
                    }
                    MainUpgrade::Busy => {
                        if drop_wal {
                            return Err(Error::Busy);
                        }
                        return Ok(());
                    }
                    MainUpgrade::Lost => {
                        p.phase = Phase::Poisoned;
                        p.lock_exclusive_mode = false;
                        p.main_lock = MainLock::None;
                        p.read_lock_held = false;
                        let _ = guard_unlock_main(main.raw);
                        return Err(Error::Io);
                    }
                }
            }
        }
    }
    let outcome: Result<(), Error> = 'try_2: {
        if !p.files.main_rw {
            break 'try_2 Err(Error::Io);
        }
        if (match slot_len(p.files.main) {
            Ok(v) => v,
            Err(e) => break 'try_2 Err(e),
        }) != 0
        {
            break 'try_2 Err(Error::Busy);
        }
        match uj_sync_ref(main) {
            Ok(v) => v,
            Err(e) => break 'try_2 Err(e),
        };
        let mut removed = false;
        if drop_wal
            && (match remove_stale_sidecar(
                &p.files.path,
                main,
                &p.files.wal_name,
                p.files.wal,
                UnlinkPolicy::Required,
            ) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            })
        {
            close_slot(&mut p.files.wal);
            removed = true;
        }
        if drop_journal
            && (match remove_stale_sidecar(
                &p.files.path,
                main,
                &p.files.journal_name,
                p.files.journal,
                UnlinkPolicy::BestEffort,
            ) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            })
        {
            close_slot(&mut p.files.journal);
            removed = true;
        }
        if removed {
            match sync_parent(&p.files.path) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
        }
        Ok(())
    };
    if upgraded {
        if !guard_restore_or_poison(p, main) {
            p.main_lock = MainLock::None;
            p.read_lock_held = false;
            if let Err(err) = outcome {
                return Err(err);
            }
            return Err(Error::Io);
        }
        p.main_lock = MainLock::Shared;
    }
    if let Err(err) = outcome {
        return Err(err);
    };
    Ok(())
}

/// The main lock and any WAL mark precede both length samples. A virtual
/// root is selected only by absence or a genuine zero-length main.
pub fn open_base(p: &mut Pager) -> Result<(), Error> {
    p.snap.main_bytes = slot_len(p.files.main)?;
    let bytes = p.snap.main_bytes;
    let mut wal_bytes = slot_len(p.files.wal)?;
    let mut pin: Option<LivePin> = None;
    let mut header_only = false;
    if let Guard::Live(live) = p.lease.guard {
        if bytes == 0 {
            return Err(Error::Busy);
        }
        if live.published.end == 0 {
            // A WAL header (even followed by an uncommitted tail) still carries
            // the generation sequence and salts the next commit must continue
            // from.
            if wal_bytes >= WAL_HEADER_LEN {
                header_only = true;
            }
            wal_bytes = 0;
        } else {
            if wal_bytes < WAL_HEADER_LEN {
                return Err(Error::Busy);
            }
            pin = Some(live);
        }
    }
    if bytes == 0 {
        discard_stale_sidecars(p, wal_bytes)?;
        return Ok(());
    }
    if let Some(r) = scan_hot(p)? {
        if wal_bytes != 0 || pin.is_some() {
            return Err(Error::Busy);
        }
        if r.original == 0 {
            return Ok(());
        }
        p.snap.base = Base::Recovered(r);
        let at = undo_offset(p, PageId { raw: 1 })?;
        let f = if at.is_some() {
            p.files.journal
        } else {
            p.files.main
        };
        let Some(src) = f else {
            return Err(Error::Truncated);
        };
        let old = read_head(p, src, at.unwrap_or(0))?;
        if old.header.page_size != r.size {
            return Err(Error::Corrupt);
        }
        p.snap.head = old;
        p.snap.head.extent = Extent::Stored(r.original);
        p.pool = pool_for(
            geometry(r.size, old.header.reserved)?,
            p.cache_size,
            p.lease.access,
        )?;
        return Ok(());
    }
    let Some(main) = p.files.main else {
        return Err(Error::Io);
    };
    let head = read_head(p, main, 0)?;
    let h = head.header;
    let g = geometry(h.page_size, h.reserved)?;
    p.pool = pool_for(g, p.cache_size, p.lease.access)?;
    p.snap.base = if matches!(journal_mode(h), MainMode::Wal) {
        Base::Wal(empty_log())
    } else {
        Base::Main
    };
    p.snap.head = head;
    if matches!(p.lease.guard, Guard::Watch) {
        settle_guard(p, h, wal_bytes)?;
    }
    if let Guard::Live(live) = p.lease.guard {
        let pubhead = live.published;
        if !matches!(journal_mode(h), MainMode::Wal)
            || (pubhead.size != 0 && pubhead.size != g.size)
            || (pubhead.end == 0 && pubhead.pages != 0 && pubhead.pages as u64 != bytes / g.size)
        {
            return Err(Error::Busy);
        }
    }
    if header_only {
        install_log(p, WAL_HEADER_LEN, None)?;
    }
    if wal_bytes >= WAL_HEADER_LEN
        && let Err(e) = install_log(p, wal_bytes, pin)
    {
        if pin.is_some()
            && !p.files.recovered
            && !matches!(
                e,
                Error::Io | Error::Full | Error::Unsupported | Error::ResourceLimit
            )
        {
            return Err(Error::Busy);
        }
        return Err(e);
    }
    if wal_pages(p) == 0 && (bytes % g.size != 0 || extent_pages(head) > bytes / g.size) {
        return Err(Error::Truncated);
    };
    Ok(())
}

pub fn finish_open(p: &mut Pager) -> Result<(), Error> {
    check_lease_names(p)?;
    attach_index(p)?;
    open_base(p)?;
    check_lease_names(p)?;
    if matches!(p.lease.access, Access::SharedWriter) && !matches!(p.lease.guard, Guard::Live(_)) {
        return Err(Error::Busy);
    }
    p.io.read.clear();
    p.io.proof_run = None;
    set_phase(p, Phase::Snapshot)?;
    match p.lease.guard {
        Guard::Live(pin) => {
            p.wal_token = Some(pin.published);
            p.read_lock_held = true;
            Ok(())
        }
        _ => {
            p.wal_token = None;
            p.read_lock_held = false;
            Ok(())
        }
    }
}

pub fn clamp_busy_timeout(ms: i64) -> i64 {
    if ms < 0 {
        return 0;
    }
    if ms > 2_147_483_647 {
        return 2_147_483_647;
    }
    ms
}
