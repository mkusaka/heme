//! Translated from `std.sys.fs`.
pub use crate::made::types::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/test.blood
/// A deterministic read-only empty `Fs` for tests: `"/"` and `"."` are empty directories, every
/// other read fails `NotFound`, and every write or mutation fails `Denied`.
pub struct Empty;
impl Empty {
    pub fn provide() -> rt::service::Provided {
        FS.provide_fixed(&(&Self as &dyn Fs))
    }
}
impl Fs for Empty {
    fn read(&self, path: &str) -> Result<Vec<u8>, IoError> {
        let kind: IoKind = if rt::path::is_root(path) {
            IoKind::IsDir
        } else {
            IoKind::NotFound
        };
        Err(rt::sys::io(kind, path))
    }
    fn read_into(&self, path: &str, into: &mut Bytes) -> Result<(), IoError> {
        let kind: IoKind = if rt::path::is_root(path) {
            IoKind::IsDir
        } else {
            IoKind::NotFound
        };
        Err(rt::sys::io(kind, path))
    }
    fn read_text(&self, path: &str) -> Result<Str, rt::OneOf2<IoError, Malformed>> {
        let kind: IoKind = if rt::path::is_root(path) {
            IoKind::IsDir
        } else {
            IoKind::NotFound
        };
        Err(rt::OneOf2::A(rt::sys::io(kind, path)))
    }
    fn write(&self, path: &str, bytes: &Vec<u8>) -> Result<(), IoError> {
        Err(rt::sys::io(IoKind::Denied, path))
    }
    fn list(&self, dir: &str) -> Result<Vec<DirEntry>, IoError> {
        if rt::path::is_root(dir) {
            Ok(Vec::new())
        } else {
            Err(rt::sys::io(IoKind::NotFound, dir))
        }
    }
    fn stat(&self, path: &str) -> Result<Stat, IoError> {
        if rt::path::is_root(path) {
            Ok(Stat {
                kind: FileKind::Dir,
                len: 0,
                modified: Timestamp { ns: 0 },
                inode: 0,
                inode_hi: 0,
                mode: 0,
                dev: 0,
                changed: Timestamp { ns: 0 },
                nlink: 0,
            })
        } else {
            Err(rt::sys::io(IoKind::NotFound, path))
        }
    }
    fn stat_fd(&self, fd: Fd) -> Result<Stat, IoError> {
        Err(rt::sys::io(IoKind::Invalid, ""))
    }
    fn remove(&self, path: &str) -> Result<(), IoError> {
        Err(rt::sys::io(IoKind::Denied, path))
    }
    fn rename(&self, from: &str, to: &str) -> Result<(), IoError> {
        Err(rt::sys::io(IoKind::Denied, from))
    }
    fn create_dir_mode(&self, path: &str, _mode: u32) -> Result<(), IoError> {
        Err(rt::sys::io(IoKind::Denied, path))
    }
    fn read_link(&self, path: &str) -> Result<Str, IoError> {
        let kind: IoKind = if rt::path::is_root(path) {
            IoKind::Invalid
        } else {
            IoKind::NotFound
        };
        Err(rt::sys::io(kind, path))
    }
    fn resolve(&self, path: &str) -> Result<Str, IoError> {
        if path.is_empty() {
            Err(rt::sys::io(IoKind::NotFound, path))
        } else {
            Ok(rt::path::normalize(path))
        }
    }
    fn exists(&self, path: &str) -> Result<bool, IoError> {
        Ok(rt::path::is_root(path))
    }
    /// The roots already stand, so making one is done; any other directory is a mutation.
    fn make_dir_all(&self, path: &str) -> Result<(), IoError> {
        if !rt::path::is_root(path) {
            return Err(rt::sys::io(IoKind::Denied, path));
        };
        Ok(())
    }
    fn remove_tree(&self, path: &str) -> Result<(), IoError> {
        Err(rt::sys::io(IoKind::Denied, path))
    }
    fn open(&self, path: &str, how: OpenHow) -> Result<Fd, IoError> {
        let kind: IoKind = if !matches!(
            how,
            OpenHow::Read | OpenHow::ReadNonBlock | OpenHow::ReadNonBlockNoFollow
        ) {
            IoKind::Denied
        } else if rt::path::is_root(path) {
            IoKind::IsDir
        } else {
            IoKind::NotFound
        };
        Err(rt::sys::io(kind, path))
    }
    /// `std.sys.Fs.Empty` opens no descriptor, so every descriptor op fails `Invalid`, and `close`
    /// hands one it never opened back unclosed.
    fn read_some(&self, fd: Fd, into: &mut Bytes) -> Result<u64, IoError> {
        Err(rt::sys::io(IoKind::Invalid, ""))
    }
    fn write_all(&self, fd: Fd, bytes: &[u8]) -> Result<(), IoError> {
        Err(rt::sys::io(IoKind::Invalid, ""))
    }
    fn sync(&self, fd: Fd, how: SyncMode) -> Result<(), IoError> {
        Err(rt::sys::io(IoKind::Invalid, ""))
    }
    fn lock(&self, fd: Fd, how: FlockMode) -> Result<(), IoError> {
        Err(rt::sys::io(IoKind::Invalid, ""))
    }
    fn size(&self, fd: Fd) -> Result<u64, IoError> {
        Err(rt::sys::io(IoKind::Invalid, ""))
    }
    fn read_at(&self, fd: Fd, at: u64, len: u64, into: &mut Bytes) -> Result<u64, IoError> {
        Err(rt::sys::io(IoKind::Invalid, ""))
    }
    fn write_at(&self, fd: Fd, at: u64, bytes: &[u8]) -> Result<u64, IoError> {
        Err(rt::sys::io(IoKind::Invalid, ""))
    }
    fn truncate(&self, fd: Fd, len: u64) -> Result<(), IoError> {
        Err(rt::sys::io(IoKind::Invalid, ""))
    }
    fn temp_seed(&self, _leaf: &str) -> (i32, u64) {
        (0, 0)
    }
    fn copy_file_with(&self, _from: &str, to: &str, _opts: CopyOptions) -> Result<u64, IoError> {
        Err(rt::sys::io(IoKind::Denied, to))
    }
    fn native_fd(&self, _fd: Fd) -> Option<NativeFileFd> {
        None
    }
    fn close(&self, fd: Fd) -> Result<(), IoError> {
        let _ = rt::os::into_raw(fd);
        Err(rt::sys::io(IoKind::Invalid, ""))
    }
    fn open_mode_os(&self, path: &OsPath, how: OpenHow, _mode: u32) -> Result<Fd, IoError> {
        let k: Str = rt::sys::os_path_vkey(path)?;
        let kind: IoKind = if !matches!(
            how,
            OpenHow::Read | OpenHow::ReadNonBlock | OpenHow::ReadNonBlockNoFollow
        ) {
            IoKind::Denied
        } else if rt::path::is_root(&k) {
            IoKind::IsDir
        } else {
            IoKind::NotFound
        };
        Err(rt::sys::io(kind, &path.display_safe()))
    }
    fn read_into_os(&self, path: &OsPath, _into: &mut Bytes) -> Result<(), IoError> {
        let k: Str = rt::sys::os_path_vkey(path)?;
        let kind: IoKind = if rt::path::is_root(&k) {
            IoKind::IsDir
        } else {
            IoKind::NotFound
        };
        Err(rt::sys::io(kind, &path.display_safe()))
    }
    fn write_os(&self, path: &OsPath, _bytes: &Vec<u8>) -> Result<(), IoError> {
        let _ = rt::sys::os_path_vkey(path)?;
        Err(rt::sys::io(IoKind::Denied, &path.display_safe()))
    }
    fn stat_os(&self, path: &OsPath) -> Result<Stat, IoError> {
        let k: Str = rt::sys::os_path_vkey(path)?;
        if rt::path::is_root(&k) {
            Ok(Stat {
                kind: FileKind::Dir,
                len: 0,
                modified: Timestamp { ns: 0 },
                inode: 0,
                inode_hi: 0,
                mode: 0,
                dev: 0,
                changed: Timestamp { ns: 0 },
                nlink: 0,
            })
        } else {
            Err(rt::sys::io(IoKind::NotFound, &path.display_safe()))
        }
    }
    fn stat_follow_os(&self, path: &OsPath) -> Result<Stat, IoError> {
        let k: Str = rt::sys::os_path_vkey(path)?;
        if rt::path::is_root(&k) {
            Ok(Stat {
                kind: FileKind::Dir,
                len: 0,
                modified: Timestamp { ns: 0 },
                inode: 0,
                inode_hi: 0,
                mode: 0,
                dev: 0,
                changed: Timestamp { ns: 0 },
                nlink: 0,
            })
        } else {
            Err(rt::sys::io(IoKind::NotFound, &path.display_safe()))
        }
    }
    fn exists_os(&self, path: &OsPath) -> Result<bool, IoError> {
        let k: Str = rt::sys::os_path_vkey(path)?;
        Ok(rt::path::is_root(&k))
    }
    fn remove_os(&self, path: &OsPath) -> Result<(), IoError> {
        let _ = rt::sys::os_path_vkey(path)?;
        Err(rt::sys::io(IoKind::Denied, &path.display_safe()))
    }
    fn rename_os(&self, from: &OsPath, to: &OsPath) -> Result<(), IoError> {
        let _ = rt::sys::os_path_vkey(from)?;
        let _ = rt::sys::os_path_vkey(to)?;
        Err(rt::sys::io(IoKind::Denied, &from.display_safe()))
    }
    fn link_os(&self, from: &OsPath, to: &OsPath) -> Result<(), IoError> {
        let _ = rt::sys::os_path_vkey(from)?;
        let _ = rt::sys::os_path_vkey(to)?;
        Err(rt::sys::io(IoKind::Denied, &to.display_safe()))
    }
    fn create_dir_mode_os(&self, path: &OsPath, _mode: u32) -> Result<(), IoError> {
        let _ = rt::sys::os_path_vkey(path)?;
        Err(rt::sys::io(IoKind::Denied, &path.display_safe()))
    }
    fn sync_dir_os(&self, dir: &OsPath) -> Result<(), IoError> {
        let eff: OsPath = if dir.len() == 0 {
            rt::OsPath::from_str(".")
        } else {
            dir.clone()
        };
        let k: Str = rt::sys::os_path_vkey(&eff)?;
        if rt::path::is_root(&k) {
            Ok(())
        } else {
            Err(rt::sys::io(IoKind::NotFound, &dir.display_safe()))
        }
    }
    fn mmap_ro_os(&self, path: &OsPath) -> Result<ReadMap, IoError> {
        let k: Str = rt::sys::os_path_vkey(path)?;
        let kind: IoKind = if rt::path::is_root(&k) {
            IoKind::IsDir
        } else {
            IoKind::NotFound
        };
        Err(rt::sys::io(kind, &path.display_safe()))
    }
    fn mmap_ro_fd(&self, _fd: Fd) -> Result<ReadMap, IoError> {
        Err(rt::sys::io(IoKind::Invalid, ""))
    }
    fn mmap_shm_ro_fd(&self, _fd: Fd) -> Result<SharedReadMap, IoError> {
        Err(rt::sys::io(IoKind::Invalid, ""))
    }
}

// std/sys/fs.blood
pub fn read(path: &str) -> Result<Vec<u8>, IoError> {
    match FS.active() {
        Some(layer) => layer.read(path),
        None => SystemFs.read(path),
    }
}
/// Appends the whole file at `path` to `into`, so a caller reading many files reuses one
/// buffer. A failure leaves the bytes and length of `into` as they were; its capacity may
/// have grown.
pub fn read_into(path: &str, into: &mut Bytes) -> Result<(), IoError> {
    match FS.active() {
        Some(layer) => layer.read_into(path, into),
        None => SystemFs.read_into(path, into),
    }
}
pub fn read_text(path: &str) -> Result<Str, rt::OneOf2<IoError, Malformed>> {
    match FS.active() {
        Some(layer) => layer.read_text(path),
        None => SystemFs.read_text(path),
    }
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
pub fn write(path: &str, bytes: &Vec<u8>) -> Result<(), IoError> {
    match FS.active() {
        Some(layer) => layer.write(path, bytes),
        None => SystemFs.write(path, bytes),
    }
}
/// What `dir` holds, without `.`, `..` or names that aren't UTF-8. [[std.sys.SystemFs]] sorts it
/// by name.
pub fn list(dir: &str) -> Result<Vec<DirEntry>, IoError> {
    match FS.active() {
        Some(layer) => layer.list(dir),
        None => SystemFs.list(dir),
    }
}
/// Lists `dir` as [[std.sys.Fs.list]] does, plus the raw bytes of any entry name that is not
/// valid UTF-8 (`invalid`). UTF-8-only virtual layers inherit empty `invalid` via `list`.
pub fn list_lossless(dir: &str) -> Result<DirListing, IoError> {
    match FS.active() {
        Some(layer) => layer.list_lossless(dir),
        None => {
            rt::service::no_layer();
            SystemFs.list_lossless(dir)
        }
    }
}
/// Metadata for `path` itself, the entry a symbolic link is rather than its target (`lstat`):
/// a link answers `kind = FileKind.Symlink`, so a caller tells the two apart. [[std.sys.Fs.lstat]]
/// spells the same guarantee for code where the `lstat` answer is the point.
pub fn stat(path: &str) -> Result<Stat, IoError> {
    match FS.active() {
        Some(layer) => layer.stat(path),
        None => SystemFs.stat(path),
    }
}
/// The metadata of the file open as `fd` (`fstat`), in the shape `stat` answers for a path.
/// A caller can compare its file_id with the path's without closing the descriptor.
pub fn stat_fd(fd: Fd) -> Result<Stat, IoError> {
    match FS.active() {
        Some(layer) => layer.stat_fd(fd),
        None => SystemFs.stat_fd(fd),
    }
}
pub fn read_prealloc_fd(fd: Fd) -> u64 {
    match FS.active() {
        Some(layer) => layer.read_prealloc_fd(fd),
        None => SystemFs.read_prealloc_fd(fd),
    }
}
pub fn remove(path: &str) -> Result<(), IoError> {
    match FS.active() {
        Some(layer) => layer.remove(path),
        None => SystemFs.remove(path),
    }
}
pub fn rename(from: &str, to: &str) -> Result<(), IoError> {
    match FS.active() {
        Some(layer) => layer.rename(from, to),
        None => SystemFs.rename(from, to),
    }
}
/// Creates `path` atomically with permission bits `mode` (masked by umask; e.g. `0o700` = `448`
/// for private scratch directories). In-memory/simulated layers ignore POSIX mode bits.
pub fn create_dir_mode(path: &str, mode: u32) -> Result<(), IoError> {
    match FS.active() {
        Some(layer) => layer.create_dir_mode(path, mode),
        None => SystemFs.create_dir_mode(path, mode),
    }
}
pub fn read_link(path: &str) -> Result<Str, IoError> {
    match FS.active() {
        Some(layer) => layer.read_link(path),
        None => SystemFs.read_link(path),
    }
}
/// Resolves `path` against the working directory, expanding symbolic links and folding `.`
/// and `..`. Missing trailing components stay folded after their resolved prefix; an empty
/// path or a missing component before `..` fails `NotFound`, a non-directory parent
/// (including before `..`) fails `NotDir`, and a symlink cycle fails `ELOOP`. If the path
/// or a link in its final component ends in a separator or a `.` component, resolving
/// an existing non-directory fails `NotDir`.
pub fn resolve(path: &str) -> Result<Str, IoError> {
    match FS.active() {
        Some(layer) => layer.resolve(path),
        None => SystemFs.resolve(path),
    }
}
/// Whether anything stands at `path` (`lstat`, so a dangling symlink counts). A missing
/// entry, or a parent that is no directory, answers `false`; any other failure fails.
pub fn exists(path: &str) -> Result<bool, IoError> {
    match FS.active() {
        Some(layer) => layer.exists(path),
        None => SystemFs.exists(path),
    }
}
/// Makes the directory `path` and every missing one above it, like `mkdir -p`. A directory
/// or symlink already standing at a step is fine; anything else in the way fails `Exists`.
pub fn make_dir_all(path: &str) -> Result<(), IoError> {
    match FS.active() {
        Some(layer) => layer.make_dir_all(path),
        None => SystemFs.make_dir_all(path),
    }
}
/// Removes the file, link or whole directory tree at `path`, like `rm -r`, unlinking a
/// symlink and never following it. A `path` that is already gone is done, not a failure.
/// When removing an entry inside a directory fails, `IoError.path` names that entry.
pub fn remove_tree(path: &str) -> Result<(), IoError> {
    match FS.active() {
        Some(layer) => layer.remove_tree(path),
        None => SystemFs.remove_tree(path),
    }
}
/// Opens `path` as `how` asks (permission bits `0644` when it creates the file). The
/// descriptor is close-on-exec, and `close` is the only way to give it back.
pub fn open(path: &str, how: OpenHow) -> Result<Fd, IoError> {
    match FS.active() {
        Some(layer) => layer.open(path, how),
        None => SystemFs.open(path, how),
    }
}
/// Reads once from `fd` onto the end of `into` (`std.bytes.Bytes.read_from_fd`): how many
/// bytes landed, `0` at end of file.
pub fn read_some(fd: Fd, into: &mut Bytes) -> Result<u64, IoError> {
    match FS.active() {
        Some(layer) => layer.read_some(fd, into),
        None => SystemFs.read_some(fd, into),
    }
}
/// Writes all of `bytes` to `fd`.
pub fn write_all(fd: Fd, bytes: &[u8]) -> Result<(), IoError> {
    match FS.active() {
        Some(layer) => layer.write_all(fd, bytes),
        None => SystemFs.write_all(fd, bytes),
    }
}
/// Flushes `fd`'s written bytes as `how` asks (`std.os.sync_as`).
pub fn sync(fd: Fd, how: SyncMode) -> Result<(), IoError> {
    match FS.active() {
        Some(layer) => layer.sync(fd, how),
        None => SystemFs.sync(fd, how),
    }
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
pub fn lock(fd: Fd, how: FlockMode) -> Result<(), IoError> {
    match FS.active() {
        Some(layer) => layer.lock(fd, how),
        None => SystemFs.lock(fd, how),
    }
}
/// The size in bytes of the file open as `fd` (`fstat`).
pub fn size(fd: Fd) -> Result<u64, IoError> {
    match FS.active() {
        Some(layer) => layer.size(fd),
        None => SystemFs.size(fd),
    }
}
/// Appends up to `len` bytes of the file open as `fd`, from file offset `at`, to `into`
/// (`pread`, so the descriptor's own offset is neither read nor moved): how many landed,
/// fewer than `len` only at end of file. A failure leaves `into` as it was.
pub fn read_at(fd: Fd, at: u64, len: u64, into: &mut Bytes) -> Result<u64, IoError> {
    match FS.active() {
        Some(layer) => layer.read_at(fd, at, len, into),
        None => SystemFs.read_at(fd, at, len, into),
    }
}
/// Writes all of `bytes` to the file open as `fd` starting at file offset `at` (`pwrite`, so
/// the descriptor's own offset is neither read nor moved), returning `bytes.len` once all bytes
/// have landed. Rejects `at > MAX_FILE_LEN`, `at + bytes.len > MAX_FILE_LEN`, `OpenHow.Append`
/// (`Invalid` / `EINVAL`), and read-only descriptors (`io_of(EBADF)`).
pub fn write_at(fd: Fd, at: u64, bytes: &[u8]) -> Result<u64, IoError> {
    match FS.active() {
        Some(layer) => layer.write_at(fd, at, bytes),
        None => SystemFs.write_at(fd, at, bytes),
    }
}
/// Cuts or extends the file open as `fd` to exactly `len` bytes (`ftruncate`); an
/// extension reads back as zeros.
pub fn truncate(fd: Fd, len: u64) -> Result<(), IoError> {
    match FS.active() {
        Some(layer) => layer.truncate(fd, len),
        None => SystemFs.truncate(fd, len),
    }
}
/// Returns `(pid, nonce)` to seed exclusive sibling temp filenames beside `leaf` in
/// [[std.sys.Fs.write_atomic]]: real `(getpid, temp_nonce)` on host filesystems and
/// deterministic `(0, 0)` on virtual or simulated filesystems.
pub fn temp_seed(leaf: &str) -> (i32, u64) {
    match FS.active() {
        Some(layer) => layer.temp_seed(leaf),
        None => SystemFs.temp_seed(leaf),
    }
}
/// Copies the regular file at `from` to `to` under `opts`, answering the bytes copied.
/// Never follows symlinks at either end, rejects self-copy/hardlinks, and publishes atomically.
pub fn copy_file_with(from: &str, to: &str, opts: CopyOptions) -> Result<u64, IoError> {
    match FS.active() {
        Some(layer) => layer.copy_file_with(from, to, opts),
        None => SystemFs.copy_file_with(from, to, opts),
    }
}
/// Opaque [[std.sys.NativeFileFd]] witness carrying a non-owning borrow of `fd` when it names
/// a real OS descriptor handled by [[std.sys.SystemFs]] (`Some`), or `None` for virtual,
/// in-memory or simulated layers whose descriptors are not kernel file descriptors.
pub fn native_fd(fd: Fd) -> Option<NativeFileFd> {
    match FS.active() {
        Some(layer) => layer.native_fd(fd),
        None => SystemFs.native_fd(fd),
    }
}
/// Whether the caller may create, write, rename and remove entries directly beneath
/// this directory and its pinned subdirectories using native descriptor-relative calls.
/// A reopened directory must match the still-open `dir` by file identity. Forwarding
/// [[std.sys.Fs.native_fd]] alone leaves these mutations under layer control.
pub fn allow_native_child_mutations(_dir: Fd) -> bool {
    match FS.active() {
        Some(layer) => layer.allow_native_child_mutations(_dir),
        None => SystemFs.allow_native_child_mutations(_dir),
    }
}
/// Sealed token gating the file-watcher helpers (`std.sys.pal_watch_*`), which call the system
/// directly with paths and descriptor numbers of the caller's choosing. Defaults to `None` (and
/// `priv` prevents external calls and implicit `..` forwarding), so a layer that narrows
/// `std.sys.Fs` turns them off; only [[std.sys.SystemFs]] returns `Some`.
pub fn native_watch_token() -> Option<NativeWatchToken> {
    match FS.active() {
        Some(layer) => layer.native_watch_token(),
        None => SystemFs.native_watch_token(),
    }
}
pub fn close(fd: Fd) -> Result<(), IoError> {
    match FS.active() {
        Some(layer) => layer.close(fd),
        None => SystemFs.close(fd),
    }
}
/// Opens lossless `OsPath` `path` as `how` asks with explicit POSIX permission bits `mode`
/// when creating a new file (ignored on virtual/in-memory layers).
pub fn open_mode_os(path: &OsPath, how: OpenHow, mode: u32) -> Result<Fd, IoError> {
    match FS.active() {
        Some(layer) => layer.open_mode_os(path, how, mode),
        None => SystemFs.open_mode_os(path, how, mode),
    }
}
/// Appends the whole file at lossless `OsPath` `path` to `into`.
pub fn read_into_os(path: &OsPath, into: &mut Bytes) -> Result<(), IoError> {
    match FS.active() {
        Some(layer) => layer.read_into_os(path, into),
        None => SystemFs.read_into_os(path, into),
    }
}
/// Durably writes `bytes` to lossless `OsPath` `path` (`save_atomic`).
pub fn write_os(path: &OsPath, bytes: &Vec<u8>) -> Result<(), IoError> {
    match FS.active() {
        Some(layer) => layer.write_os(path, bytes),
        None => SystemFs.write_os(path, bytes),
    }
}
/// Metadata for lossless `OsPath` `path` itself without following a final symbolic link (`lstat`).
pub fn stat_os(path: &OsPath) -> Result<Stat, IoError> {
    match FS.active() {
        Some(layer) => layer.stat_os(path),
        None => SystemFs.stat_os(path),
    }
}
/// Metadata for lossless `OsPath` `path` following symbolic links (`stat`).
pub fn stat_follow_os(path: &OsPath) -> Result<Stat, IoError> {
    match FS.active() {
        Some(layer) => layer.stat_follow_os(path),
        None => SystemFs.stat_follow_os(path),
    }
}
/// Whether anything stands at lossless `OsPath` `path` (`lstat`, so a dangling symlink counts).
pub fn exists_os(path: &OsPath) -> Result<bool, IoError> {
    match FS.active() {
        Some(layer) => layer.exists_os(path),
        None => SystemFs.exists_os(path),
    }
}
/// Removes the file, symlink, or empty directory at lossless `OsPath` `path`.
pub fn remove_os(path: &OsPath) -> Result<(), IoError> {
    match FS.active() {
        Some(layer) => layer.remove_os(path),
        None => SystemFs.remove_os(path),
    }
}
/// Atomically renames lossless `OsPath` `from` over `to`.
pub fn rename_os(from: &OsPath, to: &OsPath) -> Result<(), IoError> {
    match FS.active() {
        Some(layer) => layer.rename_os(from, to),
        None => SystemFs.rename_os(from, to),
    }
}
/// Hard-links lossless `OsPath` `from` to `to`, failing `Exists` if `to` already exists.
pub fn link_os(from: &OsPath, to: &OsPath) -> Result<(), IoError> {
    match FS.active() {
        Some(layer) => layer.link_os(from, to),
        None => SystemFs.link_os(from, to),
    }
}
/// Creates a symbolic link at `link` pointing to `target` (`symlinkat(2)` on POSIX). Fails
/// `ENOSYS` on Windows, WASM, and virtual layers unless overridden (implemented by
/// [[std.sys.MemFs]] and [[std.sys.SimFs]]).
pub fn symlink(_target: &str, link: &str) -> Result<(), IoError> {
    match FS.active() {
        Some(layer) => layer.symlink(_target, link),
        None => {
            rt::service::no_layer();
            SystemFs.symlink(_target, link)
        }
    }
}
/// Creates directory at lossless `OsPath` `path` with permission bits `mode`.
pub fn create_dir_mode_os(path: &OsPath, mode: u32) -> Result<(), IoError> {
    match FS.active() {
        Some(layer) => layer.create_dir_mode_os(path, mode),
        None => SystemFs.create_dir_mode_os(path, mode),
    }
}
/// Flushes directory metadata at lossless `OsPath` `dir` (`""` means working directory `"."`).
pub fn sync_dir_os(dir: &OsPath) -> Result<(), IoError> {
    match FS.active() {
        Some(layer) => layer.sync_dir_os(dir),
        None => SystemFs.sync_dir_os(dir),
    }
}
/// Maps regular file at lossless `OsPath` `path` read-only as a linear `std.ReadMap`.
pub fn mmap_ro_os(path: &OsPath) -> Result<ReadMap, IoError> {
    match FS.active() {
        Some(layer) => layer.mmap_ro_os(path),
        None => SystemFs.mmap_ro_os(path),
    }
}
/// Maps the regular file already open as `fd` read-only over that descriptor, without
/// re-resolving any path (no TOCTOU): `SystemFs` maps it directly with one `fstat`, while
/// `MemFs`/`SimFs` answer an owned point-in-time snapshot of the open descriptor's bytes.
pub fn mmap_ro_fd(fd: Fd) -> Result<ReadMap, IoError> {
    match FS.active() {
        Some(layer) => layer.mmap_ro_fd(fd),
        None => SystemFs.mmap_ro_fd(fd),
    }
}
/// Maps the shared-memory regular file already open as `fd` read-only as an aliasing-safe
/// `std.SharedReadMap`: another process may write the pages concurrently, so reads go only
/// through bounds-checked atomic loads (`load_u32_le`, `load_u64_le`, `copy_out`).
pub fn mmap_shm_ro_fd(fd: Fd) -> Result<SharedReadMap, IoError> {
    match FS.active() {
        Some(layer) => layer.mmap_shm_ro_fd(fd),
        None => SystemFs.mmap_shm_ro_fd(fd),
    }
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
pub fn read_some_max(_fd: Fd, _into: &mut Bytes, _max_bytes: u64) -> Result<u64, IoError> {
    match FS.active() {
        Some(layer) => layer.read_some_max(_fd, _into, _max_bytes),
        None => {
            rt::service::no_layer();
            SystemFs.read_some_max(_fd, _into, _max_bytes)
        }
    }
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
pub fn exchange(_from: &str, _to: &str) -> Result<(), IoError> {
    match FS.active() {
        Some(layer) => layer.exchange(_from, _to),
        None => {
            rt::service::no_layer();
            SystemFs.exchange(_from, _to)
        }
    }
}
/// Sets access and modification timestamps on `path`, following a trailing symbolic link
/// (`utimensat(AT_FDCWD, path, times, 0)` on POSIX; `SetFileInformationByHandle(FileBasicInfo)`
/// on Windows). Because [[std.sys.Stat]] exposes only `modified`, [[std.sys.MemFs]] and
/// [[std.sys.SimFs]] accept `atime` and store only `mtime`. Both virtual layers use a
/// deterministic counter updated only by `set_times*`, not wall-clock writes or truncates.
/// Fails `ENOSYS` on WASM and on layers that do not override this op.
pub fn set_times(path: &str, _atime: FileTime, _mtime: FileTime) -> Result<(), IoError> {
    match FS.active() {
        Some(layer) => layer.set_times(path, _atime, _mtime),
        None => {
            rt::service::no_layer();
            SystemFs.set_times(path, _atime, _mtime)
        }
    }
}
/// Sets access and modification timestamps on `path` without following a trailing symbolic link
/// (`utimensat(AT_FDCWD, path, times, AT_SYMLINK_NOFOLLOW)` on POSIX; `FILE_FLAG_OPEN_REPARSE_POINT`
/// on Windows), so dangling symbolic links succeed. Fails `ENOSYS` on WASM and on layers that
/// do not override this op.
pub fn set_times_nofollow(path: &str, _atime: FileTime, _mtime: FileTime) -> Result<(), IoError> {
    match FS.active() {
        Some(layer) => layer.set_times_nofollow(path, _atime, _mtime),
        None => {
            rt::service::no_layer();
            SystemFs.set_times_nofollow(path, _atime, _mtime)
        }
    }
}
/// Sets access and modification timestamps on open descriptor `fd` (`futimens(2)` on POSIX;
/// `SetFileInformationByHandle(FileBasicInfo)` with a `ReOpenFile` fallback on Windows). Works
/// on read-only and directory descriptors on POSIX, Windows, [[std.sys.MemFs]], and
/// [[std.sys.SimFs]]. Fails `ENOSYS` on WASM and on layers that do not override this op.
pub fn set_times_fd(_fd: Fd, _atime: FileTime, _mtime: FileTime) -> Result<(), IoError> {
    match FS.active() {
        Some(layer) => layer.set_times_fd(_fd, _atime, _mtime),
        None => {
            rt::service::no_layer();
            SystemFs.set_times_fd(_fd, _atime, _mtime)
        }
    }
}

// std/sys/fs.blood
/// Consume a descriptor in cleanup without masking the original error if close fails.
pub fn close_quiet(fd: Fd) {
    rt::sys::close_quiet(fd);
}

// std/sys/fs.blood
/// Creates one directory through [[std.sys.Fs.create_dir_mode]] with mode `0777` before umask.
pub fn create_dir(path: &str) -> Result<(), IoError> {
    rt::sys::fs::create_dir_mode(path, 511)
}

// std/sys/fs.blood
/// The metadata of the entry at `path` itself, never of what a symbolic link points to: a link
/// answers `kind = FileKind.Symlink`, which is how `needs { std.sys.Fs }` code tells a link from
/// its target. Every layer's [[std.sys.Fs.stat]] already answers the `lstat` shape, so this is
/// the same call under the name that promises it, reachable without `std.os.Libc` or any FFI.
pub fn lstat(path: &str) -> Result<Stat, IoError> {
    rt::sys::fs::stat(path)
}

// std/sys/fs.blood
/// Opens lossless `OsPath` `path` as `how` asks (permission bits `0644` when creating a file),
/// routing strictly through the active [[std.sys.Fs]] layer with zero direct `Libc` bypass.
pub fn open_os(path: &OsPath, how: OpenHow) -> Result<Fd, IoError> {
    rt::sys::fs::open_mode_os(path, how, 420)
}

// std/sys/fs.blood
/// Reads the whole file at lossless `OsPath` `path` through [[std.sys.Fs.read_into_os]].
pub fn read_os(path: &OsPath) -> Result<Vec<u8>, IoError> {
    let mut b: Bytes = Bytes::new();
    rt::sys::fs::read_into_os(path, &mut b)?;
    Ok(b)
}

// std/sys/fs.blood
/// Reads the regular file at `path` (following symbolic links) into one `Bytes` when its byte
/// length is at most `max_bytes`, routing strictly through [[std.sys.Fs]]. Opens `path` with
/// [[std.sys.OpenHow.ReadNonBlock]] once (so a writerless FIFO never hangs on `open`), checks
/// `Fs.stat_fd` on the open descriptor (failing `IsDir` for a directory and `Invalid` for a FIFO,
/// socket, device or other non-regular entry), refuses `st.len > max_bytes` with `Invalid` before
/// allocating a read buffer, and reads bounded ranges + a 1-byte EOF probe through `Fs.read_at` so
/// small files never pay `READ_SPARE` over-allocation while concurrent growth past `max_bytes` is
/// still caught. Use [[std.sys.Fs.read_regular_bounded_nofollow]] to refuse a symbolic link at the
/// final path component.
pub fn read_regular_bounded(path: &str, max_bytes: u64) -> Result<Bytes, IoError> {
    rt::fs_read_regular_bounded(path, max_bytes, OpenHow::ReadNonBlock)
}

// std/sys/fs.blood
/// Reads the regular file already open as `fd`, from offset zero, with the same file-kind,
/// allocation and growth bounds as [[std.sys.Fs.read_regular_bounded]]. The descriptor's own
/// offset is unchanged; callers can use the same descriptor for identity and contents.
pub fn read_regular_bounded_fd(fd: Fd, max_bytes: u64) -> Result<Bytes, IoError> {
    let st: Stat = rt::sys::fs::stat_fd(fd)?;
    if !matches!(st.kind, FileKind::File) {
        let kind: IoKind = if matches!(st.kind, FileKind::Dir) {
            IoKind::IsDir
        } else {
            IoKind::Invalid
        };
        return Err(rt::sys::io(kind, ""));
    }
    if st.len > max_bytes {
        return Err(rt::sys::io(IoKind::Invalid, ""));
    }
    let hint: u64 = if st.len > rt::READ_PREALLOC_CAP {
        rt::sys::fs::read_prealloc_fd(fd).min(st.len)
    } else {
        st.len
    };
    let init_cap: u64 = if hint == 0 {
        0
    } else if hint == st.len && hint < max_bytes {
        hint + 1
    } else {
        hint
    };
    let mut out: Bytes = if init_cap == 0 {
        Bytes::new()
    } else {
        Bytes::with_capacity(init_cap as usize)
    };
    let mut total: u64 = 0;
    loop {
        if total >= rt::sys::MAX_FILE_LEN {
            break;
        }
        let spare: u64 = out.capacity() as u64 - out.len() as u64;
        if spare == 0 && (total == max_bytes || out.capacity() == 0) {
            let mut probe: Bytes = Bytes::with_capacity(1);
            let extra: u64 = rt::sys::fs::read_at(fd, total, 1, &mut probe)?;
            if extra == 0 {
                break;
            }
            if extra > max_bytes - total || probe.len() as u64 > max_bytes {
                return Err(rt::sys::io(IoKind::Invalid, ""));
            }
            out = probe;
            total += extra;
            continue;
        }
        let rem_allow: u64 = max_bytes - total;
        let want: u64 = if total < hint {
            hint - total
        } else if spare > 0 {
            if spare <= rem_allow {
                spare
            } else {
                rem_allow + 1
            }
        } else if rem_allow < rt::READ_STREAM_CHUNK {
            rem_allow + 1
        } else {
            rt::READ_STREAM_CHUNK
        };
        let rem_file: u64 = rt::sys::MAX_FILE_LEN - total;
        let step: u64 = if want > rem_file { rem_file } else { want };
        let n: u64 = rt::sys::fs::read_at(fd, total, step, &mut out)?;
        if n == 0 {
            break;
        }
        if n > max_bytes - total || out.len() as u64 > max_bytes {
            return Err(rt::sys::io(IoKind::Invalid, ""));
        }
        total += n;
    }
    Ok(out)
}

// std/sys/fs.blood
/// Reads and UTF-8 validates the whole file at lossless `OsPath` `path` through
/// [[std.sys.Fs.read_into_os]], transferring the read buffer without copying.
pub fn read_text_os(path: &OsPath) -> Result<Str, rt::OneOf2<IoError, Malformed>> {
    let mut b: Bytes = Bytes::new();
    rt::sys::fs::read_into_os(path, &mut b).map_err(rt::OneOf2::A)?;
    Ok(rt::bytes_into_str(b).map_err(rt::OneOf2::B)?)
}

// std/sys/fs.blood
/// Atomically replaces `path` with `bytes` through [[std.sys.Fs]]: creates a sibling temp file
/// (`OpenHow.CreateNew` / `O_EXCL`, mode `0644` masked by `umask`) seeded via
/// [[std.sys.Fs.temp_seed]], writes all of `bytes`, closes it, and renames it over `path`
/// (replacing a symlink without following it). `CreateNew` keeps the temp exclusive, never opening
/// a planted symlink.
/// Any failure before `rename` succeeds unlinks the temp file and leaves any existing file at
/// `path` intact.
///
/// Delegates to [[std.sys.AtomicFile]], so path-based calls invoke [[std.sys.Fs.open_mode_os]],
/// [[std.sys.Fs.rename_os]], [[std.sys.Fs.remove_os]] (on cleanup), and [[std.sys.Fs.stat_os]]
/// (when `path` ends with a separator) rather than `open`, `rename`, `remove`, or `stat`,
/// alongside [[std.sys.Fs.temp_seed]], [[std.sys.Fs.write_all]], and [[std.sys.Fs.close]]. A
/// layer that should see the rename overrides `rename_os` (and likewise for the other `*_os`
/// operations).
///
/// Provides rename atomicity without calling `fsync`; use [[std.sys.Fs.write]] or
/// [[std.os.save_atomic]] (`std.os.Durability.Synced`) when power-loss durability or mode `0600`
/// with existing permission preservation is required, or [[std.sys.Fs.write_durable]] for explicit
/// [[std.os.SyncMode]] control.
pub fn write_atomic(path: &str, bytes: &[u8]) -> Result<(), IoError> {
    rt::fs_write_staged_os(&rt::OsPath::from_str(path), bytes, None)
}

// std/sys/fs.blood
/// Atomically replaces lossless `OsPath` `path` with `bytes` purely through [[std.sys.Fs]]:
/// creates an exclusive sibling temp file (`OpenHow.CreateNew`, mode `0644`) seeded via
/// [[std.sys.Fs.temp_seed]], writes `bytes`, closes it, and renames it over `path`.
/// Provides rename atomicity without calling `fsync`.
pub fn write_atomic_os(path: &OsPath, bytes: &[u8]) -> Result<(), IoError> {
    rt::fs_write_staged_os(path, bytes, None)
}

// std/sys/fs.blood
/// Copies the file at `from` to `to` through [[std.sys.Fs]] with default [[std.sys.CopyOptions]]
/// (`Replace` + `Preserve`), returning the byte count copied.
#[cfg(test)]
pub fn copy_file(from: &str, to: &str) -> Result<u64, IoError> {
    rt::sys::fs::copy_file_with(
        from,
        to,
        CopyOptions {
            overwrite: CopyOverwrite::Replace,
            mode: CopyMode::Preserve,
        },
    )
}

// std/sys/fs.blood
/// Durably replaces `path` with `bytes`: an exclusive sibling temp seeded by
/// [[std.sys.Fs.temp_seed]], `write_all`, a file flush as `mode` asks ([[std.sys.Fs.sync]]),
/// **close before rename** so Windows renames a closed handle, the atomic rename, and finally a
/// parent-directory flush ([[std.sys.Fs.sync_dir_os]]). Any failure before the rename removes the
/// temp; a failed directory flush leaves the new file in place, never unlinks a published name.
/// With [[std.sys.SystemFs]] on POSIX, the new file gets mode `0644`, less the umask, and
/// [[std.os.save_atomic]] keeps an existing regular file's `0777` bits instead.
///
/// Like [[std.sys.Fs.write_atomic]], it delegates to [[std.sys.AtomicFile]], so a wrapping `Fs`
/// layer intercepts its path-based calls through [[std.sys.Fs.open_mode_os]],
/// [[std.sys.Fs.rename_os]], [[std.sys.Fs.remove_os]], [[std.sys.Fs.stat_os]] (on a trailing
/// separator), and [[std.sys.Fs.sync_dir_os]] rather than `open`, `rename`, `remove`, or `stat`.
#[cfg(test)]
pub fn write_durable(path: &str, bytes: &[u8], mode: SyncMode) -> Result<(), IoError> {
    rt::fs_write_staged_os(&rt::OsPath::from_str(path), bytes, Some(mode))
}

// std/sys/fs/lock.blood
/// Acquires a blocking lock of `kind` on the sibling sentinel for `path`.
///
/// Virtual layers whose [[std.sys.Fs.lock]] does not wait (such as [[std.sys.SimFs]] and
/// [[std.sys.MemFs]]) propagate `IoKind.WouldBlock` on contention.
#[cfg(test)]
pub fn lock_path(path: &str, kind: Kind) -> Result<Lock, IoError> {
    let sentinel = rt::Lock::sentinel_path(path)?;
    let fd = rt::Lock::open_sentinel(&sentinel)?;
    let end_1__ = 'defer_1: {
        if let Err(error) = rt::sys::fs::lock(fd, kind.blocking_mode()) {
            break 'defer_1 Err(error.with_path(&sentinel));
        }
        Ok(Lock { fd })
    };
    if end_1__.is_err() {
        rt::sys::fs::close_quiet(fd);
    }
    end_1__
}

// std/sys/fs.blood
/// Reads exactly `len` bytes at file offset `at` (`pread`), answering a failure instead of a
/// short buffer: fewer bytes than asked means the file ended, reported as
/// `IoKind.UnexpectedEof`, while a real `EIO` keeps its own kind. An out-of-range or
/// overflowing `(at, len)` fails `IoKind.Invalid` like [[std.sys.Fs.read_at]] and
/// [[std.sys.Fs.write_at]], so an untrusted offset is an error, not a `requires` trap; the
/// descriptor's own offset is not read or moved.
#[cfg(test)]
pub fn read_exact_at(fd: Fd, at: u64, len: u64) -> Result<Vec<u8>, IoError> {
    if len > rt::sys::MAX_FILE_LEN || at > rt::sys::MAX_FILE_LEN - len {
        return Err(rt::sys::io(IoKind::Invalid, ""));
    }
    let mut out: Bytes = Bytes::new();
    let mut got: u64 = 0;
    while got < len {
        let want: u64 = len - got;
        let n: u64 = rt::sys::fs::read_at(fd, at + got, want, &mut out)?;
        if n > want {
            return Err(rt::sys::io(IoKind::Invalid, ""));
        }
        if n == 0 {
            return Err(rt::sys::io(IoKind::UnexpectedEof, ""));
        }
        got += n;
    }
    Ok(out)
}

// std/sys/fs.blood
/// Holds advisory lock `mode` on `path` (opened `ReadWriteCreateNoFollow`, so a lock file may be
/// new without following a trailing symlink, and verified via [[std.sys.Fs.stat_fd]] to be a
/// regular file before locking) for exactly the call to `f`: the lock is taken before `f` runs
/// and released by `defer` on every exit, including a failing `f`, before the descriptor is
/// closed. Answers what `f` answers. The lock file stays where it is.
#[inline]
#[cfg(test)]
pub fn with_lock<E, R>(
    path: &str,
    mode: FlockMode,
    f: impl FnOnce() -> Result<R, E>,
) -> Result<R, rt::OneOf2<E, IoError>> {
    let fd: Fd =
        rt::sys::fs::open(path, OpenHow::ReadWriteCreateNoFollow).map_err(rt::OneOf2::B)?;
    let acquired: Option<IoError> = match 'try_1: {
        let st: Stat = match rt::sys::fs::stat_fd(fd) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e.with_path(path)),
        };
        if !matches!(st.kind, FileKind::File) {
            let kind: IoKind = if matches!(st.kind, FileKind::Dir) {
                IoKind::IsDir
            } else {
                IoKind::Invalid
            };
            break 'try_1 Err(rt::sys::io(kind, path));
        }
        match rt::sys::fs::lock(fd, mode) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(None)
    } {
        Ok(v) => v,
        Err(e) => Some(e.clone()),
    };
    if let Some(e) = &acquired {
        rt::sys::fs::close_quiet(fd);
        return Err(rt::OneOf2::B(e.clone()));
    }
    let _fd_guard = Scoped::new(fd, rt::sys::fs::close_quiet);
    let end_2__ = 'defer_2: {
        Ok(match f() {
            Ok(v) => v,
            Err(e) => break 'defer_2 Err(rt::OneOf2::A(e)),
        })
    };
    let _ = rt::sys::fs::lock(fd, FlockMode::Unlock);
    end_2__
}

// std/sys/fs.blood
/// Lossless `OsPath` form of [[std.sys.Fs.write_durable]], preserving non-UTF-8 names while
/// reporting `path.display_safe()` in failures.
#[cfg(test)]
pub fn write_durable_os(path: &OsPath, bytes: &[u8], mode: SyncMode) -> Result<(), IoError> {
    rt::fs_write_staged_os(path, bytes, Some(mode))
}

// std/sys/fs.blood
/// Like [[std.sys.Fs.read_regular_bounded]], but opens `path` with
/// [[std.sys.OpenHow.ReadNonBlockNoFollow]] so a symbolic link at the final path component is
/// refused instead of followed (matching `O_NOFOLLOW`; symlinked parent directories are still
/// traversed by the OS). Propagates the open error (for example `IoKind.Other { code: ELOOP }` on
/// POSIX and Windows file symlinks, or `IoKind.Invalid` on `SimFs` and `MemFs`) without following
/// the link, and rejects any non-regular descriptor returned by `Fs.stat_fd` (`IsDir` for a
/// directory, `Invalid` otherwise, including `FileKind.Symlink`).
pub fn read_regular_bounded_nofollow(path: &str, max_bytes: u64) -> Result<Bytes, IoError> {
    rt::fs_read_regular_bounded(path, max_bytes, OpenHow::ReadNonBlockNoFollow)
}

// std/sys/fs/lock.blood
/// Attempts to lock the sibling sentinel for `path`, waiting up to `timeout` on contention.
///
/// Always performs at least one immediate non-blocking attempt after opening the sentinel, even if
/// opening or `std.u64.MAX` saturation already reached the deadline. A zero or negative `timeout`
/// never reads or sleeps on [[std.sys.Clock]] and fails with `IoKind.TimedOut` on contention. A
/// positive `timeout` computes its deadline from [[std.sys.Clock.now]] with
/// [[std.u64.saturating_add]] before opening the sentinel, keeps the single validated descriptor
/// open across retries, and checks `Clock.now() >= deadline` after each contended attempt. While
/// time remains, it sleeps with exponential backoff from 1 ms up to 64 ms clamped to
/// `deadline - now` and probes once more on wake (expecting [[std.sys.Clock.now]] to advance across
/// [[std.sys.Clock.sleep]]). Because the probe runs after waking so the final clamped sleep is not
/// wasted, that probe can still succeed when the sleep wakes at or past the deadline, provided the
/// lock is available when probed. On timeout or error, closes the descriptor without unlocking and
/// fails, reporting `IoKind.TimedOut` with the computed sentinel path on timeout.
#[cfg(test)]
pub fn lock_path_within(path: &str, timeout: Duration, kind: Kind) -> Result<Lock, IoError> {
    let sentinel = rt::Lock::sentinel_path(path)?;
    let deadline: Option<u64> = if timeout.ns > 0 {
        Some(rt::sys::clock::now().saturating_add(timeout.ns as u64))
    } else {
        None
    };
    let fd = rt::Lock::open_sentinel(&sentinel)?;
    let end_1__ = 'defer_1: {
        {
            let mut backoff: u64 = rt::sys::LOCK_INITIAL_BACKOFF_NS;
            loop {
                if match rt::Lock::probe(fd, kind, &sentinel) {
                    Ok(v) => v,
                    Err(e) => break 'defer_1 Err(e),
                } {
                    break;
                }
                let Some(limit) = deadline else {
                    break 'defer_1 Err(rt::sys::io(IoKind::TimedOut, &sentinel));
                };
                let now = rt::sys::clock::now();
                if now >= limit {
                    break 'defer_1 Err(rt::sys::io(IoKind::TimedOut, &sentinel));
                }
                let step = backoff.min(limit - now);
                rt::sys::clock::sleep(rt::time::nanos(step));
                {
                    backoff = (backoff * 2).min(rt::sys::LOCK_MAX_BACKOFF_NS);
                    continue;
                };
            }
        }
        Ok(Lock { fd })
    };
    if end_1__.is_err() {
        rt::sys::fs::close_quiet(fd);
    }
    end_1__
}

// std/sys/fs/lock.blood
/// Attempts to lock the sibling sentinel for `path` without waiting on lock contention.
///
/// Returns `.None` when [[std.sys.Fs.lock]] reports `IoKind.WouldBlock` and fails on other I/O
/// errors, closing the sentinel descriptor before returning in both cases.
#[cfg(test)]
pub fn try_lock_path(path: &str, kind: Kind) -> Result<Option<Lock>, IoError> {
    let sentinel = rt::Lock::sentinel_path(path)?;
    let fd = rt::Lock::open_sentinel(&sentinel)?;
    let end_1__ = 'defer_1: {
        if match rt::Lock::probe(fd, kind, &sentinel) {
            Ok(v) => v,
            Err(e) => break 'defer_1 Err(e),
        } {
            Ok(Some(Lock { fd }))
        } else {
            rt::sys::fs::close_quiet(fd);
            Ok(None)
        }
    };
    if end_1__.is_err() {
        rt::sys::fs::close_quiet(fd);
    }
    end_1__
}

// std/sys/fs.blood
/// Creates directory at lossless `OsPath` `path` with default mode `0777` masked by umask.
#[cfg(test)]
pub fn create_dir_os(path: &OsPath) -> Result<(), IoError> {
    rt::sys::fs::create_dir_mode_os(path, 511)
}
