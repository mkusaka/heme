//! `apps/bfzf/parallel_tests.blood`.
#[allow(unused_imports)]
use crate::tests_bfzf::*;
#[allow(unused_imports)]
use crate::tests_cli_path_fidelity::*;
use crate::*;

pub(crate) const PAD32_NL: &str = "................................\n";

pub(crate) const PAD64: &str = "................................................................";

pub(crate) fn filter_text(
    text: &[u8],
    o: &Options,
    out: &mut Bytes,
    stream: bool,
) -> Result<bool, IoError> {
    let mut stage: Vec<u8> = Vec::new();
    Ok(filter_chunk(text, o, o.limit, out, &mut stage, stream)? > 0)
}

pub(crate) fn run_raw_words(raw: &[Bytes]) -> Result<u8, rt::OneOf3<IoError, OutFault, RawFault>> {
    Ok(run_options(
        &parse_raw_args_from(raw).map_err(rt::OneOf3::C)?,
        StdioMode::Buffered,
    )
    .map_err(|e| match e {
        rt::OneOf2::A(e) => rt::OneOf3::A(e),
        rt::OneOf2::B(e) => rt::OneOf3::B(e),
    })?)
}

pub(crate) fn exec_stream_words(args: &[Str]) -> u8 {
    let raw = raw_words(args);
    exec_raw_words_with(&raw, StdioMode::NativeStream)
}

pub(crate) fn parallel_hits(
    text: &[u8],
    plan: &QueryPlan,
    mode: heme_fuzzy::CaseMode,
    sep: u8,
    cap: u64,
    jobs: u64,
) -> Vec<heme_fuzzy::ScanHit> {
    let width = if jobs <= 1 {
        1u64
    } else {
        jobs.min(rt::tasks::width())
    };
    let parts = split_records(text, sep, width);
    if parts.len() <= 1 {
        return collect_hits(
            text,
            plan,
            mode,
            sep,
            Records {
                pos: 0,
                stop: text.len() as u64,
            },
            cap,
        );
    }
    let runs = parallel_collect_runs(text, &parts, plan, "", mode, sep, false, false, cap);
    let mut size: u64 = 0;
    for run in runs.iter() {
        size += run.len() as u64;
    }
    merge_runs(&runs, size, cap)
}

pub(crate) fn push_pad(out: &mut Bytes, blocks: u64) {
    for _ in 0u64..blocks {
        rt::push_bytes(out, PAD64.as_bytes());
    }
}

pub(crate) fn run_streamed(
    text: &[u8],
    args: &[Str],
) -> Result<(bool, Vec<u8>), rt::OneOf2<IoError, RawFault>> {
    let o = parse_words(args).map_err(rt::OneOf2::B)?;
    let mut out = Bytes::new();
    let mut stage: Vec<u8> = Vec::new();
    {
        let _layer_3 = rt::sys::stdio::Capture::provide();

        let ok =
            filter_chunk(text, &o, o.limit, &mut out, &mut stage, true).map_err(rt::OneOf2::A)? > 0;
        Ok((ok, rt::sys::stdio::Capture::stdout_bytes()))
    }
}

pub(crate) fn assert_par_eq(
    text: &[u8],
    base_args: &[Str],
) -> Result<(), rt::OneOf2<IoError, RawFault>> {
    let mut a1: Vec<Str> = vec![Str::lit("-j"), Str::lit("1")];
    let mut ap: Vec<Str> = vec![Str::lit("-j"), rt::text(&[&MAX_JOBS])];
    for a in base_args.iter() {
        a1.push(rt::owned(&a));
    }
    for a in base_args.iter() {
        ap.push(rt::owned(&a));
    }
    let (ok1, out1) = run_streamed(text, &a1)?;
    let (okp, outp) = run_streamed(text, &ap)?;
    assert!(okp == ok1);
    assert!(&outp == &out1);
    Ok(())
}

pub(crate) fn fake_stat(kind: FileKind, dev: u64, inode: u64, inode_hi: u64) -> Stat {
    Stat {
        kind,
        len: 0,
        modified: Timestamp { ns: 0 },
        inode,
        inode_hi,
        dev,
        mode: 0,
        changed: Timestamp { ns: 0 },
        nlink: 0,
    }
}

/// Runs `--no-sort -f hit rec.txt` appending to `rec.txt` (`.None` calls public `exec_raw_words`).
pub(crate) fn assert_append_once(want: &[u8], mode: Option<StdioMode>) -> Result<(), IoError> {
    let n = want.len() as u64;
    let args = raw_words(&[
        Str::lit("--no-sort"),
        Str::lit("-f"),
        Str::lit("hit"),
        Str::lit("rec.txt"),
    ]);
    {
        let _layer_6 = AppendFileStdio::provide(Str::lit("rec.txt"), n * 3);

        let rc = match mode {
            None => exec_str_words(&[
                Str::lit("--no-sort"),
                Str::lit("-f"),
                Str::lit("hit"),
                Str::lit("rec.txt"),
            ]),
            Some(m) => exec_raw_words_with(&args, m),
        };
        assert_eq!(rc, 0);
    }
    let mut got = Bytes::new();
    rt::sys::fs::read_into("rec.txt", &mut got)?;
    assert_eq!(got.len() as u64, n * 2);
    assert!(&(&got)[..n as usize] == want);
    assert!(&(&got)[n as usize..(n * 2) as usize] == want);
    Ok(())
}

/// Overrides `stat_fd` for `target_fd` (or any fd when `target_fd < 0`); `.None` fails `Invalid`.
pub struct FakeFdStatFs {
    target_fd: i32,
    reply: Option<Stat>,
}
impl FakeFdStatFs {
    pub fn provide(target_fd: i32, reply: Option<Stat>) -> rt::service::Provided {
        let layer = std::sync::Arc::new(Self { target_fd, reply });
        rt::sys::FS.provide(layer)
    }
}
impl rt::sys::Fs for FakeFdStatFs {
    fn read(&self, path: &str) -> Result<Vec<u8>, IoError> {
        rt::sys::fs::read(path)
    }
    /// Appends the whole file at `path` to `into`, so a caller reading many files reuses one
    /// buffer. A failure leaves the bytes and length of `into` as they were; its capacity may
    /// have grown.
    fn read_into(&self, path: &str, into: &mut Bytes) -> Result<(), IoError> {
        rt::sys::fs::read_into(path, into)
    }
    fn read_text(&self, path: &str) -> Result<Str, rt::OneOf2<IoError, Malformed>> {
        rt::sys::fs::read_text(path)
    }
    /// Replaces `path` with `bytes`. Under [[std.sys.SystemFs]], delegates to
    /// [[std.os.save_atomic]]: writes a sibling temporary file, flushes file data to stable
    /// storage (`fsync` or its platform equivalent), atomically renames it over `path`, and syncs
    /// the parent directory. On POSIX, replacing an existing regular file preserves its `0777`
    /// mode bits; creating a new file uses mode `0600` masked by `umask`.
    ///
    /// [[std.sys.Fs.write_atomic]] also uses a sibling temporary file and atomic rename, but omits
    /// `fsync`, so use it for fast atomic replacement when power-loss durability is not required.
    /// [[std.sys.Fs.open]] (or [[std.sys.Fs.open_mode_os]]) with [[std.sys.Fs.write_all]] streams
    /// directly without temporary files or `fsync`. Use [[std.sys.Fs.write_durable]] for explicit
    /// [[std.os.SyncMode]] control.
    fn write(&self, path: &str, bytes: &Vec<u8>) -> Result<(), IoError> {
        rt::sys::fs::write(path, bytes)
    }
    /// What `dir` holds, without `.`, `..` or names that aren't UTF-8. [[std.sys.SystemFs]] sorts it
    /// by name.
    fn list(&self, dir: &str) -> Result<Vec<DirEntry>, IoError> {
        rt::sys::fs::list(dir)
    }
    /// Lists `dir` as [[std.sys.Fs.list]] does, plus the raw bytes of any entry name that is not
    /// valid UTF-8 (`invalid`). UTF-8-only virtual layers inherit empty `invalid` via `list`.
    fn list_lossless(&self, dir: &str) -> Result<DirListing, IoError> {
        rt::sys::fs::list_lossless(dir)
    }
    /// Metadata for `path` itself, the entry a symbolic link is rather than its target (`lstat`):
    /// a link answers `kind = FileKind.Symlink`, so a caller tells the two apart. [[std.sys.Fs.lstat]]
    /// spells the same guarantee for code where the `lstat` answer is the point.
    fn stat(&self, path: &str) -> Result<Stat, IoError> {
        rt::sys::fs::stat(path)
    }
    fn stat_fd(&self, fd: Fd) -> Result<Stat, IoError> {
        if self.target_fd < 0 || fd.raw == self.target_fd {
            let Some(st) = self.reply else {
                return Err(rt::sys::io(IoKind::Invalid, ""));
            };
            return Ok(st);
        }
        rt::sys::fs::stat_fd(fd)
    }
    /// Initial byte reservation hint (at most `READ_BACKED_PREALLOC_CAP`) for
    /// [[std.sys.Fs.read_regular_bounded_fd]] on regular files larger than `READ_PREALLOC_CAP`.
    /// Defaults to `READ_PREALLOC_CAP` (and `priv` keeps it out of the public surface and implicit
    /// `..` forwarding); [[std.sys.SystemFs]] answers the block-backed `fstat` hint.
    fn read_prealloc_fd(&self, _fd: Fd) -> u64 {
        rt::sys::fs::read_prealloc_fd(_fd)
    }
    fn remove(&self, path: &str) -> Result<(), IoError> {
        rt::sys::fs::remove(path)
    }
    fn rename(&self, from: &str, to: &str) -> Result<(), IoError> {
        rt::sys::fs::rename(from, to)
    }
    /// Creates `path` atomically with permission bits `mode` (masked by umask; e.g. `0o700` = `448`
    /// for private scratch directories). In-memory/simulated layers ignore POSIX mode bits.
    fn create_dir_mode(&self, path: &str, mode: u32) -> Result<(), IoError> {
        rt::sys::fs::create_dir_mode(path, mode)
    }
    fn read_link(&self, path: &str) -> Result<Str, IoError> {
        rt::sys::fs::read_link(path)
    }
    /// Resolves `path` against the working directory, expanding symbolic links and folding `.`
    /// and `..`. Missing trailing components stay folded after their resolved prefix; an empty
    /// path or a missing component before `..` fails `NotFound`, a non-directory parent
    /// (including before `..`) fails `NotDir`, and a symlink cycle fails `ELOOP`. If the path
    /// or a link in its final component ends in a separator or a `.` component, resolving
    /// an existing non-directory fails `NotDir`.
    fn resolve(&self, path: &str) -> Result<Str, IoError> {
        rt::sys::fs::resolve(path)
    }
    /// Whether anything stands at `path` (`lstat`, so a dangling symlink counts). A missing
    /// entry, or a parent that is no directory, answers `false`; any other failure fails.
    fn exists(&self, path: &str) -> Result<bool, IoError> {
        rt::sys::fs::exists(path)
    }
    /// Makes the directory `path` and every missing one above it, like `mkdir -p`. A directory
    /// or symlink already standing at a step is fine; anything else in the way fails `Exists`.
    fn make_dir_all(&self, path: &str) -> Result<(), IoError> {
        rt::sys::fs::make_dir_all(path)
    }
    /// Removes the file, link or whole directory tree at `path`, like `rm -r`, unlinking a
    /// symlink and never following it. A `path` that is already gone is done, not a failure.
    /// When removing an entry inside a directory fails, `IoError.path` names that entry.
    fn remove_tree(&self, path: &str) -> Result<(), IoError> {
        rt::sys::fs::remove_tree(path)
    }
    /// Opens `path` as `how` asks (permission bits `0644` when it creates the file). The
    /// descriptor is close-on-exec, and `close` is the only way to give it back.
    fn open(&self, path: &str, how: OpenHow) -> Result<Fd, IoError> {
        rt::sys::fs::open(path, how)
    }
    /// Reads once from `fd` onto the end of `into` (`std.bytes.Bytes.read_from_fd`): how many
    /// bytes landed, `0` at end of file.
    fn read_some(&self, fd: Fd, into: &mut Bytes) -> Result<u64, IoError> {
        rt::sys::fs::read_some(fd, into)
    }
    /// Writes all of `bytes` to `fd`.
    fn write_all(&self, fd: Fd, bytes: &[u8]) -> Result<(), IoError> {
        rt::sys::fs::write_all(fd, bytes)
    }
    /// Flushes `fd`'s written bytes as `how` asks (`std.os.sync_as`).
    fn sync(&self, fd: Fd, how: SyncMode) -> Result<(), IoError> {
        rt::sys::fs::sync(fd, how)
    }
    /// Takes the advisory lock `how` names on `fd`, or releases it (`Unlock`). A whole-file lock
    /// request replaces the previous whole-file mode for the same open file description; repeating
    /// a held mode does not stack another lock. Conversion between shared and exclusive need not be
    /// atomic: on Linux and Windows the previous lock may be released before the new mode is
    /// acquired, and if acquiring the new mode then fails, the previous lock is not restored. All
    /// byte-range modes (`Range*`, including `RangeTestExclusive` and `RangeUnlock`) require
    /// `len > 0` and `start + len <= std.sys.MAX_FILE_LEN`; `len == 0` or a range past
    /// `std.sys.MAX_FILE_LEN` fails with `IoKind.Invalid` (`EINVAL`). On Windows, byte-range modes
    /// overlapping the reserved sentinel byte `0x7FFF_FFFF_0000_0000` also fail with
    /// `IoKind.Invalid` (`EINVAL`). To test a whole-file lock without waiting, open the file again
    /// and lock that descriptor with `.ExclusiveNonBlocking`: `IoKind.WouldBlock` means someone
    /// holds it.
    fn lock(&self, fd: Fd, how: FlockMode) -> Result<(), IoError> {
        rt::sys::fs::lock(fd, how)
    }
    /// The size in bytes of the file open as `fd` (`fstat`).
    fn size(&self, fd: Fd) -> Result<u64, IoError> {
        rt::sys::fs::size(fd)
    }
    /// Appends up to `len` bytes of the file open as `fd`, from file offset `at`, to `into`
    /// (`pread`, so the descriptor's own offset is neither read nor moved): how many landed,
    /// fewer than `len` only at end of file. A failure leaves `into` as it was.
    fn read_at(&self, fd: Fd, at: u64, len: u64, into: &mut Bytes) -> Result<u64, IoError> {
        rt::sys::fs::read_at(fd, at, len, into)
    }
    /// Writes all of `bytes` to the file open as `fd` starting at file offset `at` (`pwrite`, so
    /// the descriptor's own offset is neither read nor moved), returning `bytes.len` once all bytes
    /// have landed. Rejects `at > MAX_FILE_LEN`, `at + bytes.len > MAX_FILE_LEN`, `OpenHow.Append`
    /// (`Invalid` / `EINVAL`), and read-only descriptors (`io_of(EBADF)`).
    fn write_at(&self, fd: Fd, at: u64, bytes: &[u8]) -> Result<u64, IoError> {
        rt::sys::fs::write_at(fd, at, bytes)
    }
    /// Cuts or extends the file open as `fd` to exactly `len` bytes (`ftruncate`); an
    /// extension reads back as zeros.
    fn truncate(&self, fd: Fd, len: u64) -> Result<(), IoError> {
        rt::sys::fs::truncate(fd, len)
    }
    /// Returns `(pid, nonce)` to seed exclusive sibling temp filenames beside `leaf` in
    /// [[std.sys.Fs.write_atomic]]: real `(getpid, temp_nonce)` on host filesystems and
    /// deterministic `(0, 0)` on virtual or simulated filesystems.
    fn temp_seed(&self, leaf: &str) -> (i32, u64) {
        rt::sys::fs::temp_seed(leaf)
    }
    /// Copies the regular file at `from` to `to` under `opts`, answering the bytes copied.
    /// Never follows symlinks at either end, rejects self-copy/hardlinks, and publishes atomically.
    fn copy_file_with(&self, from: &str, to: &str, opts: CopyOptions) -> Result<u64, IoError> {
        rt::sys::fs::copy_file_with(from, to, opts)
    }
    /// Opaque [[std.sys.NativeFileFd]] witness carrying a non-owning borrow of `fd` when it names
    /// a real OS descriptor handled by [[std.sys.SystemFs]] (`Some`), or `None` for virtual,
    /// in-memory or simulated layers whose descriptors are not kernel file descriptors.
    fn native_fd(&self, fd: Fd) -> Option<NativeFileFd> {
        rt::sys::fs::native_fd(fd)
    }
    /// Whether the caller may create, write, rename and remove entries directly beneath
    /// this directory and its pinned subdirectories using native descriptor-relative calls.
    /// A reopened directory must match the still-open `dir` by file identity. Forwarding
    /// [[std.sys.Fs.native_fd]] alone leaves these mutations under layer control.
    fn allow_native_child_mutations(&self, _dir: Fd) -> bool {
        rt::sys::fs::allow_native_child_mutations(_dir)
    }
    /// Sealed token gating the file-watcher helpers (`std.sys.pal_watch_*`), which call the system
    /// directly with paths and descriptor numbers of the caller's choosing. Defaults to `None` (and
    /// `priv` prevents external calls and implicit `..` forwarding), so a layer that narrows
    /// `std.sys.Fs` turns them off; only [[std.sys.SystemFs]] returns `Some`.
    fn native_watch_token(&self) -> Option<NativeWatchToken> {
        rt::sys::fs::native_watch_token()
    }
    fn close(&self, fd: Fd) -> Result<(), IoError> {
        rt::sys::fs::close(fd)
    }
    /// Opens lossless `OsPath` `path` as `how` asks with explicit POSIX permission bits `mode`
    /// when creating a new file (ignored on virtual/in-memory layers).
    fn open_mode_os(&self, path: &OsPath, how: OpenHow, mode: u32) -> Result<Fd, IoError> {
        rt::sys::fs::open_mode_os(path, how, mode)
    }
    /// Appends the whole file at lossless `OsPath` `path` to `into`.
    fn read_into_os(&self, path: &OsPath, into: &mut Bytes) -> Result<(), IoError> {
        rt::sys::fs::read_into_os(path, into)
    }
    /// Durably writes `bytes` to lossless `OsPath` `path` (`save_atomic`).
    fn write_os(&self, path: &OsPath, bytes: &Vec<u8>) -> Result<(), IoError> {
        rt::sys::fs::write_os(path, bytes)
    }
    /// Metadata for lossless `OsPath` `path` itself without following a final symbolic link (`lstat`).
    fn stat_os(&self, path: &OsPath) -> Result<Stat, IoError> {
        rt::sys::fs::stat_os(path)
    }
    /// Metadata for lossless `OsPath` `path` following symbolic links (`stat`).
    fn stat_follow_os(&self, path: &OsPath) -> Result<Stat, IoError> {
        rt::sys::fs::stat_follow_os(path)
    }
    /// Whether anything stands at lossless `OsPath` `path` (`lstat`, so a dangling symlink counts).
    fn exists_os(&self, path: &OsPath) -> Result<bool, IoError> {
        rt::sys::fs::exists_os(path)
    }
    /// Removes the file, symlink, or empty directory at lossless `OsPath` `path`.
    fn remove_os(&self, path: &OsPath) -> Result<(), IoError> {
        rt::sys::fs::remove_os(path)
    }
    /// Atomically renames lossless `OsPath` `from` over `to`.
    fn rename_os(&self, from: &OsPath, to: &OsPath) -> Result<(), IoError> {
        rt::sys::fs::rename_os(from, to)
    }
    /// Hard-links lossless `OsPath` `from` to `to`, failing `Exists` if `to` already exists.
    fn link_os(&self, from: &OsPath, to: &OsPath) -> Result<(), IoError> {
        rt::sys::fs::link_os(from, to)
    }
    /// Creates a symbolic link at `link` pointing to `target` (`symlinkat(2)` on POSIX). Fails
    /// `ENOSYS` on Windows, WASM, and virtual layers unless overridden (implemented by
    /// [[std.sys.MemFs]] and [[std.sys.SimFs]]).
    fn symlink(&self, _target: &str, link: &str) -> Result<(), IoError> {
        rt::sys::fs::symlink(_target, link)
    }
    /// Creates directory at lossless `OsPath` `path` with permission bits `mode`.
    fn create_dir_mode_os(&self, path: &OsPath, mode: u32) -> Result<(), IoError> {
        rt::sys::fs::create_dir_mode_os(path, mode)
    }
    /// Flushes directory metadata at lossless `OsPath` `dir` (`""` means working directory `"."`).
    fn sync_dir_os(&self, dir: &OsPath) -> Result<(), IoError> {
        rt::sys::fs::sync_dir_os(dir)
    }
    /// Maps regular file at lossless `OsPath` `path` read-only as a linear `std.ReadMap`.
    fn mmap_ro_os(&self, path: &OsPath) -> Result<ReadMap, IoError> {
        rt::sys::fs::mmap_ro_os(path)
    }
    /// Maps the regular file already open as `fd` read-only over that descriptor, without
    /// re-resolving any path (no TOCTOU): `SystemFs` maps it directly with one `fstat`, while
    /// `MemFs`/`SimFs` answer an owned point-in-time snapshot of the open descriptor's bytes.
    fn mmap_ro_fd(&self, fd: Fd) -> Result<ReadMap, IoError> {
        rt::sys::fs::mmap_ro_fd(fd)
    }
    /// Maps the shared-memory regular file already open as `fd` read-only as an aliasing-safe
    /// `std.SharedReadMap`: another process may write the pages concurrently, so reads go only
    /// through bounds-checked atomic loads (`load_u32_le`, `load_u64_le`, `copy_out`).
    fn mmap_shm_ro_fd(&self, fd: Fd) -> Result<SharedReadMap, IoError> {
        rt::sys::fs::mmap_shm_ro_fd(fd)
    }
    /// Reads once from `fd` onto the end of `into`, appending at most `max_bytes` bytes even when
    /// `into` holds more spare capacity. When `max_bytes == 0`, returns `0` immediately without
    /// reserving capacity or issuing a read (pass `max_bytes > 0` to distinguish a zero cap from
    /// EOF). On [[std.sys.SystemFs]], the single read requests
    /// `min(max_bytes, max(spare, std.sys.READ_SPARE), std.os.IO_MAX)` bytes (never reserving an
    /// unbounded `max_bytes` upfront and never consuming more than `max_bytes` from a non-seekable
    /// stream), reusing existing spare capacity without allocating when it already covers the
    /// request, retrying `EINTR`, and leaving `into`'s length and existing bytes unchanged on EOF
    /// or error (capacity may have grown). [[std.sys.SimFs]] and [[std.sys.MemFs]] read at most
    /// `min(max_bytes, std.sys.READ_SPARE)` bytes and advance the descriptor cursor by the exact
    /// count returned. Layers that do not override this op fail `std.os.ENOTSUP` (even when
    /// `max_bytes == 0`) rather than calling [[std.sys.Fs.read_some]] and truncating, which would
    /// discard unread bytes from a non-seekable stream.
    fn read_some_max(&self, _fd: Fd, _into: &mut Bytes, _max_bytes: u64) -> Result<u64, IoError> {
        rt::sys::fs::read_some_max(_fd, _into, _max_bytes)
    }
    /// Atomically exchanges the directory entries at `from` and `to` without following a trailing
    /// symbolic link on either path (`renameat2(RENAME_EXCHANGE)` on Linux,
    /// `renameatx_np(RENAME_SWAP)` on macOS). Both paths must already exist on the same filesystem
    /// and may differ in kind (for example a regular file and a directory, or a file and a
    /// symbolic link). Exchanging an existing path with itself is a no-op; a missing path leaves
    /// the other untouched and fails `NotFound`. Never simulates exchange with a non-atomic
    /// multi-step rename: [[std.sys.SystemFs]] fails `std.os.ENOTSUP` on Windows, `std.os.ENOSYS`
    /// on WASM, and propagates unsupported-filesystem errors unchanged. Layers that do not
    /// override this op fail `std.os.ENOTSUP`.
    fn exchange(&self, _from: &str, _to: &str) -> Result<(), IoError> {
        rt::sys::fs::exchange(_from, _to)
    }
    /// Sets access and modification timestamps on `path`, following a trailing symbolic link
    /// (`utimensat(AT_FDCWD, path, times, 0)` on POSIX; `SetFileInformationByHandle(FileBasicInfo)`
    /// on Windows). Because [[std.sys.Stat]] exposes only `modified`, [[std.sys.MemFs]] and
    /// [[std.sys.SimFs]] accept `atime` and store only `mtime`. Both virtual layers use a
    /// deterministic counter updated only by `set_times*`, not wall-clock writes or truncates.
    /// Fails `ENOSYS` on WASM and on layers that do not override this op.
    fn set_times(&self, path: &str, _atime: FileTime, _mtime: FileTime) -> Result<(), IoError> {
        rt::sys::fs::set_times(path, _atime, _mtime)
    }
    /// Sets access and modification timestamps on `path` without following a trailing symbolic link
    /// (`utimensat(AT_FDCWD, path, times, AT_SYMLINK_NOFOLLOW)` on POSIX; `FILE_FLAG_OPEN_REPARSE_POINT`
    /// on Windows), so dangling symbolic links succeed. Fails `ENOSYS` on WASM and on layers that
    /// do not override this op.
    fn set_times_nofollow(
        &self,
        path: &str,
        _atime: FileTime,
        _mtime: FileTime,
    ) -> Result<(), IoError> {
        rt::sys::fs::set_times_nofollow(path, _atime, _mtime)
    }
    /// Sets access and modification timestamps on open descriptor `fd` (`futimens(2)` on POSIX;
    /// `SetFileInformationByHandle(FileBasicInfo)` with a `ReOpenFile` fallback on Windows). Works
    /// on read-only and directory descriptors on POSIX, Windows, [[std.sys.MemFs]], and
    /// [[std.sys.SimFs]]. Fails `ENOSYS` on WASM and on layers that do not override this op.
    fn set_times_fd(&self, _fd: Fd, _atime: FileTime, _mtime: FileTime) -> Result<(), IoError> {
        rt::sys::fs::set_times_fd(_fd, _atime, _mtime)
    }
}

pub struct AppendFileStdio {
    path: Str,
    max_len: u64,
}
impl AppendFileStdio {
    pub fn provide(path: Str, max_len: u64) -> rt::service::Provided {
        let layer = std::sync::Arc::new(Self { path, max_len });
        rt::sys::STDIO.provide(layer)
    }
}
impl rt::sys::Stdio for AppendFileStdio {
    /// Reads once from standard input onto the end of `into`: how many bytes landed, `0` at end
    /// of input. A failure names `"<stdin>"`.
    fn read_in(&self, into: &mut Bytes) -> Result<u64, IoError> {
        rt::sys::stdio::read_in(into)
    }
    fn write_out(&self, bytes: &[u8]) -> Result<(), IoError> {
        if rt::sys::fs::stat(&self.path)?.len + bytes.len() as u64 > self.max_len {
            return Err(rt::sys::io(IoKind::Invalid, &self.path));
        }
        let fd = rt::sys::fs::open(&self.path, OpenHow::Append)?;
        let _fd_guard = Scoped::new(fd, rt::sys::fs::close_quiet);
        rt::sys::fs::write_all(fd, bytes)
    }
    /// Receives a zero cursor and records the accepted prefix even on failure. The default
    /// can only record a successful whole write.
    fn write_out_progress(&self, bytes: &[u8], written: &mut u64) -> Result<(), IoError> {
        rt::sys::stdio::write_out_progress(bytes, written)
    }
    /// Writes all of `bytes` to standard error. A failure names `"<stderr>"`.
    fn write_err_bytes(&self, bytes: &[u8]) -> Result<(), IoError> {
        rt::sys::stdio::write_err_bytes(bytes)
    }
    /// Writes `s` and a newline to standard error in one write; a failed write is dropped.
    ///
    /// On [[std.sys.SystemStdio]], this suppresses `SIGPIPE` through the same guarded stderr path
    /// as [[std.sys.Stdio.write_err_bytes_no_sigpipe]], dropping any guard `fcntl` or write error,
    /// and carries the same Linux signal-mask and macOS `dup2` / shared open file description
    /// (`2>&1`) assumptions documented there. Custom `Stdio` layers define their own behavior.
    fn eprintln(&self, s: &str) {
        rt::sys::stdio::eprintln(s)
    }
    /// Whether descriptor `fd` (`0` stdin, `1` stdout, `2` stderr) refers to a terminal (`isatty(3)`).
    fn is_tty(&self, fd: i32) -> bool {
        rt::sys::stdio::is_tty(fd)
    }
    /// Reads once from standard input onto the end of `into`, appending at most `max_bytes` bytes
    /// even when `into` holds more spare capacity. When `max_bytes == 0`, returns `0` immediately
    /// without reserving capacity or issuing a read (pass `max_bytes > 0` to distinguish a zero cap
    /// from end of input). On [[std.sys.SystemStdio]] for POSIX/WASM, the single read requests
    /// `min(max_bytes, max(spare, std.sys.READ_SPARE), std.os.IO_MAX)` bytes (never reserving an
    /// unbounded `max_bytes` upfront and never consuming more than `max_bytes` from a non-seekable
    /// stream), reuses existing spare capacity without allocating when it already covers the
    /// request, retries `EINTR`, and leaves `into`'s length and existing bytes unchanged on EOF or
    /// error (capacity may have grown). On Windows, redirected handles request at most
    /// `min(max_bytes, std.sys.READ_SPARE)` bytes (delivering partial bytes on `ERROR_MORE_DATA`
    /// and avoiding zero-filling large spare tails); interactive consoles decode UTF-16 via
    /// `ReadConsoleW` under a dedicated console lock, fetching at most `(max_bytes - 1) / 3` code
    /// units (plus 1 trailing low surrogate when needed) for `max_bytes >= 4` and reading at the
    /// granularity of one Unicode scalar for `1 <= max_bytes <= 3` while buffering the remaining
    /// `0..=3` UTF-8 bytes in a per-process spill slot keyed by the console handle so subsequent
    /// `read_in` or `read_in_max` calls never lose bytes or exceed `max_bytes`. A failure names
    /// `"<stdin>"`. Layers that do not override this op fail `std.os.ENOTSUP` naming `"<stdin>"`
    /// (even when `max_bytes == 0`) rather than calling [[std.sys.Stdio.read_in]] and truncating,
    /// which would discard unread bytes from a non-seekable stream.
    fn read_in_max(&self, _into: &mut Bytes, _max_bytes: u64) -> Result<u64, IoError> {
        rt::sys::stdio::read_in_max(_into, _max_bytes)
    }
    /// Writes all of `bytes` to standard output without letting a closed stdout pipe kill the
    /// process via `SIGPIPE` when `SIGPIPE` is at `SIG_DFL` (Blood's startup default).
    ///
    /// On [[std.sys.SystemStdio]], empty `bytes` returns immediately without calling into the OS,
    /// and any failure names `"<stdout>"`. Linux blocks `SIGPIPE` on only the calling thread via
    /// `pthread_sigmask` around the write to descriptor `1`, drains a resulting broken-pipe signal
    /// via zero-timeout `sigtimedwait` (preserving a `SIGPIPE` that was already blocked and
    /// pending on entry), and unblocks `SIGPIPE` only if it started unblocked and draining
    /// succeeded; macOS acquires a process-wide refcounted `F_SETNOSIGPIPE` guard on stdout's
    /// open file description (fd `1`) under `SIG_TBL_STDIO_NOSIGPIPE_LOCK`
    /// (`RtRoot[ROOT_SIGNALS_TABLE]`),
    /// releasing the lock before writing and restoring `0` when the last concurrent caller exits
    /// if the `0 -> 1` caller observed it clear, propagating any `fcntl` error before writing;
    /// Windows and WebAssembly have no `SIGPIPE` and write directly. Because macOS tracks fd `1`
    /// and fd `2` in separate refcount slots, this assumes fd `1` is not concurrently swapped via
    /// `dup2` and does not share an open file description with fd `2` (such as `2>&1`), where the
    /// first owning slot to exit can restore `0` while a concurrent write on the other descriptor
    /// is still in flight.
    ///
    /// Layers inheriting the default body (neither overriding this op nor forwarding it with `..`)
    /// delegate directly to [[std.sys.Stdio.write_out]]: the default body performs no descriptor
    /// `1` or signal-mask operations of its own and propagates any `IoError` from `write_out`
    /// unchanged. Forwarding wrappers using `..` without overriding this op forward it to the
    /// captured `Stdio` provider, bypassing any `write_out` override on the wrapper.
    fn write_out_no_sigpipe(&self, bytes: &[u8]) -> Result<(), IoError> {
        rt::sys::stdio::write_out_no_sigpipe(bytes)
    }
    /// Writes all of `bytes` to standard error without letting a closed stderr pipe kill the
    /// process via `SIGPIPE` when `SIGPIPE` is at `SIG_DFL` (Blood's startup default).
    ///
    /// On [[std.sys.SystemStdio]], empty `bytes` returns immediately without calling into the OS;
    /// Linux blocks `SIGPIPE` on only the calling thread via `pthread_sigmask` around the write
    /// to descriptor `2`, drains a resulting broken-pipe signal via zero-timeout `sigtimedwait`
    /// (preserving a `SIGPIPE` that was already blocked and pending on entry), and unblocks
    /// `SIGPIPE` only if it started unblocked and draining succeeded; macOS acquires a
    /// process-wide refcounted `F_SETNOSIGPIPE` guard on stderr's
    /// open file description (fd `2`) under `SIG_TBL_STDIO_NOSIGPIPE_LOCK`
    /// (`RtRoot[ROOT_SIGNALS_TABLE]`),
    /// releasing the lock before writing and restoring `0` when the last concurrent caller exits
    /// if the `0 -> 1` caller observed it clear, propagating any `fcntl` error before writing;
    /// Windows and WebAssembly have no `SIGPIPE` and write directly. Because macOS tracks fd `1`
    /// and fd `2` in separate refcount slots, this assumes fd `2` is not concurrently swapped via
    /// `dup2` and does not share an open file description with fd `1` (such as `2>&1`), where the
    /// first owning slot to exit can restore `0` while a concurrent write on the other descriptor
    /// is still in flight.
    ///
    /// Layers that do not override this op delegate to [[std.sys.Stdio.write_err_bytes]] without
    /// touching descriptor `2` or the thread's signal mask. A failure names `"<stderr>"`.
    fn write_err_bytes_no_sigpipe(&self, bytes: &[u8]) -> Result<(), IoError> {
        rt::sys::stdio::write_err_bytes_no_sigpipe(bytes)
    }
}

#[test]
fn has_at_least_bytes_stops_early_and_matches_exact_65536_boundary() {
    rt::testing::check(|| {
        assert!(has_at_least_bytes(b"", b'\n', 0));
        assert!(!has_at_least_bytes(b"ab", b'\n', 3));
        let mut buf = Bytes::with_capacity((STAGE_CAP * 2 + 16) as usize);
        for _ in 0u64..(PAR_MIN_RECORDS - 1) {
            rt::push_byte(&mut buf, b'\n');
        }
        push_pad(&mut buf, (STAGE_CAP * 2 - PAR_MIN_RECORDS) / 64);
        assert!(!has_at_least_bytes(&buf, b'\n', PAR_MIN_RECORDS));
        rt::push_byte(&mut buf, b'\n');
        assert!(has_at_least_bytes(&buf, b'\n', PAR_MIN_RECORDS));
        assert!(!has_at_least_bytes(&buf, b'\n', PAR_MIN_RECORDS + 1));
        let mut head = Bytes::with_capacity((STAGE_CAP + 64) as usize);
        for _ in 0u64..PAR_MIN_RECORDS {
            rt::push_byte(&mut head, b'\n');
        }
        push_pad(&mut head, STAGE_CAP / 64);
        assert!(has_at_least_bytes(&head, b'\n', PAR_MIN_RECORDS));
        Ok(())
    });
}

#[test]
fn split_records_and_bucket_order_slices_handle_empty_and_skewed_runs() {
    rt::testing::check(|| {
        assert_eq!(split_records(b"", b'\n', 8).len() as u64, 0);
        assert_eq!(split_records(b"single_no_nl", b'\n', 4).len() as u64, 1);
        assert_eq!(split_records(b"single_nl\n", b'\n', 4).len() as u64, 1);
        assert_eq!(split_records(b"a\nb\nc\n", b'\n', 0).len() as u64, 1);
        let cases: [(&[u8], u8, u64); 3] = [
            (&b"a\nb\nc\n"[..], b'\n', 3),
            (&b"\n\n\n\n"[..], b'\n', 4),
            (&b"x\0\0y\0z"[..], 0, 8),
        ];
        for &(data, sep, chunks) in cases.iter() {
            let parts = split_records(data, sep, chunks);
            let mut cur: u64 = 0;
            for i in 0u64..parts.len() as u64 {
                assert_eq!(parts[i as usize].pos, cur);
                assert!(parts[i as usize].stop > parts[i as usize].pos);
                if i + 1 < parts.len() as u64 {
                    assert_eq!(data[(parts[i as usize].stop - 1) as usize], sep);
                }
                cur = parts[i as usize].stop;
            }
            assert_eq!(cur, data.len() as u64);
        }
        let mut r1: Vec<heme_fuzzy::ScanHit> = Vec::new();
        let mut r2: Vec<heme_fuzzy::ScanHit> = Vec::new();
        let mut flat: Vec<heme_fuzzy::ScanHit> = Vec::new();
        for i in 0u64..300 {
            let len_cr = ((8 + (i % 5)) << 1u64) | (i & 1);
            let h = heme_fuzzy::ScanHit {
                start: i * 80 + 3,
                len_cr,
                score: (i % 7) as i64 - 3,
            };
            if i < 140 {
                r1.push(h);
            } else {
                r2.push(h);
            }
            flat.push(h);
        }
        let empty: [heme_fuzzy::ScanHit; 0] = [];
        let runs: [&[heme_fuzzy::ScanHit]; 4] = [&empty[..], &r1[..], &empty[..], &r2[..]];
        for mode in 0u8..3 {
            let mut hi_s: i64 = 0;
            let mut hi_f: i64 = 0;
            let got = bucket_order_slices(&runs, flat.len() as u64, mode, &mut hi_s);
            assert!(matches!(got, Some(_)));
            assert!(got == bucket_order_mode(&flat, mode, &mut hi_f));
            assert_eq!(hi_s, hi_f);
        }
        Ok(())
    });
}

#[test]
fn deferred_bufprobe_and_slice_bucket_sort_match_serial_on_65536_line_input() {
    rt::testing::check(|| {
        let mut buf = Bytes::with_capacity((PAR_MIN_BYTES + 131_072) as usize);
        for i in 0u64..66_000 {
            if i % 200 == 0 {
                rt::push_bytes(
                    &mut buf,
                    rt::text(&[&"pkg/socket_krnl_", &i, &"/main.blood\r\n"]).as_bytes(),
                );
            } else {
                rt::push_bytes(&mut buf, PAD32_NL.as_bytes());
            }
        }
        rt::push_bytes(
            &mut buf,
            "\u{017f}ocket_tail\n\u{212a}rnl_tail\ncaf\u{00e9}_tail".as_bytes(),
        );
        assert!(buf.len() as u64 >= PAR_MIN_BYTES);
        let queries: [Vec<Str>; 8] = [
            vec![Str::lit("-f"), Str::lit("main")],
            vec![Str::lit("--score"), Str::lit("-f"), Str::lit("main")],
            vec![Str::lit("--score"), Str::lit("-f"), Str::lit("krnl")],
            vec![Str::lit("--score"), Str::lit("-f"), Str::lit("'socket")],
            vec![
                Str::lit("--color=always"),
                Str::lit("-f"),
                Str::lit("'socket"),
            ],
            vec![Str::lit("-f"), Str::lit("caf\u{00e9}")],
            vec![Str::lit("-f"), Str::lit("zzzz_\u{00e9}")],
            vec![
                Str::lit("--limit"),
                Str::lit("5"),
                Str::lit("-f"),
                Str::lit("main"),
            ],
        ];
        {
            for q in queries.iter() {
                assert_par_eq(&buf, q)?;
            }
            // Both < 65536-line and single-part-after-split inputs resolve the deferred probe on 1T.
            let mut skew = Bytes::with_capacity((PAR_MIN_BYTES + PAR_MIN_RECORDS + 64) as usize);
            for _ in 0u64..PAR_MIN_RECORDS {
                rt::push_byte(&mut skew, b'\n');
            }
            push_pad(&mut skew, PAR_MIN_BYTES / 64);
            rt::push_bytes(&mut skew, "\u{017f}ocket_caf\u{00e9}".as_bytes());
            assert_par_eq(
                &skew,
                &[Str::lit("--score"), Str::lit("-f"), Str::lit("'socket")],
            )?;
            assert_par_eq(
                &(&skew)[PAR_MIN_RECORDS as usize..skew.len()],
                &[Str::lit("-f"), Str::lit("caf\u{00e9}")],
            )?;
            Ok(())
        }
    });
}

#[test]
fn stream_nosort_stops_early_preserves_split_boundaries_and_keeps_i_o_error_parity() {
    rt::testing::check(|| {
        let mut big = Bytes::with_capacity((STAGE_CAP * 3) as usize);
        rt::push_bytes(&mut big, "hit_1\nhit_2\nhit_3\nhit_4\n".as_bytes());
        push_pad(&mut big, (STAGE_CAP * 2) / 64);
        {
            let _layer_16 = rt::sys::SystemFs::provide();
            let _layer_17 = rt::sys::stdio::Capture::provide();

            rt::sys::stdio::Capture::feed(&big);
            assert_eq!(
                exec_stream_words(&[
                    Str::lit("--no-sort"),
                    Str::lit("--limit"),
                    Str::lit("3"),
                    Str::lit("hit")
                ]),
                0
            );
            assert_eq!(
                &*rt::sys::stdio::Capture::stdout_text()?,
                "hit_1\nhit_2\nhit_3\n"
            );
            assert!(rt::sys::stdio::Capture::stdin_left() > 0);
        }
        let mut edge = Bytes::with_capacity((STAGE_CAP * 3) as usize);
        rt::push_bytes(&mut edge, "alpha_0\n\n\0beta_0\0\n".as_bytes());
        while edge.len() as u64 + 65 < STAGE_CAP {
            rt::push_bytes(&mut edge, PAD64.as_bytes());
        }
        while edge.len() as u64 + 2 < STAGE_CAP {
            rt::push_byte(&mut edge, b'x');
        }
        rt::push_bytes(&mut edge, "a\r\n".as_bytes());
        push_pad(&mut edge, STAGE_CAP / 64 + 16);
        rt::push_bytes(&mut edge, "_beta_1\nbeta_tail".as_bytes());
        let e_args: [Vec<Str>; 4] = [
            vec![Str::lit("--no-sort"), Str::lit("-f"), Str::lit("a$")],
            vec![
                Str::lit("--no-sort"),
                Str::lit("--limit"),
                Str::lit("3"),
                Str::lit("-f"),
                Str::lit("alpha | beta"),
            ],
            vec![
                Str::lit("--no-sort"),
                Str::lit("--limit=5"),
                Str::lit("-f"),
                Str::new(),
            ],
            vec![
                Str::lit("--no-sort"),
                Str::lit("--read0"),
                Str::lit("--print0"),
                Str::lit("--limit=2"),
                Str::lit("-f"),
                Str::lit("beta"),
            ],
        ];
        {
            let _layer_22 = rt::sys::SystemFs::provide();

            for args in e_args.iter() {
                let (ok, want) = run_streamed(&edge, args)?;
                {
                    let _layer_21 = rt::sys::stdio::Capture::provide();

                    rt::sys::stdio::Capture::feed(&edge);
                    assert_eq!(exec_stream_words(args), (if ok { 0 } else { 1 }));
                    assert!(&rt::sys::stdio::Capture::stdout_bytes() == &want);
                }
            }
        }
        {
            let _layer_27 = rt::sim::SimDisk::provide();

            {
                let _layer_23 = rt::sys::SimFs::provide();
                let _layer_24 = rt::sys::stdio::Capture::provide();

                rt::sys::write_text("ok.txt", "hit_a\nhit_b\nhit_c\n")?;
                rt::sys::write_text("empty.txt", "")?;
                rt::sys::fs::make_dir_all("sub")?;
                assert_eq!(
                    exec_stream_words(&[
                        Str::lit("--no-sort"),
                        Str::lit("--limit"),
                        Str::lit("0"),
                        Str::lit("hit"),
                        Str::lit("missing.txt")
                    ]),
                    2
                );
                assert_eq!(
                    exec_stream_words(&[
                        Str::lit("--no-sort"),
                        Str::lit("--limit"),
                        Str::lit("5"),
                        Str::lit("hit"),
                        Str::lit("missing.txt")
                    ]),
                    2
                );
                assert_eq!(
                    exec_stream_words(&[
                        Str::lit("--no-sort"),
                        Str::lit("--limit"),
                        Str::lit("0"),
                        Str::lit("hit"),
                        Str::lit("sub")
                    ]),
                    2
                );
                assert_eq!(
                    exec_stream_words(&[
                        Str::lit("--no-sort"),
                        Str::lit("--limit"),
                        Str::lit("0"),
                        Str::lit("hit"),
                        Str::lit("ok.txt")
                    ]),
                    0
                );
                assert_eq!(rt::sys::stdio::Capture::stdout_bytes().len() as u64, 0);
                assert_eq!(
                    exec_stream_words(&[
                        Str::lit("--no-sort"),
                        Str::lit("--limit"),
                        Str::lit("0"),
                        Str::lit("zzz"),
                        Str::lit("ok.txt")
                    ]),
                    1
                );
                assert_eq!(
                    exec_stream_words(&[
                        Str::lit("--no-sort"),
                        Str::lit("--limit"),
                        Str::lit("0"),
                        Str::lit("-f"),
                        Str::new(),
                        Str::lit("empty.txt")
                    ]),
                    1
                );
                assert_eq!(
                    exec_stream_words(&[
                        Str::lit("--no-sort"),
                        Str::lit("--limit"),
                        Str::lit("2"),
                        Str::lit("hit"),
                        Str::lit("ok.txt")
                    ]),
                    0
                );
                assert_eq!(&*rt::sys::stdio::Capture::stdout_text()?, "hit_a\nhit_b\n");
            }
            {
                let _layer_25 = rt::sys::SimFs::provide();
                let _layer_26 = rt::sys::stdio::BrokenPipe::provide();

                assert_eq!(
                    exec_stream_words(&[
                        Str::lit("--no-sort"),
                        Str::lit("--limit"),
                        Str::lit("2"),
                        Str::lit("hit"),
                        Str::lit("ok.txt")
                    ]),
                    0
                );
                Ok(())
            }
        }
    });
}

#[test]
fn stream_nosort_caps_spans_shrinks_oversized_buffers_and_buffers_self_append() {
    rt::testing::check(|| {
        let sample: &[u8] = b"a\n0123456789\nz\nz\nz\nz\n";
        assert_eq!(next_stream_span(sample, 0, b'\n', 6), 2);
        assert_eq!(next_stream_span(sample, 2, b'\n', 6), 13);
        assert_eq!(next_stream_span(sample, 13, b'\n', 6), 19);
        assert_eq!(next_stream_span(sample, 19, b'\n', 6), 21);
        assert_eq!(next_stream_span(b"0123456789", 0, b'\n', 4), 10);
        let mut huge = Bytes::with_capacity((STREAM_MAX_BYTES * 2 + 64) as usize);
        rt::push_bytes(&mut huge, "head\ntail".as_bytes());
        consume_stream_buf(&mut huge, 5);
        assert_eq!(huge.capacity() as u64, STREAM_MAX_BYTES);
        assert!(&huge == b"tail");
        let mut keep = Bytes::with_capacity((STREAM_MAX_BYTES * 2) as usize);
        rt::push_bytes(&mut keep, "ab".as_bytes());
        consume_stream_buf(&mut keep, 1);
        assert_eq!(keep.capacity() as u64, STREAM_MAX_BYTES * 2);
        // Oversized record (> STREAM_MAX_BYTES) followed by dense short matching records.
        let mut over = Bytes::with_capacity((STREAM_MAX_BYTES + 2_048) as usize);
        push_pad(&mut over, STREAM_MAX_BYTES / 64 + 1);
        rt::push_byte(&mut over, b'\n');
        for _ in 0u64..200 {
            rt::push_bytes(&mut over, "z\n".as_bytes());
        }
        {
            let _layer_41 = rt::sys::MemFs::provide();
            let _layer_42 = rt::sys::stdio::Null::provide();

            {
                let _layer_29 = rt::sys::stdio::Capture::provide();

                rt::sys::stdio::Capture::feed(&over);
                assert_eq!(
                    exec_stream_words(&[Str::lit("--no-sort"), Str::lit("-f"), Str::lit("z")]),
                    0
                );
                assert_eq!(rt::sys::stdio::Capture::stdout_bytes().len() as u64, 400);
            }
            assert!(matches!(stat_raw_fd(-1), None));
            {
                let _layer_30 = FakeFdStatFs::provide(9, None);

                assert!(matches!(stat_raw_fd(9), None));
            }
            {
                let _layer_31 = FakeFdStatFs::provide(9, Some(fake_stat(FileKind::File, 0, 0, 5)));

                assert!(
                    (if let Some(s) = stat_raw_fd(9)
                        && let Some(id) = s.file_id()
                        && id.high == 5
                    {
                        true
                    } else {
                        false
                    })
                );
            }
            let mut rec = Bytes::with_capacity((STAGE_CAP * 2 + 65_536) as usize);
            for _ in 0u64..16_000 {
                rt::push_bytes(&mut rec, "hit_............................\n".as_bytes());
            }
            let rec_str = bytes_to_str(&rec)?;
            // Public exec_raw_words always buffers to EOF; matching real MemFs FileId also buffers.
            rt::sys::write_text("rec.txt", &rec_str)?;
            assert_append_once(&rec, None)?;
            rt::sys::write_text("rec.txt", &rec_str)?;
            let Some(out_id) = rt::sys::fs::stat("rec.txt")?.file_id() else {
                return Err(rt::sys::io(IoKind::Invalid, "rec.txt").into());
            };
            assert_append_once(&rec, Some(StdioMode::NativeFile(Some(out_id))))?;
            // Fail closed on equal/missing FileId or stat_fd Err; stream only on distinct or non-File.
            let same_st = fake_stat(FileKind::File, out_id.dev, out_id.low, out_id.high);
            let zero_st = fake_stat(FileKind::File, 1, 0, 0);
            let diff_st = fake_stat(FileKind::File, out_id.dev, out_id.low + 1, out_id.high);
            let diff_hi = fake_stat(FileKind::File, out_id.dev, out_id.low, out_id.high + 1);
            let cases: [(Option<FileId>, Option<Stat>, bool); 8] = [
                (Some(out_id), Some(same_st), true),
                (None, Some(zero_st), true),
                (Some(out_id), Some(zero_st), true),
                (None, Some(same_st), true),
                (Some(out_id), None, true),
                (Some(out_id), Some(diff_st), false),
                (Some(out_id), Some(diff_hi), false),
                (None, Some(fake_stat(FileKind::Other, 1, 7, 0)), false),
            ];
            let args_in = raw_words(&[
                Str::lit("--no-sort"),
                Str::lit("--limit"),
                Str::lit("1"),
                Str::lit("-f"),
                Str::lit("hit"),
            ]);
            for &(oid, reply, must_buf) in cases.iter() {
                let mode = StdioMode::NativeFile(oid);
                {
                    let _layer_34 = FakeFdStatFs::provide(0, reply);
                    let _layer_35 = rt::sys::stdio::Capture::provide();

                    rt::sys::stdio::Capture::feed(&rec);
                    assert_eq!(exec_raw_words_with(&args_in, mode), 0);
                    let left = rt::sys::stdio::Capture::stdin_left();
                    assert!((if must_buf { left == 0 } else { left > 0 }));
                }
                if must_buf {
                    rt::sys::write_text("rec.txt", &rec_str)?;
                    {
                        let _layer_36 = FakeFdStatFs::provide(-1, reply);

                        assert_append_once(&rec, Some(mode))?;
                    }
                }
            }
            // stat_fd Err still exits 2 on a directory; NativeStream skips input stat_fd.
            rt::sys::fs::make_dir_all("sub")?;
            let args_dir = raw_words(&[
                Str::lit("--no-sort"),
                Str::lit("-f"),
                Str::lit("hit"),
                Str::lit("sub"),
            ]);
            {
                let _layer_37 = FakeFdStatFs::provide(-1, None);
                let _layer_38 = rt::sys::stdio::Capture::provide();

                let m = StdioMode::NativeFile(Some(out_id));
                assert_eq!(exec_raw_words_with(&args_dir, m), 2);
                assert_eq!(rt::sys::stdio::Capture::stdout_bytes().len() as u64, 0);
                rt::sys::stdio::Capture::feed(&rec);
                assert_eq!(exec_raw_words_with(&args_in, StdioMode::NativeStream), 0);
                assert!(rt::sys::stdio::Capture::stdin_left() > 0);
            }
            {
                let _layer_39 = FakeFdStatFs::provide(0, Some(diff_st));
                let _layer_40 = rt::sys::stdio::Capture::provide();

                rt::sys::stdio::Capture::feed(&rec);
                assert_eq!(exec_raw_words(&args_in), 0);
                assert_eq!(rt::sys::stdio::Capture::stdin_left(), 0);
                Ok(())
            }
        }
    });
}
