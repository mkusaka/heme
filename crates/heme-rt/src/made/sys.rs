//! Translated from `std.sys`.
pub use crate::made::sys_clock as clock;
#[cfg(test)]
pub use crate::made::sys_dns_tests as dns_tests;
pub use crate::made::sys_env as env;
#[cfg(test)]
pub use crate::made::sys_env_tests as env_tests;
pub use crate::made::sys_fs as fs;
#[cfg(test)]
pub use crate::made::sys_fs_lock_tests as fs_lock_tests;
#[cfg(test)]
pub use crate::made::sys_fs_os_tests as fs_os_tests;
#[cfg(test)]
pub use crate::made::sys_fs_tests as fs_tests;
#[cfg(test)]
pub use crate::made::sys_mmap_fd_tests as mmap_fd_tests;
#[cfg(test)]
pub use crate::made::sys_pal_win_paths_tests as pal_win_paths_tests;
pub use crate::made::sys_poll as poll;
pub use crate::made::sys_process as process;
pub use crate::made::sys_random as random;
pub use crate::made::sys_signals as signals;
#[cfg(test)]
pub use crate::made::sys_signals_tests as signals_tests;
pub use crate::made::sys_stdio as stdio;
#[cfg(test)]
pub use crate::made::sys_tests as tests;
pub use crate::made::sys_tty as tty;
pub use crate::made::sys_volume_swap as volume_swap;
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/test/memfs.blood
/// `std.sys.Fs` answered from memory: each `provide` holds one fresh `MemFsBox` in a
/// `Shared<Mutex<MemFsBox>>` and releases it when the provide ends, so std, store and user tests
/// read, write, and `open`/`read_at`/`size`/`close` virtual descriptors with no system call.
/// Relative paths start at `.` and absolute paths at `/`. Each is its own parent.
pub struct MemFs {
    fs: std::sync::Arc<rt::sync::Mutex<MemFsBox>>,
}
impl MemFs {
    pub fn provide() -> (rt::service::Provided, rt::service::Provided) {
        let fs = std::sync::Arc::new(rt::sync::Mutex::new(rt::test::memfs_empty()));
        let layer = std::sync::Arc::new(Self { fs });
        let guard_0 = FS.provide(layer.clone());
        let guard_1 = VOLUME_SWAP.provide(layer);
        (guard_1, guard_0)
    }
}
impl Fs for MemFs {
    fn read(&self, path: &str) -> Result<Vec<u8>, IoError> {
        rt::test::memfs_locked_read(&self.fs, path)
    }
    fn read_into(&self, path: &str, into: &mut Bytes) -> Result<(), IoError> {
        rt::test::memfs_locked_read_into(&self.fs, path, into)
    }
    fn read_text(&self, path: &str) -> Result<Str, rt::OneOf2<IoError, Malformed>> {
        Ok(rt::sim::mem_tree_text(
            &rt::test::memfs_locked_read(&self.fs, path).map_err(rt::OneOf2::A)?,
        )
        .map_err(rt::OneOf2::B)?)
    }
    fn write(&self, path: &str, bytes: &Vec<u8>) -> Result<(), IoError> {
        rt::test::memfs_locked_write(&self.fs, path, bytes)
    }
    fn list(&self, dir: &str) -> Result<Vec<DirEntry>, IoError> {
        rt::test::memfs_locked_list(&self.fs, dir)
    }
    fn stat(&self, path: &str) -> Result<Stat, IoError> {
        rt::test::memfs_locked_stat(&self.fs, path)
    }
    fn stat_fd(&self, fd: Fd) -> Result<Stat, IoError> {
        rt::test::memfs_locked_stat_fd(&self.fs, fd.raw)
    }
    fn remove(&self, path: &str) -> Result<(), IoError> {
        rt::test::memfs_locked_remove(&self.fs, path)
    }
    fn rename(&self, from: &str, to: &str) -> Result<(), IoError> {
        rt::test::memfs_locked_rename(&self.fs, from, to)
    }
    fn create_dir_mode(&self, path: &str, _mode: u32) -> Result<(), IoError> {
        rt::test::memfs_locked_create_dir(&self.fs, path)
    }
    fn read_link(&self, path: &str) -> Result<Str, IoError> {
        rt::test::memfs_locked_read_link(&self.fs, path)
    }
    fn resolve(&self, path: &str) -> Result<Str, IoError> {
        rt::test::memfs_locked_resolve(&self.fs, path)
    }
    fn exists(&self, path: &str) -> Result<bool, IoError> {
        rt::test::memfs_locked_exists(&self.fs, path)
    }
    fn make_dir_all(&self, path: &str) -> Result<(), IoError> {
        rt::test::memfs_locked_make_dir_all(&self.fs, path)
    }
    fn remove_tree(&self, path: &str) -> Result<(), IoError> {
        rt::test::memfs_locked_remove_tree(&self.fs, path)
    }
    fn open(&self, path: &str, how: OpenHow) -> Result<Fd, IoError> {
        Ok(rt::os::from_raw(rt::test::memfs_locked_open(
            &self.fs, path, how,
        )?))
    }
    fn read_some(&self, fd: Fd, into: &mut Bytes) -> Result<u64, IoError> {
        rt::test::memfs_locked_read_some(&self.fs, fd.raw, into)
    }
    fn write_all(&self, fd: Fd, bytes: &[u8]) -> Result<(), IoError> {
        rt::test::memfs_locked_write_all(&self.fs, fd.raw, bytes)
    }
    fn sync(&self, fd: Fd, how: SyncMode) -> Result<(), IoError> {
        rt::test::memfs_locked_sync(&self.fs, fd.raw)
    }
    fn lock(&self, fd: Fd, how: FlockMode) -> Result<(), IoError> {
        rt::test::memfs_locked_lock(&self.fs, fd.raw, how)
    }
    fn size(&self, fd: Fd) -> Result<u64, IoError> {
        Ok(rt::test::memfs_locked_stat_fd(&self.fs, fd.raw)?.len)
    }
    fn read_at(&self, fd: Fd, at: u64, len: u64, into: &mut Bytes) -> Result<u64, IoError> {
        rt::test::memfs_locked_read_at(&self.fs, fd.raw, at, len, into)
    }
    fn write_at(&self, fd: Fd, at: u64, bytes: &[u8]) -> Result<u64, IoError> {
        rt::test::memfs_locked_write_at(&self.fs, fd.raw, at, bytes)
    }
    fn truncate(&self, fd: Fd, len: u64) -> Result<(), IoError> {
        rt::test::memfs_locked_truncate(&self.fs, fd.raw, len)
    }
    fn temp_seed(&self, _leaf: &str) -> (i32, u64) {
        (0, 0)
    }
    fn copy_file_with(&self, from: &str, to: &str, opts: CopyOptions) -> Result<u64, IoError> {
        rt::test::memfs_locked_copy_file(&self.fs, from, to, opts)
    }
    fn native_fd(&self, _fd: Fd) -> Option<NativeFileFd> {
        None
    }
    fn close(&self, fd: Fd) -> Result<(), IoError> {
        rt::test::memfs_locked_close(&self.fs, rt::os::into_raw(fd))
    }
    fn open_mode_os(&self, path: &OsPath, how: OpenHow, _mode: u32) -> Result<Fd, IoError> {
        let k: Str = rt::sys::os_path_vkey(path)?;
        Ok('try_1: {
            Ok(rt::os::from_raw(
                match rt::test::memfs_locked_open(&self.fs, &k, how) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                },
            ))
        }
        .map_err(|e| e.with_path(&path.display_safe()))?)
    }
    fn read_into_os(&self, path: &OsPath, into: &mut Bytes) -> Result<(), IoError> {
        let k: Str = rt::sys::os_path_vkey(path)?;
        rt::test::memfs_locked_read_into(&self.fs, &k, into)
            .map_err(|e| e.with_path(&path.display_safe()))?;
        Ok(())
    }
    fn write_os(&self, path: &OsPath, bytes: &Vec<u8>) -> Result<(), IoError> {
        let k: Str = rt::sys::os_path_vkey(path)?;
        rt::test::memfs_locked_write(&self.fs, &k, bytes)
            .map_err(|e| e.with_path(&path.display_safe()))?;
        Ok(())
    }
    fn stat_os(&self, path: &OsPath) -> Result<Stat, IoError> {
        let k: Str = rt::sys::os_path_vkey(path)?;
        Ok(rt::test::memfs_locked_stat(&self.fs, &k)
            .map_err(|e| e.with_path(&path.display_safe()))?)
    }
    fn stat_follow_os(&self, path: &OsPath) -> Result<Stat, IoError> {
        let k: Str = rt::sys::os_path_vkey(path)?;
        Ok(rt::test::memfs_locked_stat_follow(&self.fs, &k)
            .map_err(|e| e.with_path(&path.display_safe()))?)
    }
    fn exists_os(&self, path: &OsPath) -> Result<bool, IoError> {
        let k: Str = rt::sys::os_path_vkey(path)?;
        Ok(rt::test::memfs_locked_exists(&self.fs, &k)
            .map_err(|e| e.with_path(&path.display_safe()))?)
    }
    fn remove_os(&self, path: &OsPath) -> Result<(), IoError> {
        let k: Str = rt::sys::os_path_vkey(path)?;
        rt::test::memfs_locked_remove(&self.fs, &k)
            .map_err(|e| e.with_path(&path.display_safe()))?;
        Ok(())
    }
    fn rename_os(&self, from: &OsPath, to: &OsPath) -> Result<(), IoError> {
        let fk: Str = rt::sys::os_path_vkey(from)?;
        let tk: Str = rt::sys::os_path_vkey(to)?;
        rt::test::memfs_locked_rename(&self.fs, &fk, &tk)
            .map_err(|e| e.with_path(&from.display_safe()))?;
        Ok(())
    }
    fn link_os(&self, from: &OsPath, to: &OsPath) -> Result<(), IoError> {
        let fk: Str = rt::sys::os_path_vkey(from)?;
        let tk: Str = rt::sys::os_path_vkey(to)?;
        rt::test::memfs_locked_link(&self.fs, &fk, &tk)
            .map_err(|e| e.with_path(&to.display_safe()))?;
        Ok(())
    }
    fn symlink(&self, target: &str, link: &str) -> Result<(), IoError> {
        rt::test::memfs_locked_symlink(&self.fs, target, link)
    }
    fn create_dir_mode_os(&self, path: &OsPath, _mode: u32) -> Result<(), IoError> {
        let k: Str = rt::sys::os_path_vkey(path)?;
        rt::test::memfs_locked_create_dir(&self.fs, &k)
            .map_err(|e| e.with_path(&path.display_safe()))?;
        Ok(())
    }
    fn sync_dir_os(&self, dir: &OsPath) -> Result<(), IoError> {
        let eff: OsPath = if dir.len() == 0 {
            rt::OsPath::from_str(".")
        } else {
            dir.clone()
        };
        let k: Str = rt::sys::os_path_vkey(&eff)?;
        rt::test::memfs_locked_sync_dir(&self.fs, &k)
            .map_err(|e| e.with_path(&dir.display_safe()))?;
        Ok(())
    }
    fn mmap_ro_os(&self, path: &OsPath) -> Result<ReadMap, IoError> {
        let k: Str = rt::sys::os_path_vkey(path)?;
        let bytes: Vec<u8> = rt::test::memfs_locked_mmap_bytes(&self.fs, &k)
            .map_err(|e| e.with_path(&path.display_safe()))?;
        Ok(rt::ReadMap::from_vec(&bytes))
    }
    fn mmap_ro_fd(&self, fd: Fd) -> Result<ReadMap, IoError> {
        Ok(rt::ReadMap::from_vec(
            &rt::test::memfs_locked_mmap_fd_bytes(&self.fs, fd.raw)?,
        ))
    }
    fn mmap_shm_ro_fd(&self, fd: Fd) -> Result<SharedReadMap, IoError> {
        Ok(SharedReadMap::from_bytes(
            &rt::test::memfs_locked_mmap_fd_bytes(&self.fs, fd.raw)?,
        ))
    }
    fn read_some_max(&self, fd: Fd, into: &mut Bytes, max_bytes: u64) -> Result<u64, IoError> {
        if max_bytes == 0 {
            return Ok(0);
        }
        let cap: u64 = if max_bytes > rt::sys::READ_SPARE {
            rt::sys::READ_SPARE
        } else {
            max_bytes
        };
        rt::test::memfs_locked_read_some_max(&self.fs, fd.raw, cap, into)
    }
    fn exchange(&self, from: &str, to: &str) -> Result<(), IoError> {
        rt::test::memfs_locked_exchange(&self.fs, from, to)
    }
    fn set_times(&self, path: &str, atime: FileTime, mtime: FileTime) -> Result<(), IoError> {
        rt::test::memfs_locked_set_times(&self.fs, path, atime, mtime, true)
    }
    fn set_times_nofollow(
        &self,
        path: &str,
        atime: FileTime,
        mtime: FileTime,
    ) -> Result<(), IoError> {
        rt::test::memfs_locked_set_times(&self.fs, path, atime, mtime, false)
    }
    fn set_times_fd(&self, fd: Fd, atime: FileTime, mtime: FileTime) -> Result<(), IoError> {
        rt::test::memfs_locked_set_times_fd(&self.fs, fd.raw, atime, mtime)
    }
}
impl VolumeSwap for MemFs {
    fn swap(&self, v: &mut MemoryVolume) {
        (|m: &mut MemFsBox| rt::MemoryVolume::swap_state(m, v))(&mut *self.fs.lock());
    }
}

// std/sim/fs.blood
/// `std.sys.Fs` over the `std.sim.Disk` in scope, every op answered from it.
pub struct SimFs;
impl SimFs {
    pub fn provide() -> rt::service::Provided {
        FS.provide_fixed(&(&Self as &dyn Fs))
    }
}
impl Fs for SimFs {
    fn read(&self, path: &str) -> Result<Vec<u8>, IoError> {
        rt::simfs_bytes(rt::sim::disk::run(&SimOp::Read(rt::owned(&path)))?)
    }
    fn read_into(&self, path: &str, into: &mut Bytes) -> Result<(), IoError> {
        let b: Vec<u8> = rt::simfs_bytes(rt::sim::disk::run(&SimOp::Read(rt::owned(&path)))?)?;
        rt::push_bytes(into, &b);
        Ok(())
    }
    fn read_text(&self, path: &str) -> Result<Str, rt::OneOf2<IoError, Malformed>> {
        let b: Vec<u8> = rt::simfs_bytes(
            rt::sim::disk::run(&SimOp::Read(rt::owned(&path))).map_err(rt::OneOf2::A)?,
        )
        .map_err(rt::OneOf2::A)?;
        Ok(bytes_to_str(&b[..b.len()]).map_err(rt::OneOf2::B)?.clone())
    }
    fn write(&self, path: &str, bytes: &Vec<u8>) -> Result<(), IoError> {
        let _ = rt::sim::disk::run(&SimOp::Write {
            path: rt::owned(&path),
            bytes: rt::clone_vec(bytes),
        })?;
        Ok(())
    }
    fn list(&self, dir: &str) -> Result<Vec<DirEntry>, IoError> {
        match rt::sim::disk::run(&SimOp::List(rt::owned(&dir)))? {
            SimOut::Entries(entries) => Ok(entries),
            _ => Err(rt::simfs_odd()),
        }
    }
    fn stat(&self, path: &str) -> Result<Stat, IoError> {
        rt::simfs_meta(rt::sim::disk::run(&SimOp::Stat(rt::owned(&path)))?)
    }
    fn stat_fd(&self, fd: Fd) -> Result<Stat, IoError> {
        rt::simfs_meta(rt::sim::disk::run(&SimOp::StatFd(fd.raw))?)
    }
    fn remove(&self, path: &str) -> Result<(), IoError> {
        let _ = rt::sim::disk::run(&SimOp::Remove(rt::owned(&path)))?;
        Ok(())
    }
    fn rename(&self, from: &str, to: &str) -> Result<(), IoError> {
        let _ = rt::sim::disk::run(&SimOp::Rename {
            from: rt::owned(&from),
            to: rt::owned(&to),
        })?;
        Ok(())
    }
    fn create_dir_mode(&self, path: &str, _mode: u32) -> Result<(), IoError> {
        let _ = rt::sim::disk::run(&SimOp::CreateDir(rt::owned(&path)))?;
        Ok(())
    }
    fn read_link(&self, path: &str) -> Result<Str, IoError> {
        rt::simfs_text(rt::sim::disk::run(&SimOp::ReadLink(rt::owned(&path)))?)
    }
    fn resolve(&self, path: &str) -> Result<Str, IoError> {
        rt::simfs_text(rt::sim::disk::run(&SimOp::Resolve(rt::owned(&path)))?)
    }
    fn exists(&self, path: &str) -> Result<bool, IoError> {
        match rt::sim::disk::run(&SimOp::Exists(rt::owned(&path)))? {
            SimOut::Flag(yes) => Ok(yes),
            _ => Err(rt::simfs_odd()),
        }
    }
    fn make_dir_all(&self, path: &str) -> Result<(), IoError> {
        let _ = rt::sim::disk::run(&SimOp::MakeDirAll(rt::owned(&path)))?;
        Ok(())
    }
    fn remove_tree(&self, path: &str) -> Result<(), IoError> {
        let _ = rt::sim::disk::run(&SimOp::RemoveTree(rt::owned(&path)))?;
        Ok(())
    }
    fn open(&self, path: &str, how: OpenHow) -> Result<Fd, IoError> {
        match rt::sim::disk::run(&SimOp::Open {
            path: rt::owned(&path),
            how,
        })? {
            SimOut::Fd(raw) => Ok(rt::os::from_raw(raw)),
            _ => Err(rt::simfs_odd()),
        }
    }
    fn read_some(&self, fd: Fd, into: &mut Bytes) -> Result<u64, IoError> {
        let b: Vec<u8> = rt::simfs_bytes(rt::sim::disk::run(&SimOp::ReadSome(fd.raw))?)?;
        rt::push_bytes(into, &b);
        Ok(b.len() as u64)
    }
    fn write_all(&self, fd: Fd, bytes: &[u8]) -> Result<(), IoError> {
        let _ = rt::sim::disk::run(&SimOp::WriteFd {
            fd: fd.raw,
            bytes: bytes.to_vec(),
        })?;
        Ok(())
    }
    fn sync(&self, fd: Fd, how: SyncMode) -> Result<(), IoError> {
        let op: SimOp = match how {
            SyncMode::Stable => SimOp::Sync(fd.raw),
            SyncMode::Ordered => {
                if rt::simfs_flag(rt::sim::disk::run(&SimOp::OrderedVolatile)?)? {
                    SimOp::SyncAs {
                        fd: fd.raw,
                        mode: how,
                    }
                } else {
                    SimOp::Sync(fd.raw)
                }
            }
        };
        let _ = rt::sim::disk::run(&op)?;
        Ok(())
    }
    fn lock(&self, fd: Fd, how: FlockMode) -> Result<(), IoError> {
        let _ = rt::sim::disk::run(&SimOp::Lock { fd: fd.raw, how })?;
        Ok(())
    }
    fn size(&self, fd: Fd) -> Result<u64, IoError> {
        Ok(rt::simfs_meta(rt::sim::disk::run(&SimOp::StatFd(fd.raw))?)?.len)
    }
    fn read_at(&self, fd: Fd, at: u64, len: u64, into: &mut Bytes) -> Result<u64, IoError> {
        let b: Vec<u8> = rt::simfs_bytes(rt::sim::disk::run(&SimOp::ReadAt {
            fd: fd.raw,
            at,
            len,
        })?)?;
        rt::push_bytes(into, &b);
        Ok(b.len() as u64)
    }
    fn write_at(&self, fd: Fd, at: u64, bytes: &[u8]) -> Result<u64, IoError> {
        let _ = rt::sim::disk::run(&SimOp::WriteAt {
            fd: fd.raw,
            at,
            bytes: bytes.to_vec(),
        })?;
        Ok(bytes.len() as u64)
    }
    fn truncate(&self, fd: Fd, len: u64) -> Result<(), IoError> {
        let _ = rt::sim::disk::run(&SimOp::Truncate { fd: fd.raw, len })?;
        Ok(())
    }
    fn temp_seed(&self, _leaf: &str) -> (i32, u64) {
        (0, 0)
    }
    fn copy_file_with(&self, from: &str, to: &str, opts: CopyOptions) -> Result<u64, IoError> {
        rt::simfs_copy_file(from, to, opts)
    }
    fn native_fd(&self, _fd: Fd) -> Option<NativeFileFd> {
        None
    }
    fn close(&self, fd: Fd) -> Result<(), IoError> {
        let _ = rt::sim::disk::run(&SimOp::Close(rt::os::into_raw(fd)))?;
        Ok(())
    }
    fn open_mode_os(&self, path: &OsPath, how: OpenHow, _mode: u32) -> Result<Fd, IoError> {
        let k: Str = rt::sys::os_path_vkey(path)?;
        Ok('try_1: {
            Ok(
                match match rt::sim::disk::run(&SimOp::Open { path: k, how }) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                } {
                    SimOut::Fd(raw) => rt::os::from_raw(raw),
                    _ => break 'try_1 Err(rt::simfs_odd()),
                },
            )
        }
        .map_err(|e| e.with_path(&path.display_safe()))?)
    }
    fn read_into_os(&self, path: &OsPath, into: &mut Bytes) -> Result<(), IoError> {
        let k: Str = rt::sys::os_path_vkey(path)?;
        let b: Vec<u8> = 'try_2: {
            Ok(
                match rt::simfs_bytes(match rt::sim::disk::run(&SimOp::Read(k)) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                }) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                },
            )
        }
        .map_err(|e| e.with_path(&path.display_safe()))?;
        rt::push_bytes(into, &b);
        Ok(())
    }
    fn write_os(&self, path: &OsPath, bytes: &Vec<u8>) -> Result<(), IoError> {
        let k: Str = rt::sys::os_path_vkey(path)?;
        'try_3: {
            let _ = match rt::sim::disk::run(&SimOp::Write {
                path: k,
                bytes: rt::clone_vec(bytes),
            }) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            Ok(())
        }
        .map_err(|e| e.with_path(&path.display_safe()))?;
        Ok(())
    }
    fn stat_os(&self, path: &OsPath) -> Result<Stat, IoError> {
        let k: Str = rt::sys::os_path_vkey(path)?;
        Ok('try_4: {
            Ok(
                match rt::simfs_meta(match rt::sim::disk::run(&SimOp::Stat(k)) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                }) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                },
            )
        }
        .map_err(|e| e.with_path(&path.display_safe()))?)
    }
    fn stat_follow_os(&self, path: &OsPath) -> Result<Stat, IoError> {
        let k: Str = rt::sys::os_path_vkey(path)?;
        Ok('try_5: {
            let resolved: Str = match rt::simfs_text(match rt::sim::disk::run(&SimOp::Resolve(k)) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            }) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            Ok(
                match rt::simfs_meta(match rt::sim::disk::run(&SimOp::Stat(resolved)) {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                }) {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                },
            )
        }
        .map_err(|e| e.with_path(&path.display_safe()))?)
    }
    fn exists_os(&self, path: &OsPath) -> Result<bool, IoError> {
        let k: Str = rt::sys::os_path_vkey(path)?;
        Ok('try_6: {
            Ok(
                match match rt::sim::disk::run(&SimOp::Exists(k)) {
                    Ok(v) => v,
                    Err(e) => break 'try_6 Err(e),
                } {
                    SimOut::Flag(yes) => yes,
                    _ => break 'try_6 Err(rt::simfs_odd()),
                },
            )
        }
        .map_err(|e| e.with_path(&path.display_safe()))?)
    }
    fn remove_os(&self, path: &OsPath) -> Result<(), IoError> {
        let k: Str = rt::sys::os_path_vkey(path)?;
        'try_7: {
            let _ = match rt::sim::disk::run(&SimOp::Remove(k)) {
                Ok(v) => v,
                Err(e) => break 'try_7 Err(e),
            };
            Ok(())
        }
        .map_err(|e| e.with_path(&path.display_safe()))?;
        Ok(())
    }
    fn rename_os(&self, from: &OsPath, to: &OsPath) -> Result<(), IoError> {
        let fk: Str = rt::sys::os_path_vkey(from)?;
        let tk: Str = rt::sys::os_path_vkey(to)?;
        'try_8: {
            let _ = match rt::sim::disk::run(&SimOp::Rename { from: fk, to: tk }) {
                Ok(v) => v,
                Err(e) => break 'try_8 Err(e),
            };
            Ok(())
        }
        .map_err(|e| e.with_path(&from.display_safe()))?;
        Ok(())
    }
    fn link_os(&self, from: &OsPath, to: &OsPath) -> Result<(), IoError> {
        let fk: Str = rt::sys::os_path_vkey(from)?;
        let tk: Str = rt::sys::os_path_vkey(to)?;
        'try_9: {
            let _ = match rt::sim::disk::run(&SimOp::Link { from: fk, to: tk }) {
                Ok(v) => v,
                Err(e) => break 'try_9 Err(e),
            };
            Ok(())
        }
        .map_err(|e| e.with_path(&to.display_safe()))?;
        Ok(())
    }
    fn symlink(&self, target: &str, link: &str) -> Result<(), IoError> {
        let _ = rt::sim::disk::run(&SimOp::Symlink {
            target: rt::owned(&target),
            link: rt::owned(&link),
        })?;
        Ok(())
    }
    fn create_dir_mode_os(&self, path: &OsPath, _mode: u32) -> Result<(), IoError> {
        let k: Str = rt::sys::os_path_vkey(path)?;
        'try_10: {
            let _ = match rt::sim::disk::run(&SimOp::CreateDir(k)) {
                Ok(v) => v,
                Err(e) => break 'try_10 Err(e),
            };
            Ok(())
        }
        .map_err(|e| e.with_path(&path.display_safe()))?;
        Ok(())
    }
    fn sync_dir_os(&self, dir: &OsPath) -> Result<(), IoError> {
        let eff: OsPath = if dir.len() == 0 {
            rt::OsPath::from_str(".")
        } else {
            dir.clone()
        };
        let k: Str = rt::sys::os_path_vkey(&eff)?;
        'try_11: {
            let resolved: Str = match rt::simfs_text(match rt::sim::disk::run(&SimOp::Resolve(k)) {
                Ok(v) => v,
                Err(e) => break 'try_11 Err(e),
            }) {
                Ok(v) => v,
                Err(e) => break 'try_11 Err(e),
            };
            let st: Stat =
                match rt::simfs_meta(match rt::sim::disk::run(&SimOp::Stat(resolved.clone())) {
                    Ok(v) => v,
                    Err(e) => break 'try_11 Err(e),
                }) {
                    Ok(v) => v,
                    Err(e) => break 'try_11 Err(e),
                };
            if !matches!(st.kind, FileKind::Dir) {
                break 'try_11 Err(rt::sys::io(IoKind::NotDir, &resolved));
            }
            let raw: i32 = match match rt::sim::disk::run(&SimOp::Open {
                path: resolved,
                how: OpenHow::Read,
            }) {
                Ok(v) => v,
                Err(e) => break 'try_11 Err(e),
            } {
                SimOut::Fd(raw) => raw,
                _ => break 'try_11 Err(rt::simfs_odd()),
            };
            let sync_res: Result<(), IoError> = match 'try_12: {
                let _ = match rt::sim::disk::run(&SimOp::Sync(raw)) {
                    Ok(v) => v,
                    Err(e) => break 'try_12 Err(e),
                };
                Ok(Ok(()))
            } {
                Ok(v) => v,
                Err(e) => Err(e),
            };
            let _ = rt::sim::disk::run(&SimOp::Close(raw));
            match &sync_res {
                Ok(..) => {}
                Err(error) => break 'try_11 Err(error.clone()),
            }
            Ok(())
        }
        .map_err(|e| e.with_path(&dir.display_safe()))?;
        Ok(())
    }
    fn mmap_ro_os(&self, path: &OsPath) -> Result<ReadMap, IoError> {
        let k: Str = rt::sys::os_path_vkey(path)?;
        let bytes: Vec<u8> = 'try_13: {
            let resolved: Str = match rt::simfs_text(match rt::sim::disk::run(&SimOp::Resolve(k)) {
                Ok(v) => v,
                Err(e) => break 'try_13 Err(e),
            }) {
                Ok(v) => v,
                Err(e) => break 'try_13 Err(e),
            };
            let st: Stat =
                match rt::simfs_meta(match rt::sim::disk::run(&SimOp::Stat(resolved.clone())) {
                    Ok(v) => v,
                    Err(e) => break 'try_13 Err(e),
                }) {
                    Ok(v) => v,
                    Err(e) => break 'try_13 Err(e),
                };
            if !matches!(st.kind, FileKind::File) {
                break 'try_13 Err(rt::sys::io(
                    if matches!(st.kind, FileKind::Dir) {
                        IoKind::IsDir
                    } else {
                        IoKind::Invalid
                    },
                    &resolved,
                ));
            }
            Ok(
                match rt::simfs_bytes(match rt::sim::disk::run(&SimOp::Read(resolved)) {
                    Ok(v) => v,
                    Err(e) => break 'try_13 Err(e),
                }) {
                    Ok(v) => v,
                    Err(e) => break 'try_13 Err(e),
                },
            )
        }
        .map_err(|e| e.with_path(&path.display_safe()))?;
        Ok(rt::ReadMap::from_vec(&bytes))
    }
    fn mmap_ro_fd(&self, fd: Fd) -> Result<ReadMap, IoError> {
        let bytes: Vec<u8> = rt::simfs_mmap_fd_bytes(fd)?;
        Ok(rt::ReadMap::from_vec(&bytes))
    }
    fn mmap_shm_ro_fd(&self, fd: Fd) -> Result<SharedReadMap, IoError> {
        let bytes: Vec<u8> = rt::simfs_mmap_fd_bytes(fd)?;
        Ok(SharedReadMap::from_bytes(&bytes))
    }
    fn read_some_max(&self, fd: Fd, into: &mut Bytes, max_bytes: u64) -> Result<u64, IoError> {
        if max_bytes == 0 {
            return Ok(0);
        }
        let b: Vec<u8> = rt::simfs_bytes(rt::sim::disk::run(&SimOp::ReadSomeMax {
            fd: fd.raw,
            max_bytes,
        })?)?;
        rt::push_bytes(into, &b);
        Ok(b.len() as u64)
    }
    fn exchange(&self, from: &str, to: &str) -> Result<(), IoError> {
        let _ = rt::sim::disk::run(&SimOp::Exchange {
            from: rt::owned(&from),
            to: rt::owned(&to),
        })?;
        Ok(())
    }
    fn set_times(&self, path: &str, atime: FileTime, mtime: FileTime) -> Result<(), IoError> {
        let _ = rt::sim::disk::run(&SimOp::SetTimes {
            path: rt::owned(&path),
            atime,
            mtime,
            follow: true,
        })?;
        Ok(())
    }
    fn set_times_nofollow(
        &self,
        path: &str,
        atime: FileTime,
        mtime: FileTime,
    ) -> Result<(), IoError> {
        let _ = rt::sim::disk::run(&SimOp::SetTimes {
            path: rt::owned(&path),
            atime,
            mtime,
            follow: false,
        })?;
        Ok(())
    }
    fn set_times_fd(&self, fd: Fd, atime: FileTime, mtime: FileTime) -> Result<(), IoError> {
        let _ = rt::sim::disk::run(&SimOp::SetTimesFd {
            fd: fd.raw,
            atime,
            mtime,
        })?;
        Ok(())
    }
}

// std/sys/host.blood
/// The machine's environment: `getenv`, `uname` and the runtime's argument table
/// (`std.os.Argv`).
pub struct SystemEnv;
impl SystemEnv {
    pub fn provide() -> Option<rt::service::Provided> {
        ENV.active()?;
        Some(ENV.provide_fixed(&(&Self as &dyn Env)))
    }
}
impl Env for SystemEnv {
    fn var(&self, name: &str) -> Option<Str> {
        {
            match 'try_1: {
                Ok(Some(match rt::os_env_raw(name) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                }))
            } {
                Ok(v) => v,
                Err(NotFound {}) => None,
            }
        }
    }
    fn var_bytes(&self, name: &str) -> Option<Bytes> {
        { rt::os_env_bytes_raw(name) }
    }
    fn vars_bytes(&self) -> Vec<EnvEntryBytes> {
        rt::rt::env_live_entries_bytes()
    }
    fn arg(&self, i: u64) -> Option<Str> {
        rt::raw::os::argv::get(i)
    }
    fn arg0_bytes(&self) -> Option<Bytes> {
        rt::rt::arg0_bytes()
    }
    fn arg_bytes(&self, i: u64) -> Option<Bytes> {
        rt::rt::arg_bytes_at(i)
    }
    fn hostname(&self) -> Result<Str, IoError> {
        rt::sys_hostname()
    }
}

// std/sys/fs.blood
/// The machine's filesystem, through `libc` on every backend but Metal. A failure is an
/// `IoError` raised here, naming the path. Blocking file, lock, sync, listing, mapping,
/// path-resolve, make_dir_all and remove_tree operations bracket their host calls with
/// `std.rt.enter_blocking(.Syscall)` on non-WASM targets, skipping zero-length reads/writes
/// and non-blocking flock modes; single-step metadata, path-entry and set-times calls stay
/// unbracketed.
pub struct SystemFs;
impl SystemFs {
    pub fn provide() -> Option<rt::service::Provided> {
        FS.active()?;
        Some(FS.provide_fixed(&(&Self as &dyn Fs)))
    }
}
impl Fs for SystemFs {
    /// The file's bytes as one list: the read's buffer handed over whole, not copied byte by
    /// byte. A failed read fails before any of that, so it copies nothing.
    fn read(&self, path: &str) -> Result<Vec<u8>, IoError> {
        let mut b: Bytes = Bytes::new();
        {
            let tok = rt::fs_enter_blocking();
            let end_1__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_1: {
                rt::Flow::Value({
                    let code: i32 = rt::read_code(path, &mut b);
                    if code != 0 {
                        break 'defer_1 rt::Flow::Return(Err(rt::sys::io_of(code, path)));
                    }
                })
            };
            rt::rt::exit_blocking(tok);
            match end_1__ {
                rt::Flow::Value(()) => {}
                rt::Flow::Return(v) => return v,
            }
        }
        Ok(b)
    }
    fn read_into(&self, path: &str, into: &mut Bytes) -> Result<(), IoError> {
        {
            let tok = rt::fs_enter_blocking();
            let end_2__ = 'defer_2: {
                let code: i32 = rt::read_code(path, into);
                if code != 0 {
                    break 'defer_2 Err(rt::sys::io_of(code, path));
                };
                Ok(())
            };
            rt::rt::exit_blocking(tok);
            end_2__
        }
    }
    /// The file's bytes as an owned `str`: UTF-8 validated and transferred from the read buffer
    /// without copying. A failed read fails before validation; invalid UTF-8 drops the buffer and
    /// fails `Malformed`.
    fn read_text(&self, path: &str) -> Result<Str, rt::OneOf2<IoError, Malformed>> {
        let mut b: Bytes = Bytes::new();
        {
            let tok = rt::fs_enter_blocking();
            let end_3__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_3: {
                rt::Flow::Value({
                    let code: i32 = rt::read_code(path, &mut b);
                    if code != 0 {
                        break 'defer_3 rt::Flow::Return(Err(rt::OneOf2::A(rt::sys::io_of(
                            code, path,
                        ))));
                    }
                })
            };
            rt::rt::exit_blocking(tok);
            match end_3__ {
                rt::Flow::Value(()) => {}
                rt::Flow::Return(v) => return v,
            }
        }
        Ok(rt::bytes_into_str(b).map_err(rt::OneOf2::B)?)
    }
    fn write(&self, path: &str, bytes: &Vec<u8>) -> Result<(), IoError> {
        {
            let tok = rt::fs_enter_blocking();
            let end_4__ = 'defer_4: {
                let code: i32 = rt::write_atomic(path, bytes);
                if code != 0 {
                    break 'defer_4 Err(rt::sys::io_of(code, path));
                };
                Ok(())
            };
            rt::rt::exit_blocking(tok);
            end_4__
        }
    }
    fn list(&self, dir: &str) -> Result<Vec<DirEntry>, IoError> {
        let mut out: Vec<DirEntry> = Vec::new();
        {
            let tok = rt::fs_enter_blocking();
            let end_5__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_5: {
                rt::Flow::Value({
                    let code: i32 = rt::list_into(dir, &mut out);
                    if code != 0 {
                        break 'defer_5 rt::Flow::Return(Err(rt::sys::io_of(code, dir)));
                    }
                })
            };
            rt::rt::exit_blocking(tok);
            match end_5__ {
                rt::Flow::Value(()) => {}
                rt::Flow::Return(v) => return v,
            }
        }
        rt::sure(rt::vec_::sort_by(
            &mut out,
            |a: &DirEntry, b: &DirEntry| -> Result<_, std::convert::Infallible> {
                Ok(a.name.cmp(&b.name))
            },
        ));
        Ok(out)
    }
    fn list_lossless(&self, dir: &str) -> Result<DirListing, IoError> {
        let mut listing: DirListing = {
            let tok = rt::fs_enter_blocking();
            let end_6__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_6: {
                rt::Flow::Value({
                    match rt::os::list_dir_lossless(dir) {
                        Ok(v) => v,
                        Err(Errno { code }) => {
                            break 'defer_6 rt::Flow::Return(Err(rt::sys::io_of(code, dir)));
                        }
                    }
                })
            };
            rt::rt::exit_blocking(tok);
            match end_6__ {
                rt::Flow::Value(v) => v,
                rt::Flow::Return(v) => return v,
            }
        };
        rt::sure(rt::vec_::sort_by(
            &mut listing.entries,
            |a: &DirEntry, b: &DirEntry| -> Result<_, std::convert::Infallible> {
                Ok(a.name.cmp(&b.name))
            },
        ));
        Ok(listing)
    }
    fn stat(&self, path: &str) -> Result<Stat, IoError> {
        let st: CStat = match rt::os::lstat(path) {
            Ok(v) => v,
            Err(Errno { code }) => return Err(rt::sys::io_of(code, path)),
        };
        Ok(rt::sys::stat_meta(st))
    }
    fn stat_fd(&self, fd: Fd) -> Result<Stat, IoError> {
        rt::fstat_meta(fd)
    }
    fn read_prealloc_fd(&self, fd: Fd) -> u64 {
        rt::regular_file_prealloc(fd)
    }
    fn remove(&self, path: &str) -> Result<(), IoError> {
        let code: i32 = rt::remove_code(path);
        if code != 0 {
            return Err(rt::sys::io_of(code, path));
        };
        Ok(())
    }
    fn rename(&self, from: &str, to: &str) -> Result<(), IoError> {
        match rt::os::rename(from, to) {
            Ok(()) => {}
            Err(Errno { code }) => return Err(rt::sys::io_of(code, from)),
        };
        Ok(())
    }
    fn create_dir_mode(&self, path: &str, mode: u32) -> Result<(), IoError> {
        match 'try_7: {
            {
                {
                    match rt::raw::sys::fs_sys::mkdir(path, mode) {
                        Ok(v) => v,
                        Err(e) => break 'try_7 Err(e),
                    };
                }
            }
            Ok(())
        } {
            Ok(()) => {}
            Err(Errno { code }) => return Err(rt::sys::io_of(code, path)),
        };
        Ok(())
    }
    fn read_link(&self, path: &str) -> Result<Str, IoError> {
        Ok(match rt::read_link_text(path) {
            Ok(v) => v,
            Err(Errno { code }) => return Err(rt::sys::io_of(code, path)),
        })
    }
    fn resolve(&self, path: &str) -> Result<Str, IoError> {
        if path.is_empty() {
            return Err(rt::sys::io(IoKind::NotFound, path));
        }
        if rt::text::find_byte_in(path, 0, path.len() as u64, 0) < path.len() as u64 {
            return Err(rt::sys::io(IoKind::Invalid, path));
        }
        let flavor: PathFlavor = rt::path::host_flavor();
        let base_own__;
        let base: &str = if rt::sys::resolve_needs_cwd_in(flavor, path) {
            base_own__ = rt::sys::cwd()?;
            &*base_own__
        } else {
            ""
        };
        let tok = rt::fs_enter_blocking();
        let end_8__ = 'defer_8: {
            let mut w: ResolveWalk = rt::path::resolve_start_in(flavor, base, path);
            let mut need_dir = rt::resolve_needs_dir_in(flavor, path);
            Ok(loop {
                match rt::path::resolve_next(&mut w) {
                    None => break rt::path::resolve_finish(&w),
                    Some(cand) => {
                        let step: LinkStep = match 'try_10: {
                            Ok(
                                match match rt::read_link_checked(&cand) {
                                    Ok(v) => v,
                                    Err(e) => break 'try_10 Err(e),
                                } {
                                    LinkTarget::Text(link) => LinkStep::Link(link),
                                    LinkTarget::NonUtf8 => LinkStep::NonUtf8,
                                },
                            )
                        } {
                            Ok(v) => v,
                            Err(Errno { code }) => {
                                if code == libc::EINVAL {
                                    LinkStep::Plain
                                } else if code == libc::ENOENT {
                                    LinkStep::Missing
                                } else {
                                    break 'defer_8 Err(rt::sys::io_of(code, path));
                                }
                            }
                        };
                        match &step {
                            LinkStep::Link(link) => {
                                match rt::resolve_follow_link(&mut w, link, path, &mut need_dir) {
                                    Ok(v) => v,
                                    Err(e) => break 'defer_8 Err(e),
                                }
                            }
                            LinkStep::NonUtf8 => {
                                break 'defer_8 Err(rt::sys::io(IoKind::Invalid, path));
                            }
                            LinkStep::Plain => {
                                if rt::resolve_next_is_parent(&w)
                                    || (need_dir && w.queue.is_empty())
                                {
                                    let st = match rt::os::lstat(&cand) {
                                        Ok(v) => v,
                                        Err(Errno { code }) => {
                                            break 'defer_8 Err(rt::sys::io_of(code, path));
                                        }
                                    };
                                    if !matches!(
                                        rt::mode_kind(rt::sys::stat_mode(st)),
                                        FileKind::Dir
                                    ) {
                                        break 'defer_8 Err(rt::sys::io(IoKind::NotDir, path));
                                    }
                                }
                            }
                            LinkStep::Missing => {
                                if rt::resolve_next_is_parent(&w) {
                                    break 'defer_8 Err(rt::sys::io(IoKind::NotFound, path));
                                }
                            }
                        }
                        continue;
                    }
                }
            })
        };
        rt::rt::exit_blocking(tok);
        end_8__
    }
    fn exists(&self, path: &str) -> Result<bool, IoError> {
        Ok(match rt::os::exists(path) {
            Ok(v) => v,
            Err(Errno { code }) => return Err(rt::sys::io_of(code, path)),
        })
    }
    fn make_dir_all(&self, path: &str) -> Result<(), IoError> {
        let tok = rt::fs_enter_blocking();
        let end_11__ = 'defer_11: {
            match rt::os::mkdir_all(path) {
                Ok(()) => {}
                Err(Errno { code }) => break 'defer_11 Err(rt::sys::io_of(code, path)),
            };
            Ok(())
        };
        rt::rt::exit_blocking(tok);
        end_11__
    }
    fn remove_tree(&self, path: &str) -> Result<(), IoError> {
        let tok = rt::fs_enter_blocking();
        let end_12__ = 'defer_12: {
            let mut failed_rel: Vec<Vec<u8>> = Vec::new();
            match rt::remove_all_tracking(path, &mut failed_rel) {
                Ok(()) => {}
                Err(Errno { code }) => {
                    let shown =
                        rt::remove_tree_error_path_in(rt::path::host_flavor(), path, &failed_rel);
                    break 'defer_12 Err(rt::sys::io_of(code, &shown));
                }
            };
            Ok(())
        };
        rt::rt::exit_blocking(tok);
        end_12__
    }
    fn open(&self, path: &str, how: OpenHow) -> Result<Fd, IoError> {
        let tok = rt::fs_enter_blocking();
        let end_13__ = 'defer_13: {
            Ok(match rt::os::open(path, rt::sys::open_flags(how), 420) {
                Ok(v) => v,
                Err(Errno { code }) => break 'defer_13 Err(rt::sys::io_of(code, path)),
            })
        };
        rt::rt::exit_blocking(tok);
        end_13__
    }
    fn read_some(&self, fd: Fd, into: &mut Bytes) -> Result<u64, IoError> {
        let tok = rt::fs_enter_blocking();
        let end_14__ = 'defer_14: {
            Ok(
                match rt::bytes::bytes_::read_from_fd(into, fd, rt::sys::READ_SPARE) {
                    Ok(v) => v,
                    Err(Errno { code }) => break 'defer_14 Err(rt::sys::io_of(code, "")),
                },
            )
        };
        rt::rt::exit_blocking(tok);
        end_14__
    }
    fn write_all(&self, fd: Fd, bytes: &[u8]) -> Result<(), IoError> {
        let tok = if !bytes.is_empty() {
            rt::fs_enter_blocking()
        } else {
            rt::rt::block_token_none()
        };
        let end_15__ = 'defer_15: {
            match rt::os::write_all(fd, bytes) {
                Ok(()) => {}
                Err(Errno { code }) => break 'defer_15 Err(rt::sys::io_of(code, "")),
            };
            Ok(())
        };
        rt::rt::exit_blocking(tok);
        end_15__
    }
    fn sync(&self, fd: Fd, how: SyncMode) -> Result<(), IoError> {
        let tok = rt::fs_enter_blocking();
        let end_16__ = 'defer_16: {
            match rt::os::sync_as(fd, how) {
                Ok(()) => {}
                Err(Errno { code }) => break 'defer_16 Err(rt::sys::io_of(code, "")),
            };
            Ok(())
        };
        rt::rt::exit_blocking(tok);
        end_16__
    }
    fn lock(&self, fd: Fd, how: FlockMode) -> Result<(), IoError> {
        let tok = if rt::fs_flock_blocks(how) {
            rt::fs_enter_blocking()
        } else {
            rt::rt::block_token_none()
        };
        let end_17__ = 'defer_17: {
            match rt::os::flock(fd, how) {
                Ok(()) => {}
                Err(Errno { code }) => break 'defer_17 Err(rt::sys::io_of(code, "")),
            };
            Ok(())
        };
        rt::rt::exit_blocking(tok);
        end_17__
    }
    fn size(&self, fd: Fd) -> Result<u64, IoError> {
        let meta: Stat = rt::fstat_meta(fd)?;
        Ok(meta.len)
    }
    fn read_at(&self, fd: Fd, at: u64, len: u64, into: &mut Bytes) -> Result<u64, IoError> {
        let start: u64 = into.len() as u64;
        if at > rt::sys::MAX_FILE_LEN
            || len > rt::sys::MAX_FILE_LEN - at
            || len > rt::sys::MAX_FILE_LEN - start
        {
            return Err(rt::sys::io(IoKind::Invalid, ""));
        }
        if len == 0 {
            return Ok(0);
        }
        let tok = rt::fs_enter_blocking();
        let end_18__ = 'defer_18: {
            let raw: i32 = fd.raw;
            Ok(
                match 'try_19: {
                    Ok({
                        if len <= rt::READ_STREAM_CHUNK || into.capacity() as u64 - start >= len {
                            match rt::bytes::bytes_::read_at(into, raw, at, len) {
                                Ok(v) => v,
                                Err(e) => break 'try_19 Err(e),
                            }
                        } else {
                            let pre: u64 = rt::regular_file_prealloc(fd);
                            let mut total: u64 = 0;
                            let mut first: bool = true;
                            loop {
                                let rem: u64 = len - total;
                                if rem == 0 {
                                    break total;
                                }
                                let mut step: u64 = if rem > rt::READ_STREAM_CHUNK {
                                    rt::READ_STREAM_CHUNK
                                } else {
                                    rem
                                };
                                if first && pre > at {
                                    let avail: u64 = pre - at;
                                    let probe: u64 = if avail < rt::READ_BACKED_PREALLOC_CAP {
                                        avail + 1
                                    } else {
                                        avail
                                    };
                                    step = if rem < probe { rem } else { probe };
                                }
                                first = false;
                                let got: u64 =
                                    match rt::bytes::bytes_::read_at(into, raw, at + total, step) {
                                        Ok(v) => v,
                                        Err(e) => break 'try_19 Err(e),
                                    };
                                total = total + got;
                                if got < step {
                                    break total;
                                }
                            }
                        }
                    })
                } {
                    Ok(v) => v,
                    Err(Errno { code }) => {
                        into.truncate(start as usize);
                        break 'defer_18 Err(rt::sys::io_of(code, ""));
                    }
                },
            )
        };
        rt::rt::exit_blocking(tok);
        end_18__
    }
    fn write_at(&self, fd: Fd, at: u64, bytes: &[u8]) -> Result<u64, IoError> {
        rt::write_at_host(fd, at, bytes, true)
    }
    fn truncate(&self, fd: Fd, len: u64) -> Result<(), IoError> {
        if len > rt::sys::MAX_FILE_LEN {
            return Err(rt::sys::io(IoKind::Invalid, ""));
        }
        let tok = rt::fs_enter_blocking();
        let end_21__ = 'defer_21: {
            let raw: i32 = fd.raw;
            loop {
                let got: Attempt<()> = match 'try_23: {
                    match rt::raw::sys::fs_sys::ftruncate(raw, len as i64) {
                        Ok(v) => v,
                        Err(e) => break 'try_23 Err(e),
                    };
                    Ok(Attempt::Done(()))
                } {
                    Ok(v) => v,
                    Err(Errno { code }) => rt::os::interrupted(code),
                };
                match got {
                    Attempt::Done(value) => break value,
                    Attempt::Again => continue,
                    Attempt::Err(code) => break 'defer_21 Err(rt::sys::io_of(code, "")),
                }
            }
            Ok(())
        };
        rt::rt::exit_blocking(tok);
        end_21__
    }
    fn temp_seed(&self, leaf: &str) -> (i32, u64) {
        let p: i32 = rt::os::current_pid() as i32;
        (p, rt::temp_nonce(p, leaf))
    }
    fn copy_file_with(&self, from: &str, to: &str, opts: CopyOptions) -> Result<u64, IoError> {
        let tok = rt::fs_enter_blocking();
        let end_24__ = {
            {
                let _layer_25 = rt::sys::SystemFs::provide();

                rt::fs_copy_host(from, to, opts)
            }
        };
        rt::rt::exit_blocking(tok);
        end_24__
    }
    fn native_fd(&self, fd: Fd) -> Option<NativeFileFd> {
        Some(rt::NativeFileFd::from_host(&fd))
    }
    fn allow_native_child_mutations(&self, _dir: Fd) -> bool {
        true
    }
    fn native_watch_token(&self) -> Option<NativeWatchToken> {
        Some(NativeWatchToken {
            _sealed: 0,
            _pin: Pinned {},
        })
    }
    fn close(&self, fd: Fd) -> Result<(), IoError> {
        match rt::os::close(fd) {
            Ok(()) => {}
            Err(Errno { code }) => return Err(rt::sys::io_of(code, "")),
        };
        Ok(())
    }
    fn open_mode_os(&self, path: &OsPath, how: OpenHow, mode: u32) -> Result<Fd, IoError> {
        let tok = rt::fs_enter_blocking();
        let end_26__ = 'defer_26: {
            Ok(
                match rt::os::open_bytes(path.view_of(), rt::sys::open_flags(how), mode) {
                    Ok(v) => v,
                    Err(Errno { code }) => {
                        break 'defer_26 Err(rt::sys::io_of(code, &path.display_safe()));
                    }
                },
            )
        };
        rt::rt::exit_blocking(tok);
        end_26__
    }
    fn read_into_os(&self, path: &OsPath, into: &mut Bytes) -> Result<(), IoError> {
        let tok = rt::fs_enter_blocking();
        let end_27__ = 'defer_27: {
            match rt::os::read_file_bytes(path.view_of(), into) {
                Ok(()) => {}
                Err(Errno { code }) => {
                    break 'defer_27 Err(rt::sys::io_of(code, &path.display_safe()));
                }
            };
            Ok(())
        };
        rt::rt::exit_blocking(tok);
        end_27__
    }
    fn write_os(&self, path: &OsPath, bytes: &Vec<u8>) -> Result<(), IoError> {
        let tok = rt::fs_enter_blocking();
        let end_28__ = 'defer_28: {
            match rt::os::save_atomic_bytes(path.view_of(), bytes) {
                Ok(()) => {}
                Err(Errno { code }) => {
                    break 'defer_28 Err(rt::sys::io_of(code, &path.display_safe()));
                }
            };
            Ok(())
        };
        rt::rt::exit_blocking(tok);
        end_28__
    }
    fn stat_os(&self, path: &OsPath) -> Result<Stat, IoError> {
        let st: CStat = match rt::os::lstat_bytes(path.view_of()) {
            Ok(v) => v,
            Err(Errno { code }) => return Err(rt::sys::io_of(code, &path.display_safe())),
        };
        Ok(rt::sys::stat_meta(st))
    }
    fn stat_follow_os(&self, path: &OsPath) -> Result<Stat, IoError> {
        let st: CStat = match rt::os::stat_bytes(path.view_of()) {
            Ok(v) => v,
            Err(Errno { code }) => return Err(rt::sys::io_of(code, &path.display_safe())),
        };
        Ok(rt::sys::stat_meta(st))
    }
    fn exists_os(&self, path: &OsPath) -> Result<bool, IoError> {
        Ok(match rt::os::exists_bytes(path.view_of()) {
            Ok(v) => v,
            Err(Errno { code }) => return Err(rt::sys::io_of(code, &path.display_safe())),
        })
    }
    fn remove_os(&self, path: &OsPath) -> Result<(), IoError> {
        let code: i32 = rt::remove_code_bytes(path.view_of());
        if code != 0 {
            return Err(rt::sys::io_of(code, &path.display_safe()));
        };
        Ok(())
    }
    fn rename_os(&self, from: &OsPath, to: &OsPath) -> Result<(), IoError> {
        match rt::os::rename_bytes(from.view_of(), to.view_of()) {
            Ok(()) => {}
            Err(Errno { code }) => return Err(rt::sys::io_of(code, &from.display_safe())),
        };
        Ok(())
    }
    fn link_os(&self, from: &OsPath, to: &OsPath) -> Result<(), IoError> {
        match rt::os::link_bytes(from.view_of(), to.view_of()) {
            Ok(()) => {}
            Err(Errno { code }) => return Err(rt::sys::io_of(code, &to.display_safe())),
        };
        Ok(())
    }
    fn symlink(&self, target: &str, link: &str) -> Result<(), IoError> {
        match rt::os::symlink(target, link) {
            Ok(()) => {}
            Err(Errno { code }) => return Err(rt::sys::io_of(code, link)),
        };
        Ok(())
    }
    fn create_dir_mode_os(&self, path: &OsPath, mode: u32) -> Result<(), IoError> {
        match rt::os::mkdir_bytes(path.view_of(), mode) {
            Ok(()) => {}
            Err(Errno { code }) => return Err(rt::sys::io_of(code, &path.display_safe())),
        };
        Ok(())
    }
    fn sync_dir_os(&self, dir: &OsPath) -> Result<(), IoError> {
        let tok = rt::fs_enter_blocking();
        let end_29__ = 'defer_29: {
            match rt::os::sync_dir_bytes(dir.view_of()) {
                Ok(()) => {}
                Err(Errno { code }) => {
                    break 'defer_29 Err(rt::sys::io_of(code, &dir.display_safe()));
                }
            };
            Ok(())
        };
        rt::rt::exit_blocking(tok);
        end_29__
    }
    fn mmap_ro_os(&self, path: &OsPath) -> Result<ReadMap, IoError> {
        let tok = rt::fs_enter_blocking();
        let end_30__ = 'defer_30: {
            Ok(match rt::os::mmap_ro_bytes(path.view_of()) {
                Ok(v) => v,
                Err(Errno { code }) => {
                    break 'defer_30 Err(rt::sys::io_of(code, &path.display_safe()));
                }
            })
        };
        rt::rt::exit_blocking(tok);
        end_30__
    }
    fn mmap_ro_fd(&self, fd: Fd) -> Result<ReadMap, IoError> {
        Ok(match rt::mmap_ro_fd_range(fd, None) {
            Ok(v) => v,
            Err(Errno { code }) => return Err(rt::sys::io_of(code, "")),
        })
    }
    fn mmap_shm_ro_fd(&self, fd: Fd) -> Result<SharedReadMap, IoError> {
        rt::fs_mmap_shm_ro_fd(fd)
    }
    fn read_some_max(&self, fd: Fd, into: &mut Bytes, max_bytes: u64) -> Result<u64, IoError> {
        if max_bytes == 0 {
            return Ok(0);
        }
        let spare: u64 = into.capacity() as u64 - into.len() as u64;
        let budget: u64 = if spare > rt::sys::READ_SPARE {
            spare
        } else {
            rt::sys::READ_SPARE
        };
        let want: u64 = if max_bytes < budget {
            max_bytes
        } else {
            budget
        };
        let tok = rt::fs_enter_blocking();
        let end_31__ = 'defer_31: {
            Ok(match rt::bytes::bytes_::read_from_fd_upto(into, fd, want) {
                Ok(v) => v,
                Err(Errno { code }) => break 'defer_31 Err(rt::sys::io_of(code, "")),
            })
        };
        rt::rt::exit_blocking(tok);
        end_31__
    }
    fn exchange(&self, from: &str, to: &str) -> Result<(), IoError> {
        match rt::os::exchange(from, to) {
            Ok(()) => {}
            Err(Errno { code }) => return Err(rt::sys::io_of(code, from)),
        };
        Ok(())
    }
    fn set_times(&self, path: &str, atime: FileTime, mtime: FileTime) -> Result<(), IoError> {
        rt::system_set_times_path(path, atime, mtime, true)
    }
    fn set_times_nofollow(
        &self,
        path: &str,
        atime: FileTime,
        mtime: FileTime,
    ) -> Result<(), IoError> {
        rt::system_set_times_path(path, atime, mtime, false)
    }
    fn set_times_fd(&self, fd: Fd, atime: FileTime, mtime: FileTime) -> Result<(), IoError> {
        let raw: i32 = fd.raw;
        match 'try_32: {
            if cfg!(target_os = "linux")
                && matches!(atime, FileTime::Omit)
                && matches!(mtime, FileTime::Omit)
            {
                // Linux futimens(2) returns 0 for two UTIME_OMIT slots without checking closed fds.
                // Linux futimens(2) returns 0 for two UTIME_OMIT slots without checking closed fds.
                let _ = match fd.fstat() {
                    Ok(v) => v,
                    Err(e) => break 'try_32 Err(e),
                };
            } else {
                match rt::os::futimens(raw, rt::file_times_os(atime, mtime)) {
                    Ok(v) => v,
                    Err(e) => break 'try_32 Err(e),
                };
            }
            Ok(())
        } {
            Ok(()) => {}
            Err(Errno { code }) => return Err(rt::sys::io_of(code, "")),
        };
        Ok(())
    }
}

// std/sys/process.blood
/// The machine's process layer. A failure is an `IoError` naming the program or the
/// `Stream.File` that can't be opened.
pub struct SystemProcess;
impl SystemProcess {
    pub fn provide() -> Option<rt::service::Provided> {
        PROCESS.active()?;
        Some(PROCESS.provide_fixed(&(&Self as &dyn Process)))
    }
}
impl Process for SystemProcess {
    fn run_status(&self, cmd: &Command) -> Result<Output, IoError> {
        if cmd.program.is_empty() {
            return Err(rt::sys::io(IoKind::NotFound, ""));
        }
        { rt::run_child(cmd) }
    }
    fn self_path(&self) -> Result<Str, IoError> {
        Ok(match rt::os::self_path() {
            Ok(v) => v,
            Err(Errno { code }) => return Err(rt::sys::io_of(code, "")),
        })
    }
    fn pid(&self) -> u32 {
        rt::os::current_pid()
    }
    fn kill(&self, pid: u64, sig: i32) -> Result<(), Errno> {
        if pid == 0 || pid > rt::sys::PID_MAX {
            return Err(Errno { code: libc::EINVAL });
        }
        {
            let _rc: i32 = rt::raw::sys::proc_sys::send_signal(pid as i32, sig)?;
            Ok(())
        }
    }
    fn ignore_sigpipe(&self) {
        rt::sigpipe_ignore_permanent();
    }
    fn exit(&self, code: u8) {
        rt::os::exit(code);
    }
    fn native_spawn_token(&self) -> Option<NativeSpawnToken> {
        Some(NativeSpawnToken {
            _sealed: 0,
            _pin: Pinned {},
        })
    }
}

// std/sys/host.blood
/// The machine's standard streams: Win32 `ReadFile`/`WriteFile`/`GetConsoleMode` on Windows,
/// and descriptors `0`, `1` and `2` retrying `EINTR` on POSIX. Blocking reads and writes
/// bracket their host call with `std.rt.enter_blocking(.Syscall)` on non-WASM targets, skipping
/// `is_tty` and zero-length calls.
pub struct SystemStdio;
impl SystemStdio {
    pub fn provide() -> Option<rt::service::Provided> {
        STDIO.active()?;
        Some(STDIO.provide_fixed(&(&Self as &dyn Stdio)))
    }
}
impl Stdio for SystemStdio {
    fn read_in(&self, into: &mut Bytes) -> Result<u64, IoError> {
        let tok = rt::stdio_enter_blocking();
        let end_1__ = 'defer_1: {
            {
                let stdin: Fd = rt::os::from_raw(0);
                let got: Attempt<u64> = match 'try_2: {
                    Ok(Attempt::Done(
                        match rt::bytes::bytes_::read_from_fd(into, stdin, rt::sys::READ_SPARE) {
                            Ok(v) => v,
                            Err(e) => break 'try_2 Err(e),
                        },
                    ))
                } {
                    Ok(v) => v,
                    Err(Errno { code }) => Attempt::Err(code),
                };
                let _ = rt::os::into_raw(stdin);
                match got {
                    Attempt::Done(value) => Ok(value),
                    Attempt::Again => Ok(0),
                    Attempt::Err(code) => break 'defer_1 Err(rt::sys::io_of(code, "<stdin>")),
                }
            }
        };
        rt::rt::exit_blocking(tok);
        end_1__
    }
    fn write_out(&self, bytes: &[u8]) -> Result<(), IoError> {
        let mut written: u64 = 0;
        rt::write_stdio(StdioOutput::Stdout, bytes, &mut written)
    }
    fn write_out_progress(&self, bytes: &[u8], written: &mut u64) -> Result<(), IoError> {
        rt::write_stdio(StdioOutput::Stdout, bytes, written)
    }
    fn write_err_bytes(&self, bytes: &[u8]) -> Result<(), IoError> {
        rt::sys_write_err_bytes(bytes)
    }
    fn eprintln(&self, s: &str) {
        let mut line = rt::owned(&s);
        line.push_str("\n");
        let _ = rt::sys_write_err_bytes(line.as_bytes());
    }
    fn is_tty(&self, fd: i32) -> bool {
        if fd < 0 {
            false
        } else {
            rt::raw::sys::stdio_sys::isatty(fd) != 0
        }
    }
    fn read_in_max(&self, into: &mut Bytes, max_bytes: u64) -> Result<u64, IoError> {
        if max_bytes == 0 {
            return Ok(0);
        }
        { rt::sys_read_stdin_fd_max(0, into, max_bytes) }
    }
    fn write_out_no_sigpipe(&self, bytes: &[u8]) -> Result<(), IoError> {
        rt::write_stdio_no_sigpipe(StdioOutput::Stdout, bytes)
    }
    fn write_err_bytes_no_sigpipe(&self, bytes: &[u8]) -> Result<(), IoError> {
        rt::write_stdio_no_sigpipe(StdioOutput::Stderr, bytes)
    }
}

// std/sys/host.blood
/// The process's environment variables and command-line arguments.
/// `Env.Snapshot` serves it from one immutable `environ` snapshot, ready for `shareable service`.
pub trait Env: Send + Sync {
    /// The strict UTF-8 value of environment variable `name`, or `None` when it is unset, `name`
    /// is invalid (empty, `=`, or NUL), or the value is not valid UTF-8. Never produces `U+FFFD`.
    fn var(&self, name: &str) -> Option<Str> {
        rt::service::undefined("std.sys.Env.var")
    }
    /// Lossless raw OS bytes of environment variable `name`, or `None` only when it is unset or
    /// `name` is invalid. On Windows unpaired UTF-16 surrogates use WTF-8 (matching `arg_bytes`).
    fn var_bytes(&self, name: &str) -> Option<Bytes> {
        rt::service::undefined("std.sys.Env.var_bytes")
    }
    /// All environment entries as raw `(key, value)` byte pairs split once at the first `=`, in
    /// layer order. Entries without `=` or with an empty key (such as Windows hidden per-drive
    /// entries `=C:=...`) are omitted.
    fn vars_bytes(&self) -> Vec<EnvEntryBytes> {
        rt::service::undefined("std.sys.Env.vars_bytes")
    }
    /// The `i`th argument after the program's name (`argv[i + 1]`; under `blood run`, the
    /// `i`th after the entry), or `None` past the last. The program's own path is
    /// `std.sys.Process.self_path`. Bytes that aren't UTF-8 become `U+FFFD`; `arg_bytes` returns
    /// them unchanged.
    fn arg(&self, i: u64) -> Option<Str> {
        rt::service::undefined("std.sys.Env.arg")
    }
    /// Raw OS bytes of the program's own name (`argv[0]`), or `None` when the active layer
    /// provides no argument table. Layers that omit this method default to `None`.
    fn arg0_bytes(&self) -> Option<Bytes> {
        None
    }
    /// Raw OS bytes of the `i`th argument after the program's name (`argv[i + 1]`), or `None`
    /// past the last, without lossy `U+FFFD` decoding.
    fn arg_bytes(&self, i: u64) -> Option<Bytes> {
        rt::service::undefined("std.sys.Env.arg_bytes")
    }
    /// The machine's network name, `uname`'s `nodename`.
    fn hostname(&self) -> Result<Str, IoError> {
        rt::service::undefined("std.sys.Env.hostname")
    }
}
pub static ENV: rt::service::Service<dyn Env> = rt::service::Service::new();

// std/sys/fs.blood
/// Host filesystem access: whole-file reads, atomic writes, directory listings, metadata and
/// path mutations.
pub trait Fs: Send + Sync {
    fn read(&self, path: &str) -> Result<Vec<u8>, IoError> {
        rt::service::undefined("std.sys.Fs.read")
    }
    /// Appends the whole file at `path` to `into`, so a caller reading many files reuses one
    /// buffer. A failure leaves the bytes and length of `into` as they were; its capacity may
    /// have grown.
    fn read_into(&self, path: &str, into: &mut Bytes) -> Result<(), IoError> {
        rt::service::undefined("std.sys.Fs.read_into")
    }
    fn read_text(&self, path: &str) -> Result<Str, rt::OneOf2<IoError, Malformed>> {
        rt::service::undefined("std.sys.Fs.read_text")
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
        rt::service::undefined("std.sys.Fs.write")
    }
    /// What `dir` holds, without `.`, `..` or names that aren't UTF-8. [[std.sys.SystemFs]] sorts it
    /// by name.
    fn list(&self, dir: &str) -> Result<Vec<DirEntry>, IoError> {
        rt::service::undefined("std.sys.Fs.list")
    }
    /// Lists `dir` as [[std.sys.Fs.list]] does, plus the raw bytes of any entry name that is not
    /// valid UTF-8 (`invalid`). UTF-8-only virtual layers inherit empty `invalid` via `list`.
    fn list_lossless(&self, dir: &str) -> Result<DirListing, IoError> {
        let _own__ = rt::service::own();
        Ok(DirListing {
            entries: rt::sys::fs::list(dir)?,
            invalid: Vec::new(),
        })
    }
    /// Metadata for `path` itself, the entry a symbolic link is rather than its target (`lstat`):
    /// a link answers `kind = FileKind.Symlink`, so a caller tells the two apart. [[std.sys.Fs.lstat]]
    /// spells the same guarantee for code where the `lstat` answer is the point.
    fn stat(&self, path: &str) -> Result<Stat, IoError> {
        rt::service::undefined("std.sys.Fs.stat")
    }
    /// The metadata of the file open as `fd` (`fstat`), in the shape `stat` answers for a path.
    /// A caller can compare its file_id with the path's without closing the descriptor.
    fn stat_fd(&self, fd: Fd) -> Result<Stat, IoError> {
        rt::service::undefined("std.sys.Fs.stat_fd")
    }
    fn read_prealloc_fd(&self, _fd: Fd) -> u64 {
        rt::READ_PREALLOC_CAP
    }
    fn remove(&self, path: &str) -> Result<(), IoError> {
        rt::service::undefined("std.sys.Fs.remove")
    }
    fn rename(&self, from: &str, to: &str) -> Result<(), IoError> {
        rt::service::undefined("std.sys.Fs.rename")
    }
    /// Creates `path` atomically with permission bits `mode` (masked by umask; e.g. `0o700` = `448`
    /// for private scratch directories). In-memory/simulated layers ignore POSIX mode bits.
    fn create_dir_mode(&self, path: &str, mode: u32) -> Result<(), IoError> {
        rt::service::undefined("std.sys.Fs.create_dir_mode")
    }
    fn read_link(&self, path: &str) -> Result<Str, IoError> {
        rt::service::undefined("std.sys.Fs.read_link")
    }
    /// Resolves `path` against the working directory, expanding symbolic links and folding `.`
    /// and `..`. Missing trailing components stay folded after their resolved prefix; an empty
    /// path or a missing component before `..` fails `NotFound`, a non-directory parent
    /// (including before `..`) fails `NotDir`, and a symlink cycle fails `ELOOP`. If the path
    /// or a link in its final component ends in a separator or a `.` component, resolving
    /// an existing non-directory fails `NotDir`.
    fn resolve(&self, path: &str) -> Result<Str, IoError> {
        rt::service::undefined("std.sys.Fs.resolve")
    }
    /// Whether anything stands at `path` (`lstat`, so a dangling symlink counts). A missing
    /// entry, or a parent that is no directory, answers `false`; any other failure fails.
    fn exists(&self, path: &str) -> Result<bool, IoError> {
        rt::service::undefined("std.sys.Fs.exists")
    }
    /// Makes the directory `path` and every missing one above it, like `mkdir -p`. A directory
    /// or symlink already standing at a step is fine; anything else in the way fails `Exists`.
    fn make_dir_all(&self, path: &str) -> Result<(), IoError> {
        rt::service::undefined("std.sys.Fs.make_dir_all")
    }
    /// Removes the file, link or whole directory tree at `path`, like `rm -r`, unlinking a
    /// symlink and never following it. A `path` that is already gone is done, not a failure.
    /// When removing an entry inside a directory fails, `IoError.path` names that entry.
    fn remove_tree(&self, path: &str) -> Result<(), IoError> {
        rt::service::undefined("std.sys.Fs.remove_tree")
    }
    /// Opens `path` as `how` asks (permission bits `0644` when it creates the file). The
    /// descriptor is close-on-exec, and `close` is the only way to give it back.
    fn open(&self, path: &str, how: OpenHow) -> Result<Fd, IoError> {
        rt::service::undefined("std.sys.Fs.open")
    }
    /// Reads once from `fd` onto the end of `into` (`std.bytes.Bytes.read_from_fd`): how many
    /// bytes landed, `0` at end of file.
    fn read_some(&self, fd: Fd, into: &mut Bytes) -> Result<u64, IoError> {
        rt::service::undefined("std.sys.Fs.read_some")
    }
    /// Writes all of `bytes` to `fd`.
    fn write_all(&self, fd: Fd, bytes: &[u8]) -> Result<(), IoError> {
        rt::service::undefined("std.sys.Fs.write_all")
    }
    /// Flushes `fd`'s written bytes as `how` asks (`std.os.sync_as`).
    fn sync(&self, fd: Fd, how: SyncMode) -> Result<(), IoError> {
        rt::service::undefined("std.sys.Fs.sync")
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
        rt::service::undefined("std.sys.Fs.lock")
    }
    /// The size in bytes of the file open as `fd` (`fstat`).
    fn size(&self, fd: Fd) -> Result<u64, IoError> {
        rt::service::undefined("std.sys.Fs.size")
    }
    /// Appends up to `len` bytes of the file open as `fd`, from file offset `at`, to `into`
    /// (`pread`, so the descriptor's own offset is neither read nor moved): how many landed,
    /// fewer than `len` only at end of file. A failure leaves `into` as it was.
    fn read_at(&self, fd: Fd, at: u64, len: u64, into: &mut Bytes) -> Result<u64, IoError> {
        rt::service::undefined("std.sys.Fs.read_at")
    }
    /// Writes all of `bytes` to the file open as `fd` starting at file offset `at` (`pwrite`, so
    /// the descriptor's own offset is neither read nor moved), returning `bytes.len` once all bytes
    /// have landed. Rejects `at > MAX_FILE_LEN`, `at + bytes.len > MAX_FILE_LEN`, `OpenHow.Append`
    /// (`Invalid` / `EINVAL`), and read-only descriptors (`io_of(EBADF)`).
    fn write_at(&self, fd: Fd, at: u64, bytes: &[u8]) -> Result<u64, IoError> {
        rt::service::undefined("std.sys.Fs.write_at")
    }
    /// Cuts or extends the file open as `fd` to exactly `len` bytes (`ftruncate`); an
    /// extension reads back as zeros.
    fn truncate(&self, fd: Fd, len: u64) -> Result<(), IoError> {
        rt::service::undefined("std.sys.Fs.truncate")
    }
    /// Returns `(pid, nonce)` to seed exclusive sibling temp filenames beside `leaf` in
    /// [[std.sys.Fs.write_atomic]]: real `(getpid, temp_nonce)` on host filesystems and
    /// deterministic `(0, 0)` on virtual or simulated filesystems.
    fn temp_seed(&self, leaf: &str) -> (i32, u64) {
        rt::service::undefined("std.sys.Fs.temp_seed")
    }
    /// Copies the regular file at `from` to `to` under `opts`, answering the bytes copied.
    /// Never follows symlinks at either end, rejects self-copy/hardlinks, and publishes atomically.
    fn copy_file_with(&self, from: &str, to: &str, opts: CopyOptions) -> Result<u64, IoError> {
        rt::service::undefined("std.sys.Fs.copy_file_with")
    }
    /// Opaque [[std.sys.NativeFileFd]] witness carrying a non-owning borrow of `fd` when it names
    /// a real OS descriptor handled by [[std.sys.SystemFs]] (`Some`), or `None` for virtual,
    /// in-memory or simulated layers whose descriptors are not kernel file descriptors.
    fn native_fd(&self, fd: Fd) -> Option<NativeFileFd> {
        rt::service::undefined("std.sys.Fs.native_fd")
    }
    /// Whether the caller may create, write, rename and remove entries directly beneath
    /// this directory and its pinned subdirectories using native descriptor-relative calls.
    /// A reopened directory must match the still-open `dir` by file identity. Forwarding
    /// [[std.sys.Fs.native_fd]] alone leaves these mutations under layer control.
    fn allow_native_child_mutations(&self, _dir: Fd) -> bool {
        false
    }
    /// Sealed token gating the file-watcher helpers (`std.sys.pal_watch_*`), which call the system
    /// directly with paths and descriptor numbers of the caller's choosing. Defaults to `None` (and
    /// `priv` prevents external calls and implicit `..` forwarding), so a layer that narrows
    /// `std.sys.Fs` turns them off; only [[std.sys.SystemFs]] returns `Some`.
    fn native_watch_token(&self) -> Option<NativeWatchToken> {
        None
    }
    fn close(&self, fd: Fd) -> Result<(), IoError> {
        rt::service::undefined("std.sys.Fs.close")
    }
    /// Opens lossless `OsPath` `path` as `how` asks with explicit POSIX permission bits `mode`
    /// when creating a new file (ignored on virtual/in-memory layers).
    fn open_mode_os(&self, path: &OsPath, how: OpenHow, mode: u32) -> Result<Fd, IoError> {
        rt::service::undefined("std.sys.Fs.open_mode_os")
    }
    /// Appends the whole file at lossless `OsPath` `path` to `into`.
    fn read_into_os(&self, path: &OsPath, into: &mut Bytes) -> Result<(), IoError> {
        rt::service::undefined("std.sys.Fs.read_into_os")
    }
    /// Durably writes `bytes` to lossless `OsPath` `path` (`save_atomic`).
    fn write_os(&self, path: &OsPath, bytes: &Vec<u8>) -> Result<(), IoError> {
        rt::service::undefined("std.sys.Fs.write_os")
    }
    /// Metadata for lossless `OsPath` `path` itself without following a final symbolic link (`lstat`).
    fn stat_os(&self, path: &OsPath) -> Result<Stat, IoError> {
        rt::service::undefined("std.sys.Fs.stat_os")
    }
    /// Metadata for lossless `OsPath` `path` following symbolic links (`stat`).
    fn stat_follow_os(&self, path: &OsPath) -> Result<Stat, IoError> {
        rt::service::undefined("std.sys.Fs.stat_follow_os")
    }
    /// Whether anything stands at lossless `OsPath` `path` (`lstat`, so a dangling symlink counts).
    fn exists_os(&self, path: &OsPath) -> Result<bool, IoError> {
        rt::service::undefined("std.sys.Fs.exists_os")
    }
    /// Removes the file, symlink, or empty directory at lossless `OsPath` `path`.
    fn remove_os(&self, path: &OsPath) -> Result<(), IoError> {
        rt::service::undefined("std.sys.Fs.remove_os")
    }
    /// Atomically renames lossless `OsPath` `from` over `to`.
    fn rename_os(&self, from: &OsPath, to: &OsPath) -> Result<(), IoError> {
        rt::service::undefined("std.sys.Fs.rename_os")
    }
    /// Hard-links lossless `OsPath` `from` to `to`, failing `Exists` if `to` already exists.
    fn link_os(&self, from: &OsPath, to: &OsPath) -> Result<(), IoError> {
        rt::service::undefined("std.sys.Fs.link_os")
    }
    /// Creates a symbolic link at `link` pointing to `target` (`symlinkat(2)` on POSIX). Fails
    /// `ENOSYS` on Windows, WASM, and virtual layers unless overridden (implemented by
    /// [[std.sys.MemFs]] and [[std.sys.SimFs]]).
    fn symlink(&self, _target: &str, link: &str) -> Result<(), IoError> {
        let _own__ = rt::service::own();
        Err(rt::sys::io_of(libc::ENOSYS, link))
    }
    /// Creates directory at lossless `OsPath` `path` with permission bits `mode`.
    fn create_dir_mode_os(&self, path: &OsPath, mode: u32) -> Result<(), IoError> {
        rt::service::undefined("std.sys.Fs.create_dir_mode_os")
    }
    /// Flushes directory metadata at lossless `OsPath` `dir` (`""` means working directory `"."`).
    fn sync_dir_os(&self, dir: &OsPath) -> Result<(), IoError> {
        rt::service::undefined("std.sys.Fs.sync_dir_os")
    }
    /// Maps regular file at lossless `OsPath` `path` read-only as a linear `std.ReadMap`.
    fn mmap_ro_os(&self, path: &OsPath) -> Result<ReadMap, IoError> {
        rt::service::undefined("std.sys.Fs.mmap_ro_os")
    }
    /// Maps the regular file already open as `fd` read-only over that descriptor, without
    /// re-resolving any path (no TOCTOU): `SystemFs` maps it directly with one `fstat`, while
    /// `MemFs`/`SimFs` answer an owned point-in-time snapshot of the open descriptor's bytes.
    fn mmap_ro_fd(&self, fd: Fd) -> Result<ReadMap, IoError> {
        rt::service::undefined("std.sys.Fs.mmap_ro_fd")
    }
    /// Maps the shared-memory regular file already open as `fd` read-only as an aliasing-safe
    /// `std.SharedReadMap`: another process may write the pages concurrently, so reads go only
    /// through bounds-checked atomic loads (`load_u32_le`, `load_u64_le`, `copy_out`).
    fn mmap_shm_ro_fd(&self, fd: Fd) -> Result<SharedReadMap, IoError> {
        rt::service::undefined("std.sys.Fs.mmap_shm_ro_fd")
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
        let _own__ = rt::service::own();
        Err(rt::sys::io_of(libc::ENOTSUP, ""))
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
        let _own__ = rt::service::own();
        Err(rt::sys::io_of(libc::ENOTSUP, ""))
    }
    /// Sets access and modification timestamps on `path`, following a trailing symbolic link
    /// (`utimensat(AT_FDCWD, path, times, 0)` on POSIX; `SetFileInformationByHandle(FileBasicInfo)`
    /// on Windows). Because [[std.sys.Stat]] exposes only `modified`, [[std.sys.MemFs]] and
    /// [[std.sys.SimFs]] accept `atime` and store only `mtime`. Both virtual layers use a
    /// deterministic counter updated only by `set_times*`, not wall-clock writes or truncates.
    /// Fails `ENOSYS` on WASM and on layers that do not override this op.
    fn set_times(&self, path: &str, _atime: FileTime, _mtime: FileTime) -> Result<(), IoError> {
        let _own__ = rt::service::own();
        Err(rt::sys::io_of(libc::ENOSYS, path))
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
        let _own__ = rt::service::own();
        Err(rt::sys::io_of(libc::ENOSYS, path))
    }
    /// Sets access and modification timestamps on open descriptor `fd` (`futimens(2)` on POSIX;
    /// `SetFileInformationByHandle(FileBasicInfo)` with a `ReOpenFile` fallback on Windows). Works
    /// on read-only and directory descriptors on POSIX, Windows, [[std.sys.MemFs]], and
    /// [[std.sys.SimFs]]. Fails `ENOSYS` on WASM and on layers that do not override this op.
    fn set_times_fd(&self, _fd: Fd, _atime: FileTime, _mtime: FileTime) -> Result<(), IoError> {
        let _own__ = rt::service::own();
        Err(rt::sys::io_of(libc::ENOSYS, ""))
    }
}
pub static FS: rt::service::Service<dyn Fs> = rt::service::Service::new();

// std/sys.blood
pub trait Process: Send + Sync {
    /// Runs `cmd` and returns its status as data. Use [[std.sys.Process.run]] to require exit code zero.
    fn run_status(&self, cmd: &Command) -> Result<Output, IoError> {
        rt::service::undefined("std.sys.Process.run_status")
    }
    /// The running program's own path as the platform states it (`std.os.self_path`).
    fn self_path(&self) -> Result<Str, IoError> {
        rt::service::undefined("std.sys.Process.self_path")
    }
    /// This process's id (`getpid`).
    fn pid(&self) -> u32 {
        rt::service::undefined("std.sys.Process.pid")
    }
    /// Sends `sig` to process `pid`: `0` asks only whether it exists, which is how a caller
    /// holding a pid it wrote earlier tells a live writer from one that exited (`ESRCH`). A pid
    /// of `0` or above `INT_MAX` would signal a process group, so it fails `EINVAL` instead. On
    /// Windows, non-zero signals in `1..=255` terminate `pid` via `TerminateProcess` with
    /// `0xC000_0009` (`SIGKILL`) or a customer-defined NTSTATUS sentinel (`0xE042_4C00 + sig`,
    /// not `128 + sig`) decoded back to `Exit.Signal` on wait; values outside `0..=255` fail
    /// `EINVAL`.
    fn kill(&self, pid: u64, sig: i32) -> Result<(), Errno> {
        rt::service::undefined("std.sys.Process.kill")
    }
    /// Makes `SIGPIPE` ignored by this process, so writing to a pipe no one reads fails `EPIPE`
    /// at the write instead of ending the process. A failure leaves the disposition as it was and
    /// is dropped, which is what every caller can do about it.
    fn ignore_sigpipe(&self) {
        rt::service::undefined("std.sys.Process.ignore_sigpipe")
    }
    /// Ends the process with exit status `code`. The machine layer never returns; a test's
    /// layer may.
    fn exit(&self, code: u8) {
        rt::service::undefined("std.sys.Process.exit")
    }
    /// Sealed token gating native OS dispatch in standalone `std.sys` helpers: the process runners
    /// (`spawn_io`, `spawn_stdin`, `run_bytes`, `batch_run`, `run_prepared_batch`, `spawn_stdin_raw`,
    /// `spawn_stdout_raw`, `run_raw_inherit`) fail `IoKind.Denied` on `None`, and
    /// `ignore_sigpipe_scoped` returns an inactive guard. Defaults to `None` (and `priv` prevents
    /// external calls and implicit `..` forwarding); only `SystemProcess` returns `Some`.
    fn native_spawn_token(&self) -> Option<NativeSpawnToken> {
        None
    }
}
pub static PROCESS: rt::service::Service<dyn Process> = rt::service::Service::new();

// std/sys/host.blood
/// The process's standard streams: input read in chunks, output written whole, and an error line
/// that cannot fail. A test provides its own layer to feed input or keep what was written.
pub trait Stdio: Send + Sync {
    /// Reads once from standard input onto the end of `into`: how many bytes landed, `0` at end
    /// of input. A failure names `"<stdin>"`.
    fn read_in(&self, into: &mut Bytes) -> Result<u64, IoError> {
        rt::service::undefined("std.sys.Stdio.read_in")
    }
    /// Writes all of `bytes` to standard output. A failure names `"<stdout>"`.
    fn write_out(&self, bytes: &[u8]) -> Result<(), IoError> {
        rt::service::undefined("std.sys.Stdio.write_out")
    }
    /// Receives a zero cursor and records the accepted prefix even on failure. The default
    /// can only record a successful whole write.
    fn write_out_progress(&self, bytes: &[u8], written: &mut u64) -> Result<(), IoError> {
        let _own__ = rt::service::own();
        rt::sys::stdio::write_out(bytes)?;
        *written = bytes.len() as u64;
        Ok(())
    }
    /// Writes all of `bytes` to standard error. A failure names `"<stderr>"`.
    fn write_err_bytes(&self, bytes: &[u8]) -> Result<(), IoError> {
        rt::service::undefined("std.sys.Stdio.write_err_bytes")
    }
    /// Writes `s` and a newline to standard error in one write; a failed write is dropped.
    fn eprintln(&self, s: &str) {
        rt::service::undefined("std.sys.Stdio.eprintln")
    }
    /// Whether descriptor `fd` (`0` stdin, `1` stdout, `2` stderr) refers to a terminal (`isatty(3)`).
    fn is_tty(&self, fd: i32) -> bool {
        rt::service::undefined("std.sys.Stdio.is_tty")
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
        let _own__ = rt::service::own();
        Err(rt::sys::io_of(libc::ENOTSUP, "<stdin>"))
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
        let _own__ = rt::service::own();
        rt::sys::stdio::write_out(bytes)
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
        let _own__ = rt::service::own();
        rt::sys::stdio::write_err_bytes(bytes)
    }
}
pub static STDIO: rt::service::Service<dyn Stdio> = rt::service::Service::new();

// std/sys/fs.blood
/// The longest file `std.sys.Fs.truncate` can ask for: `off_t` is signed 64-bit.
pub const MAX_FILE_LEN: u64 = 9223372036854775807;

// std/sys/fs.blood
/// The free bytes a descriptor read (`Fs.read_some`, `Net.recv`, `Stdio.read_in`) makes room for
/// at the end of its `Bytes` before it reads.
pub const READ_SPARE: u64 = 4096;

// std/sys/process.blood
/// The signal that cannot be caught or ignored, for a child that outlived its run budget.
pub const SIGKILL: i32 = 9;

// std/sys/process.blood
/// The signal a write to a pipe no one reads raises, which ends a process that does not ignore it.
pub const SIGPIPE: i32 = 13;

// std/sys/process.blood
/// `sigprocmask`'s "add these to the mask" and "set the mask to this" (`SIG_BLOCK`, `SIG_SETMASK`).
pub const SIG_BLOCK: i32 = if cfg!(target_os = "linux") { 0 } else { 1 };

// std/sys/process.blood
pub const SIG_SETMASK: i32 = if cfg!(target_os = "linux") { 2 } else { 3 };

// std/sys/pal/win/host.blood
pub const WIN_CP_UTF8: u32 = 65001;

// std/sys/pal/win/host.blood
pub const WIN_DISABLE_NEWLINE_AUTO_RETURN: u32 = 0x0008;

// std/sys/pal/win/host.blood
pub const WIN_ENABLE_ECHO_INPUT: u32 = 0x0004;

// std/sys/pal/win/host.blood
/// Mandatory flag required by Windows `SetConsoleMode` to clear `ENABLE_QUICK_EDIT_MODE`.
pub const WIN_ENABLE_EXTENDED_FLAGS: u32 = 0x0080;

// std/sys/pal/win/host.blood
pub const WIN_ENABLE_LINE_INPUT: u32 = 0x0002;

// std/sys/pal/win/host.blood
/// Win32 console input/output mode flags (`<wincon.h>`), shared with `pkg/terminal`.
pub const WIN_ENABLE_PROCESSED_INPUT: u32 = 0x0001;

// std/sys/pal/win/host.blood
pub const WIN_ENABLE_PROCESSED_OUTPUT: u32 = 0x0001;

// std/sys/pal/win/host.blood
pub const WIN_ENABLE_QUICK_EDIT_MODE: u32 = 0x0040;

// std/sys/pal/win/host.blood
pub const WIN_ENABLE_VIRTUAL_TERMINAL_INPUT: u32 = 0x0200;

// std/sys/pal/win/host.blood
pub const WIN_ENABLE_VIRTUAL_TERMINAL_PROCESSING: u32 = 0x0004;

// std/sys/pal/win/host.blood
pub const WIN_ENABLE_WINDOW_INPUT: u32 = 0x0008;

// std/sys/pal/win/host.blood
pub const WIN_FOCUS_EVENT: u16 = 0x0010;

// std/sys/pal/win/host.blood
/// Win32 `INPUT_RECORD.EventType` tags (`<wincontypes.h>`), shared with `pkg/terminal`.
pub const WIN_KEY_EVENT: u16 = 0x0001;

// std/sys/pal/win/host.blood
pub const WIN_WINDOW_BUFFER_SIZE_EVENT: u16 = 0x0004;

// std/sys/process.blood
/// `waitpid`'s flag for reporting a running child at once instead of waiting for it.
pub const WNOHANG: i32 = 1;

// std/sys/process/linux_chdir.blood
/// Adds a child working-directory change (`posix_spawn_file_actions_addchdir_np`) to `actions`.
/// On Linux the symbol is resolved via `dlsym` so binaries remain linkable against glibc 2.27–2.28
/// (which lack it), returning `ENOSYS` when absent. Returns `EINVAL` when `path` contains an
/// embedded NUL byte on Linux (before symbol lookup) or macOS.
pub(crate) fn actions_dir(actions: &mut SpawnActions, path: &str) -> i32 {
    if cfg!(target_os = "linux") {
        if rt::has_nul(path) {
            return libc::EINVAL;
        }
        let fp: u64 = rt::linux_addchdir_fp();
        if fp == 0 {
            return libc::ENOSYS;
        }
        return rt::raw::sys::linux_chdir_sys::addchdir(fp, actions, path);
    }
    if cfg!(target_os = "macos") {
        return match rt::raw::sys::proc_sys::actions_dir(actions, path) {
            Ok(v) => v,
            Err(Errno { code }) => code,
        };
    }
    libc::ENOSYS
}

// std/sys.blood
pub fn arg(cmd: &mut Command, a: &str) {
    cmd.args.push(rt::owned(&a));
}

// std/sys/process/spawn.blood
/// Marks descriptor `raw` close-on-exec, so no child keeps it past its own actions, retrying
/// `EINTR`. No-op on Windows (where `win_fd_table` handles are created non-inheritable) and WASM.
pub fn close_on_exec(raw: i32) -> Result<(), Errno> {
    loop {
        let got: Attempt<i32> = match 'try_2: {
            Ok(Attempt::Done(
                match rt::raw::os::libc::fcntl(raw, rt::os::F_SETFD, rt::os::FD_CLOEXEC) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                },
            ))
        } {
            Ok(v) => v,
            Err(Errno { code }) => rt::os::interrupted(code),
        };
        if matches!(rt::os::settle(got)?, Some(..)) {
            break;
        }
    }
    Ok(())
}

// std/sys/fs.blood
/// Closes `fd` through `std.sys.Fs.close`, ignoring any `IoError`. Intended for `defer` and
/// error-cleanup paths (`defer std.sys.close_quiet(move fd)`) so a secondary close failure does
/// not mask the caller's original failure. It names no `std.os.Libc`, so a package with
/// `caps: [.Fs]` and no `ffi` (or a `.Net`/`.Fs` library above one) closes quietly without a
/// hand-rolled wrapper.
pub fn close_quiet(fd: Fd) {
    let _ = rt::sys::fs::close(fd);
}

// std/sys/process/capture/drain.blood
/// Closes descriptor `raw`, ignoring the error of a descriptor already closed; `-1` is none.
pub fn close_raw(raw: i32) {
    if raw >= 0 {
        let fd: Fd = rt::os::from_raw(raw);
        rt::os::close_quiet(fd);
    }
}

// std/sys.blood
/// A `Command` for `program` with no arguments and the current working directory.
pub fn command(program: &str) -> Command {
    Command {
        program: rt::owned(&program),
        args: Vec::new(),
        cwd: Str::new(),
        stdout: Stream::Capture,
        stderr: Stream::Capture,
        timeout_ns: 0,
        env: None,
        raw_win_args: None,
    }
}

// std/sys/fs/stat.blood
/// The process's working directory, absolute (`getcwd` / Win32 `GetCurrentDirectoryW`): a first
/// 4096-byte ask, doubled while the host answers `ERANGE` up to `CWD_MAX_CAP` (`ENAMETOOLONG`
/// past it), and any other refusal reported as the `errno` it is, naming `.`.
pub fn cwd() -> Result<Str, IoError> {
    Ok({
        let mut cap: u64 = rt::CWD_FIRST_CAP;
        loop {
            let buf = &mut rt::filled::<u8>(0, cap)[..];
            let ok: u64 = rt::raw::sys::fs_sys::getcwd(buf);
            if ok != 0 {
                let n: u64 = {
                    let to = buf.len() as u64;
                    rt::bytes::find_byte(buf, 0, to, 0)
                };
                if n == 0 {
                    return Err(rt::sys::io_of(libc::EINVAL, "."));
                }
                let path: Str = match bytes_to_str(&buf[..n as usize]) {
                    Ok(v) => v,
                    Err(Malformed { at: _ }) => return Err(rt::sys::io_of(libc::EINVAL, ".")),
                };
                break path;
            }
            let code: i32 = rt::cwd_errno();
            if code == libc::ERANGE && cap < rt::CWD_MAX_CAP {
                {
                    cap = cap * 2;
                    continue;
                };
            }
            if code == libc::ERANGE {
                return Err(rt::sys::io_of(libc::ENAMETOOLONG, "."));
            }
            return Err(rt::sys::io_of(code, "."));
        }
    })
}

// std/sys/pal/win/host.blood
/// Idempotently enables `ENABLE_VIRTUAL_TERMINAL_PROCESSING` on Windows when `fd` is a real
/// Win32 console handle; returns `false` only when `fd` is a real legacy console that refuses VT
/// mode, so fake-`Stdio` tests running under a piped harness stay deterministic on Windows.
pub fn enable_vt_if_console(fd: i32) -> bool {
    { true }
}

// std/sys/pal/win/host.blood
/// Enables `ENABLE_VIRTUAL_TERMINAL_PROCESSING` (`0x0004`) on Windows `STD_OUTPUT_HANDLE` when
/// stdout is an interactive console. Returns `true` if VT ANSI escapes are supported (always
/// `true` on non-Windows targets), or `false` on legacy `conhost` consoles where VT cannot be
/// enabled so callers avoid emitting raw escape sequences.
pub fn enable_vt_out() -> bool {
    rt::sys::enable_vt_fd(1)
}

// std/sys/signals/sigpipe.blood
/// Ignores `SIGPIPE` for the lifetime of the returned linear [[std.sys.SigpipeGuard]].
/// Nested calls increment a shared refcount without clobbering the `0 -> 1` saved disposition;
/// [[std.sys.SigpipeGuard.restore]] restores the full saved `sigaction` only when the final guard
/// drops and only if our `SIG_IGN` is still installed ([[std.sys.SigpipeGuard.reraise]] does the
/// same and then re-raises `SIGPIPE`). Returns an inactive no-op (`owned == false`) when the
/// active `Process` layer disallows native spawning or on Windows/WASM.
pub fn ignore_sigpipe_scoped() -> Result<SigpipeGuard, Errno> {
    if !rt::sys::allows_native_spawn() {
        return Ok(SigpipeGuard {
            active: false,
            is_owned: false,
        });
    }
    let tbl: u64 = rt::sys::sig_table_get();
    rt::sys::sig_table_lock(tbl);
    let end_1__ = 'defer_1: {
        let count: u32 = rt::sys::sigpipe_count_get(tbl);
        if count == 4294967295 {
            break 'defer_1 Err(Errno { code: libc::ERANGE });
        }
        if count > 0 {
            rt::sys::sigpipe_count_set(tbl, count + 1);
            let owned: bool = rt::sys::sigpipe_owned_get(tbl);
            break 'defer_1 Ok(SigpipeGuard {
                active: true,
                is_owned: owned,
            });
        }
        if cfg!(target_os = "macos") {
            let mut cur: DarwinSigaction = DarwinSigaction {
                handler: 0,
                mask: 0,
                flags: 0,
            };
            let qrc: i32 = rt::sys::darwin_sigaction_retry(rt::sys::SIGPIPE, None, &mut cur);
            if qrc != 0 {
                break 'defer_1 Err(Errno { code: qrc });
            }
            if cur.handler == rt::os::SIG_IGN {
                rt::sys::sigpipe_owned_set(tbl, false);
                rt::sys::sigpipe_count_set(tbl, 1);
                break 'defer_1 Ok(SigpipeGuard {
                    active: true,
                    is_owned: false,
                });
            }
            let ign: DarwinSigaction = DarwinSigaction {
                handler: rt::os::SIG_IGN,
                mask: 0,
                flags: 0,
            };
            let mut prev: DarwinSigaction = DarwinSigaction {
                handler: 0,
                mask: 0,
                flags: 0,
            };
            let rc: i32 = rt::sys::darwin_sigaction_retry(rt::sys::SIGPIPE, Some(ign), &mut prev);
            if rc != 0 {
                break 'defer_1 Err(Errno { code: rc });
            }
            let owned: bool = prev.handler != rt::os::SIG_IGN;
            if owned {
                rt::sys::sigpipe_saved_darwin_set(tbl, prev);
            }
            rt::sys::sigpipe_owned_set(tbl, owned);
            rt::sys::sigpipe_count_set(tbl, 1);
            Ok(SigpipeGuard {
                active: true,
                is_owned: owned,
            })
        } else if cfg!(target_os = "linux") {
            let mut cur: LinuxSigaction = LinuxSigaction {
                handler: 0,
                mask: [0u64; 16],
                flags: 0,
                pad: 0,
                restorer: 0,
            };
            let qrc: i32 = rt::sys::linux_sigaction_retry(rt::sys::SIGPIPE, None, &mut cur);
            if qrc != 0 {
                break 'defer_1 Err(Errno { code: qrc });
            }
            if cur.handler == rt::os::SIG_IGN {
                rt::sys::sigpipe_owned_set(tbl, false);
                rt::sys::sigpipe_count_set(tbl, 1);
                break 'defer_1 Ok(SigpipeGuard {
                    active: true,
                    is_owned: false,
                });
            }
            let ign: LinuxSigaction = LinuxSigaction {
                handler: rt::os::SIG_IGN,
                mask: [0u64; 16],
                flags: 0,
                pad: 0,
                restorer: 0,
            };
            let mut prev: LinuxSigaction = LinuxSigaction {
                handler: 0,
                mask: [0u64; 16],
                flags: 0,
                pad: 0,
                restorer: 0,
            };
            let rc: i32 = rt::sys::linux_sigaction_retry(rt::sys::SIGPIPE, Some(ign), &mut prev);
            if rc != 0 {
                break 'defer_1 Err(Errno { code: rc });
            }
            let owned: bool = prev.handler != rt::os::SIG_IGN;
            if owned {
                rt::sys::sigpipe_saved_linux_set(tbl, prev);
            }
            rt::sys::sigpipe_owned_set(tbl, owned);
            rt::sys::sigpipe_count_set(tbl, 1);
            Ok(SigpipeGuard {
                active: true,
                is_owned: owned,
            })
        } else {
            Ok(SigpipeGuard {
                active: false,
                is_owned: false,
            })
        }
    };
    rt::sys::sig_table_unlock(tbl);
    end_1__
}

// std/sys.blood
pub fn in_dir(cmd: &mut Command, cwd: &str) {
    cmd.cwd = rt::owned(&cwd);
}

// std/sys/process/spawn.blood
/// The host's environment, one `KEY=VALUE` entry each, for a child's explicit `envp`, read in
/// one pass via [`std.rt.env_at`], which returns an owned copy of each entry and `None` past the
/// last one.
pub fn inherited_env() -> Vec<Str> {
    rt::read_inherited_env(false)
}

// std/sys.blood
/// The `IoError` for `kind` at `path`: the one way a caller builds an io failure by name.
pub fn io(kind: IoKind, path: &str) -> IoError {
    IoError {
        kind,
        path: rt::os_shown(path),
    }
}

// std/sys.blood
/// The `IoError` for `code`, the `errno` a host call failed with, at `path`: the same builder
/// from the number the host reported. (`std.sys.Process`'s file reads it; a priv fn in this
/// file cannot cross to it.)
pub fn io_of(code: i32, path: &str) -> IoError {
    IoError {
        kind: rt::io_kind(code),
        path: rt::os_shown(path),
    }
}

// std/sys/signals/linux_tid.blood
/// Linux `pthread_key_create` thread-exit destructor for `SIG_TBL_LINUX_TLS_KEY`.
///
/// Clears any remaining `deferred_unblock` bits for the exiting thread's monotonic `tid` (`val`),
/// marks the slot `exited` so a later cross-thread close of a moved watcher never records deferred
/// bits on a dead thread, and frees the slot once all per-signal counts are zero. Touches only raw
/// atomics on `RtRoot[ROOT_SIGNALS_TABLE]` and the raw futex lock (zero Blood heap allocations).
pub(crate) fn linux_sig_tls_dtor(val: u64) {
    if !cfg!(target_os = "linux") || val == 0 {
        return;
    }
    let tbl: u64 = rt::rt::atomic_load_at::<u64>(
        rt::rt::root_at(rt::rt::ROOT_SIGNALS_TABLE),
        rt::sync::Ordering::Acquire,
    );
    if tbl == 0 {
        return;
    }
    rt::sys::sig_table_lock(tbl);
    if rt::sys::linux_deferred_slots_get(tbl) != 0 || rt::sys::linux_live_watchers_get(tbl) != 0 {
        if let Some(at) = rt::sys::linux_tid_slot_find(tbl, val) {
            rt::sys::linux_tid_slot_exited_set(at, true);
            let def_mask: u8 = rt::sys::linux_tid_slot_deferred_get(at);
            if def_mask != 0 {
                rt::sys::linux_tid_clear_deferred_at(tbl, at, def_mask);
            } else {
                rt::sys::linux_tid_slot_maybe_reset(at);
            }
        }
    }
    rt::sys::sig_table_unlock(tbl);
}

// std/sys/fs.blood
/// The `open` flags `how` names; `std.os.open` adds close-on-exec.
pub fn open_flags(how: OpenHow) -> i32 {
    match how {
        OpenHow::Read => rt::os::O_RDONLY,
        OpenHow::ReadNonBlock => rt::os::O_RDONLY | rt::os::O_NONBLOCK,
        OpenHow::ReadNonBlockNoFollow => {
            rt::os::O_RDONLY | rt::os::O_NONBLOCK | rt::os::o_nofollow()
        }
        OpenHow::WriteOnly => rt::os::O_WRONLY,
        OpenHow::WriteOnlyNoFollow => rt::os::O_WRONLY | rt::os::o_nofollow(),
        OpenHow::ReadWrite => rt::os::O_RDWR,
        OpenHow::ReadWriteCreate => rt::os::O_RDWR | rt::os::O_CREAT,
        OpenHow::ReadWriteCreateNoFollow => rt::os::O_RDWR | rt::os::O_CREAT | rt::os::o_nofollow(),
        OpenHow::ReadCreate => rt::os::O_RDONLY | rt::os::O_CREAT,
        OpenHow::Truncate => rt::os::O_WRONLY | rt::os::O_CREAT | rt::os::O_TRUNC,
        OpenHow::Append => rt::os::O_WRONLY | rt::os::O_CREAT | rt::os::O_APPEND,
        OpenHow::CreateNew => rt::os::O_WRONLY | rt::os::O_CREAT | rt::os::O_EXCL,
        OpenHow::ReadWriteNoFollow => rt::os::O_RDWR | rt::os::o_nofollow(),
        OpenHow::ReadWriteCreateNew => rt::os::O_RDWR | rt::os::O_CREAT | rt::os::O_EXCL,
        OpenHow::ReadWriteCreateTrunc => rt::os::O_RDWR | rt::os::O_CREAT | rt::os::O_TRUNC,
    }
}

// std/sys/fs.blood
/// Bijective virtual path key for in-memory/simulated `std.sys.Fs` layers:
/// - Rejects embedded NUL bytes with `IoKind.Invalid` (`path.display_safe()`).
/// - Rejects non-UTF-8 `OsPath` bytes when `std.os.target() is .Windows` (Windows).
/// - Returns valid UTF-8 paths containing no `0x01` byte verbatim so `str` and `OsPath` ops share
///   the exact same virtual tree entry.
/// - Escapes `0x01` as `"\x0101"` and each ill-formed UTF-8 byte as `"\x01<hh>"`, keeping POSIX
///   separators (`'/'`, `'.'`) intact while never colliding with literal `U+FFFD` or `"\xhh"`.
pub fn os_path_vkey(path: &OsPath) -> Result<Str, IoError> {
    let b = path.view_of();
    if rt::bytes::find_byte(b, 0, b.len() as u64, 0) < b.len() as u64 {
        return Err(rt::sys::io(IoKind::Invalid, &path.display_safe()));
    }
    let fast: Option<Str> = match 'try_1: {
        Ok(Some(
            (match bytes_to_str(b) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            })
            .clone(),
        ))
    } {
        Ok(v) => v,
        Err(Malformed { .. }) => None,
    };
    if let Some(s) = &fast {
        if rt::bytes::find_byte(b, 0, b.len() as u64, 1) == b.len() as u64 {
            return Ok(rt::owned(&s));
        }
    }
    let mut out: Str = Str::new();
    let mut i: u64 = 0;
    while i < b.len() as u64 {
        let b0: u8 = b[i as usize];
        if b0 == 1 {
            rt::push_vkey_escape(&mut out, 1);
            i += 1;
            continue;
        }
        if b0 < 128 {
            rt::text::push_byte(&mut out, b0);
            i += 1;
            continue;
        }
        let w: u64 = if b0 >= 194 && b0 <= 223 {
            2
        } else if b0 >= 224 && b0 <= 239 {
            3
        } else if b0 >= 240 && b0 <= 244 {
            4
        } else {
            0
        };
        if w > 0 && i + w <= b.len() as u64 {
            let chunk: Option<Str> = match 'try_3: {
                Ok(Some(
                    (match bytes_to_str(&b[i as usize..(i + w) as usize]) {
                        Ok(v) => v,
                        Err(e) => break 'try_3 Err(e),
                    })
                    .clone(),
                ))
            } {
                Ok(v) => v,
                Err(Malformed { .. }) => None,
            };
            if let Some(ch) = &chunk {
                out.push_str(ch);
                i += w;
                continue;
            }
        }
        rt::push_vkey_escape(&mut out, b0);
        i += 1;
    }
    Ok(out)
}

// std/sys/pal/watch/darwin.blood
/// The kernel's own path for `path`: `F_GETPATH` on the directory's descriptor states the case
/// and Unicode form the file system stores, which is the only spelling `FSEvents` ever reports. A
/// root attached as `mydir` while `MyDir` stands (APFS folds case) or in NFD while APFS stores
/// NFC would otherwise compare every record against a prefix that never appears and stay silent
/// forever. `None` when the host is not macOS, `path` does not open as a directory, or the kernel
/// refuses the query.
pub fn pal_watch_darwin_canonical(path: &str) -> Option<Str> {
    if !cfg!(target_os = "macos") || !rt::sys::allows_native_watch() {
        return None;
    }
    let fd: i32 = match rt::raw::os::libc::open(path, rt::os::O_RDONLY | rt::os::o_directory(), 0) {
        Ok(v) => v,
        Err(Errno { .. }) => return None,
    };
    let end_1__ = { rt::sys::darwin_fd_path(fd).ok() };
    rt::sys::darwin_close_fd(fd);
    end_1__
}

// std/sys/process.blood
/// Non-blocking `waitid(P_PID, pid, ..., WEXITED | WNOHANG | WNOWAIT)` probe: returns `None`
/// while `pid` is still running, or `Some(exit)` once `pid` has terminated, keeping the zombie
/// unreaped so its PID and PGID cannot be recycled while the caller kills its process group or
/// drains pipes before reaping it. Rejects `pid <= 0` with `IoKind.Invalid` (`EINVAL`); fails
/// with `ENOSYS` on Windows and WASM.
pub fn peek_child_exit(pid: i32) -> Result<Option<Exit>, IoError> {
    if pid <= 0 {
        return Err(rt::sys::io_of(libc::EINVAL, "waitid"));
    }
    match rt::sys::wait_no_reap(rt::sys::P_PID, pid, true)? {
        Some(matched) => {
            if matched.pid == pid {
                Ok(Some(matched.exit))
            } else {
                Ok(None)
            }
        }
        None => Ok(None),
    }
}

// std/sys/process.blood
/// Builds a raw-byte shell command for `script` under `flavor`, rejecting embedded NUL bytes with
/// `IoKind.Invalid`:
/// - POSIX: `["/bin/sh", "-c", "--", script]`, preserving non-UTF-8 bytes verbatim.
/// - Windows: decodes `script` as UTF-8 (failing `IoKind.Invalid` on ill-formed UTF-8) and mirrors
///   [[std.sys.shell_command_for]], carrying the verbatim `/d /s /c "<script>"` tail in
///   `raw_win_args`.
pub fn raw_shell_command_for(flavor: PathFlavor, script: &[u8]) -> Result<RawCommand, IoError> {
    for &b in script.iter() {
        if b == 0 {
            return Err(rt::sys::io(IoKind::Invalid, ""));
        }
    }
    match flavor {
        PathFlavor::Posix => {
            let mut argv: Vec<Bytes> = Vec::with_capacity(4);
            argv.push(rt::raw_bytes_of_str("/bin/sh"));
            argv.push(rt::raw_bytes_of_str("-c"));
            argv.push(rt::raw_bytes_of_str("--"));
            argv.push(rt::raw_bytes_of_slice(script));
            Ok(rt::RawCommand::new(argv))
        }
        PathFlavor::Windows => {
            let text: Str = match bytes_to_str(script) {
                Ok(v) => v,
                Err(Malformed { .. }) => return Err(rt::sys::io(IoKind::Invalid, "")),
            };
            let wcmd: Command = rt::sys::shell_command_for(PathFlavor::Windows, &text);
            let mut argv: Vec<Bytes> = Vec::with_capacity(wcmd.args.len() + 1);
            argv.push(rt::raw_bytes_of_str(&wcmd.program));
            for k in 0..wcmd.args.len() as u64 {
                argv.push(rt::raw_bytes_of_str(&wcmd.args[k as usize]));
            }
            Ok(RawCommand {
                argv,
                cwd: Str::new(),
                raw_win_args: wcmd.raw_win_args,
                env: None,
            })
        }
    }
}

// std/sys/process/capture/drain.blood
/// Reads once from `raw` into `buf`, retrying `EINTR` on POSIX and dispatching to `win_read`
/// on Windows (so pipe and stdin reads work over `win_fd_table` slots); `0` is end of file.
pub fn read_raw(raw: i32, buf: &mut [u8]) -> Result<u64, Errno> {
    if buf.is_empty() {
        return Ok(0);
    }
    Ok(loop {
        let got: Attempt<u64> = match 'try_2: {
            Ok(Attempt::Done(
                (match rt::raw::os::libc::read(raw, buf) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                }) as u64,
            ))
        } {
            Ok(v) => v,
            Err(Errno { code }) => rt::os::interrupted(code),
        };
        if let Some(value) = rt::os::settle(got)? {
            break value;
        } else {
            continue;
        }
    })
}

// std/sys/process.blood
/// Runs `cmds` on this machine with at most `width` children alive at once (at least one), and
/// answers each `Output` in input order. A status is data, as in `Process.run_status`: a child a
/// signal killed is `Exit.Signal`, never a clean exit, and a child that outlives its budget is
/// killed and reads `Exit.Signal` too. A grandchild that outlives its child cannot hold the batch
/// open: the pipes it still holds are read out and closed as soon as the child itself is gone. A
/// command that fails to start causes `run_batch` to fail with the first spawn error once the
/// batch finishes, discarding all outputs; use `run_bytes_batch` or `run_batch_each` to inspect
/// per-slot `spawn` errors alongside sibling results.
/// Kept as a free function so custom `std.sys.Process` layers do not have to implement a `run_batch` op.
pub fn run_batch(cmds: &Vec<Command>, width: u64) -> Result<Vec<Output>, IoError> {
    let mut progress: BatchProgress = rt::sys::batch_progress();
    match rt::batch_run(
        cmds,
        width,
        false,
        &mut progress,
        |_p: &BatchProgress, _o: &Output| true,
    ) {
        Ok(bytes) => match rt::first_spawn_error(&bytes) {
            Some(value) => Err(value),
            None => Ok(rt::outputs_of(&bytes)),
        },
        Err(err) => Err(err),
    }
}

// std/sys/process/spawn.blood
/// Runs `cmd` and captures its stdout as raw bytes, keeping at most `limit` bytes (`0` means
/// `std.sys.MAX_CAPTURE_BYTES`). A program that writes past the limit is killed and answered with
/// `truncated = true` instead of buffering the rest. `stderr` is captured the same way and
/// returned in `BytesOutput.stderr` on POSIX and Windows.
pub fn run_bytes(cmd: &Command, limit: u64) -> Result<BytesOutput, IoError> {
    if !rt::sys::allows_native_spawn() {
        return Err(rt::sys::io(IoKind::Denied, &cmd.program));
    }
    if cmd.program.is_empty() {
        return Err(rt::sys::io(IoKind::NotFound, ""));
    }
    { rt::run_child_bytes(cmd, limit) }
}

// std/sys/process.blood
/// Runs `cmds` on this machine with at most `width` children alive at once (at least one) and
/// answers each child's own stdout and stderr bytes in input order: `run_batch`'s window over
/// commands whose words are OS bytes, without the UTF-8 decode its `Output` applies, for a caller
/// that hands a child a name the OS stores as bytes and forwards the bytes it writes back. A
/// command that cannot start is that slot's own answer ([[std.sys.BytesOutput.spawn]]) while its
/// wave's other children finish; a window fault still fails the batch. On Windows, an empty
/// program fails its own slot with `IoKind.NotFound`, and a nonempty program with ill-formed
/// UTF-8 in `argv` fails its own slot with `IoKind.Invalid` and a lossy UTF-8 `path` before
/// lowering through `command_of_raw`, matching the sibling raw runners.
pub fn run_bytes_batch(cmds: &Vec<RawCommand>, width: u64) -> Result<Vec<BytesOutput>, IoError> {
    if !rt::sys::allows_native_spawn() {
        return Err(rt::sys::io(IoKind::Denied, ""));
    }
    {
        let mut window: Vec<Command> = Vec::with_capacity(cmds.len());
        for c in cmds.iter() {
            window.push(rt::command_of_raw(c));
        }
        rt::sys::run_capture_batch(&window, width)
    }
}

// std/sys/process/capture/read_pipe.blood
/// Runs raw-byte command `cmd` synchronously with no captured pipes and returns its [[std.sys.Exit]].
/// Forbids `opts.stdin is StdinMode.Pipe`, `Stream.Capture` on `stdout`/`stderr`, and
/// `opts.detached` (failing `IoKind.Invalid`). Fails `IoKind.Denied` when the active `Process` layer disallows native
/// spawning.
pub fn run_raw_inherit(cmd: &RawCommand, opts: &SpawnOptions) -> Result<Exit, IoError> {
    let label: Str = rt::raw_program_label(cmd);
    if !rt::sys::allows_native_spawn() {
        return Err(rt::sys::io(IoKind::Denied, &label));
    }
    if matches!(opts.stdin, StdinMode::Pipe)
        || rt::is_capture(&opts.stdout)
        || rt::is_capture(&opts.stderr)
        || opts.detached
    {
        return Err(rt::sys::io(IoKind::Invalid, &label));
    }
    if rt::raw_cmd_empty(cmd) {
        return Err(rt::sys::io(IoKind::NotFound, ""));
    }
    let mut c: Command = rt::command_of_raw(cmd);
    c.stdout = opts.stdout.clone();
    c.stderr = opts.stderr.clone();
    {
        let stdin_mode: SpawnStdin = rt::spawn_stdin_mode_nonpipe(opts.stdin, &label)?;
        let mut child: Child = rt::empty_child(0, rt::rt::monotonic_ns());
        let group: SpawnGroup = SpawnGroup::Raw {
            own_group: opts.own_group,
            reset_sigpipe: opts.reset_sigpipe,
            detached: false,
        };
        if let Err(e) = 'try_1: {
            match rt::validate_command(&c) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            match rt::spawn_child(&mut child, &c, stdin_mode, group) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            }
            Ok(())
        } {
            if let ChildPhase::Spawned(pid) = child.phase {
                rt::kill_tree(pid, child.grouped);
            }
            child.budget.limit_ns = 0;
            let _ = rt::abandon(&mut child);
            return Err(rt::sys::slot_spawn_error(&e));
        }
        Ok(rt::abandon(&mut child))
    }
}

// std/sys/fs.blood
/// Sets the permission bits of the open file `fd` to `mode & 0o7777` without applying the
/// process `umask`, gated on the active [[std.sys.Fs]] layer.
///
/// Only a descriptor the active layer vouches for with [[std.sys.Fs.native_fd]] reaches the OS
/// (`fchmod(2)` on POSIX with `EINTR` retry; `FILE_ATTRIBUTE_READONLY` from the `0o222` write
/// bits on Windows regular files, no-op on Windows directories). Bits above `0o7777` (such as
/// `S_IFMT` file-type bits) are masked off portably. Virtual descriptors (`MemFs`, `SimFs`, and
/// other non-native layers) never touch a host descriptor and fail with the `ENOTSUP` kind; a
/// negative host descriptor fails with the `EBADF` kind.
pub fn set_file_mode(fd: Fd, mode: u32) -> Result<(), IoError> {
    let native: NativeFileFd = match rt::sys::fs::native_fd(fd) {
        Some(value) => value,
        None => return Err(rt::sys::io_of(libc::ENOTSUP, "")),
    };
    let raw: i32 = native.inner.raw_fd();
    if raw < 0 {
        return Err(rt::sys::io_of(libc::EBADF, ""));
    }
    match rt::os::fchmod(raw, mode & rt::FILE_MODE_MASK) {
        Ok(()) => {}
        Err(Errno { code }) => return Err(rt::sys::io_of(code, "")),
    };
    Ok(())
}

// std/sys/process/capture.blood
/// Spawns `cmd` in its own process group with a writable `stdin` pipe (`fd 0`) and returns a
/// structurally linear `PipeChild`. Callers stream input via `PipeChild.write_all` and consume
/// the handle via `PipeChild.close(move c)` or `PipeChild.abort(move c)`. On POSIX, the handle
/// holds a scoped [[std.sys.SigpipeGuard]] acquired after spawn so broken writes fail with
/// `IoKind.BrokenPipe` instead of ending the caller with `SIGPIPE`, without leaking `SIG_IGN`
/// into the spawned child.
pub fn spawn_stdin(cmd: &Command) -> Result<PipeChild, IoError> {
    if !rt::sys::allows_native_spawn() {
        return Err(rt::sys::io(IoKind::Denied, &cmd.program));
    }
    if cmd.program.is_empty() {
        return Err(rt::sys::io(IoKind::NotFound, ""));
    }
    {
        rt::validate_command(cmd)?;
        let mut stdin: PipeEnds = PipeEnds {
            read: PipeEnd::Closed,
            write: PipeEnd::Closed,
        };
        let mut child: Child = Child {
            actions: SpawnActions { words: [0u64; 12] },
            out: PipeEnds {
                read: PipeEnd::Closed,
                write: PipeEnd::Closed,
            },
            err: PipeEnds {
                read: PipeEnd::Closed,
                write: PipeEnd::Closed,
            },
            phase: ChildPhase::Built,
            budget: RunBudget {
                started: rt::rt::monotonic_ns(),
                limit_ns: cmd.timeout_ns,
            },
            actions_live: false,
            spent: false,
            grouped: false,
        };
        let mut nonblock_in: bool = false;
        let mut poller: Vec<Poller> = Vec::new();
        let mut events: Vec<PollEvent> = Vec::new();
        let mut scratch: Vec<u8> = Vec::new();
        match 'try_1: {
            match rt::pipe_into(&mut stdin, &cmd.program) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            match rt::spawn_child(
                &mut child,
                cmd,
                SpawnStdin::Pipe(rt::raw_of(stdin.read)),
                SpawnGroup::OwnGroup,
            ) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            rt::close_read(&mut stdin);
            let out_fd: i32 = rt::raw_of(child.out.read);
            let err_fd: i32 = rt::raw_of(child.err.read);
            if out_fd >= 0 || err_fd >= 0 || cmd.timeout_ns > 0 {
                let in_fd: i32 = rt::raw_of(stdin.write);
                match 'try_2: {
                    match rt::os::fcntl_nonblocking(in_fd, true) {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    };
                    if out_fd >= 0 {
                        match rt::os::fcntl_nonblocking(out_fd, true) {
                            Ok(v) => v,
                            Err(e) => break 'try_2 Err(e),
                        };
                    }
                    if err_fd >= 0 {
                        match rt::os::fcntl_nonblocking(err_fd, true) {
                            Ok(v) => v,
                            Err(e) => break 'try_2 Err(e),
                        };
                    }
                    Ok(())
                } {
                    Ok(()) => {}
                    Err(Errno { code }) => break 'try_1 Err(rt::sys::io_of(code, &cmd.program)),
                };
                {
                    let _layer_4 = rt::sys::poll::Live::provide();

                    let mut p: Poller = match rt::sys::poll::open() {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    };
                    let reg_err: Option<IoError> = match 'try_3: {
                        match rt::sys::poll::register(
                            &mut p,
                            in_fd,
                            Token { raw: 0 },
                            rt::Interest::of(InterestFlag::Writable),
                        ) {
                            Ok(v) => v,
                            Err(e) => break 'try_3 Err(e),
                        };
                        if out_fd >= 0 {
                            match rt::sys::poll::register(
                                &mut p,
                                out_fd,
                                Token { raw: 1 },
                                rt::Interest::of(InterestFlag::Readable),
                            ) {
                                Ok(v) => v,
                                Err(e) => break 'try_3 Err(e),
                            };
                        }
                        if err_fd >= 0 {
                            match rt::sys::poll::register(
                                &mut p,
                                err_fd,
                                Token { raw: 2 },
                                rt::Interest::of(InterestFlag::Readable),
                            ) {
                                Ok(v) => v,
                                Err(e) => break 'try_3 Err(e),
                            };
                        }
                        Ok(None)
                    } {
                        Ok(v) => v,
                        Err(IoError { kind, path }) => Some(rt::sys::io(kind, &path)),
                    };
                    if let Some(value) = &reg_err {
                        let _ = rt::sys::poll::close(&mut p);
                        break 'try_1 Err(value.clone());
                    }
                    poller.push(p);
                }
                let zero_ev: PollEvent = PollEvent {
                    token: Token { raw: 0 },
                    readable: false,
                    writable: false,
                    hangup: false,
                    error: false,
                };
                events = vec![zero_ev; rt::sys::POLL_BATCH as usize];
                events.clear();
                if out_fd >= 0 || err_fd >= 0 {
                    scratch = vec![0; rt::sys::READ_CHUNK as usize];
                }
                nonblock_in = true;
            }
            Ok(())
        } {
            Ok(()) => {}
            Err(IoError { kind, path }) => {
                rt::pipe_close_poller_quiet(&mut poller);
                rt::close_read(&mut stdin);
                rt::close_write(&mut stdin);
                if let ChildPhase::Spawned(pid) = child.phase {
                    rt::kill_tree(pid, child.grouped);
                }
                child.budget.limit_ns = 0;
                let _ = rt::abandon(&mut child);
                return Err(rt::sys::io(kind, &path));
            }
        };
        let sigpipe: Option<SigpipeGuard> =
            rt::io_acquire_sigpipe(&mut poller, &mut stdin, &mut child, &cmd.program)?;
        Ok(PipeChild {
            guard: rt::PipeChildGuard::open(),
            child,
            stdin,
            nonblock_in,
            poller,
            events,
            scratch,
            program: cmd.program.clone(),
            out_bytes: Vec::new(),
            err_bytes: Vec::new(),
            win: rt::win_pipe_child_empty(),
            sigpipe,
        })
    }
}

// std/sys/process/capture.blood
/// Spawns raw-byte command `cmd` with a writable `stdin` pipe according to `opts`.
/// Requires `opts.stdin is StdinMode.Pipe` and forbids `Stream.Capture` on `stdout` and `stderr`
/// as well as `opts.detached` (failing `IoKind.Invalid`). On POSIX, holds a scoped
/// [[std.sys.SigpipeGuard]] acquired after spawn so broken writes fail with `IoKind.BrokenPipe`
/// instead of ending the caller with `SIGPIPE`. Fails `IoKind.Denied` when the active `Process`
/// layer disallows native spawning.
pub fn spawn_stdin_raw(cmd: &RawCommand, opts: &SpawnOptions) -> Result<PipeChild, IoError> {
    let label: Str = rt::raw_program_label(cmd);
    if !rt::sys::allows_native_spawn() {
        return Err(rt::sys::io(IoKind::Denied, &label));
    }
    if !matches!(opts.stdin, StdinMode::Pipe)
        || rt::is_capture(&opts.stdout)
        || rt::is_capture(&opts.stderr)
        || opts.detached
    {
        return Err(rt::sys::io(IoKind::Invalid, &label));
    }
    if rt::raw_cmd_empty(cmd) {
        return Err(rt::sys::io(IoKind::NotFound, ""));
    }
    let mut c: Command = rt::command_of_raw(cmd);
    c.stdout = opts.stdout.clone();
    c.stderr = opts.stderr.clone();
    {
        let mut stdin: PipeEnds = PipeEnds {
            read: PipeEnd::Closed,
            write: PipeEnd::Closed,
        };
        let mut child: Child = rt::empty_child(0, rt::rt::monotonic_ns());
        let group: SpawnGroup = SpawnGroup::Raw {
            own_group: opts.own_group,
            reset_sigpipe: opts.reset_sigpipe,
            detached: false,
        };
        if let Err(e) = 'try_1: {
            match rt::validate_command(&c) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            match rt::pipe_into(&mut stdin, &c.program) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            match rt::spawn_child(
                &mut child,
                &c,
                SpawnStdin::Pipe(rt::raw_of(stdin.read)),
                group,
            ) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            rt::close_read(&mut stdin);
            Ok(())
        } {
            rt::close_read(&mut stdin);
            rt::close_write(&mut stdin);
            if let ChildPhase::Spawned(pid) = child.phase {
                rt::kill_tree(pid, child.grouped);
            }
            child.budget.limit_ns = 0;
            let _ = rt::abandon(&mut child);
            return Err(rt::sys::slot_spawn_error(&e));
        }
        let mut poller: Vec<Poller> = Vec::new();
        let sigpipe: Option<SigpipeGuard> =
            rt::io_acquire_sigpipe(&mut poller, &mut stdin, &mut child, &label)?;
        Ok(PipeChild {
            guard: rt::PipeChildGuard::open(),
            child,
            stdin,
            nonblock_in: false,
            poller,
            events: Vec::new(),
            scratch: Vec::new(),
            program: label,
            out_bytes: Vec::new(),
            err_bytes: Vec::new(),
            win: rt::win_pipe_child_empty(),
            sigpipe,
        })
    }
}

// std/sys/process/capture/read_pipe.blood
/// Spawns raw-byte command `cmd` owning the child's `stdout` pipe.
/// Requires `opts.stdout is Stream.Inherit` (the placeholder for the owned pipe), forbids
/// `opts.stdin is StdinMode.Pipe`, and forbids `opts.stderr is Stream.Capture` and
/// `opts.detached` (failing `IoKind.Invalid`). Fails `IoKind.Denied` when the active `Process` layer disallows native
/// spawning.
pub fn spawn_stdout_raw(cmd: &RawCommand, opts: &SpawnOptions) -> Result<ReadPipeChild, IoError> {
    let label: Str = rt::raw_program_label(cmd);
    if !rt::sys::allows_native_spawn() {
        return Err(rt::sys::io(IoKind::Denied, &label));
    }
    if !matches!(opts.stdout, Stream::Inherit)
        || matches!(opts.stdin, StdinMode::Pipe)
        || rt::is_capture(&opts.stderr)
        || opts.detached
    {
        return Err(rt::sys::io(IoKind::Invalid, &label));
    }
    if rt::raw_cmd_empty(cmd) {
        return Err(rt::sys::io(IoKind::NotFound, ""));
    }
    let mut c: Command = rt::command_of_raw(cmd);
    c.stdout = Stream::Capture;
    c.stderr = opts.stderr.clone();
    {
        let stdin_mode: SpawnStdin = rt::spawn_stdin_mode_nonpipe(opts.stdin, &label)?;
        let mut child: Child = rt::empty_child(0, rt::rt::monotonic_ns());
        let group: SpawnGroup = SpawnGroup::Raw {
            own_group: opts.own_group,
            reset_sigpipe: opts.reset_sigpipe,
            detached: false,
        };
        if let Err(e) = 'try_1: {
            match rt::validate_command(&c) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            match rt::spawn_child(&mut child, &c, stdin_mode, group) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            }
            Ok(())
        } {
            if let ChildPhase::Spawned(pid) = child.phase {
                rt::kill_tree(pid, child.grouped);
            }
            child.budget.limit_ns = 0;
            let _ = rt::abandon(&mut child);
            return Err(rt::sys::slot_spawn_error(&e));
        }
        let out_read: PipeEnd = child.out.read;
        child.out.read = PipeEnd::Closed;
        Ok(ReadPipeChild {
            child,
            stdout: out_read,
            program: label,
            eof: false,
            win: rt::win_read_pipe_child_empty(),
        })
    }
}

// std/sys/fs/stat.blood
/// The `st_blocks` (512-byte blocks) of `st`: byte 104 on Darwin/Windows, byte 64 on Linux and WASM.
pub fn stat_blocks(st: CStat) -> i64 {
    st.words[rt::sys::stat_layout().blocks_at as usize]
}

// std/sys/fs/stat.blood
/// The `st_ctim` of `st`: byte 64 on Darwin/Windows, byte 104 on both Linux CPUs, and
/// `wasi-libc`'s bytes 104/112 (`i64` sec, low `i32` nsec) on WASM.
pub fn stat_ctime(st: CStat) -> Timespec {
    rt::stat_timespec_at(st, rt::sys::stat_layout().ctime_at)
}

// std/sys/fs/stat.blood
/// POSIX st_dev or the full 64-bit Windows volume serial.
pub fn stat_dev(st: CStat) -> u64 {
    rt::stat_number(st).dev
}

// std/sys/fs/stat.blood
/// The `st_flags` of `st`: `u32` at byte 116 on Darwin, `0` on Linux and WASM.
pub fn stat_flags(st: CStat) -> u32 {
    if cfg!(target_os = "linux") {
        return 0;
    }
    let n: StatLayout = rt::sys::stat_layout();
    ((st.words[n.flags_at as usize] as u64 >> n.flags_shift) & 0xffffffff) as u32
}

// std/sys/fs/stat.blood
/// The `st_gid` of `st`: byte 20 on Darwin/Windows (the high word beside `st_uid`), byte 32
/// (x86_64, WASM) or 28 (aarch64).
pub fn stat_gid(st: CStat) -> u32 {
    let n = rt::sys::stat_layout();
    ((st.words[n.gid_at as usize] as u64 >> n.gid_shift) & 0xffffffff) as u32
}

// std/sys/fs/stat.blood
/// POSIX st_ino, or zero if a Windows file number cannot fit. For comparisons use
/// [[std.sys.Stat.file_id]] on [[std.sys.stat_meta]].
pub fn stat_ino(st: CStat) -> u64 {
    let id = rt::stat_number(st);
    if id.high == 0 { id.low } else { 0 }
}

// std/sys/fs/stat.blood
/// Chosen per target, in the shape of std.os's per-target rules (the `O_*` flags, errno): a
/// function, because the checker admits a call in a body where a const's initializer takes
/// literals only. The target test folds, so this is the same one layout every call reads.
pub fn stat_layout() -> StatLayout {
    if cfg!(target_os = "linux") {
        return rt::sys::linux_stat_layout(rt::os::host_cpu());
    }
    // Windows packs `CStat` at Darwin's offsets (`win_pack_cstat`), except words 15..17 hold its
    // 32-bit link count, volume serial and high file-ID half. Only macOS fills
    // `st_birthtimespec` (byte 80, word 10). A `.None` here keeps [[std.sys.stat_birth]] from
    // reading zeroed words as a real `(0, 0)`.
    // Windows packs `CStat` at Darwin's offsets (`win_pack_cstat`), except words 15..17 hold its
    // 32-bit link count, volume serial and high file-ID half. Only macOS fills
    // `st_birthtimespec` (byte 80, word 10). A `.None` here keeps [[std.sys.stat_birth]] from
    // reading zeroed words as a real `(0, 0)`.
    let birth_at: Option<u64> = if cfg!(target_os = "macos") {
        Some(10)
    } else {
        None
    };
    let (nlink_at, nlink_shift, nlink_mask) = { (0u64, 48u64, 65535u64) };
    StatLayout {
        dev_mask: 0xffffffff,
        rdev_at: 3,
        rdev_mask: 0xffffffff,
        mode_at: 0,
        mode_shift: 32,
        nlink_at,
        nlink_shift,
        nlink_mask,
        size_at: 12,
        blocks_at: 13,
        atime_at: 4,
        mtime_at: 6,
        ctime_at: 8,
        ino_at: 1,
        uid_at: 2,
        uid_shift: 0,
        gid_at: 2,
        gid_shift: 32,
        flags_at: 14,
        flags_shift: 32,
        birth_at,
    }
}

// std/sys/fs/stat.blood
/// The metadata `st` states, as `stat` and `stat_fd` answer it: one mapping of a `struct stat`
/// onto `std.sys.Stat`, so a path and the descriptor open on it say the same thing.
pub fn stat_meta(st: CStat) -> Stat {
    let n: StatLayout = rt::sys::stat_layout();
    let size: i64 = st.words[n.size_at as usize];
    let mode: u16 = rt::mode_of(st, n);
    let id = rt::stat_number(st);
    let mtime: Timespec = rt::stat_timespec_at(st, n.mtime_at);
    let ctime: Timespec = rt::stat_timespec_at(st, n.ctime_at);
    Stat {
        kind: rt::mode_kind(mode),
        len: if size > 0 { size as u64 } else { 0 },
        modified: Timestamp {
            ns: rt::timespec_to_ns_sat(mtime.sec, mtime.nsec),
        },
        inode: id.low,
        inode_hi: id.high,
        mode,
        dev: id.dev,
        changed: Timestamp {
            ns: rt::timespec_to_ns_sat(ctime.sec, ctime.nsec),
        },
        nlink: rt::sys::stat_nlink(st),
    }
}

// std/sys/fs/stat.blood
/// The `st_mode` of `st`: a `u16` at byte 4 on Darwin/Windows, a `u32` at byte 24 on x86_64 Linux
/// and WASM, and byte 16 on aarch64 Linux.
pub fn stat_mode(st: CStat) -> u16 {
    rt::mode_of(st, rt::sys::stat_layout())
}

// std/sys/fs/stat.blood
/// The `st_mtim` of `st`: byte 48 on Darwin/Windows, byte 88 on Linux and WASM.
pub fn stat_mtime(st: CStat) -> Timespec {
    rt::stat_timespec_at(st, rt::sys::stat_layout().mtime_at)
}

// std/sys/fs/stat.blood
/// The `st_nlink` of `st`: `u16` at byte 6 on Darwin, `u64` at 16 (x86_64 Linux, WASM),
/// `u32` at 20 (aarch64 Linux), or `u32` at 120 in the packed Windows record.
pub fn stat_nlink(st: CStat) -> u64 {
    let n: StatLayout = rt::sys::stat_layout();
    (st.words[n.nlink_at as usize] as u64 >> n.nlink_shift) & n.nlink_mask
}

// std/sys/fs/stat.blood
/// The `st_size` of `st`: byte 96 on Darwin/Windows, byte 48 on Linux and WASM.
pub fn stat_size(st: CStat) -> i64 {
    st.words[rt::sys::stat_layout().size_at as usize]
}

// std/sys/fs/stat.blood
/// The `st_uid` of `st`: byte 16 on Darwin/Windows, byte 28 (x86_64, WASM) or 24 (aarch64).
pub fn stat_uid(st: CStat) -> u32 {
    let n = rt::sys::stat_layout();
    ((st.words[n.uid_at as usize] as u64 >> n.uid_shift) & 0xffffffff) as u32
}

// std/sys/host.blood
/// Byte length of standard input when descriptor `0` refers to a regular file, or `0` for pipes,
/// sockets, terminals, or when `std.sys.stdin_stat` returns `None`.
pub fn stdin_size() -> u64 {
    match rt::sys::stdin_stat() {
        Some(st) => {
            if matches!(st.kind, FileKind::File) {
                st.len
            } else {
                0
            }
        }
        None => 0,
    }
}

// std/sys/host.blood
/// Metadata for standard input (descriptor `0`) via `std.sys.Fs.stat_fd`, without taking
/// ownership of or closing descriptor `0`. Returns `None` when `stat_fd` fails (for example on a
/// closed stdin or a fake `Fs` layer without descriptor `0`).
pub fn stdin_stat() -> Option<Stat> {
    let fd0: Fd = rt::os::from_raw(0);
    let got: Option<Stat> = rt::sys::fs::stat_fd(fd0).ok();
    let _ = rt::os::into_raw(fd0);
    got
}

// std/sys/host/dirs.blood
/// Host temporary directory (`TMPDIR` -> `"/tmp"` on POSIX; `TEMP` -> `TMP` -> `TMPDIR` ->
/// `%SystemRoot%\Temp` on Windows).
pub fn temp_dir() -> Str {
    rt::sys::temp_dir_for(rt::path::host_flavor())
}

// std/sys/pal/win/paths.blood
/// The UTF-16 code units of `s` as Win32 `*W` APIs take them: every scalar encoded (a
/// supplementary scalar as its surrogate pair) and one trailing `0u16` NUL.
pub fn utf8_to_utf16_nul(s: &str) -> Vec<u16> {
    let mut out: Vec<u16> = Vec::with_capacity(s.len() + 1);
    let _ = rt::sys::win_push_utf8_into_vec(s, 0, false, &mut out);
    out
}

// std/sys/process/capture/drain.blood
/// `waitpid`'s encoding of how a child ended: its exit code, the signal that killed it, or
/// `Unknown` for a stop or an encoding this host does not use.
pub fn wait_exit(bits: i32) -> Exit {
    let low: i32 = bits & 127;
    if low == 0 {
        Exit::Code(((bits >> 8) & 255) as u8)
    } else if low != 127 {
        Exit::Signal(low as u8)
    } else {
        Exit::Unknown
    }
}

// std/sys/process.blood
/// Locates executable `prog` for the host target's [[std.path.host_flavor]].
pub fn which(prog: &str, mode: WhichMode) -> Option<Str> {
    rt::sys::which_for(rt::path::host_flavor(), prog, mode)
}

// std/sys/pal/win/host.blood
/// Step-uncounted body of [[std.sys.win32_error_to_errno]] for `std.rt` callers (sealed from user
/// packages).
pub fn win32_error_to_errno(err: u32) -> i32 {
    if err >= 10000 && err <= 11999 {
        return rt::sys::wsa_err_to_errno(err as i32);
    }
    // Local/server storage, kernel pool, working-set, pagefile, commit, and quota exhaustion.
    // ERROR_SHARING_BUFFER_EXCEEDED, ERROR_NO_MORE_SEARCH_HANDLES.
    match err {
        1 | 87 | 122 | 158 | 234 => libc::EINVAL,
        2 | 3 | 15 | 18 | 53 | 67 | 123 | 161 | 203 => libc::ENOENT,
        4 => libc::EMFILE,
        5 | 16 | 19 | 32 | 33 | 82 | 1314 => libc::EACCES,
        6 => libc::EBADF,
        // Local/server storage, kernel pool, working-set, pagefile, commit, and quota exhaustion.
        8 | 14 | 84 | 1130 | 1450 | 1451 | 1452 | 1453 | 1454 | 1455 | 1816 => libc::ENOMEM,
        17 => libc::EXDEV,
        21 | 997 => libc::EAGAIN,
        // ERROR_SHARING_BUFFER_EXCEEDED, ERROR_NO_MORE_SEARCH_HANDLES.
        36 | 113 => libc::ENFILE,
        39 | 112 | 1295 => libc::ENOSPC,
        50 => libc::ENOTSUP,
        80 | 183 => libc::EEXIST,
        109 | 232 | 233 => libc::EPIPE,
        111 | 206 => libc::ENAMETOOLONG,
        120 => libc::ENOSYS,
        145 => libc::ENOTEMPTY,
        170 => libc::EBUSY,
        267 => libc::ENOTDIR,
        995 => libc::EINTR,
        258 | 1460 => libc::ETIMEDOUT,
        1921 => libc::ELOOP,
        _ => libc::EIO,
    }
}

// std/sys/win_process/argv_env.blood
/// Quotes one command-line argument according to the exact MSVCRT `CommandLineToArgvW` rules:
/// - Empty arguments or arguments containing whitespace (`' '`, `'\t'`, `'\n'`, `'\x0b'`, `'\r'`)
///   or `'"'` are wrapped in double quotes.
/// - Every `k` consecutive backslashes immediately preceding `'"'` become `2*k + 1` backslashes
///   followed by `'"'`.
/// - Every `k` trailing backslashes before the closing `'"'` become `2*k` backslashes.
/// - All other backslashes are emitted verbatim.
pub fn win_quote_arg(arg: &str) -> Str {
    if !rt::winp_needs_quoting(arg) {
        return rt::owned(&arg);
    }
    let mut out: Vec<u8> = Vec::with_capacity(arg.len() + 4);
    out.push(34);
    let mut bs: u64 = 0;
    for i in 0u64..arg.len() as u64 {
        let b: u8 = arg.as_bytes()[i as usize];
        if b == b'\\' {
            bs += 1;
        } else if b == b'"' {
            let count: u64 = bs * 2 + 1;
            for _k in 0u64..count {
                out.push(92);
            }
            out.push(34);
            bs = 0;
        } else {
            for _k in 0u64..bs {
                out.push(92);
            }
            out.push(b);
            bs = 0;
        }
    }
    let tail: u64 = bs * 2;
    for _k in 0u64..tail {
        out.push(92);
    }
    out.push(34);
    rt::sys::decode_utf8_lossy(&out)
}

// std/sys/win_process/argv_env.blood
/// Deduplicates `entries` by ASCII case-insensitive key name (later entry wins) and returns them
/// sorted ASCII case-insensitively, matching Windows `CREATE_UNICODE_ENVIRONMENT` rules.
pub fn win_sort_env(entries: &Vec<Str>) -> Vec<Str> {
    let order: Vec<u64> = rt::winp_env_order(entries);
    let mut out: Vec<Str> = Vec::with_capacity(order.len());
    for i in 0u64..order.len() as u64 {
        out.push(entries[order[i as usize] as usize].clone());
    }
    out
}

// std/sys/pal/win/host.blood
/// Writes all of `bytes` directly to raw Win32 handle `h`.
/// Interactive consoles emit valid UTF-8 segments via surrogate-safe UTF-16 `WriteConsoleW` so
/// legacy console code pages never garble non-ASCII text, buffer `1..=3` trailing bytes of an
/// incomplete UTF-8 scalar (or 1..=2 orphaned raw bytes after a partial flush failure) until the
/// next `win_write_handle` console write on the same handle, and write redirected pipes/files (and
/// invalid or orphaned raw bytes) through chunked `WriteFile`. A pending direct-handle console tail
/// is preserved across writes to an unrelated redirected handle, and is discarded on a nonempty
/// console write to a different handle, a nonempty redirected write reusing the same handle value,
/// or process exit;
/// `stdout`, `stderr`, and direct `win_write_handle` calls each keep their own tail.
pub fn win_write_handle(h: u64, bytes: &[u8]) -> Result<(), Errno> {
    let mut at: u64 = 0;
    rt::win_write_handle_slot(WinConsoleWriteSlot::Handle, h, bytes, &mut at)
}

// std/sys/fs.blood
/// Atomically writes UTF-8 `text` to `path` through `std.sys.Fs.write`.
pub fn write_text(path: &str, text: &str) -> Result<(), IoError> {
    let mut bytes: Bytes = Bytes::with_capacity(text.len());
    rt::push_bytes(&mut bytes, text.as_bytes());
    rt::sys::fs::write(path, &bytes)
}

// std/sys/fs/stat.blood
pub fn zero_stat() -> CStat {
    CStat { words: [0i64; 18] }
}

// std/sys.blood
/// The program's time: a monotonic clock, wall-clock UTC, the local time zone, and pausing.
/// Fake it with `std.sys.Clock.Fixed` (all zero, sleeps return at once), `std.sys.Clock.Test`, or a
/// layer of your own.
///
/// `wasm32-unknown-unknown` has no clock, so a module that reads `std.sys.Clock.Live` there fails to
/// link. Import the host's time as a `shareable extern service` and provide a layer over it:
/// `layer HostClock: std.sys.Clock needs { Host } { fn now() -> u64 { Host.now_ns() } .. }`.
pub trait Clock: Send + Sync {
    /// Nanoseconds from an arbitrary fixed point, for measuring elapsed time.
    fn now(&self) -> u64 {
        rt::service::undefined("std.sys.Clock.now")
    }
    /// Wall-clock UTC time as a `std.time.Timestamp`.
    fn wall(&self) -> Timestamp {
        rt::service::undefined("std.sys.Clock.wall")
    }
    /// Seconds east of UTC at `t` in the local time zone, daylight saving included (`3600` for
    /// UTC+1, `-25200` for PDT). Fails `IoError` when the zone can't answer, rather than reading
    /// as UTC.
    fn zone_offset(&self, t: Timestamp) -> Result<i64, IoError> {
        rt::service::undefined("std.sys.Clock.zone_offset")
    }
    /// Blocks for at least about `d` (microsecond resolution natively); a `d` of zero or less
    /// returns at once.
    fn sleep(&self, d: Duration) {
        rt::service::undefined("std.sys.Clock.sleep")
    }
}
pub static CLOCK: rt::service::Service<dyn Clock> = rt::service::Service::new();

// std/sys.blood
/// Next bounded usleep request after a wake, using elapsed time rather than assuming the
/// previous request completed. Cap before rounding so even a u64.MAX budget fits.
pub fn sleep_step_us(ns: u64, elapsed: u64) -> i32 {
    if elapsed >= ns {
        return 0;
    }
    let step = (ns - elapsed).min(500_000_000);
    ((step + 999) / 1000) as i32
}

// std/test/memfs.blood
/// Mount and unmount in matching pairs, in an isolated `MemFs` scope.
/// Use each descriptor only with its own volume mounted. Like a kernel
/// file descriptor, its number can mean something else on another mount.
pub trait VolumeSwap: Send + Sync {
    fn swap(&self, v: &mut MemoryVolume) {
        rt::service::undefined("std.sys.VolumeSwap.swap")
    }
}
pub static VOLUME_SWAP: rt::service::Service<dyn VolumeSwap> = rt::service::Service::new();

// std/rand.blood
/// Where random bytes come from. `std.sys.Random.Live` asks the operating system
/// (`getentropy`); a test provides a layer of fixed bytes (`std.sys.Random.Fixed`, or its own)
/// so its ids and draws are the same on every run. Everything else (a word, a number in a range,
/// a UUID) is a function of these bytes written once, so every layer gets an unbiased `below`.
pub trait Random: Send + Sync {
    /// `n` bytes, each of the 256 values equally likely and independent of every earlier call.
    /// The system layer fails with the operating system's error when it cannot answer.
    fn bytes(&self, n: u64) -> Result<Vec<u8>, Errno> {
        rt::service::undefined("std.sys.Random.bytes")
    }
}
pub static RANDOM: rt::service::Service<dyn Random> = rt::service::Service::new();

// std/sys/signals.blood
/// Process signals: `open` holds the signals a caller names and answers the one handle that
/// reads them, `try_recv` takes one that already arrived, `wait` suspends until one does, and
/// `close` spends the handle and restores what the process changed once the last watcher for each
/// signal closes (on Linux, an earlier closing thread defers unblocking its own mask until the
/// last watcher closes and pays it back the next time that thread enters `Signals.open`,
/// `Signals.close`, or [[std.sys.WatchedSpawn.hold]]).
///
/// Platform notes:
/// - Darwin registers `EVFILT_SIGNAL` before setting `SIG_IGN` via `sigaction(2)`, preserving
///   `sa_mask` and `sa_flags` on restore; `SIG_IGN` discards signals already pending before
///   `open`, and `kqueue()` has a brief non-atomic window before `fcntl(FD_CLOEXEC)` (matching
///   `std.sys.Poll`).
/// - Linux blocks the watched signals via `sigprocmask(SIG_BLOCK)` and reads them from a
///   non-blocking `signalfd`; open watchers before spawning worker threads so the threads
///   inherit the blocked mask. If an early-closing thread never re-enters `Signals` or spawns a
///   child after the last watcher closes, POSIX/Linux per-thread `sigprocmask` cannot clear its
///   mask asynchronously from another thread.
/// - A child process `std.sys` spawns while a watcher is open (or while the spawning thread still
///   holds a deferred Linux unblock) inherits neither the Darwin `SIG_IGN` nor the Linux block
///   ([[std.sys.WatchedSpawn]]).
pub trait Signals: Send + Sync {
    /// Watches `signals` and answers the handle that reads them. The named signals no longer run
    /// their default action (the process no longer dies on a watched `SIGINT`), and `close`
    /// restores dispositions and the closing thread's mask once the last watcher for each signal
    /// closes (deferring earlier closing Linux threads until they next enter `Signals` or spawn).
    fn open(&self, signals: &Vec<Signal>) -> Result<SignalWatcher, IoError> {
        rt::service::undefined("std.sys.Signals.open")
    }
    /// Non-owning tracked borrow of the watcher's pollable descriptor (tied to `w` via
    /// `from { w }`), or `None` when the watcher owns no kernel descriptor (a tape's watcher).
    fn poll_fd(&self, w: &SignalWatcher) -> Option<BorrowedFd> {
        rt::service::undefined("std.sys.Signals.poll_fd")
    }
    /// One signal that already arrived, or `None` when none is pending. Never blocks.
    fn try_recv(&self, w: &SignalWatcher) -> Result<Option<Signal>, IoError> {
        rt::service::undefined("std.sys.Signals.try_recv")
    }
    /// Suspends until one watched signal arrives or `timeout_ns` passes (`None` waits until one
    /// does), and answers it, or `None` when the timeout passed or a signal ended the wait early.
    fn wait(&self, w: &SignalWatcher, timeout_ns: Option<u64>) -> Result<Option<Signal>, IoError> {
        rt::service::undefined("std.sys.Signals.wait")
    }
    /// Spends the handle: closes the kernel descriptor and restores dispositions/masks on the
    /// process-wide `1 -> 0` watcher refcount transition (on Linux, earlier closes defer their
    /// per-thread unblock until the next `Signals.open`, `Signals.close`, or
    /// [[std.sys.WatchedSpawn.hold]] on that thread once the count reaches zero). A watcher from
    /// another layer fails `Invalid`.
    fn close(&self, w: SignalWatcher) -> Result<(), IoError> {
        rt::service::undefined("std.sys.Signals.close")
    }
}
pub static SIGNALS: rt::service::Service<dyn Signals> = rt::service::Service::new();

// std/sys/signals/posix.blood
/// Closes a Darwin watcher's queue and decrements its signal refcounts, restoring the full saved
/// `sigaction` only when the last watcher for a signal closes (`1 -> 0`) and our `SIG_IGN` is
/// still in place.
pub(crate) fn darwin_close(fd: Option<Fd>, mask: u8) {
    match fd {
        Some(f) => rt::os::close_quiet(f),
        None => {}
    }
    if !cfg!(target_os = "macos") {
        return;
    }
    let tbl: u64 = rt::sys::sig_table_get();
    rt::sys::sig_table_lock(tbl);
    {
        rt::sys::darwin_release_locked(tbl, mask);
    }
    rt::sys::sig_table_unlock(tbl);
}

// std/sys/signals/posix.blood
/// A Darwin watcher: a `kqueue` marked close-on-exec, one `EVFILT_SIGNAL` knote registered FIRST
/// per watched signal (so no signal is lost between disposition flip and knote registration), and
/// refcounted `SIG_IGN` via `sigaction(2)` (installed only on `0 -> 1`, restored with full
/// `{ sa_handler, sa_mask, sa_flags }` only on `1 -> 0`). Any failure rolls back the refcounts it
/// incremented and closes the queue.
pub(crate) fn darwin_open(signals: &Vec<Signal>) -> Result<SignalWatcher, IoError> {
    if !cfg!(target_os = "macos") {
        return Err(rt::sys::io_of(libc::ENOSYS, ""));
    }
    let kq: i32 = rt::sys::darwin_kqueue_retry()?;
    let cloexec: i32 = rt::sys::set_cloexec_retry(kq);
    if cloexec != 0 {
        rt::os::close_quiet(rt::os::from_raw(kq));
        return Err(rt::sys::io_of(cloexec, ""));
    }
    let mask: u8 = rt::sys::signal_mask_of(signals);
    let tbl: u64 = rt::sys::sig_table_get();
    rt::sys::sig_table_lock(tbl);
    let end_1__ = 'defer_1: {
        let mut bumped: u8 = 0;
        let ign: DarwinSigaction = DarwinSigaction {
            handler: rt::os::SIG_IGN,
            mask: 0,
            flags: 0,
        };
        for i in 0..rt::sys::WATCHED_BITS {
            let bit: u8 = (1u64 << i) as u8;
            if (mask & bit) != 0 {
                let num: i32 = rt::sys::signal_number_at(i);
                let reg: i32 = rt::sys::darwin_register_signal_retry(kq, num);
                if reg != 0 {
                    rt::sys::darwin_release_locked(tbl, bumped);
                    rt::os::close_quiet(rt::os::from_raw(kq));
                    break 'defer_1 Err(rt::sys::io_of(reg, ""));
                }
                let c: u32 = rt::sys::sig_count_get(tbl, i);
                if c == 0 {
                    let mut old: DarwinSigaction = DarwinSigaction {
                        handler: 0,
                        mask: 0,
                        flags: 0,
                    };
                    let err: i32 = rt::sys::darwin_sigaction_retry(num, Some(ign), &mut old);
                    if err != 0 {
                        rt::sys::darwin_release_locked(tbl, bumped);
                        rt::os::close_quiet(rt::os::from_raw(kq));
                        break 'defer_1 Err(rt::sys::io_of(err, ""));
                    }
                    rt::sys::sig_saved_darwin_set(tbl, i, old);
                }
                rt::sys::sig_count_set(tbl, i, c + 1);
                bumped = bumped | bit;
            }
        }
        Ok(SignalWatcher {
            fd: Some(rt::os::from_raw(kq)),
            mask,
            mock_id: 0,
            owner_tid: 0,
            win_cursor: 0,
        })
    };
    rt::sys::sig_table_unlock(tbl);
    end_1__
}

// std/sys/signals/posix.blood
/// One `EVFILT_SIGNAL` event off `kq` with a zero timeout, as the signal it names: `None` when
/// no watched signal is pending.
pub(crate) fn darwin_try_recv(kq: i32) -> Result<Option<Signal>, IoError> {
    if !cfg!(target_os = "macos") {
        return Err(rt::sys::io_of(libc::ENOSYS, ""));
    }
    let mut ev: Kevent64 = rt::Kevent64::zero();
    let rc: i32 = loop {
        let got: Option<i32> = match 'try_2: {
            let one: i32 = match rt::raw::os::kqueue_sys::kevent64_one(
                kq,
                rt::Kevent64::zero(),
                0,
                &mut ev,
                1,
                0,
                Some(Timespec { sec: 0, nsec: 0 }),
            ) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            Ok(Some(one))
        } {
            Ok(v) => v,
            Err(Errno { code }) => {
                if code == libc::EINTR {
                    None
                } else {
                    return Err(rt::sys::io_of(code, ""));
                }
            }
        };
        if let Some(value) = got {
            break value;
        }
    };
    if rc > 0 && ev.filter == rt::os::EVFILT_SIGNAL {
        Ok(rt::Signal::from_number(ev.ident as i32))
    } else {
        Ok(None)
    }
}

// std/sys/signals/posix.blood
/// Closes a Linux watcher's `signalfd`, drops its live-watcher and per-thread counts, and puts
/// back what this process changed. Because POSIX `sigprocmask` is strictly per-thread, the mask
/// is unblocked immediately only on the thread that opened the watcher
/// (`cur_tid != 0 && cur_tid == w_owner_tid`): a watcher closed on another thread records every
/// newly due bit in `w_owner_tid`'s `deferred_unblock` mask (unless the thread-exit destructor has
/// already marked `w_owner_tid`'s slot exited) so the opener's mask, child spawns, and future
/// reopens are not permanently stuck blocked. Likewise, any immediate `linux_unblock_quiet`
/// refusal records its bit in `deferred_unblock` rather than dropping ownership.
///
/// While another watcher still holds a signal, neither `SIG_IGN` (which discards pending
/// occurrences process-wide, including signals queued for other threads) nor bare `SIG_UNBLOCK`
/// (which would expose the closing thread to process-directed delivery) may run. Any previously
/// deferred bits on the calling thread whose process-wide count is now zero are flushed before
/// returning.
pub(crate) fn linux_close(fd: Option<Fd>, mask: u8, w_owner_tid: u64) {
    match fd {
        Some(f) => rt::os::close_quiet(f),
        None => {}
    }
    if !cfg!(target_os = "linux") {
        return;
    }
    let tbl: u64 = rt::sys::sig_table_get();
    let cur_tid: u64 = rt::sys::linux_tid_lookup(tbl);
    let same_thread: bool = cur_tid != 0 && cur_tid == w_owner_tid;
    rt::sys::sig_table_lock(tbl);
    {
        let mut skip_flush: u8 = 0;
        if mask != 0 {
            if let Some(at) = rt::sys::linux_tid_slot_find(tbl, w_owner_tid) {
                let due: u8 = rt::sys::linux_tid_release_at(tbl, at, mask, !same_thread);
                if same_thread && due != 0 {
                    for i in 0..rt::sys::WATCHED_BITS {
                        let bit: u8 = (1u64 << i) as u8;
                        if (due & bit) != 0
                            && !rt::sys::linux_unblock_quiet(rt::sys::signal_number_at(i))
                        {
                            skip_flush = skip_flush | bit;
                        }
                    }
                    if skip_flush != 0 {
                        rt::sys::linux_tid_add_deferred_at(tbl, at, skip_flush);
                    }
                }
                rt::sys::linux_tid_slot_maybe_reset(at);
            }
            rt::sys::linux_live_watchers_dec(tbl);
        }
        if cur_tid != 0 {
            let _ = rt::sys::linux_flush_deferred_locked(tbl, cur_tid, skip_flush);
        }
    }
    rt::sys::sig_table_unlock(tbl);
}

// std/sys/signals/posix.blood
/// A Linux watcher: blocks the watched signals in the calling thread's mask and opens a
/// non-blocking `signalfd`. Each watcher records its calling thread's `tid`, the table counts the
/// process's live watchers (both total and per signal), and each thread's own opens are counted
/// too, so a close unblocks a signal only on a thread that did not already block it once both its
/// own count and the process-wide count for that signal reach zero.
pub(crate) fn linux_open(signals: &Vec<Signal>) -> Result<SignalWatcher, IoError> {
    if !cfg!(target_os = "linux") {
        return Err(rt::sys::io_of(libc::ENOSYS, ""));
    }
    let mask: u8 = rt::sys::signal_mask_of(signals);
    let mut set: SigSet = SigSet { words: [0u64; 16] };
    set.words[0] = rt::sys::signal_set_word(mask);
    let tbl: u64 = rt::sys::sig_table_get();
    let tid: u64 = if mask != 0 {
        match rt::sys::linux_tid_assign(tbl) {
            Ok(v) => v,
            Err(Errno { code }) => return Err(rt::sys::io_of(code, "")),
        }
    } else {
        rt::sys::linux_tid_lookup(tbl)
    };
    rt::sys::sig_table_lock(tbl);
    let end_1__ = 'defer_1: {
        let mut old_mask: SigSet = SigSet { words: [0u64; 16] };
        let blocked: i32 =
            rt::raw::sys::proc_sys::sigmask(rt::sys::SIG_BLOCK, &mut set, &mut old_mask);
        if blocked != 0 {
            break 'defer_1 Err(rt::sys::io(IoKind::Invalid, "signal mask"));
        }
        let fd: i32 = match rt::sys::linux_signalfd_retry(set) {
            Ok(v) => v,
            Err(Errno { code }) => {
                // Unblock every bit THIS call newly blocked on THIS thread (absent from old_mask),
                // regardless of whether another thread holds a watcher for the same signal.
                // Unblock every bit THIS call newly blocked on THIS thread (absent from old_mask),
                // regardless of whether another thread holds a watcher for the same signal.
                let undo: u64 = set.words[0] & (!old_mask.words[0]);
                if undo != 0 {
                    let mut uset: SigSet = SigSet { words: [0u64; 16] };
                    uset.words[0] = undo;
                    let mut was: SigSet = SigSet { words: [0u64; 16] };
                    let _ =
                        rt::raw::sys::proc_sys::sigmask(rt::os::SIG_UNBLOCK, &mut uset, &mut was);
                }
                break 'defer_1 Err(rt::sys::io_of(code, ""));
            }
        };
        // This thread's own counts and the process-wide per-signal Linux counts, recorded after
        // `sigmask` and `signalfd` succeed so a failed open never bumps either count. An empty watch
        // list claims no entry and moves no count, so a watcher for no signal costs no table space.
        // This thread's own counts and the process-wide per-signal Linux counts, recorded after
        // `sigmask` and `signalfd` succeed so a failed open never bumps either count. An empty watch
        // list claims no entry and moves no count, so a watcher for no signal costs no table space.
        let _ = rt::sys::linux_tid_retain(tbl, tid, mask, old_mask.words[0]);
        if mask != 0 {
            rt::sys::linux_live_watchers_inc(tbl);
        }
        if tid != 0 {
            let _ = rt::sys::linux_flush_deferred_locked(tbl, tid, 0);
        }
        Ok(SignalWatcher {
            fd: Some(rt::os::from_raw(fd)),
            mask,
            mock_id: 0,
            owner_tid: tid,
            win_cursor: 0,
        })
    };
    rt::sys::sig_table_unlock(tbl);
    end_1__
}

// std/sys/signals/posix.blood
/// One `signalfd_siginfo` off `fd` as the signal it names: `None` when none is pending
/// (`EAGAIN`), with `EINTR` retried and any other refusal failing.
pub(crate) fn linux_try_recv(fd: i32) -> Result<Option<Signal>, IoError> {
    if !cfg!(target_os = "linux") {
        return Err(rt::sys::io_of(libc::ENOSYS, ""));
    }
    let mut info: SignalfdSiginfo = SignalfdSiginfo { words: [0u32; 32] };
    let n: i64 = loop {
        let got: Option<i64> = match 'try_2: {
            Ok(Some(
                match rt::raw::os::epoll_sys::signalfd_read(fd, &mut info, 128) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                },
            ))
        } {
            Ok(v) => v,
            Err(Errno { code }) => {
                if code == libc::EINTR {
                    None
                } else if code == libc::EAGAIN {
                    Some(0)
                } else {
                    return Err(rt::sys::io_of(code, ""));
                }
            }
        };
        if let Some(value) = got {
            break value;
        }
    };
    if n >= 4 {
        Ok(rt::Signal::from_number(info.words[0] as i32))
    } else {
        Ok(None)
    }
}

// std/sys/signals/posix.blood
pub(crate) fn signal_darwin_wait(
    kq: i32,
    timeout_ns: Option<u64>,
) -> Result<Option<Signal>, IoError> {
    if !cfg!(target_os = "macos") {
        return Err(rt::sys::io_of(libc::ENOSYS, ""));
    }
    rt::sys::signal_wait_sliced(timeout_ns, |step| {
        let mut ev: Kevent64 = rt::Kevent64::zero();
        let rc: i32 = match rt::raw::os::kqueue_sys::kevent64_one(
            kq,
            rt::Kevent64::zero(),
            0,
            &mut ev,
            1,
            0,
            rt::sys::poll_timespec(step),
        ) {
            Ok(v) => v,
            Err(Errno { code }) => {
                if code == libc::EINTR {
                    -1
                } else {
                    return Err(rt::sys::io_of(code, ""));
                }
            }
        };
        if rc > 0 && ev.filter == rt::os::EVFILT_SIGNAL {
            Ok(SignalWaitStep::Done(rt::Signal::from_number(
                ev.ident as i32,
            )))
        } else if rc != 0 {
            Ok(SignalWaitStep::Done(None))
        } else {
            Ok(SignalWaitStep::Retry)
        }
    })
}

// std/sys/signals/posix.blood
/// One pending Linux signal, waiting at most `timeout_ns` for one: a signal that already arrived
/// is read without a syscall, and a timeout or a signal that ended the wait early answers `None`
/// for the caller to wait again.
pub(crate) fn signal_linux_wait(
    fd: i32,
    timeout_ns: Option<u64>,
) -> Result<Option<Signal>, IoError> {
    if !cfg!(target_os = "linux") {
        return Err(rt::sys::io_of(libc::ENOSYS, ""));
    }
    match rt::sys::linux_try_recv(fd)? {
        Some(value) => Ok(Some(value)),
        None => rt::sys::signal_wait_sliced(timeout_ns, |step| {
            let mut fds: PollBatch = rt::os::poll_batch(fd, rt::os::POLLIN);
            let rc: i32 = match rt::raw::os::libc::poll(
                &mut fds,
                rt::CNfds::from_u64(1),
                rt::sys::poll_timeout_ms(step),
            ) {
                Ok(v) => v,
                Err(Errno { code }) => {
                    if code == libc::EINTR {
                        -1
                    } else {
                        return Err(rt::sys::io_of(code, ""));
                    }
                }
            };
            if rc > 0 {
                Ok(SignalWaitStep::Done(rt::sys::linux_try_recv(fd)?))
            } else if rc != 0 {
                Ok(SignalWaitStep::Done(None))
            } else {
                Ok(SignalWaitStep::Retry)
            }
        }),
    }
}

// std/sys/signals.blood
/// Private tape-only destructor: unpacks a mock watcher's id (and whether it carried an OS handle)
/// while spending the linear handle. Callers must close OS watchers through `std.sys.Signals.Live`
/// (`Signals.Test` holds no `Process` capability and fails `Invalid` on a mislayered OS watcher).
pub(crate) fn consume_mock_signal_watcher(w: SignalWatcher) -> (u64, bool) {
    match w {
        SignalWatcher {
            fd,
            mask,
            mock_id,
            owner_tid,
            win_cursor,
        } => {
            let _ = mask;
            let _ = owner_tid;
            let had_os_fd: bool = match fd {
                Some(f) => {
                    let _ = rt::os::into_raw(f);
                    true
                }
                None => win_cursor != 0,
            };
            (mock_id, had_os_fd)
        }
    }
}

// std/sys/signals/test_layer.blood
#[inline]
pub(crate) fn signals_test_close(
    state: &std::sync::Arc<rt::sync::Mutex<SignalsTestState>>,
    id: u64,
) -> Result<(), IoError> {
    let mut missing: bool = false;
    (|st: &mut SignalsTestState| match rt::sys::signals_test_slot_at(st, id) {
        None => {
            missing = true;
        }
        Some(at) => {
            let _ = swap_remove_at(&mut st.slots, at);
        }
    })(&mut *state.lock());
    if missing {
        return Err(rt::sys::io(IoKind::Invalid, "signal watcher"));
    };
    Ok(())
}

// std/sys/signals/test_layer.blood
#[inline]
pub(crate) fn signals_test_empty() -> SignalsTestState {
    SignalsTestState {
        next_id: 1,
        slots: Vec::new(),
    }
}

// std/sys/signals/test_layer.blood
#[inline]
pub(crate) fn signals_test_inject(
    state: &std::sync::Arc<rt::sync::Mutex<SignalsTestState>>,
    sig: Signal,
) {
    (|st: &mut SignalsTestState| -> () {
        let bit: u8 = rt::Signal::mask_bit(sig);
        for slot in st.slots.iter_mut() {
            if (slot.watched & bit) == bit && (slot.pending & bit) == 0 {
                slot.pending = slot.pending | bit;
                slot.queue.push(sig);
            }
        }
    })(&mut *state.lock());
}

// std/sys/signals/test_layer.blood
#[inline]
pub(crate) fn signals_test_is_watching(
    state: &std::sync::Arc<rt::sync::Mutex<SignalsTestState>>,
    sig: Signal,
) -> bool {
    let bit: u8 = rt::Signal::mask_bit(sig);
    (|st: &mut SignalsTestState| -> bool {
        let mut found: bool = false;
        for i in 0..st.slots.len() as u64 {
            if (st.slots[i as usize].watched & bit) == bit {
                found = true;
            }
        }
        found
    })(&mut *state.lock())
}

// std/sys/signals/test_layer.blood
#[inline]
pub(crate) fn signals_test_open(
    state: &std::sync::Arc<rt::sync::Mutex<SignalsTestState>>,
    signals: &Vec<Signal>,
) -> SignalWatcher {
    let mask: u8 = rt::sys::signal_mask_of(signals);
    let id: u64 = (|st: &mut SignalsTestState| -> u64 {
        let got: u64 = st.next_id;
        st.next_id = got + 1;
        st.slots.push(SignalsTestSlot {
            id: got,
            watched: mask,
            pending: 0,
            queue: Vec::new(),
        });
        got
    })(&mut *state.lock());
    rt::sys::mock_signal_watcher(id, mask)
}

// std/sys/signals/test_layer.blood
#[inline]
pub(crate) fn signals_test_open_count(
    state: &std::sync::Arc<rt::sync::Mutex<SignalsTestState>>,
) -> u64 {
    (|st: &mut SignalsTestState| st.slots.len() as u64)(&mut *state.lock())
}

// std/sys/signals/test_layer.blood
#[inline]
pub(crate) fn signals_test_try_recv(
    state: &std::sync::Arc<rt::sync::Mutex<SignalsTestState>>,
    id: u64,
) -> Result<Option<Signal>, IoError> {
    let mut got: Option<Signal> = None;
    let mut missing: bool = false;
    (|st: &mut SignalsTestState| match rt::sys::signals_test_slot_at(st, id) {
        None => {
            missing = true;
        }
        Some(at) => {
            if !st.slots[at as usize].queue.is_empty() {
                let sig: Signal = st.slots[at as usize].queue[0];
                rt::vec_::drop_front(&mut st.slots[at as usize].queue, 1);
                st.slots[at as usize].pending =
                    st.slots[at as usize].pending & (!rt::Signal::mask_bit(sig));
                got = Some(sig);
            }
        }
    })(&mut *state.lock());
    if missing {
        return Err(rt::sys::io(IoKind::Invalid, "signal watcher"));
    }
    Ok(got)
}

// std/sys/fs.blood
/// Whether resolving `path` under `flavor` requires the current working directory as `base`.
/// On POSIX, only relative paths need `cwd`; on Windows, bare rooted paths (`\foo`, `/foo`) also
/// need `cwd` to supply their drive/volume prefix, so only paths carrying a Windows prefix skip it.
pub fn resolve_needs_cwd_in(flavor: PathFlavor, path: &str) -> bool {
    match flavor {
        PathFlavor::Posix => !rt::path::is_abs_in(PathFlavor::Posix, path),
        PathFlavor::Windows => !rt::path::has_win_prefix(path),
    }
}

// std/sys/process.blood
/// The largest pid `std.sys.Process.kill` accepts: `pid_t` is a signed int, and a negative one
/// names a process group.
pub const PID_MAX: u64 = 2147483647;

// std/sys/host.blood
/// The terminal open as a descriptor: its size, and raw mode in and out. A descriptor that is
/// no terminal fails `Other` with `ENOTTY` (or `ENODEV` for `/dev/null` on Darwin); negative
/// descriptors fail `EBADF`, and WebAssembly fails `ENOSYS`.
pub trait Tty: Send + Sync {
    /// Returns the terminal's visible size in cells (and pixels when available; `0` on Windows).
    /// Uses `TIOCGWINSZ` on POSIX and Win32 `GetConsoleScreenBufferInfo` (`srWindow`) on
    /// Windows (console output handles are queried directly; validated console input handles
    /// query `CONOUT$`; console handles without read access fail `IoKind.Denied`, translated from
    /// `EACCES` by `io_of`); fails `Other` with `ENOSYS` on Wasm.
    fn winsize(&self, fd: Fd) -> Result<Winsize, IoError> {
        rt::service::undefined("std.sys.Tty.winsize")
    }
    /// Puts `fd` in raw mode: bytes arrive one at a time, unechoed and unedited. Uses
    /// `TCGETS`/`TCSETSF` (`cfmakeraw` bits) on Linux, `cfmakeraw` + `tcsetattr(TCSAFLUSH)` on
    /// macOS, and Win32 `GetConsoleMode`/`SetConsoleMode` on Windows (input console handles only;
    /// console output handles fail `ENOTTY`, and write-only console handles without read access
    /// fail `IoKind.Denied`, translated from `EACCES` via `win_tty_console_mode`), clearing
    /// `ENABLE_PROCESSED_INPUT | ENABLE_LINE_INPUT | ENABLE_ECHO_INPUT` and setting
    /// `ENABLE_VIRTUAL_TERMINAL_INPUT` (retrying without `ENABLE_VIRTUAL_TERMINAL_INPUT` if
    /// `SetConsoleMode` returns `ERROR_INVALID_PARAMETER` on a legacy console, and best-effort
    /// restoring the prior mode on failure); fails `Other` with `ENOSYS` on Wasm. Returns the mode
    /// it replaced, for `restore`.
    fn raw_mode(&self, fd: Fd) -> Result<TtyMode, IoError> {
        rt::service::undefined("std.sys.Tty.raw_mode")
    }
    /// Puts back a mode `raw_mode` returned. On Windows, write-only console handles without read
    /// access fail `IoKind.Denied` (translated from `EACCES` via `win_tty_console_mode`).
    fn restore(&self, fd: Fd, mode: TtyMode) -> Result<(), IoError> {
        rt::service::undefined("std.sys.Tty.restore")
    }
}
pub static TTY: rt::service::Service<dyn Tty> = rt::service::Service::new();

// std/sys/host/dirs.blood
/// Whether this build targets or runs on Windows: native Windows builds fold directly to `true`
/// via `std.os.target() is .Windows`, while POSIX/interpreter hosts also honor `OS=Windows_NT` so
/// fake-`Env` tests can simulate a Windows host without a Windows target.
pub fn host_is_windows() -> bool {
    rt::sys::env::var("OS").unwrap_or_default() == "Windows_NT"
}

// std/sys/host/dirs.blood
/// Temporary directory under `flavor`, with trailing non-root separators trimmed:
/// `TMPDIR` -> `"/tmp"` on POSIX; `TEMP` -> `TMP` -> `TMPDIR` -> `%SystemRoot%\Temp`
/// (defaulting `SystemRoot` to `"C:\Windows"`) on Windows.
pub fn temp_dir_for(flavor: PathFlavor) -> Str {
    match flavor {
        PathFlavor::Posix => {
            let raw = rt::sys::env::var_non_empty("TMPDIR").unwrap_or_else(|| Str::lit("/tmp"));
            rt::path::temp_base_of_in(PathFlavor::Posix, &raw)
        }
        PathFlavor::Windows => {
            for k in rt::path::WIN_TEMP_VARS.iter().copied() {
                if let Some(value) = rt::sys::env::var_non_empty(k) {
                    return rt::path::trim_dir_in(PathFlavor::Windows, &value);
                }
            }
            let root_own__;
            let root: &str = match rt::first_env_non_empty("SystemRoot", "SYSTEMROOT") {
                Some(value) if rt::path::is_fully_qualified_win(&value) => {
                    root_own__ = value;
                    &*root_own__
                }
                _ => "C:\\Windows",
            };
            rt::path::join_in(
                PathFlavor::Windows,
                &rt::path::trim_dir_in(PathFlavor::Windows, root),
                "Temp",
            )
        }
    }
}

// std/sys/fs/stat.blood
/// Chosen per target, in the shape of `std.sys.stat_layout`.
pub fn dirent_layout() -> DirentLayout {
    if cfg!(target_os = "linux") {
        DirentLayout {
            rec_at: 16,
            namlen_at: None,
            type_at: 18,
            name_at: 19,
        }
    } else {
        DirentLayout {
            rec_at: 16,
            namlen_at: Some(18),
            type_at: 20,
            name_at: 21,
        }
    }
}

// std/sys.blood
/// Reports whether the active [[std.sys.Process]] layer authorizes native OS process spawning.
/// Backed by the sealed `priv` operation `Process.native_spawn_token()`, so custom or
/// `..`-forwarding layers cannot spoof `true`; only [[std.sys.SystemProcess]] returns `true`.
pub fn allows_native_spawn() -> bool {
    matches!(rt::sys::process::native_spawn_token(), Some(_))
}

// std/sys/fs.blood
/// Rejects `leaf` when it is not a single path component under `flavor` (such as a Windows `:`
/// alternate-data-stream separator past the path prefix), tagging the error with `path`.
pub(crate) fn require_sibling_leaf(
    flavor: PathFlavor,
    leaf: &[u8],
    path: &str,
) -> Result<(), IoError> {
    match rt::os::validate_single_leaf_bytes_in(matches!(flavor, PathFlavor::Windows), leaf) {
        Ok(()) => {}
        Err(Errno { code }) => return Err(rt::sys::io_of(code, path)),
    };
    Ok(())
}

// std/sys/poll/backend.blood
/// The 32-bit words a timeout of `timeout_ns` is worth to `epoll_wait`, which counts whole
/// milliseconds: `-1` waits for ever, and a non-zero ask rounds up so a sub-millisecond timeout
/// never spin-loops at `0` ms when `epoll_pwait2` is unavailable.
pub fn poll_timeout_ms(timeout_ns: Option<u64>) -> i32 {
    match timeout_ns {
        None => -1,
        Some(ns) => {
            let whole: u64 = ns / 1000000;
            let ms: u64 = if ns % 1000000 > 0 { whole + 1 } else { whole };
            if ms > 2147483647 {
                2147483647
            } else {
                ms as i32
            }
        }
    }
}

// std/sys/signals/posix.blood
/// Retries Darwin `sigaction(2)` across `EINTR`, writing the previous/current disposition into
/// `old`. Passing `Option.None` for `act` queries without modifying the installed disposition.
pub(crate) fn darwin_sigaction_retry(
    num: i32,
    act: Option<DarwinSigaction>,
    old: &mut DarwinSigaction,
) -> i32 {
    if !cfg!(target_os = "macos") {
        return libc::ENOSYS;
    }
    loop {
        let got: Option<i32> = match 'try_2: {
            let _ = match rt::raw::sys::proc_sys::darwin_sigaction(num, act, old) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            Ok(Some(0))
        } {
            Ok(v) => v,
            Err(Errno { code }) => {
                if code == libc::EINTR {
                    None
                } else {
                    Some(code)
                }
            }
        };
        if let Some(value) = got {
            break value;
        }
    }
}

// std/sys/signals/posix.blood
/// Retries Linux `sigaction(2)` across `EINTR`, in the loaded libc's struct layout.
pub(crate) fn linux_sigaction_retry(
    num: i32,
    act: Option<LinuxSigaction>,
    old: &mut LinuxSigaction,
) -> i32 {
    loop {
        let code = rt::sys::linux_sigaction_errno(num, act, old);
        if code != libc::EINTR {
            break code;
        }
    }
}

// std/sys/signals.blood
/// Returns the address of the process-wide signal refcount table, allocating and publishing it
/// once via CAS into `RtRoot[ROOT_SIGNALS_TABLE]`.
pub(crate) fn sig_table_get() -> u64 {
    let slot: u64 = rt::rt::root_at(rt::rt::ROOT_SIGNALS_TABLE);
    let cur: u64 = rt::rt::atomic_load_at::<u64>(slot, rt::sync::Ordering::Acquire);
    if cur != 0 {
        return cur;
    }
    let cell: u64 = rt::rt::cell_alloc_aligned(rt::sys::SIG_TBL_BYTES, rt::sys::SIG_TBL_ALIGN);
    rt::sys::sig_check_live(cell != 0);
    for w in 0u64..rt::sys::SIG_TBL_WORDS {
        rt::rt::atomic_store_at::<u64>(cell + (w * 8), 0, rt::sync::Ordering::Relaxed);
    }
    let (prev, won): (u64, bool) = rt::rt::atomic_cas_at::<u64>(
        slot,
        0,
        cell,
        rt::sync::Ordering::AcqRel,
        rt::sync::Ordering::Acquire,
    );
    if won {
        cell
    } else {
        rt::rt::cell_free_aligned(cell, rt::sys::SIG_TBL_ALIGN);
        prev
    }
}

// std/sys/signals.blood
/// Acquires the process-wide signal table mutex (3-state futex lock).
pub(crate) fn sig_table_lock(tbl: u64) {
    rt::sys::sig_futex_lock(tbl + rt::sys::SIG_TBL_LOCK);
}

// std/sys/signals.blood
/// Releases the process-wide signal table mutex and wakes one waiter if contended.
pub(crate) fn sig_table_unlock(tbl: u64) {
    rt::sys::sig_futex_unlock(tbl + rt::sys::SIG_TBL_LOCK);
}

// std/sys/signals/sigpipe.blood
pub(crate) fn sigpipe_count_get(tbl: u64) -> u32 {
    rt::rt::atomic_load_at::<u32>(
        tbl + rt::sys::SIG_TBL_SIGPIPE_COUNT,
        rt::sync::Ordering::Relaxed,
    )
}

// std/sys/signals/sigpipe.blood
pub(crate) fn sigpipe_count_set(tbl: u64, val: u32) {
    rt::rt::atomic_store_at::<u32>(
        tbl + rt::sys::SIG_TBL_SIGPIPE_COUNT,
        val,
        rt::sync::Ordering::Relaxed,
    );
}

// std/sys/signals/sigpipe.blood
pub(crate) fn sigpipe_owned_get(tbl: u64) -> bool {
    rt::rt::atomic_load_at::<u32>(
        tbl + rt::sys::SIG_TBL_SIGPIPE_OWNED,
        rt::sync::Ordering::Relaxed,
    ) != 0
}

// std/sys/signals/sigpipe.blood
pub(crate) fn sigpipe_owned_set(tbl: u64, owned: bool) {
    rt::rt::atomic_store_at::<u32>(
        tbl + rt::sys::SIG_TBL_SIGPIPE_OWNED,
        if owned { 1 } else { 0 },
        rt::sync::Ordering::Relaxed,
    );
}

// std/sys/signals/sigpipe.blood
pub(crate) fn sigpipe_saved_darwin_get(tbl: u64) -> DarwinSigaction {
    DarwinSigaction {
        handler: rt::rt::atomic_load_at::<u64>(
            tbl + rt::sys::SIG_TBL_SIGPIPE_HANDLER,
            rt::sync::Ordering::Relaxed,
        ),
        mask: rt::rt::atomic_load_at::<u32>(
            tbl + rt::sys::SIG_TBL_SIGPIPE_DARWIN_MASK,
            rt::sync::Ordering::Relaxed,
        ),
        flags: rt::rt::atomic_load_at::<i32>(
            tbl + rt::sys::SIG_TBL_SIGPIPE_FLAGS,
            rt::sync::Ordering::Relaxed,
        ),
    }
}

// std/sys/signals/sigpipe.blood
pub(crate) fn sigpipe_saved_linux_get(tbl: u64) -> LinuxSigaction {
    let mut mask: [u64; 16] = [0u64; 16];
    for i in 0u64..16 {
        mask[i as usize] = rt::rt::atomic_load_at::<u64>(
            tbl + rt::sys::SIG_TBL_SIGPIPE_LINUX_MASK + (i * 8),
            rt::sync::Ordering::Relaxed,
        );
    }
    LinuxSigaction {
        handler: rt::rt::atomic_load_at::<u64>(
            tbl + rt::sys::SIG_TBL_SIGPIPE_HANDLER,
            rt::sync::Ordering::Relaxed,
        ),
        mask,
        flags: rt::rt::atomic_load_at::<i32>(
            tbl + rt::sys::SIG_TBL_SIGPIPE_FLAGS,
            rt::sync::Ordering::Relaxed,
        ),
        pad: 0,
        restorer: rt::rt::atomic_load_at::<u64>(
            tbl + rt::sys::SIG_TBL_SIGPIPE_RESTORER,
            rt::sync::Ordering::Relaxed,
        ),
    }
}

// std/sys/signals.blood
/// How many watched signals a mask holds; the bits above them stay zero.
pub const WATCHED_BITS: u64 = 6;

// std/sys/signals/posix.blood
/// Pays back every bit in the calling thread's (`tid`'s) `deferred_unblock` mask (excluding
/// `skip`) whose process-wide `linux_counts` entry has reached zero, under `SIG_TBL_LOCK`,
/// clearing only the bits whose `linux_unblock_quiet` succeeded and freeing the slot when nothing
/// remains.
pub(crate) fn linux_flush_deferred_locked(tbl: u64, tid: u64, skip: u8) -> u8 {
    if !cfg!(target_os = "linux") || rt::sys::linux_deferred_slots_get(tbl) == 0 {
        return 0;
    }
    let at: u64 = match rt::sys::linux_tid_slot_find(tbl, tid) {
        Some(value) => value,
        None => return 0,
    };
    let def_mask: u8 = rt::sys::linux_tid_slot_deferred_get(at);
    if def_mask == 0 {
        return 0;
    }
    let mut paid: u8 = 0;
    for i in 0..rt::sys::WATCHED_BITS {
        let bit: u8 = (1u64 << i) as u8;
        if (def_mask & bit) != 0 && (skip & bit) == 0 && rt::sys::linux_sig_count_get(tbl, i) == 0 {
            if rt::sys::linux_unblock_quiet(rt::sys::signal_number_at(i)) {
                paid = paid | bit;
            }
        }
    }
    if paid != 0 {
        rt::sys::linux_tid_clear_deferred_at(tbl, at, paid);
    }
    paid
}

// std/sys/signals/linux_tid.blood
/// The OS bits a child spawned from `tid` must unblock, because `posix_spawn` inherits the
/// spawning thread's mask: `own_unblock | (any_unblock & (~own_has))`, from one scan of the inline
/// run and every overflow slab under the table lock.
///
/// A watcher of `tid`'s own decides every bit it covers, whatever the rest of the process did: a
/// signal it blocked over a clear mask is in `own_unblock` and comes back even when a sibling's
/// watcher opened first, and one it had already blocked is in `own_has` but not `own_unblock`, so
/// `~own_has` masks the sibling's bit and the child keeps the block. A bit `tid`'s own watchers do
/// not cover is left to the live watchers: `own_has` holds nothing there, so `any_unblock` decides
/// it. That is the worker case: `pthread_create` copies its creator's blocked mask into a thread
/// that owns no entry of its own, and that thread's child still unblocks what the open watchers
/// installed, while a process whose every open watcher found the signal already blocked
/// contributes no `any_unblock` bit and leaves it blocked. A closed opener's entry is reset once
/// its counts and `deferred_unblock` are both zero; any remaining `deferred_unblock` bits on
/// `tid` itself are always included in `tid`'s own spawn mask (checked only when
/// `linux_deferred_slots != 0`). With no watcher live and no deferred slots, both scans are
/// skipped.
pub(crate) fn linux_spawn_unblock_mask(tbl: u64, tid: u64) -> u64 {
    let deferred_own: u64 = if rt::sys::linux_deferred_slots_get(tbl) != 0 {
        match rt::sys::linux_tid_slot_find(tbl, tid) {
            Some(at) => rt::sys::signal_set_word(rt::sys::linux_tid_slot_deferred_get(at)),
            None => 0,
        }
    } else {
        0
    };
    if rt::sys::linux_live_watchers_get(tbl) == 0 {
        return deferred_own;
    }
    let mut any_unblock: u64 = 0;
    let mut own_has: u64 = 0;
    let mut own_unblock: u64 = 0;
    for slot in 0..rt::sys::LINUX_TID_SLOTS {
        let (installed, has, unblock) =
            rt::sys::linux_slot_spawn_bits(rt::sys::sig_linux_slot_at(tbl, slot), tid);
        any_unblock = any_unblock | installed;
        own_has = own_has | has;
        own_unblock = own_unblock | unblock;
    }
    let mut slab: u64 = rt::sys::linux_tid_overflow_head(tbl);
    while slab != 0 {
        for slot in 0..rt::sys::LINUX_TID_SLOTS {
            let (installed, has, unblock) =
                rt::sys::linux_slot_spawn_bits(rt::sys::linux_tid_slab_slot_at(slab, slot), tid);
            any_unblock = any_unblock | installed;
            own_has = own_has | has;
            own_unblock = own_unblock | unblock;
        }
        slab = rt::sys::linux_tid_slab_next_get(slab);
    }
    own_unblock | deferred_own | (any_unblock & (!own_has))
}

// std/sys/signals/linux_tid.blood
/// Returns the calling Linux thread's already-assigned monotonic generation ID, or `0` if this
/// thread has never opened a non-empty Linux watcher (never allocates a key or TSD entry). Must be
/// called outside `sig_table_lock`.
pub(crate) fn linux_tid_lookup(tbl: u64) -> u64 {
    if cfg!(target_os = "linux") {
        let st: u32 = rt::rt::atomic_load_at::<u32>(
            tbl + rt::sys::SIG_TBL_LINUX_TLS_KEY_STATE,
            rt::sync::Ordering::Acquire,
        );
        if st != rt::sys::LINUX_TLS_KEY_READY {
            return 0;
        }
        let key: u32 = rt::rt::atomic_load_at::<u32>(
            tbl + rt::sys::SIG_TBL_LINUX_TLS_KEY,
            rt::sync::Ordering::Relaxed,
        );
        rt::sys::linux_tls_val_raw(rt::raw::sys::linux_sig_pthread::getspecific(key))
    } else {
        0
    }
}

// std/sys/signals.blood
pub(crate) fn sig_count_get(tbl: u64, idx: u64) -> u32 {
    rt::rt::atomic_load_at::<u32>(
        tbl + rt::sys::SIG_TBL_COUNTS + (idx * 4),
        rt::sync::Ordering::Relaxed,
    )
}

// std/sys/signals.blood
pub(crate) fn sig_saved_darwin_get(tbl: u64, idx: u64) -> DarwinSigaction {
    DarwinSigaction {
        handler: rt::rt::atomic_load_at::<u64>(
            tbl + rt::sys::SIG_TBL_SAVED_HANDLER + (idx * 8),
            rt::sync::Ordering::Relaxed,
        ),
        mask: rt::rt::atomic_load_at::<u32>(
            tbl + rt::sys::SIG_TBL_SAVED_MASK + (idx * 4),
            rt::sync::Ordering::Relaxed,
        ),
        flags: rt::rt::atomic_load_at::<i32>(
            tbl + rt::sys::SIG_TBL_SAVED_FLAGS + (idx * 4),
            rt::sync::Ordering::Relaxed,
        ),
    }
}

// std/sys/signals.blood
/// The number of the watched signal whose mask bit is `i`.
pub(crate) fn signal_number_at(i: u64) -> i32 {
    rt::Signal::number(rt::sys::WATCHED_SIGNALS[i as usize])
}

// std/sys/signals.blood
/// `mask` as the first word of a `sigset_t`: bit `n - 1` for signal number `n`, which is the
/// layout both hosts use for the low signals ([[std.sys.SigSet]]).
pub(crate) fn signal_set_word(mask: u8) -> u64 {
    let mut word: u64 = 0;
    for i in 0..rt::sys::WATCHED_BITS {
        if (mask & (1u64 << i) as u8) != 0 {
            word = word
                | (1u64 << (rt::Signal::number(rt::sys::WATCHED_SIGNALS[i as usize]) - 1) as u64);
        }
    }
    word
}

// std/sys/pal/win/host.blood
/// Enables `ENABLE_VIRTUAL_TERMINAL_PROCESSING` (`0x0004`) on Windows standard output (`fd == 1`)
/// or standard error (`fd == 2`) when that handle is an interactive console. Returns `true` if VT
/// ANSI escapes are supported (always `true` on non-Windows targets), or `false` on pipes/files
/// and legacy `conhost` consoles where VT cannot be enabled.
pub fn enable_vt_fd(fd: i32) -> bool {
    { true }
}

// std/sys/signals/sigpipe.blood
pub(crate) fn sigpipe_saved_darwin_set(tbl: u64, act: DarwinSigaction) {
    rt::rt::atomic_store_at::<u64>(
        tbl + rt::sys::SIG_TBL_SIGPIPE_HANDLER,
        act.handler,
        rt::sync::Ordering::Relaxed,
    );
    rt::rt::atomic_store_at::<i32>(
        tbl + rt::sys::SIG_TBL_SIGPIPE_FLAGS,
        act.flags,
        rt::sync::Ordering::Relaxed,
    );
    rt::rt::atomic_store_at::<u32>(
        tbl + rt::sys::SIG_TBL_SIGPIPE_DARWIN_MASK,
        act.mask,
        rt::sync::Ordering::Relaxed,
    );
}

// std/sys/signals/sigpipe.blood
pub(crate) fn sigpipe_saved_linux_set(tbl: u64, act: LinuxSigaction) {
    rt::rt::atomic_store_at::<u64>(
        tbl + rt::sys::SIG_TBL_SIGPIPE_HANDLER,
        act.handler,
        rt::sync::Ordering::Relaxed,
    );
    rt::rt::atomic_store_at::<i32>(
        tbl + rt::sys::SIG_TBL_SIGPIPE_FLAGS,
        act.flags,
        rt::sync::Ordering::Relaxed,
    );
    rt::rt::atomic_store_at::<u64>(
        tbl + rt::sys::SIG_TBL_SIGPIPE_RESTORER,
        act.restorer,
        rt::sync::Ordering::Relaxed,
    );
    for i in 0u64..16 {
        rt::rt::atomic_store_at::<u64>(
            tbl + rt::sys::SIG_TBL_SIGPIPE_LINUX_MASK + (i * 8),
            act.mask[i as usize],
            rt::sync::Ordering::Relaxed,
        );
    }
}

// std/sys/signals.blood
/// Linux thread slots currently holding a non-zero `deferred_unblock` mask, under the lock.
pub(crate) fn linux_deferred_slots_get(tbl: u64) -> u32 {
    rt::rt::atomic_load_at::<u32>(
        tbl + rt::sys::SIG_TBL_LINUX_DEFERRED_SLOTS,
        rt::sync::Ordering::Relaxed,
    )
}

// std/sys/signals.blood
/// Linux watchers open across every thread, read and written under the signal table lock.
pub(crate) fn linux_live_watchers_get(tbl: u64) -> u32 {
    rt::rt::atomic_load_at::<u32>(
        tbl + rt::sys::SIG_TBL_LINUX_LIVE,
        rt::sync::Ordering::Relaxed,
    )
}

// std/sys/signals/linux_tid.blood
/// Clears every bit in `clear` from `at`'s `deferred_unblock` mask, dropping
/// `linux_deferred_slots` and freeing `at` if nothing remains when `deferred_unblock` hits zero.
pub(crate) fn linux_tid_clear_deferred_at(tbl: u64, at: u64, clear: u8) {
    let prev: u8 = rt::sys::linux_tid_slot_deferred_get(at);
    let next: u8 = prev & (!clear);
    if next == prev {
        return;
    }
    rt::sys::linux_tid_slot_deferred_set(at, next);
    if prev != 0 && next == 0 {
        rt::sys::linux_deferred_slots_dec(tbl);
        rt::sys::linux_tid_slot_maybe_reset(at);
    }
}

// std/sys/signals/linux_tid.blood
pub(crate) fn linux_tid_slot_deferred_get(at: u64) -> u8 {
    rt::rt::atomic_load_at::<u32>(
        at + rt::sys::LINUX_TID_SLOT_DEFERRED,
        rt::sync::Ordering::Relaxed,
    ) as u8
}

// std/sys/signals/linux_tid.blood
pub(crate) fn linux_tid_slot_exited_set(at: u64, val: bool) {
    rt::rt::atomic_store_at::<u32>(
        at + rt::sys::LINUX_TID_SLOT_EXITED,
        if val { 1 } else { 0 },
        rt::sync::Ordering::Relaxed,
    );
}

// std/sys/signals/linux_tid.blood
/// `tid`'s thread entry address, if it holds one (a free entry's `tid` is `0`, which no thread has).
pub(crate) fn linux_tid_slot_find(tbl: u64, tid: u64) -> Option<u64> {
    if tid == 0 {
        return None;
    }
    rt::sys::linux_tid_slot_scan(tbl, tid)
}

// std/sys/signals/linux_tid.blood
/// Frees `at` once both all per-signal watcher counts and `deferred_unblock` are zero.
pub(crate) fn linux_tid_slot_maybe_reset(at: u64) {
    if rt::sys::linux_tid_slot_deferred_get(at) != 0 {
        return;
    }
    let mut open: u32 = 0;
    for i in 0..rt::sys::WATCHED_BITS {
        open = open + rt::sys::linux_tid_slot_count_get(at, i);
    }
    if open == 0 {
        rt::sys::linux_tid_slot_reset(at);
    }
}

// std/sys/fs.blood
/// Reports whether the active [[std.sys.Fs]] layer is the machine's own, so the native file-watcher
/// helpers may run. Custom and `..`-forwarding layers cannot forge `true`.
pub fn allows_native_watch() -> bool {
    matches!(rt::sys::fs::native_watch_token(), Some(_))
}

// std/sys/pal/watch/darwin.blood
pub(crate) fn darwin_close_fd(fd: i32) {
    if !cfg!(target_os = "macos") {
        return;
    }
    if fd >= 0 {
        rt::os::close_quiet(rt::os::from_raw(fd));
    }
}

// std/sys/fs/physical_path.blood
/// Returns the kernel's path for an open Darwin descriptor via `F_GETPATH`, retrying `EINTR` and
/// failing `EINVAL` when the returned path is empty, unterminated, or not valid UTF-8.
pub(crate) fn darwin_fd_path(raw_fd: i32) -> Result<Str, Errno> {
    let mut buf = Bytes::with_capacity(rt::DARWIN_PATH_MAX as usize);
    buf.resize(rt::DARWIN_PATH_MAX as usize, 0);
    let ptr = rt::physical_path_slice_ptr(&mut buf[..rt::DARWIN_PATH_MAX as usize]);
    loop {
        let step: Attempt<i32> = match 'try_2: {
            Ok(Attempt::Done(
                match rt::raw::os::libc::fcntl_ptr(raw_fd, rt::DARWIN_F_GETPATH, ptr) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                },
            ))
        } {
            Ok(v) => v,
            Err(Errno { code }) => rt::os::interrupted(code),
        };
        if matches!(rt::os::settle(step)?, Some(_)) {
            break;
        }
    }
    let raw = &buf[..];
    let len = rt::bytes::find_byte(raw, 0, raw.len() as u64, 0);
    if len == 0 || len >= raw.len() as u64 {
        return Err(Errno { code: libc::EINVAL });
    }
    Ok(match rt::bytes::bytes_::to_str_range(&buf, 0, len) {
        Ok(v) => v,
        Err(Malformed { .. }) => return Err(Errno { code: libc::EINVAL }),
    })
}

// std/sys/process.blood
pub const P_PID: i32 = 1;

// std/sys/process.blood
/// Waits for an exited child selected by `idtype` and `id` with `WEXITED | WNOWAIT` (plus
/// `WNOHANG` when `nohang` is `true`), leaving any matched child unreaped so its PID/PGID stays
/// pinned until a later `waitpid` (`ProcSys.wait`). Retries `EINTR`, re-zeroing the `siginfo_t`
/// buffer before every call, and returns `None` when `nohang` is `true` and no matching child has
/// exited. Rejects `id <= 0` for `P_PID`/`P_PGID`, `id != 0` for `P_ALL`, and unknown `idtype`
/// values with `IoKind.Invalid` (`EINVAL`); fails with `ENOSYS` on Windows and WASM.
pub fn wait_no_reap(idtype: i32, id: i32, nohang: bool) -> Result<Option<WaitIdInfo>, IoError> {
    if idtype == rt::sys::P_PID || idtype == rt::sys::P_PGID {
        if id <= 0 {
            return Err(rt::sys::io_of(libc::EINVAL, "waitid"));
        }
    } else if idtype == rt::sys::P_ALL {
        if id != 0 {
            return Err(rt::sys::io_of(libc::EINVAL, "waitid"));
        }
    } else {
        return Err(rt::sys::io_of(libc::EINVAL, "waitid"));
    }
    let options: i32 =
        rt::sys::WEXITED | rt::sys::WNOWAIT | (if nohang { rt::sys::WNOHANG } else { 0 });
    let raw_id: u32 = id as u32;
    Ok(loop {
        let mut info: WaitSigInfo = rt::WaitSigInfo::zero();
        let got: Attempt<i32> = match 'try_2: {
            Ok(Attempt::Done(
                match rt::raw::sys::proc_sys::waitid(idtype, raw_id, &mut info, options) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                },
            ))
        } {
            Ok(v) => v,
            Err(Errno { code }) => rt::os::interrupted::<i32>(code),
        };
        match got {
            Attempt::Done(..) => {
                break rt::sys::decode_waitid_siginfo(cfg!(target_os = "linux"), &info);
            }
            Attempt::Again => continue,
            Attempt::Err(code) => return Err(rt::sys::io_of(code, "waitid")),
        }
    })
}

// std/sys/process.blood
/// Builds a shell command for `script` under `flavor`:
/// - POSIX: `/bin/sh -c -- <script>`.
/// - Windows: fully-qualified `%ComSpec%` (falling back to fully-qualified
///   `%SystemRoot%\System32\cmd.exe`, else `C:\Windows\System32\cmd.exe`) invoked via
///   [[std.sys.Command.win_shell]] (`/d /s /c "<script>"`). Relative `ComSpec`/`SystemRoot`
///   values are ignored so shell dispatch never resolves from CWD.
pub fn shell_command_for(flavor: PathFlavor, script: &str) -> Command {
    match flavor {
        PathFlavor::Posix => {
            let mut cmd: Command = rt::sys::command("/bin/sh");
            rt::sys::arg(&mut cmd, "-c");
            rt::sys::arg(&mut cmd, "--");
            rt::sys::arg(&mut cmd, script);
            cmd
        }
        PathFlavor::Windows => {
            let comspec: Str = match rt::which_env_win_fq("ComSpec") {
                Some(value) => value,
                None => match rt::which_env_win_fq("COMSPEC") {
                    Some(value) => value,
                    None => {
                        let root: Str = match rt::which_env_win_fq("SystemRoot") {
                            Some(value) => value,
                            None => rt::which_env_win_fq("SYSTEMROOT")
                                .unwrap_or_else(|| Str::lit("C:\\Windows")),
                        };
                        rt::path::join_in(
                            PathFlavor::Windows,
                            &rt::path::trim_dir_in(PathFlavor::Windows, &root),
                            "System32\\cmd.exe",
                        )
                    }
                },
            };
            rt::Command::win_shell(&comspec, script)
        }
    }
}

// std/sys/process.blood
/// Fresh `BatchProgress` ready for `std.sys.run_batch_each`.
pub fn batch_progress() -> BatchProgress {
    BatchProgress {
        total: 0,
        completed: 0,
        failed: 0,
        last_index: 0,
        stopped_early: false,
        order: Vec::new(),
    }
}

// std/sys/process.blood
/// Like [[std.sys.run_bytes_batch]], preserving `Command` environments and deadlines.
pub fn run_capture_batch(window: &Vec<Command>, width: u64) -> Result<Vec<BytesOutput>, IoError> {
    let mut progress: BatchProgress = rt::sys::batch_progress();
    match rt::batch_run(
        window,
        width,
        false,
        &mut progress,
        |_p: &BatchProgress, _o: &Output| true,
    ) {
        Ok(bytes) => Ok(bytes),
        Err(err) => Err(err),
    }
}

// std/sys/process.blood
/// The `IoError` a window records for a command that could not start, with `path` decoded
/// lossily. A [[std.sys.RawCommand]]'s program word is OS bytes carried by an unchecked `str`
/// (`os_word`), so the error's path — public, printed, and handed to every caller — is always
/// valid UTF-8: a name that is not UTF-8 reaches a child, never a `str` the error exposes.
pub fn slot_spawn_error(err: &IoError) -> IoError {
    rt::sys::io(err.kind, &rt::text::from_utf8_lossy(err.path.as_bytes()))
}

// std/sys/poll.blood
/// Shared default event-batch size (used by Darwin `KeventBatch64`, 64 × 48 = 3072 bytes,
/// Windows `WSAPoll`, and `epoll_wait_kevents`). See [[std.sys.Poll.batch_capacity]] for the
/// active provider's batch threshold (512 for Linux `Poll.Live`).
pub const POLL_BATCH: u64 = 64;

// std/sys/process.blood
/// The most bytes one `read` of a captured stream asks for.
pub const READ_CHUNK: u64 = 8192;

// std/sys/fs/stat.blood
/// Linux's `struct stat` in words, per CPU: both share `st_dev` (0), `st_ino` (8), `st_size`
/// (48), `st_blocks` (64), `st_atim` (72), `st_mtim` (88) and `st_ctim` (104); x86_64 puts 8B
/// `st_nlink` at 16, 4B `st_mode` at 24 and 8B `st_rdev` at 40, whereas aarch64 puts 4B `st_mode`
/// at 16, 4B `st_nlink` at 20 and 8B `st_rdev` at 32.
pub fn linux_stat_layout(arch: CpuArch) -> StatLayout {
    match arch {
        CpuArch::X86_64 => StatLayout {
            dev_mask: 0xffffffffffffffff,
            rdev_at: 5,
            rdev_mask: 0xffffffffffffffff,
            mode_at: 3,
            mode_shift: 0,
            nlink_at: 2,
            nlink_shift: 0,
            nlink_mask: 0xffffffffffffffff,
            size_at: 6,
            blocks_at: 8,
            atime_at: 9,
            mtime_at: 11,
            ctime_at: 13,
            ino_at: 1,
            uid_at: 3,
            uid_shift: 32,
            gid_at: 4,
            gid_shift: 0,
            flags_at: 0,
            flags_shift: 0,
            birth_at: None,
        },
        CpuArch::Aarch64 => StatLayout {
            dev_mask: 0xffffffffffffffff,
            rdev_at: 4,
            rdev_mask: 0xffffffffffffffff,
            mode_at: 2,
            mode_shift: 0,
            nlink_at: 2,
            nlink_shift: 32,
            nlink_mask: 0xffffffff,
            size_at: 6,
            blocks_at: 8,
            atime_at: 9,
            mtime_at: 11,
            ctime_at: 13,
            ino_at: 1,
            uid_at: 3,
            uid_shift: 0,
            gid_at: 3,
            gid_shift: 32,
            flags_at: 0,
            flags_shift: 0,
            birth_at: None,
        },
    }
}

// std/sys/pal/win/paths.blood
/// Appends `s[start..]` + trailing `0u16` to `out`, rewriting `'/'` to `'\\'` when `rewrite_slash`.
pub(crate) fn win_push_utf8_into_vec(
    s: &str,
    start: u64,
    rewrite_slash: bool,
    out: &mut Vec<u16>,
) -> u64 {
    let n: u64 = s.len() as u64;
    {
        let mut i: u64 = start;
        loop {
            if i >= n {
                break;
            }
            let b: u8 = s.as_bytes()[i as usize];
            if b < 128 {
                out.push(if rewrite_slash && b == b'/' {
                    92
                } else {
                    b as u16
                });
                {
                    i = i + 1;
                    continue;
                };
            } else {
                let (cp, step): (u32, u64) = rt::sys::utf8_step_at(s, i);
                if cp <= 0xFFFF {
                    out.push(cp as u16);
                } else {
                    let (hi, lo) = rt::sys::win_surrogate_pair(cp);
                    out.push(hi);
                    out.push(lo);
                }
                {
                    i = i + step;
                    continue;
                };
            }
        }
    }
    let len_no_nul: u64 = out.len() as u64;
    out.push(0);
    len_no_nul
}

// std/sys/process.blood
/// Locates executable `prog` under `flavor` using `std.sys.Env` and `std.sys.Fs`:
/// - On Windows, delegates to the single shared [[win_resolve_in_fs]] resolver (same rules as
///   `SystemProcess.run_status`: strict `.exe`/`.com` allowlist under [[WhichMode.BinaryOnly]], zero CWD
///   hijacking, zero NTFS ADS bypasses).
/// - On POSIX, searches absolute `PATH` directories (or checks `prog` directly when it contains
///   `'/'`), follows symlinks, and enforces execute permission bits (`0o111`).
pub fn which_for(flavor: PathFlavor, prog: &str, mode: WhichMode) -> Option<Str> {
    if prog.is_empty() || rt::text::find_byte_in(prog, 0, prog.len() as u64, 0) < prog.len() as u64
    {
        return None;
    }
    match flavor {
        PathFlavor::Posix => {
            if rt::text::find_byte_in(prog, 0, prog.len() as u64, 47) < prog.len() as u64 {
                return if rt::which_posix_is_executable(prog) {
                    Some(rt::owned(&prog))
                } else {
                    None
                };
            }
            let path_raw: Str = rt::which_env_nonempty("PATH").unwrap_or_default();
            let dirs: Vec<Str> = rt::path::split_paths_in(PathFlavor::Posix, &path_raw);
            for i in 0u64..dirs.len() as u64 {
                let dir = &dirs[i as usize];
                if !rt::path::is_abs_in(PathFlavor::Posix, dir) {
                    continue;
                }
                let cand: Str = rt::path::join_in(PathFlavor::Posix, dir, prog);
                if rt::which_posix_is_executable(&cand) {
                    return Some(cand);
                }
            }
            None
        }
        PathFlavor::Windows => {
            let pathext_raw: Str = match rt::which_env_nonempty("PATHEXT") {
                Some(value) => value,
                None => rt::which_env_nonempty("PathExt").unwrap_or_default(),
            };
            let path_raw: Str = match rt::which_env_nonempty("PATH") {
                Some(value) => value,
                None => rt::which_env_nonempty("Path").unwrap_or_default(),
            };
            match rt::win_resolve_in_fs(prog, "", &path_raw, &pathext_raw, mode) {
                WinResolveHit::Found(path) => Some(path),
                WinResolveHit::Rejected | WinResolveHit::NotFound => None,
            }
        }
    }
}

// std/sys/pal/win/net.blood
/// Uncounted Winsock error table shared by [[std.sys.wsa_err_to_errno]],
/// `std.rt.win32_error_to_errno`, and the `std.rt` waker.
pub fn wsa_err_to_errno(wsa: i32) -> i32 {
    match wsa {
        8 => libc::ENOMEM,
        10004 => libc::EINTR,
        10009 => libc::EBADF,
        10013 => libc::EACCES,
        10014 | 10022 => libc::EINVAL,
        10024 => libc::EMFILE,
        10035 => libc::EAGAIN,
        10036 => libc::EINPROGRESS,
        10037 => libc::EALREADY,
        10038 => libc::ENOTSOCK,
        10040 => libc::EMSGSIZE,
        10041 => libc::EPROTOTYPE,
        10042 => libc::ENOPROTOOPT,
        10043 => libc::EPROTONOSUPPORT,
        10044 | 10045 | 10091 | 10092 | 10093 => libc::ENOTSUP,
        10047 => libc::EAFNOSUPPORT,
        10048 => libc::EADDRINUSE,
        10049 => libc::EADDRNOTAVAIL,
        10050 | 10051 => libc::ENETUNREACH,
        10053 => libc::ECONNABORTED,
        10054 => libc::ECONNRESET,
        10055 => libc::ENOBUFS,
        10056 => libc::EISCONN,
        10057 => libc::ENOTCONN,
        10058 | 10101 => libc::EPIPE,
        10060 => libc::ETIMEDOUT,
        10061 => libc::ECONNREFUSED,
        10064 | 10065 => libc::EHOSTUNREACH,
        _ => libc::EIO,
    }
}

// std/sys/process/capture/drain.blood
/// Decodes `bytes` as UTF-8, replacing each maximal ill-formed subsequence with U+FFFD.
pub fn decode_utf8_lossy(bytes: &Vec<u8>) -> Str {
    rt::text::from_utf8_lossy(bytes)
}

// std/sys/signals/posix.blood
/// Decrements refcounts for every bit in `bumped` (under the signal table lock). On `1 -> 0`,
/// probes the current disposition first and restores the saved Darwin `sigaction`
/// (`sa_handler`, `sa_mask`, `sa_flags`) only if our `SIG_IGN` (mask 0, flags 0) is still
/// installed, preserving any custom handler the application installed mid-window.
pub(crate) fn darwin_release_locked(tbl: u64, bumped: u8) {
    if !cfg!(target_os = "macos") {
        return;
    }
    for i in 0..rt::sys::WATCHED_BITS {
        if (bumped & (1u64 << i) as u8) != 0 {
            let c: u32 = rt::sys::sig_count_get(tbl, i);
            if c > 0 {
                rt::sys::sig_count_set(tbl, i, c - 1);
                if c == 1 {
                    let num: i32 = rt::sys::signal_number_at(i);
                    let mut cur: DarwinSigaction = DarwinSigaction {
                        handler: 0,
                        mask: 0,
                        flags: 0,
                    };
                    if rt::sys::darwin_sigaction_retry(num, None, &mut cur) == 0
                        && cur.handler == rt::os::SIG_IGN
                        && cur.mask == 0
                        && cur.flags == 0
                    {
                        let restore: DarwinSigaction = rt::sys::sig_saved_darwin_get(tbl, i);
                        let mut dummy: DarwinSigaction = DarwinSigaction {
                            handler: 0,
                            mask: 0,
                            flags: 0,
                        };
                        let _ = rt::sys::darwin_sigaction_retry(num, Some(restore), &mut dummy);
                    }
                }
            }
        }
    }
}

// std/sys/signals/posix.blood
/// Retries `kqueue()` across `EINTR`.
pub(crate) fn darwin_kqueue_retry() -> Result<i32, IoError> {
    if !cfg!(target_os = "macos") {
        return Err(rt::sys::io_of(libc::ENOSYS, ""));
    }
    Ok(loop {
        let got: Option<i32> = match 'try_2: {
            Ok(Some(match rt::raw::os::kqueue_sys::kqueue() {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            }))
        } {
            Ok(v) => v,
            Err(Errno { code }) => {
                if code == libc::EINTR {
                    None
                } else {
                    return Err(rt::sys::io_of(code, ""));
                }
            }
        };
        if let Some(value) = got {
            break value;
        }
    })
}

// std/sys/signals/posix.blood
/// Registers one `EVFILT_SIGNAL` knote on `kq`, retrying `EINTR` and answering `0` or an errno.
pub(crate) fn darwin_register_signal_retry(kq: i32, num: i32) -> i32 {
    if !cfg!(target_os = "macos") {
        return libc::ENOSYS;
    }
    let mut receipt: Kevent64 = rt::Kevent64::zero();
    loop {
        let got: Option<i32> = match 'try_2: {
            let _ = match rt::raw::os::kqueue_sys::kevent64_one(
                kq,
                rt::Kevent64::change(
                    num as u64,
                    rt::os::EVFILT_SIGNAL,
                    rt::os::EV_ADD | rt::os::EV_CLEAR,
                    0,
                ),
                1,
                &mut receipt,
                1,
                rt::os::KEVENT_FLAG_ERROR_EVENTS,
                None,
            ) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            let err: i32 = if (receipt.flags & rt::os::EV_ERROR) != 0 && receipt.data != 0 {
                receipt.data as i32
            } else {
                0
            };
            Ok(Some(err))
        } {
            Ok(v) => v,
            Err(Errno { code }) => {
                if code == libc::EINTR {
                    None
                } else {
                    Some(code)
                }
            }
        };
        if let Some(value) = got {
            break value;
        }
    }
}

// std/sys/signals/posix.blood
/// Retries `fcntl(fd, F_SETFD, FD_CLOEXEC)` across `EINTR`.
pub(crate) fn set_cloexec_retry(fd: i32) -> i32 {
    match 'try_1: {
        match rt::sys::close_on_exec(fd) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(0)
    } {
        Ok(v) => v,
        Err(Errno { code }) => code,
    }
}

// std/sys/signals.blood
pub(crate) fn sig_count_set(tbl: u64, idx: u64, val: u32) {
    rt::rt::atomic_store_at::<u32>(
        tbl + rt::sys::SIG_TBL_COUNTS + (idx * 4),
        val,
        rt::sync::Ordering::Relaxed,
    );
}

// std/sys/signals.blood
pub(crate) fn sig_saved_darwin_set(tbl: u64, idx: u64, act: DarwinSigaction) {
    rt::rt::atomic_store_at::<u64>(
        tbl + rt::sys::SIG_TBL_SAVED_HANDLER + (idx * 8),
        act.handler,
        rt::sync::Ordering::Relaxed,
    );
    rt::rt::atomic_store_at::<u32>(
        tbl + rt::sys::SIG_TBL_SAVED_MASK + (idx * 4),
        act.mask,
        rt::sync::Ordering::Relaxed,
    );
    rt::rt::atomic_store_at::<i32>(
        tbl + rt::sys::SIG_TBL_SAVED_FLAGS + (idx * 4),
        act.flags,
        rt::sync::Ordering::Relaxed,
    );
}

// std/sys/signals.blood
/// The watched signals in `signals` as one mask, deduplicated: a signal named twice is watched
/// once, because the kernel keeps one registration per signal either way.
pub(crate) fn signal_mask_of(signals: &Vec<Signal>) -> u8 {
    let mut mask: u8 = 0;
    for i in 0..signals.len() as u64 {
        mask = mask | rt::Signal::mask_bit(signals[i as usize]);
    }
    mask
}

// std/sys/signals.blood
pub(crate) fn linux_live_watchers_dec(tbl: u64) {
    let c: u32 = rt::sys::linux_live_watchers_get(tbl);
    if c > 0 {
        rt::sys::linux_live_watchers_set(tbl, c - 1);
    }
}

// std/sys/signals/linux_tid.blood
/// Sets every bit in `add` on `at`'s `deferred_unblock` mask, bumping `linux_deferred_slots` on
/// the `0 -> non-zero` transition. Ignored once the thread-exit destructor marked `at` exited.
pub(crate) fn linux_tid_add_deferred_at(tbl: u64, at: u64, add: u8) {
    if rt::sys::linux_tid_slot_exited_get(at) {
        return;
    }
    let prev: u8 = rt::sys::linux_tid_slot_deferred_get(at);
    let next: u8 = prev | add;
    if next == prev {
        return;
    }
    rt::sys::linux_tid_slot_deferred_set(at, next);
    if prev == 0 {
        rt::sys::linux_deferred_slots_inc(tbl);
    }
}

// std/sys/signals/linux_tid.blood
/// Decrements `at`'s counts and `linux_counts` for every bit in `mask` without resetting `at`.
/// When `defer_due` is `true` (cross-thread close), even bits whose `linux_counts` hit zero are
/// routed into `at`'s `deferred_unblock` mask (skipped if `exited`) instead of returned in `due`.
pub(crate) fn linux_tid_release_at(tbl: u64, at: u64, mask: u8, defer_due: bool) -> u8 {
    let prior: u64 = rt::sys::linux_tid_slot_prior_get(at);
    let mut due: u8 = 0;
    let mut defer_bits: u8 = 0;
    for i in 0..rt::sys::WATCHED_BITS {
        let bit: u8 = (1u64 << i) as u8;
        if (mask & bit) != 0 {
            let c: u32 = rt::sys::linux_tid_slot_count_get(at, i);
            if c > 0 {
                rt::sys::linux_tid_slot_count_set(at, i, c - 1);
                let g: u32 = rt::sys::linux_sig_count_get(tbl, i);
                let next_g: u32 = if g > 0 { g - 1 } else { 0 };
                rt::sys::linux_sig_count_set(tbl, i, next_g);
                if c == 1 {
                    let sbit: u64 = 1u64 << (rt::sys::signal_number_at(i) - 1) as u64;
                    if (prior & sbit) == 0 {
                        if next_g == 0 && !defer_due {
                            due = due | bit;
                        } else {
                            defer_bits = defer_bits | bit;
                        }
                    }
                }
            }
        }
    }
    if defer_bits != 0 {
        rt::sys::linux_tid_add_deferred_at(tbl, at, defer_bits);
    }
    due
}

// std/sys/signals/posix.blood
/// Unblocks `num` on this thread without running a handler: `SIG_IGN` is installed across
/// `SIG_UNBLOCK`, so a delivery already pending is discarded rather than taking the process down,
/// and the exact prior disposition is put back (zero temp fd, immune to `EMFILE`/`ENOMEM`, no
/// `EAGAIN` -> `SIG_UNBLOCK` race). Returns `true` only when both `sigaction` and `SIG_UNBLOCK`
/// succeed; a refused `sigaction` or `sigprocmask` returns `false` (still restoring `saved`).
pub(crate) fn linux_unblock_quiet(num: i32) -> bool {
    if !cfg!(target_os = "linux") {
        return false;
    }
    let sbit: u64 = 1u64 << (num - 1) as u64;
    let ign: LinuxSigaction = LinuxSigaction {
        handler: rt::os::SIG_IGN,
        mask: [0u64; 16],
        flags: 0,
        pad: 0,
        restorer: 0,
    };
    let mut saved: LinuxSigaction = LinuxSigaction {
        handler: 0,
        mask: [0u64; 16],
        flags: 0,
        pad: 0,
        restorer: 0,
    };
    if rt::sys::linux_sigaction_retry(num, Some(ign), &mut saved) != 0 {
        return false;
    }
    let mut set: SigSet = SigSet { words: [0u64; 16] };
    set.words[0] = sbit;
    let mut was: SigSet = SigSet { words: [0u64; 16] };
    let rc: i32 = rt::raw::sys::proc_sys::sigmask(rt::os::SIG_UNBLOCK, &mut set, &mut was);
    let mut dummy: LinuxSigaction = LinuxSigaction {
        handler: 0,
        mask: [0u64; 16],
        flags: 0,
        pad: 0,
        restorer: 0,
    };
    let _ = rt::sys::linux_sigaction_retry(num, Some(saved), &mut dummy);
    rc == 0
}

// std/sys/signals.blood
pub(crate) fn linux_live_watchers_inc(tbl: u64) {
    rt::sys::linux_live_watchers_set(tbl, rt::sys::linux_live_watchers_get(tbl) + 1);
}

// std/sys/signals/posix.blood
/// Retries `signalfd(-1, set, SFD_NONBLOCK_CLOEXEC)` across `EINTR`.
pub(crate) fn linux_signalfd_retry(set: SigSet) -> Result<i32, Errno> {
    if !cfg!(target_os = "linux") {
        return Err(Errno { code: libc::ENOSYS });
    }
    Ok(loop {
        let got: Option<i32> = match 'try_2: {
            Ok(Some(
                match rt::raw::os::epoll_sys::signalfd(-1, set, rt::os::SFD_NONBLOCK_CLOEXEC) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                },
            ))
        } {
            Ok(v) => v,
            Err(Errno { code }) => {
                if code == libc::EINTR {
                    None
                } else {
                    return Err(Errno { code });
                }
            }
        };
        if let Some(value) = got {
            break value;
        }
    })
}

// std/sys/signals/linux_tid.blood
/// Returns the calling Linux thread's monotonic non-zero generation ID, assigning and binding one
/// with `linux_sig_tls_dtor` on first call. Must be called outside `sig_table_lock`.
pub(crate) fn linux_tid_assign(tbl: u64) -> Result<u64, Errno> {
    if cfg!(target_os = "linux") {
        let key: u32 = rt::sys::linux_tls_key_ensure(tbl)?;
        let existing: u64 =
            rt::sys::linux_tls_val_raw(rt::raw::sys::linux_sig_pthread::getspecific(key));
        if existing != 0 {
            return Ok(existing);
        }
        let id: u64 = rt::sys::linux_tid_seq_next(tbl)?;
        let rc: i32 =
            rt::raw::sys::linux_sig_pthread::setspecific(key, Some(LinuxSigTlsVal::Raw(id)));
        if rc != 0 {
            return Err(Errno { code: rc });
        }
        Ok(id)
    } else {
        Err(Errno { code: libc::ENOSYS })
    }
}

// std/sys/signals/linux_tid.blood
/// Records that `tid` opened a watcher for every bit in `mask`, counting the signals already in
/// `old_word` (its mask before this open blocked them) as its own `prior_blocked` on the `0 -> 1`
/// transition, so the close that drops the count to zero leaves a block the caller set itself
/// alone. A watcher for no signal records nothing and answers `true`: an empty watch list owns no
/// thread entry. Any other mask claims an entry, growing the overflow chain when it must.
pub(crate) fn linux_tid_retain(tbl: u64, tid: u64, mask: u8, old_word: u64) -> bool {
    if mask == 0 {
        return true;
    }
    let at: u64 = match rt::sys::linux_tid_slot_claim(tbl, tid) {
        Some(value) => value,
        None => return false,
    };
    let mut prior: u64 = rt::sys::linux_tid_slot_prior_get(at);
    let deferred: u8 = rt::sys::linux_tid_slot_deferred_get(at);
    let mut cleared: u8 = 0;
    for i in 0..rt::sys::WATCHED_BITS {
        let bit: u8 = (1u64 << i) as u8;
        if (mask & bit) != 0 {
            let c: u32 = rt::sys::linux_tid_slot_count_get(at, i);
            if c == 0 {
                let sbit: u64 = 1u64 << (rt::sys::signal_number_at(i) - 1) as u64;
                if (deferred & bit) != 0 {
                    // The blocked bit in `old_word` belongs to our own deferred unblock, not a
                    // pre-existing caller block: reclaim it without poisoning `prior_blocked`.
                    // The blocked bit in `old_word` belongs to our own deferred unblock, not a
                    // pre-existing caller block: reclaim it without poisoning `prior_blocked`.
                    prior = prior & (!sbit);
                    cleared = cleared | bit;
                } else if (old_word & sbit) != 0 {
                    prior = prior | sbit;
                } else {
                    prior = prior & (!sbit);
                }
            }
            rt::sys::linux_tid_slot_count_set(at, i, c + 1);
            rt::sys::linux_sig_count_set(tbl, i, rt::sys::linux_sig_count_get(tbl, i) + 1);
        }
    }
    rt::sys::linux_tid_slot_prior_set(at, prior);
    if cleared != 0 {
        rt::sys::linux_tid_clear_deferred_at(tbl, at, cleared);
    }
    true
}

// std/sys/poll/backend.blood
/// `timeout_ns` as the `timespec` `kevent64` and `epoll_pwait2` count: whole seconds and the
/// nanoseconds after, capped at `2^31 - 1` seconds (about 68 years) because Darwin's `kevent64`
/// fails `EINVAL` on a longer one, as `poll_timeout_ms` caps its milliseconds.
pub fn poll_timespec(timeout_ns: Option<u64>) -> Option<Timespec> {
    match timeout_ns {
        None => None,
        Some(ns) => {
            let sec: u64 = ns / 1000000000;
            let ts: Timespec = if sec > 2147483647 {
                Timespec {
                    sec: 2147483647,
                    nsec: 999999999,
                }
            } else {
                Timespec {
                    sec: sec as i64,
                    nsec: (ns % 1000000000) as i64,
                }
            };
            Some(ts)
        }
    }
}

// std/sys/signals/posix.blood
#[inline]
pub(crate) fn signal_wait_sliced(
    timeout_ns: Option<u64>,
    mut wait_step: impl FnMut(Option<u64>) -> Result<SignalWaitStep, IoError>,
) -> Result<Option<Signal>, IoError> {
    let blocks: bool = match timeout_ns {
        Some(ns) => ns != 0,
        None => true,
    };
    let tok: BlockToken = if blocks {
        rt::rt::enter_blocking(rt::rt::BlockKind::Syscall)
    } else {
        rt::rt::block_token_none()
    };
    let end_1__ = {
        let start: u64 = now_ns();
        Ok({
            let mut credited: u64 = 0;
            loop {
                let (step, slice) = rt::sys::signal_wait_step(
                    blocks,
                    rt::sys::signal_wait_left(timeout_ns, start, credited),
                );
                match wait_step(step)? {
                    SignalWaitStep::Done(value) => break value,
                    SignalWaitStep::Retry => {}
                }
                if slice == 0 {
                    break None;
                }
                let now_credited: u64 = credited + slice;
                if rt::sys::signal_wait_expired(timeout_ns, start, now_credited) {
                    break None;
                }
                rt::rt::pool_block_hint();
                {
                    credited = now_credited;
                    continue;
                };
            }
        })
    };
    rt::rt::exit_blocking(tok);
    end_1__
}

// std/sys/signals/test_layer.blood
/// Where watcher `id` sits in `st`, or `None` when no live slot has `id`.
pub(crate) fn signals_test_slot_at(st: &SignalsTestState, id: u64) -> Option<u64> {
    for i in 0..st.slots.len() as u64 {
        if st.slots[i as usize].id == id {
            return Some(i);
        }
    }
    None
}

// std/sys/signals.blood
/// Private tape-only constructor (`id >= 1`, `fd = None`), sealed to this file so external code
/// can never forge an OS `SignalWatcher` (`mock_id == 0`) or wrap an arbitrary descriptor.
pub(crate) fn mock_signal_watcher(id: u64, mask: u8) -> SignalWatcher {
    assert!(id >= 1);
    SignalWatcher {
        fd: None,
        mask,
        mock_id: id,
        owner_tid: 0,
        win_cursor: 0,
    }
}

// std/sys/host.blood
/// The `nodename` `uname(2)` wrote into `name`: its second field, at byte 65 on Linux (six
/// 65-byte fields) and byte 256 on Darwin (five 256-byte ones), up to its first NUL. Not UTF-8
/// fails `Malformed`.
pub fn uts_nodename(name: UtsName) -> Result<Str, Malformed> {
    let width: u64 = if cfg!(target_os = "linux") { 65 } else { 256 };
    let n: u64 = 'find_1: {
        for i in 0u64..width {
            if name.bytes[(width + i) as usize] == 0 {
                break 'find_1 i;
            }
        }
        width
    };
    {
        let buf = &mut rt::filled::<u8>(0, n)[..];
        for i in 0u64..n {
            buf[i as usize] = name.bytes[(width + i) as usize];
        }
        bytes_to_str(buf)
    }
}

// std/sys/fs.blood
/// Converts `t` to a POSIX `timespec`, using floor division for pre-1970 timestamps so
/// `0 <= nsec < 1_000_000_000` (never colliding with `UTIME_NOW` / `UTIME_OMIT`) across all
/// `i64` nanosecond values including `i64.MIN`.
pub fn file_time_to_timespec(t: FileTime) -> Timespec {
    match t {
        FileTime::Omit => Timespec {
            sec: 0,
            nsec: rt::os::UTIME_OMIT,
        },
        FileTime::Now => Timespec {
            sec: 0,
            nsec: rt::os::UTIME_NOW,
        },
        FileTime::At(value) => {
            let q: i64 = value.ns / 1_000_000_000;
            let r: i64 = value.ns % 1_000_000_000;
            if r < 0 {
                Timespec {
                    sec: q - 1,
                    nsec: r + 1_000_000_000,
                }
            } else {
                Timespec { sec: q, nsec: r }
            }
        }
    }
}

// std/sys/process.blood
/// Default maximum bytes captured per child stream (`stdout` and `stderr` independently: 128 MiB
/// each), large enough for legitimate compiler/benchmark outputs while stopping runaway children
/// (e.g. `yes`) from exhausting host RAM. Exceeding this fails `IoError` with `EFBIG` (27).
pub const MAX_CAPTURE_BYTES: u64 = 134217728;

// std/rt/linux_sigaction.blood
/// [[linux_sigaction_errno]] under the name `std.sys` files can reach.
pub(crate) fn linux_sigaction_errno(
    signo: i32,
    act: Option<LinuxSigaction>,
    old: &mut LinuxSigaction,
) -> i32 {
    rt::rt::linux_sigaction_errno(signo, act, old)
}

// std/sys/signals.blood
pub const SIG_TBL_ALIGN: u64 = 8;

// std/sys/signals.blood
pub const SIG_TBL_BYTES: u64 =
    rt::sys::SIG_TBL_WIN_CONSOLE_OUT + rt::sys::SIG_TBL_WIN_CONSOLE_OUT_BYTES;

// std/sys/signals.blood
pub const SIG_TBL_WORDS: u64 = rt::sys::SIG_TBL_BYTES / 8;

// std/sys/signals.blood
pub(crate) fn sig_check_live(ok: bool) {
    assert!(ok);
}

// std/sys/signals.blood
pub const SIG_TBL_LOCK: u64 = 0;

// std/sys/signals.blood
/// Acquires a 3-state futex mutex stored at `lock_a`.
pub(crate) fn sig_futex_lock(lock_a: u64) {
    let (_, won): (u32, bool) = rt::rt::atomic_cas_at::<u32>(
        lock_a,
        0,
        1,
        rt::sync::Ordering::Acquire,
        rt::sync::Ordering::Relaxed,
    );
    if won {
        return;
    }
    loop {
        let cur: u32 = rt::rt::atomic_load_at::<u32>(lock_a, rt::sync::Ordering::Relaxed);
        if cur == 0 {
            let (_, ok): (u32, bool) = rt::rt::atomic_cas_at::<u32>(
                lock_a,
                0,
                2,
                rt::sync::Ordering::Acquire,
                rt::sync::Ordering::Relaxed,
            );
            if ok {
                break;
            }
        } else {
            if cur == 1 {
                let _ = rt::rt::atomic_cas_at::<u32>(
                    lock_a,
                    1,
                    2,
                    rt::sync::Ordering::Relaxed,
                    rt::sync::Ordering::Relaxed,
                );
            }
            rt::rt::park_u32(lock_a, 2);
        }
    }
}

// std/sys/signals.blood
/// Releases a 3-state futex mutex stored at `lock_a` and wakes one waiter if contended.
pub(crate) fn sig_futex_unlock(lock_a: u64) {
    let prev: u32 = rt::rt::atomic_swap_at::<u32>(lock_a, 0, rt::sync::Ordering::Release);
    if prev == 2 {
        rt::rt::wake_one_u32(lock_a);
    }
}

// std/sys/signals.blood
pub const SIG_TBL_SIGPIPE_COUNT: u64 = rt::sys::SIG_TBL_SIGPIPE + 0;

// std/sys/signals.blood
pub const SIG_TBL_SIGPIPE_OWNED: u64 = rt::sys::SIG_TBL_SIGPIPE + 4;

// std/sys/signals.blood
pub const SIG_TBL_SIGPIPE_DARWIN_MASK: u64 = rt::sys::SIG_TBL_SIGPIPE + 20;

// std/sys/signals.blood
pub const SIG_TBL_SIGPIPE_FLAGS: u64 = rt::sys::SIG_TBL_SIGPIPE + 16;

// std/sys/signals.blood
pub const SIG_TBL_SIGPIPE_HANDLER: u64 = rt::sys::SIG_TBL_SIGPIPE + 8;

// std/sys/signals.blood
pub const SIG_TBL_SIGPIPE_LINUX_MASK: u64 = rt::sys::SIG_TBL_SIGPIPE + 32;

// std/sys/signals.blood
pub const SIG_TBL_SIGPIPE_RESTORER: u64 = rt::sys::SIG_TBL_SIGPIPE + 24;

// std/sys/signals.blood
/// Linux watchers open for watched signal `idx` across every thread, under the signal table lock.
pub(crate) fn linux_sig_count_get(tbl: u64, idx: u64) -> u32 {
    rt::rt::atomic_load_at::<u32>(
        tbl + rt::sys::SIG_TBL_LINUX_COUNTS + (idx * 4),
        rt::sync::Ordering::Relaxed,
    )
}

// std/sys/signals.blood
/// How many Linux thread entries one run holds: the inline run in the table header, and the same
/// number again in every overflow slab.
pub const LINUX_TID_SLOTS: u64 = 64;

// std/sys/signals/linux_tid.blood
/// One thread entry's contribution to a spawn snapshot: `(any_unblock, own_has, own_unblock)`, the
/// bits the entry's watchers installed, then those same bits as `has`/`unblock` only when the entry
/// belongs to `tid` itself. A free entry (`tid == 0`) contributes nothing.
pub(crate) fn linux_slot_spawn_bits(at: u64, tid: u64) -> (u64, u64, u64) {
    let slot_tid: u64 = rt::sys::linux_tid_slot_tid_get(at);
    if slot_tid == 0 {
        return (0, 0, 0);
    }
    let (has, unblock) = rt::sys::linux_slot_watch_bits(at);
    if tid != 0 && slot_tid == tid {
        (unblock, has, unblock)
    } else {
        (unblock, 0, 0)
    }
}

// std/sys/signals/linux_tid.blood
pub(crate) fn linux_tid_overflow_head(tbl: u64) -> u64 {
    rt::rt::atomic_load_at::<u64>(
        tbl + rt::sys::SIG_TBL_LINUX_OVERFLOW_HEAD,
        rt::sync::Ordering::Relaxed,
    )
}

// std/sys/signals/linux_tid.blood
pub(crate) fn linux_tid_slab_next_get(slab: u64) -> u64 {
    rt::rt::atomic_load_at::<u64>(
        slab + rt::sys::LINUX_TID_SLAB_NEXT,
        rt::sync::Ordering::Relaxed,
    )
}

// std/sys/signals/linux_tid.blood
/// Where overflow slab `slab`'s thread entry `slot` starts.
pub(crate) fn linux_tid_slab_slot_at(slab: u64, slot: u64) -> u64 {
    slab + rt::sys::LINUX_TID_SLAB_SLOTS + (slot * rt::sys::LINUX_TID_SLOT_BYTES)
}

// std/sys/signals/linux_tid.blood
/// Where inline thread entry `slot` starts. Every field below is read and written only while
/// [[std.sys.WatchedSpawn.hold]]'s lock (or `linux_open`/`linux_close`, which take it) is held.
pub(crate) fn sig_linux_slot_at(tbl: u64, slot: u64) -> u64 {
    tbl + rt::sys::SIG_TBL_LINUX_THREADS + (slot * rt::sys::LINUX_TID_SLOT_BYTES)
}

// std/sys/signals.blood
pub const LINUX_TLS_KEY_READY: u32 = 2;

// std/sys/signals.blood
pub const SIG_TBL_LINUX_TLS_KEY: u64 = 176;

// std/sys/signals.blood
pub const SIG_TBL_LINUX_TLS_KEY_STATE: u64 = 180;

// std/sys/signals/linux_tid.blood
pub(crate) fn linux_tls_val_raw(v: Option<LinuxSigTlsVal>) -> u64 {
    match v {
        Some(value) => match value {
            LinuxSigTlsVal::Raw(addr) => addr,
        },
        None => 0,
    }
}

// std/sys/signals.blood
pub const SIG_TBL_COUNTS: u64 = 8;

// std/sys/signals.blood
pub const SIG_TBL_SAVED_FLAGS: u64 = 104;

// std/sys/signals.blood
pub const SIG_TBL_SAVED_HANDLER: u64 = 32;

// std/sys/signals.blood
pub const SIG_TBL_SAVED_MASK: u64 = 80;

// std/sys/signals.blood
/// Every watched signal, in mask-bit order: bit `i` of a watcher mask is `WATCHED_SIGNALS[i]`,
/// so `mask_bit`, the number lookup and the `open`/`close` walks all read this one table.
pub const WATCHED_SIGNALS: [Signal; 6] = [
    Signal::Int,
    Signal::Term,
    Signal::Hup,
    Signal::Quit,
    Signal::Usr1,
    Signal::Usr2,
];

// std/sys/signals.blood
pub const SIG_TBL_LINUX_DEFERRED_SLOTS: u64 = 132;

// std/sys/signals.blood
pub const SIG_TBL_LINUX_LIVE: u64 = 128;

// std/sys/signals.blood
pub(crate) fn linux_deferred_slots_dec(tbl: u64) {
    let c: u32 = rt::sys::linux_deferred_slots_get(tbl);
    if c > 0 {
        rt::sys::linux_deferred_slots_set(tbl, c - 1);
    }
}

// std/sys/signals/linux_tid.blood
pub(crate) fn linux_tid_slot_deferred_set(at: u64, val: u8) {
    rt::rt::atomic_store_at::<u32>(
        at + rt::sys::LINUX_TID_SLOT_DEFERRED,
        val as u32,
        rt::sync::Ordering::Relaxed,
    );
}

// std/sys/signals.blood
pub const LINUX_TID_SLOT_DEFERRED: u64 = 40;

// std/sys/signals.blood
pub const LINUX_TID_SLOT_EXITED: u64 = 44;

// std/sys/signals/linux_tid.blood
/// Scans the inline run and then every overflow slab along `LINUX_TID_SLAB_NEXT` for the first
/// thread entry whose `tid` equals `wanted` (`0` finds a free slot).
pub(crate) fn linux_tid_slot_scan(tbl: u64, wanted: u64) -> Option<u64> {
    for slot in 0..rt::sys::LINUX_TID_SLOTS {
        let at: u64 = rt::sys::sig_linux_slot_at(tbl, slot);
        if rt::sys::linux_tid_slot_tid_get(at) == wanted {
            return Some(at);
        }
    }
    let mut slab: u64 = rt::sys::linux_tid_overflow_head(tbl);
    while slab != 0 {
        for slot in 0..rt::sys::LINUX_TID_SLOTS {
            let at: u64 = rt::sys::linux_tid_slab_slot_at(slab, slot);
            if rt::sys::linux_tid_slot_tid_get(at) == wanted {
                return Some(at);
            }
        }
        slab = rt::sys::linux_tid_slab_next_get(slab);
    }
    None
}

// std/sys/signals/linux_tid.blood
pub(crate) fn linux_tid_slot_count_get(at: u64, idx: u64) -> u32 {
    rt::rt::atomic_load_at::<u32>(
        at + rt::sys::LINUX_TID_SLOT_COUNTS + (idx * 4),
        rt::sync::Ordering::Relaxed,
    )
}

// std/sys/signals/linux_tid.blood
/// Clears `at` back to a free entry: no thread, no pre-open block, no counts, no deferred bits,
/// and `exited` cleared, whatever a slot released by an older thread left behind.
pub(crate) fn linux_tid_slot_reset(at: u64) {
    rt::sys::linux_tid_slot_prior_set(at, 0);
    rt::sys::linux_tid_slot_deferred_set(at, 0);
    rt::sys::linux_tid_slot_exited_set(at, false);
    for i in 0..rt::sys::WATCHED_BITS {
        rt::sys::linux_tid_slot_count_set(at, i, 0);
    }
    rt::sys::linux_tid_slot_tid_set(at, 0);
}

// std/sys/process.blood
/// `waitid`'s `idtype` values (`P_ALL`, `P_PID`, `P_PGID`), identical on Linux and Darwin.
pub const P_ALL: i32 = 0;

// std/sys/process.blood
pub const P_PGID: i32 = 2;

// std/sys/process.blood
/// `waitid`'s flag selecting children that have terminated (`0x0000_0004` on Linux and Darwin).
pub const WEXITED: i32 = 4;

// std/sys/process.blood
/// `waitid`'s flag keeping a reported child waitable (unreaped) so its PID/PGID stays pinned
/// until a subsequent `waitpid` (`0x0100_0000` on Linux, `0x0000_0020` on Darwin).
pub const WNOWAIT: i32 = if cfg!(target_os = "linux") {
    16777216
} else {
    32
};

// std/sys/process.blood
/// Decodes `info` filled by [[std.sys.ProcSys.waitid]] for `WEXITED` using the Linux
/// (`linux == true`) or Darwin (`linux == false`) `siginfo_t` layout. Returns `None` when
/// `si_pid <= 0` (no waitable child changed state under `WNOHANG` on a zero-initialized buffer).
/// Unlike `waitpid`, `waitid` places the raw exit status or signal number directly in `si_status`:
/// `CLD_EXITED` maps to `Exit.Code` (low 8 bits), `CLD_KILLED` and `CLD_DUMPED` map to
/// `Exit.Signal` when `1..=255`, and any other `si_code` or out-of-range signal maps to
/// `Exit.Unknown` (matching [[std.sys.wait_exit]]).
pub fn decode_waitid_siginfo(linux: bool, info: &WaitSigInfo) -> Option<WaitIdInfo> {
    let pid: i32 = if linux { info.word4 } else { info.word3 };
    if pid <= 0 {
        return None;
    }
    let raw_status: i32 = if linux { info.word6 } else { info.word5 };
    let exit: Exit = if info.code == rt::sys::CLD_EXITED {
        Exit::Code((raw_status & 255) as u8)
    } else if info.code == rt::sys::CLD_KILLED || info.code == rt::sys::CLD_DUMPED {
        if raw_status > 0 && raw_status <= 255 {
            Exit::Signal(raw_status as u8)
        } else {
            Exit::Unknown
        }
    } else {
        Exit::Unknown
    };
    Some(WaitIdInfo { pid, exit })
}

// std/sys/poll.blood
/// Readiness polling: register descriptors under a token, then wait for any of them. Events go
/// into the caller's own list, which `wait` clears and refills in place, so a loop that reserves
/// its list once never allocates again. Every layer is stateless: the queue is the caller's
/// [[std.sys.Poller]].
pub trait Poll: Send + Sync {
    /// A new, empty queue.
    fn open(&self) -> Result<Poller, IoError> {
        rt::service::undefined("std.sys.Poll.open")
    }
    /// Asks for `interest` on descriptor `fd` (`some_fd.raw`), its events tagged `token`.
    /// Registering a descriptor the queue already holds fails `Exists`. Callers holding a linear
    /// `std.os.Fd`, `std.os.DirFd`, or `std.os.BorrowedFd` should prefer [[std.sys.Poll.register_fd]].
    fn register(
        &self,
        p: &mut Poller,
        fd: i32,
        token: Token,
        interest: Interest,
    ) -> Result<(), IoError> {
        rt::service::undefined("std.sys.Poll.register")
    }
    /// Replaces what `fd`'s events report and ask for. Fails `NotFound` when `fd` is not registered.
    /// When [[std.sys.InterestFlag.Edge]] is set, modifying an existing registration rearms kept filters on Linux
    /// and macOS even if the token is unchanged (matching `epoll_ctl(EPOLL_CTL_MOD)`).
    fn modify(
        &self,
        p: &mut Poller,
        fd: i32,
        token: Token,
        interest: Interest,
    ) -> Result<(), IoError> {
        rt::service::undefined("std.sys.Poll.modify")
    }
    /// Stops watching `fd`. A descriptor that is not registered is not an error: the answer is the
    /// same either way, and a caller closing an fd it may or may not have registered says it once.
    /// Events a `wait` has already returned stay in its buffer, so skip a closed descriptor's.
    fn deregister(&self, p: &mut Poller, fd: i32) -> Result<(), IoError> {
        rt::service::undefined("std.sys.Poll.deregister")
    }
    /// Clears `out` at entry before validation (keeping its room), so `out` remains empty on error
    /// or timeout. Waits until at least one registered descriptor is ready or `timeout_ns` passes
    /// (`None` waits until one is), appends the ready events and answers how many. A signal that
    /// ends the wait early reports none (under [[std.sys.Poll.Live]], setting
    /// [[std.sys.Poller.was_interrupted]] until the next `wait` or `close`); call again.
    fn wait(
        &self,
        p: &mut Poller,
        out: &mut Vec<PollEvent>,
        timeout_ns: Option<u64>,
    ) -> Result<u64, IoError> {
        rt::service::undefined("std.sys.Poll.wait")
    }
    /// Closes the queue, releasing the kernel's descriptor, and leaves `p` spent: every later op
    /// on it fails `Invalid` rather than reaching a descriptor the process has since reused. A
    /// second close is a no-op, so a caller that unwinds twice does not fail on the way out.
    /// Registered descriptors are not closed.
    fn close(&self, p: &mut Poller) -> Result<(), IoError> {
        rt::service::undefined("std.sys.Poll.close")
    }
    /// Single-wait event-count threshold the active provider uses to judge whether `wait` may have
    /// left more ready descriptors behind. Defaults to [[std.sys.POLL_BATCH]] (64);
    /// [[std.sys.Poll.Live]] overrides this to `LINUX_POLL_BATCH` (512) on Linux.
    /// [[std.sys.Poll.Test]] drains every ready registration without a cap and inherits the 64
    /// default. Wrapper layers that forward `..` to an inner `Poll` and cap `wait` below the inner
    /// provider's batch size must also override `batch_capacity`.
    fn batch_capacity(&self) -> u64 {
        rt::sys::POLL_BATCH
    }
}
pub static POLL: rt::service::Service<dyn Poll> = rt::service::Service::new();

// std/sys/poll.blood
/// `Poller.fd` once `close` has taken the queue back. Every op refuses it, so a handle used
/// twice over after its close fails instead of writing to a descriptor the process has since
/// reused.
pub const CLOSED_QUEUE: i32 = -2;

// std/sys/poll/backend.blood
/// How many events one Linux `epoll` wait asks the kernel for (`EpollEvents512`, 2048 words: 3
/// words per event on x86_64 or 4 on arm64), keeping [[std.sys.POLL_BATCH]] at 64 for Darwin,
/// Windows, and shared callers.
pub const LINUX_POLL_BATCH: u64 = 512;

// std/sys/poll.blood
/// `Poller.fd` for a queue [[std.sys.Poll.Test]] answers: no kernel is behind it.
pub const MOCK_QUEUE: i32 = -1;

// std/sys/poll.blood
/// Clears `p`'s per-wait completion status (`interrupted` and `timed_out_ns`). Kept in `std.sys`
/// because the checker rejects direct writes to `Poller`'s `priv` fields from a `std.sync.*`
/// function (`sealed_field_write`).
#[inline]
pub(crate) fn poll_clear_wait_status(p: &mut Poller) {
    p.interrupted = false;
    p.timed_out_ns = None;
}

// std/sys/poll/backend.blood
/// The kernel's queue descriptor: `epoll_create1(EPOLL_CLOEXEC)` on Linux, `kqueue()` on Darwin,
/// retrying `EINTR` a few times.
pub(crate) fn poll_open_raw() -> Result<i32, IoError> {
    if cfg!(target_os = "linux") {
        Ok({
            let mut tries: u64 = 0;
            loop {
                let got: Option<i32> = match 'try_2: {
                    Ok(Some(
                        match rt::raw::os::epoll_sys::epoll_create1(rt::os::EPOLL_CLOEXEC) {
                            Ok(v) => v,
                            Err(e) => break 'try_2 Err(e),
                        },
                    ))
                } {
                    Ok(v) => v,
                    Err(Errno { code }) => {
                        if code == libc::EINTR && tries < 8 {
                            None
                        } else {
                            return Err(rt::sys::io_of(code, ""));
                        }
                    }
                };
                if let Some(value) = got {
                    break value;
                } else {
                    {
                        tries = tries + 1;
                        continue;
                    };
                }
            }
        })
    } else if cfg!(target_os = "macos") {
        Ok({
            let mut tries: u64 = 0;
            loop {
                let got: Option<i32> = match 'try_4: {
                    Ok(Some(
                        match rt::keep_out_of_child(match rt::raw::os::kqueue_sys::kqueue() {
                            Ok(v) => v,
                            Err(e) => break 'try_4 Err(e),
                        }) {
                            Ok(v) => v,
                            Err(e) => break 'try_4 Err(e),
                        },
                    ))
                } {
                    Ok(v) => v,
                    Err(Errno { code }) => {
                        if code == libc::EINTR && tries < 8 {
                            None
                        } else {
                            return Err(rt::sys::io_of(code, ""));
                        }
                    }
                };
                if let Some(value) = got {
                    break value;
                } else {
                    {
                        tries = tries + 1;
                        continue;
                    };
                }
            }
        })
    } else {
        Err(rt::sys::io_of(libc::ENOSYS, ""))
    }
}

// std/sys/poll/backend.blood
/// A fresh queue over kernel descriptor `fd`, with the `epoll` shape of the host CPU it recorded
/// at `open`: `std.os.epoll_layout` answers it from the kernel's `machine` field.
pub(crate) fn poller_of(fd: i32) -> Poller {
    let shape: EpollShape = if cfg!(target_os = "linux") {
        let layout: EpollLayout = rt::os::epoll_layout(rt::os::host_cpu());
        EpollShape {
            stride: layout.stride as u8,
            data_word: layout.data_at as u8,
        }
    } else {
        EpollShape {
            stride: 0,
            data_word: 0,
        }
    };
    Poller {
        fd,
        shape,
        regs: Vec::new(),
        waits: 0,
        last_timeout: None,
        wake_cell: 0,
        wait_mode: rt::sys::linux_default_wait_mode(),
        win_fds: Vec::new(),
        win_meta: Vec::new(),
        win_cursor: 0,
        darwin_regs: rt::Map::new(),
        test_tag: None,
        interrupted: false,
        timed_out_ns: None,
    }
}

// std/sys/poll/backend.blood
/// Closes a system queue's kernel descriptor; a mock queue has none.
pub(crate) fn system_close(fd: i32) -> Result<(), IoError> {
    if fd >= 0 {
        let failed: Option<i32> = match 'try_1: {
            match rt::os::close(rt::os::from_raw(fd)) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            Ok(None)
        } {
            Ok(v) => v,
            Err(Errno { code }) => Some(code),
        };
        if let Some(value) = failed {
            return Err(rt::sys::io_of(value, ""));
        }
    };
    Ok(())
}

// std/sys/poll/backend.blood
/// Stops watching `fd`; a descriptor with no registration is not an error.
pub(crate) fn system_deregister(p: &mut Poller, fd: i32) -> Result<(), IoError> {
    if fd < 0 {
        return Err(rt::sys::io_of(libc::EBADF, ""));
    }
    if rt::sys::wake_owns_fd(p.wake_cell, fd) {
        return Err(rt::sys::io(IoKind::Invalid, "internal wake descriptor"));
    }
    let code: i32 = if cfg!(target_os = "linux") {
        rt::sys::linux_ctl(
            p.fd,
            p.shape,
            rt::os::EPOLL_CTL_DEL,
            fd,
            Token { raw: 0 },
            rt::Interest::empty(),
        )
    } else if cfg!(target_os = "macos") {
        let removed = rt::sys::darwin_forget(p.fd, fd);
        if removed == 0 {
            let _ = p.darwin_regs.remove(&fd);
        }
        removed
    } else {
        libc::ENOSYS
    };
    if code != 0 && code != libc::ENOENT {
        return Err(rt::sys::io_of(code, ""));
    };
    Ok(())
}

// std/sys/poll/backend.blood
/// Replaces `fd`'s registration, or fails `NotFound` when it has none. On macOS, [[darwin_modify]]
/// batches dropped-filter deletes, kept-`InterestFlag.Edge` `EV_ENABLE` rearms, and new-filter adds into one
/// `kevent64` call when `fd` is tracked in `darwin_regs`, so a cleared `InterestFlag.Writable` filter never
/// stays armed and kept edge-triggered filters match Linux `epoll_ctl(EPOLL_CTL_MOD)`.
pub(crate) fn system_modify(
    p: &mut Poller,
    fd: i32,
    token: Token,
    interest: Interest,
) -> Result<(), IoError> {
    rt::sys::validate_poll_reg(fd, token, interest)?;
    if rt::sys::wake_owns_fd(p.wake_cell, fd) {
        return Err(rt::sys::io(IoKind::Invalid, "internal wake descriptor"));
    }
    let code: i32 = if cfg!(target_os = "linux") {
        rt::sys::linux_ctl(p.fd, p.shape, rt::os::EPOLL_CTL_MOD, fd, token, interest)
    } else if cfg!(target_os = "macos") {
        rt::sys::darwin_modify(p, fd, token, interest)
    } else {
        libc::ENOSYS
    };
    if code != 0 {
        return Err(rt::sys::io_of(code, ""));
    };
    Ok(())
}

// std/sys/poll/backend.blood
pub(crate) fn system_register(
    p: &mut Poller,
    fd: i32,
    token: Token,
    interest: Interest,
) -> Result<(), IoError> {
    rt::sys::validate_poll_reg(fd, token, interest)?;
    if rt::sys::wake_owns_fd(p.wake_cell, fd) {
        return Err(rt::sys::io(IoKind::Invalid, "internal wake descriptor"));
    }
    let code: i32 = if cfg!(target_os = "linux") {
        rt::sys::linux_ctl(p.fd, p.shape, rt::os::EPOLL_CTL_ADD, fd, token, interest)
    } else if cfg!(target_os = "macos") {
        rt::sys::darwin_register(p, fd, token, interest)
    } else {
        libc::ENOSYS
    };
    if code != 0 {
        return Err(rt::sys::io_of(code, ""));
    };
    Ok(())
}

// std/sys/poll/backend.blood
/// One kernel wait on a live system queue. Its kernel services come from [[std.sys.Poll.Live]]'s
/// `wait`, whose own body must provide them: a layer is charged for the services it answers only
/// when its body holds a `provide`, so moving that `provide` into a helper would make the layer free.
pub(crate) fn system_wait(
    p: &mut Poller,
    out: &mut Vec<PollEvent>,
    timeout_ns: Option<u64>,
) -> Result<u64, IoError> {
    rt::sys::poll_clear_wait_status(p);
    if cfg!(target_os = "linux") {
        rt::sys::linux_wait(p, out, timeout_ns)
    } else if cfg!(target_os = "macos") {
        let mut intr: bool = false;
        let mut timed: Option<u64> = None;
        let n = rt::sys::darwin_wait(p.fd, p.wake_cell, out, timeout_ns, &mut intr, &mut timed)?;
        p.interrupted = intr;
        p.timed_out_ns = timed;
        Ok(n)
    } else {
        Err(rt::sys::io_of(libc::ENOSYS, ""))
    }
}

// std/sys/poll/backend.blood
/// A blocking wait that a task scope's cancellation ends early. Outside any scope (or under the
/// VM) it is the plain wait, attaching nothing. In a live scope it links a stack wait node on the
/// scope's cancellation hub ([[std.rt.cancel_poll_arm]]) whose native fire signals the queue's own
/// wake channel ([[std.rt.poll_cancel_wake]]): the [[std.sys.Waker]] channel when one is attached,
/// else one opened here once per queue and kept until `close` ([[std.sys.WAKE_CHANNEL_TOKEN]]). The
/// arm checks cancellation under the hub's lock, and a fire after it leaves the channel signalled,
/// so a cancel racing the wait is never lost; the channel's cancellation signal is drained and never
/// reported. The node is unlinked (and any fire still waking it waited out) before the wait returns,
/// and a host trap that skips that `defer` unlinks it in trap unwind ([[std.rt.cancel_wait_unwind]]).
/// The armed wait still re-checks its scope every [[CANCEL_POLL_BACKSTOP_NS]] as a defensive
/// backstop; both native (`PoolTasks` or the off-pool blocking scheduler) and native `Tasks.Deterministic` fires
/// detach the node and signal the wake channel immediately. A queue that cannot open a channel,
/// or a wait inside an `@export` frame ([[std.rt.cancel_poll_trackable]]: its trap unwind would
/// have to run the unlink), waits in [[CANCEL_POLL_SLICE_NS]] slices with nothing armed. Once the scope is cancelled, each wait is one kernel
/// wait of at most [[CANCEL_POLL_SLICE_NS]]: it still reports what is ready, and a loop that keeps
/// waiting (draining a child's output, say) is throttled, never spun.
/// While the pool has no confirmed-running rescue thread ([[std.rt.pool_host_wait_slice_ns]]
/// non-zero, re-read before every step), [[system_wait_loop]] also caps each kernel wait to that
/// slice and calls [[std.rt.pool_block_hint]] after each empty one, sharing a single [[PollBudget]]
/// so queued work is never stranded and a stalled clock's watermark is never dropped across slices.
pub(crate) fn system_wait_rescued(
    p: &mut Poller,
    out: &mut Vec<PollEvent>,
    timeout_ns: Option<u64>,
) -> Result<u64, IoError> {
    let state = rt::rt::cancel_scope_state();
    if state == rt::rt::CANCEL_SCOPE_NONE {
        if p.wake_cell == 0 && rt::rt::pool_host_wait_slice_ns() == 0 {
            return rt::sys::system_wait(p, out, timeout_ns);
        }
        let mode: PollMode = if p.wake_cell == 0 {
            PollMode::Plain
        } else {
            PollMode::Unscoped
        };
        return rt::sys::system_wait_loop(
            p,
            out,
            timeout_ns,
            mode,
            rt::sys::poll_budget_now(timeout_ns),
        );
    }
    if state == rt::rt::CANCEL_SCOPE_CANCELLED {
        return rt::sys::system_wait_cancelled(p, out, timeout_ns);
    }
    let cell = if rt::rt::cancel_poll_trackable() {
        rt::sys::poll_cancel_cell(p)
    } else {
        0
    };
    if cell == 0 {
        let mode: PollMode = PollMode::Live(rt::sys::CANCEL_POLL_SLICE_NS);
        return rt::sys::system_wait_loop(
            p,
            out,
            timeout_ns,
            mode,
            rt::sys::poll_budget_now(timeout_ns),
        );
    }
    let node = rt::rt::cancel_poll_node(cell);
    if !rt::rt::cancel_poll_arm(&node) {
        return rt::sys::system_wait_cancelled(p, out, timeout_ns);
    }
    let end_1__ = {
        let mode: PollMode = PollMode::Live(rt::sys::CANCEL_POLL_BACKSTOP_NS);
        rt::sys::system_wait_loop(
            p,
            out,
            timeout_ns,
            mode,
            rt::sys::poll_budget_now(timeout_ns),
        )
    };
    rt::rt::cancel_wait_unregister(&node);
    end_1__
}

// std/sys/poll.blood
/// Marks the wake cell closed, waits for every in-flight kernel wake syscall to return, closes
/// Linux's `eventfd` (if owned), and drops `Poller`'s reference on the cell.
pub(crate) fn wake_close_and_release(cell: u64) {
    if cell == 0 {
        return;
    }
    rt::sys::wake_close_barrier(cell);
    let kind = rt::sys::wake_cell_kind(cell);
    if kind == rt::sys::WAKE_KIND_EVENTFD {
        if cfg!(target_os = "linux") {
            let efd = rt::sys::wake_cell_fd(cell);
            if efd >= 0 {
                rt::os::close_quiet(rt::os::from_raw(efd));
            }
        }
    } else if kind == rt::sys::WAKE_KIND_WINSOCK {
    }
    rt::sys::wake_cell_dec(cell);
}

// std/sys/pal/win/paths.blood
/// The scalar starting at byte `i` of `s`, and how many bytes it spans (1 to 4). `s` is always
/// valid UTF-8, so its first byte decides both and a caller walks it by stepping `len`.
pub(crate) fn utf8_step_at(s: &str, i: u64) -> (u32, u64) {
    let b: u8 = s.as_bytes()[i as usize];
    if b < 128 {
        (b as u32, 1)
    } else if b < 224 {
        (
            ((b as u32 & 0x1F) << 6) | (s.as_bytes()[(i + 1) as usize] as u32 & 0x3F),
            2,
        )
    } else if b < 240 {
        (
            ((b as u32 & 0x0F) << 12)
                | ((s.as_bytes()[(i + 1) as usize] as u32 & 0x3F) << 6)
                | (s.as_bytes()[(i + 2) as usize] as u32 & 0x3F),
            3,
        )
    } else {
        (
            ((b as u32 & 0x07) << 18)
                | ((s.as_bytes()[(i + 1) as usize] as u32 & 0x3F) << 12)
                | ((s.as_bytes()[(i + 2) as usize] as u32 & 0x3F) << 6)
                | (s.as_bytes()[(i + 3) as usize] as u32 & 0x3F),
            4,
        )
    }
}

// std/sys/pal/win/paths.blood
/// Splits a supplementary Unicode scalar (`cp > 0xFFFF`) into its `(high, low)` UTF-16 surrogate pair.
#[inline]
pub(crate) fn win_surrogate_pair(cp: u32) -> (u16, u16) {
    let v = cp.wrapping_sub(0x10000);
    (
        0xD800u16.wrapping_add((v >> 10) as u16),
        0xDC00u16.wrapping_add((v & 0x3FF) as u16),
    )
}

// std/sys/signals.blood
pub(crate) fn linux_live_watchers_set(tbl: u64, val: u32) {
    rt::rt::atomic_store_at::<u32>(
        tbl + rt::sys::SIG_TBL_LINUX_LIVE,
        val,
        rt::sync::Ordering::Relaxed,
    );
}

// std/sys/signals.blood
pub(crate) fn linux_deferred_slots_inc(tbl: u64) {
    rt::sys::linux_deferred_slots_set(tbl, rt::sys::linux_deferred_slots_get(tbl) + 1);
}

// std/sys/signals/linux_tid.blood
pub(crate) fn linux_tid_slot_exited_get(at: u64) -> bool {
    rt::rt::atomic_load_at::<u32>(
        at + rt::sys::LINUX_TID_SLOT_EXITED,
        rt::sync::Ordering::Relaxed,
    ) != 0
}

// std/sys/signals.blood
pub(crate) fn linux_sig_count_set(tbl: u64, idx: u64, val: u32) {
    rt::rt::atomic_store_at::<u32>(
        tbl + rt::sys::SIG_TBL_LINUX_COUNTS + (idx * 4),
        val,
        rt::sync::Ordering::Relaxed,
    );
}

// std/sys/signals/linux_tid.blood
pub(crate) fn linux_tid_slot_count_set(at: u64, idx: u64, val: u32) {
    rt::rt::atomic_store_at::<u32>(
        at + rt::sys::LINUX_TID_SLOT_COUNTS + (idx * 4),
        val,
        rt::sync::Ordering::Relaxed,
    );
}

// std/sys/signals/linux_tid.blood
pub(crate) fn linux_tid_slot_prior_get(at: u64) -> u64 {
    rt::rt::atomic_load_at::<u64>(
        at + rt::sys::LINUX_TID_SLOT_PRIOR,
        rt::sync::Ordering::Relaxed,
    )
}

// std/sys/signals/linux_tid.blood
/// Allocates the next monotonic non-zero Linux thread generation ID, saturating at `std.u64.MAX`
/// (failing closed with `EAGAIN`) so the counter can never wrap back to `0`.
pub(crate) fn linux_tid_seq_next(tbl: u64) -> Result<u64, Errno> {
    let seq_a: u64 = tbl + rt::sys::SIG_TBL_LINUX_TID_SEQ;
    loop {
        let cur: u64 = rt::rt::atomic_load_at::<u64>(seq_a, rt::sync::Ordering::Relaxed);
        if cur == u64::MAX {
            return Err(Errno { code: libc::EAGAIN });
        }
        let next: u64 = cur + 1;
        let (_, won): (u64, bool) = rt::rt::atomic_cas_at::<u64>(
            seq_a,
            cur,
            next,
            rt::sync::Ordering::Relaxed,
            rt::sync::Ordering::Relaxed,
        );
        if won {
            return Ok(next);
        }
    }
}

// std/sys/signals/linux_tid.blood
/// Lazily creates the process-wide Linux `pthread_key_t` outside `sig_table_lock`. Fails closed
/// with the POSIX errno from `pthread_key_create` (e.g. `EAGAIN` at `PTHREAD_KEYS_MAX`).
pub(crate) fn linux_tls_key_ensure(tbl: u64) -> Result<u32, Errno> {
    if cfg!(target_os = "linux") {
        // Keep the `@c_fn` symbol reachable for `@c_symbol("blood_sys_linux_sig_tls_dtor")`.
        // Keep the `@c_fn` symbol reachable for `@c_symbol("blood_sys_linux_sig_tls_dtor")`.
        if false {
            rt::sys::linux_sig_tls_dtor(0);
        }
        let st_a: u64 = tbl + rt::sys::SIG_TBL_LINUX_TLS_KEY_STATE;
        let key_a: u64 = tbl + rt::sys::SIG_TBL_LINUX_TLS_KEY;
        loop {
            let st: u32 = rt::rt::atomic_load_at::<u32>(st_a, rt::sync::Ordering::Acquire);
            if st == rt::sys::LINUX_TLS_KEY_READY {
                return Ok(rt::rt::atomic_load_at::<u32>(
                    key_a,
                    rt::sync::Ordering::Relaxed,
                ));
            }
            if st == rt::sys::LINUX_TLS_KEY_UNINIT {
                let (_, won): (u32, bool) = rt::rt::atomic_cas_at::<u32>(
                    st_a,
                    rt::sys::LINUX_TLS_KEY_UNINIT,
                    rt::sys::LINUX_TLS_KEY_INIT,
                    rt::sync::Ordering::AcqRel,
                    rt::sync::Ordering::Acquire,
                );
                if won {
                    let dtor: CFn<u64> = rt::raw::sys::linux_sig_pthread_sym::dtor();
                    let mut key: u32 = 0;
                    let rc: i32 = rt::raw::sys::linux_sig_pthread::key_create(&mut key, dtor);
                    if rc == 0 {
                        rt::rt::atomic_store_at::<u32>(key_a, key, rt::sync::Ordering::Relaxed);
                        rt::rt::atomic_store_at::<u32>(
                            st_a,
                            rt::sys::LINUX_TLS_KEY_READY,
                            rt::sync::Ordering::Release,
                        );
                        rt::rt::wake_all_u32(st_a);
                        return Ok(key);
                    } else {
                        rt::rt::atomic_store_at::<u32>(
                            st_a,
                            rt::sys::LINUX_TLS_KEY_UNINIT,
                            rt::sync::Ordering::Release,
                        );
                        rt::rt::wake_all_u32(st_a);
                        return Err(Errno { code: rc });
                    }
                }
            } else {
                rt::rt::park_u32(st_a, rt::sys::LINUX_TLS_KEY_INIT);
            }
        }
    } else {
        Err(Errno { code: libc::ENOSYS })
    }
}

// std/sys/signals/linux_tid.blood
/// `tid`'s thread entry, claiming the first free one when it holds none and prepending a fresh
/// zeroed overflow slab when every entry is taken, so the chain grows to as many threads as the
/// process runs. Only `tid == 0` answers `None`: no thread has that id.
pub(crate) fn linux_tid_slot_claim(tbl: u64, tid: u64) -> Option<u64> {
    if tid == 0 {
        return None;
    }
    if let Some(held) = rt::sys::linux_tid_slot_find(tbl, tid) {
        return Some(held);
    }
    let at: u64 = match rt::sys::linux_tid_slot_scan(tbl, 0) {
        Some(value) => value,
        None => {
            let fresh: u64 = rt::sys::linux_tid_slab_alloc();
            rt::sys::linux_tid_slab_next_set(fresh, rt::sys::linux_tid_overflow_head(tbl));
            rt::sys::linux_tid_overflow_head_set(tbl, fresh);
            rt::sys::linux_tid_slab_slot_at(fresh, 0)
        }
    };
    // Free entries are zeroed on release and on fresh slab allocation, so only `tid` is needed.
    // Free entries are zeroed on release and on fresh slab allocation, so only `tid` is needed.
    rt::sys::linux_tid_slot_tid_set(at, tid);
    Some(at)
}

// std/sys/signals/linux_tid.blood
pub(crate) fn linux_tid_slot_prior_set(at: u64, val: u64) {
    rt::rt::atomic_store_at::<u64>(
        at + rt::sys::LINUX_TID_SLOT_PRIOR,
        val,
        rt::sync::Ordering::Relaxed,
    );
}

// std/sys/signals/posix.blood
/// Whether a finite signal wait begun at `start` has used its whole `timeout_ns`.
pub(crate) fn signal_wait_expired(timeout_ns: Option<u64>, start: u64, credited: u64) -> bool {
    match timeout_ns {
        None => false,
        Some(ns) => rt::sys::signal_wait_spent(start, credited) >= ns,
    }
}

// std/sys/signals/posix.blood
/// What is left of `timeout_ns` for a signal wait begun at `start` after `credited` ns of empty slices.
pub(crate) fn signal_wait_left(timeout_ns: Option<u64>, start: u64, credited: u64) -> Option<u64> {
    match timeout_ns {
        None => None,
        Some(ns) => Some(ns - ns.min(rt::sys::signal_wait_spent(start, credited))),
    }
}

// std/sys/signals/posix.blood
/// The kernel timeout for one step of a signal wait with `left` still to go, and the slice length
/// it was cut to (`0` when uncut). Re-read before every step: while a blocking wait's pool has no
/// confirmed-running rescue thread ([[std.rt.pool_host_wait_slice_ns]]), the wait runs in those
/// slices and re-runs the scheduler handoff between them, so it never strands queued work.
pub(crate) fn signal_wait_step(blocks: bool, left: Option<u64>) -> (Option<u64>, u64) {
    let s: u64 = if blocks {
        rt::rt::pool_host_wait_slice_ns()
    } else {
        0
    };
    if s == 0 {
        return (left, 0);
    }
    match left {
        None => (Some(s), s),
        Some(l) => {
            if l <= s {
                (left, 0)
            } else {
                (Some(s), s)
            }
        }
    }
}

// std/sys/signals.blood
/// Process-wide Windows interactive console write locks and 3-byte UTF-8 spill buffers for
/// `stdout`, `stderr`, and direct `win_write_handle` calls (`3520..3568`, 8-aligned, three
/// 16-byte slots). Separate from `SIG_TBL_WIN_CONSOLE_LOCK` so a blocking `ReadConsoleW` never
/// blocks console writes, and separate per slot so `stdout` and `stderr` never mix trailing bytes
/// even when they share the same Win32 `HANDLE`.
pub const SIG_TBL_WIN_CONSOLE_OUT: u64 =
    rt::sys::SIG_TBL_WIN_CONSOLE + rt::sys::SIG_TBL_WIN_CONSOLE_BYTES;

// std/sys/signals.blood
pub const SIG_TBL_WIN_CONSOLE_OUT_BYTES: u64 =
    rt::sys::SIG_TBL_WIN_CONSOLE_OUT_SLOTS * rt::sys::SIG_TBL_WIN_CONSOLE_OUT_SLOT_BYTES;

// std/sys/signals.blood
/// Offsets inside the lazy-initialized, 8-aligned process-wide signal refcount table:
/// - `0..4`:    `lock: u32` (`0` unlocked, `1` locked, `2` contended; futex-parked)
/// - `8..32`:   `counts: [u32; 6]` (Darwin/Windows active OS watcher refcount per watched signal)
/// - `32..80`:  `saved_handler: [u64; 6]` (Darwin `sigaction.sa_handler` captured on `0 -> 1`)
/// - `80..104`: `saved_mask: [u32; 6]` (Darwin `sigaction.sa_mask` captured on `0 -> 1`)
/// - `104..128`:`saved_flags: [i32; 6]` (Darwin `sigaction.sa_flags` captured on `0 -> 1`)
/// - `128..132`:`linux_live_watchers: u32` (Linux watchers open across all threads; `0` lets a
///   spawn skip the live-watcher thread-table scan)
/// - `132..136`:`linux_deferred_slots: u32` (Linux thread slots holding a non-zero
///   `deferred_unblock` mask; `0` skips deferred-unblock lookups on `open`/`close`/spawn)
/// - `136..144`:`linux_overflow_head: u64` (first overflow slab, `0` while the inline run holds
///   every thread)
/// - `144..168`:`linux_counts: [u32; 6]` (Linux active OS watcher refcount per watched signal
///   across all threads; `linux_close` unblocks via `SIG_IGN` only when this drops to `0`)
/// - `168..176`:`linux_tid_seq: u64` (monotonic Linux thread generation ID allocator; starts at 1)
/// - `176..180`:`linux_tls_key: u32` (Linux `pthread_key_t` holding each thread's generation ID)
/// - `180..184`:`linux_tls_key_state: u32` (`0` uninit, `1` creating, `2` ready)
/// - `184..256`: Windows `SetConsoleCtrlHandler` state (`pal/win/signals.blood`: `win_epoch` at
///   `188`, per-signal monotonic `win_seq: [u64; 6]` at `192..240`, close-ack counter and live
///   watcher counts at `240..252`; the four bytes either side of them stay unused)
/// - `256..`:   `LINUX_TID_SLOTS` inline Linux thread entries, `LINUX_TID_SLOT_BYTES` each: the
///   monotonic thread generation `tid` that holds them, the signals it already blocked before its
///   first watcher (`prior_blocked`), its own watcher count per watched signal, `deferred_unblock`
///   (bits whose own unblock was deferred), and `exited` (set by the `pthread_key_create`
///   destructor so a later cross-thread close of a moved watcher never records deferred bits on an
///   already-exited thread). A thread's entry is freed once all counts and `deferred_unblock` are
///   zero. A process holding
///   watchers on more threads than the inline run
///   links further `LINUX_TID_SLAB_BYTES` slabs off `linux_overflow_head`, so no thread is ever
///   left without its own entry.
/// Scoped `SIGPIPE` refcount and full saved `sigaction` block, placed right after the inline Linux
/// thread run (`3328..3488`, 8-aligned), serialized under `SIG_TBL_LOCK`:
/// - `+0..4`:   `count: u32` (active `SigpipeGuard` count)
/// - `+4..8`:   `owned: u32` (`1` iff the `0 -> 1` guard replaced a non-`SIG_IGN` disposition)
/// - `+8..16`:  `handler: u64`
/// - `+16..20`: `flags: i32`
/// - `+20..24`: `darwin_mask: u32`
/// - `+24..32`: `restorer: u64`
/// - `+32..160`: `linux_mask: [u64; 16]`
pub const SIG_TBL_SIGPIPE: u64 =
    rt::sys::SIG_TBL_LINUX_THREADS + (rt::sys::LINUX_TID_SLOTS * rt::sys::LINUX_TID_SLOT_BYTES);

// std/sys/signals.blood
pub const SIG_TBL_LINUX_COUNTS: u64 = 144;

// std/sys/signals/linux_tid.blood
/// The watched bits one thread entry holds, as `(has, unblock)`: `has` names every signal its open
/// watchers cover, `unblock` only those they blocked over a mask the thread had left clear, the
/// bits its own last `close` gives back.
pub(crate) fn linux_slot_watch_bits(at: u64) -> (u64, u64) {
    let prior: u64 = rt::sys::linux_tid_slot_prior_get(at);
    let mut has: u64 = 0;
    let mut unblock: u64 = 0;
    for i in 0..rt::sys::WATCHED_BITS {
        if rt::sys::linux_tid_slot_count_get(at, i) > 0 {
            let sbit: u64 = 1u64 << (rt::sys::signal_number_at(i) - 1) as u64;
            has = has | sbit;
            if (prior & sbit) == 0 {
                unblock = unblock | sbit;
            }
        }
    }
    (has, unblock)
}

// std/sys/signals/linux_tid.blood
pub(crate) fn linux_tid_slot_tid_get(at: u64) -> u64 {
    rt::rt::atomic_load_at::<u64>(
        at + rt::sys::LINUX_TID_SLOT_TID,
        rt::sync::Ordering::Relaxed,
    )
}

// std/sys/signals.blood
pub const SIG_TBL_LINUX_OVERFLOW_HEAD: u64 = 136;

// std/sys/signals.blood
pub const LINUX_TID_SLAB_NEXT: u64 = 0;

// std/sys/signals.blood
pub const LINUX_TID_SLAB_SLOTS: u64 = 8;

// std/sys/signals.blood
/// One thread entry: `tid: u64`, `prior_blocked: u64`, `counts: [u32; 6]`, `deferred_unblock: u32`,
/// and `exited: u32`.
pub const LINUX_TID_SLOT_BYTES: u64 = 48;

// std/sys/signals.blood
/// Where the inline per-thread Linux entries start, right after the Windows block.
pub const SIG_TBL_LINUX_THREADS: u64 = 256;

// std/sys/signals.blood
pub(crate) fn linux_deferred_slots_set(tbl: u64, val: u32) {
    rt::rt::atomic_store_at::<u32>(
        tbl + rt::sys::SIG_TBL_LINUX_DEFERRED_SLOTS,
        val,
        rt::sync::Ordering::Relaxed,
    );
}

// std/sys/signals.blood
pub const LINUX_TID_SLOT_COUNTS: u64 = 16;

// std/sys/signals/linux_tid.blood
pub(crate) fn linux_tid_slot_tid_set(at: u64, val: u64) {
    rt::rt::atomic_store_at::<u64>(
        at + rt::sys::LINUX_TID_SLOT_TID,
        val,
        rt::sync::Ordering::Relaxed,
    );
}

// std/sys/process.blood
pub const CLD_DUMPED: i32 = 3;

// std/sys/process.blood
/// `siginfo_t.si_code` values reported for `SIGCHLD` termination, identical on Linux and Darwin.
pub const CLD_EXITED: i32 = 1;

// std/sys/process.blood
pub const CLD_KILLED: i32 = 2;

// std/sys/poll/backend.blood
/// Process-wide initial Linux wait mode, probed once and cached in `RtRoot`.
pub(crate) fn linux_default_wait_mode() -> LinuxWaitMode {
    if !cfg!(target_os = "linux") {
        return LinuxWaitMode::Pwait2;
    }
    let tag = rt::sys::linux_wait_mode_cached(|| {
        if rt::linux_syscall_probeable_live("epoll_pwait2") {
            1
        } else {
            2
        }
    });
    if tag == 2 {
        LinuxWaitMode::WaitMs
    } else {
        LinuxWaitMode::Pwait2
    }
}

// std/sys/poll/backend.blood
/// Removes either of `fd`'s filters from `kq`, ignoring the `ENOENT` a filter that was never
/// added leaves: the answer is the same whether it was registered or not.
pub(crate) fn darwin_forget(kq: i32, fd: i32) -> i32 {
    let both: Interest = rt::Interest::of(InterestFlag::Readable).with(InterestFlag::Writable);
    let code: i32 = rt::sys::darwin_apply(kq, fd, Token { raw: 0 }, both, rt::os::EV_DELETE);
    if code == libc::ENOENT { 0 } else { code }
}

// std/sys/poll/backend.blood
/// `epoll_ctl` `op` on `fd`, as `0` or the errno it failed with.
pub(crate) fn linux_ctl(
    ep: i32,
    shape: EpollShape,
    op: i32,
    fd: i32,
    token: Token,
    interest: Interest,
) -> i32 {
    if !cfg!(target_os = "linux") {
        return libc::ENOSYS;
    }
    let want: u32 = rt::sys::epoll_flags(interest);
    match 'try_1: {
        match rt::raw::os::epoll_sys::epoll_ctl(
            ep,
            op,
            fd,
            rt::sys::ep_entry(shape, want, token.raw),
        ) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(0)
    } {
        Ok(v) => v,
        Err(Errno { code }) => code,
    }
}

// std/sys/poll.blood
pub(crate) fn wake_owns_fd(cell: u64, fd: i32) -> bool {
    cell != 0
        && rt::sys::wake_cell_kind(cell) == rt::sys::WAKE_KIND_EVENTFD
        && rt::sys::wake_cell_fd(cell) == fd
}

// std/sys/poll/backend.blood
/// Single-syscall macOS `modify` when `fd` is tracked in `darwin_regs`: emits `EV_DELETE` for
/// dropped filters, `EV_ENABLE` for every kept filter when `InterestFlag.Edge` stays enabled with the same token
/// (rearming already-delivered edges to match Linux `epoll_ctl(EPOLL_CTL_MOD)` while preserving
/// `EV_CLEAR`, or for one kept filter when level-triggered and no filter is dropped to verify the
/// registration still exists), followed by `EV_ADD` for added filters or changed token/edge, all
/// in one `kevent64_8` batch. On any error (including `ENOENT` from a closed-and-reused fd), rolls
/// back with `darwin_forget` and drops the `darwin_regs` entry. Falls back to the untracked
/// delete-then-add path when `darwin_regs` misses.
pub fn darwin_modify(p: &mut Poller, fd: i32, token: Token, interest: Interest) -> i32 {
    if !cfg!(target_os = "macos") {
        return libc::ENOSYS;
    }
    if let Some(old) = p.darwin_regs.get_cloned(&fd) {
        let old_r: bool = old.interest.contains(InterestFlag::Readable);
        let old_w: bool = old.interest.contains(InterestFlag::Writable);
        let new_r: bool = interest.contains(InterestFlag::Readable);
        let new_w: bool = interest.contains(InterestFlag::Writable);
        let is_edge: bool = interest.contains(InterestFlag::Edge);
        let same_meta: bool =
            old.token.raw == token.raw && old.interest.contains(InterestFlag::Edge) == is_edge;
        let edge: u16 = if is_edge { rt::os::EV_CLEAR } else { 0 };
        let mut changes: KeventBatch8 = KeventBatch8 {
            items: [rt::Kevent64::zero(); 8],
        };
        let mut asked: i32 = 0;
        // Delete dropped filters first (or a kept filter whose token/edge changed, before re-adding).
        // Delete dropped filters first (or a kept filter whose token/edge changed, before re-adding).
        if old_r && (!new_r || !same_meta) {
            changes.items[asked as u64 as usize] =
                rt::Kevent64::change(fd as u64, rt::os::EVFILT_READ, rt::os::EV_DELETE, 0);
            asked = asked + 1;
        }
        if old_w && (!new_w || !same_meta) {
            changes.items[asked as u64 as usize] =
                rt::Kevent64::change(fd as u64, rt::os::EVFILT_WRITE, rt::os::EV_DELETE, 0);
            asked = asked + 1;
        }
        // Re-enable every kept filter when InterestFlag.Edge stays set with unchanged token so delivered edges
        // rearm (including when dropping the sibling filter or keeping both).
        // Re-enable every kept filter when InterestFlag.Edge stays set with unchanged token so delivered edges
        // rearm (including when dropping the sibling filter or keeping both).
        if same_meta && is_edge {
            if old_r && new_r {
                changes.items[asked as u64 as usize] = rt::Kevent64::change(
                    fd as u64,
                    rt::os::EVFILT_READ,
                    rt::os::EV_ENABLE,
                    old.token.raw,
                );
                asked = asked + 1;
            }
            if old_w && new_w {
                changes.items[asked as u64 as usize] = rt::Kevent64::change(
                    fd as u64,
                    rt::os::EVFILT_WRITE,
                    rt::os::EV_ENABLE,
                    old.token.raw,
                );
                asked = asked + 1;
            }
        }
        // If no filter was deleted or re-enabled, probe one kept filter via EV_ENABLE to detect closed/reused fds.
        // If no filter was deleted or re-enabled, probe one kept filter via EV_ENABLE to detect closed/reused fds.
        if asked == 0 {
            let probe_f: i16 = if old_r {
                rt::os::EVFILT_READ
            } else {
                rt::os::EVFILT_WRITE
            };
            changes.items[0] =
                rt::Kevent64::change(fd as u64, probe_f, rt::os::EV_ENABLE, old.token.raw);
            asked = 1;
        }
        // Add newly requested filters (or re-add when token/edge changed).
        // Add newly requested filters (or re-add when token/edge changed).
        if new_r && (!old_r || !same_meta) {
            changes.items[asked as u64 as usize] = rt::Kevent64::change(
                fd as u64,
                rt::os::EVFILT_READ,
                rt::os::EV_ADD | edge,
                token.raw,
            );
            asked = asked + 1;
        }
        if new_w && (!old_w || !same_meta) {
            changes.items[asked as u64 as usize] = rt::Kevent64::change(
                fd as u64,
                rt::os::EVFILT_WRITE,
                rt::os::EV_ADD | edge,
                token.raw,
            );
            asked = asked + 1;
        }
        let mut events: KeventBatch8 = KeventBatch8 {
            items: [rt::Kevent64::zero(); 8],
        };
        let rc: i32 = match 'try_1: {
            let n: i32 = match rt::raw::os::kqueue_sys::kevent64_8(
                p.fd,
                changes,
                asked,
                &mut events,
                asked,
                rt::os::KEVENT_FLAG_ERROR_EVENTS,
                None,
            ) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            let count: u64 = if n > 0 { (n as u64).min(8) } else { 0 };
            let mut refused: i32 = 0;
            for j in 0u64..count {
                if (events.items[j as usize].flags & rt::os::EV_ERROR) != 0 {
                    let code: i32 = events.items[j as usize].data as i32;
                    if code != 0 && (refused == 0 || refused == libc::ENOENT) {
                        refused = code;
                    }
                }
            }
            Ok(refused)
        } {
            Ok(v) => v,
            Err(Errno { code }) => code,
        };
        if rc == 0 {
            p.darwin_regs.insert(
                fd,
                PollReg {
                    fd,
                    token,
                    interest,
                    ready: rt::ReadySet::empty(),
                },
            );
            return 0;
        }
        let _ = rt::sys::darwin_forget(p.fd, fd);
        let _ = p.darwin_regs.remove(&fd);
        return rc;
    }
    let del_r: i32 = rt::sys::darwin_apply(
        p.fd,
        fd,
        token,
        rt::Interest::of(InterestFlag::Readable),
        rt::os::EV_DELETE,
    );
    let del_w: i32 = rt::sys::darwin_apply(
        p.fd,
        fd,
        token,
        rt::Interest::of(InterestFlag::Writable),
        rt::os::EV_DELETE,
    );
    let gone: i32 = rt::sys::darwin_modify_delete_code(del_r, del_w);
    if gone == 0 || gone == libc::ENOENT {
        let _ = p.darwin_regs.remove(&fd);
    }
    if gone != 0 {
        gone
    } else {
        rt::sys::darwin_add(p, fd, token, interest)
    }
}

// std/sys/poll/backend.blood
/// Validates descriptor, readiness interest, and reserved-token checks shared by `register`
/// and `modify` on [[std.sys.Poll.Live]] and [[std.sys.Poll.Test]].
pub(crate) fn validate_poll_reg(fd: i32, token: Token, interest: Interest) -> Result<(), IoError> {
    if fd < 0 {
        return Err(rt::sys::io_of(libc::EBADF, ""));
    }
    if !rt::sys::interest_has_rw(interest) {
        return Err(rt::sys::io_of(libc::EINVAL, ""));
    }
    rt::sys::reserved_token_check(token)
}

// std/sys/poll/backend.blood
/// Closing an fd removes its filters automatically (e.g. batch child pipes). On a cache hit,
/// check a previously installed filter without EV_ADD, retaining its original token. ENOENT
/// means the descriptor number was reused and the old registration is gone.
pub fn darwin_register(p: &mut Poller, fd: i32, token: Token, interest: Interest) -> i32 {
    if let Some(old) = p.darwin_regs.get_cloned(&fd) {
        let filter = if old.interest.contains(InterestFlag::Readable) {
            rt::os::EVFILT_READ
        } else {
            rt::os::EVFILT_WRITE
        };
        let probe = rt::Kevent64::change(fd as u64, filter, rt::os::EV_ENABLE, old.token.raw);
        let code = rt::sys::darwin_kevent_one(p.fd, probe);
        if code == 0 {
            return libc::EEXIST;
        }
        if code != libc::ENOENT {
            return code;
        }
        let _ = p.darwin_regs.remove(&fd);
    }
    rt::sys::darwin_add(p, fd, token, interest)
}

// std/sys/poll/backend.blood
/// `wait` on a `kqueue` queue: clears `out`, waits once into a 64-slot stack batch (`3072` B,
/// matching [[std.sys.POLL_BATCH]]), and appends one event per returned change. `changelist` is `NULL`
/// (`nchanges = 0`) so no change array is cleared on wait. One kernel call however few events come
/// back: `kqueue` reports level-triggered readiness, so asking again with a zero timeout without
/// reading the descriptor in between would spin on the very knotes just delivered.
pub(crate) fn darwin_wait(
    kq: i32,
    wake_cell: u64,
    out: &mut Vec<PollEvent>,
    timeout_ns: Option<u64>,
    interrupted: &mut bool,
    timed_out_ns: &mut Option<u64>,
) -> Result<u64, IoError> {
    out.truncate(0);
    if !cfg!(target_os = "macos") {
        return Err(rt::sys::io_of(libc::ENOSYS, ""));
    }
    let mut events: KeventBatch64 = KeventBatch64 {
        items: [rt::Kevent64::zero(); 64],
    };
    let rc: i32 = match rt::raw::os::kqueue_sys::kevent64_64(
        kq,
        None,
        0,
        &mut events,
        rt::sys::POLL_BATCH as i32,
        0,
        rt::sys::poll_timespec(timeout_ns),
    ) {
        Ok(v) => v,
        Err(Errno { code }) => {
            if code == libc::EINTR {
                -1
            } else {
                return Err(rt::sys::io_of(code, ""));
            }
        }
    };
    *interrupted = rc < 0;
    *timed_out_ns = if rc == 0 {
        rt::sys::poll_served_cap_ns(timeout_ns)
    } else {
        None
    };
    let n: u64 = if rc <= 0 {
        0
    } else {
        (rc as u64).min(rt::sys::POLL_BATCH)
    };
    for j in 0u64..n {
        let ev: Kevent64 = events.items[j as usize];
        if ev.filter == rt::os::EVFILT_USER && wake_cell != 0 {
            // The cell's token, not `udata`: an adopted internal channel keeps its first knote.
            // The cell's token, not `udata`: an adopted internal channel keeps its first knote.
            if rt::sys::wake_consume(wake_cell) {
                let e: PollEvent = rt::sys::kevent_event_of(ev);
                out.push(PollEvent {
                    token: Token {
                        raw: rt::sys::wake_cell_token(wake_cell),
                    },
                    readable: e.readable,
                    writable: e.writable,
                    hangup: e.hangup,
                    error: e.error,
                });
            }
        } else {
            out.push(rt::sys::kevent_event_of(ev));
        }
    }
    Ok(out.len() as u64)
}

// std/sys/poll/backend.blood
/// `wait` on an `epoll` queue: clears `out`, waits, and appends one event per ready entry. The
/// queue's own wake channel is the entry tagged [[std.sys.WAKE_CHANNEL_TOKEN]] (no descriptor may
/// use it): its `eventfd` is drained and a pending [[std.sys.Waker]] wake reported under the
/// Waker's token ([[wake_consume]], clearing `WAKE_STATE_PENDING` after draining so no concurrent
/// wake is lost); every other entry is a descriptor's and is reported as it came.
pub(crate) fn linux_wait(
    p: &mut Poller,
    out: &mut Vec<PollEvent>,
    timeout_ns: Option<u64>,
) -> Result<u64, IoError> {
    out.truncate(0);
    let mut batch: EpollEvents512 = EpollEvents512 {
        words: [0u32; 2048],
    };
    let mut mode: LinuxWaitMode = p.wait_mode;
    let rc: i32 = rt::sys::linux_wait_raw(p.fd, &mut mode, &mut batch, timeout_ns)?;
    p.wait_mode = mode;
    p.interrupted = rc < 0;
    p.timed_out_ns = if rc == 0 {
        rt::sys::poll_served_cap_ns(timeout_ns)
    } else {
        None
    };
    let n: u64 = if rc <= 0 {
        0
    } else {
        (rc as u64).min(rt::sys::LINUX_POLL_BATCH)
    };
    let layout: EpollLayout = EpollLayout {
        stride: p.shape.stride as u64,
        data_at: p.shape.data_word as u64,
    };
    let cell: u64 = p.wake_cell;
    let has_wake: bool = cell != 0 && rt::sys::wake_cell_kind(cell) == rt::sys::WAKE_KIND_EVENTFD;
    let w_fd: i32 = if has_wake {
        rt::sys::wake_cell_fd(cell)
    } else {
        -1
    };
    for j in 0u64..n {
        let data: u64 = rt::os::ep_event_data_in(&batch.words, layout, j);
        let flags: u32 = rt::os::ep_event_flags_in(&batch.words, layout, j);
        if has_wake && data == rt::sys::WAKE_CHANNEL_TOKEN.raw {
            if rt::sys::linux_drain_eventfd(w_fd) && rt::sys::wake_consume(cell) {
                out.push(rt::sys::epoll_event_of(
                    rt::sys::wake_cell_token(cell),
                    flags,
                ));
            }
        } else {
            out.push(rt::sys::epoll_event_of(data, flags));
        }
    }
    Ok(out.len() as u64)
}

// std/sys/poll/backend.blood
/// Defensive upper bound on an armed kernel wait before re-checking its scope (one second).
pub const CANCEL_POLL_BACKSTOP_NS: u64 = 1000000000;

// std/sys/poll/backend.blood
/// The longest kernel wait a queue with no wake channel makes before re-checking its scope, and
/// the most any wait in a cancelled scope blocks.
pub const CANCEL_POLL_SLICE_NS: u64 = 20000000;

// std/sys/poll/backend.blood
/// Seeds a [[PollBudget]], sampling `std.rt.monotonic_ns()` only for finite waits.
#[inline]
pub(crate) fn poll_budget_now(timeout_ns: Option<u64>) -> PollBudget {
    let now = if matches!(timeout_ns, Some(_)) {
        rt::rt::monotonic_ns()
    } else {
        0
    };
    rt::sys::poll_budget_start(timeout_ns, now)
}

// std/sys/poll/backend.blood
/// `p`'s wake cell, opening an internal-only one on first use (`WAKE_FLAG_INTERNAL`, `p`'s single
/// reference, under [[std.sys.WAKE_CHANNEL_TOKEN]]); `0` when the queue cannot open one.
pub(crate) fn poll_cancel_cell(p: &mut Poller) -> u64 {
    if p.wake_cell != 0 {
        return p.wake_cell;
    }
    let cell: u64 = match rt::sys::wake_attach(p, rt::sys::WAKE_CHANNEL_TOKEN) {
        Ok(v) => v,
        Err(IoError { .. }) => 0,
    };
    if cell != 0 {
        let _ = rt::rt::atomic_fetch_or_at::<u32>(
            cell + rt::sys::WAKE_OFF_FLAGS,
            rt::sys::WAKE_FLAG_INTERNAL,
            rt::sync::Ordering::Release,
        );
        rt::sys::wake_cell_dec(cell);
    }
    cell
}

// std/sys/poll/backend.blood
/// One throttled kernel wait for an already-cancelled scope, capped at [[CANCEL_POLL_SLICE_NS]] and
/// any active pool rescue slice; always clears `p.timed_out_ns`.
pub(crate) fn system_wait_cancelled(
    p: &mut Poller,
    out: &mut Vec<PollEvent>,
    timeout_ns: Option<u64>,
) -> Result<u64, IoError> {
    let s = rt::rt::pool_host_wait_slice_ns();
    let cap = if s == 0 {
        rt::sys::CANCEL_POLL_SLICE_NS
    } else {
        rt::sys::CANCEL_POLL_SLICE_NS.min(s)
    };
    let n = rt::sys::system_wait(p, out, rt::sys::poll_cap_ns(timeout_ns, cap))?;
    p.timed_out_ns = None;
    Ok(n)
}

// std/sys/poll/backend.blood
/// Single-budget kernel wait loop until an event, `EINTR`, timeout expiry, a final unsliced
/// [[PollMode.Plain]] return, or (under [[PollMode.Live]]) leaving the live task scope. The first
/// wait runs with the full initial slice so already-ready events are reported even for tiny
/// timeouts; pool rescue slicing runs inline (safe with a `CancelWaitNode` armed, matching
/// `std.rt.park_cancel`) and re-checks cancellation and forward clock progress after each hint.
pub(crate) fn system_wait_loop(
    p: &mut Poller,
    out: &mut Vec<PollEvent>,
    timeout_ns: Option<u64>,
    mode: PollMode,
    init: PollBudget,
) -> Result<u64, IoError> {
    Ok({
        let mut b: PollBudget = init;
        loop {
            let s = rt::rt::pool_host_wait_slice_ns();
            let wait_ns = rt::sys::poll_step_timeout(rt::sys::poll_budget_left(b), mode, s);
            let n = rt::sys::system_wait(p, out, wait_ns)?;
            let stop = n > 0
                || p.interrupted
                || (matches!(mode, PollMode::Live(_))
                    && rt::rt::cancel_scope_state() != rt::rt::CANCEL_SCOPE_LIVE);
            if stop {
                p.timed_out_ns = None;
                break n;
            }
            if matches!(mode, PollMode::Plain) && s == 0 {
                let total = rt::sys::poll_timeout_add(b.served, p.timed_out_ns);
                p.timed_out_ns = rt::sys::poll_timeout_finish(total, timeout_ns);
                break 0;
            }
            let (next, napped) = rt::sys::poll_budget_step(b, p.timed_out_ns);
            if napped
                && matches!(mode, PollMode::Live(_))
                && rt::rt::cancel_scope_state() != rt::rt::CANCEL_SCOPE_LIVE
            {
                p.timed_out_ns = None;
                break 0;
            }
            if matches!(rt::sys::poll_budget_left(next), Some(0)) {
                p.timed_out_ns = rt::sys::poll_timeout_finish(next.served, timeout_ns);
                break 0;
            }
            if s == 0 {
                {
                    b = next;
                    continue;
                };
            }
            rt::rt::pool_block_hint();
            if matches!(mode, PollMode::Live(_))
                && rt::rt::cancel_scope_state() != rt::rt::CANCEL_SCOPE_LIVE
            {
                p.timed_out_ns = None;
                break 0;
            }
            let after_hint = rt::sys::poll_budget_observe(next);
            if matches!(rt::sys::poll_budget_left(after_hint), Some(0)) {
                p.timed_out_ns = rt::sys::poll_timeout_finish(after_hint.served, timeout_ns);
                break 0;
            }
            {
                b = after_hint;
                continue;
            };
        }
    })
}

// std/sys/poll.blood
pub const WAKE_KIND_EVENTFD: u32 = 1;

// std/sys/poll.blood
pub const WAKE_KIND_WINSOCK: u32 = 3;

// std/sys/poll.blood
pub(crate) fn wake_cell_dec(cell: u64) {
    let prev = rt::rt::atomic_fetch_sub_at::<u64>(
        cell + rt::sys::WAKE_OFF_REFS,
        1,
        rt::sync::Ordering::Release,
    );
    rt::sys::wake_check_live(prev > 0);
    if prev == 1 {
        let _ = rt::rt::atomic_load_at::<u64>(
            cell + rt::sys::WAKE_OFF_REFS,
            rt::sync::Ordering::Acquire,
        );
        rt::rt::cell_free_aligned(cell, rt::sys::WAKE_CELL_ALIGN);
    }
}

// std/sys/poll.blood
pub(crate) fn wake_cell_fd(cell: u64) -> i32 {
    let raw =
        rt::rt::atomic_load_at::<u32>(cell + rt::sys::WAKE_OFF_FD, rt::sync::Ordering::Relaxed);
    if raw == rt::sys::WAKE_NO_FD {
        -1
    } else {
        raw as i32
    }
}

// std/sys/poll.blood
pub(crate) fn wake_cell_kind(cell: u64) -> u32 {
    rt::rt::atomic_load_at::<u32>(cell + rt::sys::WAKE_OFF_KIND, rt::sync::Ordering::Relaxed)
}

// std/sys/poll.blood
/// Marks a non-null wake cell closed and waits until every in-flight wake call returns.
pub(crate) fn wake_close_barrier(cell: u64) {
    let st_addr: u64 = cell + rt::sys::WAKE_OFF_STATE;
    loop {
        let cur: u64 = rt::rt::atomic_load_at::<u64>(st_addr, rt::sync::Ordering::Acquire);
        if (cur & rt::sys::WAKE_STATE_CLOSED) != 0 {
            break;
        }
        let (_, ok) = rt::rt::atomic_cas_at::<u64>(
            st_addr,
            cur,
            cur | rt::sys::WAKE_STATE_CLOSED,
            rt::sync::Ordering::SeqCst,
            rt::sync::Ordering::Acquire,
        );
        if ok {
            break;
        }
    }
    let cw_addr: u64 = cell + rt::sys::WAKE_OFF_CLOSE_WAIT;
    loop {
        if (rt::rt::atomic_load_at::<u64>(st_addr, rt::sync::Ordering::Acquire)
            & rt::sys::WAKE_INFLIGHT_MASK)
            == 0
        {
            break;
        }
        rt::rt::atomic_store_at::<u32>(cw_addr, 1, rt::sync::Ordering::SeqCst);
        if (rt::rt::atomic_load_at::<u64>(st_addr, rt::sync::Ordering::SeqCst)
            & rt::sys::WAKE_INFLIGHT_MASK)
            == 0
        {
            rt::rt::atomic_store_at::<u32>(cw_addr, 0, rt::sync::Ordering::Relaxed);
            break;
        }
        rt::rt::park_u32(cw_addr, 1);
    }
}

// std/sys/win_process/argv_env.blood
/// True when `path` names a Windows batch script (`.bat` or `.cmd`, case-insensitive, after
/// stripping trailing ASCII spaces and dots that Windows normalizes away — CVE-2024-24576).
pub fn win_is_batch_extension(path: &str) -> bool {
    match rt::winp_trimmed_ext3(path) {
        Some((b1, b2, b3)) => {
            (b1 == b'B' && b2 == b'A' && b3 == b'T') || (b1 == b'C' && b2 == b'M' && b3 == b'D')
        }
        None => false,
    }
}

// std/sys/win_process/argv_env.blood
/// Splits a Windows `PATH` value on unquoted `';'`, stripping `"` quotes and keeping only
/// fully-qualified Windows directory entries (`C:\...`, `\\srv\share`, verbatim/device) to
/// prevent CWD and bare-rooted executable hijacking.
pub fn win_parse_path_dirs(path_env: &str) -> Vec<Str> {
    let mut dirs: Vec<Str> = Vec::new();
    for dir in rt::path::split_paths_in(PathFlavor::Windows, path_env).iter() {
        if rt::path::is_fully_qualified_win(dir) {
            dirs.push(rt::owned(&dir));
        }
    }
    dirs
}

// std/sys/win_process/argv_env.blood
/// Splits a Windows `PATHEXT` value on `';'` under `mode`:
/// - `WhichMode.BinaryOnly`: strict allowlist keeping ONLY `.exe` / `.com` (case-insensitive,
///   stripping trailing dots/spaces), defaulting to `[".EXE", ".COM"]` when empty.
/// - `WhichMode.AllowScripts`: keeps any non-ADS `.ext` entry (`len >= 2`), defaulting to
///   `[".EXE", ".COM", ".BAT", ".CMD"]` when empty.
pub fn win_parse_pathext_for(pathext_env: &str, mode: WhichMode) -> Vec<Str> {
    let mut exts: Vec<Str> = Vec::new();
    let n: u64 = pathext_env.len() as u64;
    {
        let mut start: u64 = 0;
        loop {
            if start >= n {
                break;
            }
            let end: u64 = rt::text::find_byte_in(pathext_env, start, n, 59);
            if end > start {
                let ext = &pathext_env[start as usize..end as usize];
                if ext.len() >= 2 && ext.as_bytes()[0] == b'.' && !rt::win_has_ads_colon(ext) {
                    let allowed: bool = match mode {
                        WhichMode::BinaryOnly => rt::sys::win_is_native_binary_extension(ext),
                        WhichMode::AllowScripts => true,
                    };
                    if allowed {
                        exts.push(rt::owned(&ext));
                    }
                }
            }
            if end >= n {
                break;
            }
            {
                start = end + 1;
                continue;
            };
        }
    }
    if exts.is_empty() {
        exts.push(Str::lit(".EXE"));
        exts.push(Str::lit(".COM"));
        if matches!(mode, WhichMode::AllowScripts) {
            exts.push(Str::lit(".BAT"));
            exts.push(Str::lit(".CMD"));
        }
    }
    exts
}

// std/sys/signals.blood
pub const LINUX_TID_SLOT_PRIOR: u64 = 8;

// std/sys/signals.blood
pub const SIG_TBL_LINUX_TID_SEQ: u64 = 168;

// std/sys/signals.blood
pub const LINUX_TLS_KEY_INIT: u32 = 1;

// std/sys/signals.blood
pub const LINUX_TLS_KEY_UNINIT: u32 = 0;

// std/sys/signals/linux_tid.blood
pub(crate) fn linux_tid_overflow_head_set(tbl: u64, val: u64) {
    rt::rt::atomic_store_at::<u64>(
        tbl + rt::sys::SIG_TBL_LINUX_OVERFLOW_HEAD,
        val,
        rt::sync::Ordering::Relaxed,
    );
}

// std/sys/signals/linux_tid.blood
/// A zeroed overflow slab with room for `LINUX_TID_SLOTS` more threads, prepended to the chain by
/// its caller. The table never silently drops a thread's entry, so a runtime that cannot hand out
/// a cell traps here rather than answering `0`.
pub(crate) fn linux_tid_slab_alloc() -> u64 {
    let slab: u64 =
        rt::rt::cell_alloc_aligned(rt::sys::LINUX_TID_SLAB_BYTES, rt::sys::SIG_TBL_ALIGN);
    rt::sys::sig_check_live(slab != 0);
    for w in 0u64..rt::sys::LINUX_TID_SLAB_WORDS {
        rt::rt::atomic_store_at::<u64>(slab + (w * 8), 0, rt::sync::Ordering::Relaxed);
    }
    slab
}

// std/sys/signals/linux_tid.blood
pub(crate) fn linux_tid_slab_next_set(slab: u64, val: u64) {
    rt::rt::atomic_store_at::<u64>(
        slab + rt::sys::LINUX_TID_SLAB_NEXT,
        val,
        rt::sync::Ordering::Relaxed,
    );
}

// std/sys/signals/posix.blood
/// Time spent since `start` by the monotonic clock, or `credited` when the clock failed or went back.
pub(crate) fn signal_wait_spent(start: u64, credited: u64) -> u64 {
    let now: u64 = now_ns();
    if start == 0 || now < start {
        credited
    } else {
        now - start
    }
}

// std/sys/signals.blood
/// Scoped Darwin `F_SETNOSIGPIPE` refcount slots for stdout (fd `1`, `3488..3496`) and stderr
/// (fd `2`, `3496..3504`), placed right after `SIG_TBL_SIGPIPE` (8-aligned) and serialized under
/// `SIG_TBL_LOCK`. Each 8-byte slot holds:
/// - `+0..4`: `depth: u32` (active concurrent `SystemStdio` no-`SIGPIPE` callers on that fd)
/// - `+4..8`: `owned: u32` (`1` iff the `0 -> 1` caller saw `F_GETNOSIGPIPE == 0` and set `1`)
pub const SIG_TBL_STDIO_NOSIGPIPE_DEPTH: u64 = 0;

// std/sys/signals.blood
pub const SIG_TBL_STDIO_NOSIGPIPE_OWNED: u64 = 4;

// std/sys/signals/sigpipe.blood
pub(crate) fn stdio_nosigpipe_slot_offset(output: StdioOutput) -> u64 {
    match output {
        StdioOutput::Stdout => rt::sys::SIG_TBL_STDOUT_NOSIGPIPE,
        StdioOutput::Stderr => rt::sys::SIG_TBL_STDERR_NOSIGPIPE,
    }
}

// std/sys/poll/backend.blood
/// Whether this process may invoke `gate` via raw Linux `syscall(2)`, probed once per gate and
/// cached in `RtRoot[ROOT_LINUX_SYSCALL_GATE]` (always `false` off Linux).
#[inline]
pub(crate) fn linux_syscall_allowed(gate: LinuxSyscallGate) -> bool {
    if !cfg!(target_os = "linux") {
        return false;
    }
    rt::sys::linux_syscall_gate_cached(rt::sys::linux_syscall_gate_shift(gate), || {
        rt::sys::linux_syscall_gate_probe_live(gate)
    })
}

// std/sys/signals.blood
/// Process-wide Windows interactive console read lock and 3-byte UTF-8 spill buffer, placed right
/// after `SIG_TBL_STDERR_NOSIGPIPE` (`3504..3520`, 8-aligned). Uses its own 3-state futex lock so
/// a blocking `ReadConsoleW` never contends with `SIG_TBL_LOCK` signal watchers:
/// - `+0..4`: `lock: u32` (3-state futex mutex via `sig_futex_lock` / `sig_futex_unlock`)
/// - `+4..8`: `spill: u32` (packed: byte 0 = `len` in `0..=3`, bytes 1..4 = buffered UTF-8 bytes)
/// - `+8..16`: `handle: u64` (console `HANDLE` owning the buffered bytes; cleared when empty)
pub const SIG_TBL_WIN_CONSOLE: u64 =
    rt::sys::SIG_TBL_STDERR_NOSIGPIPE + rt::sys::SIG_TBL_STDIO_NOSIGPIPE_SLOT_BYTES;

// std/sys/signals.blood
pub const SIG_TBL_WIN_CONSOLE_BYTES: u64 = 16;

// std/sys/signals.blood
pub const SIG_TBL_WIN_CONSOLE_OUT_SLOTS: u64 = 3;

// std/sys/signals.blood
pub const SIG_TBL_WIN_CONSOLE_OUT_SLOT_BYTES: u64 = 16;

// std/sys/signals.blood
pub const LINUX_TID_SLOT_TID: u64 = 0;

// std/sys/process.blood
/// How long a batch step with no stream left sleeps: the same beat a held-back guard is seen at.
pub const BATCH_GUARD_BEAT_US: i32 = 50000;

// std/sys/process.blood
/// The signals a batch holds back while its children run, as `SigSet` bits: `SIGHUP` (1),
/// `SIGINT` (2) and `SIGTERM` (15), the same numbers on Darwin and Linux.
pub const BATCH_GUARD_BITS: u64 = 16387;

// std/sys/process.blood
/// The mode an ordinary file is created with — read and write for its owner, read for everyone
/// else (`0o644`) — so `Stream.File` and the `check_stream` probe create one the same way.
pub const MODE_FILE: u16 = 420;

// std/sys/process.blood
/// `POSIX_SPAWN_SETPGROUP` (`2` on Darwin and Linux): places a child in its own process group, so
/// a batch budget or `PipeChild.abort` kills its entire process tree.
pub const SPAWN_SETPGROUP: i16 = 2;

// std/sys/process.blood
/// `POSIX_SPAWN_SETSID` (`0x80` on Linux, `0x0400` on Darwin): starts the child in a new session
/// and process group (`sid == pgid == pid`) with no controlling terminal. Do not combine with
/// `SPAWN_SETPGROUP`, as `setsid` already makes the child a process-group leader.
pub const SPAWN_SETSID: i16 = if cfg!(target_os = "linux") { 128 } else { 1024 };

// std/sys/process.blood
/// `POSIX_SPAWN_SETSIGDEF` (`4` on Darwin and Linux): resets the attribute's signals to `SIG_DFL`
/// in the child, so a `SIG_IGN` an open `SignalWatcher` installed is not inherited across `exec`.
pub const SPAWN_SETSIGDEF: i16 = 4;

// std/sys/process.blood
/// `POSIX_SPAWN_SETSIGMASK` (`8` on Darwin and Linux): starts the child with the attribute's
/// signal mask: the mask a batch hands it, less what an open `SignalWatcher` blocked.
pub const SPAWN_SETSIGMASK: i16 = 8;

// std/rt/libc.blood
/// [[rt_linux_wait_mode_cached]] for `std.sys`.
pub(crate) fn linux_wait_mode_cached(mut probe: impl FnMut() -> u32) -> u32 {
    rt::rt::rt_linux_wait_mode_cached(&mut probe)
}

// std/sys/poll/backend.blood
/// Applies `flags` (`EV_ADD` or `EV_DELETE`) to `fd`'s read and write interest in `kq`, as `0`
/// or the errno the last refused change left. Receipts are asked for, so a change the host refuses
/// is answered here rather than reading as applied. One call submits two changes at most, so both
/// batches are 8 slots (`384` B) instead of a 64-slot pair.
pub(crate) fn darwin_apply(kq: i32, fd: i32, token: Token, interest: Interest, flags: u16) -> i32 {
    if !cfg!(target_os = "macos") {
        return libc::ENOSYS;
    }
    let mut changes: KeventBatch8 = KeventBatch8 {
        items: [rt::Kevent64::zero(); 8],
    };
    let mut asked: i32 = 0;
    let edge: u16 = if interest.contains(InterestFlag::Edge) {
        rt::os::EV_CLEAR
    } else {
        0
    };
    if interest.contains(InterestFlag::Readable) {
        changes.items[asked as u64 as usize] =
            rt::Kevent64::change(fd as u64, rt::os::EVFILT_READ, flags | edge, token.raw);
        asked = asked + 1;
    }
    if interest.contains(InterestFlag::Writable) {
        changes.items[asked as u64 as usize] =
            rt::Kevent64::change(fd as u64, rt::os::EVFILT_WRITE, flags | edge, token.raw);
        asked = asked + 1;
    }
    if asked == 0 {
        return libc::EINVAL;
    }
    let mut events: KeventBatch8 = KeventBatch8 {
        items: [rt::Kevent64::zero(); 8],
    };
    match 'try_1: {
        let n: i32 = match rt::raw::os::kqueue_sys::kevent64_8(
            kq,
            changes,
            asked,
            &mut events,
            asked,
            rt::os::KEVENT_FLAG_ERROR_EVENTS,
            None,
        ) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        let count: u64 = if n > 0 { (n as u64).min(8) } else { 0 };
        let mut refused: i32 = 0;
        for j in 0u64..count {
            if (events.items[j as usize].flags & rt::os::EV_ERROR) != 0 {
                let code: i32 = events.items[j as usize].data as i32;
                if code != 0 && (refused == 0 || refused == libc::ENOENT) {
                    refused = code;
                }
            }
        }
        Ok(refused)
    } {
        Ok(v) => v,
        Err(Errno { code }) => code,
    }
}

// std/sys/poll/backend.blood
/// One `epoll_event` in the words this queue's kernel reads: `events` first, then `data` at
/// `shape.data_word` with its high half after (the pad word on arm64 stays zero).
pub(crate) fn ep_entry(shape: EpollShape, want: u32, data: u64) -> EpollEntry {
    let mut words: [u32; 4] = [0u32; 4];
    words[0] = want;
    words[shape.data_word as u64 as usize] = (data & 4294967295) as u32;
    words[(shape.data_word as u64 + 1) as usize] = (data >> 32) as u32;
    EpollEntry { words }
}

// std/sys/poll/backend.blood
/// The `epoll` events an `Interest` asks for: `EPOLLIN` with `EPOLLRDHUP` (so a closed peer is
/// reported as readiness to read), `EPOLLOUT`, and `EPOLLET` for an edge-triggered register.
pub fn epoll_flags(interest: Interest) -> u32 {
    let mut want: u32 = 0;
    if interest.contains(InterestFlag::Readable) {
        want = want | rt::os::EPOLLIN | rt::os::EPOLLRDHUP;
    }
    if interest.contains(InterestFlag::Writable) {
        want = want | rt::os::EPOLLOUT;
    }
    if interest.contains(InterestFlag::Edge) {
        want = want | rt::os::EPOLLET;
    }
    want
}

// std/sys/poll/backend.blood
/// A successful add records the original tag and filters. Roll back partial two-filter adds.
pub fn darwin_add(p: &mut Poller, fd: i32, token: Token, interest: Interest) -> i32 {
    let code = rt::sys::darwin_apply(p.fd, fd, token, interest, rt::os::EV_ADD);
    if code == 0 {
        p.darwin_regs.insert(
            fd,
            PollReg {
                fd,
                token,
                interest,
                ready: rt::ReadySet::empty(),
            },
        );
    } else {
        let _ = rt::sys::darwin_forget(p.fd, fd);
    }
    code
}

// std/sys/poll/backend.blood
/// Combines the two `EV_DELETE` results (read and write filters) for `modify`:
/// any non-`ENOENT` failure wins; `ENOENT` on both means `fd` was unregistered; deleting at
/// least one filter succeeds with `0`.
pub fn darwin_modify_delete_code(del_r: i32, del_w: i32) -> i32 {
    if del_r != 0 && del_r != libc::ENOENT {
        return del_r;
    }
    if del_w != 0 && del_w != libc::ENOENT {
        return del_w;
    }
    if del_r == libc::ENOENT && del_w == libc::ENOENT {
        libc::ENOENT
    } else {
        0
    }
}

// std/sys/poll/backend.blood
/// Whether `interest` requests at least one readiness direction (`Readable` or `Writable`).
pub(crate) fn interest_has_rw(interest: Interest) -> bool {
    interest.contains(InterestFlag::Readable) || interest.contains(InterestFlag::Writable)
}

// std/sys/poll/backend.blood
/// Refuses [[std.sys.WAKE_CHANNEL_TOKEN]] for a descriptor: it names the queue's own wake channel.
pub(crate) fn reserved_token_check(token: Token) -> Result<(), IoError> {
    if token.raw == rt::sys::WAKE_CHANNEL_TOKEN.raw {
        return Err(rt::sys::io(
            IoKind::Invalid,
            "token reserved for the queue's cancellation wake",
        ));
    };
    Ok(())
}

// std/sys/poll/backend.blood
pub(crate) fn darwin_kevent_one(kq: i32, change: Kevent64) -> i32 {
    if !cfg!(target_os = "macos") {
        return libc::ENOSYS;
    }
    let mut receipt = Kevent64 {
        ident: 0,
        filter: 0,
        flags: 0,
        udata: 0,
        fflags: 0,
        data: 0,
        ext: [0u64; 2],
    };
    match 'try_1: {
        let n: i32 = match rt::raw::os::kqueue_sys::kevent64_one(
            kq,
            change,
            1,
            &mut receipt,
            1,
            rt::os::KEVENT_FLAG_ERROR_EVENTS,
            None,
        ) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(if n > 0 && (receipt.flags & rt::os::EV_ERROR) != 0 {
            receipt.data as i32
        } else {
            0
        })
    } {
        Ok(v) => v,
        Err(Errno { code }) => code,
    }
}

// std/sys/poll/backend.blood
/// The event one `kqueue` `Kevent64` reports: its filter says which readiness (`EVFILT_USER`
/// reports as `readable`), `EV_EOF` that the peer closed, and `EV_ERROR` that the queue refused
/// the descriptor (`data` is the errno).
pub fn kevent_event_of(ev: Kevent64) -> PollEvent {
    let failed: bool = (ev.flags & rt::os::EV_ERROR) != 0;
    let hangup: bool = (ev.flags & rt::os::EV_EOF) != 0;
    PollEvent {
        token: Token { raw: ev.udata },
        readable: ev.filter == rt::os::EVFILT_READ
            || ev.filter == rt::os::EVFILT_USER
            || hangup
            || failed,
        writable: ev.filter == rt::os::EVFILT_WRITE || failed,
        hangup,
        error: failed,
    }
}

// std/sys/poll/backend.blood
/// Credit for one finite kernel wait that returned `0` directly from the OS (or completed a Windows
/// empty-set sleep), capped at [[std.sys.poll_timeout_ms]]'s single-call ceiling so a clamped wait
/// (`epoll_wait` or `WSAPoll`) is never over-credited. Returns `.None` for an unbounded wait.
pub(crate) fn poll_served_cap_ns(timeout_ns: Option<u64>) -> Option<u64> {
    let Some(ns) = timeout_ns else {
        return None;
    };
    let cap_ns = rt::sys::poll_timeout_ms(Some(ns)) as u64 * 1_000_000;
    Some(ns.min(cap_ns))
}

// std/sys/poll.blood
pub(crate) fn wake_cell_token(cell: u64) -> u64 {
    rt::rt::atomic_load_at::<u64>(cell + rt::sys::WAKE_OFF_TOKEN, rt::sync::Ordering::Relaxed)
}

// std/sys/poll.blood
/// After a wait drained the wake channel: clears the wake and cancellation flags and
/// answers whether a [[std.sys.Waker]] event reaches the caller: only when a wake was pending, so a
/// signal that carried only a scope cancellation, or one whose pending wake an earlier wait already
/// cleared and reported, is drained silently; an internal-only channel never reports.
pub(crate) fn wake_consume(cell: u64) -> bool {
    let user: bool = rt::sys::wake_clear_pending(cell);
    let flags: u32 = rt::sys::wake_flags_take(cell, rt::sys::WAKE_FLAG_CANCEL);
    user && (flags & rt::sys::WAKE_FLAG_INTERNAL) == 0
}

// std/sys/poll.blood
/// The kernel tag of a queue's own wake channel (`u64.MAX - 255`): Linux registers the channel's
/// `eventfd` under it whichever [[std.sys.Token]] its [[std.sys.Waker]] reports, so the channel's
/// event is told from a descriptor's by tag alone, never by draining the `eventfd` to see. A
/// channel also ends a [[std.sys.Poll.Live]] wait whose task scope is cancelled, before any
/// `Poller.waker` call. `Poll.Live` and `Poll.Test` `register` and `modify` refuse it for a descriptor.
pub const WAKE_CHANNEL_TOKEN: Token = Token {
    raw: 18446744073709551360,
};

// std/sys/poll/backend.blood
/// The event one `epoll` entry reports, tagged `data`: `EPOLLIN`, `EPOLLRDHUP`, `EPOLLHUP` and
/// `EPOLLERR` all read as readiness to read, because a read after a hangup returns `0` at once and
/// one on an errored descriptor returns its error at once; `EPOLLOUT` and `EPOLLERR` read as
/// readiness to write, the same both-directions answer `kevent_event_of` gives `EV_ERROR`.
pub fn epoll_event_of(data: u64, flags: u32) -> PollEvent {
    let hangup: bool = (flags & (rt::os::EPOLLRDHUP | rt::os::EPOLLHUP)) != 0;
    let failed: bool = (flags & rt::os::EPOLLERR) != 0;
    PollEvent {
        token: Token { raw: data },
        readable: (flags
            & (rt::os::EPOLLIN | rt::os::EPOLLRDHUP | rt::os::EPOLLHUP | rt::os::EPOLLERR))
            != 0,
        writable: (flags & (rt::os::EPOLLOUT | rt::os::EPOLLERR)) != 0,
        hangup,
        error: failed,
    }
}

// std/sys/poll/backend.blood
/// Drains Linux `eventfd` `efd` into a stack `u64`, returning `true` when 8 bytes were read and
/// `false` on `EAGAIN` (e.g. a user descriptor registered under the same `Token`).
pub(crate) fn linux_drain_eventfd(efd: i32) -> bool {
    if !cfg!(target_os = "linux") {
        return false;
    }
    let mut buf: EventFdBuf = EventFdBuf { value: 0 };
    loop {
        let step: Option<bool> = match 'try_2: {
            let n: i64 = match rt::raw::os::epoll_sys::eventfd_read(efd, &mut buf, 8) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            Ok(Some(n == 8))
        } {
            Ok(v) => v,
            Err(Errno { code }) => {
                if code == libc::EINTR {
                    None
                } else {
                    Some(false)
                }
            }
        };
        if let Some(value) = step {
            break value;
        }
    }
}

// std/sys/poll/backend.blood
/// Runs one Linux epoll wait syscall: direct `epoll_wait` for infinite (`None`) and immediate
/// (`Some(0)`) polls, and nanosecond `epoll_pwait2` for positive finite timeouts (latching `mode`
/// to `WaitMs` on `ENOSYS` / `EPERM` so Linux < 5.11 and strict seccomp filters pay one probe).
pub(crate) fn linux_wait_raw(
    ep: i32,
    mode: &mut LinuxWaitMode,
    batch: &mut EpollEvents512,
    timeout_ns: Option<u64>,
) -> Result<i32, IoError> {
    if !cfg!(target_os = "linux") {
        return Err(rt::sys::io_of(libc::ENOSYS, ""));
    }
    let use_pwait2: bool = match timeout_ns {
        Some(ns) => ns > 0 && matches!(*mode, LinuxWaitMode::Pwait2),
        None => false,
    };
    if use_pwait2 {
        let ts: Timespec = match rt::sys::poll_timespec(timeout_ns) {
            Some(value) => value,
            None => Timespec { sec: 0, nsec: 0 },
        };
        let got: Option<i32> = match 'try_1: {
            let r: i64 = match rt::raw::os::epoll_sys::epoll_pwait2_ts_512(
                rt::os::SYS_EPOLL_PWAIT2,
                ep as i64,
                batch,
                rt::sys::LINUX_POLL_BATCH as i64,
                ts,
                0,
                rt::os::LINUX_SIGSET_BYTES,
            ) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            Ok(Some(r as i32))
        } {
            Ok(v) => v,
            Err(Errno { code }) => {
                if code == libc::EINTR {
                    Some(-1)
                } else if rt::sys::is_pwait2_unsupported(code) {
                    *mode = LinuxWaitMode::WaitMs;
                    None
                } else {
                    return Err(rt::sys::io_of(code, ""));
                }
            }
        };
        if let Some(value) = got {
            return Ok(value);
        }
    }
    Ok(
        match rt::raw::os::epoll_sys::epoll_wait_512(
            ep,
            batch,
            rt::sys::LINUX_POLL_BATCH as i32,
            rt::sys::poll_timeout_ms(timeout_ns),
        ) {
            Ok(v) => v,
            Err(Errno { code }) => {
                if code == libc::EINTR {
                    -1
                } else {
                    return Err(rt::sys::io_of(code, ""));
                }
            }
        },
    )
}

// std/sys/poll/backend.blood
/// Seeds a [[PollBudget]] from an already-sampled monotonic clock reading `now` (`0` pins
/// sleep-only accounting with `last_now == std.u64.MAX`).
#[inline]
pub(crate) fn poll_budget_start(timeout_ns: Option<u64>, now: u64) -> PollBudget {
    let inner: Option<WaitBudget> = match timeout_ns {
        None => None,
        Some(ns) => Some(rt::rt::wait_budget_start(ns, now, 0)),
    };
    PollBudget {
        inner,
        served: None,
    }
}

// std/sys/poll.blood
pub const WAKE_FLAG_INTERNAL: u32 = 2;

// std/sys/poll.blood
pub const WAKE_OFF_FLAGS: u64 = 44;

// std/sys/poll.blood
/// Opens `p`'s wake channel under `token` and stores its cell in `p.wake_cell`, answering the cell
/// with two references: `p`'s and the first [[std.sys.Waker]]'s.
pub(crate) fn wake_attach(p: &mut Poller, token: Token) -> Result<u64, IoError> {
    let cell: u64 = if p.fd == rt::sys::MOCK_QUEUE {
        rt::sys::wake_cell_new(rt::sys::WAKE_KIND_MOCK, -1, token.raw)
    } else if cfg!(target_os = "linux") {
        let efd: i32 = rt::sys::linux_open_eventfd(p.fd, p.shape, rt::sys::WAKE_CHANNEL_TOKEN)?;
        rt::sys::wake_cell_new(rt::sys::WAKE_KIND_EVENTFD, efd, token.raw)
    } else if cfg!(target_os = "macos") {
        rt::sys::darwin_register_wake(p.fd, token)?;
        rt::sys::wake_cell_new(rt::sys::WAKE_KIND_KQUEUE, p.fd, token.raw)
    } else {
        return Err(rt::sys::io_of(libc::ENOSYS, ""));
    };
    p.wake_cell = cell;
    Ok(cell)
}

// std/sys/poll/backend.blood
/// `timeout_ns` capped at `cap_ns`.
#[inline]
pub(crate) fn poll_cap_ns(timeout_ns: Option<u64>, cap_ns: u64) -> Option<u64> {
    match timeout_ns {
        None => Some(cap_ns),
        Some(ns) => Some(ns.min(cap_ns)),
    }
}

// std/sys/poll/backend.blood
/// Remaining timeout in nanoseconds, or `.None` for an unbounded wait.
#[inline]
pub(crate) fn poll_budget_left(b: PollBudget) -> Option<u64> {
    match b.inner {
        None => None,
        Some(wb) => Some(wb.rem),
    }
}

// std/sys/poll/backend.blood
/// Debits only strict forward clock progress (e.g. after [[std.rt.pool_block_hint]]) without
/// incrementing `stalled_retries` when the clock did not advance.
#[inline]
pub(crate) fn poll_budget_observe(b: PollBudget) -> PollBudget {
    let Some(wb) = b.inner else {
        return b;
    };
    let now = rt::sys::poll_budget_sample(wb);
    if now > wb.last_now {
        rt::sys::poll_budget_charge(b, now, None)
    } else {
        b
    }
}

// std/sys/poll/backend.blood
/// Charges one empty wait step against `std.rt.monotonic_ns()`. After repeated prompt zero-credit
/// returns with no clock progress, sleeps one bounded nap on a private stack word (already inside
/// `Poll.Live.wait`'s `enter_blocking(.Syscall)`), credits `.Some(nap)` into `served` (a completed
/// OS-timed sleep, never woken), and returns `true` for `napped`.
pub(crate) fn poll_budget_step(b: PollBudget, timed_out_ns: Option<u64>) -> (PollBudget, bool) {
    let Some(wb) = b.inner else {
        return (rt::sys::poll_budget_charge(b, 0, timed_out_ns), false);
    };
    let next = rt::sys::poll_budget_charge(b, rt::sys::poll_budget_sample(wb), timed_out_ns);
    let Some(nwb) = next.inner else {
        return (next, false);
    };
    let nap = rt::rt::wait_stalled_nap_ns(nwb);
    if nap == 0 {
        return (next, false);
    }
    let nap_word = rt::Atomic::new(0);
    rt::rt::park_u32_timeout(rt::rt::atomic_addr(&nap_word), 0, nap, nwb.last_now);
    let _ = rt::Atomic::into_inner(nap_word);
    (
        rt::sys::poll_budget_charge(next, rt::sys::poll_budget_sample(nwb), Some(nap)),
        true,
    )
}

// std/sys/poll/backend.blood
/// Timeout passed to one [[system_wait]] step. Every looping step is capped by
/// [[poll_served_cap_ns]] (`std.i32.MAX` ms) so a stalled clock cannot oversleep a single
/// `epoll_pwait2`/`kevent64` call beyond the credit it can record; a final `.Plain` call with
/// `rescue_ns == 0` passes `left` straight through.
#[inline]
pub(crate) fn poll_step_timeout(left: Option<u64>, mode: PollMode, rescue_ns: u64) -> Option<u64> {
    let base = match mode {
        PollMode::Plain | PollMode::Unscoped => left,
        PollMode::Live(slice_ns) => rt::sys::poll_cap_ns(left, slice_ns),
    };
    let capped = if rescue_ns == 0 {
        base
    } else {
        rt::sys::poll_cap_ns(base, rescue_ns)
    };
    if matches!(mode, PollMode::Plain) && rescue_ns == 0 {
        capped
    } else {
        rt::sys::poll_served_cap_ns(capped)
    }
}

// std/sys/poll/backend.blood
/// Combines kernel-timeout credits across slices of one `Poll.Live.wait`, keeping `.None` when
/// neither slice returned a genuine OS timeout.
#[inline]
pub(crate) fn poll_timeout_add(acc: Option<u64>, slice: Option<u64>) -> Option<u64> {
    match (acc, slice) {
        (None, None) => None,
        (Some(a), None) => Some(a),
        (None, Some(b)) => Some(b),
        (Some(a), Some(b)) => Some(rt::rt::add_sat_u64(a, b)),
    }
}

// std/sys/poll/backend.blood
/// Clamps accumulated timeout credit `served` to a finite `timeout_ns` (not the single-call
/// [[poll_served_cap_ns]] ceiling, so multi-slice waits above `std.i32.MAX` ms can still credit up
/// to `timeout_ns`). Unbounded waits keep `served` as-is.
#[inline]
pub(crate) fn poll_timeout_finish(served: Option<u64>, timeout_ns: Option<u64>) -> Option<u64> {
    let Some(total) = served else {
        return None;
    };
    let Some(ns) = timeout_ns else {
        return Some(total);
    };
    Some(total.min(ns))
}

// std/sys/poll.blood
pub const WAKE_CELL_ALIGN: u64 = 8;

// std/sys/poll.blood
pub const WAKE_OFF_REFS: u64 = 0;

// std/sys/poll.blood
pub(crate) fn wake_check_live(ok: bool) {
    assert!(ok);
}

// std/sys/poll.blood
pub const WAKE_NO_FD: u32 = 4294967295;

// std/sys/poll.blood
pub const WAKE_OFF_FD: u64 = 32;

// std/sys/poll.blood
pub const WAKE_OFF_KIND: u64 = 36;

// std/sys/poll.blood
pub const WAKE_INFLIGHT_MASK: u64 = 0xFFFF_FFFF_FFFF_FFF8;

// std/sys/poll.blood
pub const WAKE_OFF_CLOSE_WAIT: u64 = 40;

// std/sys/poll.blood
pub const WAKE_OFF_STATE: u64 = 8;

// std/sys/poll.blood
pub const WAKE_STATE_CLOSED: u64 = 2;

// std/sys/win_process/argv_env.blood
/// True when `path` ends with a native Win32 executable extension (`.exe` or `.com`,
/// case-insensitive, after stripping trailing ASCII spaces and dots that Windows normalizes
/// away) and carries no NTFS Alternate Data Stream colon. Rejects `.bat`, `.cmd`, `.vbs`,
/// `.js`, `.wsf`, `.msc`, `.txt`, extensionless files, and ADS paths such as `run.bat::$DATA`.
pub fn win_is_native_binary_extension(path: &str) -> bool {
    if rt::win_has_ads_colon(path) {
        return false;
    }
    match rt::winp_trimmed_ext3(path) {
        Some((b1, b2, b3)) => {
            (b1 == b'E' && b2 == b'X' && b3 == b'E') || (b1 == b'C' && b2 == b'O' && b3 == b'M')
        }
        None => false,
    }
}

// std/sys/signals.blood
/// One overflow slab: `next: u64` then `LINUX_TID_SLOTS` thread entries. Allocated zeroed the
/// first time a process holds watchers on more threads than the inline run, and kept afterwards,
/// so a later burst of threads pays no allocation.
pub const LINUX_TID_SLAB_BYTES: u64 =
    8 + (rt::sys::LINUX_TID_SLOTS * rt::sys::LINUX_TID_SLOT_BYTES);

// std/sys/signals.blood
pub const LINUX_TID_SLAB_WORDS: u64 = rt::sys::LINUX_TID_SLAB_BYTES / 8;

// std/sys/signals.blood
pub const SIG_TBL_STDERR_NOSIGPIPE: u64 =
    rt::sys::SIG_TBL_STDOUT_NOSIGPIPE + rt::sys::SIG_TBL_STDIO_NOSIGPIPE_SLOT_BYTES;

// std/sys/signals.blood
pub const SIG_TBL_STDOUT_NOSIGPIPE: u64 = rt::sys::SIG_TBL_SIGPIPE + rt::sys::SIG_TBL_SIGPIPE_BYTES;

// std/rt/libc.blood
/// [[rt_linux_syscall_gate_cached_at]] over `RtRoot[ROOT_LINUX_SYSCALL_GATE]` for `std.sys`.
#[inline]
pub(crate) fn linux_syscall_gate_cached(shift: u32, mut probe: impl FnMut() -> bool) -> bool {
    assert!(shift <= 30 && (shift & 1) == 0);
    let tag = rt::rt::rt_linux_syscall_gate_cached_at(
        rt::rt::root_at(rt::rt::ROOT_LINUX_SYSCALL_GATE),
        shift,
        || {
            if probe() {
                rt::rt::LINUX_SYSCALL_GATE_ALLOWED
            } else {
                rt::rt::LINUX_SYSCALL_GATE_UNAVAILABLE
            }
        },
    );
    tag == rt::rt::LINUX_SYSCALL_GATE_ALLOWED
}

// std/sys/poll/backend.blood
/// Live probe for `gate` via global and `libc.so` dynamic symbol lookup (not async-signal-safe).
#[cold]
pub(crate) fn linux_syscall_gate_probe_live(gate: LinuxSyscallGate) -> bool {
    rt::sys::linux_syscall_gate_probeable(
        gate,
        |name| rt::sys::linux_symbol(name),
        |name| rt::sys::linux_lib_symbol("libc.so", name),
    )
}

// std/sys/poll/backend.blood
/// Even bit offset (`0..=30`) of `gate` in `RtRoot[ROOT_LINUX_SYSCALL_GATE]`.
#[inline]
pub(crate) fn linux_syscall_gate_shift(gate: LinuxSyscallGate) -> u32 {
    match gate {
        LinuxSyscallGate::IoUring => 0,
        LinuxSyscallGate::Membarrier => 2,
        LinuxSyscallGate::Statx => 4,
    }
}

// std/sys/signals.blood
pub const SIG_TBL_STDIO_NOSIGPIPE_SLOT_BYTES: u64 = 8;

// std/rt/libc.blood
/// [[rt_linux_lib_symbol]] for `std.sys`: looks up `name` inside an already-loaded Linux shared
/// object `soname` and its `DT_NEEDED` tree (ignoring symbols interposed by the main executable
/// or unrelated libraries). Treat a non-zero result as a presence check only (never invoke the
/// pointer, as `dlclose` runs before returning).
pub(crate) fn linux_lib_symbol(soname: &str, name: &str) -> Option<u64> {
    rt::rt::rt_linux_lib_symbol(soname, name)
}

// std/rt/libc.blood
/// [[rt_dlsym_optional]] over `RTLD_DEFAULT` on Linux (the default global symbol scope, which can
/// also include the caller's local group on Bionic), for `std.sys`. Returns `0` off Linux.
pub(crate) fn linux_symbol(name: &str) -> u64 {
    if !cfg!(target_os = "linux") {
        return 0;
    }
    rt::rt::rt_dlsym_optional(rt::rt::LINUX_RTLD_DEFAULT, name)
}

// std/sys/poll.blood
pub const WAKE_OFF_TOKEN: u64 = 16;

// std/sys/poll.blood
pub const WAKE_FLAG_CANCEL: u32 = 1;

// std/sys/poll.blood
/// Clears a pending or retryable wake with `SeqCst` ordering (the poller half of the Dekker fence paired
/// with [[std.sys.Waker.wake]]'s `SeqCst` fence so a concurrent publish + coalesced `wake` is
/// always visible after `wait` returns). Answers whether there was a wake to deliver.
pub(crate) fn wake_clear_pending(cell: u64) -> bool {
    rt::sys::wake_replace_pending(cell, 0)
}

// std/sys/poll.blood
/// Clears `bits` in the cell's flag word and answers the word as it was.
pub(crate) fn wake_flags_take(cell: u64, bits: u32) -> u32 {
    let at: u64 = cell + rt::sys::WAKE_OFF_FLAGS;
    loop {
        let cur: u32 = rt::rt::atomic_load_at::<u32>(at, rt::sync::Ordering::Acquire);
        if (cur & bits) == 0 {
            break cur;
        }
        let (_, ok) = rt::rt::atomic_cas_at::<u32>(
            at,
            cur,
            cur & (!bits),
            rt::sync::Ordering::SeqCst,
            rt::sync::Ordering::Acquire,
        );
        if ok {
            break cur;
        }
    }
}

// std/sys/poll/backend.blood
/// Whether `errno` from `SYS_epoll_pwait2` means the kernel or seccomp filter does not allow it
/// (`ENOSYS` on Linux < 5.11, `EPERM` under legacy seccomp allowlists) and `wait` should fall
/// back to `epoll_wait`.
pub fn is_pwait2_unsupported(errno: i32) -> bool {
    rt::is_linux_syscall_unsupported(errno)
}

// std/sys/poll.blood
pub const WAKE_KIND_KQUEUE: u32 = 2;

// std/sys/poll.blood
pub const WAKE_KIND_MOCK: u32 = 0;

// std/sys/poll/backend.blood
/// Registers the persistent edge-cleared `EVFILT_USER` wake knote on Darwin `kq`.
pub(crate) fn darwin_register_wake(kq: i32, token: Token) -> Result<(), IoError> {
    let ch: Kevent64 = rt::sys::darwin_wake_register_change(token);
    let code: i32 = {
        let mut tries: u64 = 0;
        loop {
            let c = rt::sys::darwin_kevent_one(kq, ch);
            if c == libc::EINTR && tries < 8 {
                {
                    tries = tries + 1;
                    continue;
                };
            } else {
                break c;
            }
        }
    };
    if code != 0 {
        return Err(rt::sys::io_of(code, ""));
    };
    Ok(())
}

// std/sys/poll/backend.blood
/// Opens a Linux `eventfd(0, EFD_NONBLOCK | EFD_CLOEXEC)` and adds it to `ep` under `token`.
/// Closes the `eventfd` on any registration error so no descriptor leaks.
pub(crate) fn linux_open_eventfd(ep: i32, shape: EpollShape, token: Token) -> Result<i32, IoError> {
    if !cfg!(target_os = "linux") {
        return Err(rt::sys::io_of(libc::ENOSYS, ""));
    }
    {
        let efd: i32 = {
            let mut tries: u64 = 0;
            loop {
                let got: Option<i32> = match 'try_2: {
                    Ok(Some(
                        match rt::raw::os::epoll_sys::eventfd(0, rt::os::EFD_NONBLOCK_CLOEXEC) {
                            Ok(v) => v,
                            Err(e) => break 'try_2 Err(e),
                        },
                    ))
                } {
                    Ok(v) => v,
                    Err(Errno { code }) => {
                        if code == libc::EINTR && tries < 8 {
                            None
                        } else {
                            return Err(rt::sys::io_of(code, ""));
                        }
                    }
                };
                if let Some(value) = got {
                    break value;
                } else {
                    {
                        tries = tries + 1;
                        continue;
                    };
                }
            }
        };
        let ev: EpollEntry = rt::sys::ep_entry(shape, rt::os::EPOLLIN, token.raw);
        let add_code: i32 = match 'try_3: {
            match rt::raw::os::epoll_sys::epoll_ctl(ep, rt::os::EPOLL_CTL_ADD, efd, ev) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            Ok(0)
        } {
            Ok(v) => v,
            Err(Errno { code }) => code,
        };
        if add_code != 0 {
            rt::os::close_quiet(rt::os::from_raw(efd));
            return Err(rt::sys::io_of(add_code, ""));
        }
        Ok(efd)
    }
}

// std/sys/poll.blood
pub(crate) fn wake_cell_new(kind: u32, fd: i32, token: u64) -> u64 {
    let cell: u64 = rt::rt::cell_alloc_aligned(rt::sys::WAKE_CELL_BYTES, rt::sys::WAKE_CELL_ALIGN);
    rt::sys::wake_check_live(cell != 0);
    let raw_fd: u32 = if fd < 0 {
        rt::sys::WAKE_NO_FD
    } else {
        fd as u32
    };
    // Starts with 2 refs: one held by `Poller`, one by the first returned `Waker`.
    // Starts with 2 refs: one held by `Poller`, one by the first returned `Waker`.
    rt::rt::atomic_store_at::<u64>(
        cell + rt::sys::WAKE_OFF_REFS,
        2,
        rt::sync::Ordering::Relaxed,
    );
    rt::rt::atomic_store_at::<u64>(
        cell + rt::sys::WAKE_OFF_STATE,
        0,
        rt::sync::Ordering::Relaxed,
    );
    rt::rt::atomic_store_at::<u64>(
        cell + rt::sys::WAKE_OFF_TOKEN,
        token,
        rt::sync::Ordering::Relaxed,
    );
    rt::rt::atomic_store_at::<u64>(
        cell + rt::sys::WAKE_OFF_SIGNALS,
        0,
        rt::sync::Ordering::Relaxed,
    );
    rt::rt::atomic_store_at::<u32>(
        cell + rt::sys::WAKE_OFF_FD,
        raw_fd,
        rt::sync::Ordering::Relaxed,
    );
    rt::rt::atomic_store_at::<u32>(
        cell + rt::sys::WAKE_OFF_KIND,
        kind,
        rt::sync::Ordering::Relaxed,
    );
    rt::rt::atomic_store_at::<u32>(
        cell + rt::sys::WAKE_OFF_CLOSE_WAIT,
        0,
        rt::sync::Ordering::Relaxed,
    );
    rt::rt::atomic_store_at::<u32>(
        cell + rt::sys::WAKE_OFF_FLAGS,
        0,
        rt::sync::Ordering::Relaxed,
    );
    rt::rt::atomic_store_at::<u64>(
        cell + rt::sys::WAKE_OFF_WIN_READ,
        rt::sys::WAKE_NO_SOCK,
        rt::sync::Ordering::Relaxed,
    );
    rt::rt::atomic_store_at::<u64>(
        cell + rt::sys::WAKE_OFF_WIN_WRITE,
        rt::sys::WAKE_NO_SOCK,
        rt::sync::Ordering::Relaxed,
    );
    rt::sync::fence(rt::sync::Ordering::Release);
    cell
}

// std/sys/poll/backend.blood
/// Records one empty, non-interrupted wait or completed nap ending at monotonic reading `now`.
/// `credit_ns` is added to `served` and debited from `inner` when the clock failed, stood still, or
/// moved backward.
#[inline]
pub(crate) fn poll_budget_charge(b: PollBudget, now: u64, credit_ns: Option<u64>) -> PollBudget {
    let served = rt::sys::poll_timeout_add(b.served, credit_ns);
    let inner: Option<WaitBudget> = match b.inner {
        None => None,
        Some(wb) => Some(rt::rt::wait_budget_charge(wb, now, credit_ns.unwrap_or(0))),
    };
    PollBudget { inner, served }
}

// std/sys/poll/backend.blood
/// Samples `std.rt.monotonic_ns()` unless `wb` is pinned to sleep-only accounting (`std.u64.MAX`).
#[inline]
pub(crate) fn poll_budget_sample(wb: WaitBudget) -> u64 {
    if wb.last_now == u64::MAX {
        0
    } else {
        rt::rt::monotonic_ns()
    }
}

// std/sys/fs.blood
/// How many bytes `std.sys.Fs.copy_file` moves per read and write when it streams a file: one
/// fixed buffer, so the memory a copy costs never follows the file's size.
pub const COPY_CHUNK: u64 = 65_536;

// std/sys/signals.blood
pub const SIG_TBL_SIGPIPE_BYTES: u64 = 160;

// std/sys/poll/backend.blood
/// Whether `gate` may be invoked via raw `syscall(2)` given global and `libc.so` symbol lookups.
///
/// Assumes dynamic Bionic on Android (detected via `android_set_abort_message`; static Android is
/// unsupported). `IoUring` returns `false` unconditionally on Bionic because Android excludes it
/// from the app seccomp filter (and a future `libc.so` export could still stay blocklisted for
/// apps). Bionic never exports a `membarrier` wrapper, so `Membarrier` checks
/// `android_get_device_api_level` (introduced in `LIBC_Q`, API 29, the same release that added
/// `membarrier` to Bionic's common seccomp allowlist). Non-Bionic Linux (glibc/musl) skips
/// `libc_lookup` and returns `true`.
pub(crate) fn linux_syscall_gate_probeable(
    gate: LinuxSyscallGate,
    global_lookup: impl FnOnce(&str) -> u64,
    mut libc_lookup: impl FnMut(&str) -> Option<u64>,
) -> bool {
    if global_lookup(&rt::sys::BIONIC_MARKER_SYMBOL) == 0 {
        return true;
    }
    match gate {
        LinuxSyscallGate::IoUring => false,
        LinuxSyscallGate::Membarrier => {
            rt::sys::linux_libc_has_symbol("android_get_device_api_level", &mut libc_lookup)
        }
        LinuxSyscallGate::Statx => rt::sys::linux_libc_has_symbol("statx", &mut libc_lookup),
    }
}

// std/sys/poll/backend.blood
/// Symbol exported by Android Bionic's `libc.so` (absent on glibc and musl).
pub const BIONIC_MARKER_SYMBOL: &str = "android_set_abort_message";

// std/sys/poll/backend.blood
/// Whether `libc_lookup` reports `symbol` as present (non-zero) inside an opened `libc.so`.
pub(crate) fn linux_libc_has_symbol(
    symbol: &str,
    libc_lookup: impl FnOnce(&str) -> Option<u64>,
) -> bool {
    match libc_lookup(symbol) {
        Some(addr) => addr != 0,
        None => false,
    }
}

// std/sys/poll.blood
pub(crate) fn wake_replace_pending(cell: u64, replacement: u64) -> bool {
    let st_addr = cell + rt::sys::WAKE_OFF_STATE;
    let mask = rt::sys::WAKE_STATE_PENDING | rt::sys::WAKE_STATE_RETRY;
    loop {
        let cur: u64 = rt::rt::atomic_load_at::<u64>(st_addr, rt::sync::Ordering::Acquire);
        if (cur & mask) == 0 {
            rt::sync::fence(rt::sync::Ordering::SeqCst);
            break false;
        }
        let next = (cur & !mask) | replacement;
        let (_, ok) = rt::rt::atomic_cas_at::<u64>(
            st_addr,
            cur,
            next,
            rt::sync::Ordering::SeqCst,
            rt::sync::Ordering::Acquire,
        );
        if ok {
            break true;
        }
    }
}

// std/sys/poll/backend.blood
/// Darwin `Kevent64` change installing the persistent edge-cleared `EVFILT_USER` wake knote.
pub fn darwin_wake_register_change(token: Token) -> Kevent64 {
    Kevent64 {
        ident: rt::sys::WAKE_KQUEUE_IDENT,
        filter: rt::os::EVFILT_USER,
        flags: rt::os::EV_ADD | rt::os::EV_CLEAR,
        fflags: rt::os::NOTE_FFNOP,
        data: 0,
        udata: token.raw,
        ext: [0u64; 2],
    }
}

// std/sys/poll.blood
/// Offsets in a heap-pinned 64-byte, 8-aligned wake cell (one cache line):
/// - `0`: `refs: u64` — atomic strong refcount (1 held by `Poller` + 1 per live `Waker`).
/// - `8`: `state: u64` — bit 0 `WAKE_STATE_PENDING`, bit 1 `WAKE_STATE_CLOSED`,
///   bit 2 `WAKE_STATE_RETRY`, bits 3..63 in-flight syscalls.
/// - `16`: `token: u64` — immutable `Token.raw` reported in `PollEvent`.
/// - `24`: `signals: u64` — atomic count of uncoalesced wake attempts, including retries after a failed kernel signal.
/// - `32`: `fd: u32` — Linux `eventfd`, Darwin `kqueue`, or `WAKE_NO_FD` for mock/Windows.
/// - `36`: `kind: u32` — `WAKE_KIND_MOCK` / `WAKE_KIND_EVENTFD` / `WAKE_KIND_KQUEUE` / `WAKE_KIND_WINSOCK`.
/// - `40`: `close_wait: u32` — futex word (`park_u32` / `wake_all_u32`) for close barrier.
/// - `44`: `flags: u32` — `WAKE_FLAG_CANCEL` (a task scope's cancellation signalled the channel,
///   [[std.rt.poll_cancel_wake]]) and `WAKE_FLAG_INTERNAL` (no [[std.sys.Waker]] handed out yet:
///   the channel's events are drained and never reported).
/// - `48`: `win_read_sock: u64` — Windows loopback wake read `SOCKET` (`~0` on POSIX/mock).
/// - `56`: `win_write_sock: u64` — Windows loopback wake write `SOCKET` (`~0` on POSIX/mock).
pub const WAKE_CELL_BYTES: u64 = 64;

// std/sys/poll.blood
pub const WAKE_NO_SOCK: u64 = 0xFFFF_FFFF_FFFF_FFFF;

// std/sys/poll.blood
pub const WAKE_OFF_SIGNALS: u64 = 24;

// std/sys/poll.blood
pub const WAKE_OFF_WIN_READ: u64 = 48;

// std/sys/poll.blood
pub const WAKE_OFF_WIN_WRITE: u64 = 56;

// std/sys/poll.blood
pub const WAKE_STATE_PENDING: u64 = 1;

// std/sys/poll.blood
/// A failed trigger must allow another sender to retry. Preserve delivery if a drain
/// raced the syscall and the pending bit now belongs to a newer, successful wake.
pub const WAKE_STATE_RETRY: u64 = 4;

// std/sys/poll.blood
/// `Kevent64.ident` for the internal Darwin `EVFILT_USER` wake knote (`EVFILT_USER` has its own
/// ident namespace separate from `EVFILT_READ` / `EVFILT_WRITE` descriptors).
pub const WAKE_KQUEUE_IDENT: u64 = 0;

// std/os_sys_soundness_tests.blood
#[cfg(test)]
/// `leaf` under `is_windows`'s one-component rules: `0` when it is one leaf, else the `errno` it
/// was refused with.
#[cfg(test)]
pub(crate) fn leaf_code(is_windows: bool, leaf: &[u8]) -> i32 {
    match 'try_1: {
        match rt::os::validate_single_leaf_bytes_in(is_windows, leaf) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(0)
    } {
        Ok(v) => v,
        Err(Errno { code }) => code,
    }
}

// std/os_sys_soundness_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn assert_kevent_eof(ev: Kevent64, fd: i32, filter: i16, udata: u64) {
    assert_eq!(ev.ident, fd as u64);
    assert_eq!(ev.filter, filter);
    assert_eq!(ev.flags, rt::os::EV_EOF);
    assert_eq!(ev.udata, udata);
}

// std/os_sys_soundness_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn fill_until_would_block(fd: i32) -> Result<(), Errno> {
    let chunk = &mut rt::filled::<u8>(0, 4096)[..];
    loop {
        let done = match 'try_2: {
            let _ = match rt::raw::os::libc::write(fd, chunk) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(Errno { code }) => {
                if code == libc::EAGAIN {
                    true
                } else if code == libc::EINTR {
                    false
                } else {
                    return Err(Errno { code });
                }
            }
        };
        if done {
            break;
        }
    }
    Ok(())
}

// std/sys/fs/os.blood
/// Writes all of `bytes` to the file open as `fd` from offset `at`, as `Fs.write_at` does, but
/// without its per-write `fcntl(F_GETFL)` append probe on a host descriptor. The caller proves
/// `fd`'s *current* status flags carry no `O_APPEND`: it was opened with an [[std.sys.OpenHow]]
/// other than `Append` and nothing has set the flag since (`fcntl(F_SETFL)`). A descriptor the
/// active `std.sys.Fs` layer does not vouch for with `Fs.native_fd` (`MemFs`, `SimFs`, test
/// layers) goes through `Fs.write_at`. Fails `Invalid` past `MAX_FILE_LEN`, else the host error.
#[cfg(test)]
pub fn write_at_non_append_fd(fd: Fd, at: u64, bytes: &[u8]) -> Result<u64, IoError> {
    match rt::sys::fs::native_fd(fd) {
        Some(value) => rt::write_at_host(value.inner, at, bytes, false),
        None => rt::sys::fs::write_at(fd, at, bytes),
    }
}

// std/sys/fs/stat.blood
/// The `st_atim` of `st`: byte 32 on Darwin/Windows, byte 72 on Linux and WASM.
#[cfg(test)]
pub fn stat_atime(st: CStat) -> Timespec {
    rt::stat_timespec_at(st, rt::sys::stat_layout().atime_at)
}

// std/sys/fs/stat.blood
/// A `CStat` with only `st_mode` and `st_size` set, at the build target's offsets: what a fake
/// `fstat` reports.
#[cfg(test)]
pub fn stat_of(mode: u16, size: i64) -> CStat {
    let mut words: [i64; 18] = [0i64; 18];
    rt::sys::put_stat(&mut words, mode as u64 as i64, size);
    CStat { words }
}

// std/sys/dns.blood
/// Default `struct addrinfo` / `ADDRINFOA` layout for `os` (`.Linux` assumes glibc or musl).
#[cfg(test)]
pub fn addrinfo_layout_for_os(os: Os) -> AddrInfoLayout {
    let linux_order: bool = matches!(os, Os::Linux);
    AddrInfoLayout {
        size: 48,
        flags_off: 0,
        family_off: 4,
        socktype_off: 8,
        protocol_off: 12,
        addrlen_off: 16,
        addr_off: if linux_order { 24 } else { 32 },
        canonname_off: if linux_order { 32 } else { 24 },
        next_off: 40,
    }
}

// std/sys/fs/stat.blood
/// POSIX `st_rdev`: `u32` at byte 24 on Darwin, `u64` at byte 40 (x86_64 Linux, WASM) or byte 32
/// (aarch64 Linux), and `0` on Windows.
#[cfg(test)]
pub fn stat_rdev(st: CStat) -> u64 {
    let n: StatLayout = rt::sys::stat_layout();
    st.words[n.rdev_at as usize] as u64 & n.rdev_mask
}

// std/sys/fs/stat.blood
/// `wasi-libc`'s `struct stat` in words (`wasm32-wasip1`, 144 bytes, 8-byte aligned): matches
/// Linux x86_64 field offsets (`st_dev` 0, `st_ino` 8, `st_nlink` 16, `st_mode` 24, `st_uid` 28,
/// `st_gid` 32, `st_rdev` 40, `st_size` 48, `st_blocks` 64, `st_atim` 72, `st_mtim` 88,
/// `st_ctim` 104, trailing `long long __reserved[3]` at 120..143), with no `st_flags` or birth
/// time. Unlike Linux x86_64, `st_blksize` (56) and each `struct timespec.tv_nsec` are 32-bit
/// `long` followed by 4 bytes of padding, so timestamp readers sign-extend only the low 32 bits of
/// `words[at + 1]` on `.Wasm`.
#[cfg(test)]
pub fn wasi_stat_layout() -> StatLayout {
    StatLayout {
        dev_mask: 0xffffffffffffffff,
        rdev_at: 5,
        rdev_mask: 0xffffffffffffffff,
        mode_at: 3,
        mode_shift: 0,
        nlink_at: 2,
        nlink_shift: 0,
        nlink_mask: 0xffffffffffffffff,
        size_at: 6,
        blocks_at: 8,
        atime_at: 9,
        mtime_at: 11,
        ctime_at: 13,
        ino_at: 1,
        uid_at: 3,
        uid_shift: 32,
        gid_at: 4,
        gid_shift: 0,
        flags_at: 0,
        flags_shift: 0,
        birth_at: None,
    }
}

// std/sys/pal/win/paths.blood
/// The UTF-8 text of `units` up to its first NUL (or its end), or `Utf16Invalid { at }` at a
/// lone surrogate. A high surrogate must be followed by a low one; a low one alone is refused.
#[cfg(test)]
pub fn utf16_to_utf8(units: &Vec<u16>) -> Result<Str, Utf16Invalid> {
    rt::sys::utf16_slice_to_utf8(units)
}

// std/sys.blood
/// Sets `cmd`'s run budget: a child still running past `ns` nanoseconds is killed and the run
/// fails `IoError` (`TimedOut`).
#[cfg(test)]
pub fn timeout(cmd: &mut Command, ns: u64) {
    cmd.timeout_ns = ns;
}

// std/sys/process.blood
/// Runs `cmds` on this machine with at most `width` children alive at once (at least one),
/// updates `progress` and invokes `on_done(progress, output)` as each child finishes in
/// completion order, writing every `Output` into `out` in input order — the slot that could not
/// start included, as an `Exit.Unknown` the callback saw like any other. On POSIX that slot's
/// `on_done` runs before the next queued command launches, so a fail-fast callback never pays for
/// a command it asked not to start. (Windows' `win_batch_run` records such a slot only in `out`
/// and never through `progress`; matching this ordering there is deferred while
/// `std/sys/win_process.blood` is fenced.) Returning `false` from `on_done` stops launching
/// remaining queued commands while draining and reaping all in-flight children (unlaunched entries
/// keep `Exit.Unknown`). Returns `None` on success or `Some(err)` when a command could not start,
/// answered after the rest of the batch has run and after `out` holds every slot, so the error
/// never takes its neighbours' output with it. The batch's one
/// [[std.sys.Poll]] queue is opened before the first child and closed after the last, so no step
/// builds a queue of its own. Each child leads a process group of its own, so a kill takes what it
/// started too, and `SIGHUP`, `SIGINT` and `SIGTERM` are held back while the batch runs: one that
/// arrives kills and reaps every child's group, then lands, so a stopped caller leaves no orphans.
/// An error that stops the whole batch, such as a denied spawn, leaves `out` as it was.
#[cfg(test)]
pub fn run_batch_each(
    cmds: &Vec<Command>,
    width: u64,
    out: &mut Vec<Output>,
    progress: &mut BatchProgress,
    mut on_done: impl FnMut(&BatchProgress, &Output) -> bool,
) -> Option<IoError> {
    match rt::batch_run(cmds, width, true, progress, &mut on_done) {
        Ok(bytes) => {
            // Every slot lands in `out` first, including the one that could not start: the error
            // answers which command failed, it never takes the neighbours' output with it.
            // Every slot lands in `out` first, including the one that could not start: the error
            // answers which command failed, it never takes the neighbours' output with it.
            *out = rt::outputs_of(&bytes);
            rt::first_spawn_error(&bytes)
        }
        Err(err) => Some(err),
    }
}

// std/sys/host/dirs.blood
/// Current user's cache directory (`XDG_CACHE_HOME` -> `$HOME/.cache` on POSIX;
/// `LOCALAPPDATA` -> `$USERPROFILE\.cache` on Windows).
#[cfg(test)]
pub fn cache_dir() -> Option<Str> {
    rt::sys::cache_dir_for(rt::path::host_flavor())
}

// std/sys/host/dirs.blood
/// User cache directory under `flavor`: `XDG_CACHE_HOME` -> `$HOME/.cache` on POSIX;
/// `LOCALAPPDATA` -> `$USERPROFILE\.cache` on Windows.
#[cfg(test)]
pub fn cache_dir_for(flavor: PathFlavor) -> Option<Str> {
    let primary = match flavor {
        PathFlavor::Posix => rt::host_xdg_dir("XDG_CACHE_HOME"),
        PathFlavor::Windows => rt::sys::env::var_non_empty("LOCALAPPDATA"),
    };
    rt::dir_or_home(flavor, primary, ".cache")
}

// std/sys/host/dirs.blood
/// Current user's configuration directory (`XDG_CONFIG_HOME` -> `$HOME/.config` on POSIX;
/// `APPDATA` -> `LOCALAPPDATA` -> `$USERPROFILE\.config` on Windows).
#[cfg(test)]
pub fn config_dir() -> Option<Str> {
    rt::sys::config_dir_for(rt::path::host_flavor())
}

// std/sys/host/dirs.blood
/// User configuration directory under `flavor`: `XDG_CONFIG_HOME` -> `$HOME/.config` on POSIX;
/// `APPDATA` -> `LOCALAPPDATA` -> `$USERPROFILE\.config` on Windows.
#[cfg(test)]
pub fn config_dir_for(flavor: PathFlavor) -> Option<Str> {
    let primary = match flavor {
        PathFlavor::Posix => rt::host_xdg_dir("XDG_CONFIG_HOME"),
        PathFlavor::Windows => rt::first_env_non_empty("APPDATA", "LOCALAPPDATA"),
    };
    rt::dir_or_home(flavor, primary, ".config")
}

// std/sys/host/dirs.blood
/// Current user's home directory (`HOME` on POSIX; `USERPROFILE` -> `HOME` on Windows).
#[cfg(test)]
pub fn home_dir() -> Option<Str> {
    rt::sys::home_dir_for(rt::path::host_flavor())
}

// std/sys/host/dirs.blood
/// User home directory under `flavor`: `HOME` on POSIX; `USERPROFILE` then `HOME` on Windows.
#[cfg(test)]
pub fn home_dir_for(flavor: PathFlavor) -> Option<Str> {
    match flavor {
        PathFlavor::Posix => rt::sys::env::var_non_empty("HOME"),
        PathFlavor::Windows => rt::first_env_non_empty("USERPROFILE", "HOME"),
    }
}

// std/sys/host/dirs.blood
/// Current user's state directory (`XDG_STATE_HOME` -> `$HOME/.local/state` on POSIX;
/// `LOCALAPPDATA` on Windows). Ignores `XDG_STATE_HOME` unless it's an absolute path.
#[cfg(test)]
pub fn state_dir() -> Option<Str> {
    rt::sys::state_dir_for(rt::path::host_flavor())
}

// std/sys/host/dirs.blood
/// User state directory under `flavor`: `XDG_STATE_HOME` -> `$HOME/.local/state` on POSIX;
/// `LOCALAPPDATA` on Windows.
#[cfg(test)]
pub fn state_dir_for(flavor: PathFlavor) -> Option<Str> {
    match flavor {
        PathFlavor::Posix => rt::dir_or_home(
            PathFlavor::Posix,
            rt::host_xdg_dir("XDG_STATE_HOME"),
            ".local/state",
        ),
        PathFlavor::Windows => rt::sys::env::var_non_empty("LOCALAPPDATA"),
    }
}

// std/sys/process.blood
/// Builds a host shell command for `script` using [[std.path.host_flavor]].
#[cfg(test)]
pub fn shell_command(script: &str) -> Command {
    rt::sys::shell_command_for(rt::path::host_flavor(), script)
}

// std/sys/win_process/argv_env.blood
/// Builds the full Win32 `CreateProcessW` command line for `cmd`: uses `cmd.raw_win_args`
/// verbatim after the quoted `program` when set (preventing MSVCRT `\"` mangling on
/// `cmd.exe /d /s /c`), otherwise MSVCRT-quotes every entry in `cmd.args`.
#[cfg(test)]
pub fn win_command_line_for(cmd: &Command) -> Str {
    match &cmd.raw_win_args {
        Some(raw) => {
            let mut out: Str = Str::new();
            if rt::winp_needs_quoting(&cmd.program) {
                out.push_str("\"");
                out.push_str(&cmd.program);
                out.push_str("\"");
            } else {
                out.push_str(&cmd.program);
            }
            if !raw.is_empty() {
                out.push_str(" ");
                out.push_str(raw);
            }
            out
        }
        None => rt::sys::win_build_command_line(&cmd.program, &cmd.args),
    }
}

// std/sys/pal/win/host.blood
/// Computes the Win32 raw console input mode from `orig` by clearing processed input, canonical
/// line buffering, and echo (`ENABLE_PROCESSED_INPUT | ENABLE_LINE_INPUT | ENABLE_ECHO_INPUT`)
/// and setting `ENABLE_VIRTUAL_TERMINAL_INPUT` so Esc, arrow, and function keys arrive as VT
/// sequences through `ReadConsoleW`. All other bits (including `ENABLE_QUICK_EDIT_MODE`,
/// `ENABLE_EXTENDED_FLAGS`, and `ENABLE_WINDOW_INPUT`) stay untouched to preserve their behavior
/// for `ReadConsoleW` callers in raw mode (`restore` always writes back saved `orig`).
#[cfg(test)]
pub fn win_tty_raw_input_mode(orig: u32) -> u32 {
    let clear: u32 = rt::sys::WIN_ENABLE_PROCESSED_INPUT
        | rt::sys::WIN_ENABLE_LINE_INPUT
        | rt::sys::WIN_ENABLE_ECHO_INPUT;
    (orig & !clear) | rt::sys::WIN_ENABLE_VIRTUAL_TERMINAL_INPUT
}

// std/sys/pal/win/fs/io.blood
/// Classifies a Win32 `ReadFile` failure (`ok == 0`) from `(gle, got)`:
/// - `ERROR_MORE_DATA (234)` with `got > 0` on a message-mode named pipe delivers those `got` bytes.
/// - `ERROR_BROKEN_PIPE (109)`, `ERROR_HANDLE_EOF (38)`, `ERROR_NO_DATA (232)`, and
///   `ERROR_PIPE_NOT_CONNECTED (233)` report clean EOF (`0`).
/// - Every other error returns `None` so the caller maps `gle` via `win32_error_to_errno`.
#[cfg(test)]
pub fn win_read_fail_bytes(gle: u32, got: u32) -> Option<u64> {
    if gle == rt::WIN_ERR_MORE_DATA && got > 0 {
        return Some(got as u64);
    }
    if gle == rt::WIN_ERR_BROKEN_PIPE
        || gle == rt::WIN_ERR_HANDLE_EOF
        || gle == rt::WIN_ERR_NO_DATA
        || gle == rt::WIN_ERR_PIPE_NOT_CONNECTED
    {
        return Some(0);
    }
    None
}

// std/sys/dns.blood
/// Default layout for this OS tag ([[std.sys.addrinfo_layout_for_os]]). On `.Linux`, this uses
/// glibc/musl offsets (`ai_addr` at 24, `ai_canonname` at 32); Android's Bionic swaps those two
/// pointers (`ai_canonname` at 24, `ai_addr` at 32), so Linux-tagged callers parsing raw
/// `addrinfo` results with `AI_CANONNAME` unset select the swapped layout when the pointer at
/// offset 24 is null (musl may populate both slots).
#[cfg(test)]
pub fn addrinfo_layout() -> AddrInfoLayout {
    rt::sys::addrinfo_layout_for_os(target_os())
}

// std/sys/fs/stat.blood
/// The `st_birthtim` of `st` at `n`'s offsets: the one decode of the birth word, for a caller that
/// already holds the layout. A layout whose `birth_at` is `.None` answers `.None` without touching
/// `st` at all.
#[cfg(test)]
pub fn stat_birth_of(st: CStat, n: StatLayout) -> Option<Timespec> {
    match n.birth_at {
        Some(at) => Some(Timespec {
            sec: st.words[at as usize],
            nsec: st.words[(at + 1) as usize],
        }),
        None => None,
    }
}

// std/sys/pal/win/fs.blood
#[cfg(test)]
pub const WIN_REPARSE_TAG_APPEXECLINK: u32 = 0x8000_001B;

// std/sys/pal/win/fs.blood
#[cfg(test)]
pub const WIN_REPARSE_TAG_MOUNT_POINT: u32 = 0xA000_0003;

// std/sys/pal/win/fs.blood
#[cfg(test)]
pub const WIN_REPARSE_TAG_SYMLINK: u32 = 0xA000_000C;

// std/sys/pal/win/fs/convert.blood
/// Decodes a Win32 `REPARSE_DATA_BUFFER` from `FSCTL_GET_REPARSE_POINT` into its UTF-8 link
/// target for `IO_REPARSE_TAG_SYMLINK` and `IO_REPARSE_TAG_MOUNT_POINT`. Normalizes the NT
/// object prefix `\??\`: drive-absolute `\??\X:\...` becomes `X:\...`, `\??\UNC\...` (with a
/// non-empty, non-separator-leading tail) becomes `\\...`, and all other `\??\...` targets (such
/// as `\??\Volume{guid}\...` or `\??\C:`) become Win32 verbatim `\\?\...` paths instead of
/// relative ones. Returns `None` for non-symlink reparse points (such as
/// `IO_REPARSE_TAG_APPEXECLINK`) or malformed buffers.
#[cfg(test)]
pub fn win_decode_reparse_target(buf: &[u8], len: u64) -> Option<Str> {
    let n: u64 = if len <= buf.len() as u64 {
        len
    } else {
        buf.len() as u64
    };
    if n < 16 {
        return None;
    }
    let tag: u32 = load_u32_le(buf, 0);
    let path_base: u64 = if tag == rt::sys::WIN_REPARSE_TAG_SYMLINK {
        20
    } else if tag == rt::sys::WIN_REPARSE_TAG_MOUNT_POINT {
        16
    } else {
        return None;
    };
    if n < path_base {
        return None;
    }
    let sub_off: u64 = buf[8] as u64 | ((buf[9] as u64) << 8u64);
    let sub_len: u64 = buf[10] as u64 | ((buf[11] as u64) << 8u64);
    let prt_off: u64 = buf[12] as u64 | ((buf[13] as u64) << 8u64);
    let prt_len: u64 = buf[14] as u64 | ((buf[15] as u64) << 8u64);
    let (use_off, use_len): (u64, u64) = if prt_len > 0 {
        (prt_off, prt_len)
    } else {
        (sub_off, sub_len)
    };
    if ((use_off | use_len) & 1) != 0
        || use_off > n - path_base
        || use_len > n - path_base - use_off
    {
        return None;
    }
    let unit_count: u64 = use_len >> 1u64;
    let mut units: Vec<u16> = Vec::with_capacity(unit_count as usize);
    for i in 0u64..unit_count {
        let p: u64 = path_base + use_off + (i * 2);
        units.push(buf[p as usize] as u16 | ((buf[(p + 1) as usize] as u16) << 8u16));
    }
    let raw: Str = match rt::sys::utf16_to_utf8(&units) {
        Ok(v) => v,
        Err(Utf16Invalid { .. }) => return None,
    };
    Some(rt::win_normalize_verbatim_prefix(raw, "\\??\\"))
}

// std/sys/pal/win/fs/paths.blood
/// Joins relative UTF-8 path `rel` onto a `DirFd`'s wide `base_units`, collapsing `.` and `..`
/// segments cleanly so `\\?\` verbatim paths remain valid, and returning a NUL-terminated
/// `Vec<u16>`. If `rel` is already drive-absolute or UNC, ignores `base_units`. If `rel` is
/// root-relative (a single leading `/` or `\`), resolves it against `base_units`'s root. Preserves
/// a single trailing `\` past the root when a joined `rel` ends in a separator or `.` segment
/// (bare `..` does not append `\`).
#[cfg(test)]
pub fn win_join_wide_path(base_units: &[u16], rel: &str) -> Vec<u16> {
    if rt::win_rel_ignores_base(rel) {
        return rt::sys::to_win32_wide_path(rel);
    }
    let rel_w: Vec<u16> = rt::sys::utf8_to_utf16_nul(rel);
    let rel_len = if !rel_w.is_empty() {
        rel_w.len() as u64 - 1
    } else {
        0
    };
    let mut out: Vec<u16> = Vec::with_capacity((base_units.len() as u64 + rel_len + 4) as usize);
    for i in 0u64..base_units.len() as u64 {
        let u: u16 = base_units[i as usize];
        if u == 0 {
            break;
        }
        out.push(if u == 47 { 92 } else { u });
    }
    let mut root_len: u64 = rt::win_wide_slice_root_len(&out, out.len() as u64);
    if rel_len >= 1 && rt::win_u16_is_sep(rel_w[0]) {
        out.truncate(root_len as usize);
        if root_len == 0 || (root_len == 2 && rt::win_u16_is_ascii_alpha(out[0]) && out[1] == 58) {
            out.push(92);
            root_len += 1;
        }
    } else {
        while out.len() as u64 > root_len && out[out.len() - 1] == 92 {
            out.truncate(out.len() - 1);
        }
    }
    {
        let mut i: u64 = 0;
        loop {
            if i >= rel_len {
                break;
            }
            if rt::win_u16_is_sep(rel_w[i as usize]) {
                {
                    i = i + 1;
                    continue;
                };
            } else {
                let end: u64 = 'find_4: {
                    for j in i..rel_len {
                        if rt::win_u16_is_sep(rel_w[j as usize]) {
                            break 'find_4 j;
                        }
                    }
                    rel_len
                };
                let seg_len: u64 = end - i;
                if seg_len == 1 && rel_w[i as usize] == 46 {
                } else if seg_len == 2 && rel_w[i as usize] == 46 && rel_w[(i + 1) as usize] == 46 {
                    if out.len() as u64 > root_len {
                        let mut cut: u64 = out.len() as u64;
                        while cut > root_len && out[(cut - 1) as usize] != 92 {
                            cut -= 1;
                        }
                        if cut > root_len && out[(cut - 1) as usize] == 92 {
                            cut -= 1;
                        }
                        out.truncate(cut as usize);
                    }
                } else {
                    let is_drive_rel_root: bool = out.len() == 2 && root_len == 2 && out[1] == 58;
                    if !out.is_empty() && out[out.len() - 1] != 92 && !is_drive_rel_root {
                        out.push(92);
                    }
                    for k in i..end {
                        out.push(rel_w[k as usize]);
                    }
                }
                {
                    i = end;
                    continue;
                };
            }
        }
    }
    if rt::win_rel_has_trailing_dir(&rel_w, rel_len)
        && out.len() as u64 > root_len
        && out[out.len() - 1] != 92
    {
        out.push(92);
    }
    out.push(0);
    out
}

// std/sys/pal/win/fs/paths.blood
/// Converts a clean relative UTF-8 path `rel` into a backslash-separated UTF-16 buffer (NO
/// trailing NUL, NO leading backslash) suitable for `NtCreateFile`'s `OBJECT_ATTRIBUTES` with
/// `RootDirectory = dir_handle`. Returns `None` if `rel` is drive-absolute, UNC, starts with a
/// separator, or contains a `..` segment (those fall back to path join). Preserves a single
/// trailing `\` on non-empty output when `rel` ends in a separator or `.` segment (`"."` and
/// `"./"` yield empty `[]`).
#[cfg(test)]
pub fn win_nt_rel_wide(rel: &str) -> Option<Vec<u16>> {
    if rel.is_empty() {
        return None;
    }
    let rel_w: Vec<u16> = rt::sys::utf8_to_utf16_nul(rel);
    let n: u64 = if !rel_w.is_empty() {
        rel_w.len() as u64 - 1
    } else {
        0
    };
    if n == 0 {
        return None;
    }
    if rt::win_u16_is_sep(rel_w[0]) {
        return None;
    }
    if n >= 2 && rt::win_u16_is_ascii_alpha(rel_w[0]) && rel_w[1] == 58 {
        return None;
    }
    let mut out: Vec<u16> = Vec::with_capacity(n as usize);
    let ok: bool = {
        let mut i: u64 = 0;
        loop {
            if i >= n {
                break true;
            }
            if rt::win_u16_is_sep(rel_w[i as usize]) {
                {
                    i = i + 1;
                    continue;
                };
            } else {
                let end: u64 = 'find_2: {
                    for j in i..n {
                        if rt::win_u16_is_sep(rel_w[j as usize]) {
                            break 'find_2 j;
                        }
                    }
                    n
                };
                let seg_len: u64 = end - i;
                if seg_len == 1 && rel_w[i as usize] == 46 {
                } else if seg_len == 2 && rel_w[i as usize] == 46 && rel_w[(i + 1) as usize] == 46 {
                    break false;
                } else {
                    if !out.is_empty() {
                        out.push(92);
                    }
                    for k in i..end {
                        out.push(rel_w[k as usize]);
                    }
                }
                {
                    i = end;
                    continue;
                };
            }
        }
    };
    if ok && !out.is_empty() && rt::win_rel_has_trailing_dir(&rel_w, n) {
        out.push(92);
    }
    if !ok || (out.len() as u64 * 2) > 65534 {
        None
    } else {
        Some(out)
    }
}

// std/sys/pal/win/fs/convert.blood
/// Repacks a kernel `FILE_ID_BOTH_DIR_INFO` buffer `src[0..filled]` into `dst` using the target's
/// `DirentLayout` with zero heap allocations. Delegates to `win_pack_dir_info_step` at offset `0`.
#[cfg(test)]
pub fn win_pack_dir_info(src: &[u8], filled: u64, dst: &mut [u8]) -> u64 {
    rt::sys::win_pack_dir_info_step(src, 0, filled, dst).written
}

// std/sys/pal/win/fs/convert.blood
/// Incrementally repacks kernel `FILE_ID_BOTH_DIR_INFO` entries from `src[src_off..limit]` into
/// `dst` using the target's `DirentLayout` with zero heap allocations:
/// - Stores `FILE_ATTRIBUTE_HIDDEN` (`0x2`) as `1u8`/`0u8` in the unused reserved header byte
///   `dst[out_at + 8]` without altering `dtype` (`layout.type_at`).
/// - Skips and advances past `Malformed` entries (odd `name_bytes`, lone surrogates, empty names).
/// - Halts **without** advancing `next_off` on `NoSpace` so callers never drop entries when `dst`
///   is smaller than a kernel batch.
#[cfg(test)]
pub fn win_pack_dir_info_step(
    src: &[u8],
    src_off: u64,
    filled: u64,
    dst: &mut [u8],
) -> WinDirPackStep {
    let layout: DirentLayout = rt::sys::dirent_layout();
    let limit: u64 = if filled <= src.len() as u64 {
        filled
    } else {
        src.len() as u64
    };
    let mut off: u64 = if src_off <= limit { src_off } else { limit };
    let mut out_at: u64 = 0;
    loop {
        if off + rt::WIN_FIBDI_OFF_NAME > limit {
            break WinDirPackStep {
                written: out_at,
                next_off: limit,
                no_space: false,
            };
        }
        let next_off_rel: u64 = load_u32_le(src, off + rt::WIN_FIBDI_OFF_NEXT) as u64;
        let attrs: u32 = load_u32_le(src, off + rt::WIN_FIBDI_OFF_ATTRS);
        let name_bytes: u64 = load_u32_le(src, off + rt::WIN_FIBDI_OFF_NAME_LEN) as u64;
        let advance_off: u64 = if next_off_rel == 0 || next_off_rel > limit - off {
            limit
        } else {
            off + next_off_rel
        };
        if name_bytes < 2
            || (name_bytes & 1) != 0
            || off + rt::WIN_FIBDI_OFF_NAME + name_bytes > limit
        {
            off = advance_off;
            if off >= limit {
                break WinDirPackStep {
                    written: out_at,
                    next_off: limit,
                    no_space: false,
                };
            }
            continue;
        }
        let max_rec_space: u64 = (dst.len() as u64 - out_at) & !7;
        if max_rec_space <= layout.name_at + 1 {
            break WinDirPackStep {
                written: out_at,
                next_off: off,
                no_space: true,
            };
        }
        let unit_count: u64 = name_bytes >> 1u64;
        let avail_name: u64 = max_rec_space - layout.name_at - 1;
        let max_name: u64 = if avail_name < 65000 {
            avail_name
        } else {
            65000
        };
        match rt::win_decode_utf16le_into_slice(
            src,
            off + rt::WIN_FIBDI_OFF_NAME,
            unit_count,
            dst,
            out_at + layout.name_at,
            max_name,
        ) {
            Utf16Pack::Written(name_len) => {
                if name_len > 0 {
                    let raw_rec: u64 = layout.name_at + name_len + 1;
                    let reclen: u64 = (raw_rec + 7) & !7;
                    for z in 0u64..layout.name_at {
                        dst[(out_at + z) as usize] = 0;
                    }
                    for z in (layout.name_at + name_len)..reclen {
                        dst[(out_at + z) as usize] = 0;
                    }
                    // Directory records supply names and attributes only. Their 64-bit
                    // FileId is not a file identity; leave d_ino unavailable.
                    // Directory records supply names and attributes only. Their 64-bit
                    // FileId is not a file identity; leave d_ino unavailable.
                    dst[(out_at + 8) as usize] = if (attrs & rt::WIN_ATTR_HIDDEN) != 0 {
                        1
                    } else {
                        0
                    };
                    dst[(out_at + layout.rec_at) as usize] = (reclen & 255) as u8;
                    dst[(out_at + layout.rec_at + 1) as usize] = ((reclen >> 8u64) & 255) as u8;
                    if let Some(nl_at) = layout.namlen_at {
                        dst[(out_at + nl_at) as usize] = (name_len & 255) as u8;
                        dst[(out_at + nl_at + 1) as usize] = ((name_len >> 8u64) & 255) as u8;
                    }
                    let ea_or_tag: u32 = load_u32_le(src, off + rt::WIN_FIBDI_OFF_EA_SIZE);
                    let dtype: u8 = if rt::sys::win_is_symlink_or_junction(attrs, ea_or_tag) {
                        10
                    } else if (attrs & rt::WIN_ATTR_REPARSE_POINT) != 0
                        && ea_or_tag == rt::sys::WIN_REPARSE_TAG_APPEXECLINK
                    {
                        8
                    } else if (attrs & rt::WIN_ATTR_REPARSE_POINT) != 0 {
                        0
                    } else if (attrs & rt::WIN_ATTR_DIRECTORY) != 0 {
                        4
                    } else {
                        8
                    };
                    dst[(out_at + layout.type_at) as usize] = dtype;
                    out_at += reclen;
                }
                off = advance_off;
                if off >= limit {
                    break WinDirPackStep {
                        written: out_at,
                        next_off: limit,
                        no_space: false,
                    };
                }
            }
            Utf16Pack::Malformed => {
                off = advance_off;
                if off >= limit {
                    break WinDirPackStep {
                        written: out_at,
                        next_off: limit,
                        no_space: false,
                    };
                }
            }
            Utf16Pack::NoSpace => {
                break WinDirPackStep {
                    written: out_at,
                    next_off: off,
                    no_space: true,
                };
            }
        }
    }
}

// std/sys/pal/win/fs/paths.blood
/// Validates `units[0..len]` before calling `FindFirstFileW`:
/// - Rejects any Win32/DOS wildcard (`*`, `?`, `<`, `>`, `"`) past the `\\?\` verbatim prefix (index 2).
/// - Trims non-root trailing `\` / `/` separators.
/// - Rejects root paths and `.` / `..` leaves that `FindFirstFileW` cannot query cleanly.
#[cfg(test)]
pub fn win_check_find_fallback_path(units: &[u16], len: u64) -> WinFindPathCheck {
    let cap: u64 = if len <= units.len() as u64 {
        len
    } else {
        units.len() as u64
    };
    let mut n: u64 = 0;
    while n < cap && units[n as usize] != 0 {
        n += 1;
    }
    if n == 0 {
        return WinFindPathCheck::RootOrDot;
    }
    let has_verb: bool =
        n >= 4 && units[0] == 92 && units[1] == 92 && units[2] == 63 && units[3] == 92;
    let scan_from: u64 = if has_verb { 4 } else { 0 };
    for i in scan_from..n {
        let ch: u16 = units[i as usize];
        if ch == 42 || ch == 63 || ch == 60 || ch == 62 || ch == 34 {
            return WinFindPathCheck::Wildcard;
        }
    }
    let root_len: u64 = rt::win_wide_slice_root_len(units, n);
    let mut trimmed: u64 = n;
    while trimmed > root_len && rt::win_u16_is_sep(units[(trimmed - 1) as usize]) {
        trimmed -= 1;
    }
    if trimmed <= root_len {
        return WinFindPathCheck::RootOrDot;
    }
    let mut leaf_start: u64 = root_len;
    for i in root_len..trimmed {
        if rt::win_u16_is_sep(units[i as usize]) {
            leaf_start = i + 1;
        }
    }
    let leaf_len: u64 = trimmed - leaf_start;
    if leaf_len == 0
        || (leaf_len == 1 && units[leaf_start as usize] == 46)
        || (leaf_len == 2
            && units[leaf_start as usize] == 46
            && units[(leaf_start + 1) as usize] == 46)
    {
        return WinFindPathCheck::RootOrDot;
    }
    WinFindPathCheck::Ok(trimmed)
}

// std/sys/pal/win/fs/convert.blood
/// Fills `st` from `WIN32_FIND_DATAW` + verified `reparse_tag` (handle-denied locked-path
/// fallback where `identity` is `.None` and Win32 exposes only `ftCreationTime`, no `ChangeTime`).
#[cfg(test)]
pub fn win_fill_cstat_from_find(st: &mut CStat, data: WinFindDataW, reparse_tag: u32) {
    rt::win_fill_cstat_fields(
        st,
        None,
        data.attrs,
        reparse_tag,
        data.size_hi,
        data.size_lo,
        0,
        0,
        data.access_lo,
        data.access_hi,
        data.write_lo,
        data.write_hi,
        data.creation_lo,
        data.creation_hi,
    );
}

// std/sys/pal/win/fs/convert.blood
/// Fills `st` from `BY_HANDLE_FILE_INFORMATION` + verified `reparse_tag` + NTFS `alloc_bytes` +
/// optional NTFS/ReFS `FILE_BASIC_INFO.ChangeTime` (`change_time`).
///
/// When `change_time` is `.Some(ct)` (`ct > 0`, 100 ns intervals since 1601-01-01 UTC), `ctime`
/// reflects `FILE_BASIC_INFO.ChangeTime` — advancing on every data write, rename, attribute
/// update, and `SetFileTime` mtime restoration (POSIX `st_ctime` semantics). When `.None` (e.g.
/// FAT32/exFAT where `ChangeTime` is `0` or unsupported), falls back to `ftCreationTime`.
#[cfg(test)]
pub fn win_fill_cstat_from_info(
    st: &mut CStat,
    info: WinByHandleFileInfo,
    identity: Option<FileId>,
    reparse_tag: u32,
    alloc_bytes: u64,
    change_time: Option<i64>,
) {
    let (clo, chi): (u32, u32) = if let Some(ct) = change_time
        && ct > 0
    {
        let ct_u: u64 = ct as u64;
        ((ct_u & 0xFFFF_FFFF) as u32, (ct_u >> 32u64) as u32)
    } else {
        (info.creation_lo, info.creation_hi)
    };
    rt::win_fill_cstat_fields(
        st,
        identity,
        info.attrs,
        reparse_tag,
        info.size_hi,
        info.size_lo,
        alloc_bytes,
        info.nlink as u64,
        info.access_lo,
        info.access_hi,
        info.write_lo,
        info.write_hi,
        clo,
        chi,
    );
}

// std/sys/pal/win/fs/paths.blood
/// Validates a `FindFirstFileW` fallback result `(attrs, reserved0)` against `follow`,
/// trailing-separator trimming (`trimmed_len < path_len`), and unknown-tag reparse points:
/// - Unknown reparse tag (`FILE_ATTRIBUTE_REPARSE_POINT` with `reserved0 == 0`): fail closed.
/// - Trailing separator trimmed (`trimmed_len < path_len`):
///   - Non-directory (`(attrs & FILE_ATTRIBUTE_DIRECTORY) == 0`): fail `ENOTDIR` immediately.
///   - Symlink or junction (even for `lstat` / `NoFollow`): fail closed with `gle` (never return
///     `S_IFLNK` for `lstat("sym/")`).
/// - `Follow` on a symlink or junction: fail closed with `gle`.
#[cfg(test)]
pub fn win_find_fallback_decision(
    attrs: u32,
    reserved0: u32,
    follow: WinStatFollow,
    trimmed_len: u64,
    path_len: u64,
    gle: u32,
) -> WinFindFallbackOutcome {
    let is_rep: bool = (attrs & rt::WIN_ATTR_REPARSE_POINT) != 0;
    let tag: u32 = if is_rep { reserved0 } else { 0 };
    if is_rep && tag == 0 {
        return WinFindFallbackOutcome::Fail(rt::sys::win32_error_to_errno(gle));
    }
    let is_link: bool = rt::sys::win_is_symlink_or_junction(attrs, tag);
    if trimmed_len < path_len {
        if (attrs & rt::WIN_ATTR_DIRECTORY) == 0 {
            return WinFindFallbackOutcome::Fail(libc::ENOTDIR);
        }
        if is_link {
            return WinFindFallbackOutcome::Fail(rt::sys::win32_error_to_errno(gle));
        }
    }
    if matches!(follow, WinStatFollow::Follow) && is_link {
        return WinFindFallbackOutcome::Fail(rt::sys::win32_error_to_errno(gle));
    }
    WinFindFallbackOutcome::Accept(tag)
}

// std/sys/pal/win/fs/convert.blood
/// Resolves effective allocated bytes for `st_blocks`: preserves true NTFS `AllocationSize`
/// (including `0` for sparse holes, fully compressed 0-cluster files, and dehydrated cloud
/// placeholders) and substitutes `size` only for uncompressed, non-sparse, hydrated resident
/// files where NTFS reports `AllocationSize == 0`.
#[cfg(test)]
pub fn win_resolve_alloc_bytes(size: u64, alloc_bytes: u64, attrs: u32, reparse_tag: u32) -> u64 {
    if alloc_bytes == 0
        && size > 0
        && (attrs & rt::WIN_ATTR_NO_INLINE_ALLOC_MASK) == 0
        && (reparse_tag & 0xF000_0000) != 0x9000_0000
    {
        size
    } else {
        alloc_bytes
    }
}

// std/sys/pal/win/fs/meta.blood
/// FILE_ID_INFO contains a 64-bit volume serial and a 128-bit file number.
#[cfg(test)]
pub fn win_file_id_info(buf: &[u8]) -> Option<FileId> {
    if buf.len() as u64 != rt::WIN_FIDI_SIZE {
        return None;
    }
    let low = load_u64_le(buf, rt::WIN_FIDI_OFF_ID_LO);
    let high = load_u64_le(buf, rt::WIN_FIDI_OFF_ID_HI);
    if low == 0 && high == 0 {
        return None;
    }
    Some(FileId {
        dev: load_u64_le(buf, rt::WIN_FIDI_OFF_VOL),
        low,
        high,
    })
}

// std/sys/fs/stat.blood
/// Decodes `wasi-libc`'s `struct stat.st_ctim`: `tv_sec` (`i64`) at byte 104 (word 13) and
/// `tv_nsec` (`long`, signed 32-bit) at byte 112 (low 32 bits of word 14, ignoring the 4-byte
/// tail padding in the high half on little-endian `wasm32`).
#[cfg(test)]
pub fn stat_ctime_wasi(st: CStat) -> Timespec {
    rt::sys::stat_timespec_wasi(st, rt::sys::wasi_stat_layout().ctime_at)
}

// std/sys/fs/stat.blood
/// Decodes a `wasi-libc` `struct timespec` starting at word `at`: `tv_sec` (`i64`) at `at` and
/// `tv_nsec` (`long`, signed 32-bit) in the low 32 bits of `at + 1`, ignoring the 4-byte tail
/// padding in the high half on little-endian `wasm32`.
#[cfg(test)]
pub fn stat_timespec_wasi(st: CStat, at: u64) -> Timespec {
    let nsec: i64 = (st.words[(at + 1) as usize] as u64 & 0xffff_ffff) as u32 as i32 as i64;
    Timespec {
        sec: st.words[at as usize],
        nsec,
    }
}

// std/sys/pal/win/fs/convert.blood
/// Converts a Win32 `FILETIME` (`lo`, `hi`, 100 ns intervals since 1601-01-01 UTC) to a Unix
/// `(tv_sec, tv_nsec)` pair (`0 <= tv_nsec < 1_000_000_000`).
#[cfg(test)]
pub fn win_filetime_to_timespec(lo: u32, hi: u32) -> (i64, i64) {
    let ticks: u64 = ((hi as u64) << 32u64) | lo as u64;
    if ticks == 0 {
        return (0, 0);
    }
    if ticks >= rt::WIN_EPOCH_TICKS {
        let diff: u64 = ticks - rt::WIN_EPOCH_TICKS;
        let sec: i64 = (diff / 10_000_000) as i64;
        let nsec: i64 = ((diff % 10_000_000) * 100) as i64;
        (sec, nsec)
    } else {
        let diff: u64 = rt::WIN_EPOCH_TICKS - ticks;
        let whole: u64 = diff / 10_000_000;
        let rem: u64 = diff % 10_000_000;
        if rem == 0 {
            (-(whole as i64), 0)
        } else {
            (-((whole + 1) as i64), ((10_000_000 - rem) * 100) as i64)
        }
    }
}

// std/sys/pal/win/fs/convert.blood
/// Converts a Unix timestamp in signed nanoseconds (matching [[std.time.Timestamp]], 1677..2262)
/// to a Win32 `FILETIME` tick count (100 ns intervals since 1601-01-01 UTC), flooring negative
/// sub-100-ns remainders to match [[std.sys.win_filetime_to_timespec]]. Every `i64` nanosecond
/// value lies strictly after 1601-01-01 and fits in a positive `i64`.
#[cfg(test)]
pub fn win_timestamp_to_filetime_ticks(ns: i64) -> i64 {
    let q: i64 = ns / 100;
    let r: i64 = ns % 100;
    let rel: i64 = if r < 0 { q - 1 } else { q };
    rt::WIN_EPOCH_TICKS as i64 + rel
}

// std/sys/pal/win/paths.blood
/// `path` as the NUL-terminated UTF-16 a Win32 `*W` call takes, with every `/` written as `\\`.
/// When a normalized absolute path is 248 UTF-16 units or more (and has no `.`/`..` segments),
/// adds the Win32 verbatim prefix: `\\?\` for drive-absolute paths (`C:\...`) and `\\?\UNC\`
/// for UNC paths (`\\server\share\...`). Already-prefixed (`\\?\`, `\\.\`) and relative paths
/// are never double-prefixed or corrupted. The returned list always ends in one `0u16` and is
/// built in a single `Vec<u16>` allocation.
#[cfg(test)]
pub fn to_win32_wide_path(path: &str) -> Vec<u16> {
    let is_verbatim: bool = rt::path::win_is_verbatim_path(path);
    if path.len() < 248 {
        let mut out: Vec<u16> = Vec::with_capacity(path.len() + 1);
        let _ = rt::sys::win_push_utf8_into_vec(path, 0, !is_verbatim, &mut out);
        return out;
    }
    let (utf16_len, has_dot, _): (u64, bool, u64) = rt::sys::win_utf8_scan_stats(path);
    let kind: WinLongPrefix = rt::path::win_long_prefix(path, utf16_len, has_dot);
    let final_len: u64 = match kind {
        WinLongPrefix::None => utf16_len,
        WinLongPrefix::Drive => utf16_len + 4,
        WinLongPrefix::Unc => utf16_len + 6,
    };
    let mut out: Vec<u16> = Vec::with_capacity((final_len + 1) as usize);
    let byte_start: u64 = rt::sys::win_push_prefix_vec(kind, &mut out);
    let _ = rt::sys::win_push_utf8_into_vec(path, byte_start, !is_verbatim, &mut out);
    out
}

// std/sys/pal/win/paths.blood
/// Appends the UTF-8 encoding of every code unit in `units` to `out`, preserving leading and
/// embedded `U+0000` (`0u16` -> `0x00u8`) instead of stopping at NUL.
///
/// Carries a surrogate pair across chunk boundaries via `pending_hi` (`0u16` when no high
/// surrogate is pending, or `0xD800..=0xDBFF` from the previous chunk's final unit):
/// - If `pending_hi != 0u16` and `units.len > 0`, `units[0]` must be a low surrogate
///   (`0xDC00..=0xDFFF`); pairs them into the 4-byte UTF-8 scalar and clears `pending_hi`.
/// - If `units` ends on a high surrogate at `units.len - 1`, stores it in `pending_hi` for the
///   next chunk rather than failing.
/// - Fails `Utf16Invalid { at }` on any lone low surrogate, unpaired high surrogate, or invalid
///   non-zero `pending_hi`, restoring `out` and `pending_hi` to their entry values.
#[cfg(test)]
pub fn utf16_decode_chunk_into(
    units: &[u16],
    pending_hi: &mut u16,
    out: &mut Bytes,
) -> Result<(), Utf16Invalid> {
    if *pending_hi != 0 && !rt::utf16::is_high_surrogate(*pending_hi) {
        return Err(Utf16Invalid { at: 0 });
    }
    let n: u64 = units.len() as u64;
    if n == 0 {
        return Ok(());
    }
    let saved_len: u64 = out.len() as u64;
    let saved_pending: u16 = *pending_hi;
    bytes_reserve(out, n);
    let start: u64 = if *pending_hi != 0 {
        let lo: u16 = units[0];
        if !rt::utf16::is_low_surrogate(lo) {
            return Err(Utf16Invalid { at: 0 });
        }
        let _ = rt::bytes::bytes_::push_scalar(out, rt::utf16::surrogate_scalar(*pending_hi, lo));
        *pending_hi = 0;
        1
    } else {
        0
    };
    {
        let mut i: u64 = start;
        loop {
            if i >= n {
                break;
            }
            let u: u16 = units[i as usize];
            if u < 0x80 {
                rt::push_byte(out, u as u8);
                {
                    i = i + 1;
                    continue;
                };
            } else if rt::utf16::is_high_surrogate(u) {
                if i + 1 >= n {
                    *pending_hi = u;
                    break;
                }
                let lo: u16 = units[(i + 1) as usize];
                if !rt::utf16::is_low_surrogate(lo) {
                    rt::bytes::bytes_::truncate_zeroize(out, saved_len);
                    *pending_hi = saved_pending;
                    return Err(Utf16Invalid { at: i });
                }
                let _ = rt::bytes::bytes_::push_scalar(out, rt::utf16::surrogate_scalar(u, lo));
                {
                    i = i + 2;
                    continue;
                };
            } else if rt::utf16::is_low_surrogate(u) {
                rt::bytes::bytes_::truncate_zeroize(out, saved_len);
                *pending_hi = saved_pending;
                return Err(Utf16Invalid { at: i });
            } else {
                let _ = rt::bytes::bytes_::push_scalar(out, u as u32);
                {
                    i = i + 1;
                    continue;
                };
            }
        }
    };
    Ok(())
}

// std/sys/pal/win/paths.blood
/// Finalizes a chunked UTF-16 decode at end-of-stream, failing `Utf16Invalid { at: 0 }` if a
/// trailing high surrogate is still pending in `pending_hi`.
#[cfg(test)]
pub fn utf16_decode_finish(pending_hi: u16) -> Result<(), Utf16Invalid> {
    if pending_hi != 0 {
        return Err(Utf16Invalid { at: 0 });
    };
    Ok(())
}

// std/sys/poll_tests.blood
#[cfg(test)]
/// The caller the platform plan needs, checked under `--strict`: it opens a queue through
/// `std.sys.Poll`, registers a descriptor under its own token, waits into the list it owns, and
/// closes the queue, with no `provide` and no refused `borrowed_view`.
#[cfg(test)]
pub(crate) fn caller_open_register_wait() -> Result<(), IoError> {
    let mut p: Poller = rt::sys::poll::open()?;
    rt::sys::poll::register(
        &mut p,
        0,
        Token { raw: 1 },
        rt::Interest::of(InterestFlag::Readable),
    )?;
    let mut out: Vec<PollEvent> = Vec::with_capacity(8);
    let ready: u64 = rt::sys::poll::wait(&mut p, &mut out, Some(0))?;
    let _ = ready;
    rt::sys::poll::close(&mut p)
}

// std/sys/poll/test_layer.blood
/// How many descriptors `p` holds.
#[cfg(test)]
pub fn test_poll_count(p: &Poller) -> u64 {
    p.regs.len() as u64
}

// std/sys/poll/test_layer.blood
/// The timeout the last wait on `p` was asked for.
#[cfg(test)]
pub fn test_poll_last_timeout(p: &Poller) -> Option<u64> {
    p.last_timeout
}

// std/sys/poll/test_layer.blood
/// Says what a [[std.sys.Poll.Test]] reports for `fd` on the next `wait` as a
/// [[std.sys.ReadySet]]; [[std.sys.ReadySet.empty]] makes it quiet again. Each readiness is
/// reported once, so the next wait must be told again.
#[cfg(test)]
pub fn test_poll_ready(p: &mut Poller, fd: i32, ready: ReadySet) -> Result<(), IoError> {
    rt::sys::test_require_mock(p)?;
    match rt::sys::test_find(p, fd) {
        None => Err(rt::sys::io(IoKind::NotFound, "")),
        Some(at) => {
            let reg: PollReg = p.regs[at as usize];
            p.regs[at as usize] = PollReg {
                fd: reg.fd,
                token: reg.token,
                interest: reg.interest,
                ready,
            };
            Ok(())
        }
    }
}

// std/sys/poll/test_layer.blood
/// Whether `fd` is registered in `p`.
#[cfg(test)]
pub fn test_poll_registered(p: &Poller, fd: i32) -> bool {
    matches!(rt::sys::test_find(p, fd), Some(_))
}

// std/sys/poll/test_layer.blood
/// How many waits `p` has served.
#[cfg(test)]
pub fn test_poll_waits(p: &Poller) -> u64 {
    p.waits
}

// std/sys/poll/backend.blood
/// Uncounted Darwin `Kevent64` change shared by [[std.sys.darwin_wake_trigger_change]] and the
/// `std.rt` wake path.
#[inline]
#[cfg(test)]
pub fn darwin_wake_trigger_change(token: Token) -> Kevent64 {
    Kevent64 {
        ident: rt::sys::WAKE_KQUEUE_IDENT,
        filter: rt::os::EVFILT_USER,
        flags: 0,
        fflags: rt::os::NOTE_TRIGGER,
        data: 0,
        udata: token.raw,
        ext: [0u64; 2],
    }
}

// std/sys/poll.blood
#[cfg(test)]
pub(crate) fn wake_cell_new_win(read_sock: u64, write_sock: u64, token: u64) -> u64 {
    let cell: u64 = rt::sys::wake_cell_new(rt::sys::WAKE_KIND_WINSOCK, -1, token);
    rt::rt::atomic_store_at::<u64>(
        cell + rt::sys::WAKE_OFF_WIN_READ,
        read_sock,
        rt::sync::Ordering::Relaxed,
    );
    rt::rt::atomic_store_at::<u64>(
        cell + rt::sys::WAKE_OFF_WIN_WRITE,
        write_sock,
        rt::sync::Ordering::Relaxed,
    );
    rt::sync::fence(rt::sync::Ordering::Release);
    cell
}

// std/sys/poll.blood
#[cfg(test)]
pub(crate) fn waker_make(ptr: u64) -> Waker {
    Waker {
        cell: rt::AtomicCell::new(ptr),
    }
}

// std/sys/poll.blood
/// Conventional sentinel token for a [[std.sys.Poller]]'s cross-thread [[std.sys.Waker]].
/// Callers may pass any [[std.sys.Token]] to [[std.sys.Poller.waker]].
#[cfg(test)]
pub const WAKE_TOKEN: Token = Token {
    raw: 18446744073709551615,
};

// std/sys/poll_tests.blood
#[cfg(test)]
/// Helper verifying at compile time that a type satisfies both `Portable` and `Shareable`.
#[cfg(test)]
pub(crate) fn assert_portable_shareable<T: Send + Sync>(_x: &T) {}

// std/sys/poll/test_layer.blood
/// How many uncoalesced `0 -> 1` wake transitions `p`'s waker has issued (`0` if none attached).
#[cfg(test)]
pub fn test_poll_wake_signals(p: &Poller) -> u64 {
    if p.wake_cell == 0 {
        0
    } else {
        rt::rt::atomic_load_at::<u64>(
            p.wake_cell + rt::sys::WAKE_OFF_SIGNALS,
            rt::sync::Ordering::Relaxed,
        )
    }
}

// std/sys/poll/backend.blood
/// How a new Linux queue waits, from `global_lookup` and Bionic's own `libc.so` (`libc_lookup`).
/// Bionic exports `epoll_pwait2` from API 35, matching the seccomp allowlist.
#[cfg(test)]
pub(crate) fn linux_wait_mode(
    mut global_lookup: impl FnMut(&str) -> u64,
    mut libc_lookup: impl FnMut(&str) -> Option<u64>,
) -> LinuxWaitMode {
    if rt::linux_syscall_probeable("epoll_pwait2", &mut global_lookup, &mut libc_lookup) {
        LinuxWaitMode::Pwait2
    } else {
        LinuxWaitMode::WaitMs
    }
}

// std/sys/pal/win/net.blood
/// Winsock `WSAPoll` event and revent bit flags (`<winsock2.h>`).
/// Note that `WSA_POLLNVAL` is `0x0004` — the same numeric value as POSIX `POLLOUT` — so Windows
/// code must never pass `std.os.POLLOUT` to `WSAPoll`.
#[cfg(test)]
pub const WSA_POLLERR: i16 = 0x0001;

// std/sys/pal/win/net.blood
#[cfg(test)]
pub const WSA_POLLHUP: i16 = 0x0002;

// std/sys/pal/win/net.blood
#[cfg(test)]
pub const WSA_POLLNVAL: i16 = 0x0004;

// std/sys/pal/win/net.blood
#[cfg(test)]
pub const WSA_POLLRDNORM: i16 = 0x0100;

// std/sys/pal/win/net.blood
#[cfg(test)]
pub const WSA_POLLWRNORM: i16 = 0x0010;

// std/sys/pal/win/poll.blood
/// Converts `timeout_ns` into the signed millisecond `INT` timeout `WSAPoll` expects:
/// - `None` -> `-1` (wait indefinitely)
/// - `Some(0)` -> `0` (non-blocking probe)
/// - `Some(ns > 0)` -> ceiling-rounded milliseconds clamped to `i32::MAX` (`2_147_483_647`),
///   never overflowing into negative / `INFINITE` (`-1`).
#[cfg(test)]
pub fn win_poll_timeout_ms(timeout_ns: Option<u64>) -> i32 {
    match timeout_ns {
        None => -1,
        Some(ns) => {
            if ns == 0 {
                0
            } else {
                let whole: u64 = ns / 1_000_000;
                let ms: u64 = if ns % 1_000_000 > 0 { whole + 1 } else { whole };
                if ms > 2_147_483_647 {
                    2_147_483_647
                } else {
                    ms as i32
                }
            }
        }
    }
}

// std/sys/pal/win/poll.blood
/// Translates one `WSAPoll` `revents` mask for `token` into a [[std.sys.PollEvent]].
/// `WSA_POLLHUP` reads as `readable` too (matching POSIX `epoll`/`kqueue`), and `WSA_POLLERR` /
/// `WSA_POLLNVAL` set `error` (and wake both read and write waiters so failed non-blocking
/// connects never stall).
#[cfg(test)]
pub fn win_wsa_event_of(token: Token, revents: i16) -> PollEvent {
    let hangup: bool = (revents & rt::sys::WSA_POLLHUP) != 0;
    let failed: bool = (revents & (rt::sys::WSA_POLLERR | rt::sys::WSA_POLLNVAL)) != 0;
    PollEvent {
        token,
        readable: (revents & rt::sys::WSA_POLLRDNORM) != 0 || hangup || failed,
        writable: (revents & rt::sys::WSA_POLLWRNORM) != 0 || failed,
        hangup,
        error: failed,
    }
}

// std/sys/pal/win/poll.blood
/// Translates a [[std.sys.Interest]] to Winsock2 `WSAPoll` event flags (`WSA_POLLRDNORM` and/or
/// `WSA_POLLWRNORM`). Rejecting `InterestFlag.Edge` happens at registration/modification before calling this.
#[cfg(test)]
pub fn win_wsa_events(interest: Interest) -> i16 {
    let mut ev: i16 = 0;
    if interest.contains(InterestFlag::Readable) {
        ev = ev | rt::sys::WSA_POLLRDNORM;
    }
    if interest.contains(InterestFlag::Writable) {
        ev = ev | rt::sys::WSA_POLLWRNORM;
    }
    ev
}

// std/sys/pal/win/poll.blood
/// Scans `fds`/`meta` starting at `cursor` (round-robin), appending up to `batch_max` ready
/// events into `out` with zero heap allocations. Returns `(next_cursor, wake_ready)`:
/// - `next_cursor` advances past the last visited ready entry when capped by `batch_max`,
///   guaranteeing no socket starves when more than [[std.sys.POLL_BATCH]] sockets stay ready.
/// - `wake_ready` is `true` iff the poller's private wake slot (`meta[i].is_wake`) was emitted in
///   this batch (distinguished by slot identity, never by `Token` value).
#[cfg(test)]
pub fn win_poll_collect(
    fds: &[WsaPollFd],
    meta: &[WinPollMeta],
    cursor: u64,
    batch_max: u64,
    out: &mut Vec<PollEvent>,
) -> (u64, bool) {
    let n: u64 = if fds.len() < meta.len() {
        fds.len() as u64
    } else {
        meta.len() as u64
    };
    if n == 0 || batch_max == 0 {
        return (0, false);
    }
    let start: u64 = cursor % n;
    let mut wake_ready: bool = false;
    let mut emitted: u64 = 0;
    let mut next_cursor: u64 = start;
    for step in 0u64..n {
        if emitted >= batch_max {
            break;
        }
        let idx: u64 = (start + step) % n;
        let rev: i16 = fds[idx as usize].revents;
        if rev != 0 {
            let m: WinPollMeta = meta[idx as usize];
            if m.is_wake {
                wake_ready = true;
                out.push(PollEvent {
                    token: m.token,
                    readable: true,
                    writable: false,
                    hangup: false,
                    error: false,
                });
            } else {
                out.push(rt::sys::win_wsa_event_of(m.token, rev));
            }
            emitted = emitted + 1;
            next_cursor = (idx + 1) % n;
        }
    }
    (next_cursor, wake_ready)
}

// std/sys/poll_tests.blood
#[cfg(test)]
/// Forks a waiter that blocks in a [[std.sys.Poll.Live]] wait (`wait_timers` on a far timer when
/// `timers`, else `wait` with a 20 s timeout) and cancels the scope 50 ms after the waiter says it
/// is about to block, through `Tasks.Deterministic` for `PollCancelVia.Det` (which also signals the
/// wake channel natively). Answers the events reported and how long the wait took.
#[cfg(test)]
pub(crate) fn poll_cancel_round(
    about: &Atomic<u64>,
    timers: bool,
    via: PollCancelVia,
) -> (u64, u64) {
    rt::tasks::scope(|scope_1__| {
        let tok = rt::tasks::scope_token();
        let waiter: rt::tasks::Task<'_, Result<(u64, u64), std::convert::Infallible>> = scope_1__
            .fork(move || -> Result<_, std::convert::Infallible> {
                Ok(
                    match 'try_2: {
                        let mut p: Poller = match rt::sys::poll::open() {
                            Ok(v) => v,
                            Err(e) => break 'try_2 Err(e),
                        };
                        let mut heap: TimerHeap = rt::TimerHeap::new();
                        if timers {
                            heap.set(3, Some(rt::sys::clock::now() + 20000000000));
                        }
                        let mut out: Vec<PollEvent> = Vec::with_capacity(4);
                        about.store(1, rt::sync::Ordering::Release);
                        let t0: u64 = now_ns();
                        let n: u64 = if timers {
                            match rt::sys::poll::wait_timers(&mut p, &mut heap, &mut out, None) {
                                Ok(v) => v,
                                Err(e) => break 'try_2 Err(e),
                            }
                        } else {
                            match rt::sys::poll::wait(&mut p, &mut out, Some(20000000000)) {
                                Ok(v) => v,
                                Err(e) => break 'try_2 Err(e),
                            }
                        };
                        let took: u64 = now_ns() - t0;
                        match rt::sys::poll::close(&mut p) {
                            Ok(v) => v,
                            Err(e) => break 'try_2 Err(e),
                        };
                        Ok((n + out.len() as u64, took))
                    } {
                        Ok(v) => v,
                        Err(IoError { .. }) => (99, 0),
                    },
                )
            });
        let mut spins = 0u64;
        while about.load(rt::sync::Ordering::Acquire) == 0 && spins < 5000 {
            spins = spins + 1;
            let _ = tok.wait_timeout(1000000);
        }
        let _ = tok.wait_timeout(50000000);
        if matches!(via, PollCancelVia::Det) {
            {
                let _layer_4 = rt::tasks::deterministic();

                tok.cancel();
            }
        } else {
            tok.cancel();
        }
        match waiter.join() {
            Ok(v) => v,
            Err(_) => (98, 0),
        }
    })
}

// std/sys/poll.blood
/// Ends a [[std.sys.Poll.Live]] wait whose task scope was cancelled: `std.tasks` calls it from a
/// native cancel for the wait node armed on that scope, while the waiting thread still holds the
/// queue (its wait has not returned, so the cell is alive). Sets `WAKE_FLAG_CANCEL` and signals the
/// kernel channel through the same in-flight barrier as [[std.sys.Waker.wake]], but never sets
/// `WAKE_STATE_PENDING`, so the wait returns early and reports no event for it ([[wake_consume]]).
#[cfg(test)]
pub fn poll_cancel_wake(cell: u64) {
    let _ = rt::rt::atomic_fetch_or_at::<u32>(
        cell + rt::sys::WAKE_OFF_FLAGS,
        rt::sys::WAKE_FLAG_CANCEL,
        rt::sync::Ordering::SeqCst,
    );
    let kind = rt::sys::wake_cell_kind(cell);
    if kind == rt::sys::WAKE_KIND_MOCK {
        return;
    }
    let st_addr: u64 = cell + rt::sys::WAKE_OFF_STATE;
    let live: bool = loop {
        let cur: u64 = rt::rt::atomic_load_at::<u64>(st_addr, rt::sync::Ordering::Acquire);
        if (cur & rt::sys::WAKE_STATE_CLOSED) != 0 {
            break false;
        }
        let (_, ok) = rt::rt::atomic_cas_at::<u64>(
            st_addr,
            cur,
            cur + rt::sys::WAKE_INFLIGHT_ONE,
            rt::sync::Ordering::AcqRel,
            rt::sync::Ordering::Acquire,
        );
        if ok {
            break true;
        }
    };
    if !live {
        return;
    }
    let _ = rt::sys::wake_trigger(cell, kind);
    rt::sys::wake_end_inflight(cell);
}

// std/sys/poll/test_layer.blood
/// Stores an opaque `tag` on mock queue `p` without adding a descriptor registration; fails
/// `Invalid` on a system or closed queue.
#[cfg(test)]
pub fn test_poll_set_tag(p: &mut Poller, tag: u64) -> Result<(), IoError> {
    rt::sys::test_require_mock(p)?;
    p.test_tag = Some(tag);
    Ok(())
}

// std/sys/poll/test_layer.blood
/// The opaque tag stored on mock queue `p` via [[std.sys.test_poll_set_tag]], or `None` when
/// untagged, closed, or not a mock queue.
#[cfg(test)]
pub fn test_poll_tag(p: &Poller) -> Option<u64> {
    if p.fd != rt::sys::MOCK_QUEUE {
        None
    } else {
        p.test_tag
    }
}

// std/sys/poll/test_layer.blood
/// A fresh mock [[std.sys.Poller]] with no kernel descriptor behind it, for [[std.sys.Poll.Test]]
/// and custom test `Poll` layers.
#[cfg(test)]
pub fn test_poller() -> Poller {
    Poller {
        fd: rt::sys::MOCK_QUEUE,
        shape: EpollShape {
            stride: 0,
            data_word: 0,
        },
        regs: Vec::new(),
        waits: 0,
        last_timeout: None,
        wake_cell: 0,
        wait_mode: LinuxWaitMode::Pwait2,
        darwin_regs: rt::Map::new(),
        test_tag: None,
        win_fds: Vec::new(),
        win_meta: Vec::new(),
        win_cursor: 0,
        interrupted: false,
        timed_out_ns: None,
    }
}

// std/sys/poll/test_layer.blood
/// Sets the interrupted flag reported by [[std.sys.Poller.was_interrupted]] on mock queue `p` so
/// custom test `Poll` layers wrapping [[std.sys.Poll.Test]] can exercise the `EINTR` -> `0`
/// contract; fails `Invalid` on a system or closed queue. [[std.sys.Poll.Test]] clears this flag
/// to `false` on `wait` and `close`.
#[cfg(test)]
pub fn test_poll_set_interrupted(p: &mut Poller, interrupted: bool) -> Result<(), IoError> {
    rt::sys::test_require_mock(p)?;
    p.interrupted = interrupted;
    Ok(())
}

// std/sys/pal/win/poll.blood
/// Zero-warm-allocation `WSAPoll` wait on Windows:
/// - With `0` registered sockets (no user sockets and no waker), skips `WSAPoll` (which returns
///   `WSAEINVAL` for `nfds == 0`) and sleeps cleanly for `timeout_ns` via [[std.sys.win_sleep_ns]]
///   (or blocks on `Sleep(INFINITE)` for `None`).
/// - With `>= 1` sockets, calls `WSAPoll` directly on `p.win_fds`'s backing buffer, rotates
///   `p.win_cursor` via [[std.sys.win_poll_collect]], and drains the wake socket before clearing
///   `WAKE_STATE_PENDING` when the wake slot fired.
#[cfg(test)]
pub(crate) fn win_poll_wait(
    p: &mut Poller,
    out: &mut Vec<PollEvent>,
    timeout_ns: Option<u64>,
) -> Result<u64, IoError> {
    out.clear();
    p.timed_out_ns = None;
    { Err(rt::sys::io_of(libc::ENOSYS, "")) }
}

// std/sys/win_process/argv_env.blood
/// Quotes `program` (`argv[0]`) for `CreateProcessW` and appends every argument in `args`
/// separated by a single space using [`std.sys.win_quote_arg`].
#[cfg(test)]
pub fn win_build_command_line(program: &str, args: &Vec<Str>) -> Str {
    let mut out: Str = Str::new();
    if rt::winp_needs_quoting(program) {
        out.push_str("\"");
        out.push_str(program);
        out.push_str("\"");
    } else {
        out.push_str(program);
    }
    for i in 0u64..args.len() as u64 {
        out.push_str(" ");
        out.push_str(&rt::sys::win_quote_arg(&args[i as usize]));
    }
    out
}

// std/sys/win_process/argv_env.blood
/// Builds the UTF-16 `CREATE_UNICODE_ENVIRONMENT` block for `CreateProcessW`: each `"KEY=VALUE"`
/// entry deduplicated and sorted ASCII case-insensitively, NUL-terminated, ending in an extra
/// `0u16` sentinel (`[0u16, 0u16]` when empty).
#[cfg(test)]
pub fn win_build_env_block(entries: &Vec<Str>) -> Vec<u16> {
    let order: Vec<u64> = rt::winp_env_order(entries);
    if order.is_empty() {
        return vec![0, 0];
    }
    let mut block: Vec<u16> = Vec::with_capacity((order.len() as u64 * 32 + 1) as usize);
    for i in 0u64..order.len() as u64 {
        let entry = &entries[order[i as usize] as usize];
        let units: Vec<u16> = rt::sys::utf8_to_utf16_nul(entry);
        for k in 0u64..units.len() as u64 {
            block.push(units[k as usize]);
        }
    }
    block.push(0);
    block
}

// std/sys/win_process/argv_env.blood
/// Maps a 32-bit Win32 process exit code (`DWORD` from `GetExitCodeProcess`, read ONLY after
/// waiting on `hProcess`!) to `std.sys.Exit` without ever truncating a non-zero exit code to
/// `Exit.Code { code: 0 }`:
///
/// - `0` -> `Exit.Code { code: 0 }`
/// - Known NTSTATUS crash/signal codes (`0xC000013A` CONTROL_C_EXIT -> 2, `0xC000001D`
///   ILLEGAL_INSTRUCTION -> 4, `0x80000003` BREAKPOINT -> 5, `0xC0000409` FAST_FAIL /
///   `0xC0000374` HEAP_CORRUPTION -> 6, `0xC000008E..=0xC0000095` arithmetic traps incl.
///   INT_DIVIDE_BY_ZERO -> 8, `0xC0000009` timeout/abort/`SIGKILL` -> 9, `0xC0000005`
///   ACCESS_VIOLATION / `0xC00000FD` STACK_OVERFLOW -> 11) and the customer-defined range
///   `0xE042_4C01..=0xE042_4CFF` (emitted by `Process.kill` for non-`SIGKILL` signals in
///   `1..=255`) map to `Exit.Signal`.
/// - All other non-zero codes — including ordinary negative exit codes like `-1` (`0xFFFF_FFFF`
///   -> `Exit.Code { code: 255 }`) and `259` (`STILL_ACTIVE` as a real exit code -> `3`) — map to
///   `Exit.Code`, clamping a zero low byte (e.g. `0x0100`, `0xC000_0100`) to `1` so no failure
///   ever reads as a false pass.
#[cfg(test)]
pub fn win_exit_code_to_exit(code: u32) -> Exit {
    if code == 0 {
        Exit::Code(0)
    } else if code == 3221225786 {
        // 0xC000_013A STATUS_CONTROL_C_EXIT
        // 0xC000_013A STATUS_CONTROL_C_EXIT
        Exit::Signal(2)
    } else if code == 3221225501 {
        // 0xC000_001D STATUS_ILLEGAL_INSTRUCTION
        // 0xC000_001D STATUS_ILLEGAL_INSTRUCTION
        Exit::Signal(4)
    } else if code == 2147483651 {
        // 0x8000_0003 STATUS_BREAKPOINT
        // 0x8000_0003 STATUS_BREAKPOINT
        Exit::Signal(5)
    } else if code == 3221226505 || code == 3221226356 {
        // 0xC000_0409 STATUS_STACK_BUFFER_OVERRUN / FAST_FAIL, 0xC000_0374 STATUS_HEAP_CORRUPTION
        // 0xC000_0409 STATUS_STACK_BUFFER_OVERRUN / FAST_FAIL, 0xC000_0374 STATUS_HEAP_CORRUPTION
        Exit::Signal(6)
    } else if code >= 3221225614 && code <= 3221225621 {
        // 0xC000_008E..=0xC000_0095 FLT/INT arithmetic exceptions (incl. 0xC000_0094 INT_DIVIDE_BY_ZERO)
        // 0xC000_008E..=0xC000_0095 FLT/INT arithmetic exceptions (incl. 0xC000_0094 INT_DIVIDE_BY_ZERO)
        Exit::Signal(8)
    } else if code == rt::WINP_KILL_EXIT_CODE {
        // 0xC000_0009 synthetic timeout/abort/SIGKILL termination
        // 0xC000_0009 synthetic timeout/abort/SIGKILL termination
        Exit::Signal(9)
    } else if code == 3221225477 || code == 3221225725 {
        // 0xC000_0005 STATUS_ACCESS_VIOLATION, 0xC000_00FD STATUS_STACK_OVERFLOW
        // 0xC000_0005 STATUS_ACCESS_VIOLATION, 0xC000_00FD STATUS_STACK_OVERFLOW
        Exit::Signal(11)
    } else if code > rt::WINP_SIGNAL_EXIT_BASE && code <= rt::WINP_SIGNAL_EXIT_MAX {
        Exit::Signal((code - rt::WINP_SIGNAL_EXIT_BASE) as u8)
    } else if code <= 255 {
        Exit::Code(code as u8)
    } else {
        let lo: u8 = (code & 255) as u8;
        Exit::Code(if lo == 0 { 1 } else { lo })
    }
}

// std/sys/win_process/argv_env.blood
// ---------------------------------------------------------------------------
// Pure Blood Windows helpers (100% offline, testable on all OSes)
// ---------------------------------------------------------------------------
/// Maps a Win32 error code from `GetLastError()` to `std.sys.IoError`. Every
/// `IoKind.Other.code` is a target errno, including for Winsock and unmapped Win32 codes.
/// Invalid handles, overlong filenames, and bad executable formats keep their `Invalid` classification.
#[cfg(test)]
pub fn win_error_to_io(code: u32, path: &str) -> IoError {
    if code == rt::WINP_ERROR_INVALID_HANDLE
        || code == rt::WINP_ERROR_FILENAME_EXCED_RANGE
        || code == rt::WINP_ERROR_BAD_EXE_FORMAT
    {
        return rt::sys::io(IoKind::Invalid, path);
    }
    rt::sys::io_of(rt::sys::win32_error_to_errno(code), path)
}

// std/sys/win_process/argv_env.blood
/// Splits a Windows `PATHEXT` value on `';'` using the strict [[std.sys.WhichMode.BinaryOnly]]
/// allowlist (`.EXE`/`.COM` only, defaulting to `[".EXE", ".COM"]`).
#[cfg(test)]
pub fn win_parse_pathext(pathext_env: &str) -> Vec<Str> {
    rt::sys::win_parse_pathext_for(pathext_env, WhichMode::BinaryOnly)
}

// std/sys/process.blood
/// POSIX capture for a process supervisor which already knows how to launch each child.
/// A successful launch transfers its two read ends and process group to this window. The
/// launcher must restore `mask` in the child; the supervisor keeps its signal guard.
#[cfg(test)]
pub fn run_prepared_batch(
    cmds: &Vec<Command>,
    width: u64,
    mut launch: impl FnMut(&Command, SigSet) -> Result<Child, IoError>,
) -> Result<Vec<BytesOutput>, IoError> {
    if !rt::sys::allows_native_spawn() {
        return Err(rt::sys::io(IoKind::Denied, ""));
    }
    let mut progress = rt::sys::batch_progress();
    match rt::batch_window(
        cmds,
        width,
        false,
        &mut progress,
        |_p: &BatchProgress, _o: &Output| true,
        &mut launch,
    ) {
        Ok(bytes) => Ok(bytes),
        Err(err) => Err(err),
    }
}

// std/sys/process/capture.blood
/// Spawns `cmd` for full-duplex streaming I/O according to `options` (honoring `cmd.cwd`,
/// `cmd.env`, `cmd.timeout_ns`, and `cmd.raw_win_args`; `options.stdout` and `options.stderr`
/// override `cmd`'s streams, supporting separate `Stream.Capture` pipes or `Stream.MergeStdout`).
/// Set `options.detached = true` and consume the handle with [[std.sys.IoChild.detach]] to start a
/// child in its own session/process group that can outlive the launcher.
///
/// Every parent pipe end is created close-on-exec (`FD_CLOEXEC`) and non-blocking on POSIX, and
/// child pipe ends are closed in the parent immediately after spawn. If any pipe creation, setup,
/// or spawn step fails, all already-opened descriptors are closed (and a started child is killed
/// and reaped) before failing. When `options.stdin` is `StdinMode.Pipe` on POSIX, `IoChild` holds
/// a scoped [[std.sys.SigpipeGuard]] acquired after spawn so broken writes fail with
/// `IoKind.BrokenPipe` instead of killing the caller with `SIGPIPE`; [[std.sys.WatchedSpawn]]
/// resets `SIGPIPE` to `SIG_DFL` in children while an owning guard is live so unrelated spawns
/// never inherit the temporary `SIG_IGN` (preserving an already-ignored parent `SIGPIPE` unless
/// `options.reset_sigpipe` is `true`). Fails `IoKind.Denied` when the active
/// [[std.sys.Process]] layer does not authorize native spawning.
#[cfg(test)]
pub fn spawn_io(cmd: &Command, options: &SpawnOptions) -> Result<IoChild, IoError> {
    if !rt::sys::allows_native_spawn() {
        return Err(rt::sys::io(IoKind::Denied, &cmd.program));
    }
    if cmd.program.is_empty() {
        return Err(rt::sys::io(IoKind::NotFound, ""));
    }
    let launched: Command = Command {
        program: cmd.program.clone(),
        args: rt::clone_vec(&cmd.args),
        cwd: cmd.cwd.clone(),
        env: cmd.env.clone(),
        stdout: options.stdout.clone(),
        stderr: options.stderr.clone(),
        timeout_ns: cmd.timeout_ns,
        raw_win_args: cmd.raw_win_args.clone(),
    };
    let mut child: Child = rt::empty_child(cmd.timeout_ns, rt::rt::monotonic_ns());
    let mut stdin: PipeEnds = PipeEnds {
        read: PipeEnd::Closed,
        write: PipeEnd::Closed,
    };
    let mut poller: Vec<Poller> = Vec::new();
    let mut events: Vec<PollEvent> = Vec::new();
    let mut scratch: Vec<u8> = Vec::new();
    let sigpipe: Option<SigpipeGuard> = {
        rt::io_spawn_posix_setup(
            &launched,
            options,
            &mut child,
            &mut stdin,
            &mut poller,
            &mut events,
            &mut scratch,
        )?;
        rt::io_acquire_sigpipe(&mut poller, &mut stdin, &mut child, &cmd.program)?
    };
    Ok(IoChild {
        guard: rt::PipeChildGuard::open(),
        child,
        stdin,
        poller,
        events,
        scratch,
        program: cmd.program.clone(),
        out_bytes: Vec::new(),
        err_bytes: Vec::new(),
        win: rt::win_pipe_child_empty(),
        sigpipe,
        exit_waiter: ProcExitWaitState::Unopened,
    })
}

// std/sys/pal/win/signals.blood
#[cfg(test)]
pub const WIN_CTRL_BREAK_EVENT: u32 = 1;

// std/sys/pal/win/signals.blood
#[cfg(test)]
pub const WIN_CTRL_CLOSE_EVENT: u32 = 2;

// std/sys/pal/win/signals.blood
/// Win32 console control event codes (`<wincon.h>`).
#[cfg(test)]
pub const WIN_CTRL_C_EVENT: u32 = 0;

// std/sys/pal/win/signals.blood
#[cfg(test)]
pub const WIN_CTRL_LOGOFF_EVENT: u32 = 5;

// std/sys/pal/win/signals.blood
#[cfg(test)]
pub const WIN_CTRL_SHUTDOWN_EVENT: u32 = 6;

// std/sys/pal/win/signals.blood
/// Maps a Win32 `dwCtrlType` (`CTRL_*_EVENT`) to its [[std.sys.Signal]], or `None` for unknown
/// control codes.
#[cfg(test)]
pub fn win_ctrl_to_signal(ctrl_type: u32) -> Option<Signal> {
    match ctrl_type {
        0 => Some(Signal::Int),
        1 => Some(Signal::Quit),
        2 | 6 => Some(Signal::Term),
        5 => Some(Signal::Hup),
        _ => None,
    }
}

// std/sys/pal/win/signals.blood
/// Whether `mask` watches `Int` (requires clearing any inherited `CTRL_C` ignore attribute via
/// `SetConsoleCtrlHandler(NULL, FALSE)` before installing our handler).
#[cfg(test)]
pub fn win_mask_watches_int(mask: u8) -> bool {
    (mask & rt::Signal::mask_bit(Signal::Int)) != 0
}

// std/sys/pal/win/signals.blood
/// Converts a nanosecond wait budget to ceiling-rounded finite milliseconds clamped below
/// `INFINITE` (`0xFFFF_FFFF`), or `0` for `Some(0)`.
#[cfg(test)]
pub fn win_sig_timeout_ms(timeout_ns: Option<u64>) -> u32 {
    match timeout_ns {
        None => rt::sys::WIN_SIG_INFINITE_MS,
        Some(ns) => {
            if ns == 0 {
                0
            } else {
                let whole: u64 = ns / 1_000_000;
                let ms: u64 = if ns % 1_000_000 > 0 { whole + 1 } else { whole };
                if ms > rt::sys::WIN_SIG_MAX_FINITE_MS {
                    rt::sys::WIN_SIG_MAX_FINITE_MS as u32
                } else {
                    ms as u32
                }
            }
        }
    }
}

// std/sys/pal/win/signals.blood
/// Whether `sig` is supported by Windows `SetConsoleCtrlHandler` (`Int`, `Term`, `Hup`, `Quit`).
/// `Usr1` and `Usr2` have no Windows console equivalent and are rejected explicitly with `ENOTSUP`.
#[cfg(test)]
pub fn win_signal_supported(sig: Signal) -> bool {
    match sig {
        Signal::Int | Signal::Term | Signal::Hup | Signal::Quit => true,
        Signal::Usr1 | Signal::Usr2 => false,
    }
}

// std/sys/pal/win/signals.blood
/// Validates every signal in `signals` for Windows and returns its deduplicated mask, failing
/// `ENOTSUP` if any unsupported signal (`Usr1` or `Usr2`) is requested.
#[cfg(test)]
pub fn win_validate_signals(signals: &Vec<Signal>) -> Result<u8, IoError> {
    let mut mask: u8 = 0;
    for i in 0u64..signals.len() as u64 {
        let s: Signal = signals[i as usize];
        if !rt::sys::win_signal_supported(s) {
            return Err(rt::sys::io_of(
                libc::ENOTSUP,
                "signal unsupported on Windows",
            ));
        }
        mask = mask | rt::Signal::mask_bit(s);
    }
    Ok(mask)
}

// std/sys/signals_tests.blood
#[cfg(test)]
/// Probes and restores a custom Darwin `sigaction` (`SA_RESTART` + non-empty `sa_mask`)
/// across `Signals.open` / `Signals.close`, and verifies that a custom disposition installed
/// mid-window is preserved rather than clobbered on close.
#[cfg(test)]
pub(crate) fn darwin_sigaction_roundtrip_ok() -> Result<bool, IoError> {
    if !cfg!(target_os = "macos") {
        return Ok(true);
    }
    // Darwin SA_RESTART == 0x0002; mask blocks SIGUSR2 (bit 30).
    // Darwin SA_RESTART == 0x0002; mask blocks SIGUSR2 (bit 30).
    let custom_mask: u32 = (1u64 << (rt::os::SIGUSR2 - 1) as u64) as u32;
    let custom_flags: i32 = 2;
    let custom = DarwinSigaction {
        handler: rt::os::SIG_IGN,
        mask: custom_mask,
        flags: custom_flags,
    };
    let mut prev = DarwinSigaction {
        handler: 0,
        mask: 0,
        flags: 0,
    };
    let mut after = DarwinSigaction {
        handler: 0,
        mask: 0,
        flags: 0,
    };
    let dfl = DarwinSigaction {
        handler: rt::os::SIG_DFL,
        mask: 0,
        flags: 0,
    };
    {
        let _ = rt::raw::sys::proc_sys::darwin_sigaction(rt::os::SIGUSR1, Some(custom), &mut prev);
    }
    {
        let w = rt::sys::signals::open(&vec![Signal::Usr1])?;
        {}
        rt::sys::signals::close(w).unwrap_or_else(|_| ());
    }
    {
        let _ = rt::raw::sys::proc_sys::darwin_sigaction(rt::os::SIGUSR1, Some(dfl), &mut after);
    }
    let roundtrip_ok = after.handler == rt::os::SIG_IGN
        && after.mask == custom_mask
        && after.flags == custom_flags;
    // Mid-window custom disposition installed while watcher is open must survive close.
    // Mid-window custom disposition installed while watcher is open must survive close.
    let mut mid_after = DarwinSigaction {
        handler: 0,
        mask: 0,
        flags: 0,
    };
    {
        let w = rt::sys::signals::open(&vec![Signal::Usr1])?;
        {
            {
                let _ = rt::raw::sys::proc_sys::darwin_sigaction(
                    rt::os::SIGUSR1,
                    Some(custom),
                    &mut prev,
                );
            }
        }
        rt::sys::signals::close(w).unwrap_or_else(|_| ());
    }
    {
        let _ =
            rt::raw::sys::proc_sys::darwin_sigaction(rt::os::SIGUSR1, Some(dfl), &mut mid_after);
    }
    Ok(roundtrip_ok
        && mid_after.handler == rt::os::SIG_IGN
        && mid_after.mask == custom_mask
        && mid_after.flags == custom_flags)
}

// std/sys/signals_tests.blood
#[cfg(test)]
/// Verifies on Linux that `sigaction` metadata (`SA_RESTART` + custom `sa_mask`) survives
/// `Signals.open` / `close`, unblocked signals are unblocked on close, and pre-blocked signals
/// remain blocked on close.
#[cfg(test)]
pub(crate) fn linux_sigaction_and_mask_roundtrip_ok() -> Result<bool, IoError> {
    if !cfg!(target_os = "linux") {
        return Ok(true);
    }
    // Linux SA_RESTART == 0x10000000; mask blocks SIGUSR2.
    // Linux SA_RESTART == 0x10000000; mask blocks SIGUSR2.
    let usr1_bit: u64 = 1u64 << (rt::os::SIGUSR1 - 1) as u64;
    let usr2_bit: u64 = 1u64 << (rt::os::SIGUSR2 - 1) as u64;
    let mut cmask: [u64; 16] = [0u64; 16];
    cmask[0] = usr2_bit;
    let custom_flags: i32 = 268435456;
    let custom = LinuxSigaction {
        handler: rt::os::SIG_IGN,
        mask: cmask,
        flags: custom_flags,
        pad: 0,
        restorer: 0,
    };
    let dfl = LinuxSigaction {
        handler: rt::os::SIG_DFL,
        mask: [0u64; 16],
        flags: 0,
        pad: 0,
        restorer: 0,
    };
    let mut prev = dfl;
    let mut installed = dfl;
    let mut after = dfl;
    let _ = rt::sys::linux_sigaction_retry(rt::os::SIGUSR1, Some(custom), &mut prev);
    // Query the installed flags back before opening the watcher: Linux x86_64 glibc adds
    // SA_RESTORER (0x04000000) on install, and the watcher must round-trip them intact.
    // Query the installed flags back before opening the watcher: Linux x86_64 glibc adds
    // SA_RESTORER (0x04000000) on install, and the watcher must round-trip them intact.
    let _ = rt::sys::linux_sigaction_retry(rt::os::SIGUSR1, None, &mut installed);
    // Pre-block SIGUSR2 before watching both SIGUSR1 (unblocked) and SIGUSR2 (pre-blocked).
    // Pre-block SIGUSR2 before watching both SIGUSR1 (unblocked) and SIGUSR2 (pre-blocked).
    let mut pre_set = SigSet { words: [0u64; 16] };
    pre_set.words[0] = usr2_bit;
    let mut pre_old = SigSet { words: [0u64; 16] };
    {
        let _ = rt::raw::sys::proc_sys::sigmask(rt::sys::SIG_BLOCK, &mut pre_set, &mut pre_old);
    }
    {
        let w = rt::sys::signals::open(&vec![Signal::Usr1, Signal::Usr2])?;
        {}
        rt::sys::signals::close(w).unwrap_or_else(|_| ());
    }
    let mut empty = SigSet { words: [0u64; 16] };
    let mut cur_mask = SigSet { words: [0u64; 16] };
    {
        let _ = rt::raw::sys::proc_sys::sigmask(rt::sys::SIG_BLOCK, &mut empty, &mut cur_mask);
        let _ = rt::raw::sys::proc_sys::sigmask(rt::os::SIG_UNBLOCK, &mut pre_set, &mut pre_old);
    }
    let _ = rt::sys::linux_sigaction_retry(rt::os::SIGUSR1, Some(dfl), &mut after);
    let sigact_ok = after.handler == rt::os::SIG_IGN
        && after.mask[0] == usr2_bit
        && (installed.flags & custom_flags) == custom_flags
        && after.flags == installed.flags;
    let usr1_unblocked = (cur_mask.words[0] & usr1_bit) == 0;
    let usr2_kept_blocked = (cur_mask.words[0] & usr2_bit) != 0;
    Ok(sigact_ok && usr1_unblocked && usr2_kept_blocked)
}

// std/sys/pal/win/signals.blood
/// Allocates and snapshots a per-watcher `[u64; 6]` sequence cursor cell from `tbl`; free with
/// [[std.sys.win_sig_cursor_free]].
/// `priv`: it snapshots from a raw `tbl` address and hands out an address of its own, so it
/// stays inside this file.
#[cfg(test)]
pub(crate) fn win_sig_cursor_alloc(tbl: u64) -> u64 {
    let cell: u64 =
        rt::rt::cell_alloc_aligned(rt::sys::WIN_SIG_CURSOR_BYTES, rt::sys::WIN_SIG_CURSOR_ALIGN);
    rt::sys::sig_check_live(cell != 0);
    for i in 0u64..rt::sys::WATCHED_BITS {
        let seq: u64 = rt::rt::atomic_load_at::<u64>(
            tbl + rt::sys::SIG_TBL_WIN_SEQ + (i * 8),
            rt::sync::Ordering::Acquire,
        );
        rt::rt::atomic_store_at::<u64>(cell + (i * 8), seq, rt::sync::Ordering::Release);
    }
    cell
}

// std/sys/pal/win/signals.blood
/// Frees a per-watcher sequence cursor cell allocated by [[std.sys.win_sig_cursor_alloc]].
/// `priv`: a raw-address free is arbitrary free, so only this file may call it.
#[cfg(test)]
pub(crate) fn win_sig_cursor_free(cell: u64) {
    if cell != 0 {
        rt::rt::cell_free_aligned(cell, rt::sys::WIN_SIG_CURSOR_ALIGN);
    }
}

// std/sys/pal/win/signals.blood
/// Pure raw-atomic publication of console control event `ctrl_type` into signal table `tbl`.
/// Performs ONLY raw atomic loads and `fetch_add`s (zero `RtTls`, zero heap, zero locks):
/// - Returns `false` when `ctrl_type` is unmapped or no live watcher watches the mapped signal.
/// - Otherwise increments the matching per-signal monotonic sequence number(s) and `win_epoch`
///   with `Release` ordering and returns `true`.
/// Annotated `@overflow(wrap)` so no arithmetic trap path touching `RtTls` can be emitted.
///
/// `priv`: `tbl` is a raw address, so these atomics on a caller-named `u64` would be an
/// arbitrary-write gadget for any package; only this file resolves its qualified name.
#[cfg(test)]
pub(crate) fn win_sig_publish(tbl: u64, ctrl_type: u32) -> bool {
    if tbl == 0 {
        return false;
    }
    if ctrl_type == rt::sys::WIN_CTRL_CLOSE_EVENT {
        let c_term: u32 = rt::rt::atomic_load_at::<u32>(
            tbl.wrapping_add(rt::sys::SIG_TBL_COUNTS)
                .wrapping_add(rt::sys::WIN_SIG_IDX_TERM.wrapping_mul(4)),
            rt::sync::Ordering::Acquire,
        );
        let c_hup: u32 = rt::rt::atomic_load_at::<u32>(
            tbl.wrapping_add(rt::sys::SIG_TBL_COUNTS)
                .wrapping_add(rt::sys::WIN_SIG_IDX_HUP.wrapping_mul(4)),
            rt::sync::Ordering::Acquire,
        );
        if c_term == 0 && c_hup == 0 {
            return false;
        }
        if c_term > 0 {
            let _ = rt::rt::atomic_fetch_add_at::<u64>(
                tbl.wrapping_add(rt::sys::SIG_TBL_WIN_SEQ)
                    .wrapping_add(rt::sys::WIN_SIG_IDX_TERM.wrapping_mul(8)),
                1,
                rt::sync::Ordering::Release,
            );
        }
        if c_hup > 0 {
            let _ = rt::rt::atomic_fetch_add_at::<u64>(
                tbl.wrapping_add(rt::sys::SIG_TBL_WIN_SEQ)
                    .wrapping_add(rt::sys::WIN_SIG_IDX_HUP.wrapping_mul(8)),
                1,
                rt::sync::Ordering::Release,
            );
        }
        let _ = rt::rt::atomic_fetch_add_at::<u32>(
            tbl.wrapping_add(rt::sys::SIG_TBL_WIN_EPOCH),
            1,
            rt::sync::Ordering::Release,
        );
        return true;
    }
    let idx: u64 = rt::sys::win_ctrl_to_idx(ctrl_type);
    if idx >= rt::sys::WATCHED_BITS {
        return false;
    }
    let watched: u32 = rt::rt::atomic_load_at::<u32>(
        tbl.wrapping_add(rt::sys::SIG_TBL_COUNTS)
            .wrapping_add(idx.wrapping_mul(4)),
        rt::sync::Ordering::Acquire,
    );
    if watched == 0 {
        return false;
    }
    let _ = rt::rt::atomic_fetch_add_at::<u64>(
        tbl.wrapping_add(rt::sys::SIG_TBL_WIN_SEQ)
            .wrapping_add(idx.wrapping_mul(8)),
        1,
        rt::sync::Ordering::Release,
    );
    let _ = rt::rt::atomic_fetch_add_at::<u32>(
        tbl.wrapping_add(rt::sys::SIG_TBL_WIN_EPOCH),
        1,
        rt::sync::Ordering::Release,
    );
    true
}

// std/sys/pal/win/signals.blood
/// Allocates a zero-initialized 256-byte Windows signal table cell for the raw-address tests in
/// `signals_tests.blood`; free with [[std.sys.win_sig_table_free]].
///
/// `priv`: it hands out an address a caller may then free or write through, so it stays inside
/// this file.
#[cfg(test)]
pub(crate) fn win_sig_table_alloc() -> u64 {
    let tbl: u64 = rt::rt::cell_alloc_aligned(rt::sys::SIG_TBL_BYTES, rt::sys::SIG_TBL_ALIGN);
    rt::sys::sig_check_live(tbl != 0);
    for w in 0u64..rt::sys::SIG_TBL_WORDS {
        rt::rt::atomic_store_at::<u64>(tbl + (w * 8), 0, rt::sync::Ordering::Relaxed);
    }
    tbl
}

// std/sys/pal/win/signals.blood
/// Frees a test signal table cell allocated by [[std.sys.win_sig_table_alloc]].
/// `priv`: a raw-address free is arbitrary free, so only this file may call it.
#[cfg(test)]
pub(crate) fn win_sig_table_free(tbl: u64) {
    if tbl != 0 {
        rt::rt::cell_free_aligned(tbl, rt::sys::SIG_TBL_ALIGN);
    }
}

// std/sys/pal/win/signals.blood
/// Sets the active watcher refcount for `sig` inside test signal table `tbl`.
/// `priv`: `tbl` is a raw address, so a four-byte store through it stays inside this file.
#[cfg(test)]
pub(crate) fn win_sig_table_set_count(tbl: u64, sig: Signal, count: u32) {
    let idx: u64 = 'find_1: {
        for i in 0u64..rt::sys::WATCHED_BITS {
            if rt::sys::WATCHED_SIGNALS[i as usize] == sig {
                break 'find_1 i;
            }
        }
        rt::sys::WATCHED_BITS
    };
    if idx < rt::sys::WATCHED_BITS {
        rt::rt::atomic_store_at::<u32>(
            tbl + rt::sys::SIG_TBL_COUNTS + (idx * 4),
            count,
            rt::sync::Ordering::Release,
        );
    }
}

// std/sys/pal/win/signals.blood
/// Non-destructively polls one pending watched signal for a watcher whose private `[u64; 6]`
/// cursor cell lives at `cursor`, comparing against `tbl`'s monotonic per-signal sequence numbers.
/// Advances ONLY this watcher's cursor via CAS so other watchers still receive their own copy.
///
/// `priv`: `tbl` and `cursor` are raw addresses, so a caller could otherwise CAS any eight
/// bytes in the process; only this file resolves its qualified name.
#[cfg(test)]
pub(crate) fn win_sig_try_recv_from(tbl: u64, cursor: u64, mask: u8) -> Option<Signal> {
    if tbl == 0 || cursor == 0 || mask == 0 {
        return None;
    }
    for i in 0u64..rt::sys::WATCHED_BITS {
        let bit: u8 = (1u64 << i) as u8;
        if (mask & bit) != 0 {
            let seq_addr: u64 = tbl + rt::sys::SIG_TBL_WIN_SEQ + (i * 8);
            let cur_addr: u64 = cursor + (i * 8);
            let cur_seq: u64 = rt::rt::atomic_load_at::<u64>(seq_addr, rt::sync::Ordering::Acquire);
            let seen_seq: u64 =
                rt::rt::atomic_load_at::<u64>(cur_addr, rt::sync::Ordering::Acquire);
            if cur_seq > seen_seq {
                let (_, won): (u64, bool) = rt::rt::atomic_cas_at::<u64>(
                    cur_addr,
                    seen_seq,
                    cur_seq,
                    rt::sync::Ordering::AcqRel,
                    rt::sync::Ordering::Acquire,
                );
                if won {
                    return Some(rt::sys::WATCHED_SIGNALS[i as usize]);
                }
            }
        }
    }
    None
}

// std/sys/signals_tests.blood
#[cfg(test)]
/// `sigs`' mask bits as `linux_open` reads a watcher's mask.
#[cfg(test)]
pub(crate) fn linux_bits(sigs: &Vec<Signal>) -> u8 {
    let mut mask: u8 = 0;
    for i in 0..sigs.len() as u64 {
        mask = mask | rt::Signal::mask_bit(sigs[i as usize]);
    }
    mask
}

// std/sys/signals/linux_tid.blood
/// Removes and returns every bit in `tid`'s `deferred_unblock` mask whose process-wide
/// `linux_counts` entry is now zero, freeing `tid`'s slot when nothing remains (under the lock).
#[cfg(test)]
pub(crate) fn linux_tid_drain_deferred(tbl: u64, tid: u64) -> u8 {
    if rt::sys::linux_deferred_slots_get(tbl) == 0 {
        return 0;
    }
    let at: u64 = match rt::sys::linux_tid_slot_find(tbl, tid) {
        Some(value) => value,
        None => return 0,
    };
    let def_mask: u8 = rt::sys::linux_tid_slot_deferred_get(at);
    if def_mask == 0 {
        return 0;
    }
    let mut ready: u8 = 0;
    for i in 0..rt::sys::WATCHED_BITS {
        let bit: u8 = (1u64 << i) as u8;
        if (def_mask & bit) != 0 && rt::sys::linux_sig_count_get(tbl, i) == 0 {
            ready = ready | bit;
        }
    }
    if ready != 0 {
        rt::sys::linux_tid_clear_deferred_at(tbl, at, ready);
    }
    ready
}

// std/sys/signals/linux_tid.blood
/// Records that `tid` closed a watcher for every bit in `mask`, decrementing both `tid`'s counts
/// and the process-wide `linux_counts` entry. When `tid`'s count for a signal it did not pre-block
/// drops `1 -> 0`, the bit is returned in `due` if `linux_counts` also hit zero (ready to unblock
/// immediately on `tid`), or saved in `tid`'s `deferred_unblock` mask if another watcher still
/// holds that signal (keeping the slot alive until drained or reopened). A slot is freed only once
/// both all counts and `deferred_unblock` reach zero. `None` when `tid` holds no entry at all or
/// `mask` is empty.
#[cfg(test)]
pub(crate) fn linux_tid_release(tbl: u64, tid: u64, mask: u8) -> Option<u8> {
    if mask == 0 {
        return None;
    }
    let at: u64 = match rt::sys::linux_tid_slot_find(tbl, tid) {
        Some(value) => value,
        None => return None,
    };
    let due: u8 = rt::sys::linux_tid_release_at(tbl, at, mask, false);
    rt::sys::linux_tid_slot_maybe_reset(at);
    Some(due)
}

// std/sys/signals_tests.blood
#[cfg(test)]
/// `sigs` as the first `sigset_t` word `linux_open` reads its pre-open mask in.
#[cfg(test)]
pub(crate) fn linux_word(sigs: &Vec<Signal>) -> u64 {
    let mut word: u64 = 0;
    for i in 0..sigs.len() as u64 {
        word = word | (1u64 << (rt::Signal::number(sigs[i as usize]) - 1) as u64);
    }
    word
}

// std/sys/signals_tests.blood
#[cfg(test)]
/// Opens and closes this thread's own `SIGTERM` watcher while another thread still holds one,
/// and answers whether this thread held `SIGTERM` while open and kept it blocked after close
/// (deferring `SIG_IGN` / `SIG_UNBLOCK` until the process-wide count hits zero). The thread starts
/// from an unblocked `SIGTERM` and restores its original mask before returning.
#[cfg(test)]
pub(crate) fn own_thread_sigterm_roundtrip(term_bit: u64) -> bool {
    let mut set: SigSet = SigSet { words: [0u64; 16] };
    set.words[0] = term_bit;
    let mut had: SigSet = SigSet { words: [0u64; 16] };
    {
        let _ = rt::raw::sys::proc_sys::sigmask(rt::os::SIG_UNBLOCK, &mut set, &mut had);
    }
    let ok: bool = match 'try_1: {
        let w: SignalWatcher = match rt::sys::signals::open(&vec![Signal::Term]) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        let held_mask: SigSet = rt::sys::signals_thread_mask();
        let held: bool = (held_mask.words[0] & term_bit) != 0;
        match rt::sys::signals::close(w) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        let after_mask: SigSet = rt::sys::signals_thread_mask();
        Ok(held && (after_mask.words[0] & term_bit) != 0)
    } {
        Ok(v) => v,
        Err(IoError { .. }) => false,
    };
    let mut back: SigSet = had;
    let mut was: SigSet = SigSet { words: [0u64; 16] };
    {
        let _ = rt::raw::sys::proc_sys::sigmask(rt::sys::SIG_SETMASK, &mut back, &mut was);
    }
    ok
}

// std/sys/signals.blood
/// Thread-lifetime identity for signal-watcher tracking (and tests): a monotonic non-zero `u64`
/// bound to `SIG_TBL_LINUX_TLS_KEY` on Linux (returning `0` on TSD failure), and the raw TLS byte
/// address on non-Linux hosts. Must be called outside `sig_table_lock`.
#[cfg(test)]
pub(crate) fn sig_current_tid() -> u64 {
    if cfg!(target_os = "linux") {
        match rt::sys::linux_tid_assign(rt::sys::sig_table_get()) {
            Ok(v) => v,
            Err(Errno { .. }) => 0,
        }
    } else {
        rt::sig_raw_tid()
    }
}

// std/sys/signals_tests.blood
#[cfg(test)]
/// This thread's own signal mask, read with a `SIG_BLOCK` of no signals: a no-op the host answers
/// with the mask, so a test sees what `Signals.open`/`close` did to *this* thread and no other.
#[cfg(test)]
pub(crate) fn signals_thread_mask() -> SigSet {
    let mut none: SigSet = SigSet { words: [0u64; 16] };
    let mut now: SigSet = SigSet { words: [0u64; 16] };
    let _ = rt::raw::sys::proc_sys::sigmask(rt::sys::SIG_BLOCK, &mut none, &mut now);
    now
}

// std/sys/signals_tests.blood
#[cfg(test)]
/// Holds the spawn snapshot on the calling thread and answers its `unblock` bits, so a test can ask
/// what a child spawned from this thread would have opened in its mask.
#[cfg(test)]
pub(crate) fn own_thread_spawn_unblock() -> u64 {
    let held: WatchedSpawn = rt::WatchedSpawn::hold();
    let bits: u64 = held.unblock;
    rt::WatchedSpawn::release(held);
    bits
}

// std/sys/signals_tests.blood
#[cfg(test)]
/// Index of `s` in `std.sys.WATCHED_SIGNALS` for probing `linux_sig_count_get`.
#[cfg(test)]
pub(crate) fn linux_sig_index(s: Signal) -> u64 {
    for i in 0..rt::sys::WATCHED_BITS {
        if rt::sys::WATCHED_SIGNALS[i as usize] == s {
            return i;
        }
    }
    0
}

// std/sys/signals_tests.blood
#[cfg(test)]
/// On Linux, when a thread exits with `deferred_unblock != 0`, its `pthread_key_create` destructor
/// reclaims its slot and `SIG_TBL_LINUX_DEFERRED_SLOTS`, and subsequent threads (even when glibc
/// reuses the exited thread's TLS address) get distinct monotonic generation IDs and never inherit
/// the exited thread's deferred ownership.
#[cfg(test)]
pub(crate) fn sig_test_spawn_join(arg: u64) -> (i32, i32) {
    if cfg!(target_os = "linux") {
        if false {
            let _ = rt::sys::sig_test_pthread_entry(0);
        }
        let entry: CFn<u64> = rt::raw::sys::sig_test_pthread_sym::entry();
        let mut pt: u64 = 0;
        let rc: i32 =
            rt::raw::sys::sig_test_pthread::create(&mut pt, None, entry, LinuxSigTlsVal::Raw(arg));
        if rc == 0 && pt != 0 {
            let jrc: i32 = rt::raw::sys::sig_test_pthread::join(LinuxSigTlsVal::Raw(pt), None);
            (rc, jrc)
        } else {
            (rc, -1)
        }
    } else {
        (-1, -1)
    }
}

// std/sys/signals_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn query_sigpipe_handler() -> u64 {
    if cfg!(target_os = "macos") {
        let mut cur: DarwinSigaction = DarwinSigaction {
            handler: 0,
            mask: 0,
            flags: 0,
        };
        let _ = rt::sys::darwin_sigaction_retry(rt::sys::SIGPIPE, None, &mut cur);
        cur.handler
    } else if cfg!(target_os = "linux") {
        let mut cur: LinuxSigaction = LinuxSigaction {
            handler: 0,
            mask: [0u64; 16],
            flags: 0,
            pad: 0,
            restorer: 0,
        };
        let _ = rt::sys::linux_sigaction_retry(rt::sys::SIGPIPE, None, &mut cur);
        cur.handler
    } else {
        0
    }
}

// std/sys/signals_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn raw_sh(script: &str) -> RawCommand {
    let mut argv: Vec<Bytes> = Vec::new();
    for w in [
        Str::lit("/bin/sh"),
        Str::lit("-c"),
        Str::lit("--"),
        rt::owned(&script),
    ]
    .iter()
    {
        let mut b: Bytes = Bytes::new();
        rt::push_bytes(&mut b, w.as_bytes());
        argv.push(b);
    }
    rt::RawCommand::new(argv)
}

// std/sys/process.blood
/// `signal`'s "ignore this signal" handler, the same number on Darwin and Linux.
#[cfg(test)]
pub const SIG_IGN: u64 = 1;

// std/sys/signals_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn wait_sigpipe_child(pid: i32) -> Result<i32, Errno> {
    let mut st: SpawnStatus = SpawnStatus { value: 0 };
    Ok(loop {
        let got: Attempt<i32> = match 'try_2: {
            Ok(Attempt::Done(
                match rt::raw::sys::sigpipe_fork_child::waitpid(pid, &mut st, 0) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                },
            ))
        } {
            Ok(v) => v,
            Err(Errno { code }) => rt::os::interrupted::<i32>(code),
        };
        if matches!(rt::os::settle(got)?, Some(..)) {
            break st.value;
        }
    })
}

// std/sys/pal/win/host/console_read.blood
/// Decodes `units[0..n]` from Windows `ReadConsoleW` into UTF-8 bytes appended to `out`.
///
/// Preserves leading and embedded `U+0000` (`0u16` -> `0x00u8`), pairs a carried `pending_hi`
/// surrogate across chunk boundaries, and treats `n == 0` or leading Ctrl+Z (`0x1A` at index 0
/// when `pending_hi == 0`) as clean `WinConsoleRead.Eof`. Fails `Utf16Invalid` if EOF or a
/// non-low surrogate arrives while `pending_hi != 0`, or on any lone surrogate.
#[cfg(test)]
pub fn win_decode_console_units(
    units: &[u16],
    n: u64,
    pending_hi: &mut u16,
    out: &mut Bytes,
) -> Result<WinConsoleRead, Utf16Invalid> {
    if n > units.len() as u64 {
        return Err(Utf16Invalid {
            at: units.len() as u64,
        });
    }
    if n == 0 {
        rt::sys::utf16_decode_finish(*pending_hi)?;
        return Ok(WinConsoleRead::Eof);
    }
    if *pending_hi == 0 && units[0] == 0x001A {
        return Ok(WinConsoleRead::Eof);
    }
    let before: u64 = out.len() as u64;
    rt::sys::utf16_decode_chunk_into(&units[..n as usize], pending_hi, out)?;
    Ok(WinConsoleRead::Data(out.len() as u64 - before))
}

// std/os_sys_soundness_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn env_snd_str_bytes(s: &str) -> Bytes {
    let mut b: Bytes = Bytes::with_capacity(s.len());
    rt::push_bytes(&mut b, s.as_bytes());
    b
}

// std/sys/fs/stat.blood
/// Writes `mode` and `size` into `words` at the build target's `struct stat` offsets.
#[cfg(test)]
pub fn put_stat(words: &mut [i64; 18], mode: i64, size: i64) {
    let n: StatLayout = rt::sys::stat_layout();
    words[n.mode_at as usize] = mode << n.mode_shift;
    words[n.size_at as usize] = size;
}

// std/sys/dns.blood
#[cfg(test)]
pub const SIN6_ADDR_OFF: u64 = 8;

// std/sys/dns.blood
/// Byte offset of `sin_addr` in `struct sockaddr_in` and `sin6_addr` in `struct sockaddr_in6`.
#[cfg(test)]
pub const SIN_ADDR_OFF: u64 = 4;

// std/sys/dns.blood
#[cfg(test)]
pub const SOCKADDR_IN6_LEN: u32 = 28;

// std/sys/dns.blood
/// Minimum byte length of `struct sockaddr_in` and `struct sockaddr_in6` (same on Linux, Darwin,
/// and Windows).
#[cfg(test)]
pub const SOCKADDR_IN_LEN: u32 = 16;

// std/sys/pal/win/net.blood
/// Win64 `INVALID_SOCKET` (`(SOCKET)(~0)`, all-1s `UINT_PTR`).
#[cfg(test)]
pub const WIN_INVALID_SOCKET: u64 = 0xFFFF_FFFF_FFFF_FFFF;

// std/sys/pal/win/host.blood
#[cfg(test)]
pub const WIN_MENU_EVENT: u16 = 0x0008;

// std/sys/pal/win/host.blood
#[cfg(test)]
pub const WIN_MOUSE_EVENT: u16 = 0x0002;

// std/sys/pal/win/fs.blood
/// Windows reparse-tag name-surrogate bit (`IsReparseTagNameSurrogate(tag)`): set on symlinks,
/// mount-point junctions, WSL symlinks, etc.; clear on `IO_REPARSE_TAG_APPEXECLINK` and cloud
/// placeholders.
#[cfg(test)]
pub const WIN_REPARSE_NAME_SURROGATE_BIT: u32 = 0x2000_0000;

// std/sys/pal/win/fs.blood
// ============================================================================
// Win32 / NT constants & `@repr(C)` ABI layouts (Win64 LLP64 verified; zero Ptr<T>)
// ============================================================================
/// `FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE`: passed to every `CreateFileW` and
/// `NtCreateFile` call so concurrent readers, atomic renames, and POSIX-semantics unlinks never
/// spuriously conflict.
#[cfg(test)]
pub const WIN_SHARE_ALL: u32 = 7;

// std/sys/pal/win/net.blood
/// Winsock `SIO_UDP_CONNRESET` (`_WSAIOW(IOC_VENDOR, 12)`): disables ICMP Port Unreachable
/// turning subsequent `recvfrom` calls on an unconnected UDP socket into `WSAECONNRESET`.
#[cfg(test)]
pub const WIN_SIO_UDP_CONNRESET: u32 = 0x9800_000C;

// std/sys/pal/win/net.blood
/// Winsock `SOCKET_ERROR` (`-1`).
#[cfg(test)]
pub const WIN_SOCKET_ERROR: i32 = -1;

// std/sys/pal/win/net.blood
/// `WSA_FLAG_OVERLAPPED (0x01) | WSA_FLAG_NO_HANDLE_INHERIT (0x80)`.
#[cfg(test)]
pub const WIN_WSA_SOCKET_FLAGS: u32 = 0x81;

// std/sys/pal/win/net.blood
#[cfg(test)]
pub const WSA_POLLIN: i16 = 0x0300;

// std/sys/pal/win/net.blood
#[cfg(test)]
pub const WSA_POLLRDBAND: i16 = 0x0200;

// std/sys/pal/win/paths.blood
/// The UTF-8 text of `units` up to its first NUL (or its end), or `Utf16Invalid { at }` at a
/// lone surrogate. A high surrogate must be followed by a low one; a low one alone is refused.
#[cfg(test)]
pub fn utf16_slice_to_utf8(units: &[u16]) -> Result<Str, Utf16Invalid> {
    let end: u64 = 'find_1: {
        for i in 0u64..units.len() as u64 {
            if units[i as usize] == 0 {
                break 'find_1 i;
            }
        }
        units.len() as u64
    };
    if end == 0 {
        return Ok(Str::new());
    }
    let mut pending_hi: u16 = 0;
    let mut out: Bytes = Bytes::with_capacity(end as usize);
    rt::sys::utf16_decode_chunk_into(&units[..end as usize], &mut pending_hi, &mut out)?;
    match rt::sys::utf16_decode_finish(pending_hi) {
        Ok(()) => {}
        Err(Utf16Invalid { .. }) => return Err(Utf16Invalid { at: end - 1 }),
    };
    Ok(match bytes_to_str(&out) {
        Ok(v) => v,
        Err(Malformed { at }) => return Err(Utf16Invalid { at }),
    })
}

// std/sys/signals.blood
#[cfg(test)]
pub const SIG_TBL_WIN_CONSOLE_HANDLE: u64 = rt::sys::SIG_TBL_WIN_CONSOLE + 8;

// std/sys/signals.blood
#[cfg(test)]
pub const SIG_TBL_WIN_CONSOLE_SPILL: u64 = rt::sys::SIG_TBL_WIN_CONSOLE + 4;

// std/sys_host_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const NOSIGPIPE_TEST_SIGPIPE_SENTINEL: u64 = 0xA5A5_5A5A_1357_2468;

// std/sys_host_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const NOSIGPIPE_TEST_WIN_LOCK_SENTINEL: u32 = 0x5A5A_A5A5;

// std/sys/signals.blood
#[cfg(test)]
pub const SIG_TBL_WIN_CONSOLE_LOCK: u64 = rt::sys::SIG_TBL_WIN_CONSOLE + 0;

// std/sys/pal/win/fs/convert.blood
/// Whether `(attrs, reparse_tag)` denotes a Windows name-surrogate reparse point (symlinks,
/// directory mount-point junctions, WSL symlinks, etc.) via the standard name-surrogate bit
/// `0x2000_0000`. Excludes `IO_REPARSE_TAG_APPEXECLINK` (`0x8000_001B`) and cloud placeholders.
#[cfg(test)]
pub fn win_is_symlink_or_junction(attrs: u32, reparse_tag: u32) -> bool {
    (attrs & rt::WIN_ATTR_REPARSE_POINT) != 0
        && (reparse_tag & rt::sys::WIN_REPARSE_NAME_SURROGATE_BIT) != 0
}

// std/sys/fs/lock.blood
/// Initial retry pause for [[std.sys.Fs.lock_path_within]] (1 ms).
#[cfg(test)]
pub const LOCK_INITIAL_BACKOFF_NS: u64 = 1_000_000;

// std/sys/fs/lock.blood
/// Upper bound on a single retry pause for [[std.sys.Fs.lock_path_within]] (64 ms).
#[cfg(test)]
pub const LOCK_MAX_BACKOFF_NS: u64 = 64_000_000;

// std/sys/pal/win/paths.blood
#[cfg(test)]
pub(crate) fn win_push_prefix_vec(kind: WinLongPrefix, out: &mut Vec<u16>) -> u64 {
    match kind {
        WinLongPrefix::None => 0,
        WinLongPrefix::Drive => {
            out.push(92);
            out.push(92);
            out.push(63);
            out.push(92);
            0
        }
        WinLongPrefix::Unc => {
            out.push(92);
            out.push(92);
            out.push(63);
            out.push(92);
            out.push(85);
            out.push(78);
            out.push(67);
            out.push(92);
            2
        }
    }
}

// std/sys/pal/win/paths.blood
/// Pure single-pass UTF-8 scan computing `(utf16_units, has_dot_segment, first_nul_byte_offset)`.
/// `first_nul_byte_offset == path.len` when `path` contains no embedded NUL byte.
#[cfg(test)]
pub(crate) fn win_utf8_scan_stats(path: &str) -> (u64, bool, u64) {
    let n: u64 = path.len() as u64;
    let mut units: u64 = 0;
    let mut has_dot: bool = false;
    let mut first_nul: u64 = n;
    let mut seg_len: u64 = 0;
    let mut seg_all_dots: bool = true;
    {
        let mut i: u64 = 0;
        loop {
            if i >= n {
                if seg_all_dots && (seg_len == 1 || seg_len == 2) {
                    has_dot = true;
                }
                break (units, has_dot, first_nul);
            }
            let b: u8 = path.as_bytes()[i as usize];
            if b < 128 {
                if b == 0 && first_nul == n {
                    first_nul = i;
                }
                if b == b'/' || b == b'\\' {
                    if seg_all_dots && (seg_len == 1 || seg_len == 2) {
                        has_dot = true;
                    }
                    seg_len = 0;
                    seg_all_dots = true;
                } else {
                    seg_len += 1;
                    if b != b'.' {
                        seg_all_dots = false;
                    }
                }
                units += 1;
                {
                    i = i + 1;
                    continue;
                };
            } else if b < 224 {
                seg_len += 2;
                seg_all_dots = false;
                units += 1;
                {
                    i = i + 2;
                    continue;
                };
            } else if b < 240 {
                seg_len += 3;
                seg_all_dots = false;
                units += 1;
                {
                    i = i + 3;
                    continue;
                };
            } else {
                seg_len += 4;
                seg_all_dots = false;
                units += 2;
                {
                    i = i + 4;
                    continue;
                };
            }
        }
    }
}

// std/sys/poll/test_layer.blood
#[inline]
#[cfg(test)]
pub(crate) fn poll_test_close(p: &mut Poller) -> Result<(), IoError> {
    if p.fd >= 0 {
        return Err(rt::sys::io(IoKind::Invalid, "system poller"));
    }
    if p.fd == rt::sys::MOCK_QUEUE {
        let cell: u64 = p.wake_cell;
        p.fd = rt::sys::CLOSED_QUEUE;
        p.wake_cell = 0;
        p.test_tag = None;
        rt::sys::poll_clear_wait_status(p);
        if cell != 0 {
            rt::sys::wake_close_barrier(cell);
            rt::sys::wake_cell_dec(cell);
        }
    };
    Ok(())
}

// std/sys/poll/test_layer.blood
#[inline]
#[cfg(test)]
pub(crate) fn poll_test_deregister(p: &mut Poller, fd: i32) -> Result<(), IoError> {
    rt::sys::test_require_mock(p)?;
    match rt::sys::test_find(p, fd) {
        None => Ok(()),
        Some(at) => {
            let gone: PollReg = match remove_at(&mut p.regs, at) {
                Ok(v) => v,
                Err(NotFound {}) => return Err(rt::sys::io(IoKind::NotFound, "")),
            };
            let _ = gone;
            Ok(())
        }
    }
}

// std/sys/poll/test_layer.blood
#[inline]
#[cfg(test)]
pub(crate) fn poll_test_modify(
    p: &mut Poller,
    fd: i32,
    token: Token,
    interest: Interest,
) -> Result<(), IoError> {
    rt::sys::test_require_mock(p)?;
    rt::sys::validate_poll_reg(fd, token, interest)?;
    match rt::sys::test_find(p, fd) {
        None => Err(rt::sys::io(IoKind::NotFound, "")),
        Some(at) => {
            let reg: PollReg = p.regs[at as usize];
            p.regs[at as usize] = PollReg {
                fd: reg.fd,
                token,
                interest,
                ready: reg.ready,
            };
            Ok(())
        }
    }
}

// std/sys/poll/test_layer.blood
#[inline]
#[cfg(test)]
pub(crate) fn poll_test_register(
    p: &mut Poller,
    fd: i32,
    token: Token,
    interest: Interest,
) -> Result<(), IoError> {
    rt::sys::test_require_mock(p)?;
    rt::sys::validate_poll_reg(fd, token, interest)?;
    match rt::sys::test_find(p, fd) {
        Some(_) => Err(rt::sys::io(IoKind::Exists, "")),
        None => {
            p.regs.push(PollReg {
                fd,
                token,
                interest,
                ready: rt::ReadySet::empty(),
            });
            Ok(())
        }
    }
}

// std/sys/poll/test_layer.blood
#[inline]
#[cfg(test)]
pub(crate) fn poll_test_wait(
    p: &mut Poller,
    out: &mut Vec<PollEvent>,
    timeout_ns: Option<u64>,
) -> Result<u64, IoError> {
    out.clear();
    rt::sys::test_require_mock(p)?;
    rt::sys::poll_clear_wait_status(p);
    p.waits = p.waits + 1;
    p.last_timeout = timeout_ns;
    if p.wake_cell != 0 && rt::sys::wake_clear_pending(p.wake_cell) {
        out.push(PollEvent {
            token: Token {
                raw: rt::sys::wake_cell_token(p.wake_cell),
            },
            readable: true,
            writable: false,
            hangup: false,
            error: false,
        });
    }
    let n: u64 = p.regs.len() as u64;
    for i in 0u64..n {
        let reg: PollReg = p.regs[i as usize];
        if !reg.ready.is_empty() {
            out.push(rt::sys::test_event_of(reg.token, reg.ready));
            p.regs[i as usize] = PollReg {
                fd: reg.fd,
                token: reg.token,
                interest: reg.interest,
                ready: rt::ReadySet::empty(),
            };
        }
    }
    Ok(out.len() as u64)
}

// std/sys/poll/test_layer.blood
/// Where `fd` sits in `p`'s registrations, or `None`.
#[cfg(test)]
pub(crate) fn test_find(p: &Poller, fd: i32) -> Option<u64> {
    let n: u64 = p.regs.len() as u64;
    let mut at: Option<u64> = None;
    for i in 0u64..n {
        if p.regs[i as usize].fd == fd && matches!(at, None) {
            at = Some(i);
        }
    }
    at
}

// std/sys/poll/test_layer.blood
/// Refuses a test op on a system queue: the mock keeps its own table and a kernel queue has none.
#[cfg(test)]
pub(crate) fn test_require_mock(p: &Poller) -> Result<(), IoError> {
    if p.fd != rt::sys::MOCK_QUEUE {
        return Err(rt::sys::io(IoKind::Invalid, "system poller"));
    };
    Ok(())
}

// std/sys/poll.blood
#[cfg(test)]
pub(crate) fn waker_ptr(w: &Waker) -> u64 {
    w.cell.addr()
}

// std/sys/poll.blood
/// Lives in `std.rt` so the entire `WAKE_INFLIGHT_ONE` window stays step-uncounted.
#[cfg(test)]
pub(crate) fn wake_signal(cell: u64) {
    let kind = rt::sys::wake_cell_kind(cell);
    let need_syscall: bool = kind != rt::sys::WAKE_KIND_MOCK;
    let st_addr: u64 = cell + rt::sys::WAKE_OFF_STATE;
    // Dekker fence paired with `wake_clear_pending`'s `SeqCst` CAS so a caller's prior release
    // publish cannot be reordered past reading `WAKE_STATE_PENDING == 1` on weak memory models.
    // Dekker fence paired with `wake_clear_pending`'s `SeqCst` CAS so a caller's prior release
    // publish cannot be reordered past reading `WAKE_STATE_PENDING == 1` on weak memory models.
    rt::sync::fence(rt::sync::Ordering::SeqCst);
    let won: bool = loop {
        let cur: u64 = rt::rt::atomic_load_at::<u64>(st_addr, rt::sync::Ordering::Acquire);
        if (cur & (rt::sys::WAKE_STATE_CLOSED | rt::sys::WAKE_STATE_PENDING)) != 0 {
            break false;
        }
        let next = ((cur & !rt::sys::WAKE_STATE_RETRY) | rt::sys::WAKE_STATE_PENDING)
            + (if need_syscall {
                rt::sys::WAKE_INFLIGHT_ONE
            } else {
                0
            });
        let (_, ok) = rt::rt::atomic_cas_at::<u64>(
            st_addr,
            cur,
            next,
            rt::sync::Ordering::AcqRel,
            rt::sync::Ordering::Acquire,
        );
        if ok {
            break true;
        }
    };
    if !won {
        return;
    }
    let _ = rt::rt::atomic_fetch_add_at::<u64>(
        cell + rt::sys::WAKE_OFF_SIGNALS,
        1,
        rt::sync::Ordering::Relaxed,
    );
    if !need_syscall {
        return;
    }
    if !rt::sys::wake_trigger(cell, kind) {
        let _ = rt::sys::wake_replace_pending(cell, rt::sys::WAKE_STATE_RETRY);
    }
    rt::sys::wake_end_inflight(cell);
}

// std/sys/poll.blood
/// Bind an internal wake channel to its first visible token. Later users must
/// agree on that token. Windows reads it from the slot, other backends from the cell.
#[cfg(test)]
pub(crate) fn wake_bind(p: &mut Poller, token: Token) -> bool {
    let cell = p.wake_cell;
    if !rt::sys::wake_cell_internal(cell) {
        return rt::sys::wake_cell_token(cell) == token.raw;
    }
    if rt::sys::wake_cell_kind(cell) == rt::sys::WAKE_KIND_WINSOCK {
        rt::sys::win_poll_retoken_wake_slot(p, token);
    }
    rt::rt::atomic_store_at::<u64>(
        cell + rt::sys::WAKE_OFF_TOKEN,
        token.raw,
        rt::sync::Ordering::Release,
    );
    let _ = rt::sys::wake_flags_take(cell, rt::sys::WAKE_FLAG_INTERNAL);
    true
}

// std/sys/poll.blood
#[cfg(test)]
pub(crate) fn wake_cell_inc(cell: u64) -> u64 {
    let prev = rt::rt::atomic_fetch_add_at::<u64>(
        cell + rt::sys::WAKE_OFF_REFS,
        1,
        rt::sync::Ordering::Relaxed,
    );
    rt::sys::wake_check_live(prev > 0 && prev < rt::sys::WAKE_MAX_REFS);
    cell
}

// std/sys/poll.blood
#[cfg(test)]
pub const WAKE_INFLIGHT_ONE: u64 = 8;

// std/sys/poll.blood
/// Finishes an in-flight kernel wake syscall; wakes `Poll.close` if it is draining the barrier.
#[cfg(test)]
pub(crate) fn wake_end_inflight(cell: u64) {
    let prev: u64 = rt::rt::atomic_fetch_sub_at::<u64>(
        cell + rt::sys::WAKE_OFF_STATE,
        rt::sys::WAKE_INFLIGHT_ONE,
        rt::sync::Ordering::SeqCst,
    );
    let next: u64 = prev - rt::sys::WAKE_INFLIGHT_ONE;
    if (next & rt::sys::WAKE_STATE_CLOSED) != 0 && (next & rt::sys::WAKE_INFLIGHT_MASK) == 0 {
        rt::rt::atomic_store_at::<u32>(
            cell + rt::sys::WAKE_OFF_CLOSE_WAIT,
            0,
            rt::sync::Ordering::SeqCst,
        );
        rt::rt::wake_all_u32(cell + rt::sys::WAKE_OFF_CLOSE_WAIT);
    }
}

// std/sys/poll.blood
/// The kernel half of a wake: one `eventfd` write, `EVFILT_USER` trigger or loopback byte.
/// Lives in `std.rt` (with every transitive helper) so callers holding `WAKE_INFLIGHT_ONE` or a
/// waiter firing pin never enter step-counted code.
#[cfg(test)]
pub(crate) fn wake_trigger(cell: u64, kind: u32) -> bool {
    if kind == rt::sys::WAKE_KIND_EVENTFD && cfg!(target_os = "linux") {
        return rt::sys::linux_trigger_eventfd(rt::sys::wake_cell_fd(cell));
    }
    if kind == rt::sys::WAKE_KIND_KQUEUE && cfg!(target_os = "macos") {
        let tok = Token {
            raw: rt::sys::wake_cell_token(cell),
        };
        return rt::sys::darwin_trigger_wake(rt::sys::wake_cell_fd(cell), tok);
    }
    false
}

// std/sys/pal/watch/linux.blood
/// Adds one `inotify` watch for raw OS `path` bytes (preserving valid non-UTF-8 Linux paths).
/// Returns `-1` on failure or on non-Linux hosts.
#[cfg(test)]
pub fn pal_watch_linux_add_watch(ifd: i32, path: &[u8], mask: u32) -> i32 {
    if cfg!(target_os = "linux") && rt::sys::allows_native_watch() {
        {
            let cpath: CStr = match rt::CStr::from_bytes(path) {
                Ok(v) => v,
                Err(Malformed { .. }) => return -1,
            };
            match rt::raw::sys::linux_inotify_sys::add_watch(ifd, cpath, mask) {
                Ok(v) => v,
                Err(Errno { .. }) => -1,
            }
        }
    } else {
        -1
    }
}

// std/sys/pal/watch/linux.blood
/// Closes both Linux watcher descriptors (`ep` and `ifd`). Safe on negative descriptors.
#[cfg(test)]
pub fn pal_watch_linux_close(ifd: i32, ep: i32) {
    if cfg!(target_os = "linux") && rt::sys::allows_native_watch() {
        {
            if ep >= 0 {
                let _ = match rt::raw::sys::linux_inotify_sys::close(ep) {
                    Ok(v) => v,
                    Err(Errno { .. }) => 0,
                };
            }
            if ifd >= 0 {
                let _ = match rt::raw::sys::linux_inotify_sys::close(ifd) {
                    Ok(v) => v,
                    Err(Errno { .. }) => 0,
                };
            }
        }
    }
}

// std/sys/pal/watch/linux.blood
/// Opens one Linux `inotify` descriptor (`IN_NONBLOCK | IN_CLOEXEC`) and one `epoll` descriptor
/// (`EPOLL_CLOEXEC`) with `ifd` registered for `EPOLLIN`. Fails `ENOSYS` on non-Linux hosts or
/// layers without the native watcher token.
#[cfg(test)]
pub fn pal_watch_linux_open() -> Result<LinuxWatchHandles, IoError> {
    if cfg!(target_os = "linux") && rt::sys::allows_native_watch() {
        {
            let ifd: i32 = match rt::raw::sys::linux_inotify_sys::init1(
                rt::sys::PAL_LINUX_IN_NONBLOCK | rt::sys::PAL_LINUX_IN_CLOEXEC,
            ) {
                Ok(v) => v,
                Err(Errno { code }) => return Err(rt::sys::io_of(code, "inotify_init1")),
            };
            let ep: i32 =
                match rt::raw::sys::linux_inotify_sys::epoll_create1(rt::os::EPOLL_CLOEXEC) {
                    Ok(v) => v,
                    Err(Errno { code }) => {
                        let _ = match rt::raw::sys::linux_inotify_sys::close(ifd) {
                            Ok(v) => v,
                            Err(Errno { .. }) => 0,
                        };
                        return Err(rt::sys::io_of(code, "epoll_create1"));
                    }
                };
            let ev: EpollEntry = rt::sys::linux_make_epoll_entry(rt::os::EPOLLIN, 1);
            match 'try_1: {
                let _ = match rt::raw::sys::linux_inotify_sys::epoll_ctl(
                    ep,
                    rt::os::EPOLL_CTL_ADD,
                    ifd,
                    ev,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };

                Ok(())
            } {
                Ok(()) => {}
                Err(Errno { code }) => {
                    let _ = match rt::raw::sys::linux_inotify_sys::close(ep) {
                        Ok(v) => v,
                        Err(Errno { .. }) => 0,
                    };
                    let _ = match rt::raw::sys::linux_inotify_sys::close(ifd) {
                        Ok(v) => v,
                        Err(Errno { .. }) => 0,
                    };
                    return Err(rt::sys::io_of(code, "epoll_ctl"));
                }
            };
            Ok(LinuxWatchHandles { ifd, ep })
        }
    } else {
        Err(rt::sys::io_of(libc::ENOSYS, "inotify"))
    }
}

// std/sys/pal/win/signals.blood
#[cfg(test)]
pub const WIN_SIG_INFINITE_MS: u32 = 0xFFFF_FFFF;

// std/sys/pal/win/signals.blood
#[cfg(test)]
pub const WIN_SIG_MAX_FINITE_MS: u64 = 0x7FFF_FFFF;

// std/sys/pal/win/signals.blood
#[cfg(test)]
pub const SIG_TBL_WIN_SEQ: u64 = 192;

// std/sys/pal/win/signals.blood
#[cfg(test)]
pub const WIN_SIG_CURSOR_ALIGN: u64 = 8;

// std/sys/pal/win/signals.blood
#[cfg(test)]
pub const WIN_SIG_CURSOR_BYTES: u64 = 48;

// std/sys/pal/win/signals.blood
/// Offsets inside the shared 256-byte process-wide signal table (`SIG_TBL_*` in `signals.blood`).
/// Handler installation is derived directly from `SIG_TBL_WIN_TOTAL > 0` under `sig_table_lock`.
#[cfg(test)]
pub const SIG_TBL_WIN_EPOCH: u64 = 188;

// std/sys/pal/win/signals.blood
#[cfg(test)]
pub const WIN_SIG_IDX_HUP: u64 = 2;

// std/sys/pal/win/signals.blood
#[cfg(test)]
pub const WIN_SIG_IDX_TERM: u64 = 1;

// std/sys/pal/win/signals.blood
/// Maps `dwCtrlType` to the `WATCHED_SIGNALS` table index (`0..3`), or `6` if unmapped.
#[cfg(test)]
pub(crate) fn win_ctrl_to_idx(ctrl_type: u32) -> u64 {
    match ctrl_type {
        0 => rt::sys::WIN_SIG_IDX_INT,
        1 => rt::sys::WIN_SIG_IDX_QUIT,
        2 | 6 => rt::sys::WIN_SIG_IDX_TERM,
        5 => rt::sys::WIN_SIG_IDX_HUP,
        _ => rt::sys::WATCHED_BITS,
    }
}

// std/sys/signals_tests.blood
#[cfg(test)]
/// Raw-pthread worker for the thread-exit destructor & TLS-reuse test (pure atomics, no arena).
#[cfg(test)]
pub(crate) fn sig_test_pthread_entry(arg: u64) -> u64 {
    if !cfg!(target_os = "linux") || arg == 0 {
        return 0;
    }
    let mode: u64 = rt::rt::atomic_load_at::<u64>(arg.wrapping_add(0), rt::sync::Ordering::Relaxed);
    let usr1: u8 =
        rt::rt::atomic_load_at::<u64>(arg.wrapping_add(8), rt::sync::Ordering::Relaxed) as u8;
    let usr1_bit: u64 =
        rt::rt::atomic_load_at::<u64>(arg.wrapping_add(16), rt::sync::Ordering::Relaxed);
    let tbl: u64 = rt::sys::sig_table_get();
    let tid: u64 = rt::sys::sig_current_tid();
    let raw: u64 = rt::sig_raw_tid();
    rt::rt::atomic_store_at::<u64>(arg.wrapping_add(24), tid, rt::sync::Ordering::Release);
    rt::rt::atomic_store_at::<u64>(arg.wrapping_add(32), raw, rt::sync::Ordering::Release);
    if tid == 0 {
        rt::rt::atomic_store_at::<u64>(arg.wrapping_add(40), 0, rt::sync::Ordering::Release);
        return 0;
    }
    rt::sys::sig_table_lock(tbl);
    if mode == 1 {
        let kept: bool = rt::sys::linux_tid_retain(tbl, tid, usr1, 0);
        let rel: Option<u8> = rt::sys::linux_tid_release(tbl, tid, usr1);
        let def_m: u8 = match rt::sys::linux_tid_slot_find(tbl, tid) {
            Some(at) => rt::sys::linux_tid_slot_deferred_get(at),
            None => 0,
        };
        let ok: u64 = if kept && rel == Some(0) && def_m == usr1 {
            1
        } else {
            0
        };
        rt::rt::atomic_store_at::<u64>(arg.wrapping_add(40), ok, rt::sync::Ordering::Release);
    } else {
        let spawn_m: u64 = rt::sys::linux_spawn_unblock_mask(tbl, tid);
        // Simulate a newly spawned thread whose SIGUSR1 was independently pre-blocked.
        // Simulate a newly spawned thread whose SIGUSR1 was independently pre-blocked.
        let kept: bool = rt::sys::linux_tid_retain(tbl, tid, usr1, usr1_bit);
        let rel: Option<u8> = rt::sys::linux_tid_release(tbl, tid, usr1);
        let gone: bool = matches!(rt::sys::linux_tid_slot_find(tbl, tid), None);
        let ok: u64 = if spawn_m == 0 && kept && rel == Some(0) && gone {
            1
        } else {
            0
        };
        rt::rt::atomic_store_at::<u64>(arg.wrapping_add(40), ok, rt::sync::Ordering::Release);
    }
    rt::sys::sig_table_unlock(tbl);
    0
}

// std/sys/timer_heap.blood
/// The token [[std.sys.Poll.wait_timers]] reports `slot`'s due timer under.
#[cfg(test)]
pub fn timer_token(slot: u64) -> Token {
    assert!(slot < rt::sys::TIMER_SLOTS);
    Token {
        raw: rt::sys::TIMER_TOKEN_TAG | slot,
    }
}

// std/sys/timer_heap.blood
/// `TimerHeap.pos` of a slot with no deadline whose firing [[std.sys.Poll.wait_timers]] reported
/// and nothing has taken or overwritten since; see [[std.sys.TimerHeap.take_fired]].
#[cfg(test)]
pub const TIMER_FIRED: u32 = 0xffff_fffe;

// std/sys/timer_heap.blood
/// How many slots a [[std.sys.TimerHeap]] can index: slots `0` through `TIMER_SLOTS - 1`. The
/// last two `u32` values mark a slot with no deadline and one whose reported firing is untaken.
#[cfg(test)]
pub const TIMER_SLOTS: u64 = 4294967294;

// std/sys/timer_heap.blood
/// `TimerHeap.pos` of a slot with no deadline: 4 bytes per slot rather than an 8-byte `Option<u32>`.
#[cfg(test)]
pub const TIMER_UNARMED: u32 = 0xffff_ffff;

// std/sys/timer_heap.blood
/// Whether `a` fires before `b`: the earlier deadline, then the lower slot.
#[inline]
#[cfg(test)]
pub fn timer_before(a: TimerEntry, b: TimerEntry) -> bool {
    a.due < b.due || (a.due == b.due && a.slot < b.slot)
}

// std/sys/timer_heap.blood
/// Moves the entry at `from` toward the leaves while one of its up to four children fires first.
#[cfg(test)]
pub fn timer_sift_down(h: &mut TimerHeap, from: u64) {
    let n: u64 = h.heap.len() as u64;
    let entry: TimerEntry = h.heap[from as usize];
    let landed: u64 = {
        let mut i: u64 = from;
        loop {
            let first: u64 = 4 * i + 1;
            if first >= n {
                break i;
            }
            let end: u64 = if first + 4 < n { first + 4 } else { n };
            let (best, child) = {
                let (mut c, mut m, mut me): (u64, u64, TimerEntry) =
                    (first + 1, first, h.heap[first as usize]);
                loop {
                    if c >= end {
                        break (m, me);
                    }
                    let ce: TimerEntry = h.heap[c as usize];
                    if rt::sys::timer_before(ce, me) {
                        {
                            (c, m, me) = (c + 1, c, ce);
                            continue;
                        };
                    } else {
                        {
                            c = c + 1;
                            continue;
                        };
                    }
                }
            };
            if !rt::sys::timer_before(child, entry) {
                break i;
            }
            h.heap[i as usize] = child;
            h.pos[child.slot as u64 as usize] = i as u32;
            {
                i = best;
                continue;
            };
        }
    };
    h.heap[landed as usize] = entry;
    h.pos[entry.slot as u64 as usize] = landed as u32;
}

// std/sys/timer_heap.blood
/// Moves the entry at `from` toward the root while it fires before its parent.
#[cfg(test)]
pub fn timer_sift_up(h: &mut TimerHeap, from: u64) {
    let entry: TimerEntry = h.heap[from as usize];
    let landed: u64 = {
        let mut i: u64 = from;
        loop {
            if i == 0 {
                break 0;
            }
            let p: u64 = (i - 1) / 4;
            let parent: TimerEntry = h.heap[p as usize];
            if !rt::sys::timer_before(entry, parent) {
                break i;
            }
            h.heap[i as usize] = parent;
            h.pos[parent.slot as u64 as usize] = i as u32;
            {
                i = p;
                continue;
            };
        }
    };
    h.heap[landed as usize] = entry;
    h.pos[entry.slot as u64 as usize] = landed as u32;
}

// std/sys/host.blood
/// The value of a tuning knob named `BLOOD_<suffix>` (for example `BLOOD_VERIFY` or
/// `BLOOD_DB`), or `None` when it is unset or empty.
#[cfg(test)]
pub fn env_knob(suffix: &str) -> Option<Str> {
    rt::sys::env::var_non_empty(&rt::str_concat("BLOOD_", suffix))
}

// std/sys/dns.blood
#[cfg(test)]
pub const EAI_AGAIN: i32 = rt::dns_eai_for_os(target_os()).again;

// std/sys/dns.blood
/// `getaddrinfo` error codes (`<netdb.h>` / `<ws2tcpip.h>`): negative under Linux glibc, small
/// positive values on Darwin, Winsock error codes on Windows.
#[cfg(test)]
pub const EAI_BADFLAGS: i32 = rt::dns_eai_for_os(target_os()).badflags;

// std/sys/dns.blood
#[cfg(test)]
pub const EAI_FAIL: i32 = rt::dns_eai_for_os(target_os()).fail_code;

// std/sys/dns.blood
#[cfg(test)]
pub const EAI_FAMILY: i32 = rt::dns_eai_for_os(target_os()).family;

// std/sys/dns.blood
#[cfg(test)]
pub const EAI_MEMORY: i32 = rt::dns_eai_for_os(target_os()).memory;

// std/sys/dns.blood
#[cfg(test)]
pub const EAI_NODATA: i32 = rt::dns_eai_for_os(target_os()).nodata;

// std/sys/dns.blood
#[cfg(test)]
pub const EAI_NONAME: i32 = rt::dns_eai_for_os(target_os()).noname;

// std/sys/dns.blood
#[cfg(test)]
pub const EAI_OVERFLOW: i32 = rt::dns_eai_for_os(target_os()).overflow;

// std/sys/dns.blood
#[cfg(test)]
pub const EAI_SERVICE: i32 = rt::dns_eai_for_os(target_os()).service;

// std/sys/dns.blood
#[cfg(test)]
pub const EAI_SOCKTYPE: i32 = rt::dns_eai_for_os(target_os()).socktype;

// std/sys/dns.blood
#[cfg(test)]
pub const EAI_SYSTEM: i32 = rt::dns_eai_for_os(target_os()).system;

// std/sys/pal/win/tls_roots.blood
#[cfg(test)]
pub const WIN_CERT_ARCHIVED_PROP_ID: u32 = 19;

// std/sys/pal/win/tls_roots.blood
#[cfg(test)]
pub const WIN_CERT_CTX_OFF_CB_ENCODED: u64 = 16;

// std/sys/pal/win/tls_roots.blood
#[cfg(test)]
pub const WIN_CERT_CTX_OFF_ENCODING: u64 = 0;

// std/sys/pal/win/tls_roots.blood
#[cfg(test)]
pub const WIN_CERT_CTX_OFF_PB_ENCODED: u64 = 8;

// std/sys/pal/win/tls_roots.blood
/// Win64 `CERT_CONTEXT` layout (`wincrypt.h`, 40 bytes):
/// `dwCertEncodingType` (+0), `pbCertEncoded` (+8), `cbCertEncoded` (+16), `pCertInfo` (+24),
/// `hCertStore` (+32).
#[cfg(test)]
pub const WIN_CERT_CTX_SIZE: u64 = 40;

// std/sys/pal/win/tls_roots.blood
#[cfg(test)]
pub const WIN_CERT_DISALLOWED_CA_FILETIME_PROP_ID: u32 = 128;

// std/sys/pal/win/tls_roots.blood
#[cfg(test)]
pub const WIN_CERT_DISALLOWED_ENHKEY_USAGE_PROP_ID: u32 = 122;

// std/sys/pal/win/tls_roots.blood
#[cfg(test)]
pub const WIN_CERT_DISALLOWED_FILETIME_PROP_ID: u32 = 104;

// std/sys/pal/win/tls_roots.blood
#[cfg(test)]
pub const WIN_CERT_FIND_PROP_ONLY_ENHKEY_USAGE_FLAG: u32 = 4;

// std/sys/pal/win/tls_roots.blood
#[cfg(test)]
pub const WIN_CERT_NOT_BEFORE_ENHKEY_USAGE_PROP_ID: u32 = 127;

// std/sys/pal/win/tls_roots.blood
#[cfg(test)]
pub const WIN_CERT_NOT_BEFORE_FILETIME_PROP_ID: u32 = 126;

// std/sys/pal/win/tls_roots.blood
#[cfg(test)]
pub const WIN_CERT_ROOT_PROGRAM_NAME_CONSTRAINTS_PROP_ID: u32 = 84;

// std/sys/pal/win/tls_roots.blood
#[cfg(test)]
pub const WIN_CRYPT_E_NOT_FOUND: u32 = 0x8009_2004;

// std/sys/pal/win/tls_roots.blood
/// Win64 `CERT_ENHKEY_USAGE` layout (`wincrypt.h`, 16 bytes):
/// `cUsageIdentifier` (+0), `rgpszUsageIdentifier` (+8).
#[cfg(test)]
pub const WIN_EKU_HDR_SIZE: u64 = 16;

// std/sys/pal/win/tls_roots.blood
#[cfg(test)]
pub const WIN_EKU_OFF_COUNT: u64 = 0;

// std/sys/pal/win/tls_roots.blood
#[cfg(test)]
pub const WIN_EKU_OFF_OIDS_PTR: u64 = 8;

// std/sys/pal/win/tls_roots.blood
/// Retained for `std/os/sys_abi_tests.blood` ABI constant verification (not an enum-end code).
#[cfg(test)]
pub const WIN_ERROR_NO_MORE_ITEMS: u32 = 259;

// std/sys/pal/win/poll.blood
#[cfg(test)]
pub const WIN_WSAEINTR: i32 = 10004;

// std/sys/pal/win/tls_roots.blood
/// Win32 CryptoAPI constants verified against `<wincrypt.h>` (x86_64-pc-windows-msvc).
#[cfg(test)]
pub const WIN_X509_ASN_ENCODING: u32 = 0x0000_0001;

// std/sys/pal/win/fs/convert.blood
/// Maps Win32 `dwFileAttributes` and optional `reparse_tag` into POSIX `st_mode`:
/// - Name-surrogate reparse point -> `0xA000` (`S_IFLNK`)
/// - `IO_REPARSE_TAG_APPEXECLINK` -> `0x8000` (`S_IFREG`, handled safely without crashing)
/// - `FILE_ATTRIBUTE_DIRECTORY` -> `0x4000` (`S_IFDIR`)
/// - Regular -> `0x8000` (`S_IFREG`)
/// - `FILE_ATTRIBUTE_READONLY` clears `0o222` (`146`) write permission bits.
#[cfg(test)]
pub fn win_attrs_to_mode(attrs: u32, reparse_tag: u32) -> u16 {
    let ftype: u16 = if rt::sys::win_is_symlink_or_junction(attrs, reparse_tag) {
        0xA000
    } else if (attrs & rt::WIN_ATTR_REPARSE_POINT) != 0
        && reparse_tag == rt::sys::WIN_REPARSE_TAG_APPEXECLINK
    {
        0x8000
    } else if (attrs & rt::WIN_ATTR_DIRECTORY) != 0 {
        0x4000
    } else {
        0x8000
    };
    let base_perm: u16 = if ftype == 0xA000 {
        511
    } else if ftype == 0x4000 {
        493
    } else {
        420
    };
    let perm: u16 = if (attrs & rt::WIN_ATTR_READONLY) != 0 {
        base_perm & !146
    } else {
        base_perm
    };
    ftype | perm
}

// std/sys/pal/win/fs/convert.blood
/// Populates `st` (`CStat`) at the target's `StatLayout` offsets from Win32 metadata fields.
/// Computes `st_blocks` as ceiling 512-byte blocks from `alloc_bytes`.
#[cfg(test)]
pub fn win_pack_cstat(
    st: &mut CStat,
    identity: Option<FileId>,
    mode: u16,
    nlink: u64,
    size: u64,
    alloc_bytes: u64,
    atime_sec: i64,
    atime_nsec: i64,
    mtime_sec: i64,
    mtime_nsec: i64,
    ctime_sec: i64,
    ctime_nsec: i64,
) {
    let n: StatLayout = rt::sys::stat_layout();
    for i in 0u64..18 {
        st.words[i as usize] = 0;
    }
    let clamped_nlink: u64 = if nlink > n.nlink_mask {
        n.nlink_mask
    } else {
        nlink
    };
    st.words[n.mode_at as usize] = ((mode as u64) << n.mode_shift as u64) as i64;
    st.words[n.nlink_at as usize] =
        st.words[n.nlink_at as usize] | (clamped_nlink << n.nlink_shift) as i64;
    if let Some(id) = identity {
        st.words[rt::WIN_STAT_VOLUME as usize] = id.dev as i64;
        st.words[n.ino_at as usize] = id.low as i64;
        st.words[rt::WIN_STAT_ID_HIGH as usize] = id.high as i64;
    }
    st.words[n.size_at as usize] = size as i64;
    let blocks: u64 = if alloc_bytes == 0 {
        0
    } else {
        ((alloc_bytes - 1) >> 9u64) + 1
    };
    st.words[n.blocks_at as usize] = blocks as i64;
    st.words[n.atime_at as usize] = atime_sec;
    st.words[(n.atime_at + 1) as usize] = atime_nsec;
    st.words[n.mtime_at as usize] = mtime_sec;
    st.words[(n.mtime_at + 1) as usize] = mtime_nsec;
    st.words[n.ctime_at as usize] = ctime_sec;
    st.words[(n.ctime_at + 1) as usize] = ctime_nsec;
}

// std/sys/poll/test_layer.blood
/// The event `ready` reports for `token`: each [[std.sys.Ready]] flag sets one field.
#[cfg(test)]
pub(crate) fn test_event_of(token: Token, ready: ReadySet) -> PollEvent {
    PollEvent {
        token,
        readable: ready.contains(Ready::Readable),
        writable: ready.contains(Ready::Writable),
        hangup: ready.contains(Ready::Hangup),
        error: ready.contains(Ready::Failed),
    }
}

// std/sys/poll.blood
/// Whether the cell exists only for task-scope cancellation (no [[std.sys.Waker]] handed out).
#[cfg(test)]
pub(crate) fn wake_cell_internal(cell: u64) -> bool {
    (rt::rt::atomic_load_at::<u32>(cell + rt::sys::WAKE_OFF_FLAGS, rt::sync::Ordering::Acquire)
        & rt::sys::WAKE_FLAG_INTERNAL)
        != 0
}

// std/sys/pal/win/poll.blood
/// Re-tags the private wake slot with `token` once `Poller.waker` adopts an internal-only channel.
#[cfg(test)]
pub(crate) fn win_poll_retoken_wake_slot(p: &mut Poller, token: Token) {
    let n: u64 = p.win_meta.len() as u64;
    for i in 0u64..n {
        let m: WinPollMeta = p.win_meta[i as usize];
        if m.is_wake {
            p.win_meta[i as usize] = WinPollMeta {
                fd: m.fd,
                slot_gen: m.slot_gen,
                token,
                interest: m.interest,
                is_wake: true,
            };
        }
    }
}

// std/sys/poll.blood
#[cfg(test)]
pub const WAKE_MAX_REFS: u64 = 4611686018427387904;

// std/sys/poll/backend.blood
/// Triggers the registered Darwin `EVFILT_USER` wake knote, retrying `EINTR`.
#[cfg(test)]
pub fn darwin_trigger_wake(kq: i32, token: Token) -> bool {
    let ch = rt::sys::darwin_wake_trigger_change(token);
    loop {
        let c = rt::sys::darwin_kevent_one(kq, ch);
        if c != libc::EINTR {
            break c == 0;
        }
    }
}

// std/sys/poll/backend.blood
/// Writes `1u64` to Linux `eventfd` `efd` from the stack, retrying `EINTR` and treating `EAGAIN`
/// (counter already saturated at `u64::MAX - 1`, so already readable) as success.
#[cfg(test)]
pub fn linux_trigger_eventfd(efd: i32) -> bool {
    if !cfg!(target_os = "linux") {
        return false;
    }
    let one = EventFdBuf { value: 1 };
    loop {
        let sent = match 'try_2: {
            Ok((match rt::raw::os::epoll_sys::eventfd_write(efd, one, 8) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            }) == 8)
        } {
            Ok(v) => v,
            Err(Errno { code }) => {
                if code == libc::EINTR {
                    continue;
                }
                code == libc::EAGAIN
            }
        };
        break sent;
    }
}

// std/sys/pal/watch/linux.blood
/// Non-blocking read from the Linux `inotify` fd. Returns bytes read, or `-1` on `EAGAIN`/error.
#[cfg(test)]
pub fn pal_watch_linux_read(ifd: i32, buf: &mut [u8]) -> i64 {
    if cfg!(target_os = "linux") && rt::sys::allows_native_watch() {
        match rt::raw::sys::linux_inotify_sys::read(ifd, buf) {
            Ok(v) => v,
            Err(Errno { .. }) => -1,
        }
    } else {
        -1
    }
}

// std/sys/pal/watch.blood
#[cfg(test)]
pub const PAL_LINUX_IN_CLOEXEC: i32 = 524288;

// std/sys/pal/watch.blood
#[cfg(test)]
pub const PAL_LINUX_IN_NONBLOCK: i32 = 2048;

// std/sys/pal/watch/linux.blood
// ============================================================================
// Linux PAL (`inotify` + `epoll`)
// ============================================================================
#[cfg(test)]
pub(crate) fn linux_make_epoll_entry(want: u32, data: u64) -> EpollEntry {
    let lay: EpollLayout = rt::os::epoll_layout(rt::os::host_cpu());
    let mut words: [u32; 4] = [0u32; 4];
    words[0] = want;
    words[lay.data_at as usize] = (data & 0xFFFF_FFFF) as u32;
    words[(lay.data_at + 1) as usize] = (data >> 32) as u32;
    EpollEntry { words }
}

// std/sys/pal/win/signals.blood
/// `WATCHED_SIGNALS` indices for the four signals Windows console control events map to.
#[cfg(test)]
pub const WIN_SIG_IDX_INT: u64 = 0;

// std/sys/pal/win/signals.blood
#[cfg(test)]
pub const WIN_SIG_IDX_QUIT: u64 = 3;

// std/sys/timer_heap.blood
/// Pops the root entry when its deadline is at or before `now` and stores `mark` into its `pos`
/// slot (`TIMER_UNARMED` or `TIMER_FIRED`), skipping the general `set(slot, .None)` lookup and
/// sift-up branch.
#[cfg(test)]
pub(crate) fn timer_pop_due_mark(h: &mut TimerHeap, now: u64, mark: u32) -> Option<u64> {
    let n: u64 = h.heap.len() as u64;
    if n == 0 {
        return None;
    }
    let root: TimerEntry = h.heap[0];
    if root.due > now {
        return None;
    }
    let slot: u64 = root.slot as u64;
    let last: u64 = n - 1;
    h.pos[slot as usize] = mark;
    if last == 0 {
        h.heap.truncate(0);
        return Some(slot);
    }
    let moved: TimerEntry = h.heap[last as usize];
    h.heap.truncate(last as usize);
    h.heap[0] = moved;
    h.pos[moved.slot as u64 as usize] = 0;
    rt::sys::timer_sift_down(h, 0);
    Some(slot)
}

// std/sys/timer_heap.blood
/// The high word reserved for timer events: [[std.sys.timer_token]] is `TIMER_TOKEN_TAG | slot`.
/// A loop that uses [[std.sys.Poll.wait_timers]] must give every descriptor and every
/// [[std.sys.Poller.waker]] a token whose high word differs, or its events decode as timers too.
/// [[std.sys.WAKE_TOKEN]]'s high word is `0xffff_ffff`, so it never collides.
#[cfg(test)]
pub const TIMER_TOKEN_TAG: u64 = 0xffff_fffe_0000_0000;

// std/sys/read_pipe.blood
/// Waits up to `timeout_ns` for POSIX descriptor `fd` to become readable and reads up to
/// `std.sys.READ_SPARE` bytes into `into` inside a single `std.rt` blocking bracket, using the
/// runtime monotonic clock and slicing waits by `pool_host_wait_slice_ns`. Zero polls once.
/// When `eio_is_eof` is true (such as a Linux PTY master whose slave closed), `EIO` yields `0`.
#[cfg(test)]
pub fn read_fd_within(
    fd: i32,
    program: &str,
    into: &mut Bytes,
    timeout_ns: u64,
    eio_is_eof: bool,
) -> Result<u64, IoError> {
    let now = rt::rt::monotonic_ns();
    let deadline = now.saturating_add(timeout_ns);
    rt::read_fd_until(fd, program, into, now, deadline, eio_is_eof)
}
