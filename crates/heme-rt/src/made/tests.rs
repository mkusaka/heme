//! Translated from `std.tests`.
pub use crate::made::tests_atomic_fault_ctrl as atomic_fault_ctrl;
pub use crate::made::tests_dir_probe as dir_probe;
pub use crate::made::tests_fs_probe_control as fs_probe_control;
pub use crate::made::tests_growing_read_ctrl as growing_read_ctrl;
pub use crate::made::tests_kv_clock as kv_clock;
pub use crate::made::tests_kv_prefix as kv_prefix;
pub use crate::made::tests_mock_tty_control as mock_tty_control;
pub use crate::made::tests_newline_fail_stdio_control as newline_fail_stdio_control;
pub use crate::made::tests_proc_tape as proc_tape;
pub use crate::made::tests_raw_err_fd_control as raw_err_fd_control;
pub use crate::made::tests_recording_stdio_control as recording_stdio_control;
pub use crate::made::tests_sim_copy_spy_ctrl as sim_copy_spy_ctrl;
pub use crate::made::tests_sim_win_console_control as sim_win_console_control;
pub use crate::made::tests_stdin_fixture as stdin_fixture;
pub use crate::made::tests_stdio_record_log as stdio_record_log;
pub use crate::made::tests_step_stdio_control as step_stdio_control;
pub use crate::made::tests_tty_test_tty_test_pty_stdio_control as tty_test_tty_test_pty_stdio_control;
pub use crate::made::tests_which_fs_tape as which_fs_tape;
pub use crate::made::types::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/crypto/siphash_tests.blood
#[cfg(test)]
#[cfg(test)]
pub struct SipLongRandom;
#[cfg(test)]
impl SipLongRandom {
    pub fn provide() -> rt::service::Provided {
        RANDOM.provide_fixed(&(&Self as &dyn Random))
    }
}
#[cfg(test)]
impl Random for SipLongRandom {
    fn bytes(&self, _n: u64) -> Result<Vec<u8>, Errno> {
        Ok(vec![0x5a; 24])
    }
}

// std/crypto/siphash_tests.blood
#[cfg(test)]
#[cfg(test)]
pub struct SipShortRandom;
#[cfg(test)]
impl SipShortRandom {
    pub fn provide() -> rt::service::Provided {
        RANDOM.provide_fixed(&(&Self as &dyn Random))
    }
}
#[cfg(test)]
impl Random for SipShortRandom {
    fn bytes(&self, _n: u64) -> Result<Vec<u8>, Errno> {
        Ok(vec![0xa5; 8])
    }
}

// std/fs_ops_tests.blood
#[cfg(test)]
#[cfg(test)]
pub struct WalkPermFs;
#[cfg(test)]
impl WalkPermFs {
    pub fn provide() -> rt::service::Provided {
        FS.provide_fixed(&(&Self as &dyn Fs))
    }
}
#[cfg(test)]
impl Fs for WalkPermFs {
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
    fn list(&self, dir: &str) -> Result<Vec<DirEntry>, IoError> {
        if dir == "root" {
            return Ok(vec![DirEntry {
                name: Str::lit("locked"),
                kind: FileKind::Dir,
                hidden: false,
            }]);
        }
        Err(rt::sys::io_of(libc::EPERM, dir))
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
    /// The metadata of the file open as `fd` (`fstat`), in the shape `stat` answers for a path.
    /// A caller can compare its file_id with the path's without closing the descriptor.
    fn stat_fd(&self, fd: Fd) -> Result<Stat, IoError> {
        rt::sys::fs::stat_fd(fd)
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
    /// acquired, and if acquiring the new mode then fails, the previous lock is not restored. On
    /// Windows, byte-range modes (`Range*`, including `RangeTestExclusive`) overlapping the
    /// reserved sentinel byte `0x7FFF_FFFF_0000_0000` fail with `IoKind.Invalid` (`EINVAL`). To
    /// test a whole-file lock without waiting, open the file again and lock that descriptor with
    /// `.ExclusiveNonBlocking`: `IoKind.WouldBlock` means someone holds it.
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

// std/io_tests.blood
#[cfg(test)]
#[cfg(test)]
pub struct StdioRecord {
    state: std::sync::Arc<rt::sync::Mutex<Vec<Bytes>>>,
}
#[cfg(test)]
impl StdioRecord {
    pub fn provide() -> (rt::service::Provided, rt::service::Provided) {
        let state = std::sync::Arc::new(rt::sync::Mutex::new(Vec::new()));
        let layer = std::sync::Arc::new(Self { state });
        let guard_0 = STDIO.provide(layer.clone());
        let guard_1 = STDIO_RECORD_LOG.provide(layer);
        (guard_1, guard_0)
    }
}
#[cfg(test)]
impl Stdio for StdioRecord {
    fn read_in(&self, _into: &mut Bytes) -> Result<u64, IoError> {
        Ok(0)
    }
    fn write_out(&self, b: &[u8]) -> Result<(), IoError> {
        let mut copy = Bytes::with_capacity(b.len());
        rt::push_bytes(&mut copy, b);
        (|st: &mut Vec<Bytes>| st.push(copy))(&mut *self.state.lock());
        Ok(())
    }
    fn write_err_bytes(&self, _b: &[u8]) -> Result<(), IoError> {
        Ok(())
    }
    fn eprintln(&self, _s: &str) {}
    fn is_tty(&self, _fd: i32) -> bool {
        false
    }
}
#[cfg(test)]
impl StdioRecordLog for StdioRecord {
    fn count(&self) -> u64 {
        (|st: &mut Vec<Bytes>| st.len() as u64)(&mut *self.state.lock())
    }
    fn take_chunks(&self) -> Vec<Bytes> {
        (|st: &mut Vec<Bytes>| std::mem::take(st))(&mut *self.state.lock())
    }
}

// std/memdb_layer_tests.blood
#[cfg(test)]
#[cfg(test)]
pub struct FixedKvClock;
#[cfg(test)]
impl FixedKvClock {
    pub fn provide() -> rt::service::Provided {
        KV_CLOCK.provide_fixed(&(&Self as &dyn KvClock))
    }
}
#[cfg(test)]
impl KvClock for FixedKvClock {
    fn tick(&self) -> u64 {
        100
    }
}

// std/memdb_layer_tests.blood
#[cfg(test)]
#[cfg(test)]
pub struct TaggedKvPrefix;
#[cfg(test)]
impl TaggedKvPrefix {
    pub fn provide() -> rt::service::Provided {
        KV_PREFIX.provide_fixed(&(&Self as &dyn KvPrefix))
    }
}
#[cfg(test)]
impl KvPrefix for TaggedKvPrefix {
    fn tag(&self) -> u64 {
        rt::kv_clock::tick() + 7
    }
}

// std/os_sys_soundness_tests.blood
#[cfg(test)]
/// An [[std.sys.Env]] serving one synthetic entry and no arguments or host name.
#[cfg(test)]
pub struct SingleVarEnv;
#[cfg(test)]
impl SingleVarEnv {
    pub fn provide() -> rt::service::Provided {
        ENV.provide_fixed(&(&Self as &dyn Env))
    }
}
#[cfg(test)]
impl Env for SingleVarEnv {
    fn var(&self, _name: &str) -> Option<Str> {
        None
    }
    fn var_bytes(&self, _name: &str) -> Option<Bytes> {
        None
    }
    fn vars_bytes(&self) -> Vec<EnvEntryBytes> {
        let entries: Vec<EnvEntryBytes> = vec![EnvEntryBytes {
            key: rt::sys::env_snd_str_bytes("ONLY"),
            value: rt::sys::env_snd_str_bytes("synthetic"),
        }];
        entries
    }
    fn arg(&self, _i: u64) -> Option<Str> {
        None
    }
    fn arg_bytes(&self, _i: u64) -> Option<Bytes> {
        None
    }
    fn hostname(&self) -> Result<Str, IoError> {
        Ok(Str::new())
    }
}

// std/os_sys_soundness_tests.blood
#[cfg(test)]
/// An [[std.sys.Env]] whose `arg0_bytes` answers raw non-UTF-8 bytes and everything else is empty.
#[cfg(test)]
pub struct RawArg0Env;
#[cfg(test)]
impl RawArg0Env {
    pub fn provide() -> rt::service::Provided {
        ENV.provide_fixed(&(&Self as &dyn Env))
    }
}
#[cfg(test)]
impl Env for RawArg0Env {
    fn var(&self, _name: &str) -> Option<Str> {
        None
    }
    fn var_bytes(&self, _name: &str) -> Option<Bytes> {
        None
    }
    fn vars_bytes(&self) -> Vec<EnvEntryBytes> {
        Vec::new()
    }
    fn arg(&self, _i: u64) -> Option<Str> {
        None
    }
    fn arg0_bytes(&self) -> Option<Bytes> {
        let mut b: Bytes = Bytes::with_capacity(3);
        rt::push_byte(&mut b, 0x66);
        rt::push_byte(&mut b, 0x80);
        rt::push_byte(&mut b, 0xfe);
        Some(b)
    }
    fn arg_bytes(&self, _i: u64) -> Option<Bytes> {
        None
    }
    fn hostname(&self) -> Result<Str, IoError> {
        Ok(Str::new())
    }
}

// std/perf/paired_tests.blood
#[cfg(test)]
/// Pauses the first caller right after its first clock read (`100`) while a second contender
/// advances the clock to `150` and acquires epoch 1 on `/l`.
#[cfg(test)]
pub struct EpochRaceFs;
#[cfg(test)]
impl EpochRaceFs {
    pub fn provide() -> rt::service::Provided {
        FS.provide_fixed(&(&Self as &dyn Fs))
    }
}
#[cfg(test)]
impl Fs for EpochRaceFs {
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
    /// The metadata of the file open as `fd` (`fstat`), in the shape `stat` answers for a path.
    /// A caller can compare its file_id with the path's without closing the descriptor.
    fn stat_fd(&self, fd: Fd) -> Result<Stat, IoError> {
        rt::sys::fs::stat_fd(fd)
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
    /// acquired, and if acquiring the new mode then fails, the previous lock is not restored. On
    /// Windows, byte-range modes (`Range*`, including `RangeTestExclusive`) overlapping the
    /// reserved sentinel byte `0x7FFF_FFFF_0000_0000` fail with `IoKind.Invalid` (`EINVAL`). To
    /// test a whole-file lock without waiting, open the file again and lock that descriptor with
    /// `.ExclusiveNonBlocking`: `IoKind.WouldBlock` means someone holds it.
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
    fn temp_seed(&self, leaf: &str) -> (i32, u64) {
        if rt::sys::clock::Test::reading() == 100 {
            rt::sys::clock::Test::advance(rt::time::nanos(50));
            let holder: EpochRecord = EpochRecord {
                epoch: 1,
                owner: Str::lit("agent-b"),
                since_ns: 150,
                state: EpochState::Held,
            };
            let published: bool = match rt::perf::elock_publish("/l", &holder) {
                Ok(v) => v,
                Err(IoError { .. }) => false,
            };
            if !published {
                rt::sys::clock::Test::reset();
            }
        }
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

// std/rand_tests.blood
#[cfg(test)]
#[cfg(test)]
pub struct RandBelowFill {
    byte: u8,
}
#[cfg(test)]
impl RandBelowFill {
    pub fn provide(byte: u8) -> rt::service::Provided {
        let layer = std::sync::Arc::new(Self { byte });
        RANDOM.provide(layer)
    }
}
#[cfg(test)]
impl Random for RandBelowFill {
    fn bytes(&self, n: u64) -> Result<Vec<u8>, Errno> {
        Ok(vec![self.byte; n as usize])
    }
}

// std/rand_tests.blood
#[cfg(test)]
#[cfg(test)]
pub struct RandBelowWrongLen {
    first_len: u64,
    first_byte: u8,
    retry_len: u64,
}
#[cfg(test)]
impl RandBelowWrongLen {
    pub fn provide(first_len: u64, first_byte: u8, retry_len: u64) -> rt::service::Provided {
        let layer = std::sync::Arc::new(Self {
            first_len,
            first_byte,
            retry_len,
        });
        RANDOM.provide(layer)
    }
}
#[cfg(test)]
impl Random for RandBelowWrongLen {
    fn bytes(&self, n: u64) -> Result<Vec<u8>, Errno> {
        if n == 8 {
            Ok(vec![self.first_byte; self.first_len as usize])
        } else {
            Ok(vec![0; self.retry_len as usize])
        }
    }
}

// std/sim/fs_tests.blood
#[cfg(test)]
#[cfg(test)]
pub struct SimSymDisk {
    cell: std::sync::Arc<rt::sync::Mutex<rt::made::types::SimFs>>,
}
#[cfg(test)]
impl SimSymDisk {
    pub fn provide() -> rt::service::Provided {
        let cell = rt::sim_sym_cell();
        let layer = std::sync::Arc::new(Self { cell });
        rt::sim::DISK.provide(layer)
    }
}
#[cfg(test)]
impl rt::sim::Disk for SimSymDisk {
    fn run(&self, op: &SimOp) -> Result<SimOut, IoError> {
        let mut got: Result<SimOut, IoError> = Err(rt::sys::io(IoKind::Invalid, ""));
        (|m: &mut rt::made::types::SimFs| -> () {
            got = match 'try_1: {
                Ok(Ok(match rt::sim::sim_fs_run(m, op) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                }))
            } {
                Ok(v) => v,
                Err(e) => Err(e),
            };
        })(&mut *self.cell.lock());
        match got {
            Ok(value) => Ok(value),
            Err(error) => Err(error),
        }
    }
    fn crash(&self, seed: u64) {
        let _ = seed;
    }
    fn crash_from(&self, t: &mut Tape) {
        let _ = t;
    }
    fn faults(&self, f: SimFsFaults) {
        let _ = f;
    }
    fn faults_from(&self, t: &mut Tape, max_eio_op: u64, max_space: u64) {
        let _ = t;
        let _ = max_eio_op;
        let _ = max_space;
    }
}

// std/sim/fs_tests.blood
#[cfg(test)]
#[cfg(test)]
pub struct DurableCutTarget;
#[cfg(test)]
impl DurableCutTarget {
    pub fn provide() -> rt::service::Provided {
        rt::sim::CUT_SWEEP_TARGET.provide_fixed(&(&Self as &dyn rt::sim::CutSweepTarget))
    }
}
#[cfg(test)]
impl rt::sim::CutSweepTarget for DurableCutTarget {
    fn setup(&self) -> Result<(), IoError> {
        rt::cut_sweep_setup()
    }
    fn run(&self) -> Result<(), IoError> {
        rt::cut_sweep_durable_run()
    }
    fn verify(&self) -> Result<bool, IoError> {
        rt::cut_sweep_verify()
    }
}

// std/sim/fs_tests.blood
#[cfg(test)]
#[cfg(test)]
pub struct InplaceCutTarget;
#[cfg(test)]
impl InplaceCutTarget {
    pub fn provide() -> rt::service::Provided {
        rt::sim::CUT_SWEEP_TARGET.provide_fixed(&(&Self as &dyn rt::sim::CutSweepTarget))
    }
}
#[cfg(test)]
impl rt::sim::CutSweepTarget for InplaceCutTarget {
    fn setup(&self) -> Result<(), IoError> {
        rt::cut_sweep_setup()
    }
    fn run(&self) -> Result<(), IoError> {
        rt::cut_sweep_inplace_run()
    }
    fn verify(&self) -> Result<bool, IoError> {
        rt::cut_sweep_verify()
    }
}

// std/sim/fs_tests.blood
#[cfg(test)]
#[cfg(test)]
pub struct RenameCutTarget;
#[cfg(test)]
impl RenameCutTarget {
    pub fn provide() -> rt::service::Provided {
        rt::sim::CUT_SWEEP_TARGET.provide_fixed(&(&Self as &dyn rt::sim::CutSweepTarget))
    }
}
#[cfg(test)]
impl rt::sim::CutSweepTarget for RenameCutTarget {
    fn setup(&self) -> Result<(), IoError> {
        rt::cut_sweep_setup()
    }
    fn run(&self) -> Result<(), IoError> {
        rt::cut_sweep_rename_run()
    }
    fn verify(&self) -> Result<bool, IoError> {
        rt::cut_sweep_verify()
    }
}

// std/sim/fs_tests.blood
#[cfg(test)]
/// Target whose recovery invariant fails both after completion and on every cut edge.
#[cfg(test)]
pub struct PostAndEdgeFailCutTarget;
#[cfg(test)]
impl PostAndEdgeFailCutTarget {
    pub fn provide() -> rt::service::Provided {
        rt::sim::CUT_SWEEP_TARGET.provide_fixed(&(&Self as &dyn rt::sim::CutSweepTarget))
    }
}
#[cfg(test)]
impl rt::sim::CutSweepTarget for PostAndEdgeFailCutTarget {
    fn setup(&self) -> Result<(), IoError> {
        rt::cut_sweep_setup()
    }
    fn run(&self) -> Result<(), IoError> {
        rt::cut_sweep_durable_run()
    }
    fn verify(&self) -> Result<bool, IoError> {
        Ok(false)
    }
}

// std/sim/fs_tests.blood
#[cfg(test)]
#[cfg(test)]
pub struct OrderedDurableDefaultTarget;
#[cfg(test)]
impl OrderedDurableDefaultTarget {
    pub fn provide() -> rt::service::Provided {
        rt::sim::CUT_SWEEP_TARGET.provide_fixed(&(&Self as &dyn rt::sim::CutSweepTarget))
    }
}
#[cfg(test)]
impl rt::sim::CutSweepTarget for OrderedDurableDefaultTarget {
    fn setup(&self) -> Result<(), IoError> {
        rt::simfs_test_od_setup(false)
    }
    fn run(&self) -> Result<(), IoError> {
        rt::simfs_test_od_run()
    }
    fn verify(&self) -> Result<bool, IoError> {
        rt::simfs_test_od_verify()
    }
}

// std/sim/fs_tests.blood
#[cfg(test)]
#[cfg(test)]
pub struct OrderedDurableVolatileTarget;
#[cfg(test)]
impl OrderedDurableVolatileTarget {
    pub fn provide() -> rt::service::Provided {
        rt::sim::CUT_SWEEP_TARGET.provide_fixed(&(&Self as &dyn rt::sim::CutSweepTarget))
    }
}
#[cfg(test)]
impl rt::sim::CutSweepTarget for OrderedDurableVolatileTarget {
    fn setup(&self) -> Result<(), IoError> {
        rt::simfs_test_od_setup(true)
    }
    fn run(&self) -> Result<(), IoError> {
        rt::simfs_test_od_run()
    }
    fn verify(&self) -> Result<bool, IoError> {
        rt::simfs_test_od_verify()
    }
}

// std/sim/fs_tests.blood
#[cfg(test)]
#[cfg(test)]
pub struct SimCopySpyDisk {
    cell: std::sync::Arc<rt::sync::Mutex<SimCopySpyState>>,
}
#[cfg(test)]
impl SimCopySpyDisk {
    pub fn provide() -> (rt::service::Provided, rt::service::Provided) {
        let cell = rt::sim_copy_spy_cell();
        let layer = std::sync::Arc::new(Self { cell });
        let guard_0 = rt::sim::DISK.provide(layer.clone());
        let guard_1 = SIM_COPY_SPY_CTRL.provide(layer);
        (guard_1, guard_0)
    }
}
#[cfg(test)]
impl rt::sim::Disk for SimCopySpyDisk {
    fn run(&self, op: &SimOp) -> Result<SimOut, IoError> {
        let mut got: Result<SimOut, IoError> = Err(rt::sys::io(IoKind::Invalid, ""));
        (|s: &mut SimCopySpyState| -> () {
            got = match 'try_1: {
                match op {
                    SimOp::Stat(path) => s.log.push(rt::text(&[&"stat:", &path])),
                    SimOp::Resolve(path) => {
                        s.log.push(rt::text(&[&"resolve:", &path]));
                        s.resolve_count += 1;
                        if s.fail_resolve_at != 0 && s.resolve_count == s.fail_resolve_at {
                            break 'try_1 Err(rt::sys::io(
                                IoKind::Other(libc::EIO),
                                &rt::owned(&path),
                            ));
                        }
                    }
                    SimOp::Read(path) => s.log.push(rt::text(&[&"read:", &path])),
                    SimOp::Write { path, .. } => s.log.push(rt::text(&[&"write:", &path])),
                    _ => s.log.push(Str::lit("other")),
                }
                Ok(Ok(match rt::sim::sim_fs_run(&mut s.fs, op) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                }))
            } {
                Ok(v) => v,
                Err(e) => Err(e),
            };
        })(&mut *self.cell.lock());
        match got {
            Ok(value) => Ok(value),
            Err(error) => Err(error),
        }
    }
    fn crash(&self, seed: u64) {
        let _ = seed;
    }
    fn crash_from(&self, t: &mut Tape) {
        let _ = t;
    }
    fn faults(&self, f: SimFsFaults) {
        let _ = f;
    }
    fn faults_from(&self, t: &mut Tape, max_eio_op: u64, max_space: u64) {
        let _ = t;
        let _ = max_eio_op;
        let _ = max_space;
    }
}
#[cfg(test)]
impl SimCopySpyCtrl for SimCopySpyDisk {
    fn reset_trace(&self, fail_resolve_at: u64) {
        (|s: &mut SimCopySpyState| -> () {
            s.log.clear();
            s.fail_resolve_at = fail_resolve_at;
            s.resolve_count = 0;
        })(&mut *self.cell.lock());
    }
    fn take_trace(&self) -> Vec<Str> {
        let mut out: Vec<Str> = Vec::new();
        (|s: &mut SimCopySpyState| -> () {
            out = std::mem::take(&mut s.log);
        })(&mut *self.cell.lock());
        out
    }
    fn read_live(&self, path: &str) -> Vec<u8> {
        let mut out: Vec<u8> = Vec::new();
        (|s: &mut SimCopySpyState| -> () {
            out =
                s.fs.live
                    .files
                    .get_cloned(path)
                    .unwrap_or_else(|| Vec::new());
        })(&mut *self.cell.lock());
        out
    }
}

// std/sim/fs_tests.blood
#[cfg(test)]
#[cfg(test)]
pub struct FailingEdgeCutTarget;
#[cfg(test)]
impl FailingEdgeCutTarget {
    pub fn provide() -> rt::service::Provided {
        rt::sim::CUT_SWEEP_TARGET.provide_fixed(&(&Self as &dyn rt::sim::CutSweepTarget))
    }
}
#[cfg(test)]
impl rt::sim::CutSweepTarget for FailingEdgeCutTarget {
    fn setup(&self) -> Result<(), IoError> {
        rt::cut_sweep_setup()
    }
    fn run(&self) -> Result<(), IoError> {
        // Failing mutations that the caller handles must not inflate cut_sweep edge counts.
        // Failing mutations that the caller handles must not inflate cut_sweep edge counts.
        let rm_kind: IoKind = match 'try_1: {
            match rt::sys::fs::remove("/db/no-such-file") {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            Ok(IoKind::Exists)
        } {
            Ok(v) => v,
            Err(IoError { kind, .. }) => kind,
        };
        if !matches!(rm_kind, IoKind::NotFound) {
            return Err(rt::sys::io(rm_kind, "/db/no-such-file"));
        }
        let mk_kind: IoKind = match 'try_2: {
            match rt::sys::fs::create_dir("/db") {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            Ok(IoKind::NotFound)
        } {
            Ok(v) => v,
            Err(IoError { kind, .. }) => kind,
        };
        if !matches!(mk_kind, IoKind::Exists) {
            return Err(rt::sys::io(mk_kind, "/db"));
        }
        rt::cut_sweep_durable_run()
    }
    fn verify(&self) -> Result<bool, IoError> {
        rt::cut_sweep_verify()
    }
}

// std/sim/fs_tests.blood
#[cfg(test)]
#[cfg(test)]
pub struct ShortWriteCutTarget;
#[cfg(test)]
impl ShortWriteCutTarget {
    pub fn provide() -> rt::service::Provided {
        rt::sim::CUT_SWEEP_TARGET.provide_fixed(&(&Self as &dyn rt::sim::CutSweepTarget))
    }
}
#[cfg(test)]
impl rt::sim::CutSweepTarget for ShortWriteCutTarget {
    fn setup(&self) -> Result<(), IoError> {
        rt::sys::fs::make_dir_all("/db")?;
        rt::sys::fs::write("/db/state", &vec![1, 2, 3, 4])?;
        rt::sim::disk::faults(SimFsFaults {
            eio_at: 0,
            space: 0,
            short_write_at: 1,
            eintr_mask: 0,
            read_eio_at: 0,
            meta_eio_at: 0,
            drop_dirty_on_sync_eio: false,
            ordered_volatile: false,
            subsector_tear: false,
        });
        Ok(())
    }
    fn run(&self) -> Result<(), IoError> {
        let fd: Fd = rt::sys::fs::open("/db/state", OpenHow::ReadWrite)?;
        let _fd_guard = Scoped::new(fd, rt::sys::close_quiet);
        let first: i32 = match 'try_1: {
            let _ = match rt::sys::fs::write_at(fd, 0, &[0xAA, 0xBB, 0xCC, 0xDD]) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            Ok(0)
        } {
            Ok(v) => v,
            Err(IoError {
                kind: IoKind::Other(code),
                ..
            }) => code,
            Err(e) => return Err(e),
        };
        if first == rt::sim::CUT_ERRNO {
            return Err(rt::sys::io(IoKind::Other(rt::sim::CUT_ERRNO), "/db/state"));
        }
        if first != libc::EIO {
            return Err(rt::sys::io(IoKind::Invalid, "/db/state"));
        }
        let _ = rt::sys::fs::write_at(fd, 0, &[0x11, 0x22, 0x33, 0x44])?;
        Ok(())
    }
    fn verify(&self) -> Result<bool, IoError> {
        let got: Vec<u8> = rt::sys::fs::read("/db/state")?;
        Ok(got.len() == 4 && got[0] != 0xAA)
    }
}

// std/sim/fs_tests.blood
#[cfg(test)]
#[cfg(test)]
pub struct ForwardSetTimesSimFs;
#[cfg(test)]
impl ForwardSetTimesSimFs {
    pub fn provide() -> rt::service::Provided {
        FS.provide_fixed(&(&Self as &dyn Fs))
    }
}
#[cfg(test)]
impl Fs for ForwardSetTimesSimFs {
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
    /// The metadata of the file open as `fd` (`fstat`), in the shape `stat` answers for a path.
    /// A caller can compare its file_id with the path's without closing the descriptor.
    fn stat_fd(&self, fd: Fd) -> Result<Stat, IoError> {
        rt::sys::fs::stat_fd(fd)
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
    /// acquired, and if acquiring the new mode then fails, the previous lock is not restored. On
    /// Windows, byte-range modes (`Range*`, including `RangeTestExclusive`) overlapping the
    /// reserved sentinel byte `0x7FFF_FFFF_0000_0000` fail with `IoKind.Invalid` (`EINVAL`). To
    /// test a whole-file lock without waiting, open the file again and lock that descriptor with
    /// `.ExclusiveNonBlocking`: `IoKind.WouldBlock` means someone holds it.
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
    fn native_fd(&self, _fd: Fd) -> Option<NativeFileFd> {
        None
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

// std/sys_host_tests.blood
#[cfg(test)]
#[cfg(test)]
pub struct StdinMissing;
#[cfg(test)]
impl StdinMissing {
    pub fn provide() -> rt::service::Provided {
        STDIN_FIXTURE.provide_fixed(&(&Self as &dyn StdinFixture))
    }
}
#[cfg(test)]
impl StdinFixture for StdinMissing {
    fn meta(&self) -> Option<Stat> {
        None
    }
}

// std/sys_host_tests.blood
#[cfg(test)]
/// Minimal `Fs` stub: `stat_fd` answers `StdinFixture.meta()` for descriptor `0` only, `open`
/// yields fd `7`, and `close` fails with `EIO` (`code: 5`) to verify `close_quiet` preserves
/// primary failures.
#[cfg(test)]
pub struct StdinStubFs;
#[cfg(test)]
impl StdinStubFs {
    pub fn provide() -> rt::service::Provided {
        FS.provide_fixed(&(&Self as &dyn Fs))
    }
}
#[cfg(test)]
impl Fs for StdinStubFs {
    fn read(&self, _p: &str) -> Result<Vec<u8>, IoError> {
        Err(rt::sys::io(IoKind::Invalid, ""))
    }
    fn read_into(&self, _p: &str, _into: &mut Bytes) -> Result<(), IoError> {
        Err(rt::sys::io(IoKind::Invalid, ""))
    }
    fn read_text(&self, _p: &str) -> Result<Str, rt::OneOf2<IoError, Malformed>> {
        Err(rt::OneOf2::A(rt::sys::io(IoKind::Invalid, "")))
    }
    fn write(&self, _p: &str, _b: &Vec<u8>) -> Result<(), IoError> {
        Err(rt::sys::io(IoKind::Invalid, ""))
    }
    fn list(&self, _d: &str) -> Result<Vec<DirEntry>, IoError> {
        Err(rt::sys::io(IoKind::Invalid, ""))
    }
    fn stat(&self, _p: &str) -> Result<Stat, IoError> {
        Err(rt::sys::io(IoKind::Invalid, ""))
    }
    fn stat_fd(&self, fd: Fd) -> Result<Stat, IoError> {
        if fd.raw != 0 {
            return Err(rt::sys::io(IoKind::Invalid, "not stdin"));
        }
        match rt::stdin_fixture::meta() {
            Some(st) => Ok(st),
            None => Err(rt::sys::io(IoKind::Invalid, "")),
        }
    }
    fn remove(&self, _p: &str) -> Result<(), IoError> {
        Err(rt::sys::io(IoKind::Invalid, ""))
    }
    fn rename(&self, _f: &str, _t: &str) -> Result<(), IoError> {
        Err(rt::sys::io(IoKind::Invalid, ""))
    }
    fn create_dir_mode(&self, _p: &str, _m: u32) -> Result<(), IoError> {
        Err(rt::sys::io(IoKind::Invalid, ""))
    }
    fn read_link(&self, _p: &str) -> Result<Str, IoError> {
        Err(rt::sys::io(IoKind::Invalid, ""))
    }
    fn resolve(&self, _p: &str) -> Result<Str, IoError> {
        Err(rt::sys::io(IoKind::Invalid, ""))
    }
    fn exists(&self, _p: &str) -> Result<bool, IoError> {
        Ok(false)
    }
    fn make_dir_all(&self, _p: &str) -> Result<(), IoError> {
        Err(rt::sys::io(IoKind::Invalid, ""))
    }
    fn remove_tree(&self, _p: &str) -> Result<(), IoError> {
        Err(rt::sys::io(IoKind::Invalid, ""))
    }
    fn open(&self, _p: &str, _h: OpenHow) -> Result<Fd, IoError> {
        Ok(rt::os::from_raw(7))
    }
    fn read_some(&self, _fd: Fd, _into: &mut Bytes) -> Result<u64, IoError> {
        Err(rt::sys::io(IoKind::Invalid, ""))
    }
    fn write_all(&self, _fd: Fd, _b: &[u8]) -> Result<(), IoError> {
        Err(rt::sys::io(IoKind::Invalid, ""))
    }
    fn sync(&self, _fd: Fd, _h: SyncMode) -> Result<(), IoError> {
        Err(rt::sys::io(IoKind::Invalid, ""))
    }
    fn lock(&self, _fd: Fd, _h: FlockMode) -> Result<(), IoError> {
        Err(rt::sys::io(IoKind::Invalid, ""))
    }
    fn size(&self, _fd: Fd) -> Result<u64, IoError> {
        Err(rt::sys::io(IoKind::Invalid, ""))
    }
    fn read_at(&self, _fd: Fd, _at: u64, _len: u64, _into: &mut Bytes) -> Result<u64, IoError> {
        Err(rt::sys::io(IoKind::Invalid, ""))
    }
    fn write_at(&self, _fd: Fd, _at: u64, _bytes: &[u8]) -> Result<u64, IoError> {
        Err(rt::sys::io(IoKind::Invalid, ""))
    }
    fn truncate(&self, _fd: Fd, _len: u64) -> Result<(), IoError> {
        Err(rt::sys::io(IoKind::Invalid, ""))
    }
    fn temp_seed(&self, _leaf: &str) -> (i32, u64) {
        (0, 0)
    }
    fn copy_file_with(&self, _from: &str, _to: &str, _opts: CopyOptions) -> Result<u64, IoError> {
        Err(rt::sys::io(IoKind::Invalid, ""))
    }
    fn native_fd(&self, _fd: Fd) -> Option<NativeFileFd> {
        None
    }
    fn close(&self, fd: Fd) -> Result<(), IoError> {
        let _ = rt::os::into_raw(fd);
        Err(rt::sys::io(IoKind::Other(5), "close"))
    }
    fn open_mode_os(&self, _p: &OsPath, _h: OpenHow, _m: u32) -> Result<Fd, IoError> {
        Ok(rt::os::from_raw(7))
    }
    fn read_into_os(&self, _p: &OsPath, _into: &mut Bytes) -> Result<(), IoError> {
        Err(rt::sys::io(IoKind::Invalid, ""))
    }
    fn write_os(&self, _p: &OsPath, _b: &Vec<u8>) -> Result<(), IoError> {
        Err(rt::sys::io(IoKind::Invalid, ""))
    }
    fn stat_os(&self, _p: &OsPath) -> Result<Stat, IoError> {
        Err(rt::sys::io(IoKind::Invalid, ""))
    }
    fn stat_follow_os(&self, _p: &OsPath) -> Result<Stat, IoError> {
        Err(rt::sys::io(IoKind::Invalid, ""))
    }
    fn exists_os(&self, _p: &OsPath) -> Result<bool, IoError> {
        Ok(false)
    }
    fn remove_os(&self, _p: &OsPath) -> Result<(), IoError> {
        Err(rt::sys::io(IoKind::Invalid, ""))
    }
    fn rename_os(&self, _f: &OsPath, _t: &OsPath) -> Result<(), IoError> {
        Err(rt::sys::io(IoKind::Invalid, ""))
    }
    fn link_os(&self, _f: &OsPath, _t: &OsPath) -> Result<(), IoError> {
        Err(rt::sys::io(IoKind::Invalid, ""))
    }
    fn create_dir_mode_os(&self, _p: &OsPath, _m: u32) -> Result<(), IoError> {
        Err(rt::sys::io(IoKind::Invalid, ""))
    }
    fn sync_dir_os(&self, _d: &OsPath) -> Result<(), IoError> {
        Err(rt::sys::io(IoKind::Invalid, ""))
    }
    fn mmap_ro_os(&self, _p: &OsPath) -> Result<ReadMap, IoError> {
        Err(rt::sys::io(IoKind::Invalid, ""))
    }
    fn mmap_ro_fd(&self, _fd: Fd) -> Result<ReadMap, IoError> {
        Err(rt::sys::io(IoKind::Invalid, ""))
    }
    fn mmap_shm_ro_fd(&self, _fd: Fd) -> Result<SharedReadMap, IoError> {
        Err(rt::sys::io(IoKind::Invalid, ""))
    }
}

// std/sys_host_tests.blood
#[cfg(test)]
#[cfg(test)]
pub struct PosixFakeEnv;
#[cfg(test)]
impl PosixFakeEnv {
    pub fn provide() -> rt::service::Provided {
        ENV.provide_fixed(&(&Self as &dyn Env))
    }
}
#[cfg(test)]
impl Env for PosixFakeEnv {
    fn var(&self, _name: &str) -> Option<Str> {
        None
    }
    fn var_bytes(&self, _name: &str) -> Option<Bytes> {
        None
    }
    fn vars_bytes(&self) -> Vec<EnvEntryBytes> {
        Vec::new()
    }
    fn arg(&self, _i: u64) -> Option<Str> {
        None
    }
    fn arg_bytes(&self, _i: u64) -> Option<Bytes> {
        None
    }
    fn hostname(&self) -> Result<Str, IoError> {
        Ok(Str::lit("posix-fake"))
    }
}

// std/sys_host_tests.blood
#[cfg(test)]
#[cfg(test)]
pub struct WinFakeEnv;
#[cfg(test)]
impl WinFakeEnv {
    pub fn provide() -> rt::service::Provided {
        ENV.provide_fixed(&(&Self as &dyn Env))
    }
}
#[cfg(test)]
impl Env for WinFakeEnv {
    fn var(&self, name: &str) -> Option<Str> {
        rt::sys_host_tests::host_test_win_env_map().get(name)
    }
    fn var_bytes(&self, name: &str) -> Option<Bytes> {
        rt::sys_host_tests::host_test_win_env_map().get_bytes(name)
    }
    fn vars_bytes(&self) -> Vec<EnvEntryBytes> {
        rt::sys_host_tests::host_test_win_env_map().entries_bytes()
    }
    fn arg(&self, _i: u64) -> Option<Str> {
        None
    }
    fn arg_bytes(&self, _i: u64) -> Option<Bytes> {
        None
    }
    fn hostname(&self) -> Result<Str, IoError> {
        Ok(Str::lit("win-fake"))
    }
}

// std/sys_host_tests.blood
#[cfg(test)]
#[cfg(test)]
pub struct StdinDir;
#[cfg(test)]
impl StdinDir {
    pub fn provide() -> rt::service::Provided {
        STDIN_FIXTURE.provide_fixed(&(&Self as &dyn StdinFixture))
    }
}
#[cfg(test)]
impl StdinFixture for StdinDir {
    fn meta(&self) -> Option<Stat> {
        Some(Stat {
            kind: FileKind::Dir,
            len: 128,
            modified: Timestamp { ns: 123 },
            inode: 79,
            inode_hi: 0,
            mode: 0,
            dev: 0,
            changed: Timestamp { ns: 0 },
            nlink: 0,
        })
    }
}

// std/sys_host_tests.blood
#[cfg(test)]
#[cfg(test)]
pub struct StdinFile;
#[cfg(test)]
impl StdinFile {
    pub fn provide() -> rt::service::Provided {
        STDIN_FIXTURE.provide_fixed(&(&Self as &dyn StdinFixture))
    }
}
#[cfg(test)]
impl StdinFixture for StdinFile {
    fn meta(&self) -> Option<Stat> {
        Some(Stat {
            kind: FileKind::File,
            len: 4096,
            modified: Timestamp { ns: 123 },
            inode: 77,
            inode_hi: 0,
            mode: 0,
            dev: 0,
            changed: Timestamp { ns: 0 },
            nlink: 0,
        })
    }
}

// std/sys_host_tests.blood
#[cfg(test)]
#[cfg(test)]
pub struct StdinPipe;
#[cfg(test)]
impl StdinPipe {
    pub fn provide() -> rt::service::Provided {
        STDIN_FIXTURE.provide_fixed(&(&Self as &dyn StdinFixture))
    }
}
#[cfg(test)]
impl StdinFixture for StdinPipe {
    fn meta(&self) -> Option<Stat> {
        Some(Stat {
            kind: FileKind::Other,
            len: 4096,
            modified: Timestamp { ns: 123 },
            inode: 78,
            inode_hi: 0,
            mode: 0,
            dev: 0,
            changed: Timestamp { ns: 0 },
            nlink: 0,
        })
    }
}

// std/sys_host_tests.blood
#[cfg(test)]
#[cfg(test)]
pub struct WhichFsTapeMem {
    state: std::sync::Arc<rt::sync::Mutex<Vec<WhichEntry>>>,
}
#[cfg(test)]
impl WhichFsTapeMem {
    pub fn provide() -> rt::service::Provided {
        let state = std::sync::Arc::new(rt::sync::Mutex::new(Vec::new()));
        let layer = std::sync::Arc::new(Self { state });
        WHICH_FS_TAPE.provide(layer)
    }
}
#[cfg(test)]
impl WhichFsTape for WhichFsTapeMem {
    fn add(&self, path: &str, kind: FileKind, mode: u16, target: &str) {
        (|v: &mut Vec<WhichEntry>| {
            v.push(WhichEntry {
                path: rt::owned(&path),
                kind,
                mode,
                target: rt::owned(&target),
            })
        })(&mut *self.state.lock());
    }
    fn stat(&self, path: &str) -> Result<Stat, IoError> {
        let mut hit: Option<Stat> = None;
        (|v: &mut Vec<WhichEntry>| -> () {
            for i in 0u64..v.len() as u64 {
                if v[i as usize].path == *path {
                    hit = Some(Stat {
                        kind: v[i as usize].kind,
                        len: 16,
                        modified: Timestamp { ns: 0 },
                        inode: i + 1,
                        mode: v[i as usize].mode,
                        inode_hi: 0,
                        dev: 0,
                        changed: Timestamp { ns: 0 },
                        nlink: 0,
                    });
                    break;
                }
            }
        })(&mut *self.state.lock());
        match hit {
            Some(value) => Ok(value),
            None => Err(rt::sys::io(IoKind::NotFound, path)),
        }
    }
    fn resolve(&self, path: &str) -> Result<Str, IoError> {
        let mut hit: Option<Str> = None;
        (|v: &mut Vec<WhichEntry>| -> () {
            for i in 0u64..v.len() as u64 {
                if v[i as usize].path == *path {
                    hit = Some(if !v[i as usize].target.is_empty() {
                        v[i as usize].target.clone()
                    } else {
                        v[i as usize].path.clone()
                    });
                    break;
                }
            }
        })(&mut *self.state.lock());
        match hit {
            Some(value) => Ok(value),
            None => Err(rt::sys::io(IoKind::NotFound, path)),
        }
    }
}

// std/sys_host_tests.blood
#[cfg(test)]
#[cfg(test)]
pub struct WhichStubFs;
#[cfg(test)]
impl WhichStubFs {
    pub fn provide() -> rt::service::Provided {
        FS.provide_fixed(&(&Self as &dyn Fs))
    }
}
#[cfg(test)]
impl Fs for WhichStubFs {
    fn read(&self, path: &str) -> Result<Vec<u8>, IoError> {
        Err(rt::sys::io(IoKind::NotFound, path))
    }
    fn read_into(&self, path: &str, into: &mut Bytes) -> Result<(), IoError> {
        let _ = into;
        Err(rt::sys::io(IoKind::NotFound, path))
    }
    fn read_text(&self, path: &str) -> Result<Str, rt::OneOf2<IoError, Malformed>> {
        Err(rt::OneOf2::A(rt::sys::io(IoKind::NotFound, path)))
    }
    fn write(&self, path: &str, bytes: &Vec<u8>) -> Result<(), IoError> {
        let _ = bytes;
        Err(rt::sys::io(IoKind::Denied, path))
    }
    fn list(&self, dir: &str) -> Result<Vec<DirEntry>, IoError> {
        Err(rt::sys::io(IoKind::NotFound, dir))
    }
    fn stat(&self, path: &str) -> Result<Stat, IoError> {
        rt::which_fs_tape::stat(path)
    }
    fn stat_fd(&self, fd: Fd) -> Result<Stat, IoError> {
        let _ = fd;
        Err(rt::sys::io(IoKind::Invalid, ""))
    }
    fn remove(&self, path: &str) -> Result<(), IoError> {
        Err(rt::sys::io(IoKind::Denied, path))
    }
    fn rename(&self, from: &str, to: &str) -> Result<(), IoError> {
        let _ = to;
        Err(rt::sys::io(IoKind::Denied, from))
    }
    fn create_dir_mode(&self, path: &str, mode: u32) -> Result<(), IoError> {
        let _ = mode;
        Err(rt::sys::io(IoKind::Denied, path))
    }
    fn read_link(&self, path: &str) -> Result<Str, IoError> {
        Err(rt::sys::io(IoKind::Invalid, path))
    }
    fn resolve(&self, path: &str) -> Result<Str, IoError> {
        rt::which_fs_tape::resolve(path)
    }
    fn exists(&self, path: &str) -> Result<bool, IoError> {
        Ok(rt::which_fs_tape::stat(path).is_ok())
    }
    fn make_dir_all(&self, path: &str) -> Result<(), IoError> {
        Err(rt::sys::io(IoKind::Denied, path))
    }
    fn remove_tree(&self, path: &str) -> Result<(), IoError> {
        Err(rt::sys::io(IoKind::Denied, path))
    }
    fn open(&self, path: &str, how: OpenHow) -> Result<Fd, IoError> {
        let _ = how;
        Err(rt::sys::io(IoKind::Denied, path))
    }
    fn read_some(&self, fd: Fd, into: &mut Bytes) -> Result<u64, IoError> {
        let _ = fd;
        let _ = into;
        Err(rt::sys::io(IoKind::Invalid, ""))
    }
    fn write_all(&self, fd: Fd, bytes: &[u8]) -> Result<(), IoError> {
        let _ = fd;
        let _ = bytes;
        Err(rt::sys::io(IoKind::Invalid, ""))
    }
    fn sync(&self, fd: Fd, how: SyncMode) -> Result<(), IoError> {
        let _ = fd;
        let _ = how;
        Err(rt::sys::io(IoKind::Invalid, ""))
    }
    fn lock(&self, fd: Fd, how: FlockMode) -> Result<(), IoError> {
        let _ = fd;
        let _ = how;
        Err(rt::sys::io(IoKind::Invalid, ""))
    }
    fn size(&self, fd: Fd) -> Result<u64, IoError> {
        let _ = fd;
        Err(rt::sys::io(IoKind::Invalid, ""))
    }
    fn read_at(&self, fd: Fd, at: u64, len: u64, into: &mut Bytes) -> Result<u64, IoError> {
        let _ = fd;
        let _ = at;
        let _ = len;
        let _ = into;
        Err(rt::sys::io(IoKind::Invalid, ""))
    }
    fn write_at(&self, fd: Fd, at: u64, bytes: &[u8]) -> Result<u64, IoError> {
        let _ = fd;
        let _ = at;
        let _ = bytes;
        Err(rt::sys::io(IoKind::Invalid, ""))
    }
    fn truncate(&self, fd: Fd, len: u64) -> Result<(), IoError> {
        let _ = fd;
        let _ = len;
        Err(rt::sys::io(IoKind::Invalid, ""))
    }
    fn temp_seed(&self, leaf: &str) -> (i32, u64) {
        let _ = leaf;
        (0, 0)
    }
    fn copy_file_with(&self, from: &str, to: &str, opts: CopyOptions) -> Result<u64, IoError> {
        let _ = to;
        let _ = opts;
        Err(rt::sys::io(IoKind::Denied, from))
    }
    fn native_fd(&self, _fd: Fd) -> Option<NativeFileFd> {
        None
    }
    fn close(&self, fd: Fd) -> Result<(), IoError> {
        let _ = rt::os::into_raw(fd);
        Ok(())
    }
    fn open_mode_os(&self, path: &OsPath, _how: OpenHow, _mode: u32) -> Result<Fd, IoError> {
        Err(rt::sys::io(IoKind::Denied, &path.display_safe()))
    }
    fn read_into_os(&self, path: &OsPath, _into: &mut Bytes) -> Result<(), IoError> {
        Err(rt::sys::io(IoKind::NotFound, &path.display_safe()))
    }
    fn write_os(&self, path: &OsPath, _bytes: &Vec<u8>) -> Result<(), IoError> {
        Err(rt::sys::io(IoKind::Denied, &path.display_safe()))
    }
    fn stat_os(&self, path: &OsPath) -> Result<Stat, IoError> {
        rt::which_fs_tape::stat(&rt::sys::os_path_vkey(path)?)
    }
    fn stat_follow_os(&self, path: &OsPath) -> Result<Stat, IoError> {
        rt::which_fs_tape::stat(&rt::which_fs_tape::resolve(&rt::sys::os_path_vkey(path)?)?)
    }
    fn exists_os(&self, path: &OsPath) -> Result<bool, IoError> {
        Ok(rt::which_fs_tape::stat(&rt::sys::os_path_vkey(path)?).is_ok())
    }
    fn remove_os(&self, path: &OsPath) -> Result<(), IoError> {
        Err(rt::sys::io(IoKind::Denied, &path.display_safe()))
    }
    fn rename_os(&self, from: &OsPath, _to: &OsPath) -> Result<(), IoError> {
        Err(rt::sys::io(IoKind::Denied, &from.display_safe()))
    }
    fn link_os(&self, _from: &OsPath, to: &OsPath) -> Result<(), IoError> {
        Err(rt::sys::io(IoKind::Denied, &to.display_safe()))
    }
    fn create_dir_mode_os(&self, path: &OsPath, _mode: u32) -> Result<(), IoError> {
        Err(rt::sys::io(IoKind::Denied, &path.display_safe()))
    }
    fn sync_dir_os(&self, dir: &OsPath) -> Result<(), IoError> {
        Err(rt::sys::io(IoKind::Denied, &dir.display_safe()))
    }
    fn mmap_ro_os(&self, path: &OsPath) -> Result<ReadMap, IoError> {
        Err(rt::sys::io(IoKind::NotFound, &path.display_safe()))
    }
    fn mmap_ro_fd(&self, _fd: Fd) -> Result<ReadMap, IoError> {
        Err(rt::sys::io(IoKind::Invalid, ""))
    }
    fn mmap_shm_ro_fd(&self, _fd: Fd) -> Result<SharedReadMap, IoError> {
        Err(rt::sys::io(IoKind::Invalid, ""))
    }
}

// std/sys_host_tests.blood
#[cfg(test)]
/// `Stdio` layer whose `write_err_bytes` always fails with `EPIPE` to test prompt-write failure.
#[cfg(test)]
pub struct ErrWriteFailStdio;
#[cfg(test)]
impl ErrWriteFailStdio {
    pub fn provide() -> rt::service::Provided {
        STDIO.provide_fixed(&(&Self as &dyn Stdio))
    }
}
#[cfg(test)]
impl Stdio for ErrWriteFailStdio {
    fn read_in(&self, _into: &mut Bytes) -> Result<u64, IoError> {
        Ok(0)
    }
    fn write_out(&self, _bytes: &[u8]) -> Result<(), IoError> {
        Ok(())
    }
    fn write_err_bytes(&self, _bytes: &[u8]) -> Result<(), IoError> {
        Err(rt::sys::io_of(libc::EPIPE, "<stderr>"))
    }
    fn eprintln(&self, _s: &str) {}
    fn is_tty(&self, _fd: i32) -> bool {
        true
    }
}

// std/sys_host_tests.blood
#[cfg(test)]
#[cfg(test)]
pub struct MockTty {
    state: std::sync::Arc<rt::sync::Mutex<MockTtyState>>,
}
#[cfg(test)]
impl MockTty {
    pub fn provide() -> (rt::service::Provided, rt::service::Provided) {
        let state = rt::sys_host_tests::mock_tty_init_state();
        let layer = std::sync::Arc::new(Self { state });
        let guard_0 = TTY.provide(layer.clone());
        let guard_1 = MOCK_TTY_CONTROL.provide(layer);
        (guard_1, guard_0)
    }
}
#[cfg(test)]
impl Tty for MockTty {
    fn winsize(&self, _fd: Fd) -> Result<Winsize, IoError> {
        Ok(Winsize {
            rows: 24,
            cols: 80,
            x_pixels: 0,
            y_pixels: 0,
        })
    }
    fn raw_mode(&self, fd: Fd) -> Result<TtyMode, IoError> {
        let res: Result<TtyMode, i32> = (|st: &mut MockTtyState| -> Result<TtyMode, i32> {
            st.raw_calls = st.raw_calls + 1;
            st.last_raw_fd = fd.raw;
            match st.fail_raw {
                Some(code) => Err(code),
                None => Ok(st.saved_mode),
            }
        })(&mut *self.state.lock());
        match res {
            Ok(m) => Ok(m),
            Err(code) => Err(rt::sys::io_of(code, "")),
        }
    }
    fn restore(&self, fd: Fd, mode: TtyMode) -> Result<(), IoError> {
        let err: Option<i32> = (|st: &mut MockTtyState| -> Option<i32> {
            st.restore_calls = st.restore_calls + 1;
            st.last_restore_fd = fd.raw;
            st.restored_mode = mode;
            st.fail_restore
        })(&mut *self.state.lock());
        if let Some(code) = err {
            return Err(rt::sys::io_of(code, ""));
        };
        Ok(())
    }
}
#[cfg(test)]
impl MockTtyControl for MockTty {
    fn reset(&self) {
        (|st: &mut MockTtyState| -> () {
            st.raw_calls = 0;
            st.restore_calls = 0;
            st.last_raw_fd = -1;
            st.last_restore_fd = -1;
            st.saved_mode = rt::sys_host_tests::mock_tty_default_mode();
            st.restored_mode = rt::sys_host_tests::mock_tty_zero_mode();
            st.fail_raw = None;
            st.fail_restore = None;
        })(&mut *self.state.lock());
    }
    fn set_fail_raw(&self, code: Option<i32>) {
        (|st: &mut MockTtyState| -> () {
            st.fail_raw = code;
        })(&mut *self.state.lock());
    }
    fn set_fail_restore(&self, code: Option<i32>) {
        (|st: &mut MockTtyState| -> () {
            st.fail_restore = code;
        })(&mut *self.state.lock());
    }
    fn set_saved(&self, mode: TtyMode) {
        (|st: &mut MockTtyState| -> () {
            st.saved_mode = mode;
        })(&mut *self.state.lock());
    }
    fn snapshot(&self) -> MockTtyState {
        (|st: &mut MockTtyState| MockTtyState {
            raw_calls: st.raw_calls,
            restore_calls: st.restore_calls,
            last_raw_fd: st.last_raw_fd,
            last_restore_fd: st.last_restore_fd,
            saved_mode: st.saved_mode,
            restored_mode: st.restored_mode,
            fail_raw: st.fail_raw,
            fail_restore: st.fail_restore,
        })(&mut *self.state.lock())
    }
}

// std/sys_host_tests.blood
#[cfg(test)]
#[cfg(test)]
pub struct StepStdio {
    state: std::sync::Arc<rt::sync::Mutex<StepStdioState>>,
}
#[cfg(test)]
impl StepStdio {
    pub fn provide() -> (rt::service::Provided, rt::service::Provided) {
        let state = rt::sys_host_tests::step_stdio_init();
        let layer = std::sync::Arc::new(Self { state });
        let guard_0 = STDIO.provide(layer.clone());
        let guard_1 = STEP_STDIO_CONTROL.provide(layer);
        (guard_1, guard_0)
    }
}
#[cfg(test)]
impl Stdio for StepStdio {
    fn read_in(&self, into: &mut Bytes) -> Result<u64, IoError> {
        let got: Result<Option<u8>, i32> = (|st: &mut StepStdioState| -> Result<Option<u8>, i32> {
            if let Some(code) = st.fail_code
                && st.pos >= st.fail_at
            {
                return Err(code);
            }
            if st.pos >= st.data.len() as u64 {
                return Ok(None);
            }
            let b: u8 = (&st.data)[st.pos as usize];
            st.pos = st.pos + 1;
            Ok(Some(b))
        })(&mut *self.state.lock());
        match got {
            Err(code) => Err(rt::sys::io_of(code, "<stdin>")),
            Ok(None) => Ok(0),
            Ok(Some(b)) => {
                rt::push_byte(into, b);
                Ok(1)
            }
        }
    }
    fn write_out(&self, _bytes: &[u8]) -> Result<(), IoError> {
        Ok(())
    }
    fn write_err_bytes(&self, _bytes: &[u8]) -> Result<(), IoError> {
        Ok(())
    }
    fn eprintln(&self, _s: &str) {}
    fn is_tty(&self, _fd: i32) -> bool {
        true
    }
}
#[cfg(test)]
impl StepStdioControl for StepStdio {
    fn feed(&self, bytes: &[u8]) {
        (|st: &mut StepStdioState| -> () {
            st.data.clear();
            rt::push_bytes(&mut st.data, bytes);
            st.pos = 0;
            st.fail_code = None;
        })(&mut *self.state.lock());
    }
    fn fail_with(&self, at: u64, code: i32) {
        (|st: &mut StepStdioState| -> () {
            st.fail_at = at;
            st.fail_code = Some(code);
        })(&mut *self.state.lock());
    }
    fn reads_pos(&self) -> u64 {
        (|st: &mut StepStdioState| st.pos)(&mut *self.state.lock())
    }
}

// std/sys_host_tests.blood
#[cfg(test)]
#[cfg(test)]
pub struct NewlineFailStdio {
    state: std::sync::Arc<rt::sync::Mutex<NewlineFailStdioState>>,
}
#[cfg(test)]
impl NewlineFailStdio {
    pub fn provide() -> (rt::service::Provided, rt::service::Provided) {
        let state = rt::sys_host_tests::newline_fail_init();
        let layer = std::sync::Arc::new(Self { state });
        let guard_0 = STDIO.provide(layer.clone());
        let guard_1 = NEWLINE_FAIL_STDIO_CONTROL.provide(layer);
        (guard_1, guard_0)
    }
}
#[cfg(test)]
impl Stdio for NewlineFailStdio {
    fn read_in(&self, into: &mut Bytes) -> Result<u64, IoError> {
        let out: Vec<u8> = (|st: &mut NewlineFailStdioState| -> Vec<u8> {
            let mut v: Vec<u8> = Vec::new();
            if !st.sent {
                st.sent = true;
                for &b in (&st.data).iter() {
                    v.push(b);
                }
            }
            v
        })(&mut *self.state.lock());
        if out.is_empty() {
            return Ok(0);
        }
        rt::push_bytes(into, &out);
        Ok(out.len() as u64)
    }
    fn write_out(&self, _bytes: &[u8]) -> Result<(), IoError> {
        Ok(())
    }
    fn write_err_bytes(&self, _bytes: &[u8]) -> Result<(), IoError> {
        let n: u64 = (|st: &mut NewlineFailStdioState| -> u64 {
            st.err_writes = st.err_writes + 1;
            st.err_writes
        })(&mut *self.state.lock());
        if n >= 2 {
            return Err(rt::sys::io_of(libc::EPIPE, "<stderr>"));
        };
        Ok(())
    }
    fn eprintln(&self, _s: &str) {}
    fn is_tty(&self, _fd: i32) -> bool {
        true
    }
}
#[cfg(test)]
impl NewlineFailStdioControl for NewlineFailStdio {
    fn feed(&self, bytes: &[u8]) {
        (|st: &mut NewlineFailStdioState| -> () {
            st.data.clear();
            rt::push_bytes(&mut st.data, bytes);
            st.sent = false;
            st.err_writes = 0;
        })(&mut *self.state.lock());
    }
    fn err_write_count(&self) -> u64 {
        (|st: &mut NewlineFailStdioState| st.err_writes)(&mut *self.state.lock())
    }
}

// std/sys_host_tests.blood
#[cfg(test)]
#[cfg(test)]
pub struct TtyTestPtyStdio {
    state: std::sync::Arc<rt::sync::Mutex<TtyTestTtyTestPtyStdioState>>,
}
#[cfg(test)]
impl TtyTestPtyStdio {
    pub fn provide() -> (rt::service::Provided, rt::service::Provided) {
        let state = rt::tty_test_pty_stdio_init();
        let layer = std::sync::Arc::new(Self { state });
        let guard_0 = STDIO.provide(layer.clone());
        let guard_1 = TTY_TEST_TTY_TEST_PTY_STDIO_CONTROL.provide(layer);
        (guard_1, guard_0)
    }
}
#[cfg(test)]
impl Stdio for TtyTestPtyStdio {
    fn read_in(&self, into: &mut Bytes) -> Result<u64, IoError> {
        let sfd: i32 = (|st: &mut TtyTestTtyTestPtyStdioState| st.slave)(&mut *self.state.lock());
        let mut buf: [u8; 64] = [0u8; 64];
        let n: i64 = match rt::raw::os::libc::read(sfd, &mut buf) {
            Ok(v) => v,
            Err(Errno { code }) => return Err(rt::sys::io_of(code, "<pty>")),
        };
        if n <= 0 {
            return Ok(0);
        }
        let got: u64 = n as u64;
        rt::push_bytes(into, &buf[..got as usize]);
        Ok(got)
    }
    fn write_out(&self, _bytes: &[u8]) -> Result<(), IoError> {
        Ok(())
    }
    fn write_err_bytes(&self, bytes: &[u8]) -> Result<(), IoError> {
        let to_send: Option<(i32, Vec<u8>)> =
            (|st: &mut TtyTestTtyTestPtyStdioState| -> Option<(i32, Vec<u8>)> {
                rt::push_bytes(&mut st.stderr_buf, bytes);
                if !st.injected && st.master >= 0 && !st.payload.is_empty() {
                    st.injected = true;
                    {
                        let mut cp: Vec<u8> = Vec::new();
                        for &b in (&st.payload).iter() {
                            cp.push(b);
                        }
                        Some((st.master, cp))
                    }
                } else {
                    None
                }
            })(&mut *self.state.lock());
        if let Some((mfd, data)) = &to_send {
            match rt::os::write_raw_all(*mfd, data) {
                Ok(()) => {}
                Err(Errno { code }) => return Err(rt::sys::io_of(code, "<pty>")),
            };
        };
        Ok(())
    }
    fn eprintln(&self, _s: &str) {}
    fn is_tty(&self, _fd: i32) -> bool {
        true
    }
}
#[cfg(test)]
impl TtyTestTtyTestPtyStdioControl for TtyTestPtyStdio {
    fn setup(&self, master: i32, slave: i32, payload: &[u8]) {
        (|st: &mut TtyTestTtyTestPtyStdioState| -> () {
            st.master = master;
            st.slave = slave;
            st.injected = false;
            st.payload.clear();
            rt::push_bytes(&mut st.payload, payload);
            st.stderr_buf.clear();
        })(&mut *self.state.lock());
    }
    fn stderr_text(&self) -> Result<Str, Malformed> {
        let raw: Vec<u8> = (|st: &mut TtyTestTtyTestPtyStdioState| -> Vec<u8> {
            let mut cp: Vec<u8> = Vec::new();
            for &b in (&st.stderr_buf).iter() {
                cp.push(b);
            }
            cp
        })(&mut *self.state.lock());
        bytes_to_str(&raw)
    }
}

// std/sys_host_tests.blood
#[cfg(test)]
#[cfg(test)]
pub struct TtyTestRawErrStdio {
    state: std::sync::Arc<rt::sync::Mutex<RawErrFdState>>,
}
#[cfg(test)]
impl TtyTestRawErrStdio {
    pub fn provide() -> (rt::service::Provided, rt::service::Provided) {
        let state = rt::raw_err_fd_init();
        let layer = std::sync::Arc::new(Self { state });
        let guard_0 = STDIO.provide(layer.clone());
        let guard_1 = RAW_ERR_FD_CONTROL.provide(layer);
        (guard_1, guard_0)
    }
}
#[cfg(test)]
impl Stdio for TtyTestRawErrStdio {
    fn read_in(&self, _into: &mut Bytes) -> Result<u64, IoError> {
        Ok(0)
    }
    fn write_out(&self, _bytes: &[u8]) -> Result<(), IoError> {
        Ok(())
    }
    fn write_err_bytes(&self, bytes: &[u8]) -> Result<(), IoError> {
        if !cfg!(target_os = "linux") {
            return Err(rt::sys::io_of(libc::ENOSYS, "<stderr>"));
        }
        let fd: i32 = (|st: &mut RawErrFdState| st.fd)(&mut *self.state.lock());
        match rt::os::write_raw_all(fd, bytes) {
            Ok(()) => {}
            Err(Errno { code }) => return Err(rt::sys::io_of(code, "<stderr>")),
        };
        Ok(())
    }
    fn eprintln(&self, _s: &str) {}
    fn is_tty(&self, _fd: i32) -> bool {
        true
    }
    fn write_err_bytes_no_sigpipe(&self, bytes: &[u8]) -> Result<(), IoError> {
        if !cfg!(target_os = "linux") {
            return Err(rt::sys::io_of(libc::ENOSYS, "<stderr>"));
        }
        let fd: i32 = (|st: &mut RawErrFdState| st.fd)(&mut *self.state.lock());
        rt::linux_write_fd_no_sigpipe(fd, "<stderr>", bytes)
    }
}
#[cfg(test)]
impl RawErrFdControl for TtyTestRawErrStdio {
    fn set_fd(&self, fd: i32) {
        (|st: &mut RawErrFdState| -> () {
            st.fd = fd;
        })(&mut *self.state.lock());
    }
}

// std/sys_host_tests.blood
#[cfg(test)]
#[cfg(test)]
pub struct ForwardReadInMaxStdio;
#[cfg(test)]
impl ForwardReadInMaxStdio {
    pub fn provide() -> rt::service::Provided {
        STDIO.provide_fixed(&(&Self as &dyn Stdio))
    }
}
#[cfg(test)]
impl Stdio for ForwardReadInMaxStdio {
    /// Reads once from standard input onto the end of `into`: how many bytes landed, `0` at end
    /// of input. A failure names `"<stdin>"`.
    fn read_in(&self, into: &mut Bytes) -> Result<u64, IoError> {
        rt::sys::stdio::read_in(into)
    }
    /// Writes all of `bytes` to standard output. A failure names `"<stdout>"`.
    fn write_out(&self, bytes: &[u8]) -> Result<(), IoError> {
        rt::sys::stdio::write_out(bytes)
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
    fn eprintln(&self, s: &str) {
        rt::sys::stdio::eprintln(s)
    }
    fn is_tty(&self, _fd: i32) -> bool {
        false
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
    /// open file description (fd `1`) under `SIG_TBL_LOCK` (`RtRoot[ROOT_SIGNALS_TABLE]`),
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
    /// open file description (fd `2`) under `SIG_TBL_LOCK` (`RtRoot[ROOT_SIGNALS_TABLE]`),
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

// std/sys_host_tests.blood
#[cfg(test)]
/// Custom `Stdio` layer that intentionally omits `read_in_max` to verify the default `ENOTSUP`
/// contract; `read_in` fails `EIO` so a fallback to `read_in` would be visibly distinguishable.
#[cfg(test)]
pub struct NoReadInMaxStdio;
#[cfg(test)]
impl NoReadInMaxStdio {
    pub fn provide() -> rt::service::Provided {
        STDIO.provide_fixed(&(&Self as &dyn Stdio))
    }
}
#[cfg(test)]
impl Stdio for NoReadInMaxStdio {
    fn read_in(&self, _into: &mut Bytes) -> Result<u64, IoError> {
        Err(rt::sys::io_of(libc::EIO, "<stdin>"))
    }
    fn write_out(&self, _b: &[u8]) -> Result<(), IoError> {
        Ok(())
    }
    fn write_err_bytes(&self, _b: &[u8]) -> Result<(), IoError> {
        Ok(())
    }
    fn eprintln(&self, _s: &str) {}
    fn is_tty(&self, _fd: i32) -> bool {
        false
    }
}

// std/sys_host_tests.blood
#[cfg(test)]
#[cfg(test)]
pub struct PipeFdStdio {
    raw_fd: i32,
}
#[cfg(test)]
impl PipeFdStdio {
    pub fn provide(raw_fd: i32) -> rt::service::Provided {
        let layer = std::sync::Arc::new(Self { raw_fd });
        STDIO.provide(layer)
    }
}
#[cfg(test)]
impl Stdio for PipeFdStdio {
    fn read_in(&self, _into: &mut Bytes) -> Result<u64, IoError> {
        Err(rt::sys::io_of(libc::EIO, "<stdin>"))
    }
    fn write_out(&self, _b: &[u8]) -> Result<(), IoError> {
        Ok(())
    }
    fn write_err_bytes(&self, _b: &[u8]) -> Result<(), IoError> {
        Ok(())
    }
    fn eprintln(&self, _s: &str) {}
    fn is_tty(&self, _fd: i32) -> bool {
        false
    }
    fn read_in_max(&self, into: &mut Bytes, max_bytes: u64) -> Result<u64, IoError> {
        rt::sys_read_stdin_fd_max(self.raw_fd, into, max_bytes)
    }
}

// std/sys_host_tests.blood
#[cfg(test)]
#[cfg(test)]
pub struct OverPushStdio {
    return_zero: bool,
}
#[cfg(test)]
impl OverPushStdio {
    pub fn provide(return_zero: bool) -> rt::service::Provided {
        let layer = std::sync::Arc::new(Self { return_zero });
        STDIO.provide(layer)
    }
}
#[cfg(test)]
impl Stdio for OverPushStdio {
    fn read_in(&self, _into: &mut Bytes) -> Result<u64, IoError> {
        Ok(0)
    }
    fn write_out(&self, _b: &[u8]) -> Result<(), IoError> {
        Ok(())
    }
    fn write_err_bytes(&self, _b: &[u8]) -> Result<(), IoError> {
        Ok(())
    }
    fn eprintln(&self, _s: &str) {}
    fn is_tty(&self, _fd: i32) -> bool {
        false
    }
    fn read_in_max(&self, into: &mut Bytes, _max_bytes: u64) -> Result<u64, IoError> {
        let junk: Vec<u8> = vec![b'x'; 32];
        rt::push_bytes(into, &junk);
        if self.return_zero { Ok(0) } else { Ok(32) }
    }
}

// std/sys_host_tests.blood
#[cfg(test)]
#[cfg(test)]
pub struct RecordingStdio {
    state: std::sync::Arc<rt::sync::Mutex<RecordingStdioState>>,
}
#[cfg(test)]
impl RecordingStdio {
    pub fn provide() -> (rt::service::Provided, rt::service::Provided) {
        let state = std::sync::Arc::new(rt::sync::Mutex::new(rt::recording_stdio_empty()));
        let layer = std::sync::Arc::new(Self { state });
        let guard_0 = STDIO.provide(layer.clone());
        let guard_1 = RECORDING_STDIO_CONTROL.provide(layer);
        (guard_1, guard_0)
    }
}
#[cfg(test)]
impl Stdio for RecordingStdio {
    fn read_in(&self, _into: &mut Bytes) -> Result<u64, IoError> {
        Err(rt::sys::io_of(libc::EIO, "<stdin>"))
    }
    fn write_out(&self, _b: &[u8]) -> Result<(), IoError> {
        Ok(())
    }
    fn write_err_bytes(&self, _b: &[u8]) -> Result<(), IoError> {
        Ok(())
    }
    fn eprintln(&self, _s: &str) {}
    fn is_tty(&self, _fd: i32) -> bool {
        false
    }
    fn read_in_max(&self, into: &mut Bytes, max_bytes: u64) -> Result<u64, IoError> {
        Ok(rt::recording_stdio_read_max(&self.state, into, max_bytes))
    }
}
#[cfg(test)]
impl RecordingStdioControl for RecordingStdio {
    fn reset(&self, data: &[u8], chunk_cap: u64) {
        (|st: &mut RecordingStdioState| -> () {
            st.data = data.to_vec();
            st.pos = 0;
            st.chunk_cap = chunk_cap;
            st.pulled = 0;
            st.peak_cap = 0;
            st.max_ask = 0;
        })(&mut *self.state.lock());
    }
    fn left(&self) -> u64 {
        (|st: &mut RecordingStdioState| st.data.len() as u64 - st.pos)(&mut *self.state.lock())
    }
    fn pulled(&self) -> u64 {
        (|st: &mut RecordingStdioState| st.pulled)(&mut *self.state.lock())
    }
    fn peak_cap(&self) -> u64 {
        (|st: &mut RecordingStdioState| st.peak_cap)(&mut *self.state.lock())
    }
    fn max_ask(&self) -> u64 {
        (|st: &mut RecordingStdioState| st.max_ask)(&mut *self.state.lock())
    }
}

// std/sys_host_tests.blood
#[cfg(test)]
#[cfg(test)]
pub struct SimWinConsoleStdio {
    state: std::sync::Arc<rt::sync::Mutex<SimWinConsoleState>>,
}
#[cfg(test)]
impl SimWinConsoleStdio {
    pub fn provide() -> (rt::service::Provided, rt::service::Provided) {
        let state = std::sync::Arc::new(rt::sync::Mutex::new(rt::sim_win_console_empty()));
        let layer = std::sync::Arc::new(Self { state });
        let guard_0 = STDIO.provide(layer.clone());
        let guard_1 = SIM_WIN_CONSOLE_CONTROL.provide(layer);
        (guard_1, guard_0)
    }
}
#[cfg(test)]
impl Stdio for SimWinConsoleStdio {
    fn read_in(&self, into: &mut Bytes) -> Result<u64, IoError> {
        rt::sim_win_console_read_in(&self.state, into)
    }
    fn write_out(&self, _b: &[u8]) -> Result<(), IoError> {
        Ok(())
    }
    fn write_err_bytes(&self, _b: &[u8]) -> Result<(), IoError> {
        Ok(())
    }
    fn eprintln(&self, _s: &str) {}
    fn is_tty(&self, _fd: i32) -> bool {
        true
    }
    fn read_in_max(&self, into: &mut Bytes, max_bytes: u64) -> Result<u64, IoError> {
        rt::sim_win_console_read_in_max(&self.state, into, max_bytes)
    }
}
#[cfg(test)]
impl SimWinConsoleControl for SimWinConsoleStdio {
    fn reset(&self, units: &[u16], handle: u64) {
        (|st: &mut SimWinConsoleState| -> () {
            st.units = units.to_vec();
            st.pos = 0;
            st.handle = handle;
            st.spill = WinConsoleSpill {
                packed: 0,
                handle: 0,
            };
            st.reads = 0;
        })(&mut *self.state.lock());
    }
    fn reads(&self) -> u64 {
        (|st: &mut SimWinConsoleState| st.reads)(&mut *self.state.lock())
    }
}

// std/sys/color_tests.blood
#[cfg(test)]
#[cfg(test)]
pub struct EnvNone;
#[cfg(test)]
impl EnvNone {
    pub fn provide() -> rt::service::Provided {
        ENV.provide_fixed(&(&Self as &dyn Env))
    }
}
#[cfg(test)]
impl Env for EnvNone {
    fn var(&self, _name: &str) -> Option<Str> {
        None
    }
    fn var_bytes(&self, _name: &str) -> Option<Bytes> {
        None
    }
    fn vars_bytes(&self) -> Vec<EnvEntryBytes> {
        Vec::new()
    }
    fn arg(&self, i: u64) -> Option<Str> {
        if i == 0 { Some(Str::lit("one")) } else { None }
    }
    fn arg_bytes(&self, i: u64) -> Option<Bytes> {
        if i == 0 {
            let mut b: Bytes = Bytes::with_capacity(3);
            rt::push_bytes(&mut b, "one".as_bytes());
            Some(b)
        } else {
            None
        }
    }
    fn hostname(&self) -> Result<Str, IoError> {
        Ok(Str::lit("test"))
    }
}

// std/sys/color_tests.blood
#[cfg(test)]
#[cfg(test)]
pub struct StdioTty;
#[cfg(test)]
impl StdioTty {
    pub fn provide() -> rt::service::Provided {
        STDIO.provide_fixed(&(&Self as &dyn Stdio))
    }
}
#[cfg(test)]
impl Stdio for StdioTty {
    fn read_in(&self, into: &mut Bytes) -> Result<u64, IoError> {
        if !into.is_empty() {
            Ok(0)
        } else {
            rt::push_bytes(into, "hi\n".as_bytes());
            Ok(3)
        }
    }
    fn write_out(&self, _b: &[u8]) -> Result<(), IoError> {
        Ok(())
    }
    fn write_err_bytes(&self, _b: &[u8]) -> Result<(), IoError> {
        Ok(())
    }
    fn eprintln(&self, _s: &str) {}
    fn is_tty(&self, fd: i32) -> bool {
        fd == 1
    }
}

// std/sys/color_tests.blood
#[cfg(test)]
#[cfg(test)]
pub struct StdioStderrOnlyTty;
#[cfg(test)]
impl StdioStderrOnlyTty {
    pub fn provide() -> rt::service::Provided {
        STDIO.provide_fixed(&(&Self as &dyn Stdio))
    }
}
#[cfg(test)]
impl Stdio for StdioStderrOnlyTty {
    fn read_in(&self, _into: &mut Bytes) -> Result<u64, IoError> {
        Ok(0)
    }
    fn write_out(&self, _b: &[u8]) -> Result<(), IoError> {
        Ok(())
    }
    fn write_err_bytes(&self, _b: &[u8]) -> Result<(), IoError> {
        Ok(())
    }
    fn eprintln(&self, _s: &str) {}
    fn is_tty(&self, fd: i32) -> bool {
        fd == 2
    }
}

// std/sys/dns_tests.blood
#[cfg(test)]
#[cfg(test)]
pub struct StubTtyStdio;
#[cfg(test)]
impl StubTtyStdio {
    pub fn provide() -> rt::service::Provided {
        STDIO.provide_fixed(&(&Self as &dyn Stdio))
    }
}
#[cfg(test)]
impl Stdio for StubTtyStdio {
    fn read_in(&self, into: &mut Bytes) -> Result<u64, IoError> {
        let _ = into.len() as u64;
        Ok(0)
    }
    fn write_out(&self, bytes: &[u8]) -> Result<(), IoError> {
        let _ = bytes.len() as u64;
        Ok(())
    }
    fn write_err_bytes(&self, bytes: &[u8]) -> Result<(), IoError> {
        let _ = bytes.len() as u64;
        Ok(())
    }
    fn eprintln(&self, s: &str) {
        let _ = s.len() as u64;
    }
    fn is_tty(&self, fd: i32) -> bool {
        fd == 1
    }
}

// std/sys/fs_tests.blood
#[cfg(test)]
#[cfg(test)]
pub struct AtomicFaultCtrlLive {
    state: std::sync::Arc<rt::sync::Mutex<AtomicFaultCfg>>,
}
#[cfg(test)]
impl AtomicFaultCtrlLive {
    pub fn provide() -> rt::service::Provided {
        let state = std::sync::Arc::new(rt::sync::Mutex::new(rt::sys::fs_tests::fault_cfg(
            0, false, false, false,
        )));
        let layer = std::sync::Arc::new(Self { state });
        ATOMIC_FAULT_CTRL.provide(layer)
    }
}
#[cfg(test)]
impl AtomicFaultCtrl for AtomicFaultCtrlLive {
    fn reset(&self, cfg: AtomicFaultCfg) {
        (|s: &mut AtomicFaultCfg| -> () {
            *s = cfg;
        })(&mut *self.state.lock());
    }
    fn snapshot(&self) -> AtomicFaultCfg {
        (|s: &mut AtomicFaultCfg| *s)(&mut *self.state.lock())
    }
    fn on_open_new(&self) -> bool {
        (|s: &mut AtomicFaultCfg| -> bool {
            s.open_new_calls = s.open_new_calls + 1;
            if s.exists_left > 0 {
                s.exists_left = s.exists_left - 1;
                true
            } else {
                false
            }
        })(&mut *self.state.lock())
    }
    fn on_write(&self) -> bool {
        (|s: &mut AtomicFaultCfg| s.fail_write)(&mut *self.state.lock())
    }
    fn on_close(&self) -> bool {
        (|s: &mut AtomicFaultCfg| -> bool {
            s.close_calls = s.close_calls + 1;
            s.fail_close
        })(&mut *self.state.lock())
    }
    fn on_rename(&self) -> bool {
        (|s: &mut AtomicFaultCfg| -> bool {
            s.rename_calls = s.rename_calls + 1;
            if s.close_calls == 0 {
                s.rename_before_close = true;
            }
            s.fail_rename
        })(&mut *self.state.lock())
    }
    fn on_remove(&self) {
        (|s: &mut AtomicFaultCfg| -> () {
            s.remove_calls = s.remove_calls + 1;
        })(&mut *self.state.lock());
    }
    fn on_sync(&self, how: SyncMode) -> bool {
        (|s: &mut AtomicFaultCfg| -> bool {
            s.sync_calls += 1;
            s.last_sync_stable = matches!(how, SyncMode::Stable);
            s.fail_sync
        })(&mut *self.state.lock())
    }
    fn on_sync_dir(&self) -> bool {
        (|s: &mut AtomicFaultCfg| -> bool {
            s.sync_dir_calls += 1;
            s.fail_sync_dir
        })(&mut *self.state.lock())
    }
}

// std/sys/fs_tests.blood
#[cfg(test)]
#[cfg(test)]
pub struct AtomicFaultFs;
#[cfg(test)]
impl AtomicFaultFs {
    pub fn provide() -> rt::service::Provided {
        FS.provide_fixed(&(&Self as &dyn Fs))
    }
}
#[cfg(test)]
impl Fs for AtomicFaultFs {
    fn read(&self, path: &str) -> Result<Vec<u8>, IoError> {
        {
            let _layer_1 = rt::sys::SystemFs::provide();

            rt::sys::fs::read(path)
        }
    }
    fn read_into(&self, path: &str, into: &mut Bytes) -> Result<(), IoError> {
        {
            let _layer_2 = rt::sys::SystemFs::provide();

            rt::sys::fs::read_into(path, into)
        }
    }
    fn read_text(&self, path: &str) -> Result<Str, rt::OneOf2<IoError, Malformed>> {
        {
            let _layer_3 = rt::sys::SystemFs::provide();

            rt::sys::fs::read_text(path)
        }
    }
    fn write(&self, path: &str, bytes: &Vec<u8>) -> Result<(), IoError> {
        {
            let _layer_4 = rt::sys::SystemFs::provide();

            rt::sys::fs::write(path, bytes)
        }
    }
    fn list(&self, dir: &str) -> Result<Vec<DirEntry>, IoError> {
        {
            let _layer_5 = rt::sys::SystemFs::provide();

            rt::sys::fs::list(dir)
        }
    }
    fn stat(&self, path: &str) -> Result<Stat, IoError> {
        {
            let _layer_6 = rt::sys::SystemFs::provide();

            rt::sys::fs::stat(path)
        }
    }
    fn stat_fd(&self, fd: Fd) -> Result<Stat, IoError> {
        {
            let _layer_7 = rt::sys::SystemFs::provide();

            rt::sys::fs::stat_fd(fd)
        }
    }
    fn remove(&self, path: &str) -> Result<(), IoError> {
        rt::atomic_fault_ctrl::on_remove();
        {
            let _layer_8 = rt::sys::SystemFs::provide();

            rt::sys::fs::remove(path)
        }
    }
    fn rename(&self, from: &str, to: &str) -> Result<(), IoError> {
        if rt::atomic_fault_ctrl::on_rename() {
            return Err(rt::sys::io(IoKind::Denied, from));
        }
        {
            let _layer_9 = rt::sys::SystemFs::provide();

            rt::sys::fs::rename(from, to)
        }
    }
    fn create_dir_mode(&self, path: &str, mode: u32) -> Result<(), IoError> {
        {
            let _layer_10 = rt::sys::SystemFs::provide();

            rt::sys::fs::create_dir_mode(path, mode)
        }
    }
    fn read_link(&self, path: &str) -> Result<Str, IoError> {
        {
            let _layer_11 = rt::sys::SystemFs::provide();

            rt::sys::fs::read_link(path)
        }
    }
    fn resolve(&self, path: &str) -> Result<Str, IoError> {
        {
            let _layer_12 = rt::sys::SystemFs::provide();

            rt::sys::fs::resolve(path)
        }
    }
    fn exists(&self, path: &str) -> Result<bool, IoError> {
        {
            let _layer_13 = rt::sys::SystemFs::provide();

            rt::sys::fs::exists(path)
        }
    }
    fn make_dir_all(&self, path: &str) -> Result<(), IoError> {
        {
            let _layer_14 = rt::sys::SystemFs::provide();

            rt::sys::fs::make_dir_all(path)
        }
    }
    fn remove_tree(&self, path: &str) -> Result<(), IoError> {
        {
            let _layer_15 = rt::sys::SystemFs::provide();

            rt::sys::fs::remove_tree(path)
        }
    }
    fn open(&self, path: &str, how: OpenHow) -> Result<Fd, IoError> {
        if how == OpenHow::CreateNew && rt::atomic_fault_ctrl::on_open_new() {
            return Err(rt::sys::io(IoKind::Exists, path));
        }
        {
            let _layer_16 = rt::sys::SystemFs::provide();

            rt::sys::fs::open(path, how)
        }
    }
    fn read_some(&self, fd: Fd, into: &mut Bytes) -> Result<u64, IoError> {
        {
            let _layer_17 = rt::sys::SystemFs::provide();

            rt::sys::fs::read_some(fd, into)
        }
    }
    fn write_all(&self, fd: Fd, bytes: &[u8]) -> Result<(), IoError> {
        if rt::atomic_fault_ctrl::on_write() {
            return Err(rt::sys::io(IoKind::Other(5), ""));
        }
        {
            let _layer_18 = rt::sys::SystemFs::provide();

            rt::sys::fs::write_all(fd, bytes)
        }
    }
    fn sync(&self, fd: Fd, how: SyncMode) -> Result<(), IoError> {
        if rt::atomic_fault_ctrl::on_sync(how) {
            return Err(rt::sys::io(IoKind::Other(libc::EIO), ""));
        }
        {
            let _layer_19 = rt::sys::SystemFs::provide();

            rt::sys::fs::sync(fd, how)
        }
    }
    fn lock(&self, fd: Fd, how: FlockMode) -> Result<(), IoError> {
        {
            let _layer_20 = rt::sys::SystemFs::provide();

            rt::sys::fs::lock(fd, how)
        }
    }
    fn size(&self, fd: Fd) -> Result<u64, IoError> {
        {
            let _layer_21 = rt::sys::SystemFs::provide();

            rt::sys::fs::size(fd)
        }
    }
    fn read_at(&self, fd: Fd, at: u64, len: u64, into: &mut Bytes) -> Result<u64, IoError> {
        {
            let _layer_22 = rt::sys::SystemFs::provide();

            rt::sys::fs::read_at(fd, at, len, into)
        }
    }
    fn write_at(&self, fd: Fd, at: u64, bytes: &[u8]) -> Result<u64, IoError> {
        {
            let _layer_23 = rt::sys::SystemFs::provide();

            rt::sys::fs::write_at(fd, at, bytes)
        }
    }
    fn truncate(&self, fd: Fd, len: u64) -> Result<(), IoError> {
        {
            let _layer_24 = rt::sys::SystemFs::provide();

            rt::sys::fs::truncate(fd, len)
        }
    }
    fn temp_seed(&self, leaf: &str) -> (i32, u64) {
        {
            let _layer_25 = rt::sys::SystemFs::provide();

            rt::sys::fs::temp_seed(leaf)
        }
    }
    fn copy_file_with(&self, from: &str, to: &str, opts: CopyOptions) -> Result<u64, IoError> {
        if rt::atomic_fault_ctrl::on_write() {
            return Err(rt::sys::io(IoKind::Other(5), to));
        }
        if rt::atomic_fault_ctrl::on_close() {
            return Err(rt::sys::io(IoKind::Other(5), to));
        }
        if rt::atomic_fault_ctrl::on_rename() {
            return Err(rt::sys::io(IoKind::Denied, to));
        }
        {
            let _layer_26 = rt::sys::SystemFs::provide();

            rt::sys::fs::copy_file_with(from, to, opts)
        }
    }
    fn native_fd(&self, _fd: Fd) -> Option<NativeFileFd> {
        None
    }
    fn close(&self, fd: Fd) -> Result<(), IoError> {
        let deny: bool = rt::atomic_fault_ctrl::on_close();
        {
            let _layer_27 = rt::sys::SystemFs::provide();

            rt::sys::fs::close(fd)?;
        }
        if deny {
            return Err(rt::sys::io(IoKind::Other(5), ""));
        };
        Ok(())
    }
    fn open_mode_os(&self, path: &OsPath, how: OpenHow, mode: u32) -> Result<Fd, IoError> {
        if how == OpenHow::CreateNew && rt::atomic_fault_ctrl::on_open_new() {
            return Err(rt::sys::io(IoKind::Exists, &path.display_safe()));
        }
        {
            let _layer_28 = rt::sys::SystemFs::provide();

            rt::sys::fs::open_mode_os(path, how, mode)
        }
    }
    fn read_into_os(&self, path: &OsPath, into: &mut Bytes) -> Result<(), IoError> {
        {
            let _layer_29 = rt::sys::SystemFs::provide();

            rt::sys::fs::read_into_os(path, into)
        }
    }
    fn write_os(&self, path: &OsPath, bytes: &Vec<u8>) -> Result<(), IoError> {
        {
            let _layer_30 = rt::sys::SystemFs::provide();

            rt::sys::fs::write_os(path, bytes)
        }
    }
    fn stat_os(&self, path: &OsPath) -> Result<Stat, IoError> {
        {
            let _layer_31 = rt::sys::SystemFs::provide();

            rt::sys::fs::stat_os(path)
        }
    }
    fn stat_follow_os(&self, path: &OsPath) -> Result<Stat, IoError> {
        {
            let _layer_32 = rt::sys::SystemFs::provide();

            rt::sys::fs::stat_follow_os(path)
        }
    }
    fn exists_os(&self, path: &OsPath) -> Result<bool, IoError> {
        {
            let _layer_33 = rt::sys::SystemFs::provide();

            rt::sys::fs::exists_os(path)
        }
    }
    fn remove_os(&self, path: &OsPath) -> Result<(), IoError> {
        rt::atomic_fault_ctrl::on_remove();
        {
            let _layer_34 = rt::sys::SystemFs::provide();

            rt::sys::fs::remove_os(path)
        }
    }
    fn rename_os(&self, from: &OsPath, to: &OsPath) -> Result<(), IoError> {
        if rt::atomic_fault_ctrl::on_rename() {
            return Err(rt::sys::io(IoKind::Denied, &from.display_safe()));
        }
        {
            let _layer_35 = rt::sys::SystemFs::provide();

            rt::sys::fs::rename_os(from, to)
        }
    }
    fn link_os(&self, from: &OsPath, to: &OsPath) -> Result<(), IoError> {
        {
            let _layer_36 = rt::sys::SystemFs::provide();

            rt::sys::fs::link_os(from, to)
        }
    }
    fn create_dir_mode_os(&self, path: &OsPath, mode: u32) -> Result<(), IoError> {
        {
            let _layer_37 = rt::sys::SystemFs::provide();

            rt::sys::fs::create_dir_mode_os(path, mode)
        }
    }
    fn sync_dir_os(&self, dir: &OsPath) -> Result<(), IoError> {
        if rt::atomic_fault_ctrl::on_sync_dir() {
            return Err(rt::sys::io(IoKind::Denied, &dir.display_safe()));
        }
        {
            let _layer_38 = rt::sys::SystemFs::provide();

            rt::sys::fs::sync_dir_os(dir)
        }
    }
    fn mmap_ro_os(&self, path: &OsPath) -> Result<ReadMap, IoError> {
        {
            let _layer_39 = rt::sys::SystemFs::provide();

            rt::sys::fs::mmap_ro_os(path)
        }
    }
    fn mmap_ro_fd(&self, fd: Fd) -> Result<ReadMap, IoError> {
        {
            let _layer_40 = rt::sys::SystemFs::provide();

            rt::sys::fs::mmap_ro_fd(fd)
        }
    }
    fn mmap_shm_ro_fd(&self, fd: Fd) -> Result<SharedReadMap, IoError> {
        {
            let _layer_41 = rt::sys::SystemFs::provide();

            rt::sys::fs::mmap_shm_ro_fd(fd)
        }
    }
}

// std/sys/fs_tests.blood
#[cfg(test)]
#[cfg(test)]
pub struct EpochZeroHostFs;
#[cfg(test)]
impl EpochZeroHostFs {
    pub fn provide() -> rt::service::Provided {
        FS.provide_fixed(&(&Self as &dyn Fs))
    }
}
#[cfg(test)]
impl Fs for EpochZeroHostFs {
    fn read(&self, path: &str) -> Result<Vec<u8>, IoError> {
        {
            let _layer_1 = rt::sys::SystemFs::provide();

            rt::sys::fs::read(path)
        }
    }
    fn read_into(&self, path: &str, into: &mut Bytes) -> Result<(), IoError> {
        {
            let _layer_2 = rt::sys::SystemFs::provide();

            rt::sys::fs::read_into(path, into)
        }
    }
    fn read_text(&self, path: &str) -> Result<Str, rt::OneOf2<IoError, Malformed>> {
        {
            let _layer_3 = rt::sys::SystemFs::provide();

            rt::sys::fs::read_text(path)
        }
    }
    fn write(&self, path: &str, bytes: &Vec<u8>) -> Result<(), IoError> {
        {
            let _layer_4 = rt::sys::SystemFs::provide();

            rt::sys::fs::write(path, bytes)
        }
    }
    fn list(&self, dir: &str) -> Result<Vec<DirEntry>, IoError> {
        {
            let _layer_5 = rt::sys::SystemFs::provide();

            rt::sys::fs::list(dir)
        }
    }
    fn stat(&self, path: &str) -> Result<Stat, IoError> {
        let st: Stat = {
            let _layer_6 = rt::sys::SystemFs::provide();

            rt::sys::fs::stat(path)?
        };
        Ok(Stat {
            kind: st.kind,
            len: st.len,
            modified: Timestamp { ns: 0 },
            inode: 0,
            inode_hi: 0,
            mode: 0,
            dev: 0,
            changed: Timestamp { ns: 0 },
            nlink: 0,
        })
    }
    fn stat_fd(&self, fd: Fd) -> Result<Stat, IoError> {
        {
            let _layer_7 = rt::sys::SystemFs::provide();

            rt::sys::fs::stat_fd(fd)
        }
    }
    fn remove(&self, path: &str) -> Result<(), IoError> {
        {
            let _layer_8 = rt::sys::SystemFs::provide();

            rt::sys::fs::remove(path)
        }
    }
    fn rename(&self, from: &str, to: &str) -> Result<(), IoError> {
        {
            let _layer_9 = rt::sys::SystemFs::provide();

            rt::sys::fs::rename(from, to)
        }
    }
    fn create_dir_mode(&self, path: &str, mode: u32) -> Result<(), IoError> {
        {
            let _layer_10 = rt::sys::SystemFs::provide();

            rt::sys::fs::create_dir_mode(path, mode)
        }
    }
    fn read_link(&self, path: &str) -> Result<Str, IoError> {
        {
            let _layer_11 = rt::sys::SystemFs::provide();

            rt::sys::fs::read_link(path)
        }
    }
    fn resolve(&self, path: &str) -> Result<Str, IoError> {
        {
            let _layer_12 = rt::sys::SystemFs::provide();

            rt::sys::fs::resolve(path)
        }
    }
    fn exists(&self, path: &str) -> Result<bool, IoError> {
        {
            let _layer_13 = rt::sys::SystemFs::provide();

            rt::sys::fs::exists(path)
        }
    }
    fn make_dir_all(&self, path: &str) -> Result<(), IoError> {
        {
            let _layer_14 = rt::sys::SystemFs::provide();

            rt::sys::fs::make_dir_all(path)
        }
    }
    fn remove_tree(&self, path: &str) -> Result<(), IoError> {
        {
            let _layer_15 = rt::sys::SystemFs::provide();

            rt::sys::fs::remove_tree(path)
        }
    }
    fn open(&self, path: &str, how: OpenHow) -> Result<Fd, IoError> {
        {
            let _layer_16 = rt::sys::SystemFs::provide();

            rt::sys::fs::open(path, how)
        }
    }
    fn read_some(&self, fd: Fd, into: &mut Bytes) -> Result<u64, IoError> {
        {
            let _layer_17 = rt::sys::SystemFs::provide();

            rt::sys::fs::read_some(fd, into)
        }
    }
    fn write_all(&self, fd: Fd, bytes: &[u8]) -> Result<(), IoError> {
        {
            let _layer_18 = rt::sys::SystemFs::provide();

            rt::sys::fs::write_all(fd, bytes)
        }
    }
    fn sync(&self, fd: Fd, how: SyncMode) -> Result<(), IoError> {
        {
            let _layer_19 = rt::sys::SystemFs::provide();

            rt::sys::fs::sync(fd, how)
        }
    }
    fn lock(&self, fd: Fd, how: FlockMode) -> Result<(), IoError> {
        {
            let _layer_20 = rt::sys::SystemFs::provide();

            rt::sys::fs::lock(fd, how)
        }
    }
    fn size(&self, fd: Fd) -> Result<u64, IoError> {
        {
            let _layer_21 = rt::sys::SystemFs::provide();

            rt::sys::fs::size(fd)
        }
    }
    fn read_at(&self, fd: Fd, at: u64, len: u64, into: &mut Bytes) -> Result<u64, IoError> {
        {
            let _layer_22 = rt::sys::SystemFs::provide();

            rt::sys::fs::read_at(fd, at, len, into)
        }
    }
    fn write_at(&self, fd: Fd, at: u64, bytes: &[u8]) -> Result<u64, IoError> {
        {
            let _layer_23 = rt::sys::SystemFs::provide();

            rt::sys::fs::write_at(fd, at, bytes)
        }
    }
    fn truncate(&self, fd: Fd, len: u64) -> Result<(), IoError> {
        {
            let _layer_24 = rt::sys::SystemFs::provide();

            rt::sys::fs::truncate(fd, len)
        }
    }
    fn temp_seed(&self, leaf: &str) -> (i32, u64) {
        {
            let _layer_25 = rt::sys::SystemFs::provide();

            rt::sys::fs::temp_seed(leaf)
        }
    }
    fn copy_file_with(&self, from: &str, to: &str, opts: CopyOptions) -> Result<u64, IoError> {
        {
            let _layer_26 = rt::sys::SystemFs::provide();

            rt::sys::fs::copy_file_with(from, to, opts)
        }
    }
    fn native_fd(&self, _fd: Fd) -> Option<NativeFileFd> {
        None
    }
    fn close(&self, fd: Fd) -> Result<(), IoError> {
        {
            let _layer_27 = rt::sys::SystemFs::provide();

            rt::sys::fs::close(fd)
        }
    }
    fn open_mode_os(&self, path: &OsPath, how: OpenHow, mode: u32) -> Result<Fd, IoError> {
        {
            let _layer_28 = rt::sys::SystemFs::provide();

            rt::sys::fs::open_mode_os(path, how, mode)
        }
    }
    fn read_into_os(&self, path: &OsPath, into: &mut Bytes) -> Result<(), IoError> {
        {
            let _layer_29 = rt::sys::SystemFs::provide();

            rt::sys::fs::read_into_os(path, into)
        }
    }
    fn write_os(&self, path: &OsPath, bytes: &Vec<u8>) -> Result<(), IoError> {
        {
            let _layer_30 = rt::sys::SystemFs::provide();

            rt::sys::fs::write_os(path, bytes)
        }
    }
    fn stat_os(&self, path: &OsPath) -> Result<Stat, IoError> {
        let st: Stat = {
            let _layer_31 = rt::sys::SystemFs::provide();

            rt::sys::fs::stat_os(path)?
        };
        Ok(Stat {
            kind: st.kind,
            len: st.len,
            modified: Timestamp { ns: 0 },
            inode: 0,
            inode_hi: 0,
            mode: 0,
            dev: 0,
            changed: Timestamp { ns: 0 },
            nlink: 0,
        })
    }
    fn stat_follow_os(&self, path: &OsPath) -> Result<Stat, IoError> {
        let st: Stat = {
            let _layer_32 = rt::sys::SystemFs::provide();

            rt::sys::fs::stat_follow_os(path)?
        };
        Ok(Stat {
            kind: st.kind,
            len: st.len,
            modified: Timestamp { ns: 0 },
            inode: 0,
            inode_hi: 0,
            mode: 0,
            dev: 0,
            changed: Timestamp { ns: 0 },
            nlink: 0,
        })
    }
    fn exists_os(&self, path: &OsPath) -> Result<bool, IoError> {
        {
            let _layer_33 = rt::sys::SystemFs::provide();

            rt::sys::fs::exists_os(path)
        }
    }
    fn remove_os(&self, path: &OsPath) -> Result<(), IoError> {
        {
            let _layer_34 = rt::sys::SystemFs::provide();

            rt::sys::fs::remove_os(path)
        }
    }
    fn rename_os(&self, from: &OsPath, to: &OsPath) -> Result<(), IoError> {
        {
            let _layer_35 = rt::sys::SystemFs::provide();

            rt::sys::fs::rename_os(from, to)
        }
    }
    fn link_os(&self, from: &OsPath, to: &OsPath) -> Result<(), IoError> {
        {
            let _layer_36 = rt::sys::SystemFs::provide();

            rt::sys::fs::link_os(from, to)
        }
    }
    fn create_dir_mode_os(&self, path: &OsPath, mode: u32) -> Result<(), IoError> {
        {
            let _layer_37 = rt::sys::SystemFs::provide();

            rt::sys::fs::create_dir_mode_os(path, mode)
        }
    }
    fn sync_dir_os(&self, dir: &OsPath) -> Result<(), IoError> {
        {
            let _layer_38 = rt::sys::SystemFs::provide();

            rt::sys::fs::sync_dir_os(dir)
        }
    }
    fn mmap_ro_os(&self, path: &OsPath) -> Result<ReadMap, IoError> {
        {
            let _layer_39 = rt::sys::SystemFs::provide();

            rt::sys::fs::mmap_ro_os(path)
        }
    }
    fn mmap_ro_fd(&self, fd: Fd) -> Result<ReadMap, IoError> {
        {
            let _layer_40 = rt::sys::SystemFs::provide();

            rt::sys::fs::mmap_ro_fd(fd)
        }
    }
    fn mmap_shm_ro_fd(&self, fd: Fd) -> Result<SharedReadMap, IoError> {
        {
            let _layer_41 = rt::sys::SystemFs::provide();

            rt::sys::fs::mmap_shm_ro_fd(fd)
        }
    }
}

// std/sys/fs_tests.blood
#[cfg(test)]
#[cfg(test)]
pub struct GrowingReadCtrlLive {
    state: std::sync::Arc<rt::sync::Mutex<GrowingReadState>>,
}
#[cfg(test)]
impl GrowingReadCtrlLive {
    pub fn provide() -> rt::service::Provided {
        let state = std::sync::Arc::new(rt::sync::Mutex::new(
            rt::sys::fs_tests::default_growing_state(),
        ));
        let layer = std::sync::Arc::new(Self { state });
        GROWING_READ_CTRL.provide(layer)
    }
}
#[cfg(test)]
impl GrowingReadCtrl for GrowingReadCtrlLive {
    fn reset(&self, cfg: GrowingReadState) {
        (|s: &mut GrowingReadState| -> () {
            *s = cfg;
        })(&mut *self.state.lock());
    }
    fn counts(&self) -> (u64, u64, u64, u64) {
        (|s: &mut GrowingReadState| {
            (
                s.open_calls,
                s.stat_fd_calls,
                s.read_some_calls,
                s.close_calls,
            )
        })(&mut *self.state.lock())
    }
    fn last_how(&self) -> Option<OpenHow> {
        (|s: &mut GrowingReadState| s.last_open_how)(&mut *self.state.lock())
    }
    fn on_open(&self, how: OpenHow) {
        (|s: &mut GrowingReadState| -> () {
            s.open_calls = s.open_calls + 1;
            s.last_open_how = Some(how);
        })(&mut *self.state.lock());
    }
    fn on_stat_fd(&self) -> (Option<IoKind>, Stat) {
        (|s: &mut GrowingReadState| -> (Option<IoKind>, Stat) {
            s.stat_fd_calls = s.stat_fd_calls + 1;
            (
                s.fail_stat_fd,
                Stat {
                    kind: s.kind,
                    len: s.stat_len,
                    modified: Timestamp { ns: 0 },
                    inode: 1,
                    inode_hi: 0,
                    mode: 0,
                    dev: 0,
                    changed: Timestamp { ns: 0 },
                    nlink: 0,
                },
            )
        })(&mut *self.state.lock())
    }
    fn on_read_some(&self) -> (Option<IoKind>, u64) {
        (|s: &mut GrowingReadState| -> (Option<IoKind>, u64) {
            s.read_some_calls = s.read_some_calls + 1;
            if let Some(k) = s.fail_read {
                return (Some(k), 0);
            }
            (None, s.chunk_count)
        })(&mut *self.state.lock())
    }
    fn on_close(&self) {
        (|s: &mut GrowingReadState| -> () {
            s.close_calls = s.close_calls + 1;
        })(&mut *self.state.lock());
    }
}

// std/sys/fs_tests.blood
#[cfg(test)]
#[cfg(test)]
pub struct GrowingReadFs;
#[cfg(test)]
impl GrowingReadFs {
    pub fn provide() -> rt::service::Provided {
        FS.provide_fixed(&(&Self as &dyn Fs))
    }
}
#[cfg(test)]
impl Fs for GrowingReadFs {
    fn read(&self, path: &str) -> Result<Vec<u8>, IoError> {
        Err(rt::sys::fs_tests::growing_fs_unsupported(path))
    }
    fn read_into(&self, path: &str, _into: &mut Bytes) -> Result<(), IoError> {
        Err(rt::sys::fs_tests::growing_fs_unsupported(path))
    }
    fn read_text(&self, path: &str) -> Result<Str, rt::OneOf2<IoError, Malformed>> {
        Err(rt::OneOf2::A(rt::sys::fs_tests::growing_fs_unsupported(
            path,
        )))
    }
    fn write(&self, path: &str, _bytes: &Vec<u8>) -> Result<(), IoError> {
        Err(rt::sys::fs_tests::growing_fs_unsupported(path))
    }
    fn list(&self, dir: &str) -> Result<Vec<DirEntry>, IoError> {
        Err(rt::sys::fs_tests::growing_fs_unsupported(dir))
    }
    fn stat(&self, path: &str) -> Result<Stat, IoError> {
        Err(rt::sys::fs_tests::growing_fs_unsupported(path))
    }
    fn stat_fd(&self, _fd: Fd) -> Result<Stat, IoError> {
        let step: (Option<IoKind>, Stat) = rt::growing_read_ctrl::on_stat_fd();
        if let Some(err_kind) = step.0 {
            return Err(rt::sys::io(err_kind, ""));
        }
        Ok(step.1)
    }
    fn remove(&self, path: &str) -> Result<(), IoError> {
        Err(rt::sys::fs_tests::growing_fs_unsupported(path))
    }
    fn rename(&self, from: &str, _to: &str) -> Result<(), IoError> {
        Err(rt::sys::fs_tests::growing_fs_unsupported(from))
    }
    fn create_dir_mode(&self, path: &str, _mode: u32) -> Result<(), IoError> {
        Err(rt::sys::fs_tests::growing_fs_unsupported(path))
    }
    fn read_link(&self, path: &str) -> Result<Str, IoError> {
        Err(rt::sys::fs_tests::growing_fs_unsupported(path))
    }
    fn resolve(&self, path: &str) -> Result<Str, IoError> {
        Err(rt::sys::fs_tests::growing_fs_unsupported(path))
    }
    fn exists(&self, _path: &str) -> Result<bool, IoError> {
        Ok(false)
    }
    fn make_dir_all(&self, path: &str) -> Result<(), IoError> {
        Err(rt::sys::fs_tests::growing_fs_unsupported(path))
    }
    fn remove_tree(&self, path: &str) -> Result<(), IoError> {
        Err(rt::sys::fs_tests::growing_fs_unsupported(path))
    }
    fn open(&self, _path: &str, how: OpenHow) -> Result<Fd, IoError> {
        if !matches!(
            how,
            OpenHow::Read
                | OpenHow::ReadNonBlock
                | OpenHow::ReadNonBlockNoFollow
                | OpenHow::ReadWriteCreateNoFollow
        ) {
            return Err(rt::sys::fs_tests::growing_fs_unsupported(""));
        }
        rt::growing_read_ctrl::on_open(how);
        Ok(rt::os::from_raw(42))
    }
    fn read_some(&self, _fd: Fd, _into: &mut Bytes) -> Result<u64, IoError> {
        Err(rt::sys::fs_tests::growing_fs_unsupported(""))
    }
    fn write_all(&self, _fd: Fd, _bytes: &[u8]) -> Result<(), IoError> {
        Err(rt::sys::fs_tests::growing_fs_unsupported(""))
    }
    fn sync(&self, _fd: Fd, _how: SyncMode) -> Result<(), IoError> {
        Err(rt::sys::fs_tests::growing_fs_unsupported(""))
    }
    fn lock(&self, _fd: Fd, _how: FlockMode) -> Result<(), IoError> {
        Err(rt::sys::fs_tests::growing_fs_unsupported(""))
    }
    fn size(&self, _fd: Fd) -> Result<u64, IoError> {
        Ok(0)
    }
    fn read_at(&self, _fd: Fd, at: u64, len: u64, into: &mut Bytes) -> Result<u64, IoError> {
        let step: (Option<IoKind>, u64) = rt::growing_read_ctrl::on_read_some();
        if let Some(err_kind) = step.0 {
            return Err(rt::sys::io(err_kind, ""));
        }
        let full: Str = Str::lit("abcdefgh");
        let live_len: u64 = if step.1 >= 2 { 8 } else { step.1 * 4 };
        if at >= live_len || len == 0 {
            return Ok(0);
        }
        let avail: u64 = live_len - at;
        let take: u64 = if len < avail { len } else { avail };
        rt::push_bytes(into, (&full[at as usize..(at + take) as usize]).as_bytes());
        Ok(take)
    }
    fn write_at(&self, _fd: Fd, _at: u64, _bytes: &[u8]) -> Result<u64, IoError> {
        Err(rt::sys::fs_tests::growing_fs_unsupported(""))
    }
    fn truncate(&self, _fd: Fd, _len: u64) -> Result<(), IoError> {
        Err(rt::sys::fs_tests::growing_fs_unsupported(""))
    }
    fn temp_seed(&self, _leaf: &str) -> (i32, u64) {
        (0, 0)
    }
    fn copy_file_with(&self, from: &str, _to: &str, _opts: CopyOptions) -> Result<u64, IoError> {
        Err(rt::sys::fs_tests::growing_fs_unsupported(from))
    }
    fn native_fd(&self, _fd: Fd) -> Option<NativeFileFd> {
        None
    }
    fn close(&self, fd: Fd) -> Result<(), IoError> {
        let _ = rt::os::into_raw(fd);
        rt::growing_read_ctrl::on_close();
        Ok(())
    }
    fn open_mode_os(&self, path: &OsPath, _how: OpenHow, _mode: u32) -> Result<Fd, IoError> {
        Err(rt::sys::fs_tests::growing_fs_unsupported(
            &path.display_safe(),
        ))
    }
    fn read_into_os(&self, path: &OsPath, _into: &mut Bytes) -> Result<(), IoError> {
        Err(rt::sys::fs_tests::growing_fs_unsupported(
            &path.display_safe(),
        ))
    }
    fn write_os(&self, path: &OsPath, _bytes: &Vec<u8>) -> Result<(), IoError> {
        Err(rt::sys::fs_tests::growing_fs_unsupported(
            &path.display_safe(),
        ))
    }
    fn stat_os(&self, path: &OsPath) -> Result<Stat, IoError> {
        Err(rt::sys::fs_tests::growing_fs_unsupported(
            &path.display_safe(),
        ))
    }
    fn stat_follow_os(&self, path: &OsPath) -> Result<Stat, IoError> {
        Err(rt::sys::fs_tests::growing_fs_unsupported(
            &path.display_safe(),
        ))
    }
    fn exists_os(&self, _path: &OsPath) -> Result<bool, IoError> {
        Ok(false)
    }
    fn remove_os(&self, path: &OsPath) -> Result<(), IoError> {
        Err(rt::sys::fs_tests::growing_fs_unsupported(
            &path.display_safe(),
        ))
    }
    fn rename_os(&self, from: &OsPath, _to: &OsPath) -> Result<(), IoError> {
        Err(rt::sys::fs_tests::growing_fs_unsupported(
            &from.display_safe(),
        ))
    }
    fn link_os(&self, _from: &OsPath, to: &OsPath) -> Result<(), IoError> {
        Err(rt::sys::fs_tests::growing_fs_unsupported(
            &to.display_safe(),
        ))
    }
    fn create_dir_mode_os(&self, path: &OsPath, _mode: u32) -> Result<(), IoError> {
        Err(rt::sys::fs_tests::growing_fs_unsupported(
            &path.display_safe(),
        ))
    }
    fn sync_dir_os(&self, dir: &OsPath) -> Result<(), IoError> {
        Err(rt::sys::fs_tests::growing_fs_unsupported(
            &dir.display_safe(),
        ))
    }
    fn mmap_ro_os(&self, path: &OsPath) -> Result<ReadMap, IoError> {
        Err(rt::sys::fs_tests::growing_fs_unsupported(
            &path.display_safe(),
        ))
    }
    fn mmap_ro_fd(&self, _fd: Fd) -> Result<ReadMap, IoError> {
        Err(rt::sys::fs_tests::growing_fs_unsupported(""))
    }
    fn mmap_shm_ro_fd(&self, _fd: Fd) -> Result<SharedReadMap, IoError> {
        Err(rt::sys::fs_tests::growing_fs_unsupported(""))
    }
}

// std/sys/fs_tests.blood
#[cfg(test)]
#[cfg(test)]
pub struct EioReplaceModeProbe;
#[cfg(test)]
impl EioReplaceModeProbe {
    pub fn provide() -> rt::service::Provided {
        REPLACE_MODE_PROBE.provide_fixed(&(&Self as &dyn ReplaceModeProbe))
    }
}
#[cfg(test)]
impl ReplaceModeProbe for EioReplaceModeProbe {
    fn lstat_code(&self, _path: &[u8], _st: &mut CStat) -> i32 {
        libc::EIO
    }
}

// std/sys/fs_tests.blood
#[cfg(test)]
#[cfg(test)]
pub struct EnoentReplaceModeProbe;
#[cfg(test)]
impl EnoentReplaceModeProbe {
    pub fn provide() -> rt::service::Provided {
        REPLACE_MODE_PROBE.provide_fixed(&(&Self as &dyn ReplaceModeProbe))
    }
}
#[cfg(test)]
impl ReplaceModeProbe for EnoentReplaceModeProbe {
    fn lstat_code(&self, _path: &[u8], _st: &mut CStat) -> i32 {
        libc::ENOENT
    }
}

// std/sys/fs_tests.blood
#[cfg(test)]
#[cfg(test)]
pub struct ForwardReadSomeMaxFs;
#[cfg(test)]
impl ForwardReadSomeMaxFs {
    pub fn provide() -> rt::service::Provided {
        FS.provide_fixed(&(&Self as &dyn Fs))
    }
}
#[cfg(test)]
impl Fs for ForwardReadSomeMaxFs {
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
    /// The metadata of the file open as `fd` (`fstat`), in the shape `stat` answers for a path.
    /// A caller can compare its file_id with the path's without closing the descriptor.
    fn stat_fd(&self, fd: Fd) -> Result<Stat, IoError> {
        rt::sys::fs::stat_fd(fd)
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
    /// acquired, and if acquiring the new mode then fails, the previous lock is not restored. On
    /// Windows, byte-range modes (`Range*`, including `RangeTestExclusive`) overlapping the
    /// reserved sentinel byte `0x7FFF_FFFF_0000_0000` fail with `IoKind.Invalid` (`EINVAL`). To
    /// test a whole-file lock without waiting, open the file again and lock that descriptor with
    /// `.ExclusiveNonBlocking`: `IoKind.WouldBlock` means someone holds it.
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
    fn native_fd(&self, _fd: Fd) -> Option<NativeFileFd> {
        None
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

// std/sys/fs/lock_tests.blood
#[cfg(test)]
#[cfg(test)]
pub struct FsProbe;
#[cfg(test)]
impl FsProbe {
    pub fn provide() -> rt::service::Provided {
        FS.provide_fixed(&(&Self as &dyn Fs))
    }
}
#[cfg(test)]
impl Fs for FsProbe {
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
        match rt::fs_probe_control::record_stat() {
            StatFault::PassThrough => rt::sys::fs::stat_fd(fd),
            StatFault::Fail(kind) => Err(rt::sys::io(kind, &rt::fs_probe_control::error_path())),
            StatFault::Kind(kind) => {
                let stat = rt::sys::fs::stat_fd(fd)?;
                Ok(Stat { kind, ..stat })
            }
        }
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
    fn open(&self, path: &str, how: OpenHow) -> Result<Fd, IoError> {
        if let Some(kind) = rt::fs_probe_control::record_open(path, how) {
            return Err(rt::sys::io(kind, &rt::fs_probe_control::error_path()));
        }
        let fd = rt::sys::fs::open(path, how)?;
        rt::fs_probe_control::record_opened_fd(fd.raw);
        Ok(fd)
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
    fn lock(&self, fd: Fd, how: FlockMode) -> Result<(), IoError> {
        if matches!(how, FlockMode::Unlock) {
            if let Some(kind) = rt::fs_probe_control::record_unlock() {
                return Err(rt::sys::io(kind, &rt::fs_probe_control::error_path()));
            }
            rt::sys::fs::lock(fd, how)?;
            return Ok(());
        }
        if let Some(kind) = rt::fs_probe_control::record_lock(how) {
            return Err(rt::sys::io(kind, &rt::fs_probe_control::error_path()));
        }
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
        rt::fs_probe_control::record_close(fd.raw);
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

// std/sys/fs/lock_tests.blood
#[cfg(test)]
#[cfg(test)]
pub struct FsProbeMemory {
    state: std::sync::Arc<rt::sync::Mutex<Record>>,
}
#[cfg(test)]
impl FsProbeMemory {
    pub fn provide() -> rt::service::Provided {
        let state = std::sync::Arc::new(rt::sync::Mutex::new(rt::Record::empty()));
        let layer = std::sync::Arc::new(Self { state });
        FS_PROBE_CONTROL.provide(layer)
    }
}
#[cfg(test)]
impl FsProbeControl for FsProbeMemory {
    fn reset(&self) {
        (|record: &mut Record| -> () {
            *record = rt::Record::empty();
        })(&mut *self.state.lock());
    }
    fn set_error_path(&self, path: &str) {
        (|record: &mut Record| -> () {
            record.error_path = rt::owned(&path);
        })(&mut *self.state.lock());
    }
    fn error_path(&self) -> Str {
        (|record: &mut Record| record.error_path.clone())(&mut *self.state.lock())
    }
    fn set_open_error(&self, kind: Option<IoKind>) {
        (|record: &mut Record| -> () {
            record.open_error = kind;
        })(&mut *self.state.lock());
    }
    fn set_unlock_error(&self, kind: Option<IoKind>) {
        (|record: &mut Record| -> () {
            record.unlock_error = kind;
        })(&mut *self.state.lock());
    }
    fn set_stat_fault(&self, fault: StatFault) {
        (|record: &mut Record| -> () {
            record.stat_fault = fault;
        })(&mut *self.state.lock());
    }
    fn set_lock_fault(&self, fault: LockFault) {
        (|record: &mut Record| -> () {
            record.lock_fault = fault;
        })(&mut *self.state.lock());
    }
    fn record_open(&self, path: &str, how: OpenHow) -> Option<IoKind> {
        (|record: &mut Record| -> Option<IoKind> {
            record.open_calls += 1;
            record.last_path = rt::owned(&path);
            record.last_how = Some(how);
            record.open_error
        })(&mut *self.state.lock())
    }
    fn record_opened_fd(&self, raw: i32) {
        (|record: &mut Record| -> () {
            record.last_opened_fd = Some(raw);
        })(&mut *self.state.lock());
    }
    fn record_stat(&self) -> StatFault {
        (|record: &mut Record| -> StatFault {
            record.stat_calls += 1;
            record.stat_fault
        })(&mut *self.state.lock())
    }
    fn record_lock(&self, how: FlockMode) -> Option<IoKind> {
        (|record: &mut Record| -> Option<IoKind> {
            record.lock_calls += 1;
            record.last_mode = Some(how);
            let injected: Option<IoKind> = match record.lock_fault {
                LockFault::PassThrough => None,
                LockFault::ContendTimes(remaining) => {
                    if remaining > 0 {
                        record.lock_fault = LockFault::ContendTimes(remaining - 1);
                        Some(IoKind::WouldBlock)
                    } else {
                        None
                    }
                }
                LockFault::Fail(kind) => Some(kind),
            };
            injected
        })(&mut *self.state.lock())
    }
    fn record_unlock(&self) -> Option<IoKind> {
        (|record: &mut Record| -> Option<IoKind> {
            record.unlock_calls += 1;
            record.unlock_error
        })(&mut *self.state.lock())
    }
    fn record_close(&self, raw: i32) {
        (|record: &mut Record| -> () {
            record.close_calls += 1;
            record.last_closed_fd = Some(raw);
        })(&mut *self.state.lock());
    }
    fn snapshot(&self) -> Record {
        (|record: &mut Record| record.clone())(&mut *self.state.lock())
    }
}

// std/sys/fs/os_tests.blood
#[cfg(test)]
#[cfg(test)]
pub struct DenyAllFs {
    requests: std::sync::Arc<rt::sync::Mutex<Vec<DirRequest>>>,
}
#[cfg(test)]
impl DenyAllFs {
    pub fn provide() -> (rt::service::Provided, rt::service::Provided) {
        let requests = std::sync::Arc::new(rt::sync::Mutex::new(Vec::new()));
        let layer = std::sync::Arc::new(Self { requests });
        let guard_0 = FS.provide(layer.clone());
        let guard_1 = DIR_PROBE.provide(layer);
        (guard_1, guard_0)
    }
}
#[cfg(test)]
impl Fs for DenyAllFs {
    fn read(&self, _path: &str) -> Result<Vec<u8>, IoError> {
        Err(rt::sys::io(IoKind::Denied, "deny"))
    }
    fn read_into(&self, _path: &str, _into: &mut Bytes) -> Result<(), IoError> {
        Err(rt::sys::io(IoKind::Denied, "deny"))
    }
    fn read_text(&self, _path: &str) -> Result<Str, rt::OneOf2<IoError, Malformed>> {
        Err(rt::OneOf2::A(rt::sys::io(IoKind::Denied, "deny")))
    }
    fn write(&self, _path: &str, _bytes: &Vec<u8>) -> Result<(), IoError> {
        Err(rt::sys::io(IoKind::Denied, "deny"))
    }
    fn list(&self, _dir: &str) -> Result<Vec<DirEntry>, IoError> {
        Err(rt::sys::io(IoKind::Denied, "deny"))
    }
    fn stat(&self, _path: &str) -> Result<Stat, IoError> {
        Err(rt::sys::io(IoKind::Denied, "deny"))
    }
    fn stat_fd(&self, _fd: Fd) -> Result<Stat, IoError> {
        Err(rt::sys::io(IoKind::Denied, "deny"))
    }
    fn remove(&self, _path: &str) -> Result<(), IoError> {
        Err(rt::sys::io(IoKind::Denied, "deny"))
    }
    fn rename(&self, _from: &str, _to: &str) -> Result<(), IoError> {
        Err(rt::sys::io(IoKind::Denied, "deny"))
    }
    fn create_dir_mode(&self, path: &str, mode: u32) -> Result<(), IoError> {
        (|calls: &mut Vec<DirRequest>| {
            calls.push(DirRequest {
                path: rt::owned(&path),
                mode,
            })
        })(&mut *self.requests.lock());
        Err(rt::sys::io(IoKind::Denied, "deny"))
    }
    fn read_link(&self, _path: &str) -> Result<Str, IoError> {
        Err(rt::sys::io(IoKind::Denied, "deny"))
    }
    fn resolve(&self, _path: &str) -> Result<Str, IoError> {
        Err(rt::sys::io(IoKind::Denied, "deny"))
    }
    fn exists(&self, _path: &str) -> Result<bool, IoError> {
        Err(rt::sys::io(IoKind::Denied, "deny"))
    }
    fn make_dir_all(&self, _path: &str) -> Result<(), IoError> {
        Err(rt::sys::io(IoKind::Denied, "deny"))
    }
    fn remove_tree(&self, _path: &str) -> Result<(), IoError> {
        Err(rt::sys::io(IoKind::Denied, "deny"))
    }
    fn open(&self, _path: &str, _how: OpenHow) -> Result<Fd, IoError> {
        Err(rt::sys::io(IoKind::Denied, "deny"))
    }
    fn read_some(&self, _fd: Fd, _into: &mut Bytes) -> Result<u64, IoError> {
        Err(rt::sys::io(IoKind::Denied, "deny"))
    }
    fn write_all(&self, _fd: Fd, _bytes: &[u8]) -> Result<(), IoError> {
        Err(rt::sys::io(IoKind::Denied, "deny"))
    }
    fn sync(&self, _fd: Fd, _how: SyncMode) -> Result<(), IoError> {
        Err(rt::sys::io(IoKind::Denied, "deny"))
    }
    fn lock(&self, _fd: Fd, _how: FlockMode) -> Result<(), IoError> {
        Err(rt::sys::io(IoKind::Denied, "deny"))
    }
    fn size(&self, _fd: Fd) -> Result<u64, IoError> {
        Err(rt::sys::io(IoKind::Denied, "deny"))
    }
    fn read_at(&self, _fd: Fd, _at: u64, _len: u64, _into: &mut Bytes) -> Result<u64, IoError> {
        Err(rt::sys::io(IoKind::Denied, "deny"))
    }
    fn write_at(&self, _fd: Fd, _at: u64, _bytes: &[u8]) -> Result<u64, IoError> {
        Err(rt::sys::io(IoKind::Denied, "deny"))
    }
    fn truncate(&self, _fd: Fd, _len: u64) -> Result<(), IoError> {
        Err(rt::sys::io(IoKind::Denied, "deny"))
    }
    // Deliberately non-zero temp_seed so no helper may ever mistake temp_seed().0 != 0 for host Libc permission.
    fn temp_seed(&self, _leaf: &str) -> (i32, u64) {
        (42, 99)
    }
    fn copy_file_with(&self, _from: &str, _to: &str, _opts: CopyOptions) -> Result<u64, IoError> {
        Err(rt::sys::io(IoKind::Denied, "deny"))
    }
    fn native_fd(&self, _fd: Fd) -> Option<NativeFileFd> {
        None
    }
    fn close(&self, fd: Fd) -> Result<(), IoError> {
        {
            let _layer_1 = rt::sys::fs::Empty::provide();

            rt::sys::fs::close(fd)
        }
    }
    fn open_mode_os(&self, _path: &OsPath, _how: OpenHow, _mode: u32) -> Result<Fd, IoError> {
        Err(rt::sys::io(IoKind::Denied, "deny"))
    }
    fn read_into_os(&self, _path: &OsPath, _into: &mut Bytes) -> Result<(), IoError> {
        Err(rt::sys::io(IoKind::Denied, "deny"))
    }
    fn write_os(&self, _path: &OsPath, _bytes: &Vec<u8>) -> Result<(), IoError> {
        Err(rt::sys::io(IoKind::Denied, "deny"))
    }
    fn stat_os(&self, _path: &OsPath) -> Result<Stat, IoError> {
        Err(rt::sys::io(IoKind::Denied, "deny"))
    }
    fn stat_follow_os(&self, _path: &OsPath) -> Result<Stat, IoError> {
        Err(rt::sys::io(IoKind::Denied, "deny"))
    }
    fn exists_os(&self, _path: &OsPath) -> Result<bool, IoError> {
        Err(rt::sys::io(IoKind::Denied, "deny"))
    }
    fn remove_os(&self, _path: &OsPath) -> Result<(), IoError> {
        Err(rt::sys::io(IoKind::Denied, "deny"))
    }
    fn rename_os(&self, _from: &OsPath, _to: &OsPath) -> Result<(), IoError> {
        Err(rt::sys::io(IoKind::Denied, "deny"))
    }
    fn link_os(&self, _from: &OsPath, _to: &OsPath) -> Result<(), IoError> {
        Err(rt::sys::io(IoKind::Denied, "deny"))
    }
    fn create_dir_mode_os(&self, _path: &OsPath, _mode: u32) -> Result<(), IoError> {
        Err(rt::sys::io(IoKind::Denied, "deny"))
    }
    fn sync_dir_os(&self, _dir: &OsPath) -> Result<(), IoError> {
        Err(rt::sys::io(IoKind::Denied, "deny"))
    }
    fn mmap_ro_os(&self, _path: &OsPath) -> Result<ReadMap, IoError> {
        Err(rt::sys::io(IoKind::Denied, "deny"))
    }
    fn mmap_ro_fd(&self, _fd: Fd) -> Result<ReadMap, IoError> {
        Err(rt::sys::io(IoKind::Denied, "deny"))
    }
    fn mmap_shm_ro_fd(&self, _fd: Fd) -> Result<SharedReadMap, IoError> {
        Err(rt::sys::io(IoKind::Denied, "deny"))
    }
}
#[cfg(test)]
impl DirProbe for DenyAllFs {
    fn saw_once(&self, path: &str, mode: u32) -> bool {
        (|calls: &mut Vec<DirRequest>| {
            calls.len() == 1 && calls[0].path == *path && calls[0].mode == mode
        })(&mut *self.requests.lock())
    }
}

// std/sys/fs/os_tests.blood
#[cfg(test)]
#[cfg(test)]
pub struct SeededSymlinkDisk {
    fs: std::sync::Arc<rt::sync::Mutex<rt::made::types::SimFs>>,
}
#[cfg(test)]
impl SeededSymlinkDisk {
    pub fn provide() -> rt::service::Provided {
        let fs = std::sync::Arc::new(rt::sync::Mutex::new(
            rt::sys::fs_os_tests::make_seeded_symlink_fs(),
        ));
        let layer = std::sync::Arc::new(Self { fs });
        rt::sim::DISK.provide(layer)
    }
}
#[cfg(test)]
impl rt::sim::Disk for SeededSymlinkDisk {
    fn run(&self, op: &SimOp) -> Result<SimOut, IoError> {
        let mut got: Result<SimOut, IoError> = Err(rt::sys::io(IoKind::Invalid, ""));
        (|m: &mut rt::made::types::SimFs| -> () {
            got = match 'try_1: {
                Ok(Ok(match rt::sim::sim_fs_run(m, op) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                }))
            } {
                Ok(v) => v,
                Err(e) => Err(e),
            };
        })(&mut *self.fs.lock());
        match got {
            Ok(value) => Ok(value),
            Err(error) => Err(error),
        }
    }
    fn crash(&self, seed: u64) {
        (|m: &mut rt::made::types::SimFs| rt::sim::sim_fs_crash(m, seed))(&mut *self.fs.lock());
    }
    fn crash_from(&self, t: &mut Tape) {
        (|m: &mut rt::made::types::SimFs| rt::sim::sim_fs_crash_from(m, t))(&mut *self.fs.lock());
    }
    fn faults(&self, f: SimFsFaults) {
        (|m: &mut rt::made::types::SimFs| -> () {
            m.faults = f;
        })(&mut *self.fs.lock());
    }
    fn faults_from(&self, t: &mut Tape, max_eio_op: u64, max_space: u64) {
        let eio: u64 = t.pick(max_eio_op + 1);
        let sp: u64 = t.pick(max_space + 1);
        (|m: &mut rt::made::types::SimFs| -> () {
            m.faults = SimFsFaults {
                eio_at: eio,
                space: sp,
                eintr_mask: 0,
                read_eio_at: 0,
                meta_eio_at: 0,
                short_write_at: 0,
                drop_dirty_on_sync_eio: false,
                ordered_volatile: false,
                subsector_tear: false,
            };
        })(&mut *self.fs.lock());
    }
}

// std/sys/fs/os_tests.blood
#[cfg(test)]
#[cfg(test)]
pub struct PureSimEnv;
#[cfg(test)]
impl PureSimEnv {
    pub fn provide() -> rt::service::Provided {
        ENV.provide_fixed(&(&Self as &dyn Env))
    }
}
#[cfg(test)]
impl Env for PureSimEnv {
    fn var(&self, _name: &str) -> Option<Str> {
        None
    }
    fn var_bytes(&self, _name: &str) -> Option<Bytes> {
        None
    }
    fn vars_bytes(&self) -> Vec<EnvEntryBytes> {
        Vec::new()
    }
    fn arg(&self, i: u64) -> Option<Str> {
        if i == 0 {
            Some(Str::lit("/in-\u{fffd}"))
        } else {
            None
        }
    }
    fn arg_bytes(&self, i: u64) -> Option<Bytes> {
        if i == 0 {
            let mut b: Bytes = Bytes::with_capacity(5);
            rt::push_bytes(&mut b, b"/in-\xff");
            Some(b)
        } else {
            None
        }
    }
    fn hostname(&self) -> Result<Str, IoError> {
        Ok(Str::lit("sim-host"))
    }
}

// std/sys/process_tests.blood
#[cfg(test)]
#[cfg(test)]
pub struct WinCwdStubFs;
#[cfg(test)]
impl WinCwdStubFs {
    pub fn provide() -> rt::service::Provided {
        FS.provide_fixed(&(&Self as &dyn Fs))
    }
}
#[cfg(test)]
impl Fs for WinCwdStubFs {
    fn read(&self, path: &str) -> Result<Vec<u8>, IoError> {
        Err(rt::sys::io(IoKind::NotFound, path))
    }
    fn read_into(&self, path: &str, into: &mut Bytes) -> Result<(), IoError> {
        let _ = into;
        Err(rt::sys::io(IoKind::NotFound, path))
    }
    fn read_text(&self, path: &str) -> Result<Str, rt::OneOf2<IoError, Malformed>> {
        Err(rt::OneOf2::A(rt::sys::io(IoKind::NotFound, path)))
    }
    fn write(&self, path: &str, bytes: &Vec<u8>) -> Result<(), IoError> {
        let _ = bytes;
        Err(rt::sys::io(IoKind::Denied, path))
    }
    fn list(&self, dir: &str) -> Result<Vec<DirEntry>, IoError> {
        Err(rt::sys::io(IoKind::NotFound, dir))
    }
    fn stat(&self, path: &str) -> Result<Stat, IoError> {
        for i in 0u64..rt::WIN_CWD_FIXTURES.len() as u64 {
            if path == rt::WIN_CWD_FIXTURES[i as usize] {
                return Ok(Stat {
                    kind: FileKind::File,
                    len: 16,
                    modified: Timestamp { ns: 0 },
                    inode: i + 1,
                    mode: 493,
                    inode_hi: 0,
                    dev: 0,
                    changed: Timestamp { ns: 0 },
                    nlink: 0,
                });
            }
        }
        Err(rt::sys::io(IoKind::NotFound, path))
    }
    fn stat_fd(&self, fd: Fd) -> Result<Stat, IoError> {
        let _ = fd;
        Err(rt::sys::io(IoKind::Invalid, ""))
    }
    fn remove(&self, path: &str) -> Result<(), IoError> {
        Err(rt::sys::io(IoKind::Denied, path))
    }
    fn rename(&self, from: &str, to: &str) -> Result<(), IoError> {
        let _ = to;
        Err(rt::sys::io(IoKind::Denied, from))
    }
    fn create_dir_mode(&self, path: &str, mode: u32) -> Result<(), IoError> {
        let _ = mode;
        Err(rt::sys::io(IoKind::Denied, path))
    }
    fn read_link(&self, path: &str) -> Result<Str, IoError> {
        Err(rt::sys::io(IoKind::Invalid, path))
    }
    fn resolve(&self, path: &str) -> Result<Str, IoError> {
        Ok(rt::owned(&path))
    }
    fn exists(&self, path: &str) -> Result<bool, IoError> {
        for p in rt::WIN_CWD_FIXTURES.iter().copied() {
            if p == path {
                return Ok(true);
            }
        }
        Ok(false)
    }
    fn make_dir_all(&self, path: &str) -> Result<(), IoError> {
        Err(rt::sys::io(IoKind::Denied, path))
    }
    fn remove_tree(&self, path: &str) -> Result<(), IoError> {
        Err(rt::sys::io(IoKind::Denied, path))
    }
    fn open(&self, path: &str, how: OpenHow) -> Result<Fd, IoError> {
        let _ = how;
        Err(rt::sys::io(IoKind::Denied, path))
    }
    fn read_some(&self, fd: Fd, into: &mut Bytes) -> Result<u64, IoError> {
        let _ = fd;
        let _ = into;
        Err(rt::sys::io(IoKind::Invalid, ""))
    }
    fn write_all(&self, fd: Fd, bytes: &[u8]) -> Result<(), IoError> {
        let _ = fd;
        let _ = bytes;
        Err(rt::sys::io(IoKind::Invalid, ""))
    }
    fn sync(&self, fd: Fd, how: SyncMode) -> Result<(), IoError> {
        let _ = fd;
        let _ = how;
        Err(rt::sys::io(IoKind::Invalid, ""))
    }
    fn lock(&self, fd: Fd, how: FlockMode) -> Result<(), IoError> {
        let _ = fd;
        let _ = how;
        Err(rt::sys::io(IoKind::Invalid, ""))
    }
    fn size(&self, fd: Fd) -> Result<u64, IoError> {
        let _ = fd;
        Err(rt::sys::io(IoKind::Invalid, ""))
    }
    fn read_at(&self, fd: Fd, at: u64, len: u64, into: &mut Bytes) -> Result<u64, IoError> {
        let _ = fd;
        let _ = at;
        let _ = len;
        let _ = into;
        Err(rt::sys::io(IoKind::Invalid, ""))
    }
    fn write_at(&self, fd: Fd, at: u64, bytes: &[u8]) -> Result<u64, IoError> {
        let _ = fd;
        let _ = at;
        let _ = bytes;
        Err(rt::sys::io(IoKind::Invalid, ""))
    }
    fn truncate(&self, fd: Fd, len: u64) -> Result<(), IoError> {
        let _ = fd;
        let _ = len;
        Err(rt::sys::io(IoKind::Invalid, ""))
    }
    fn temp_seed(&self, leaf: &str) -> (i32, u64) {
        let _ = leaf;
        (0, 0)
    }
    fn copy_file_with(&self, from: &str, to: &str, opts: CopyOptions) -> Result<u64, IoError> {
        let _ = to;
        let _ = opts;
        Err(rt::sys::io(IoKind::Denied, from))
    }
    fn native_fd(&self, _fd: Fd) -> Option<NativeFileFd> {
        None
    }
    fn close(&self, fd: Fd) -> Result<(), IoError> {
        let _ = rt::os::into_raw(fd);
        Ok(())
    }
    fn open_mode_os(&self, path: &OsPath, _how: OpenHow, _mode: u32) -> Result<Fd, IoError> {
        Err(rt::sys::io(IoKind::Denied, &path.display_safe()))
    }
    fn read_into_os(&self, path: &OsPath, _into: &mut Bytes) -> Result<(), IoError> {
        Err(rt::sys::io(IoKind::NotFound, &path.display_safe()))
    }
    fn write_os(&self, path: &OsPath, _bytes: &Vec<u8>) -> Result<(), IoError> {
        Err(rt::sys::io(IoKind::Denied, &path.display_safe()))
    }
    fn stat_os(&self, path: &OsPath) -> Result<Stat, IoError> {
        let k: Str = rt::sys::os_path_vkey(path)?;
        for i in 0u64..rt::WIN_CWD_FIXTURES.len() as u64 {
            if k == rt::WIN_CWD_FIXTURES[i as usize] {
                return Ok(Stat {
                    kind: FileKind::File,
                    len: 16,
                    modified: Timestamp { ns: 0 },
                    inode: i + 1,
                    mode: 493,
                    inode_hi: 0,
                    dev: 0,
                    changed: Timestamp { ns: 0 },
                    nlink: 0,
                });
            }
        }
        Err(rt::sys::io(IoKind::NotFound, &path.display_safe()))
    }
    fn stat_follow_os(&self, path: &OsPath) -> Result<Stat, IoError> {
        let k: Str = rt::sys::os_path_vkey(path)?;
        for i in 0u64..rt::WIN_CWD_FIXTURES.len() as u64 {
            if k == rt::WIN_CWD_FIXTURES[i as usize] {
                return Ok(Stat {
                    kind: FileKind::File,
                    len: 16,
                    modified: Timestamp { ns: 0 },
                    inode: i + 1,
                    mode: 493,
                    inode_hi: 0,
                    dev: 0,
                    changed: Timestamp { ns: 0 },
                    nlink: 0,
                });
            }
        }
        Err(rt::sys::io(IoKind::NotFound, &path.display_safe()))
    }
    fn exists_os(&self, path: &OsPath) -> Result<bool, IoError> {
        let k: Str = rt::sys::os_path_vkey(path)?;
        for p in rt::WIN_CWD_FIXTURES.iter().copied() {
            if *p == k {
                return Ok(true);
            }
        }
        Ok(false)
    }
    fn remove_os(&self, path: &OsPath) -> Result<(), IoError> {
        Err(rt::sys::io(IoKind::Denied, &path.display_safe()))
    }
    fn rename_os(&self, from: &OsPath, _to: &OsPath) -> Result<(), IoError> {
        Err(rt::sys::io(IoKind::Denied, &from.display_safe()))
    }
    fn link_os(&self, _from: &OsPath, to: &OsPath) -> Result<(), IoError> {
        Err(rt::sys::io(IoKind::Denied, &to.display_safe()))
    }
    fn create_dir_mode_os(&self, path: &OsPath, _mode: u32) -> Result<(), IoError> {
        Err(rt::sys::io(IoKind::Denied, &path.display_safe()))
    }
    fn sync_dir_os(&self, dir: &OsPath) -> Result<(), IoError> {
        Err(rt::sys::io(IoKind::Denied, &dir.display_safe()))
    }
    fn mmap_ro_os(&self, path: &OsPath) -> Result<ReadMap, IoError> {
        Err(rt::sys::io(IoKind::NotFound, &path.display_safe()))
    }
    fn mmap_ro_fd(&self, _fd: Fd) -> Result<ReadMap, IoError> {
        Err(rt::sys::io(IoKind::Invalid, ""))
    }
    fn mmap_shm_ro_fd(&self, _fd: Fd) -> Result<SharedReadMap, IoError> {
        Err(rt::sys::io(IoKind::Invalid, ""))
    }
}

// std/sys/stdio_tests.blood
#[cfg(test)]
/// Standard input in up to three 2-byte chunks: `"ab"`, `"cd"`, `"ef"`, then its end.
#[cfg(test)]
pub struct StdioChunks {
    pos: std::sync::Arc<rt::sync::Mutex<u64>>,
}
#[cfg(test)]
impl StdioChunks {
    pub fn provide() -> rt::service::Provided {
        let pos = std::sync::Arc::new(rt::sync::Mutex::new(0));
        let layer = std::sync::Arc::new(Self { pos });
        STDIO.provide(layer)
    }
}
#[cfg(test)]
impl Stdio for StdioChunks {
    fn read_in(&self, into: &mut Bytes) -> Result<u64, IoError> {
        Ok(rt::sys::tests::stdio_chunks_read(&self.pos, into, 2))
    }
    fn write_out(&self, _b: &[u8]) -> Result<(), IoError> {
        Ok(())
    }
    fn write_err_bytes(&self, _b: &[u8]) -> Result<(), IoError> {
        Ok(())
    }
    fn eprintln(&self, _s: &str) {}
    fn is_tty(&self, _fd: i32) -> bool {
        false
    }
    fn read_in_max(&self, into: &mut Bytes, max_bytes: u64) -> Result<u64, IoError> {
        Ok(rt::sys::tests::stdio_chunks_read(
            &self.pos, into, max_bytes,
        ))
    }
}

// std/sys/stdio_tests.blood
#[cfg(test)]
/// Standard input that ends at once.
#[cfg(test)]
pub struct StdioEmpty;
#[cfg(test)]
impl StdioEmpty {
    pub fn provide() -> rt::service::Provided {
        STDIO.provide_fixed(&(&Self as &dyn Stdio))
    }
}
#[cfg(test)]
impl Stdio for StdioEmpty {
    fn read_in(&self, _into: &mut Bytes) -> Result<u64, IoError> {
        Ok(0)
    }
    fn write_out(&self, _b: &[u8]) -> Result<(), IoError> {
        Ok(())
    }
    fn write_err_bytes(&self, _b: &[u8]) -> Result<(), IoError> {
        Ok(())
    }
    fn eprintln(&self, _s: &str) {}
    fn is_tty(&self, _fd: i32) -> bool {
        false
    }
    fn read_in_max(&self, _into: &mut Bytes, _max_bytes: u64) -> Result<u64, IoError> {
        Ok(0)
    }
}

// std/sys/stdio_tests.blood
#[cfg(test)]
// ── Stdio.write_out_or_broken_pipe ──
/// A `Stdio` whose stdout writes fail with `kind` and no path; reads are end of input and no
/// descriptor is a terminal.
#[cfg(test)]
pub struct StdioFail {
    kind: IoKind,
}
#[cfg(test)]
impl StdioFail {
    pub fn provide(kind: IoKind) -> rt::service::Provided {
        let layer = std::sync::Arc::new(Self { kind });
        STDIO.provide(layer)
    }
}
#[cfg(test)]
impl Stdio for StdioFail {
    fn read_in(&self, _into: &mut Bytes) -> Result<u64, IoError> {
        Ok(0)
    }
    fn write_out(&self, _b: &[u8]) -> Result<(), IoError> {
        Err(IoError {
            kind: self.kind,
            path: Str::new(),
        })
    }
    fn write_err_bytes(&self, _b: &[u8]) -> Result<(), IoError> {
        Ok(())
    }
    fn eprintln(&self, _s: &str) {}
    fn is_tty(&self, _fd: i32) -> bool {
        false
    }
}

// std/sys/stdio_tests.blood
#[cfg(test)]
#[cfg(test)]
pub struct StdioEioWithPath;
#[cfg(test)]
impl StdioEioWithPath {
    pub fn provide() -> rt::service::Provided {
        STDIO.provide_fixed(&(&Self as &dyn Stdio))
    }
}
#[cfg(test)]
impl Stdio for StdioEioWithPath {
    fn read_in(&self, _into: &mut Bytes) -> Result<u64, IoError> {
        Err(rt::sys::io_of(libc::EIO, "/dev/stdin"))
    }
    fn write_out(&self, _b: &[u8]) -> Result<(), IoError> {
        Err(rt::sys::io_of(libc::EIO, "/dev/stdout"))
    }
    fn write_err_bytes(&self, _b: &[u8]) -> Result<(), IoError> {
        Ok(())
    }
    fn eprintln(&self, _s: &str) {}
    fn is_tty(&self, _fd: i32) -> bool {
        false
    }
}

// std/test/host_helpers_tests.blood
#[cfg(test)]
#[cfg(test)]
pub struct ProcTapeMem {
    state: std::sync::Arc<rt::sync::Mutex<ProcTapeState>>,
}
#[cfg(test)]
impl ProcTapeMem {
    pub fn provide() -> rt::service::Provided {
        let state = std::sync::Arc::new(rt::sync::Mutex::new(ProcTapeState {
            last_program: Str::new(),
            last_args: Vec::new(),
            last_raw_win: None,
            next_code: 0,
            next_stderr: Str::new(),
            calls: 0,
        }));
        let layer = std::sync::Arc::new(Self { state });
        PROC_TAPE.provide(layer)
    }
}
#[cfg(test)]
impl ProcTape for ProcTapeMem {
    fn set_reply(&self, code: u8, stderr: &str) {
        (|st: &mut ProcTapeState| -> () {
            st.next_code = code;
            st.next_stderr = rt::owned(&stderr);
        })(&mut *self.state.lock());
    }
    fn last_program(&self) -> Str {
        let mut out: Str = Str::new();
        (|st: &mut ProcTapeState| -> () {
            out = st.last_program.clone();
        })(&mut *self.state.lock());
        out
    }
    fn last_args(&self) -> Vec<Str> {
        let mut out: Vec<Str> = Vec::new();
        (|st: &mut ProcTapeState| -> () {
            out = rt::clone_vec(&st.last_args);
        })(&mut *self.state.lock());
        out
    }
    fn last_raw_win(&self) -> Option<Str> {
        let mut out: Option<Str> = None;
        (|st: &mut ProcTapeState| -> () {
            out = st.last_raw_win.clone();
        })(&mut *self.state.lock());
        out
    }
    fn calls(&self) -> u64 {
        (|st: &mut ProcTapeState| st.calls)(&mut *self.state.lock())
    }
    fn record(&self, cmd: &Command) -> Output {
        let mut code: u8 = 0;
        let mut err: Str = Str::new();
        (|st: &mut ProcTapeState| -> () {
            st.calls += 1;
            st.last_program = cmd.program.clone();
            st.last_args = rt::clone_vec(&cmd.args);
            st.last_raw_win = cmd.raw_win_args.clone();
            code = st.next_code;
            err = st.next_stderr.clone();
        })(&mut *self.state.lock());
        Output {
            status: Exit::Code(code),
            stdout: Str::new(),
            stderr: err,
            timed_out: false,
            elapsed_ms: 0,
        }
    }
}

// std/test/host_helpers_tests.blood
#[cfg(test)]
#[cfg(test)]
pub struct TapeProcess;
#[cfg(test)]
impl TapeProcess {
    pub fn provide() -> rt::service::Provided {
        PROCESS.provide_fixed(&(&Self as &dyn Process))
    }
}
#[cfg(test)]
impl Process for TapeProcess {
    fn run_status(&self, cmd: &Command) -> Result<Output, IoError> {
        Ok(rt::proc_tape::record(cmd))
    }
    fn self_path(&self) -> Result<Str, IoError> {
        Err(rt::sys::io(IoKind::NotFound, ""))
    }
    fn pid(&self) -> u32 {
        1
    }
    fn kill(&self, _pid: u64, _sig: i32) -> Result<(), Errno> {
        Err(Errno { code: libc::ESRCH })
    }
    fn ignore_sigpipe(&self) {}
    fn exit(&self, _code: u8) {}
}

// std/test/layers_tests.blood
#[cfg(test)]
#[cfg(test)]
pub struct FailStdinForwardOut;
#[cfg(test)]
impl FailStdinForwardOut {
    pub fn provide() -> rt::service::Provided {
        STDIO.provide_fixed(&(&Self as &dyn Stdio))
    }
}
#[cfg(test)]
impl Stdio for FailStdinForwardOut {
    fn read_in(&self, _into: &mut Bytes) -> Result<u64, IoError> {
        Err(rt::sys::io_of(libc::EIO, "<stdin>"))
    }
    fn write_out(&self, bytes: &[u8]) -> Result<(), IoError> {
        rt::sys::stdio::write_out(bytes)
    }
    fn write_err_bytes(&self, bytes: &[u8]) -> Result<(), IoError> {
        rt::sys::stdio::write_err_bytes(bytes)
    }
    fn eprintln(&self, s: &str) {
        rt::sys::stdio::eprintln(s);
    }
    fn is_tty(&self, fd: i32) -> bool {
        rt::sys::stdio::is_tty(fd)
    }
}

// std/test/layers_tests.blood
#[cfg(test)]
#[cfg(test)]
pub struct OffsetTenClock;
#[cfg(test)]
impl OffsetTenClock {
    pub fn provide() -> rt::service::Provided {
        CLOCK.provide_fixed(&(&Self as &dyn Clock))
    }
}
#[cfg(test)]
impl Clock for OffsetTenClock {
    fn now(&self) -> u64 {
        rt::sys::clock::Test::reading() + 10
    }
    fn wall(&self) -> Timestamp {
        Timestamp {
            ns: (rt::sys::clock::Test::reading() + 10) as i64,
        }
    }
    fn zone_offset(&self, _t: Timestamp) -> Result<i64, IoError> {
        Ok(0)
    }
    fn sleep(&self, d: Duration) {
        rt::sys::clock::Test::advance(d);
    }
}

// std/test/memfs_tests.blood
#[cfg(test)]
#[cfg(test)]
pub struct RealisticStatMemFs;
#[cfg(test)]
impl RealisticStatMemFs {
    pub fn provide() -> rt::service::Provided {
        FS.provide_fixed(&(&Self as &dyn Fs))
    }
}
#[cfg(test)]
impl Fs for RealisticStatMemFs {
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
    fn stat(&self, path: &str) -> Result<Stat, IoError> {
        let st: Stat = rt::sys::fs::stat(path)?;
        Ok(Stat {
            kind: st.kind,
            len: st.len,
            modified: Timestamp {
                ns: 1_700_000_000_000_000_000,
            },
            inode: 777,
            inode_hi: 0,
            mode: 0,
            dev: 0,
            changed: Timestamp { ns: 0 },
            nlink: 0,
        })
    }
    /// The metadata of the file open as `fd` (`fstat`), in the shape `stat` answers for a path.
    /// A caller can compare its file_id with the path's without closing the descriptor.
    fn stat_fd(&self, fd: Fd) -> Result<Stat, IoError> {
        rt::sys::fs::stat_fd(fd)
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
    /// acquired, and if acquiring the new mode then fails, the previous lock is not restored. On
    /// Windows, byte-range modes (`Range*`, including `RangeTestExclusive`) overlapping the
    /// reserved sentinel byte `0x7FFF_FFFF_0000_0000` fail with `IoKind.Invalid` (`EINVAL`). To
    /// test a whole-file lock without waiting, open the file again and lock that descriptor with
    /// `.ExclusiveNonBlocking`: `IoKind.WouldBlock` means someone holds it.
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
    fn native_fd(&self, _fd: Fd) -> Option<NativeFileFd> {
        None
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
    fn stat_os(&self, path: &OsPath) -> Result<Stat, IoError> {
        let st: Stat = rt::sys::fs::stat_os(path)?;
        Ok(Stat {
            kind: st.kind,
            len: st.len,
            modified: Timestamp {
                ns: 1_700_000_000_000_000_000,
            },
            inode: 777,
            inode_hi: 0,
            mode: 0,
            dev: 0,
            changed: Timestamp { ns: 0 },
            nlink: 0,
        })
    }
    fn stat_follow_os(&self, path: &OsPath) -> Result<Stat, IoError> {
        let st: Stat = rt::sys::fs::stat_follow_os(path)?;
        Ok(Stat {
            kind: st.kind,
            len: st.len,
            modified: Timestamp {
                ns: 1_700_000_000_000_000_000,
            },
            inode: 777,
            inode_hi: 0,
            mode: 0,
            dev: 0,
            changed: Timestamp { ns: 0 },
            nlink: 0,
        })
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

// std/test/memfs_tests.blood
#[cfg(test)]
#[cfg(test)]
pub struct ForwardSetTimesMemFs;
#[cfg(test)]
impl ForwardSetTimesMemFs {
    pub fn provide() -> rt::service::Provided {
        FS.provide_fixed(&(&Self as &dyn Fs))
    }
}
#[cfg(test)]
impl Fs for ForwardSetTimesMemFs {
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
    /// The metadata of the file open as `fd` (`fstat`), in the shape `stat` answers for a path.
    /// A caller can compare its file_id with the path's without closing the descriptor.
    fn stat_fd(&self, fd: Fd) -> Result<Stat, IoError> {
        rt::sys::fs::stat_fd(fd)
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
    /// acquired, and if acquiring the new mode then fails, the previous lock is not restored. On
    /// Windows, byte-range modes (`Range*`, including `RangeTestExclusive`) overlapping the
    /// reserved sentinel byte `0x7FFF_FFFF_0000_0000` fail with `IoKind.Invalid` (`EINVAL`). To
    /// test a whole-file lock without waiting, open the file again and lock that descriptor with
    /// `.ExclusiveNonBlocking`: `IoKind.WouldBlock` means someone holds it.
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
    fn native_fd(&self, _fd: Fd) -> Option<NativeFileFd> {
        None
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

// std/time_tests.blood
#[cfg(test)]
#[cfg(test)]
pub struct PlusTwoZone;
#[cfg(test)]
impl PlusTwoZone {
    pub fn provide() -> rt::service::Provided {
        CLOCK.provide_fixed(&(&Self as &dyn Clock))
    }
}
#[cfg(test)]
impl Clock for PlusTwoZone {
    fn now(&self) -> u64 {
        0
    }
    fn wall(&self) -> Timestamp {
        Timestamp { ns: 0 }
    }
    fn zone_offset(&self, _t: Timestamp) -> Result<i64, IoError> {
        Ok(7200)
    }
    fn sleep(&self, _d: Duration) {}
}

// std/io_tests.blood
#[cfg(test)]
#[cfg(test)]
pub trait StdioRecordLog: Send + Sync {
    fn count(&self) -> u64 {
        rt::service::undefined("StdioRecordLog.count")
    }
    fn take_chunks(&self) -> Vec<Bytes> {
        rt::service::undefined("StdioRecordLog.take_chunks")
    }
}
#[cfg(test)]
pub static STDIO_RECORD_LOG: rt::service::Service<dyn StdioRecordLog> = rt::service::Service::new();

// std/memdb_layer_tests.blood
#[cfg(test)]
#[cfg(test)]
pub trait KvClock: Send + Sync {
    fn tick(&self) -> u64 {
        rt::service::undefined("KvClock.tick")
    }
}
#[cfg(test)]
pub static KV_CLOCK: rt::service::Service<dyn KvClock> = rt::service::Service::new();

// std/memdb_layer_tests.blood
#[cfg(test)]
#[cfg(test)]
pub trait KvPrefix: Send + Sync {
    fn tag(&self) -> u64 {
        rt::service::undefined("KvPrefix.tag")
    }
}
#[cfg(test)]
pub static KV_PREFIX: rt::service::Service<dyn KvPrefix> = rt::service::Service::new();

// std/sim/fs_tests.blood
#[cfg(test)]
#[cfg(test)]
pub trait SimCopySpyCtrl: Send + Sync {
    fn reset_trace(&self, fail_resolve_at: u64) {
        rt::service::undefined("SimCopySpyCtrl.reset_trace")
    }
    fn take_trace(&self) -> Vec<Str> {
        rt::service::undefined("SimCopySpyCtrl.take_trace")
    }
    fn read_live(&self, path: &str) -> Vec<u8> {
        rt::service::undefined("SimCopySpyCtrl.read_live")
    }
}
#[cfg(test)]
pub static SIM_COPY_SPY_CTRL: rt::service::Service<dyn SimCopySpyCtrl> =
    rt::service::Service::new();

// std/sys_host_tests.blood
#[cfg(test)]
/// Supplies the `Stat` returned for descriptor `0` by `StdinStubFs`.
#[cfg(test)]
pub trait StdinFixture: Send + Sync {
    fn meta(&self) -> Option<Stat> {
        rt::service::undefined("StdinFixture.meta")
    }
}
#[cfg(test)]
pub static STDIN_FIXTURE: rt::service::Service<dyn StdinFixture> = rt::service::Service::new();

// std/sys_host_tests.blood
#[cfg(test)]
#[cfg(test)]
pub trait WhichFsTape: Send + Sync {
    fn add(&self, path: &str, kind: FileKind, mode: u16, target: &str) {
        rt::service::undefined("WhichFsTape.add")
    }
    fn stat(&self, path: &str) -> Result<Stat, IoError> {
        rt::service::undefined("WhichFsTape.stat")
    }
    fn resolve(&self, path: &str) -> Result<Str, IoError> {
        rt::service::undefined("WhichFsTape.resolve")
    }
}
#[cfg(test)]
pub static WHICH_FS_TAPE: rt::service::Service<dyn WhichFsTape> = rt::service::Service::new();

// std/sys_host_tests.blood
#[cfg(test)]
#[cfg(test)]
pub trait MockTtyControl: Send + Sync {
    fn reset(&self) {
        rt::service::undefined("MockTtyControl.reset")
    }
    fn set_fail_raw(&self, code: Option<i32>) {
        rt::service::undefined("MockTtyControl.set_fail_raw")
    }
    fn set_fail_restore(&self, code: Option<i32>) {
        rt::service::undefined("MockTtyControl.set_fail_restore")
    }
    fn set_saved(&self, mode: TtyMode) {
        rt::service::undefined("MockTtyControl.set_saved")
    }
    fn snapshot(&self) -> MockTtyState {
        rt::service::undefined("MockTtyControl.snapshot")
    }
}
#[cfg(test)]
pub static MOCK_TTY_CONTROL: rt::service::Service<dyn MockTtyControl> = rt::service::Service::new();

// std/sys_host_tests.blood
#[cfg(test)]
#[cfg(test)]
pub trait StepStdioControl: Send + Sync {
    fn feed(&self, bytes: &[u8]) {
        rt::service::undefined("StepStdioControl.feed")
    }
    fn fail_with(&self, at: u64, code: i32) {
        rt::service::undefined("StepStdioControl.fail_with")
    }
    fn reads_pos(&self) -> u64 {
        rt::service::undefined("StepStdioControl.reads_pos")
    }
}
#[cfg(test)]
pub static STEP_STDIO_CONTROL: rt::service::Service<dyn StepStdioControl> =
    rt::service::Service::new();

// std/sys_host_tests.blood
#[cfg(test)]
#[cfg(test)]
pub trait NewlineFailStdioControl: Send + Sync {
    fn feed(&self, bytes: &[u8]) {
        rt::service::undefined("NewlineFailStdioControl.feed")
    }
    fn err_write_count(&self) -> u64 {
        rt::service::undefined("NewlineFailStdioControl.err_write_count")
    }
}
#[cfg(test)]
pub static NEWLINE_FAIL_STDIO_CONTROL: rt::service::Service<dyn NewlineFailStdioControl> =
    rt::service::Service::new();

// std/sys_host_tests.blood
#[cfg(test)]
#[cfg(test)]
pub trait TtyTestTtyTestPtyStdioControl: Send + Sync {
    fn setup(&self, master: i32, slave: i32, payload: &[u8]) {
        rt::service::undefined("TtyTestTtyTestPtyStdioControl.setup")
    }
    fn stderr_text(&self) -> Result<Str, Malformed> {
        rt::service::undefined("TtyTestTtyTestPtyStdioControl.stderr_text")
    }
}
#[cfg(test)]
pub static TTY_TEST_TTY_TEST_PTY_STDIO_CONTROL: rt::service::Service<
    dyn TtyTestTtyTestPtyStdioControl,
> = rt::service::Service::new();

// std/sys_host_tests.blood
#[cfg(test)]
#[cfg(test)]
pub trait RawErrFdControl: Send + Sync {
    fn set_fd(&self, fd: i32) {
        rt::service::undefined("RawErrFdControl.set_fd")
    }
}
#[cfg(test)]
pub static RAW_ERR_FD_CONTROL: rt::service::Service<dyn RawErrFdControl> =
    rt::service::Service::new();

// std/sys_host_tests.blood
#[cfg(test)]
#[cfg(test)]
pub trait RecordingStdioControl: Send + Sync {
    fn reset(&self, data: &[u8], chunk_cap: u64) {
        rt::service::undefined("RecordingStdioControl.reset")
    }
    fn left(&self) -> u64 {
        rt::service::undefined("RecordingStdioControl.left")
    }
    fn pulled(&self) -> u64 {
        rt::service::undefined("RecordingStdioControl.pulled")
    }
    fn peak_cap(&self) -> u64 {
        rt::service::undefined("RecordingStdioControl.peak_cap")
    }
    fn max_ask(&self) -> u64 {
        rt::service::undefined("RecordingStdioControl.max_ask")
    }
}
#[cfg(test)]
pub static RECORDING_STDIO_CONTROL: rt::service::Service<dyn RecordingStdioControl> =
    rt::service::Service::new();

// std/sys_host_tests.blood
#[cfg(test)]
#[cfg(test)]
pub trait SimWinConsoleControl: Send + Sync {
    fn reset(&self, units: &[u16], handle: u64) {
        rt::service::undefined("SimWinConsoleControl.reset")
    }
    fn reads(&self) -> u64 {
        rt::service::undefined("SimWinConsoleControl.reads")
    }
}
#[cfg(test)]
pub static SIM_WIN_CONSOLE_CONTROL: rt::service::Service<dyn SimWinConsoleControl> =
    rt::service::Service::new();

// std/sys/fs_tests.blood
#[cfg(test)]
#[cfg(test)]
pub trait AtomicFaultCtrl: Send + Sync {
    fn reset(&self, cfg: AtomicFaultCfg) {
        rt::service::undefined("AtomicFaultCtrl.reset")
    }
    fn snapshot(&self) -> AtomicFaultCfg {
        rt::service::undefined("AtomicFaultCtrl.snapshot")
    }
    fn on_open_new(&self) -> bool {
        rt::service::undefined("AtomicFaultCtrl.on_open_new")
    }
    fn on_write(&self) -> bool {
        rt::service::undefined("AtomicFaultCtrl.on_write")
    }
    fn on_close(&self) -> bool {
        rt::service::undefined("AtomicFaultCtrl.on_close")
    }
    fn on_rename(&self) -> bool {
        rt::service::undefined("AtomicFaultCtrl.on_rename")
    }
    fn on_remove(&self) {
        rt::service::undefined("AtomicFaultCtrl.on_remove")
    }
    fn on_sync(&self, how: SyncMode) -> bool {
        rt::service::undefined("AtomicFaultCtrl.on_sync")
    }
    fn on_sync_dir(&self) -> bool {
        rt::service::undefined("AtomicFaultCtrl.on_sync_dir")
    }
}
#[cfg(test)]
pub static ATOMIC_FAULT_CTRL: rt::service::Service<dyn AtomicFaultCtrl> =
    rt::service::Service::new();

// std/sys/fs_tests.blood
#[cfg(test)]
#[cfg(test)]
pub trait GrowingReadCtrl: Send + Sync {
    fn reset(&self, cfg: GrowingReadState) {
        rt::service::undefined("GrowingReadCtrl.reset")
    }
    fn counts(&self) -> (u64, u64, u64, u64) {
        rt::service::undefined("GrowingReadCtrl.counts")
    }
    fn last_how(&self) -> Option<OpenHow> {
        rt::service::undefined("GrowingReadCtrl.last_how")
    }
    fn on_open(&self, how: OpenHow) {
        rt::service::undefined("GrowingReadCtrl.on_open")
    }
    fn on_stat_fd(&self) -> (Option<IoKind>, Stat) {
        rt::service::undefined("GrowingReadCtrl.on_stat_fd")
    }
    fn on_read_some(&self) -> (Option<IoKind>, u64) {
        rt::service::undefined("GrowingReadCtrl.on_read_some")
    }
    fn on_close(&self) {
        rt::service::undefined("GrowingReadCtrl.on_close")
    }
}
#[cfg(test)]
pub static GROWING_READ_CTRL: rt::service::Service<dyn GrowingReadCtrl> =
    rt::service::Service::new();

// std/sys/fs/lock_tests.blood
#[cfg(test)]
#[cfg(test)]
pub trait FsProbeControl: Send + Sync {
    fn reset(&self) {
        rt::service::undefined("FsProbeControl.reset")
    }
    fn set_error_path(&self, path: &str) {
        rt::service::undefined("FsProbeControl.set_error_path")
    }
    fn error_path(&self) -> Str {
        rt::service::undefined("FsProbeControl.error_path")
    }
    fn set_open_error(&self, kind: Option<IoKind>) {
        rt::service::undefined("FsProbeControl.set_open_error")
    }
    fn set_unlock_error(&self, kind: Option<IoKind>) {
        rt::service::undefined("FsProbeControl.set_unlock_error")
    }
    fn set_stat_fault(&self, fault: StatFault) {
        rt::service::undefined("FsProbeControl.set_stat_fault")
    }
    fn set_lock_fault(&self, fault: LockFault) {
        rt::service::undefined("FsProbeControl.set_lock_fault")
    }
    fn record_open(&self, path: &str, how: OpenHow) -> Option<IoKind> {
        rt::service::undefined("FsProbeControl.record_open")
    }
    fn record_opened_fd(&self, raw: i32) {
        rt::service::undefined("FsProbeControl.record_opened_fd")
    }
    fn record_stat(&self) -> StatFault {
        rt::service::undefined("FsProbeControl.record_stat")
    }
    fn record_lock(&self, how: FlockMode) -> Option<IoKind> {
        rt::service::undefined("FsProbeControl.record_lock")
    }
    fn record_unlock(&self) -> Option<IoKind> {
        rt::service::undefined("FsProbeControl.record_unlock")
    }
    fn record_close(&self, raw: i32) {
        rt::service::undefined("FsProbeControl.record_close")
    }
    fn snapshot(&self) -> Record {
        rt::service::undefined("FsProbeControl.snapshot")
    }
}
#[cfg(test)]
pub static FS_PROBE_CONTROL: rt::service::Service<dyn FsProbeControl> = rt::service::Service::new();

// std/sys/fs/os_tests.blood
#[cfg(test)]
#[cfg(test)]
pub trait DirProbe: Send + Sync {
    fn saw_once(&self, path: &str, mode: u32) -> bool {
        rt::service::undefined("DirProbe.saw_once")
    }
}
#[cfg(test)]
pub static DIR_PROBE: rt::service::Service<dyn DirProbe> = rt::service::Service::new();

// std/test/host_helpers_tests.blood
#[cfg(test)]
#[cfg(test)]
pub trait ProcTape: Send + Sync {
    fn set_reply(&self, code: u8, stderr: &str) {
        rt::service::undefined("ProcTape.set_reply")
    }
    fn last_program(&self) -> Str {
        rt::service::undefined("ProcTape.last_program")
    }
    fn last_args(&self) -> Vec<Str> {
        rt::service::undefined("ProcTape.last_args")
    }
    fn last_raw_win(&self) -> Option<Str> {
        rt::service::undefined("ProcTape.last_raw_win")
    }
    fn calls(&self) -> u64 {
        rt::service::undefined("ProcTape.calls")
    }
    fn record(&self, cmd: &Command) -> Output {
        rt::service::undefined("ProcTape.record")
    }
}
#[cfg(test)]
pub static PROC_TAPE: rt::service::Service<dyn ProcTape> = rt::service::Service::new();
