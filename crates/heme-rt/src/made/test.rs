//! Translated from `std.test`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/test/trap.blood
/// Runs `run` in a forked child whose stderr is captured on a pipe, then answers the child's wait
/// status and the text it wrote there. A destructive probe is confined to that child, and a trap
/// inside it reaches the parent only as `_exit(101)` and its report on stderr.
pub fn child_report(run: impl FnOnce()) -> Result<(i32, Str), Errno> {
    let mut fds: PipePair = PipePair {
        read: -1,
        write: -1,
    };
    let _ = rt::raw::test::trap_child::pipe(&mut fds)?;
    let pid: i32 = match rt::raw::test::trap_child::fork() {
        Ok(v) => v,
        Err(e) => {
            rt::os::close_quiet(rt::os::from_raw(fds.read));
            rt::os::close_quiet(rt::os::from_raw(fds.write));
            return Err(e);
        }
    };
    if pid == 0 {
        let _ = rt::raw::test::trap_child::alarm(5);
        rt::os::close_quiet(rt::os::from_raw(fds.read));
        match 'try_1: {
            let _ = match rt::raw::test::trap_child::dup2(fds.write, 2) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };

            Ok(())
        } {
            Ok(()) => {}
            Err(Errno { .. }) => rt::raw::sys::proc_sys::_exit(99),
        };
        if fds.write != 2 {
            rt::os::close_quiet(rt::os::from_raw(fds.write));
        }
        run();
        rt::raw::sys::proc_sys::_exit(0);
    }
    rt::os::close_quiet(rt::os::from_raw(fds.write));
    rt::test::collect_child_report(fds.read, pid)
}

// std/test/host_helpers.blood
/// Creates a directory link at `link_path` pointing to `target` (`ln -s` on POSIX, unprivileged
/// `cmd.exe /d /s /c mklink /J` NTFS junction on Windows).
pub fn make_dir_link(link_path: &str, target: &str) -> Result<(), IoError> {
    rt::test::make_dir_link_in(rt::path::host_flavor(), link_path, target)
}

// std/test/temp_dir.blood
/// Reads the preferred temp directory environment variable under `flavor`, delegating to
/// [[std.sys.temp_dir_for]]: `TMPDIR` -> `"/tmp"` on POSIX; [[std.path.WIN_TEMP_VARS]] (`TEMP`,
/// `TMP`, `TMPDIR`) -> `%SystemRoot%\Temp` (defaulting `SystemRoot` to `"C:\\Windows"`) on Windows,
/// skipping unset or empty values and trimming trailing non-root separators.
pub fn tmp_base_in(flavor: PathFlavor) -> Str {
    rt::sys::temp_dir_for(flavor)
}

// std/test/temp_dir.blood
/// The directory `TMPDIR` (POSIX) or `TEMP`/`TMP`/`TMPDIR`/`%SystemRoot%\Temp` (Windows) names, canonical and checked
/// to be an existing directory. A test provides `std.sys.Env.Test` to keep it in memory.
pub fn tmp_root() -> Result<Str, IoError> {
    rt::test::tempdir_root_of(&rt::test::tmp_base_in(rt::path::host_flavor()))
}

// std/test/host_helpers.blood
/// Creates a file symlink at `link_path` pointing to `target` (`ln -s` on POSIX, `mklink` on
/// Windows). Returns `true` when created, or `false` cleanly on Windows if `ERROR_PRIVILEGE_NOT_HELD`.
pub fn try_make_file_link(link_path: &str, target: &str) -> Result<bool, IoError> {
    rt::test::try_make_file_link_in(rt::path::host_flavor(), link_path, target)
}

// std/test/trap.blood
/// Waits for `pid` and answers its raw wait status, retrying an interrupted wait.
pub fn wait_status(pid: i32) -> Result<i32, Errno> {
    let mut st: SpawnStatus = SpawnStatus { value: 0 };
    Ok(loop {
        let got: Attempt<i32> = match 'try_2: {
            Ok(Attempt::Done(
                match rt::raw::test::trap_child::wait(pid, &mut st, 0) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                },
            ))
        } {
            Ok(v) => v,
            Err(Errno { code }) => rt::os::interrupted::<i32>(code),
        };
        if matches!(rt::os::settle(got)?, Some(_)) {
            break st.value;
        }
    })
}

// std/test/layers.blood
#[inline]
pub(crate) fn clock_test_advance(
    state: &std::sync::Arc<rt::sync::Mutex<ClockTestState>>,
    d: Duration,
) {
    if d.ns > 0 {
        (|st: &mut ClockTestState| -> () {
            st.ns = rt::rt::add_sat_u64(st.ns, d.ns as u64);
        })(&mut *state.lock());
    }
}

// std/test/layers.blood
#[inline]
pub(crate) fn clock_test_empty() -> ClockTestState {
    ClockTestState { ns: 0, step_ns: 0 }
}

// std/test/layers.blood
#[inline]
pub(crate) fn clock_test_read(state: &std::sync::Arc<rt::sync::Mutex<ClockTestState>>) -> u64 {
    (|st: &mut ClockTestState| -> u64 {
        let got: u64 = st.ns;
        st.ns = rt::rt::add_sat_u64(st.ns, st.step_ns);
        got
    })(&mut *state.lock())
}

// std/test/layers.blood
#[inline]
pub(crate) fn clock_test_reading(state: &std::sync::Arc<rt::sync::Mutex<ClockTestState>>) -> u64 {
    (|st: &mut ClockTestState| st.ns)(&mut *state.lock())
}

// std/test/layers.blood
#[inline]
pub(crate) fn clock_test_reset(state: &std::sync::Arc<rt::sync::Mutex<ClockTestState>>) {
    (|st: &mut ClockTestState| -> () {
        st.ns = 0;
        st.step_ns = 0;
    })(&mut *state.lock());
}

// std/test/layers.blood
#[inline]
pub(crate) fn clock_test_set_step(
    state: &std::sync::Arc<rt::sync::Mutex<ClockTestState>>,
    d: Duration,
) {
    let step: u64 = if d.ns > 0 { d.ns as u64 } else { 0 };
    (|st: &mut ClockTestState| -> () {
        st.step_ns = step;
    })(&mut *state.lock());
}

// std/test/layers.blood
/// A wall reading clamped at `std.i64.MAX`: the latest nanosecond a `std.time.Timestamp` holds,
/// so an advanced wall clock never wraps negative.
#[inline]
pub(crate) fn step_wall_ns(ns: u64) -> i64 {
    if ns > i64::MAX as u64 {
        i64::MAX
    } else {
        ns as i64
    }
}

// std/test/layers.blood
#[inline]
pub(crate) fn env_test_arg(
    state: &std::sync::Arc<rt::sync::Mutex<EnvTestState>>,
    i: u64,
) -> Option<Str> {
    let mut got: Option<Str> = None;
    (|st: &mut EnvTestState| -> () {
        got = if i < st.args.len() as u64 {
            Some(st.args[i as usize].clone())
        } else {
            None
        };
    })(&mut *state.lock());
    got
}

// std/test/layers.blood
#[inline]
pub(crate) fn env_test_arg_bytes(
    state: &std::sync::Arc<rt::sync::Mutex<EnvTestState>>,
    i: u64,
) -> Option<Bytes> {
    let mut got: Option<Bytes> = None;
    (|st: &mut EnvTestState| -> () {
        got = if i < st.raw_args.len() as u64 {
            Some(rt::clone_vec(&st.raw_args[i as usize]))
        } else {
            None
        };
    })(&mut *state.lock());
    got
}

// std/test/layers.blood
#[inline]
pub(crate) fn env_test_clear_args(state: &std::sync::Arc<rt::sync::Mutex<EnvTestState>>) {
    (|st: &mut EnvTestState| -> () {
        st.args.truncate(0);
        st.raw_args.truncate(0);
    })(&mut *state.lock());
}

// std/test/layers.blood
#[inline]
pub(crate) fn env_test_empty() -> EnvTestState {
    EnvTestState {
        vars: rt::EnvMap::empty(),
        args: Vec::new(),
        raw_args: Vec::new(),
        host: Str::lit("test-host"),
    }
}

// std/test/layers.blood
#[inline]
pub(crate) fn env_test_hostname(state: &std::sync::Arc<rt::sync::Mutex<EnvTestState>>) -> Str {
    let mut got: Str = Str::new();
    (|st: &mut EnvTestState| -> () {
        got = st.host.clone();
    })(&mut *state.lock());
    got
}

// std/test/layers.blood
#[inline]
pub(crate) fn env_test_push_arg(state: &std::sync::Arc<rt::sync::Mutex<EnvTestState>>, a: &str) {
    let mut raw: Bytes = Bytes::with_capacity(a.len());
    rt::push_bytes(&mut raw, a.as_bytes());
    (|st: &mut EnvTestState| -> () {
        st.args.push(rt::owned(&a));
        st.raw_args.push(rt::clone_vec(&raw));
    })(&mut *state.lock());
}

// std/test/layers.blood
#[inline]
pub(crate) fn env_test_push_arg_bytes(
    state: &std::sync::Arc<rt::sync::Mutex<EnvTestState>>,
    a: &[u8],
) {
    let mut raw: Bytes = Bytes::with_capacity(a.len());
    rt::push_bytes(&mut raw, a);
    let lossy: Str = rt::text::from_utf8_lossy(a);
    (|st: &mut EnvTestState| -> () {
        st.args.push(lossy.clone());
        st.raw_args.push(rt::clone_vec(&raw));
    })(&mut *state.lock());
}

// std/test/layers.blood
#[inline]
pub(crate) fn env_test_set(
    state: &std::sync::Arc<rt::sync::Mutex<EnvTestState>>,
    name: &str,
    value: &str,
) {
    let patch: EnvPatch = match rt::EnvPatch::new().set(name, value) {
        Ok(p) => p,
        Err(_) => return,
    };
    rt::test::env_test_apply(state, &patch);
}

// std/test/layers.blood
#[inline]
pub(crate) fn env_test_set_bytes(
    state: &std::sync::Arc<rt::sync::Mutex<EnvTestState>>,
    name: &str,
    value: &[u8],
) -> Result<(), Malformed> {
    let key_bytes: Vec<u8> = name.as_bytes().to_vec();
    let patch: EnvPatch = rt::EnvPatch::new().set_bytes(&key_bytes, value)?;
    rt::test::env_test_apply(state, &patch);
    Ok(())
}

// std/test/layers.blood
#[inline]
pub(crate) fn env_test_set_hostname(
    state: &std::sync::Arc<rt::sync::Mutex<EnvTestState>>,
    h: &str,
) {
    (|st: &mut EnvTestState| -> () {
        st.host = rt::owned(&h);
    })(&mut *state.lock());
}

// std/test/layers.blood
#[inline]
pub(crate) fn env_test_unset(state: &std::sync::Arc<rt::sync::Mutex<EnvTestState>>, name: &str) {
    rt::test::env_test_apply(state, &rt::EnvPatch::new().unset(name));
}

// std/test/layers.blood
#[inline]
pub(crate) fn env_test_var(
    state: &std::sync::Arc<rt::sync::Mutex<EnvTestState>>,
    name: &str,
) -> Option<Str> {
    let mut got: Option<Str> = None;
    (|st: &mut EnvTestState| -> () {
        got = st.vars.get(name);
    })(&mut *state.lock());
    got
}

// std/test/layers.blood
#[inline]
pub(crate) fn env_test_var_bytes(
    state: &std::sync::Arc<rt::sync::Mutex<EnvTestState>>,
    name: &str,
) -> Option<Bytes> {
    let mut got: Option<Bytes> = None;
    (|st: &mut EnvTestState| -> () {
        got = st.vars.get_bytes(name);
    })(&mut *state.lock());
    got
}

// std/test/layers.blood
#[inline]
pub(crate) fn env_test_var_count(state: &std::sync::Arc<rt::sync::Mutex<EnvTestState>>) -> u64 {
    (|st: &mut EnvTestState| st.vars.len())(&mut *state.lock())
}

// std/test/layers.blood
#[inline]
pub(crate) fn env_test_vars_bytes(
    state: &std::sync::Arc<rt::sync::Mutex<EnvTestState>>,
) -> Vec<EnvEntryBytes> {
    let mut got: Vec<EnvEntryBytes> = Vec::new();
    (|st: &mut EnvTestState| -> () {
        got = st.vars.entries_bytes();
    })(&mut *state.lock());
    got
}

// std/test/memfs.blood
pub(crate) fn memfs_empty() -> MemFsBox {
    MemFsBox {
        tree: rt::sim::mem_tree(),
        fds: Vec::new(),
        ranges: Vec::new(),
        slot_paths: Vec::new(),
        ino: rt::Map::new(),
        files_by_id: rt::Map::new(),
        mtime_by_id: rt::Map::new(),
        clock_ns: 0,
        next_id: 0,
    }
}

// std/test/memfs.blood
pub(crate) fn memfs_locked_close(
    fs: &std::sync::Arc<rt::sync::Mutex<MemFsBox>>,
    fd: i32,
) -> Result<(), IoError> {
    let mut got: Result<(), IoError> = Err(rt::test::memfs_unlocked());
    (|m: &mut MemFsBox| -> () {
        got = match 'try_1: {
            let d: SimFd = match rt::test::memfs_fd(m, fd) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            let slot: u64 = rt::test::memfs_slot(fd);
            match set_at(&mut m.fds, slot, None) {
                Ok(()) => {}
                Err(NotFound {}) => break 'try_1 Err(rt::sys::io(IoKind::Invalid, &d.path)),
            };
            rt::sim::mem_tree_drop_ranges(&mut m.ranges, slot);
            rt::test::memfs_box_prune(m);
            Ok(Ok(()))
        } {
            Ok(v) => v,
            Err(e) => Err(e),
        };
    })(&mut *fs.lock());
    rt::test::memfs_held::<()>(got)
}

// std/test/memfs.blood
pub(crate) fn memfs_locked_copy_file(
    fs: &std::sync::Arc<rt::sync::Mutex<MemFsBox>>,
    from: &str,
    to: &str,
    opts: CopyOptions,
) -> Result<u64, IoError> {
    let mut got: Result<u64, IoError> = Err(rt::test::memfs_unlocked());
    (|m: &mut MemFsBox| -> () {
        got = match 'try_1: {
            Ok(Ok(match rt::test::memfs_copy_in_box(m, from, to, opts) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            }))
        } {
            Ok(v) => v,
            Err(e) => Err(e),
        };
    })(&mut *fs.lock());
    rt::test::memfs_held::<u64>(got)
}

// std/test/memfs.blood
pub(crate) fn memfs_locked_create_dir(
    fs: &std::sync::Arc<rt::sync::Mutex<MemFsBox>>,
    path: &str,
) -> Result<(), IoError> {
    let mut got: Result<(), IoError> = Err(rt::test::memfs_unlocked());
    (|m: &mut MemFsBox| -> () {
        got = match 'try_1: {
            Ok(Ok(match rt::sim::mem_tree_create_dir(&mut m.tree, path) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            }))
        } {
            Ok(v) => v,
            Err(e) => Err(e),
        };
    })(&mut *fs.lock());
    rt::test::memfs_held::<()>(got)
}

// std/test/memfs.blood
pub(crate) fn memfs_locked_exchange(
    fs: &std::sync::Arc<rt::sync::Mutex<MemFsBox>>,
    from: &str,
    to: &str,
) -> Result<(), IoError> {
    let mut got: Result<(), IoError> = Err(rt::test::memfs_unlocked());
    (|m: &mut MemFsBox| -> () {
        got = match 'try_1: {
            match rt::sim::mem_tree_exchange_with_ino(&mut m.tree, &mut m.ino, from, to) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            Ok(Ok(()))
        } {
            Ok(v) => v,
            Err(e) => Err(e),
        };
    })(&mut *fs.lock());
    rt::test::memfs_held::<()>(got)
}

// std/test/memfs.blood
pub(crate) fn memfs_locked_exists(
    fs: &std::sync::Arc<rt::sync::Mutex<MemFsBox>>,
    path: &str,
) -> Result<bool, IoError> {
    let mut got: Result<bool, IoError> = Err(rt::test::memfs_unlocked());
    (|m: &mut MemFsBox| -> () {
        got = match 'try_1: {
            Ok(Ok(match rt::sim::mem_tree_exists(&m.tree, path) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            }))
        } {
            Ok(v) => v,
            Err(e) => Err(e),
        };
    })(&mut *fs.lock());
    rt::test::memfs_held::<bool>(got)
}

// std/test/memfs.blood
pub(crate) fn memfs_locked_link(
    fs: &std::sync::Arc<rt::sync::Mutex<MemFsBox>>,
    from: &str,
    to: &str,
) -> Result<(), IoError> {
    let mut got: Result<(), IoError> = Err(rt::test::memfs_unlocked());
    (|m: &mut MemFsBox| -> () {
        got = match 'try_1: {
            if from.is_empty() {
                break 'try_1 Err(rt::sys::io(IoKind::NotFound, from));
            }
            if to.is_empty() {
                break 'try_1 Err(rt::sys::io(IoKind::NotFound, to));
            }
            let f: Str = match rt::sim::mem_tree_walk(&m.tree, from, true) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            if m.tree.dirs.contains(&f) {
                break 'try_1 Err(rt::sys::io(IoKind::NotPermitted, from));
            }
            let was_file: bool = m.tree.files.contains(&f);
            let was_link: bool = m.tree.links.contains(&f);
            if !was_file && !was_link {
                break 'try_1 Err(rt::sys::io(IoKind::NotFound, from));
            }
            if rt::sim::mem_tree_has_trailing_slash(to) {
                break 'try_1 Err(rt::sys::io(IoKind::NotDir, to));
            }
            let t: Str = match rt::sim::mem_tree_walk(&m.tree, to, true) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            if rt::sim::mem_tree_has_dot_leaf(to) {
                break 'try_1 Err(rt::sys::io(IoKind::Exists, to));
            }
            if m.tree.files.contains(&t) || m.tree.dirs.contains(&t) || m.tree.links.contains(&t) {
                break 'try_1 Err(rt::sys::io(IoKind::Exists, to));
            }
            let src_id: u64 = rt::test::memfs_box_bind(m, &f);
            if was_file {
                if !m.files_by_id.contains(&src_id) {
                    {
                        let v = m
                            .tree
                            .files
                            .replace(f.clone(), Vec::new())
                            .unwrap_or_else(|| Vec::new());
                        m.files_by_id.insert(src_id, v)
                    };
                }
                match rt::sim::mem_tree_write(&mut m.tree, to, &Vec::new()) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
            } else {
                let target: Str = m.tree.links.get_cloned(&f).unwrap_or_default();
                match rt::sim::mem_tree_symlink(&mut m.tree, to, &target) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
            }
            m.ino.insert(t, src_id);
            Ok(Ok(()))
        } {
            Ok(v) => v,
            Err(e) => Err(e),
        };
    })(&mut *fs.lock());
    rt::test::memfs_held::<()>(got)
}

// std/test/memfs.blood
pub(crate) fn memfs_locked_list(
    fs: &std::sync::Arc<rt::sync::Mutex<MemFsBox>>,
    dir: &str,
) -> Result<Vec<DirEntry>, IoError> {
    let mut got: Result<Vec<DirEntry>, IoError> = Err(rt::test::memfs_unlocked());
    (|m: &mut MemFsBox| -> () {
        got = match 'try_1: {
            Ok(Ok(match rt::sim::mem_tree_list(&m.tree, dir) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            }))
        } {
            Ok(v) => v,
            Err(e) => Err(e),
        };
    })(&mut *fs.lock());
    rt::test::memfs_held::<Vec<DirEntry>>(got)
}

// std/test/memfs.blood
/// `Fs.lock` over `fs`: keeps one advisory lock per open descriptor, as `flock` does. A shared
/// ask is granted beside other shared holders, an exclusive ask needs the inode to itself, and
/// `Unlock` frees this descriptor's ask. A conflicting ask is `EAGAIN` (`IoKind.WouldBlock`) naming
/// the file: the in-memory tree cannot wait behind the lock it is holding, so it never blocks.
pub(crate) fn memfs_locked_lock(
    fs: &std::sync::Arc<rt::sync::Mutex<MemFsBox>>,
    fd: i32,
    how: FlockMode,
) -> Result<(), IoError> {
    let mut got: Result<(), IoError> = Err(rt::test::memfs_unlocked());
    (|m: &mut MemFsBox| -> () {
        got = match 'try_1: {
            match rt::test::memfs_lock(m, fd, how) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            Ok(Ok(()))
        } {
            Ok(v) => v,
            Err(e) => Err(e),
        };
    })(&mut *fs.lock());
    rt::test::memfs_held::<()>(got)
}

// std/test/memfs.blood
pub(crate) fn memfs_locked_make_dir_all(
    fs: &std::sync::Arc<rt::sync::Mutex<MemFsBox>>,
    path: &str,
) -> Result<(), IoError> {
    let mut got: Result<(), IoError> = Err(rt::test::memfs_unlocked());
    (|m: &mut MemFsBox| -> () {
        got = match 'try_1: {
            Ok(Ok(
                match rt::sim::mem_tree_make_dir_all(&mut m.tree, path) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                },
            ))
        } {
            Ok(v) => v,
            Err(e) => Err(e),
        };
    })(&mut *fs.lock());
    rt::test::memfs_held::<()>(got)
}

// std/test/memfs.blood
pub(crate) fn memfs_locked_mmap_bytes(
    fs: &std::sync::Arc<rt::sync::Mutex<MemFsBox>>,
    path: &str,
) -> Result<Vec<u8>, IoError> {
    let mut got: Result<Vec<u8>, IoError> = Err(rt::test::memfs_unlocked());
    (|m: &mut MemFsBox| -> () {
        got = match 'try_1: {
            let resolved: Str = match rt::sim::mem_tree_resolve(&m.tree, path) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            let st: Stat = match rt::sim::mem_tree_stat(&m.tree, &resolved) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            if !matches!(st.kind, FileKind::File) {
                break 'try_1 Err(rt::sys::io(
                    if matches!(st.kind, FileKind::Dir) {
                        IoKind::IsDir
                    } else {
                        IoKind::Invalid
                    },
                    path,
                ));
            }
            let mut buf: Bytes = Bytes::new();
            match rt::test::memfs_box_read_into(m, &resolved, &mut buf) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            Ok(Ok(buf))
        } {
            Ok(v) => v,
            Err(e) => Err(e),
        };
    })(&mut *fs.lock());
    rt::test::memfs_held::<Vec<u8>>(got)
}

// std/test/memfs.blood
/// Snapshot of the open descriptor `fd`'s full bytes for `MemFs.mmap_ro_fd` /
/// `MemFs.mmap_shm_ro_fd`: pinned to the descriptor's inode (so it outlives rename/unlink),
/// rejecting directories and non-readable descriptors like the host mapping calls.
pub(crate) fn memfs_locked_mmap_fd_bytes(
    fs: &std::sync::Arc<rt::sync::Mutex<MemFsBox>>,
    fd: i32,
) -> Result<Vec<u8>, IoError> {
    let mut got: Result<Vec<u8>, IoError> = Err(rt::test::memfs_unlocked());
    (|m: &mut MemFsBox| -> () {
        got = match 'try_1: {
            let d: SimFd = match rt::test::memfs_fd(m, fd) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            if d.dir {
                break 'try_1 Err(rt::sys::io(IoKind::Invalid, &d.path));
            }
            let mut buf: Bytes = Bytes::new();
            let _ = match rt::test::memfs_fd_read_into(m, &d, 0, rt::sys::MAX_FILE_LEN, &mut buf) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            Ok(Ok(buf))
        } {
            Ok(v) => v,
            Err(e) => Err(e),
        };
    })(&mut *fs.lock());
    rt::test::memfs_held::<Vec<u8>>(got)
}

// std/test/memfs.blood
pub(crate) fn memfs_locked_open(
    fs: &std::sync::Arc<rt::sync::Mutex<MemFsBox>>,
    path: &str,
    how: OpenHow,
) -> Result<i32, IoError> {
    let mut got: Result<i32, IoError> = Err(rt::test::memfs_unlocked());
    (|m: &mut MemFsBox| -> () {
        got = match 'try_1: {
            Ok(Ok(match rt::test::memfs_open_fd(m, path, how) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            }))
        } {
            Ok(v) => v,
            Err(e) => Err(e),
        };
    })(&mut *fs.lock());
    rt::test::memfs_held::<i32>(got)
}

// std/test/memfs.blood
/// Each `MemFs` layer op runs its `std.sim.mem_tree_*` / `memfs_box_*` helpers under `fs`'s lock. The closure hands its answer
/// out through `got` (a result struct holding text cannot leave
/// a closure whose argument holds text); `got` starts as `memfs_unlocked()`, which a closure
/// that ran always replaces.
pub(crate) fn memfs_locked_read(
    fs: &std::sync::Arc<rt::sync::Mutex<MemFsBox>>,
    path: &str,
) -> Result<Vec<u8>, IoError> {
    let mut buf: Bytes = Bytes::new();
    rt::test::memfs_locked_read_into(fs, path, &mut buf)?;
    Ok(buf)
}

// std/test/memfs.blood
pub(crate) fn memfs_locked_read_at(
    fs: &std::sync::Arc<rt::sync::Mutex<MemFsBox>>,
    fd: i32,
    at: u64,
    len: u64,
    into: &mut Bytes,
) -> Result<u64, IoError> {
    let mut got: Result<u64, IoError> = Err(rt::test::memfs_unlocked());
    (|m: &mut MemFsBox| -> () {
        got = match 'try_1: {
            Ok(Ok(
                match rt::test::memfs_fd_read_into(
                    m,
                    &(match rt::test::memfs_fd(m, fd) {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    }),
                    at,
                    len,
                    into,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                },
            ))
        } {
            Ok(v) => v,
            Err(e) => Err(e),
        };
    })(&mut *fs.lock());
    rt::test::memfs_held::<u64>(got)
}

// std/test/memfs.blood
pub(crate) fn memfs_locked_read_into(
    fs: &std::sync::Arc<rt::sync::Mutex<MemFsBox>>,
    path: &str,
    into: &mut Bytes,
) -> Result<(), IoError> {
    let mut got: Result<(), IoError> = Err(rt::test::memfs_unlocked());
    (|m: &mut MemFsBox| -> () {
        got = match 'try_1: {
            match rt::test::memfs_box_read_into(m, path, into) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            Ok(Ok(()))
        } {
            Ok(v) => v,
            Err(e) => Err(e),
        };
    })(&mut *fs.lock());
    rt::test::memfs_held::<()>(got)
}

// std/test/memfs.blood
pub(crate) fn memfs_locked_read_link(
    fs: &std::sync::Arc<rt::sync::Mutex<MemFsBox>>,
    path: &str,
) -> Result<Str, IoError> {
    let mut got: Result<Str, IoError> = Err(rt::test::memfs_unlocked());
    (|m: &mut MemFsBox| -> () {
        got = match 'try_1: {
            Ok(Ok(match rt::sim::mem_tree_read_link(&m.tree, path) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            }))
        } {
            Ok(v) => v,
            Err(e) => Err(e),
        };
    })(&mut *fs.lock());
    rt::test::memfs_held::<Str>(got)
}

// std/test/memfs.blood
pub(crate) fn memfs_locked_read_some(
    fs: &std::sync::Arc<rt::sync::Mutex<MemFsBox>>,
    fd: i32,
    into: &mut Bytes,
) -> Result<u64, IoError> {
    rt::test::memfs_locked_read_some_max(fs, fd, rt::sys::READ_SPARE, into)
}

// std/test/memfs.blood
pub(crate) fn memfs_locked_read_some_max(
    fs: &std::sync::Arc<rt::sync::Mutex<MemFsBox>>,
    fd: i32,
    max_bytes: u64,
    into: &mut Bytes,
) -> Result<u64, IoError> {
    let mut got: Result<u64, IoError> = Err(rt::test::memfs_unlocked());
    (|m: &mut MemFsBox| -> () {
        got = match 'try_1: {
            let mut d: SimFd = match rt::test::memfs_fd(m, fd) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            let path: Str = d.path.clone();
            let n: u64 = match rt::test::memfs_fd_read_into(m, &d, d.pos, max_bytes, into) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            d.pos = d.pos + n;
            match set_at(&mut m.fds, rt::test::memfs_slot(fd), Some(d)) {
                Ok(()) => {}
                Err(NotFound {}) => break 'try_1 Err(rt::sys::io(IoKind::Invalid, &path)),
            };
            Ok(Ok(n))
        } {
            Ok(v) => v,
            Err(e) => Err(e),
        };
    })(&mut *fs.lock());
    rt::test::memfs_held::<u64>(got)
}

// std/test/memfs.blood
pub(crate) fn memfs_locked_remove(
    fs: &std::sync::Arc<rt::sync::Mutex<MemFsBox>>,
    path: &str,
) -> Result<(), IoError> {
    let mut got: Result<(), IoError> = Err(rt::test::memfs_unlocked());
    (|m: &mut MemFsBox| -> () {
        got = match 'try_1: {
            match rt::sim::mem_tree_remove(&mut m.tree, path) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            rt::test::memfs_box_prune(m);
            Ok(Ok(()))
        } {
            Ok(v) => v,
            Err(e) => Err(e),
        };
    })(&mut *fs.lock());
    rt::test::memfs_held::<()>(got)
}

// std/test/memfs.blood
pub(crate) fn memfs_locked_remove_tree(
    fs: &std::sync::Arc<rt::sync::Mutex<MemFsBox>>,
    path: &str,
) -> Result<(), IoError> {
    let mut got: Result<(), IoError> = Err(rt::test::memfs_unlocked());
    (|m: &mut MemFsBox| -> () {
        got = match 'try_1: {
            match rt::sim::mem_tree_remove_tree(&mut m.tree, path) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            rt::test::memfs_box_prune(m);
            Ok(Ok(()))
        } {
            Ok(v) => v,
            Err(e) => Err(e),
        };
    })(&mut *fs.lock());
    rt::test::memfs_held::<()>(got)
}

// std/test/memfs.blood
pub(crate) fn memfs_locked_rename(
    fs: &std::sync::Arc<rt::sync::Mutex<MemFsBox>>,
    from: &str,
    to: &str,
) -> Result<(), IoError> {
    let mut got: Result<(), IoError> = Err(rt::test::memfs_unlocked());
    (|m: &mut MemFsBox| -> () {
        got = match 'try_1: {
            if from.is_empty() {
                break 'try_1 Err(rt::sys::io(IoKind::NotFound, from));
            }
            if rt::sim::mem_tree_has_nul(from) || rt::sim::mem_tree_has_dot_leaf(from) {
                break 'try_1 Err(rt::sys::io(IoKind::Invalid, from));
            }
            if to.is_empty() {
                break 'try_1 Err(rt::sys::io(IoKind::NotFound, to));
            }
            if rt::sim::mem_tree_has_nul(to) || rt::sim::mem_tree_has_dot_leaf(to) {
                break 'try_1 Err(rt::sys::io(IoKind::Invalid, to));
            }
            let f: Str = match rt::sim::mem_tree_walk(&m.tree, from, true) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            let t: Str = match rt::sim::mem_tree_walk(&m.tree, to, true) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            let was_dir: bool = m.tree.dirs.contains(&f);
            // POSIX rename(2) is a no-op when distinct paths name the same hard-linked inode.
            // POSIX rename(2) is a no-op when distinct paths name the same hard-linked inode.
            if was_dir || f == t || !rt::test::memfs_same_inode(m, &f, &t) {
                match rt::sim::mem_tree_rename(&mut m.tree, from, to) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                if f != t {
                    if was_dir {
                        let _ = m.ino.shift_remove(&t);
                        let moved: Vec<Str> = m
                            .ino
                            .keys_view()
                            .iter()
                            .filter(|&k| *k == f || rt::sim::mem_tree_under(k, &f))
                            .map(|k| rt::owned(&k))
                            .collect::<Vec<_>>();
                        for k in moved.iter() {
                            if let Some(id) = m.ino.shift_remove(k) {
                                let _ = m.ino.insert(rt::sim::mem_tree_moved(k, &f, &t), id);
                            }
                        }
                    } else if let Some(id) = m.ino.shift_remove(&f) {
                        let _ = m.ino.insert(t.clone(), id);
                    } else {
                        let _ = m.ino.shift_remove(&t);
                    }
                    rt::test::memfs_box_prune(m);
                }
            }
            Ok(Ok(()))
        } {
            Ok(v) => v,
            Err(e) => Err(e),
        };
    })(&mut *fs.lock());
    rt::test::memfs_held::<()>(got)
}

// std/test/memfs.blood
pub(crate) fn memfs_locked_resolve(
    fs: &std::sync::Arc<rt::sync::Mutex<MemFsBox>>,
    path: &str,
) -> Result<Str, IoError> {
    let mut got: Result<Str, IoError> = Err(rt::test::memfs_unlocked());
    (|m: &mut MemFsBox| -> () {
        got = match 'try_1: {
            Ok(Ok(match rt::sim::mem_tree_resolve(&m.tree, path) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            }))
        } {
            Ok(v) => v,
            Err(e) => Err(e),
        };
    })(&mut *fs.lock());
    rt::test::memfs_held::<Str>(got)
}

// std/test/memfs.blood
pub(crate) fn memfs_locked_set_times(
    fs: &std::sync::Arc<rt::sync::Mutex<MemFsBox>>,
    path: &str,
    _atime: FileTime,
    mtime: FileTime,
    follow: bool,
) -> Result<(), IoError> {
    let mut got: Result<(), IoError> = Err(rt::test::memfs_unlocked());
    (|m: &mut MemFsBox| -> () {
        got = match 'try_1: {
            let key: Str = match rt::sim::mem_tree_set_times_key(&m.tree, path, follow) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            if let Some(ns) = rt::sim::mem_tree_resolve_mtime(&mut m.clock_ns, mtime) {
                let id: u64 = rt::test::memfs_box_bind(m, &key);
                rt::sim::mem_tree_store_mtime(&mut m.mtime_by_id, id, ns);
            }
            Ok(Ok(()))
        } {
            Ok(v) => v,
            Err(e) => Err(e),
        };
    })(&mut *fs.lock());
    rt::test::memfs_held::<()>(got)
}

// std/test/memfs.blood
pub(crate) fn memfs_locked_set_times_fd(
    fs: &std::sync::Arc<rt::sync::Mutex<MemFsBox>>,
    fd: i32,
    _atime: FileTime,
    mtime: FileTime,
) -> Result<(), IoError> {
    let mut got: Result<(), IoError> = Err(rt::test::memfs_unlocked());
    (|m: &mut MemFsBox| -> () {
        got = match 'try_1: {
            let d: SimFd = match rt::test::memfs_fd(m, fd) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            if let Some(ns) = rt::sim::mem_tree_resolve_mtime(&mut m.clock_ns, mtime) {
                rt::sim::mem_tree_store_mtime(&mut m.mtime_by_id, d.id, ns);
            }
            Ok(Ok(()))
        } {
            Ok(v) => v,
            Err(e) => Err(e),
        };
    })(&mut *fs.lock());
    rt::test::memfs_held::<()>(got)
}

// std/test/memfs.blood
pub(crate) fn memfs_locked_stat(
    fs: &std::sync::Arc<rt::sync::Mutex<MemFsBox>>,
    path: &str,
) -> Result<Stat, IoError> {
    let mut got: Result<Stat, IoError> = Err(rt::test::memfs_unlocked());
    (|m: &mut MemFsBox| -> () {
        got = match 'try_1: {
            let (st, key) = match rt::sim::mem_tree_stat_key(&m.tree, path) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            let id: u64 = rt::test::memfs_box_bind(m, &key);
            let len: u64 = rt::test::memfs_box_stat_len(m, st, id);
            Ok(Ok(Stat {
                kind: st.kind,
                len,
                modified: rt::sim::mem_tree_get_mtime(&m.mtime_by_id, id),
                inode: id,
                nlink: rt::sim::mem_tree_nlink(&m.ino, id),
                inode_hi: 0,
                mode: 0,
                dev: 0,
                changed: Timestamp { ns: 0 },
            }))
        } {
            Ok(v) => v,
            Err(e) => Err(e),
        };
    })(&mut *fs.lock());
    rt::test::memfs_held::<Stat>(got)
}

// std/test/memfs.blood
pub(crate) fn memfs_locked_stat_fd(
    fs: &std::sync::Arc<rt::sync::Mutex<MemFsBox>>,
    fd: i32,
) -> Result<Stat, IoError> {
    let mut got: Result<Stat, IoError> = Err(rt::test::memfs_unlocked());
    (|m: &mut MemFsBox| -> () {
        got = match 'try_1: {
            let d: SimFd = match rt::test::memfs_fd(m, fd) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            let modified: Timestamp = rt::sim::mem_tree_get_mtime(&m.mtime_by_id, d.id);
            let nlink: u64 = rt::sim::mem_tree_nlink(&m.ino, d.id);
            let st: Stat = if d.dir {
                Stat {
                    kind: FileKind::Dir,
                    len: 0,
                    modified,
                    inode: d.id,
                    nlink,
                    inode_hi: 0,
                    mode: 0,
                    dev: 0,
                    changed: Timestamp { ns: 0 },
                }
            } else {
                match m.files_by_id.get_view(&d.id) {
                    Some(value) => Stat {
                        kind: FileKind::File,
                        len: value.len() as u64,
                        modified,
                        inode: d.id,
                        nlink,
                        inode_hi: 0,
                        mode: 0,
                        dev: 0,
                        changed: Timestamp { ns: 0 },
                    },
                    None => break 'try_1 Err(rt::sys::io(IoKind::Invalid, &d.path)),
                }
            };
            Ok(Ok(st))
        } {
            Ok(v) => v,
            Err(e) => Err(e),
        };
    })(&mut *fs.lock());
    rt::test::memfs_held::<Stat>(got)
}

// std/test/memfs.blood
pub(crate) fn memfs_locked_stat_follow(
    fs: &std::sync::Arc<rt::sync::Mutex<MemFsBox>>,
    path: &str,
) -> Result<Stat, IoError> {
    let mut got: Result<Stat, IoError> = Err(rt::test::memfs_unlocked());
    (|m: &mut MemFsBox| -> () {
        got = match 'try_1: {
            let resolved: Str = match rt::sim::mem_tree_walk_follow(&m.tree, path) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            let (st, key) = match rt::sim::mem_tree_stat_key(&m.tree, &resolved) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            let id: u64 = rt::test::memfs_box_bind(m, &key);
            let len: u64 = rt::test::memfs_box_stat_len(m, st, id);
            Ok(Ok(Stat {
                kind: st.kind,
                len,
                modified: rt::sim::mem_tree_get_mtime(&m.mtime_by_id, id),
                inode: id,
                nlink: rt::sim::mem_tree_nlink(&m.ino, id),
                inode_hi: 0,
                mode: 0,
                dev: 0,
                changed: Timestamp { ns: 0 },
            }))
        } {
            Ok(v) => v,
            Err(e) => Err(e),
        };
    })(&mut *fs.lock());
    rt::test::memfs_held::<Stat>(got)
}

// std/test/memfs.blood
pub(crate) fn memfs_locked_symlink(
    fs: &std::sync::Arc<rt::sync::Mutex<MemFsBox>>,
    target: &str,
    link: &str,
) -> Result<(), IoError> {
    let mut got: Result<(), IoError> = Err(rt::test::memfs_unlocked());
    (|m: &mut MemFsBox| -> () {
        got = match 'try_1: {
            match rt::sim::mem_tree_symlink(&mut m.tree, link, target) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            Ok(Ok(()))
        } {
            Ok(v) => v,
            Err(e) => Err(e),
        };
    })(&mut *fs.lock());
    rt::test::memfs_held::<()>(got)
}

// std/test/memfs.blood
/// `Fs.sync` over `fs`: an in-memory file has no device cache to push, so a valid open
/// descriptor is already durable and the call is a no-op. A closed descriptor is `Invalid` at
/// its path, as `EBADF` is on `SystemFs`.
pub(crate) fn memfs_locked_sync(
    fs: &std::sync::Arc<rt::sync::Mutex<MemFsBox>>,
    fd: i32,
) -> Result<(), IoError> {
    let mut got: Result<(), IoError> = Err(rt::test::memfs_unlocked());
    (|m: &mut MemFsBox| -> () {
        got = match 'try_1: {
            let _ = match rt::test::memfs_fd(m, fd) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            Ok(Ok(()))
        } {
            Ok(v) => v,
            Err(e) => Err(e),
        };
    })(&mut *fs.lock());
    rt::test::memfs_held::<()>(got)
}

// std/test/memfs.blood
pub(crate) fn memfs_locked_sync_dir(
    fs: &std::sync::Arc<rt::sync::Mutex<MemFsBox>>,
    dir: &str,
) -> Result<(), IoError> {
    let st: Stat = rt::test::memfs_locked_stat_follow(fs, dir)?;
    if !matches!(st.kind, FileKind::Dir) {
        return Err(rt::sys::io(IoKind::NotDir, dir));
    };
    Ok(())
}

// std/test/memfs.blood
/// `Fs.truncate` over `fs`: resizes the in-memory bytes to exactly `len` in place, cutting a
/// shorter request and zero-filling an extension; a shrink to under a quarter of a capacity over
/// 64 KiB reallocates so a large file cut short does not keep its peak. A read-only or closed
/// descriptor is `Invalid` at its path.
pub(crate) fn memfs_locked_truncate(
    fs: &std::sync::Arc<rt::sync::Mutex<MemFsBox>>,
    fd: i32,
    len: u64,
) -> Result<(), IoError> {
    let mut got: Result<(), IoError> = Err(rt::test::memfs_unlocked());
    (|m: &mut MemFsBox| -> () {
        got = match 'try_1: {
            let d: SimFd = match rt::test::memfs_writer(m, fd) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            if len > rt::sys::MAX_FILE_LEN {
                break 'try_1 Err(rt::sys::io(IoKind::Invalid, &d.path));
            }
            let Some(idx) = m.files_by_id.index_of_opt(&d.id) else {
                break 'try_1 Err(rt::sys::io(IoKind::Invalid, &d.path));
            };
            if len != m.files_by_id.values_view()[idx as usize].len() as u64 {
                m.files_by_id.with_value_mut(idx, |cur: &mut Bytes| {
                    if len < cur.len() as u64
                        && cur.capacity() > 65536
                        && cur.capacity() as u64 / 4 > len
                    {
                        *cur = cur[..len as usize].to_vec();
                    } else {
                        cur.resize(len as usize, 0);
                    }
                });
            }
            Ok(Ok(()))
        } {
            Ok(v) => v,
            Err(e) => Err(e),
        };
    })(&mut *fs.lock());
    rt::test::memfs_held::<()>(got)
}

// std/test/memfs.blood
pub(crate) fn memfs_locked_write(
    fs: &std::sync::Arc<rt::sync::Mutex<MemFsBox>>,
    path: &str,
    bytes: &Vec<u8>,
) -> Result<(), IoError> {
    let mut got: Result<(), IoError> = Err(rt::test::memfs_unlocked());
    (|m: &mut MemFsBox| -> () {
        got = match 'try_1: {
            let p: Str = match rt::sim::mem_tree_walk(&m.tree, path, true) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            match rt::sim::mem_tree_write(&mut m.tree, path, bytes) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            // Whole-file atomic replace unbinds the path so open FDs keep reading the old inode.
            // Whole-file atomic replace unbinds the path so open FDs keep reading the old inode.
            let _ = m.ino.shift_remove(&p);
            rt::test::memfs_box_prune(m);
            Ok(Ok(()))
        } {
            Ok(v) => v,
            Err(e) => Err(e),
        };
    })(&mut *fs.lock());
    rt::test::memfs_held::<()>(got)
}

// std/test/memfs.blood
/// Writes `bytes` at the descriptor's position (its end for `Append`), growing the file in place.
pub(crate) fn memfs_locked_write_all(
    fs: &std::sync::Arc<rt::sync::Mutex<MemFsBox>>,
    fd: i32,
    bytes: &[u8],
) -> Result<(), IoError> {
    let mut got: Result<(), IoError> = Err(rt::test::memfs_unlocked());
    (|m: &mut MemFsBox| -> () {
        got = match 'try_1: {
            let d: SimFd = match rt::test::memfs_writer(m, fd) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            let path: Str = d.path.clone();
            let Some(idx) = m.files_by_id.index_of_opt(&d.id) else {
                break 'try_1 Err(rt::sys::io(IoKind::Invalid, &d.path));
            };
            let cur_len: u64 = m.files_by_id.values_view()[idx as usize].len() as u64;
            let at: u64 = if d.how == OpenHow::Append {
                cur_len
            } else {
                d.pos
            };
            if at > rt::sys::MAX_FILE_LEN || bytes.len() as u64 > rt::sys::MAX_FILE_LEN - at {
                break 'try_1 Err(rt::sys::io(IoKind::Invalid, &d.path));
            }
            if !bytes.is_empty() {
                let end: u64 = at + bytes.len() as u64;
                m.files_by_id.with_value_mut(idx, |cur: &mut Bytes| {
                    rt::test::memfs_patch_bytes(cur, at, bytes)
                });
                if end != d.pos {
                    match set_at(
                        &mut m.fds,
                        rt::test::memfs_slot(fd),
                        Some(SimFd {
                            path: d.path,
                            id: d.id,
                            dir: d.dir,
                            pos: end,
                            how: d.how,
                            lock: d.lock,
                        }),
                    ) {
                        Ok(()) => {}
                        Err(NotFound {}) => break 'try_1 Err(rt::sys::io(IoKind::Invalid, &path)),
                    };
                }
            }
            Ok(Ok(()))
        } {
            Ok(v) => v,
            Err(e) => Err(e),
        };
    })(&mut *fs.lock());
    rt::test::memfs_held::<()>(got)
}

// std/test/memfs.blood
/// Writes `bytes` at explicit offset `at` without reading or moving the descriptor's cursor.
/// Rejects directories (`IsDir`), read-only descriptors (`io_of(EBADF)`), `OpenHow.Append`
/// (`Invalid`), and offsets/ranges past `MAX_FILE_LEN` (`Invalid`).
pub(crate) fn memfs_locked_write_at(
    fs: &std::sync::Arc<rt::sync::Mutex<MemFsBox>>,
    fd: i32,
    at: u64,
    bytes: &[u8],
) -> Result<u64, IoError> {
    let mut got: Result<u64, IoError> = Err(rt::test::memfs_unlocked());
    (|m: &mut MemFsBox| -> () {
        got = match 'try_1: {
            let d: SimFd = match rt::test::memfs_fd(m, fd) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            if d.dir {
                break 'try_1 Err(rt::sys::io(IoKind::IsDir, &d.path));
            }
            if matches!(
                d.how,
                OpenHow::Read
                    | OpenHow::ReadNonBlock
                    | OpenHow::ReadNonBlockNoFollow
                    | OpenHow::ReadCreate
            ) {
                break 'try_1 Err(rt::sys::io_of(libc::EBADF, &d.path));
            }
            if d.how == OpenHow::Append {
                break 'try_1 Err(rt::sys::io(IoKind::Invalid, &d.path));
            }
            if at > rt::sys::MAX_FILE_LEN || bytes.len() as u64 > rt::sys::MAX_FILE_LEN - at {
                break 'try_1 Err(rt::sys::io(IoKind::Invalid, &d.path));
            }
            let Some(idx) = m.files_by_id.index_of_opt(&d.id) else {
                break 'try_1 Err(rt::sys::io(IoKind::Invalid, &d.path));
            };
            if !bytes.is_empty() {
                m.files_by_id.with_value_mut(idx, |cur: &mut Bytes| {
                    rt::test::memfs_patch_bytes(cur, at, bytes)
                });
            }
            Ok(Ok(bytes.len() as u64))
        } {
            Ok(v) => v,
            Err(e) => Err(e),
        };
    })(&mut *fs.lock());
    rt::test::memfs_held::<u64>(got)
}

// std/test/layers.blood
/// `bytes` as owned UTF-8 text, failing `Malformed` at the first invalid byte.
pub(crate) fn mem_bytes_text(bytes: &Vec<u8>) -> Result<Str, Malformed> {
    let n: u64 = bytes.len() as u64;
    bytes_to_str(&bytes[..n as usize])
}

// std/test/layers.blood
#[inline]
pub(crate) fn stdio_capture_clear_stderr(
    state: &std::sync::Arc<rt::sync::Mutex<StdioCaptureState>>,
) {
    (|st: &mut StdioCaptureState| st.stderr.truncate(0))(&mut *state.lock());
}

// std/test/layers.blood
#[inline]
pub(crate) fn stdio_capture_clear_stdout(
    state: &std::sync::Arc<rt::sync::Mutex<StdioCaptureState>>,
) {
    (|st: &mut StdioCaptureState| st.stdout.truncate(0))(&mut *state.lock());
}

// std/test/layers.blood
#[inline]
pub(crate) fn stdio_capture_empty() -> StdioCaptureState {
    StdioCaptureState {
        stdin: Vec::new(),
        pos: 0,
        stdout: Vec::new(),
        stderr: Vec::new(),
        tty: false,
    }
}

// std/test/layers.blood
#[inline]
pub(crate) fn stdio_capture_eprintln(
    state: &std::sync::Arc<rt::sync::Mutex<StdioCaptureState>>,
    s: &str,
) {
    (|st: &mut StdioCaptureState| -> () {
        let line: Vec<u8> = s.as_bytes().to_vec();
        st.stderr.extend_from_slice(&line);
        st.stderr.push(10);
    })(&mut *state.lock());
}

// std/test/layers.blood
#[inline]
pub(crate) fn stdio_capture_feed(
    state: &std::sync::Arc<rt::sync::Mutex<StdioCaptureState>>,
    bytes: &[u8],
) {
    (|st: &mut StdioCaptureState| st.stdin.extend_from_slice(bytes))(&mut *state.lock());
}

// std/test/layers.blood
#[inline]
pub(crate) fn stdio_capture_feed_text(
    state: &std::sync::Arc<rt::sync::Mutex<StdioCaptureState>>,
    s: &str,
) {
    (|st: &mut StdioCaptureState| -> () {
        let bytes: Vec<u8> = s.as_bytes().to_vec();
        st.stdin.extend_from_slice(&bytes);
    })(&mut *state.lock());
}

// std/test/layers.blood
#[inline]
pub(crate) fn stdio_capture_is_tty(
    state: &std::sync::Arc<rt::sync::Mutex<StdioCaptureState>>,
    fd: i32,
) -> bool {
    if fd < 0 {
        false
    } else {
        (|st: &mut StdioCaptureState| st.tty)(&mut *state.lock())
    }
}

// std/test/layers.blood
#[inline]
pub(crate) fn stdio_capture_read_in(
    state: &std::sync::Arc<rt::sync::Mutex<StdioCaptureState>>,
    into: &mut Bytes,
) -> u64 {
    rt::test::stdio_capture_read_in_max(state, into, rt::sys::READ_SPARE)
}

// std/test/layers.blood
#[inline]
pub(crate) fn stdio_capture_read_in_max(
    state: &std::sync::Arc<rt::sync::Mutex<StdioCaptureState>>,
    into: &mut Bytes,
    max_bytes: u64,
) -> u64 {
    let mut got: Vec<u8> = Vec::new();
    (|st: &mut StdioCaptureState| -> () {
        let left: u64 = st.stdin.len() as u64 - st.pos;
        let want: u64 = if left > max_bytes { max_bytes } else { left };
        let end: u64 = st.pos + want;
        got = st.stdin[st.pos as usize..end as usize].to_vec();
        st.pos = end;
    })(&mut *state.lock());
    let n: u64 = got.len() as u64;
    rt::push_bytes(into, &got);
    n
}

// std/test/layers.blood
#[inline]
pub(crate) fn stdio_capture_set_tty(
    state: &std::sync::Arc<rt::sync::Mutex<StdioCaptureState>>,
    on: bool,
) {
    (|st: &mut StdioCaptureState| -> () {
        st.tty = on;
    })(&mut *state.lock());
}

// std/test/layers.blood
#[inline]
pub(crate) fn stdio_capture_stderr_bytes(
    state: &std::sync::Arc<rt::sync::Mutex<StdioCaptureState>>,
) -> Vec<u8> {
    let mut got: Vec<u8> = Vec::new();
    (|st: &mut StdioCaptureState| -> () {
        got = st.stderr[..st.stderr.len()].to_vec();
    })(&mut *state.lock());
    got
}

// std/test/layers.blood
#[inline]
pub(crate) fn stdio_capture_stdin_left(
    state: &std::sync::Arc<rt::sync::Mutex<StdioCaptureState>>,
) -> u64 {
    (|st: &mut StdioCaptureState| st.stdin.len() as u64 - st.pos)(&mut *state.lock())
}

// std/test/layers.blood
#[inline]
pub(crate) fn stdio_capture_stdout_bytes(
    state: &std::sync::Arc<rt::sync::Mutex<StdioCaptureState>>,
) -> Vec<u8> {
    let mut got: Vec<u8> = Vec::new();
    (|st: &mut StdioCaptureState| -> () {
        got = st.stdout[..st.stdout.len()].to_vec();
    })(&mut *state.lock());
    got
}

// std/test/layers.blood
#[inline]
pub(crate) fn stdio_capture_write_err_bytes(
    state: &std::sync::Arc<rt::sync::Mutex<StdioCaptureState>>,
    bytes: &[u8],
) {
    (|st: &mut StdioCaptureState| st.stderr.extend_from_slice(bytes))(&mut *state.lock());
}

// std/test/layers.blood
#[inline]
pub(crate) fn stdio_capture_write_out(
    state: &std::sync::Arc<rt::sync::Mutex<StdioCaptureState>>,
    bytes: &[u8],
) {
    (|st: &mut StdioCaptureState| st.stdout.extend_from_slice(bytes))(&mut *state.lock());
}

// std/test/temp_dir.blood
/// Whether `s` holds an embedded NUL byte, the one byte a path may never carry.
pub(crate) fn tempdir_has_nul(s: &str) -> bool {
    rt::text::find_byte_in(s, 0, s.len() as u64, 0) < s.len() as u64
}

// std/test/temp_dir.blood
/// Whether `p`'s final component is one this module created: a dot name holding `.heme-tmp-`,
/// the shape `tempdir_leaf` writes.
pub(crate) fn tempdir_own_leaf(p: &str) -> bool {
    match rt::path::file_name_view_in(rt::path::host_flavor(), p) {
        Some(leaf) => !leaf.is_empty() && leaf.as_bytes()[0] == 46 && leaf.contains(".heme-tmp-"),
        None => false,
    }
}

// std/test/temp_dir.blood
/// Whether directory `key` lies strictly inside directory `dir` at any depth using the host flavor.
pub(crate) fn tempdir_under(key: &str, dir: &str) -> bool {
    rt::path::is_under_in(rt::path::host_flavor(), key, dir)
}

// std/test/temp_dir.blood
/// Whether `rel` has a `..` component separated by either `'/'` or `'\\'`, the component that leaves
/// the directory it starts in. Checked across both separators on every platform.
pub(crate) fn tempdir_escapes(rel: &str) -> bool {
    let n: u64 = rel.len() as u64;
    let mut i: u64 = 0;
    while i < n {
        while i < n && (rel.as_bytes()[i as usize] == b'/' || rel.as_bytes()[i as usize] == b'\\') {
            i += 1;
        }
        if i >= n {
            return false;
        }
        let start: u64 = i;
        while i < n && rel.as_bytes()[i as usize] != b'/' && rel.as_bytes()[i as usize] != b'\\' {
            i += 1;
        }
        if i - start == 2
            && rel.as_bytes()[start as usize] == b'.'
            && rel.as_bytes()[(start + 1) as usize] == b'.'
        {
            return true;
        }
    }
    false
}

// std/test/temp_dir.blood
/// Wraps the directory `tempdir_make` just created under `root`, holding it to the invariants
/// `TempDir.close` relies on before any handle exists: `candidate` must be absolute, not a root,
/// inside `root`, free of NUL, named like a temporary directory (the leaf starts with `.` and
/// holds `.heme-tmp-`), still a directory under `stat` (`lstat`, so a link swapped in after
/// `mkdir` is a `Symlink`, never a `Dir`), and its own canonical path, so a name repointed at a
/// sibling or anything else fails `Denied` instead of handing back a directory this process did
/// not make.
///
/// A refused `candidate` is left exactly as it stands: this call removes nothing, the same
/// side-effect-free answer `TempDir.close` gives. It must, because `stat` follows an ancestor
/// link, so `sub_link/.tmp.heme-tmp-7-7` reads as a real directory and only the canonical check
/// refuses it; removing that name would `remove_tree` through `sub_link` and delete the
/// target's contents.
pub(crate) fn tempdir_adopt(candidate: &str, root: Str) -> Result<TempDir, IoError> {
    let flavor: PathFlavor = rt::path::host_flavor();
    if !rt::path::is_abs_in(flavor, candidate)
        || rt::path::is_root_in(flavor, candidate)
        || !rt::test::tempdir_under(candidate, &root)
        || rt::test::tempdir_has_nul(candidate)
        || !rt::test::tempdir_own_leaf(candidate)
    {
        return Err(rt::sys::io(IoKind::Denied, candidate));
    }
    let st: Stat = rt::sys::fs::stat(candidate)?;
    if !matches!(st.kind, FileKind::Dir) {
        return Err(rt::sys::io(IoKind::Denied, candidate));
    }
    let canon: Str = rt::sys::fs::resolve(candidate)?;
    if canon != *candidate || !rt::test::tempdir_under(&canon, &root) {
        return Err(rt::sys::io(IoKind::Denied, candidate));
    }
    Ok(TempDir { path: canon, root })
}

// std/test/temp_dir.blood
/// Creates the first free `.heme-tmp-` name for `prefix` under `root` and answers its path. A
/// taken name (including a dangling link, which `mkdir` counts as taken) steps to the next of 64
/// and then fails `Exists`.
pub(crate) fn tempdir_make(root: &str, prefix: &str) -> Result<Str, IoError> {
    let flavor: PathFlavor = rt::path::host_flavor();
    let (pid, seed): (i32, u64) = rt::sys::fs::temp_seed(prefix);
    Ok('find_1: {
        for attempt in 0u64..64 {
            let leaf = rt::test::tempdir_leaf(prefix, pid, seed.wrapping_add(attempt));
            let candidate: Str = rt::path::join_in(flavor, root, &leaf);
            let made: bool = match 'try_3: {
                match rt::sys::fs::create_dir_mode(&candidate, 448) {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                };
                Ok(true)
            } {
                Ok(v) => v,
                Err(IoError {
                    kind: IoKind::Exists,
                    ..
                }) => false,
                Err(e) => return Err(e),
            };
            if made {
                break 'find_1 candidate;
            }
        }
        return Err(rt::sys::io(IoKind::Exists, root));
    })
}

// std/test/temp_dir.blood
/// Whether `prefix` is a single leaf name a temporary directory may be named after: non-empty,
/// not `.` or `..`, and holding no `/`, `\` or NUL byte.
pub(crate) fn tempdir_prefix_ok(prefix: &str) -> bool {
    if prefix.is_empty() || prefix == "." || prefix == ".." || rt::test::tempdir_has_nul(prefix) {
        return false;
    }
    for i in 0..prefix.len() as u64 {
        let b: u8 = prefix.as_bytes()[i as usize];
        if b == b'/' || b == b'\\' {
            return false;
        }
    }
    true
}

// std/test/temp_dir.blood
/// The canonical directory a temporary directory is made in: `base` resolved through every link,
/// failing `NotFound` when empty, `Invalid` when it holds a NUL or resolves relative, and `NotDir`
/// when the canonical answer is not an existing directory.
pub(crate) fn tempdir_root_of(base: &str) -> Result<Str, IoError> {
    if base.is_empty() {
        return Err(rt::sys::io(IoKind::NotFound, base));
    }
    let flavor: PathFlavor = rt::path::host_flavor();
    if rt::test::tempdir_has_nul(base) || !rt::path::is_abs_in(flavor, base) {
        return Err(rt::sys::io(IoKind::Invalid, base));
    }
    let root: Str = rt::sys::fs::resolve(base)?;
    if !rt::path::is_abs_in(flavor, &root) {
        return Err(rt::sys::io(IoKind::Invalid, base));
    }
    let st: Stat = rt::sys::fs::stat(&root)?;
    if !matches!(st.kind, FileKind::Dir) {
        return Err(rt::sys::io(IoKind::NotDir, base));
    }
    Ok(root)
}

// std/test/trap.blood
/// Drains `read_fd` until EOF, closes it, and waits for `pid`. On a read failure, cleanups run
/// LIFO: `defer` closes `read_fd` first (so a child blocked writing stderr sees `EPIPE`), then
/// `errdefer` stops a positive `pid` with `SIGKILL` (so a child blocked elsewhere does not stall
/// until its five-second alarm) and reaps it before propagating the original `Errno`.
pub(crate) fn collect_child_report(read_fd: i32, pid: i32) -> Result<(i32, Str), Errno> {
    let mut err_buf: Bytes = Bytes::with_capacity(256);
    {
        let end_1__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_1: {
            rt::Flow::Value({
                let rd: Fd = rt::os::from_raw(read_fd);
                let _rd_guard = Scoped::new(rd, rt::os::close_quiet);
                loop {
                    let n: u64 = match rt::bytes::bytes_::read_from_fd(&mut err_buf, rd, 256) {
                        Ok(v) => v,
                        Err(e) => break 'defer_1 rt::Flow::Return(Err(e)),
                    };
                    if n == 0 {
                        break;
                    }
                }
            })
        };

        match end_1__ {
            rt::Flow::Value(()) => {}
            rt::Flow::Return(left_1__) => {
                if left_1__.is_err() {
                    if pid > 0 {
                        {
                            let _ = rt::raw::sys::proc_sys::kill(pid, rt::sys::SIGKILL);
                        }
                        let _ = rt::test::wait_status(pid);
                    }
                }
                return left_1__;
            }
        }
    }
    Ok((
        rt::test::wait_status(pid)?,
        rt::text::from_utf8_lossy(&err_buf),
    ))
}

// std/test/host_helpers.blood
/// Creates a directory link at `link_path` pointing to `target` using `flavor` (`ln -s` on POSIX,
/// unprivileged NTFS junction `cmd.exe /d /s /c mklink /J` on Windows).
pub fn make_dir_link_in(flavor: PathFlavor, link_path: &str, target: &str) -> Result<(), IoError> {
    let cmd: Command = rt::test::link_command_in(flavor, link_path, target, true)?;
    let out: Output = rt::sys::process::run_status(&cmd)?;
    if !matches!(out.status, Exit::Code(0)) {
        return Err(rt::sys::io(IoKind::Invalid, link_path));
    };
    Ok(())
}

// std/test/host_helpers.blood
/// Creates a file symlink at `link_path` pointing to `target` using `flavor`. Returns `true` when
/// created, `false` on Windows when `mklink` fails with `ERROR_PRIVILEGE_NOT_HELD`, and fails
/// `IoError` on any other error.
pub fn try_make_file_link_in(
    flavor: PathFlavor,
    link_path: &str,
    target: &str,
) -> Result<bool, IoError> {
    let cmd: Command = rt::test::link_command_in(flavor, link_path, target, false)?;
    let out: Output = rt::sys::process::run_status(&cmd)?;
    if matches!(out.status, Exit::Code(0)) {
        return Ok(true);
    }
    if matches!(flavor, PathFlavor::Windows) && rt::test::is_win_privilege_error(&out) {
        return Ok(false);
    }
    Err(rt::sys::io(IoKind::Invalid, link_path))
}

// std/test/layers.blood
#[inline]
pub(crate) fn env_test_apply(
    state: &std::sync::Arc<rt::sync::Mutex<EnvTestState>>,
    patch: &EnvPatch,
) {
    (|st: &mut EnvTestState| -> () {
        let mode: EnvCase = st.vars.case_mode();
        let cur: EnvMap = std::mem::replace(&mut st.vars, rt::EnvMap::empty_in(mode));
        st.vars = cur.apply(patch);
    })(&mut *state.lock());
}

// std/test/memfs.blood
pub(crate) fn memfs_box_prune(m: &mut MemFsBox) {
    for k in m.ino.keys().iter() {
        if !m.tree.files.contains(k) && !m.tree.dirs.contains(k) && !m.tree.links.contains(k) {
            let _ = m.ino.shift_remove(k);
        }
    }
    let mut held: Vec<u64> = m.ino.values();
    for i in 0..m.fds.len() as u64 {
        if let Some(d) = &m.fds[i as usize] {
            held.push(d.id);
        }
    }
    for &id in m.files_by_id.keys().iter() {
        if !rt::vec_::contains(&held, &id) {
            let _ = m.files_by_id.shift_remove(&id);
        }
    }
    if !m.mtime_by_id.is_empty() {
        rt::sure(
            m.mtime_by_id
                .retain(|&id, &_v| -> Result<_, std::convert::Infallible> {
                    Ok(rt::vec_::contains(&held, &id))
                }),
        );
    }
}

// std/test/memfs.blood
/// The open descriptor `fd` names, or `Invalid` (`EBADF`, matching `std.sim.SimFs`) at the
/// path it was opened at.
pub(crate) fn memfs_fd(m: &MemFsBox, fd: i32) -> Result<SimFd, IoError> {
    let i: u64 = rt::test::memfs_slot(fd);
    if i >= m.fds.len() as u64 {
        return Err(rt::test::memfs_fd_io(m, fd, IoKind::Invalid));
    }
    let Some(value) = &m.fds[i as usize] else {
        return Err(rt::test::memfs_fd_io(m, fd, IoKind::Invalid));
    };
    Ok(SimFd {
        path: value.path.clone(),
        id: value.id,
        dir: value.dir,
        pos: value.pos,
        how: value.how,
        lock: value.lock,
    })
}

// std/test/memfs.blood
/// A `MemFs` op's answer, taken under the lock, as the op's own failure.
pub(crate) fn memfs_held<R>(r: Result<R, IoError>) -> Result<R, IoError> {
    match r {
        Ok(value) => Ok(value),
        Err(error) => Err(error),
    }
}

// std/test/memfs.blood
pub(crate) fn memfs_slot(fd: i32) -> u64 {
    if fd < 3 {
        18446744073709551615
    } else {
        (fd - 3) as u64
    }
}

// std/test/memfs.blood
pub(crate) fn memfs_unlocked() -> IoError {
    rt::sys::io(IoKind::Invalid, "")
}

// std/test/memfs.blood
/// `Fs.copy_file_with` over `fs`: validates `from` and `to` through [[std.sim.MemTreeCopy]]
/// (matching `SimFs` on symlinks, dirs, trailing separators, `FailIfExists`, and hard-link /
/// resolved-path self-copy), then writes a fresh-inode copy so open FDs on old `to` keep their
/// previous bytes.
pub(crate) fn memfs_copy_in_box(
    m: &mut MemFsBox,
    from: &str,
    to: &str,
    opts: CopyOptions,
) -> Result<u64, IoError> {
    let (state, first) = rt::sim::mem_tree_copy_start(from, to, opts)?;
    let mut c: MemTreeCopy = state;
    let to_abs: Str = {
        let mut need: MemTreeCopyNeed = first;
        loop {
            match need {
                MemTreeCopyNeed::Stat {
                    is_to,
                    allow_missing,
                } => {
                    let got: Option<Stat> = if allow_missing {
                        match 'try_2: {
                            Ok(Some(if is_to {
                                match rt::test::memfs_copy_stat(m, to) {
                                    Ok(v) => v,
                                    Err(e) => break 'try_2 Err(e),
                                }
                            } else {
                                match rt::test::memfs_copy_stat(m, from) {
                                    Ok(v) => v,
                                    Err(e) => break 'try_2 Err(e),
                                }
                            }))
                        } {
                            Ok(v) => v,
                            Err(IoError {
                                kind: IoKind::NotFound,
                                ..
                            }) => None,
                            Err(e) => return Err(e),
                        }
                    } else {
                        Some(if is_to {
                            rt::test::memfs_copy_stat(m, to)?
                        } else {
                            rt::test::memfs_copy_stat(m, from)?
                        })
                    };
                    {
                        need = rt::sim::mem_tree_copy_stat(&mut c, from, to, got)?;
                        continue;
                    };
                }
                MemTreeCopyNeed::Resolve(is_to) => {
                    let resolved: Str = if is_to {
                        rt::sim::mem_tree_resolve(&m.tree, to)?
                    } else {
                        rt::sim::mem_tree_resolve(&m.tree, from)?
                    };
                    {
                        need = rt::sim::mem_tree_copy_resolved(&mut c, to, resolved)?;
                        continue;
                    };
                }
                MemTreeCopyNeed::Ready(to_abs) => break to_abs,
            }
        }
    };
    let mut bytes: Bytes = Bytes::new();
    rt::test::memfs_box_read_into(m, from, &mut bytes)?;
    let n: u64 = bytes.len() as u64;
    rt::sim::mem_tree_write(&mut m.tree, to, &bytes)?;
    let _ = m.ino.shift_remove(&to_abs);
    rt::test::memfs_box_prune(m);
    Ok(n)
}

// std/test/memfs.blood
pub(crate) fn memfs_box_bind(m: &mut MemFsBox, p: &str) -> u64 {
    rt::sim::mem_tree_bind(&mut m.ino, &mut m.next_id, p)
}

// std/test/memfs.blood
/// The advisory lock `how` asks on `fd` in `m`: delegates whole-file and byte-range locking to
/// [[std.sim.mem_tree_lock]], keeping one lock per open descriptor keyed by inode.
pub(crate) fn memfs_lock(m: &mut MemFsBox, fd: i32, how: FlockMode) -> Result<(), IoError> {
    let d: SimFd = rt::test::memfs_fd(m, fd)?;
    rt::sim::mem_tree_lock(&mut m.fds, &mut m.ranges, d, rt::test::memfs_slot(fd), how)
}

// std/test/memfs.blood
/// Appends the regular file `path` names to `into`: its inode's `files_by_id` bytes when the path
/// is bound to one, else the unbound seed in `tree.files`.
pub(crate) fn memfs_box_read_into(
    m: &MemFsBox,
    path: &str,
    into: &mut Bytes,
) -> Result<(), IoError> {
    let p: Str = rt::sim::mem_tree_walk_follow(&m.tree, path)?;
    if m.tree.dirs.contains(&p) {
        return Err(rt::sys::io(IoKind::IsDir, path));
    }
    let Some(seed) = m.tree.files.get_view_str(&p) else {
        return Err(rt::sys::io(IoKind::NotFound, path));
    };
    if let Some(id) = m.ino.get_cloned(&p) {
        if let Some(value) = m.files_by_id.get_view(&id) {
            rt::push_bytes(into, value);
            return Ok(());
        }
    }
    rt::push_bytes(into, seed);
    Ok(())
}

// std/test/memfs.blood
pub(crate) fn memfs_fd_read_into(
    m: &MemFsBox,
    d: &SimFd,
    at: u64,
    len: u64,
    into: &mut Bytes,
) -> Result<u64, IoError> {
    if d.dir {
        return Err(rt::sys::io(IoKind::IsDir, &d.path));
    }
    if d.how == OpenHow::WriteOnly
        || d.how == OpenHow::WriteOnlyNoFollow
        || d.how == OpenHow::Truncate
        || d.how == OpenHow::Append
        || d.how == OpenHow::CreateNew
    {
        return Err(rt::sys::io(IoKind::Invalid, &d.path));
    }
    if at > rt::sys::MAX_FILE_LEN {
        return Err(rt::sys::io(IoKind::Invalid, &d.path));
    }
    let Some(value) = m.files_by_id.get_view(&d.id) else {
        return Err(rt::test::memfs_unlocked());
    };
    let from: u64 = if at > value.len() as u64 {
        value.len() as u64
    } else {
        at
    };
    let to: u64 = if len > value.len() as u64 - from {
        value.len() as u64
    } else {
        from + len
    };
    if to > from {
        rt::push_bytes(into, &value[from as usize..to as usize]);
    }
    Ok(to - from)
}

// std/test/memfs.blood
pub(crate) fn memfs_open_fd(m: &mut MemFsBox, path: &str, how: OpenHow) -> Result<i32, IoError> {
    let opened: MemTreeOpened = rt::sim::mem_tree_open(
        &mut m.tree,
        &mut m.ino,
        &mut m.next_id,
        &mut m.fds,
        path,
        how,
    )?;
    if !opened.is_dir {
        if !opened.existed || matches!(how, OpenHow::Truncate | OpenHow::ReadWriteCreateTrunc) {
            if opened.existed {
                m.tree.files.insert(opened.path.clone(), Vec::new());
            }
            m.files_by_id.insert(opened.id, Bytes::new());
        } else if !m.files_by_id.contains(&opened.id) {
            {
                let v = m
                    .tree
                    .files
                    .replace(opened.path.clone(), Vec::new())
                    .unwrap_or_else(|| Vec::new());
                m.files_by_id.insert(opened.id, v)
            };
        }
    }
    m.slot_paths.push(opened.path);
    Ok(opened.raw)
}

// std/test/memfs.blood
/// Whether two normalized paths in `m` both exist as non-directory entries of the same kind
/// (both regular files or both symlinks) bound to the same inode id in `m.ino`.
pub(crate) fn memfs_same_inode(m: &MemFsBox, a: &str, b: &str) -> bool {
    if m.tree.dirs.contains(a) || m.tree.dirs.contains(b) {
        return false;
    }
    let same_kind: bool = (m.tree.files.contains(a) && m.tree.files.contains(b))
        || (m.tree.links.contains(a) && m.tree.links.contains(b));
    if !same_kind {
        return false;
    }
    if let Some(a_id) = m.ino.get_cloned(a) {
        if let Some(b_id) = m.ino.get_cloned(b) {
            return a_id == b_id;
        }
    }
    false
}

// std/test/memfs.blood
pub(crate) fn memfs_box_stat_len(m: &MemFsBox, st: Stat, id: u64) -> u64 {
    if matches!(st.kind, FileKind::File) {
        match m.files_by_id.get_view(&id) {
            Some(value) => value.len() as u64,
            None => st.len,
        }
    } else {
        st.len
    }
}

// std/test/memfs.blood
/// `fd` when it is open to write, else `IsDir` / `Invalid` naming its file: `Read`,
/// `ReadNonBlock` and `ReadCreate` descriptors hold no write permission.
pub(crate) fn memfs_writer(m: &MemFsBox, fd: i32) -> Result<SimFd, IoError> {
    let d: SimFd = rt::test::memfs_fd(m, fd)?;
    if d.dir {
        return Err(rt::sys::io(IoKind::IsDir, &d.path));
    }
    if matches!(
        d.how,
        OpenHow::Read | OpenHow::ReadNonBlock | OpenHow::ReadNonBlockNoFollow | OpenHow::ReadCreate
    ) {
        return Err(rt::sys::io(IoKind::Invalid, &d.path));
    }
    Ok(d)
}

// std/test/memfs.blood
/// Writes non-empty `bytes` at `at` inside `cur` in place with geometric growth and bulk
/// zero-fill for any sparse hole `cur.len()..at`. Caller ensures `at + bytes.len <= MAX_FILE_LEN`.
pub(crate) fn memfs_patch_bytes(cur: &mut Bytes, at: u64, bytes: &[u8]) {
    let n: u64 = bytes.len() as u64;
    let cur_len: u64 = cur.len() as u64;
    let end: u64 = at + n;
    if end <= cur_len {
        copy_bytes(cur, at, bytes, 0, n);
    } else if at == cur_len {
        rt::push_bytes(cur, bytes);
    } else if at < cur_len {
        let overlap: u64 = cur_len - at;
        copy_bytes(cur, at, bytes, 0, overlap);
        rt::push_bytes(cur, &bytes[overlap as usize..n as usize]);
    } else {
        {
            let spare__ = end - cur_len;
            bytes_reserve(cur, spare__)
        };
        cur.resize(at as usize, 0);
        rt::push_bytes(cur, bytes);
    }
}

// std/test/temp_dir.blood
/// Formats `.<prefix>.heme-tmp-<pid>-<n>` with lowercase base36 `<pid>` and `<n>`, trimming
/// `prefix` at a UTF-8 boundary so the leaf stays within `NAME_MAX` (255 bytes).
pub(crate) fn tempdir_leaf(prefix: &str, pid: i32, n: u64) -> Str {
    let mut suffix = Str::lit(".heme-tmp-");
    let pid_wide = pid as i64;
    if pid_wide < 0 {
        suffix.push_str("-");
        rt::push_base36_u64(&mut suffix, (0 - pid_wide) as u64);
    } else {
        rt::push_base36_u64(&mut suffix, pid_wide as u64);
    }
    suffix.push_str("-");
    rt::push_base36_u64(&mut suffix, n);
    rt::temp_leaf(prefix, &suffix)
}

// std/test/host_helpers.blood
/// Builds the platform command that creates a symlink (`ln -s -- <target> <link>` on POSIX) or a
/// Windows `cmd.exe /d /s /c mklink` invocation (`/J` NTFS junction when `is_dir` is true, file
/// symlink otherwise) via [[std.sys.shell_command_for]].
pub(crate) fn link_command_in(
    flavor: PathFlavor,
    link_path: &str,
    target: &str,
    is_dir: bool,
) -> Result<Command, IoError> {
    if link_path.is_empty() || target.is_empty() {
        return Err(rt::sys::io(IoKind::Invalid, link_path));
    }
    match flavor {
        PathFlavor::Windows => {
            if rt::test::win_mklink_arg_unsafe(link_path) || rt::test::win_mklink_arg_unsafe(target)
            {
                return Err(rt::sys::io(IoKind::Invalid, link_path));
            }
            let lp: Str = rt::test::win_slashes(link_path);
            if is_dir {
                let tgt: Str = rt::test::win_junction_target(link_path, target);
                Ok(rt::sys::shell_command_for(
                    PathFlavor::Windows,
                    &rt::text(&[&"mklink /J \"", &lp, &"\" \"", &tgt, &"\""]),
                ))
            } else {
                let tgt: Str = rt::test::win_slashes(target);
                Ok(rt::sys::shell_command_for(
                    PathFlavor::Windows,
                    &rt::text(&[&"mklink \"", &lp, &"\" \"", &tgt, &"\""]),
                ))
            }
        }
        PathFlavor::Posix => {
            let mut cmd: Command = rt::sys::command("ln");
            rt::sys::arg(&mut cmd, "-s");
            rt::sys::arg(&mut cmd, "--");
            rt::sys::arg(&mut cmd, target);
            rt::sys::arg(&mut cmd, link_path);
            Ok(cmd)
        }
    }
}

// std/test/host_helpers.blood
/// Whether `mklink` output indicates `ERROR_PRIVILEGE_NOT_HELD` (1314) on an unprivileged Windows
/// host without Developer Mode.
pub(crate) fn is_win_privilege_error(out: &Output) -> bool {
    let err_lo: Str = rt::text::lower(&out.stderr);
    let out_lo: Str = rt::text::lower(&out.stdout);
    err_lo.contains("privil")
        || out_lo.contains("privil")
        || err_lo.contains("1314")
        || out_lo.contains("1314")
}

// std/test/memfs.blood
/// A failure over descriptor `fd`: `kind` at the path the descriptor names.
pub(crate) fn memfs_fd_io(m: &MemFsBox, fd: i32, kind: IoKind) -> IoError {
    rt::sys::io(kind, &rt::test::memfs_fd_path(m, fd))
}

// std/test/memfs.blood
/// Stats `path` via `mem_tree_stat_key` with its already-bound inode id (`0` when unbound),
/// avoiding allocating an inode entry during copy validation.
pub(crate) fn memfs_copy_stat(m: &MemFsBox, path: &str) -> Result<Stat, IoError> {
    let (st, key) = rt::sim::mem_tree_stat_key(&m.tree, path)?;
    let id: u64 = match m.ino.get_view(&key) {
        Some(v) => *v,
        None => 0,
    };
    let nlink = if id == 0 {
        0
    } else {
        rt::sim::mem_tree_nlink(&m.ino, id)
    };
    Ok(Stat {
        kind: st.kind,
        len: st.len,
        modified: rt::sim::mem_tree_get_mtime(&m.mtime_by_id, id),
        inode: id,
        nlink,
        inode_hi: 0,
        mode: 0,
        dev: 0,
        changed: Timestamp { ns: 0 },
    })
}

// std/test/host_helpers.blood
/// Resolves a relative directory-junction target against `link_path`'s parent directory on Windows
/// (`mklink /J` otherwise resolves relative targets against `cmd.exe`'s current directory).
pub(crate) fn win_junction_target(link_path: &str, target: &str) -> Str {
    if rt::path::is_abs_in(PathFlavor::Windows, target) {
        return rt::test::win_slashes(target);
    }
    let resolved: Str = match 'try_1: {
        let parent: Str = match rt::path::parent_in(PathFlavor::Windows, link_path) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(rt::path::normalize_in(
            PathFlavor::Windows,
            &rt::path::join_in(PathFlavor::Windows, &parent, target),
        ))
    } {
        Ok(v) => v,
        Err(NotFound {}) => rt::owned(&target),
    };
    rt::test::win_slashes(&resolved)
}

// std/test/host_helpers.blood
/// Whether `s` contains characters that cannot be safely quoted inside a `cmd.exe /d /s /c`
/// `mklink` argument (`"`, `%`, `!`, `\r`, `\n`, NUL). Rejecting `!` guards against registry-enabled
/// `DelayedExpansion`.
pub(crate) fn win_mklink_arg_unsafe(s: &str) -> bool {
    for i in 0u64..s.len() as u64 {
        let b: u8 = s.as_bytes()[i as usize];
        if b == 0 || b == b'\n' || b == b'\r' || b == b'!' || b == b'"' || b == b'%' {
            return true;
        }
    }
    false
}

// std/test/host_helpers.blood
/// Replaces `'/'` with `'\\'` so `mklink` never mistakes a path segment for a `/Switch`.
pub(crate) fn win_slashes(s: &str) -> Str {
    let mut out: Vec<u8> = Vec::with_capacity(s.len());
    for i in 0u64..s.len() as u64 {
        let b: u8 = s.as_bytes()[i as usize];
        out.push(if b == b'/' { 92 } else { b });
    }
    bytes_to_str(&out).unwrap_or_else(|_| rt::owned(&s))
}

// std/test/memfs.blood
/// The path descriptor slot `fd` was opened at, kept after close so a stale descriptor still
/// names its file; `""` when the number never named a slot here.
pub(crate) fn memfs_fd_path(m: &MemFsBox, fd: i32) -> Str {
    let i: u64 = rt::test::memfs_slot(fd);
    if i < m.slot_paths.len() as u64 {
        m.slot_paths[i as usize].clone()
    } else {
        Str::new()
    }
}

// std/test/trap.blood
/// Runs `run` in a forked child with a five-second alarm and answers its raw wait status, without
/// capturing stderr: a page-fault check reads the signal bits itself.
#[cfg(test)]
pub fn run_child(run: impl FnOnce()) -> Result<i32, Errno> {
    let pid: i32 = rt::raw::test::trap_child::fork()?;
    if pid == 0 {
        let _ = rt::raw::test::trap_child::alarm(5);
        run();
        rt::raw::sys::proc_sys::_exit(0);
    }
    rt::test::wait_status(pid)
}

// std/memdb_layer_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn kv_tx(
    rows: &mut Map<Str, u64>,
    log: &mut Vec<u64>,
    fail_mid: bool,
) -> Result<(), KvTxErr> {
    let end_1__ = {
        let _ = rt::test::kv_stamped_put(rows, "k1");
        let end_2__ = 'defer_2: {
            if fail_mid {
                break 'defer_2 Err(KvTxErr { code: 42 });
            }
            let _ = rt::test::kv_stamped_put(rows, "k2");
            Ok(())
        };
        log.push(1);
        end_2__
    };
    log.push(2);
    end_1__
}

// std/memdb_layer_tests.blood
#[cfg(test)]
#[inline]
#[cfg(test)]
pub(crate) fn kv_pipe(x: u64, f: impl FnOnce(u64) -> u64) -> u64 {
    f(x)
}

// std/memdb_layer_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn kv_work_with_closures(
    rows: &mut Map<Str, u64>,
    acc: &mut u64,
    k: &str,
    delta: u64,
) -> u64 {
    let stamped = rt::test::kv_apply(delta, |d| rt::kv_prefix::tag() + d);
    rows.insert(rt::owned(&k), stamped);
    rt::test::kv_with_mut(acc, |cur| {
        *cur = *cur + rt::kv_prefix::tag() + delta;
        *cur
    })
}

// std/test/fs_contract.blood
/// `Fs.write_atomic` creates a file, replaces it with shorter and empty contents, and leaves one
/// entry behind.
#[cfg(test)]
pub fn verify_write_atomic_contract(root: &str) -> Result<(), rt::OneOf2<IoError, Malformed>> {
    let dir: Str = rt::test::fs_contract_dir(root, "atomic").map_err(rt::OneOf2::A)?;
    let p: Str = rt::test::fs_contract_at(&dir, "cfg");
    rt::sys::fs::write_atomic(&p, b"alpha-version-1").map_err(rt::OneOf2::A)?;
    rt::assert_text(
        &"write_atomic: creates the target",
        &rt::sys::fs::read_text(&p)?,
        &"alpha-version-1",
    );
    rt::sys::fs::write_atomic(&p, b"v2").map_err(rt::OneOf2::A)?;
    rt::assert_text(
        &"write_atomic: replaces with shorter contents",
        &rt::sys::fs::read_text(&p)?,
        &"v2",
    );
    rt::sys::fs::write_atomic(&p, b"").map_err(rt::OneOf2::A)?;
    assert!(
        rt::sys::fs::read(&p).map_err(rt::OneOf2::A)?.is_empty(),
        "{}",
        "write_atomic: writes an empty file"
    );
    assert!(
        rt::sys::fs::list(&dir).map_err(rt::OneOf2::A)?.len() == 1,
        "{}",
        "write_atomic: no temporary entry is left behind"
    );
    Ok(())
}

// std/test/fs_contract.blood
/// `Fs.copy_file` copies empty and multi-chunk files, replaces by default, refuses
/// `FailIfExists`, a directory at either end, a missing source and a copy onto itself, and leaves
/// no extra entry behind.
#[cfg(test)]
pub fn verify_copy_contract(root: &str) -> Result<(), rt::OneOf2<IoError, Malformed>> {
    let dir: Str = rt::test::fs_contract_dir(root, "copy").map_err(rt::OneOf2::A)?;
    let empty_in: Str = rt::test::fs_contract_at(&dir, "empty");
    let empty_out: Str = rt::test::fs_contract_at(&dir, "empty.out");
    rt::sys::fs::write(&empty_in, &Vec::new()).map_err(rt::OneOf2::A)?;
    assert!(
        rt::sys::fs::copy_file(&empty_in, &empty_out).map_err(rt::OneOf2::A)? == 0u64,
        "{}",
        "copy: empty byte count"
    );
    assert!(
        rt::sys::fs::read(&empty_out)
            .map_err(rt::OneOf2::A)?
            .is_empty(),
        "{}",
        "copy: empty target length"
    );
    assert!(
        matches!(
            rt::sys::fs::stat(&empty_out).map_err(rt::OneOf2::A)?.kind,
            FileKind::File
        ),
        "{}",
        "copy: empty target is a file"
    );
    let big_in: Str = rt::test::fs_contract_at(&dir, "big");
    let big_out: Str = rt::test::fs_contract_at(&dir, "big.out");
    let big: Vec<u8> = vec![0x5A; 131_073];
    rt::sys::fs::write(&big_in, &big).map_err(rt::OneOf2::A)?;
    assert!(
        rt::sys::fs::copy_file(&big_in, &big_out).map_err(rt::OneOf2::A)? == 131_073u64,
        "{}",
        "copy: multi-chunk byte count"
    );
    assert!(
        rt::eq_bytes(&rt::sys::fs::read(&big_out).map_err(rt::OneOf2::A)?, &big),
        "{}",
        "copy: multi-chunk bytes stay identical"
    );
    let src: Str = rt::test::fs_contract_at(&dir, "src");
    let dst: Str = rt::test::fs_contract_at(&dir, "dst");
    let fresh: Str = rt::test::fs_contract_at(&dir, "fresh");
    rt::sys::fs::write(&src, &"FROM".as_bytes().to_vec()).map_err(rt::OneOf2::A)?;
    rt::sys::fs::write(&dst, &"OLD-TARGET".as_bytes().to_vec()).map_err(rt::OneOf2::A)?;
    assert!(
        rt::sys::fs::copy_file(&src, &dst).map_err(rt::OneOf2::A)? == 4u64,
        "{}",
        "copy: default replaces the target"
    );
    rt::assert_text(
        &"copy: replaced target text",
        &rt::sys::fs::read_text(&dst)?,
        &"FROM",
    );
    rt::sys::fs::write(&dst, &"KEEP".as_bytes().to_vec()).map_err(rt::OneOf2::A)?;
    let opts: CopyOptions = CopyOptions {
        overwrite: CopyOverwrite::FailIfExists,
        mode: CopyMode::Preserve,
    };
    assert!(
        rt::test::fs_contract_err(
            IoKind::Exists,
            &dst,
            &rt::test::fs_contract_copy_opts_err(&src, &dst, opts)
        ),
        "{}",
        "copy: FailIfExists refuses an existing target"
    );
    rt::assert_text(
        &"copy: FailIfExists keeps the target",
        &rt::sys::fs::read_text(&dst)?,
        &"KEEP",
    );
    assert!(
        rt::sys::fs::copy_file_with(&src, &fresh, opts).map_err(rt::OneOf2::A)? == 4u64,
        "{}",
        "copy: FailIfExists copies to a fresh name"
    );
    rt::assert_text(
        &"copy: fresh target text",
        &rt::sys::fs::read_text(&fresh)?,
        &"FROM",
    );
    let sub: Str = rt::test::fs_contract_at(&dir, "sub");
    rt::sys::fs::create_dir(&sub).map_err(rt::OneOf2::A)?;
    assert!(
        rt::test::fs_contract_err(
            IoKind::IsDir,
            &sub,
            &rt::test::fs_contract_copy_err(&sub, &big_out)
        ),
        "{}",
        "copy: a directory source is refused"
    );
    assert!(
        rt::test::fs_contract_err(
            IoKind::IsDir,
            &sub,
            &rt::test::fs_contract_copy_err(&src, &sub)
        ),
        "{}",
        "copy: a directory target is refused"
    );
    let missing: Str = rt::test::fs_contract_at(&dir, "missing");
    assert!(
        rt::test::fs_contract_err(
            IoKind::NotFound,
            &missing,
            &rt::test::fs_contract_copy_err(&missing, &big_out)
        ),
        "{}",
        "copy: a missing source is refused"
    );
    assert!(
        rt::test::fs_contract_err(
            IoKind::Invalid,
            &big_in,
            &rt::test::fs_contract_copy_err(&big_in, &big_in)
        ),
        "{}",
        "copy: copying a file onto itself is refused"
    );
    let alias: Str = rt::test::fs_contract_at(&dir, "./big");
    assert!(
        rt::test::fs_contract_err(
            IoKind::Invalid,
            &alias,
            &rt::test::fs_contract_copy_err(&big_in, &alias)
        ),
        "{}",
        "copy: a normalized self-copy is refused"
    );
    assert!(
        rt::eq_bytes(&rt::sys::fs::read(&big_in).map_err(rt::OneOf2::A)?, &big),
        "{}",
        "copy: refused copies keep the source bytes"
    );
    assert!(
        rt::sys::fs::list(&dir).map_err(rt::OneOf2::A)?.len() == 8,
        "{}",
        "copy: no temporary entry is left behind"
    );
    Ok(())
}

// std/test/fs_contract.blood
/// `Fs.write_at` writes at an offset without moving the cursor, does not extend a file for a
/// zero-byte write, and rejects a read-only descriptor (`EBADF`), an append descriptor
/// (`Invalid`) and an offset at or past `MAX_FILE_LEN` (`Invalid`). An empty `Fs.write_all`
/// likewise preserves file size and cursor when the cursor sits past EOF after `truncate`.
#[cfg(test)]
pub fn verify_write_at_contract(root: &str) -> Result<(), IoError> {
    let dir: Str = rt::test::fs_contract_dir(root, "fd")?;
    let p: Str = rt::test::fs_contract_at(&dir, "write_at");
    rt::sys::fs::write_atomic(&p, b"0123456789")?;
    {
        let fd: Fd = rt::sys::fs::open(&p, OpenHow::ReadWrite)?;
        let _fd_guard = Scoped::new(fd, rt::sys::close_quiet);
        let mut head: Bytes = Bytes::new();
        assert!(
            rt::sys::fs::read_at(fd, 0, 4, &mut head)? == 4u64,
            "{}",
            "write_at: pread before the write"
        );
        assert!(
            rt::bytes::eq(&head, b"0123"),
            "{}",
            "write_at: pread reads the first four bytes"
        );
        assert!(
            rt::sys::fs::write_at(fd, 4, b"ABCD")? == 4u64,
            "{}",
            "write_at: writes at the offset"
        );
        let mut all: Bytes = Bytes::new();
        assert!(
            rt::sys::fs::read_at(fd, 0, 10, &mut all)? == 10u64,
            "{}",
            "write_at: pread after the write"
        );
        assert!(
            rt::bytes::eq(&all, b"0123ABCD89"),
            "{}",
            "write_at: the overwrite lands in place"
        );
    }
    let p2: Str = rt::test::fs_contract_at(&dir, "cursor");
    {
        let fd: Fd = rt::sys::fs::open(&p2, OpenHow::ReadWriteCreate)?;
        let _fd_guard = Scoped::new(fd, rt::sys::close_quiet);
        rt::sys::fs::write_all(fd, b"aa")?;
        assert!(
            rt::sys::fs::write_at(fd, 6, b"ZZ")? == 2u64,
            "{}",
            "write_at: writes past end of file"
        );
        rt::sys::fs::write_all(fd, b"bb")?;
        let mut got: Bytes = Bytes::new();
        assert!(
            rt::sys::fs::read_at(fd, 0, 8, &mut got)? == 8u64,
            "{}",
            "write_at: reads the cursor-interleaved bytes"
        );
        assert!(
            rt::bytes::eq(&got, &[97, 97, 98, 98, 0, 0, 90, 90]),
            "{}",
            "write_at: the cursor stays where write_all left it and the gap zero-fills"
        );
        assert!(
            rt::sys::fs::write_at(fd, 100, b"")? == 0u64,
            "{}",
            "write_at: a zero-byte write past end of file succeeds"
        );
        assert!(
            rt::sys::fs::size(fd)? == 8u64,
            "{}",
            "write_at: a zero-byte write does not extend the file"
        );
        assert!(
            rt::test::fs_contract_kind(
                IoKind::Invalid,
                &(match 'try_1: {
                    let _ = match rt::sys::fs::write_at(fd, rt::sys::MAX_FILE_LEN + 1, b"x") {
                        Ok(v) => v,
                        Err(e) => break 'try_1 Err(e),
                    };
                    Ok(None)
                } {
                    Ok(v) => v,
                    Err(e) => Some(e.clone()),
                })
            ),
            "{}",
            "write_at: an offset past MAX_FILE_LEN is refused"
        );
        assert!(
            rt::test::fs_contract_kind(
                IoKind::Invalid,
                &(match 'try_2: {
                    let _ = match rt::sys::fs::write_at(fd, rt::sys::MAX_FILE_LEN, b"x") {
                        Ok(v) => v,
                        Err(e) => break 'try_2 Err(e),
                    };
                    Ok(None)
                } {
                    Ok(v) => v,
                    Err(e) => Some(e),
                })
            ),
            "{}",
            "write_at: an offset at MAX_FILE_LEN is refused"
        );
    }
    let p3: Str = rt::test::fs_contract_at(&dir, "empty_write");
    {
        let fd: Fd = rt::sys::fs::open(&p3, OpenHow::ReadWriteCreate)?;
        let _fd_guard = Scoped::new(fd, rt::sys::close_quiet);
        rt::sys::fs::write_all(fd, b"abc")?;
        rt::sys::fs::truncate(fd, 1)?;
        rt::sys::fs::write_all(fd, b"")?;
        assert!(
            rt::sys::fs::size(fd)? == 1u64,
            "{}",
            "write_all: empty write past EOF keeps size"
        );
        let mut after_empty: Bytes = Bytes::new();
        assert!(
            rt::sys::fs::read_at(fd, 0, 4, &mut after_empty)? == 1u64,
            "{}",
            "write_all: empty write past EOF reads one byte"
        );
        assert!(
            rt::bytes::eq(&after_empty, b"a"),
            "{}",
            "write_all: empty write past EOF preserves 'a'"
        );
        rt::sys::fs::write_all(fd, b"x")?;
        assert!(
            rt::sys::fs::size(fd)? == 4u64,
            "{}",
            "write_all: write after empty write uses preserved cursor"
        );
        let mut after_x: Bytes = Bytes::new();
        assert!(
            rt::sys::fs::read_at(fd, 0, 8, &mut after_x)? == 4u64,
            "{}",
            "write_all: reads bytes after sparse write"
        );
        assert!(
            rt::bytes::eq(&after_x, &[97, 0, 0, 120]),
            "{}",
            "write_all: subsequent write lands at cursor with zero-filled gap"
        );
    }
    {
        let ro: Fd = rt::sys::fs::open(&p, OpenHow::Read)?;
        let _ro_guard = Scoped::new(ro, rt::sys::close_quiet);
        assert!(
            rt::test::fs_contract_ebadf(
                &(match 'try_3: {
                    let _ = match rt::sys::fs::write_at(ro, 0, b"x") {
                        Ok(v) => v,
                        Err(e) => break 'try_3 Err(e),
                    };
                    Ok(None)
                } {
                    Ok(v) => v,
                    Err(e) => Some(e.clone()),
                })
            ),
            "{}",
            "write_at: a read-only descriptor refuses the write with EBADF"
        );
        assert!(
            rt::test::fs_contract_ebadf(
                &(match 'try_4: {
                    let _ = match rt::sys::fs::write_at(ro, 0, b"") {
                        Ok(v) => v,
                        Err(e) => break 'try_4 Err(e),
                    };
                    Ok(None)
                } {
                    Ok(v) => v,
                    Err(e) => Some(e),
                })
            ),
            "{}",
            "write_at: a read-only descriptor refuses a zero-byte write with EBADF"
        );
    }
    {
        let ap: Fd = rt::sys::fs::open(&p, OpenHow::Append)?;
        let _ap_guard = Scoped::new(ap, rt::sys::close_quiet);
        assert!(
            rt::test::fs_contract_kind(
                IoKind::Invalid,
                &(match 'try_5: {
                    let _ = match rt::sys::fs::write_at(ap, 0, b"x") {
                        Ok(v) => v,
                        Err(e) => break 'try_5 Err(e),
                    };
                    Ok(None)
                } {
                    Ok(v) => v,
                    Err(e) => Some(e.clone()),
                })
            ),
            "{}",
            "write_at: an append descriptor is refused"
        );
        assert!(
            rt::test::fs_contract_kind(
                IoKind::Invalid,
                &(match 'try_6: {
                    let _ = match rt::sys::fs::write_at(ap, 0, b"") {
                        Ok(v) => v,
                        Err(e) => break 'try_6 Err(e),
                    };
                    Ok(None)
                } {
                    Ok(v) => v,
                    Err(e) => Some(e),
                })
            ),
            "{}",
            "write_at: an append descriptor refuses a zero-byte write"
        );
        Ok(())
    }
}

// std/test/fs_contract.blood
/// `Fs.lock` answers `EBADF` for a read-only descriptor's exclusive range, `Invalid` for an empty
/// or past-`MAX_FILE_LEN` range, keeps a whole-file flock through a range unlock, splits a
/// partial unlock, and releases a range when its descriptor closes.
#[cfg(test)]
pub fn verify_range_lock_contract(root: &str) -> Result<(), IoError> {
    let dir: Str = rt::test::fs_contract_dir(root, "lock")?;
    let p: Str = rt::test::fs_contract_at(&dir, "locks");
    rt::sys::fs::write(&p, &vec![0, 0, 0, 0])?;
    let r1: Fd = rt::sys::fs::open(&p, OpenHow::Read)?;
    let _r1_guard = Scoped::new(r1, rt::sys::close_quiet);
    let r2: Fd = rt::sys::fs::open(&p, OpenHow::Read)?;
    let _r2_guard = Scoped::new(r2, rt::sys::close_quiet);
    let rw: Fd = rt::sys::fs::open(&p, OpenHow::ReadWrite)?;
    let _rw_guard = Scoped::new(rw, rt::sys::close_quiet);
    assert!(
        rt::test::fs_contract_ebadf(&rt::test::fs_contract_lock_err(
            r1,
            FlockMode::RangeExclusive { start: 120, len: 8 }
        )),
        "{}",
        "lock: a read-only descriptor cannot take an exclusive range"
    );
    assert!(
        rt::test::fs_contract_kind(
            IoKind::Invalid,
            &rt::test::fs_contract_lock_err(rw, FlockMode::RangeShared { start: 0, len: 0 })
        ),
        "{}",
        "lock: an empty range is refused"
    );
    assert!(
        rt::test::fs_contract_kind(
            IoKind::Invalid,
            &rt::test::fs_contract_lock_err(
                rw,
                FlockMode::RangeShared {
                    start: rt::sys::MAX_FILE_LEN,
                    len: 2
                }
            )
        ),
        "{}",
        "lock: a range past MAX_FILE_LEN is refused"
    );
    rt::sys::fs::lock(r1, FlockMode::SharedNonBlocking)?;
    rt::sys::fs::lock(r1, FlockMode::RangeShared { start: 120, len: 8 })?;
    rt::sys::fs::lock(r1, FlockMode::RangeUnlock { start: 120, len: 8 })?;
    assert!(
        rt::test::fs_contract_eagain(&rt::test::fs_contract_lock_err(
            rw,
            FlockMode::ExclusiveNonBlocking
        )),
        "{}",
        "lock: unlocking a byte range must not release the whole-file flock"
    );
    // Darwin's whole-file flock also covers byte 128 in the OFD lock table.
    // Hold just the two byte ranges while testing disjointness and splitting.
    // Darwin's whole-file flock also covers byte 128 in the OFD lock table.
    // Hold just the two byte ranges while testing disjointness and splitting.
    rt::sys::fs::lock(r2, FlockMode::RangeShared { start: 120, len: 8 })?;
    rt::sys::fs::lock(r1, FlockMode::Unlock)?;
    rt::sys::fs::lock(r1, FlockMode::RangeShared { start: 120, len: 8 })?;
    rt::sys::fs::lock(r2, FlockMode::RangeTestExclusive { start: 128, len: 1 })?;
    rt::sys::fs::lock(r1, FlockMode::RangeUnlock { start: 120, len: 8 })?;
    rt::sys::fs::lock(r2, FlockMode::RangeUnlock { start: 122, len: 4 })?;
    rt::sys::fs::lock(rw, FlockMode::RangeTestExclusive { start: 123, len: 2 })?;
    assert!(
        rt::test::fs_contract_eagain(&rt::test::fs_contract_lock_err(
            rw,
            FlockMode::RangeTestExclusive { start: 121, len: 1 }
        )),
        "{}",
        "lock: a partial unlock splits the locked interval below it"
    );
    assert!(
        rt::test::fs_contract_eagain(&rt::test::fs_contract_lock_err(
            rw,
            FlockMode::RangeTestExclusive { start: 127, len: 1 }
        )),
        "{}",
        "lock: a partial unlock splits the locked interval above it"
    );
    {
        let w1: Fd = rt::sys::fs::open(&p, OpenHow::ReadWrite)?;
        let _w1_guard = Scoped::new(w1, rt::sys::close_quiet);
        rt::sys::fs::lock(w1, FlockMode::RangeExclusive { start: 128, len: 1 })?;
        assert!(
            rt::test::fs_contract_eagain(&rt::test::fs_contract_lock_err(
                r1,
                FlockMode::RangeTestExclusive { start: 128, len: 1 }
            )),
            "{}",
            "lock: an exclusive range blocks another descriptor"
        );
    }
    rt::sys::fs::lock(r1, FlockMode::RangeTestExclusive { start: 128, len: 1 })
}

// std/test/host_helpers.blood
/// Resolves `clang` under `flavor`: `BLOOD_CC` -> `std.sys.which_for(flavor, "clang", .BinaryOnly)`
/// -> standard Windows LLVM & Visual Studio `VC\Tools\Llvm\{x64,ARM64}\bin\clang.exe` ->
/// `"clang"`/`"clang.exe"`.
#[cfg(test)]
pub fn find_clang_in(flavor: PathFlavor) -> Str {
    let override_cc: Str = rt::sys::env_knob("CC").unwrap_or_default();
    if !override_cc.is_empty() {
        return override_cc;
    }
    if let Some(value) = rt::sys::which_for(flavor, "clang", WhichMode::BinaryOnly) {
        return value;
    }
    if matches!(flavor, PathFlavor::Windows) {
        for cand in rt::test::WIN_LLVM_CLANG_FALLBACKS.iter().copied() {
            if rt::test::host_file_exists(cand) {
                return rt::owned(&cand);
            }
        }
        for root in rt::test::WIN_VS_LLVM_ROOTS.iter().copied() {
            let x64: Str = rt::text(&[&root, &"\\x64\\bin\\clang.exe"]);
            if rt::test::host_file_exists(&x64) {
                return x64;
            }
            let arm64: Str = rt::text(&[&root, &"\\ARM64\\bin\\clang.exe"]);
            if rt::test::host_file_exists(&arm64) {
                return arm64;
            }
        }
    }
    match flavor {
        PathFlavor::Posix => Str::lit("clang"),
        PathFlavor::Windows => Str::lit("clang.exe"),
    }
}

// std/test/memfs_tests.blood
#[cfg(test)]
/// `memfs_lock`'s errno: `0` when it was granted, `-1` for a failure that carries none. A
/// helper keeps a failed `IoError`'s pieces consumed, as the SimFs tests read `EAGAIN`.
#[cfg(test)]
pub(crate) fn memfs_lock_code(m: &mut MemFsBox, fd: i32, how: FlockMode) -> i32 {
    match 'try_1: {
        match rt::test::memfs_lock(m, fd, how) {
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
        Err(IoError {
            kind: IoKind::WouldBlock,
            ..
        }) => libc::EAGAIN,
        Err(IoError { .. }) => -1,
    }
}

// std/test/fs_contract.blood
/// `err` carries `EAGAIN`.
#[cfg(test)]
pub(crate) fn fs_contract_eagain(got: &Option<IoError>) -> bool {
    match got {
        Some(IoError {
            kind: IoKind::WouldBlock,
            ..
        }) => true,
        Some(_) => false,
        None => false,
    }
}

// std/test/fs_contract.blood
#[cfg(test)]
pub(crate) fn fs_contract_lock_err(fd: Fd, how: FlockMode) -> Option<IoError> {
    match 'try_1: {
        match rt::sys::fs::lock(fd, how) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(None)
    } {
        Ok(v) => v,
        Err(e) => Some(e),
    }
}

// std/test/memfs_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn verify_mem_sim_unified_ops() -> Result<(), IoError> {
    rt::sys::fs::make_dir_all("\\par\\dir")?;
    let f_slash: Str = Str::lit("/par/dir/file.txt");
    let f_back: Str = Str::lit("\\par\\dir\\file.txt");
    let l_slash: Str = Str::lit("/par/dir/link.txt");
    let l_back: Str = Str::lit("\\par\\dir\\link.txt");
    // 1. open: backslash creation/lookup, CreateNew, trailing separators, dir/missing modes.
    // 1. open: backslash creation/lookup, CreateNew, trailing separators, dir/missing modes.
    {
        let fd: Fd = rt::sys::fs::open(&f_back, OpenHow::CreateNew)?;
        let _fd_guard = Scoped::new(fd, rt::sys::close_quiet);
        rt::sys::fs::write_all(fd, b"hello-parity")?;
    }
    assert!(
        rt::sys::fs::read(&f_slash)? == "hello-parity".as_bytes().to_vec(),
        "{}",
        "open: read via slash matches backslash write"
    );
    assert!(
        rt::test::parity_io_err(
            &rt::test::parity_open_err(&f_back, OpenHow::CreateNew),
            IoKind::Exists,
            &f_back
        ),
        "{}",
        "open: CreateNew rejects existing backslash path"
    );
    assert!(
        rt::test::parity_io_err(
            &rt::test::parity_open_err("/par/dir/file.txt/", OpenHow::Read),
            IoKind::NotDir,
            "/par/dir/file.txt/"
        ),
        "{}",
        "open: trailing slash on file"
    );
    assert!(
        rt::test::parity_io_err(
            &rt::test::parity_open_err("\\par\\dir\\file.txt\\", OpenHow::Read),
            IoKind::NotDir,
            "\\par\\dir\\file.txt\\"
        ),
        "{}",
        "open: trailing backslash on file"
    );
    assert!(
        rt::test::parity_io_err(
            &rt::test::parity_open_err("\\par\\dir\\nope\\", OpenHow::CreateNew),
            IoKind::NotDir,
            "\\par\\dir\\nope\\"
        ),
        "{}",
        "open: CreateNew trailing backslash"
    );
    assert!(
        rt::test::parity_io_err(
            &rt::test::parity_open_err("/par/dir/missing", OpenHow::Read),
            IoKind::NotFound,
            "/par/dir/missing"
        ),
        "{}",
        "open: Read missing"
    );
    assert!(
        rt::test::parity_io_err(
            &rt::test::parity_open_err("\\par\\dir", OpenHow::WriteOnly),
            IoKind::IsDir,
            "\\par\\dir"
        ),
        "{}",
        "open: WriteOnly dir"
    );
    // Create hard link using mixed separators.
    // Create hard link using mixed separators.
    rt::sys::fs::link_os(
        &rt::OsPath::from_str(&f_slash),
        &rt::OsPath::from_str(&l_back),
    )?;
    assert!(
        rt::sys::fs::stat(&f_slash)?.inode == rt::sys::fs::stat(&l_slash)?.inode,
        "{}",
        "link: hard links share inode"
    );
    // 2. lock (whole-file) and 3. range_op across hard links and backslash paths.
    // 2. lock (whole-file) and 3. range_op across hard links and backslash paths.
    {
        let fd_a: Fd = rt::sys::fs::open(&f_slash, OpenHow::ReadWrite)?;
        let _fd_a_guard = Scoped::new(fd_a, rt::sys::close_quiet);
        let fd_b: Fd = rt::sys::fs::open(&l_back, OpenHow::ReadWrite)?;
        let _fd_b_guard = Scoped::new(fd_b, rt::sys::close_quiet);
        let fd_ro: Fd = rt::sys::fs::open(&l_slash, OpenHow::Read)?;
        let _fd_ro_guard = Scoped::new(fd_ro, rt::sys::close_quiet);
        let fd_wo: Fd = rt::sys::fs::open(&f_back, OpenHow::WriteOnly)?;
        let _fd_wo_guard = Scoped::new(fd_wo, rt::sys::close_quiet);
        let fd_dir: Fd = rt::sys::fs::open("\\par\\dir", OpenHow::Read)?;
        let _fd_dir_guard = Scoped::new(fd_dir, rt::sys::close_quiet);
        // Shared coexistence, blocked upgrade, upgrade after unlock, downgrade.
        // Shared coexistence, blocked upgrade, upgrade after unlock, downgrade.
        rt::sys::fs::lock(fd_a, FlockMode::SharedNonBlocking)?;
        rt::sys::fs::lock(fd_b, FlockMode::SharedNonBlocking)?;
        assert!(
            rt::test::parity_io_err(
                &rt::test::parity_lock_err(fd_a, FlockMode::ExclusiveNonBlocking),
                IoKind::WouldBlock,
                &f_slash
            ),
            "{}",
            "lock: upgrade blocked by hard-link shared lock"
        );
        rt::sys::fs::lock(fd_b, FlockMode::Unlock)?;
        rt::sys::fs::lock(fd_a, FlockMode::ExclusiveNonBlocking)?;
        assert!(
            rt::test::parity_io_err(
                &rt::test::parity_lock_err(fd_b, FlockMode::SharedNonBlocking),
                IoKind::WouldBlock,
                &l_slash
            ),
            "{}",
            "lock: shared blocked by hard-link exclusive lock"
        );
        assert!(
            rt::test::parity_io_err(
                &rt::test::parity_lock_err(fd_b, FlockMode::ExclusiveNonBlocking),
                IoKind::WouldBlock,
                &l_slash
            ),
            "{}",
            "lock: exclusive blocked by hard-link exclusive lock"
        );
        rt::sys::fs::lock(fd_a, FlockMode::SharedNonBlocking)?;
        rt::sys::fs::lock(fd_b, FlockMode::SharedNonBlocking)?;
        rt::sys::fs::lock(fd_a, FlockMode::Unlock)?;
        rt::sys::fs::lock(fd_b, FlockMode::Unlock)?;
        // Byte-range locks conflict across hard links, split on downgrade, and release on unlock.
        // Byte-range locks conflict across hard links, split on downgrade, and release on unlock.
        rt::sys::fs::lock(fd_a, FlockMode::RangeExclusive { start: 10, len: 10 })?;
        assert!(
            rt::test::parity_io_err(
                &rt::test::parity_lock_err(
                    fd_b,
                    FlockMode::RangeTestExclusive { start: 15, len: 2 }
                ),
                IoKind::WouldBlock,
                &l_slash
            ),
            "{}",
            "range: test blocked across hard link"
        );
        assert!(
            rt::test::parity_io_err(
                &rt::test::parity_lock_err(fd_b, FlockMode::RangeShared { start: 10, len: 1 }),
                IoKind::WouldBlock,
                &l_slash
            ),
            "{}",
            "range: shared blocked at start"
        );
        assert!(
            rt::test::parity_io_err(
                &rt::test::parity_lock_err(fd_b, FlockMode::RangeExclusive { start: 19, len: 5 }),
                IoKind::WouldBlock,
                &l_slash
            ),
            "{}",
            "range: exclusive blocked at overlap"
        );
        rt::sys::fs::lock(fd_b, FlockMode::RangeExclusive { start: 20, len: 5 })?;
        rt::sys::fs::lock(fd_a, FlockMode::RangeShared { start: 12, len: 4 })?;
        rt::sys::fs::lock(fd_b, FlockMode::RangeShared { start: 12, len: 4 })?;
        assert!(
            rt::test::parity_io_err(
                &rt::test::parity_lock_err(fd_b, FlockMode::RangeShared { start: 11, len: 1 }),
                IoKind::WouldBlock,
                &l_slash
            ),
            "{}",
            "range: left split remains exclusive"
        );
        assert!(
            rt::test::parity_io_err(
                &rt::test::parity_lock_err(fd_b, FlockMode::RangeShared { start: 16, len: 1 }),
                IoKind::WouldBlock,
                &l_slash
            ),
            "{}",
            "range: right split remains exclusive"
        );
        rt::sys::fs::lock(fd_a, FlockMode::RangeUnlock { start: 10, len: 10 })?;
        rt::sys::fs::lock(fd_b, FlockMode::RangeTestExclusive { start: 10, len: 10 })?;
        // Mode and bounds checks on range locks.
        // Mode and bounds checks on range locks.
        assert!(
            rt::test::parity_is_ebadf(&rt::test::parity_lock_err(
                fd_ro,
                FlockMode::RangeExclusive { start: 0, len: 4 }
            )),
            "{}",
            "range: ro rejects exclusive"
        );
        assert!(
            rt::test::parity_is_ebadf(&rt::test::parity_lock_err(
                fd_wo,
                FlockMode::RangeShared { start: 0, len: 4 }
            )),
            "{}",
            "range: wo rejects shared"
        );
        assert!(
            rt::test::parity_io_err(
                &rt::test::parity_lock_err(fd_a, FlockMode::RangeExclusive { start: 0, len: 0 }),
                IoKind::Invalid,
                &f_slash
            ),
            "{}",
            "range: zero len rejected"
        );
        assert!(
            rt::test::parity_io_err(
                &rt::test::parity_lock_err(fd_dir, FlockMode::RangeShared { start: 0, len: 1 }),
                IoKind::IsDir,
                "/par/dir"
            ),
            "{}",
            "range: dir rejected"
        );
    }
    // 4. copy: backslash paths, hard-link self-copy, FailIfExists, trailing backslash errors.
    // 4. copy: backslash paths, hard-link self-copy, FailIfExists, trailing backslash errors.
    let replace: CopyOptions = CopyOptions {
        overwrite: CopyOverwrite::Replace,
        mode: CopyMode::Preserve,
    };
    let fail_exists: CopyOptions = CopyOptions {
        overwrite: CopyOverwrite::FailIfExists,
        mode: CopyMode::Preserve,
    };
    assert!(
        rt::sys::fs::copy_file_with(&f_back, "\\par\\dir\\copied.txt", replace)? == 12u64,
        "{}",
        "copy: backslash byte count"
    );
    assert!(
        rt::sys::fs::read("/par/dir/copied.txt")? == "hello-parity".as_bytes().to_vec(),
        "{}",
        "copy: bytes match"
    );
    assert!(
        rt::sys::fs::stat("/par/dir/copied.txt")?.inode != rt::sys::fs::stat(&f_slash)?.inode,
        "{}",
        "copy: fresh inode"
    );
    assert!(
        rt::test::parity_io_err(
            &rt::test::parity_copy_err(&f_slash, &l_slash, replace),
            IoKind::Invalid,
            &l_slash
        ),
        "{}",
        "copy: hard-link self-copy"
    );
    assert!(
        rt::test::parity_io_err(
            &rt::test::parity_copy_err(&f_back, &l_back, replace),
            IoKind::Invalid,
            &l_back
        ),
        "{}",
        "copy: backslash hard-link self-copy"
    );
    assert!(
        rt::test::parity_io_err(
            &rt::test::parity_copy_err(&f_slash, &f_back, replace),
            IoKind::Invalid,
            &f_back
        ),
        "{}",
        "copy: mixed-sep self-copy"
    );
    assert!(
        rt::test::parity_io_err(
            &rt::test::parity_copy_err(&f_slash, &l_slash, fail_exists),
            IoKind::Exists,
            &l_slash
        ),
        "{}",
        "copy: FailIfExists beats self-copy"
    );
    assert!(
        rt::test::parity_io_err(
            &rt::test::parity_copy_err("/par/dir\\", "/par/dir/out", replace),
            IoKind::IsDir,
            "/par/dir\\"
        ),
        "{}",
        "copy: trailing backslash dir source"
    );
    assert!(
        rt::test::parity_io_err(
            &rt::test::parity_copy_err("/par/dir/file.txt\\", "/par/dir/out", replace),
            IoKind::NotDir,
            "/par/dir/file.txt\\"
        ),
        "{}",
        "copy: trailing backslash file source"
    );
    assert!(
        rt::test::parity_io_err(
            &rt::test::parity_copy_err("/par/missing", "/par/dir\\", replace),
            IoKind::IsDir,
            "/par/dir\\"
        ),
        "{}",
        "copy: trailing backslash dir target before src stat"
    );
    assert!(
        rt::test::parity_io_err(
            &rt::test::parity_copy_err("", "/par/dir/out", replace),
            IoKind::NotFound,
            ""
        ),
        "{}",
        "copy: empty source"
    );
    assert!(
        rt::test::parity_io_err(
            &rt::test::parity_copy_err(&f_slash, "bad\0dst", replace),
            IoKind::Invalid,
            "bad\0dst"
        ),
        "{}",
        "copy: NUL target"
    );
    // Copying over a distinct hard-linked destination via backslash breaks that link without mutating its sibling.
    // Copying over a distinct hard-linked destination via backslash breaks that link without mutating its sibling.
    rt::sys::fs::write("/par/dir/other.txt", &"old".as_bytes().to_vec())?;
    rt::sys::fs::link_os(
        &rt::OsPath::from_str("/par/dir/other.txt"),
        &rt::OsPath::from_str("/par/dir/other_link.txt"),
    )?;
    assert!(
        rt::sys::fs::copy_file_with(&f_slash, "\\par\\dir\\other_link.txt", replace)? == 12u64,
        "{}",
        "copy: overwrite hard-link dst"
    );
    assert!(
        rt::sys::fs::read("/par/dir/other.txt")? == "old".as_bytes().to_vec(),
        "{}",
        "copy: sibling untouched"
    );
    assert!(
        rt::sys::fs::read("/par/dir/other_link.txt")? == "hello-parity".as_bytes().to_vec(),
        "{}",
        "copy: dst updated"
    );
    assert!(
        rt::sys::fs::stat("/par/dir/other.txt")?.inode
            != rt::sys::fs::stat("/par/dir/other_link.txt")?.inode,
        "{}",
        "copy: dst unlinked from sibling inode"
    );
    // Failed hard-link self-copy kept bytes intact and kept both names on one inode.
    // Failed hard-link self-copy kept bytes intact and kept both names on one inode.
    assert!(
        rt::sys::fs::read(&f_slash)? == "hello-parity".as_bytes().to_vec(),
        "{}",
        "copy: self-copy left bytes intact"
    );
    assert!(
        rt::sys::fs::stat(&f_slash)?.inode == rt::sys::fs::stat(&l_slash)?.inode,
        "{}",
        "copy: self-copy kept hard link"
    );
    // Truncating through the hard link clears both names.
    // Truncating through the hard link clears both names.
    {
        let fd_tr: Fd = rt::sys::fs::open(&l_back, OpenHow::Truncate)?;
        let _fd_tr_guard = Scoped::new(fd_tr, rt::sys::close_quiet);
    }
    assert!(
        rt::sys::fs::read(&f_slash)?.is_empty(),
        "{}",
        "open: truncate hard link clears primary"
    );
    assert!(
        rt::sys::fs::read(&l_slash)?.is_empty(),
        "{}",
        "open: truncate hard link clears link"
    );
    assert!(
        rt::sys::fs::read("/par/dir/copied.txt")?.len() == 12,
        "{}",
        "open: copy remains intact"
    );
    Ok(())
}

// std/test/memfs_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn memfs_symlink_err(target: &str, link: &str) -> Option<IoError> {
    match 'try_1: {
        match rt::sys::fs::symlink(target, link) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(None)
    } {
        Ok(v) => v,
        Err(e) => Some(e),
    }
}

// std/test/memfs_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn parity_open_err(path: &str, how: OpenHow) -> Option<IoError> {
    match 'try_1: {
        let fd: Fd = match rt::sys::fs::open(path, how) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        rt::sys::close_quiet(fd);
        Ok(None)
    } {
        Ok(v) => v,
        Err(e) => Some(e),
    }
}

// std/test/memfs_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn mem_set_times_err(
    path: &str,
    atime: FileTime,
    mtime: FileTime,
    follow: bool,
) -> Option<IoError> {
    match 'try_1: {
        if follow {
            match rt::sys::fs::set_times(path, atime, mtime) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
        } else {
            match rt::sys::fs::set_times_nofollow(path, atime, mtime) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
        }
        Ok(None)
    } {
        Ok(v) => v,
        Err(e) => Some(e),
    }
}

// std/test/memfs_tests.blood
#[cfg(test)]
/// Shared symlink-traversal parity suite run identically on MemFs, SimFs, and SystemFs.
#[cfg(test)]
pub(crate) fn verify_symlink_traversal_parity(
    root: &str,
) -> Result<(), rt::OneOf2<IoError, Malformed>> {
    // 1. Exact #1343 repro: list on symlink-to-dir and read through intermediate symlink.
    // 1. Exact #1343 repro: list on symlink-to-dir and read through intermediate symlink.
    rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/real"])).map_err(rt::OneOf2::A)?;
    rt::sys::fs::write(&rt::text(&[&root, &"/real/file.txt"]), &vec![1, 2, 3])
        .map_err(rt::OneOf2::A)?;
    rt::sys::fs::symlink("real", &rt::text(&[&root, &"/link"])).map_err(rt::OneOf2::A)?;
    assert!(
        rt::sys::fs::read(&rt::text(&[&root, &"/link/file.txt"])).map_err(rt::OneOf2::A)?
            == vec![1, 2, 3]
    );
    let listed: Vec<DirEntry> =
        rt::sys::fs::list(&rt::text(&[&root, &"/link"])).map_err(rt::OneOf2::A)?;
    assert!(listed.len() == 1 && rt::test::symlink_list_has(&listed, "file.txt", FileKind::File));
    let listed_slash: Vec<DirEntry> =
        rt::sys::fs::list(&rt::text(&[&root, &"/link/"])).map_err(rt::OneOf2::A)?;
    assert!(
        listed_slash.len() == 1
            && rt::test::symlink_list_has(&listed_slash, "file.txt", FileKind::File)
    );
    // 2. POSIX component-by-component resolution: follow symlink BEFORE applying `..`.
    // 2. POSIX component-by-component resolution: follow symlink BEFORE applying `..`.
    rt::sys::fs::write(
        &rt::text(&[&root, &"/file.txt"]),
        &"wrong".as_bytes().to_vec(),
    )
    .map_err(rt::OneOf2::A)?;
    rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/real/subdir"])).map_err(rt::OneOf2::A)?;
    rt::sys::fs::write(
        &rt::text(&[&root, &"/real/file.txt"]),
        &"right".as_bytes().to_vec(),
    )
    .map_err(rt::OneOf2::A)?;
    rt::sys::fs::symlink("real/subdir", &rt::text(&[&root, &"/to_sub"])).map_err(rt::OneOf2::A)?;
    assert_eq!(
        &*rt::sys::fs::read_text(&rt::text(&[&root, &"/to_sub/../file.txt"]))?,
        "right"
    );
    let dotdot_list: Vec<DirEntry> =
        rt::sys::fs::list(&rt::text(&[&root, &"/to_sub/.."])).map_err(rt::OneOf2::A)?;
    assert!(rt::test::symlink_list_has(
        &dotdot_list,
        "file.txt",
        FileKind::File
    ));
    assert!(rt::test::symlink_list_has(
        &dotdot_list,
        "subdir",
        FileKind::Dir
    ));
    assert!(!rt::test::symlink_list_has(
        &dotdot_list,
        "to_sub",
        FileKind::Symlink
    ));
    assert_eq!(
        rt::sys::fs::stat(&rt::text(&[&root, &"/to_sub/../file.txt"]))
            .map_err(rt::OneOf2::A)?
            .inode,
        rt::sys::fs::stat(&rt::text(&[&root, &"/real/file.txt"]))
            .map_err(rt::OneOf2::A)?
            .inode
    );
    rt::sys::fs::write(
        &rt::text(&[&root, &"/to_sub/../via_dotdot.txt"]),
        &"ok".as_bytes().to_vec(),
    )
    .map_err(rt::OneOf2::A)?;
    assert_eq!(
        &*rt::sys::fs::read_text(&rt::text(&[&root, &"/real/via_dotdot.txt"]))?,
        "ok"
    );
    assert!(!rt::sys::fs::exists(&rt::text(&[&root, &"/via_dotdot.txt"])).map_err(rt::OneOf2::A)?);
    rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/to_sub/../mk_dotdot/deep"]))
        .map_err(rt::OneOf2::A)?;
    assert!(matches!(
        rt::sys::fs::stat(&rt::text(&[&root, &"/real/mk_dotdot/deep"]))
            .map_err(rt::OneOf2::A)?
            .kind,
        FileKind::Dir
    ));
    assert!(!rt::sys::fs::exists(&rt::text(&[&root, &"/mk_dotdot"])).map_err(rt::OneOf2::A)?);
    rt::sys::fs::symlink("file.txt", &rt::text(&[&root, &"/to_sub/../sym_dotdot"]))
        .map_err(rt::OneOf2::A)?;
    assert_eq!(
        &*rt::sys::fs::read_link(&rt::text(&[&root, &"/to_sub/../sym_dotdot"]))
            .map_err(rt::OneOf2::A)?,
        "file.txt"
    );
    assert_eq!(
        &*rt::sys::fs::read_text(&rt::text(&[&root, &"/to_sub/../sym_dotdot"]))?,
        "right"
    );
    rt::sys::fs::rename(
        &rt::text(&[&root, &"/to_sub/../via_dotdot.txt"]),
        &rt::text(&[&root, &"/to_sub/../moved_dotdot.txt"]),
    )
    .map_err(rt::OneOf2::A)?;
    assert!(
        !rt::sys::fs::exists(&rt::text(&[&root, &"/real/via_dotdot.txt"]))
            .map_err(rt::OneOf2::A)?
            && rt::sys::fs::read_text(&rt::text(&[&root, &"/real/moved_dotdot.txt"]))? == "ok"
    );
    rt::sys::fs::remove(&rt::text(&[&root, &"/to_sub/../moved_dotdot.txt"]))
        .map_err(rt::OneOf2::A)?;
    assert!(
        !rt::sys::fs::exists(&rt::text(&[&root, &"/real/moved_dotdot.txt"]))
            .map_err(rt::OneOf2::A)?
    );
    assert_eq!(
        &*rt::sys::fs::read_text(&rt::text(&[&root, &"/file.txt"]))?,
        "wrong"
    );
    // 3. Intermediate symlinks across all ops, keeping final-symlink follow vs no-follow semantics.
    // 3. Intermediate symlinks across all ops, keeping final-symlink follow vs no-follow semantics.
    rt::sys::fs::write(
        &rt::text(&[&root, &"/link/written.txt"]),
        &"hello".as_bytes().to_vec(),
    )
    .map_err(rt::OneOf2::A)?;
    assert_eq!(
        &*rt::sys::fs::read_text(&rt::text(&[&root, &"/real/written.txt"]))?,
        "hello"
    );
    let mut into: Bytes = Bytes::new();
    rt::sys::fs::read_into(&rt::text(&[&root, &"/link/written.txt"]), &mut into)
        .map_err(rt::OneOf2::A)?;
    assert_eq!(&*bytes_to_str(&into).map_err(rt::OneOf2::B)?, "hello");
    rt::sys::fs::create_dir(&rt::text(&[&root, &"/link/created_dir"])).map_err(rt::OneOf2::A)?;
    assert!(matches!(
        rt::sys::fs::stat(&rt::text(&[&root, &"/real/created_dir"]))
            .map_err(rt::OneOf2::A)?
            .kind,
        FileKind::Dir
    ));
    rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/link/nested/a/b"])).map_err(rt::OneOf2::A)?;
    assert!(rt::test::symlink_list_has(
        &rt::sys::fs::list(&rt::text(&[&root, &"/link/nested/a"])).map_err(rt::OneOf2::A)?,
        "b",
        FileKind::Dir
    ));
    rt::sys::fs::symlink("written.txt", &rt::text(&[&root, &"/link/sub_link"]))
        .map_err(rt::OneOf2::A)?;
    assert!(matches!(
        rt::sys::fs::lstat(&rt::text(&[&root, &"/link"]))
            .map_err(rt::OneOf2::A)?
            .kind,
        FileKind::Symlink
    ));
    assert!(matches!(
        rt::sys::fs::lstat(&rt::text(&[&root, &"/link/"]))
            .map_err(rt::OneOf2::A)?
            .kind,
        FileKind::Dir
    ));
    assert!(matches!(
        rt::sys::fs::lstat(&rt::text(&[&root, &"/link/written.txt"]))
            .map_err(rt::OneOf2::A)?
            .kind,
        FileKind::File
    ));
    assert!(matches!(
        rt::sys::fs::lstat(&rt::text(&[&root, &"/link/sub_link"]))
            .map_err(rt::OneOf2::A)?
            .kind,
        FileKind::Symlink
    ));
    assert!(matches!(
        rt::sys::fs::stat_follow_os(&rt::OsPath::from_str(&rt::text(&[
            &root,
            &"/link/sub_link"
        ])))
        .map_err(rt::OneOf2::A)?
        .kind,
        FileKind::File
    ));
    assert_eq!(
        &*rt::sys::fs::read_text(&rt::text(&[&root, &"/link/sub_link"]))?,
        "hello"
    );
    assert_eq!(
        &*rt::sys::fs::read_link(&rt::text(&[&root, &"/link/sub_link"])).map_err(rt::OneOf2::A)?,
        "written.txt"
    );
    assert!(
        rt::sys::fs::exists(&rt::text(&[&root, &"/link/written.txt"])).map_err(rt::OneOf2::A)?
            && !rt::sys::fs::exists(&rt::text(&[&root, &"/link/no_such"]))
                .map_err(rt::OneOf2::A)?
    );
    rt::sys::fs::rename(
        &rt::text(&[&root, &"/link/sub_link"]),
        &rt::text(&[&root, &"/link/sub_link2"]),
    )
    .map_err(rt::OneOf2::A)?;
    assert!(
        !rt::sys::fs::exists(&rt::text(&[&root, &"/real/sub_link"])).map_err(rt::OneOf2::A)?
            && rt::sys::fs::read_link(&rt::text(&[&root, &"/real/sub_link2"]))
                .map_err(rt::OneOf2::A)?
                == "written.txt"
    );
    rt::sys::fs::remove(&rt::text(&[&root, &"/link/sub_link2"])).map_err(rt::OneOf2::A)?;
    assert!(
        !rt::sys::fs::exists(&rt::text(&[&root, &"/real/sub_link2"])).map_err(rt::OneOf2::A)?
            && rt::sys::fs::read_text(&rt::text(&[&root, &"/real/written.txt"]))? == "hello"
    );
    let mut fd_buf: Bytes = Bytes::new();
    {
        let fd: Fd = rt::sys::fs::open(
            &rt::text(&[&root, &"/link/written.txt"]),
            OpenHow::ReadWriteNoFollow,
        )
        .map_err(rt::OneOf2::A)?;
        let _fd_guard = Scoped::new(fd, rt::sys::close_quiet);
        let _ = rt::sys::fs::read_at(fd, 0, 16, &mut fd_buf).map_err(rt::OneOf2::A)?;
    }
    assert_eq!(&*bytes_to_str(&fd_buf).map_err(rt::OneOf2::B)?, "hello");
    // 4. Relative symlink target resolves relative to symlink parent dir, not CWD or root.
    // 4. Relative symlink target resolves relative to symlink parent dir, not CWD or root.
    rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/c"])).map_err(rt::OneOf2::A)?;
    rt::sys::fs::write(
        &rt::text(&[&root, &"/c/tag.txt"]),
        &"wrong_root".as_bytes().to_vec(),
    )
    .map_err(rt::OneOf2::A)?;
    rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/pkg/c"])).map_err(rt::OneOf2::A)?;
    rt::sys::fs::write(
        &rt::text(&[&root, &"/pkg/c/tag.txt"]),
        &"right_sibling".as_bytes().to_vec(),
    )
    .map_err(rt::OneOf2::A)?;
    rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/pkg/b"])).map_err(rt::OneOf2::A)?;
    rt::sys::fs::symlink("../c", &rt::text(&[&root, &"/pkg/b/rel"])).map_err(rt::OneOf2::A)?;
    assert_eq!(
        &*rt::sys::fs::read_text(&rt::text(&[&root, &"/pkg/b/rel/tag.txt"]))?,
        "right_sibling"
    );
    assert!(rt::test::symlink_list_has(
        &rt::sys::fs::list(&rt::text(&[&root, &"/pkg/b/rel"])).map_err(rt::OneOf2::A)?,
        "tag.txt",
        FileKind::File
    ));
    // 5. Multi-hop symlink chains.
    // 5. Multi-hop symlink chains.
    rt::sys::fs::symlink("link", &rt::text(&[&root, &"/chain1"])).map_err(rt::OneOf2::A)?;
    rt::sys::fs::symlink("chain1", &rt::text(&[&root, &"/chain2"])).map_err(rt::OneOf2::A)?;
    assert_eq!(
        &*rt::sys::fs::read_text(&rt::text(&[&root, &"/chain2/file.txt"]))?,
        "right"
    );
    assert!(rt::test::symlink_list_has(
        &rt::sys::fs::list(&rt::text(&[&root, &"/chain2"])).map_err(rt::OneOf2::A)?,
        "file.txt",
        FileKind::File
    ));
    // 6. Dangling symlink: lstat/read_link/exists/remove succeed; follow & intermediate ops fail NotFound.
    // 6. Dangling symlink: lstat/read_link/exists/remove succeed; follow & intermediate ops fail NotFound.
    rt::sys::fs::symlink("no_such_target", &rt::text(&[&root, &"/dangling"]))
        .map_err(rt::OneOf2::A)?;
    assert!(matches!(
        rt::sys::fs::lstat(&rt::text(&[&root, &"/dangling"]))
            .map_err(rt::OneOf2::A)?
            .kind,
        FileKind::Symlink
    ));
    assert_eq!(
        &*rt::sys::fs::read_link(&rt::text(&[&root, &"/dangling"])).map_err(rt::OneOf2::A)?,
        "no_such_target"
    );
    assert!(rt::sys::fs::exists(&rt::text(&[&root, &"/dangling"])).map_err(rt::OneOf2::A)?);
    assert!(
        rt::test::symlink_err_kind(&'try_2: {
            let _ = match rt::sys::fs::read(&rt::text(&[&root, &"/dangling"])) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };

            Ok(())
        }) == Some(IoKind::NotFound)
    );
    assert!(
        rt::test::symlink_err_kind(&'try_4: {
            let _ = match rt::sys::fs::list(&rt::text(&[&root, &"/dangling"])) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };

            Ok(())
        }) == Some(IoKind::NotFound)
    );
    assert!(
        rt::test::symlink_err_kind(&'try_6: {
            let _ = match rt::sys::fs::stat_follow_os(&rt::OsPath::from_str(&rt::text(&[
                &root,
                &"/dangling",
            ]))) {
                Ok(v) => v,
                Err(e) => break 'try_6 Err(e),
            };

            Ok(())
        }) == Some(IoKind::NotFound)
    );
    assert!(
        rt::test::symlink_err_kind(&'try_8: {
            let _ = match rt::sys::fs::read(&rt::text(&[&root, &"/dangling/child"])) {
                Ok(v) => v,
                Err(e) => break 'try_8 Err(e),
            };

            Ok(())
        }) == Some(IoKind::NotFound)
    );
    assert!(
        rt::test::symlink_err_kind(&'try_10: {
            let _ = match rt::sys::fs::list(&rt::text(&[&root, &"/dangling/child"])) {
                Ok(v) => v,
                Err(e) => break 'try_10 Err(e),
            };

            Ok(())
        }) == Some(IoKind::NotFound)
    );
    assert!(
        rt::test::symlink_err_kind(&'try_12: {
            let _ = match rt::sys::fs::stat(&rt::text(&[&root, &"/dangling/child"])) {
                Ok(v) => v,
                Err(e) => break 'try_12 Err(e),
            };

            Ok(())
        }) == Some(IoKind::NotFound)
    );
    assert!(
        rt::test::symlink_err_kind(&rt::sys::fs::write(
            &rt::text(&[&root, &"/dangling/child"]),
            &vec![1]
        )) == Some(IoKind::NotFound)
    );
    assert!(
        rt::test::symlink_err_kind(&rt::sys::fs::create_dir(&rt::text(&[
            &root,
            &"/dangling/child"
        ]))) == Some(IoKind::NotFound)
    );
    assert!(
        rt::test::symlink_err_kind(&rt::sys::fs::make_dir_all(&rt::text(&[
            &root,
            &"/dangling/child"
        ]))) == Some(IoKind::NotFound)
    );
    assert!(
        rt::test::symlink_err_kind(&rt::sys::fs::symlink(
            "x",
            &rt::text(&[&root, &"/dangling/child"])
        )) == Some(IoKind::NotFound)
    );
    rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/dangling"])).map_err(rt::OneOf2::A)?;
    assert!(!rt::sys::fs::exists(&rt::text(&[&root, &"/no_such_target"])).map_err(rt::OneOf2::A)?);
    rt::sys::fs::remove(&rt::text(&[&root, &"/dangling"])).map_err(rt::OneOf2::A)?;
    assert!(!rt::sys::fs::exists(&rt::text(&[&root, &"/dangling"])).map_err(rt::OneOf2::A)?);
    // 7. File symlink: read follows; list and intermediate traversal fail NotDir.
    // 7. File symlink: read follows; list and intermediate traversal fail NotDir.
    rt::sys::fs::symlink("real/file.txt", &rt::text(&[&root, &"/file_link"]))
        .map_err(rt::OneOf2::A)?;
    assert_eq!(
        &*rt::sys::fs::read_text(&rt::text(&[&root, &"/file_link"]))?,
        "right"
    );
    assert!(
        rt::test::symlink_err_kind(&'try_14: {
            let _ = match rt::sys::fs::list(&rt::text(&[&root, &"/file_link"])) {
                Ok(v) => v,
                Err(e) => break 'try_14 Err(e),
            };

            Ok(())
        }) == Some(IoKind::NotDir)
    );
    assert!(
        rt::test::symlink_err_kind(&'try_16: {
            let _ = match rt::sys::fs::read(&rt::text(&[&root, &"/file_link/child"])) {
                Ok(v) => v,
                Err(e) => break 'try_16 Err(e),
            };

            Ok(())
        }) == Some(IoKind::NotDir)
    );
    assert!(
        rt::test::symlink_err_kind(&'try_18: {
            let _ = match rt::sys::fs::list(&rt::text(&[&root, &"/file_link/child"])) {
                Ok(v) => v,
                Err(e) => break 'try_18 Err(e),
            };

            Ok(())
        }) == Some(IoKind::NotDir)
    );
    assert!(
        rt::test::symlink_err_kind(&'try_20: {
            let _ = match rt::sys::fs::stat(&rt::text(&[&root, &"/file_link/child"])) {
                Ok(v) => v,
                Err(e) => break 'try_20 Err(e),
            };

            Ok(())
        }) == Some(IoKind::NotDir)
    );
    assert!(
        rt::test::symlink_err_kind(&rt::sys::fs::write(
            &rt::text(&[&root, &"/file_link/child"]),
            &vec![1]
        )) == Some(IoKind::NotDir)
    );
    assert!(
        rt::test::symlink_err_kind(&rt::sys::fs::create_dir(&rt::text(&[
            &root,
            &"/file_link/child"
        ]))) == Some(IoKind::NotDir)
    );
    assert!(
        rt::test::symlink_err_kind(&rt::sys::fs::make_dir_all(&rt::text(&[
            &root,
            &"/file_link/child"
        ]))) == Some(IoKind::NotDir)
    );
    assert!(
        rt::test::symlink_err_kind(&'try_22: {
            let _ = match rt::sys::fs::read_link(&rt::text(&[&root, &"/file_link/child"])) {
                Ok(v) => v,
                Err(e) => break 'try_22 Err(e),
            };

            Ok(())
        }) == Some(IoKind::NotDir)
    );
    assert!(
        rt::test::symlink_err_kind(&rt::sys::fs::remove(&rt::text(&[
            &root,
            &"/file_link/child"
        ]))) == Some(IoKind::NotDir)
    );
    assert!(
        rt::test::symlink_err_kind(&rt::sys::fs::symlink(
            "x",
            &rt::text(&[&root, &"/file_link/child"])
        )) == Some(IoKind::NotDir)
    );
    Ok(())
}

// std/test/memfs_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn symlink_err_kind(r: &Result<(), IoError>) -> Option<IoKind> {
    match r {
        Ok(()) => None,
        Err(IoError { kind, .. }) => Some(*kind),
    }
}

// std/test/memfs_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn symlink_list_has(entries: &Vec<DirEntry>, name: &str, kind: FileKind) -> bool {
    for e in entries.iter() {
        if e.name == *name && e.kind == kind {
            return true;
        }
    }
    false
}

// std/test/memfs_tests.blood
#[cfg(test)]
/// Parity suite for terminal `.` / `..` and trailing-slash symlink targets across MemFs, SimFs,
/// and SystemFs:
/// - `file/.` requires a directory (`NotDir`), never deleting or truncating `file`, and `d/.`
///   never removes `d`.
/// - Terminal `.` / `..` on destructive and entry-creating ops (`remove_tree("link/..")`,
///   `remove("link/..")`, `rename`, `exchange`, `create_dir`, `symlink`, `link_os`) never delete,
///   move, or overwrite `/victim` or `d`.
/// - Symlink targets ending in `/` or `/.` (e.g. `link -> missing/`, `link -> file/.`) fail on
///   `open` with `Truncate`/`Create` without creating `missing` or truncating `file`.
#[cfg(test)]
pub(crate) fn verify_dot_leaf_and_trailing_target_parity(root: &str) -> Result<(), IoError> {
    rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/victim/sub"]))?;
    rt::sys::fs::write(&rt::text(&[&root, &"/victim/keep"]), &vec![1, 2])?;
    rt::sys::fs::write(&rt::text(&[&root, &"/file"]), &vec![1, 2, 3])?;
    rt::sys::fs::create_dir(&rt::text(&[&root, &"/d"]))?;
    rt::sys::fs::symlink("victim/sub", &rt::text(&[&root, &"/link"]))?;
    rt::sys::fs::symlink("missing/", &rt::text(&[&root, &"/link_missing_slash"]))?;
    rt::sys::fs::symlink("missing/.", &rt::text(&[&root, &"/link_missing_dot"]))?;
    rt::sys::fs::symlink("file/", &rt::text(&[&root, &"/link_file_slash"]))?;
    rt::sys::fs::symlink("file/.", &rt::text(&[&root, &"/link_file_dot"]))?;
    // Trailing `.` requires an existing directory and follows preceding symlink.
    // Trailing `.` requires an existing directory and follows preceding symlink.
    assert!(
        rt::test::symlink_err_kind(&rt::sys::fs::remove(&rt::text(&[&root, &"/file/."])))
            == Some(IoKind::NotDir)
    );
    assert!(
        rt::test::symlink_err_kind(&rt::sys::fs::remove(&rt::text(&[&root, &"/d/."])))
            == Some(IoKind::Invalid)
    );
    assert!(
        rt::test::symlink_err_kind(&rt::sys::fs::remove(&rt::text(&[&root, &"/link/."])))
            == Some(IoKind::Invalid)
    );
    assert!(
        rt::test::symlink_err_kind(&'try_2: {
            let fd = match rt::sys::fs::open(&rt::text(&[&root, &"/file/."]), OpenHow::Truncate) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            match rt::sys::fs::close(fd) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            }
            Ok(())
        }) == Some(IoKind::NotDir)
    );
    assert!(
        rt::test::symlink_err_kind(&'try_4: {
            let fd = match rt::sys::fs::open(&rt::text(&[&root, &"/file/."]), OpenHow::Read) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            match rt::sys::fs::close(fd) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            }
            Ok(())
        }) == Some(IoKind::NotDir)
    );
    assert!(
        rt::test::symlink_err_kind(&'try_6: {
            let _ = match rt::sys::fs::read(&rt::text(&[&root, &"/file/."])) {
                Ok(v) => v,
                Err(e) => break 'try_6 Err(e),
            };

            Ok(())
        }) == Some(IoKind::NotDir)
    );
    assert!(
        rt::test::symlink_err_kind(&'try_8: {
            let _ = match rt::sys::fs::stat(&rt::text(&[&root, &"/file/."])) {
                Ok(v) => v,
                Err(e) => break 'try_8 Err(e),
            };

            Ok(())
        }) == Some(IoKind::NotDir)
    );
    assert!(
        rt::test::symlink_err_kind(&rt::sys::fs::write(
            &rt::text(&[&root, &"/file/."]),
            &vec![9]
        ))
        .is_some()
    );
    assert!(matches!(
        rt::sys::fs::stat(&rt::text(&[&root, &"/link/."]))?.kind,
        FileKind::Dir
    ));
    assert!(!rt::sys::fs::exists(&rt::text(&[&root, &"/file/."]))?);
    assert!(rt::sys::fs::read(&rt::text(&[&root, &"/file"]))? == vec![1, 2, 3]);
    assert!(matches!(
        rt::sys::fs::stat(&rt::text(&[&root, &"/d"]))?.kind,
        FileKind::Dir
    ));
    assert!(matches!(
        rt::sys::fs::stat(&rt::text(&[&root, &"/victim/sub"]))?.kind,
        FileKind::Dir
    ));
    // Terminal `.` / `..` never delete/move/overwrite `victim` or `d`.
    // Terminal `.` / `..` never delete/move/overwrite `victim` or `d`.
    assert!(
        rt::test::symlink_err_kind(&rt::sys::fs::remove_tree(&rt::text(&[&root, &"/link/.."])))
            == Some(IoKind::Invalid)
    );
    assert!(
        rt::test::symlink_err_kind(&rt::sys::fs::remove_tree(&rt::text(&[&root, &"/d/."])))
            == Some(IoKind::Invalid)
    );
    assert!(
        rt::test::symlink_err_kind(&rt::sys::fs::remove_tree(&rt::text(&[&root, &"/file/."])))
            == Some(IoKind::Invalid)
    );
    assert!(
        rt::test::symlink_err_kind(&rt::sys::fs::remove(&rt::text(&[&root, &"/link/.."])))
            .is_some()
    );
    assert!(
        rt::test::symlink_err_kind(&rt::sys::fs::rename(
            &rt::text(&[&root, &"/link/.."]),
            &rt::text(&[&root, &"/moved_victim"])
        ))
        .is_some()
    );
    assert!(
        rt::test::symlink_err_kind(&rt::sys::fs::rename(
            &rt::text(&[&root, &"/d/."]),
            &rt::text(&[&root, &"/moved_d"])
        ))
        .is_some()
    );
    assert!(
        rt::test::symlink_err_kind(&rt::sys::fs::rename(
            &rt::text(&[&root, &"/file"]),
            &rt::text(&[&root, &"/d/."])
        ))
        .is_some()
    );
    assert!(
        rt::test::symlink_err_kind(&rt::sys::fs::exchange(
            &rt::text(&[&root, &"/link/.."]),
            &rt::text(&[&root, &"/d"])
        ))
        .is_some()
    );
    assert!(
        rt::test::symlink_err_kind(&rt::sys::fs::create_dir(&rt::text(&[&root, &"/d/."])))
            == Some(IoKind::Exists)
    );
    assert!(
        rt::test::symlink_err_kind(&rt::sys::fs::create_dir(&rt::text(&[&root, &"/link/.."])))
            == Some(IoKind::Exists)
    );
    assert!(
        rt::test::symlink_err_kind(&rt::sys::fs::create_dir(&rt::text(&[&root, &"/missing/."])))
            == Some(IoKind::NotFound)
    );
    assert!(
        rt::test::symlink_err_kind(&rt::sys::fs::symlink("t", &rt::text(&[&root, &"/d/."])))
            == Some(IoKind::Exists)
    );
    assert!(
        rt::test::symlink_err_kind(&rt::sys::fs::symlink("t", &rt::text(&[&root, &"/link/.."])))
            == Some(IoKind::Exists)
    );
    assert!(
        rt::test::symlink_err_kind(&rt::sys::fs::symlink(
            "t",
            &rt::text(&[&root, &"/missing/."])
        )) == Some(IoKind::NotFound)
    );
    assert!(
        rt::test::symlink_err_kind(&rt::sys::fs::link_os(
            &rt::OsPath::from_str(&rt::text(&[&root, &"/file"])),
            &rt::OsPath::from_str(&rt::text(&[&root, &"/d/."]))
        )) == Some(IoKind::Exists)
    );
    assert!(
        rt::test::symlink_err_kind(&rt::sys::fs::link_os(
            &rt::OsPath::from_str(&rt::text(&[&root, &"/file"])),
            &rt::OsPath::from_str(&rt::text(&[&root, &"/link/.."]))
        )) == Some(IoKind::Exists)
    );
    assert!(rt::sys::fs::read(&rt::text(&[&root, &"/victim/keep"]))? == vec![1, 2]);
    assert!(rt::sys::fs::read(&rt::text(&[&root, &"/file"]))? == vec![1, 2, 3]);
    assert!(matches!(
        rt::sys::fs::stat(&rt::text(&[&root, &"/d"]))?.kind,
        FileKind::Dir
    ));
    assert!(
        !rt::sys::fs::exists(&rt::text(&[&root, &"/moved_victim"]))?
            && !rt::sys::fs::exists(&rt::text(&[&root, &"/moved_d"]))?
    );
    // Symlink targets ending in `/` or `/.` refuse open Create/Truncate
    // without creating or truncating.
    // Symlink targets ending in `/` or `/.` refuse open Create/Truncate
    // without creating or truncating.
    assert!(
        rt::test::symlink_err_kind(&'try_9: {
            let fd = match rt::sys::fs::open(
                &rt::text(&[&root, &"/link_missing_slash"]),
                OpenHow::Truncate,
            ) {
                Ok(v) => v,
                Err(e) => break 'try_9 Err(e),
            };
            match rt::sys::fs::close(fd) {
                Ok(v) => v,
                Err(e) => break 'try_9 Err(e),
            }
            Ok(())
        })
        .is_some()
    );
    assert!(
        rt::test::symlink_err_kind(&'try_10: {
            let fd = match rt::sys::fs::open(
                &rt::text(&[&root, &"/link_missing_slash"]),
                OpenHow::ReadWriteCreate,
            ) {
                Ok(v) => v,
                Err(e) => break 'try_10 Err(e),
            };
            match rt::sys::fs::close(fd) {
                Ok(v) => v,
                Err(e) => break 'try_10 Err(e),
            }
            Ok(())
        })
        .is_some()
    );
    assert!(
        rt::test::symlink_err_kind(&'try_12: {
            let fd = match rt::sys::fs::open(
                &rt::text(&[&root, &"/link_missing_dot"]),
                OpenHow::Truncate,
            ) {
                Ok(v) => v,
                Err(e) => break 'try_12 Err(e),
            };
            match rt::sys::fs::close(fd) {
                Ok(v) => v,
                Err(e) => break 'try_12 Err(e),
            }
            Ok(())
        }) == Some(IoKind::NotFound)
    );
    assert!(
        rt::test::symlink_err_kind(&'try_13: {
            let fd = match rt::sys::fs::open(
                &rt::text(&[&root, &"/link_file_slash"]),
                OpenHow::Truncate,
            ) {
                Ok(v) => v,
                Err(e) => break 'try_13 Err(e),
            };
            match rt::sys::fs::close(fd) {
                Ok(v) => v,
                Err(e) => break 'try_13 Err(e),
            }
            Ok(())
        })
        .is_some()
    );
    assert!(
        rt::test::symlink_err_kind(&'try_15: {
            let fd = match rt::sys::fs::open(
                &rt::text(&[&root, &"/link_file_dot"]),
                OpenHow::Truncate,
            ) {
                Ok(v) => v,
                Err(e) => break 'try_15 Err(e),
            };
            match rt::sys::fs::close(fd) {
                Ok(v) => v,
                Err(e) => break 'try_15 Err(e),
            }
            Ok(())
        }) == Some(IoKind::NotDir)
    );
    assert!(
        rt::test::symlink_err_kind(&'try_16: {
            let fd = match rt::sys::fs::open(&rt::text(&[&root, &"/missing/"]), OpenHow::Truncate) {
                Ok(v) => v,
                Err(e) => break 'try_16 Err(e),
            };
            match rt::sys::fs::close(fd) {
                Ok(v) => v,
                Err(e) => break 'try_16 Err(e),
            }
            Ok(())
        })
        .is_some()
    );
    assert!(
        rt::test::symlink_err_kind(&rt::sys::fs::write(
            &rt::text(&[&root, &"/missing/"]),
            &vec![1]
        ))
        .is_some()
    );
    assert!(
        rt::test::symlink_err_kind(&rt::sys::fs::write(
            &rt::text(&[&root, &"/missing/."]),
            &vec![1]
        ))
        .is_some()
    );
    assert!(!rt::sys::fs::exists(&rt::text(&[&root, &"/missing"]))?);
    assert!(rt::sys::fs::read(&rt::text(&[&root, &"/file"]))? == vec![1, 2, 3]);
    Ok(())
}

// std/test/temp_dir.blood
/// Runs `body` on a fresh temporary directory under the resolved temp root, removing it
/// immediately via `TempDir.close_quiet` on return or `fail` (ignoring cleanup errors), and
/// returns `body`'s result or forwards `E`. Under `blood test`, the runner's per-test temporary
/// root (`0700` on POSIX; inherited parent directory ACLs on Windows) also reclaims the directory
/// if `body` aborts via a failed `assert` or trap.
#[inline]
#[cfg(test)]
pub fn with_temp_dir<E, T>(
    prefix: &str,
    body: impl FnOnce(&str) -> Result<T, E>,
) -> Result<T, rt::OneOf2<E, IoError>> {
    let d: TempDir = rt::TempDir::with_prefix(prefix).map_err(rt::OneOf2::B)?;
    let mut d_scope = Scoped::new(d, rt::TempDir::close_quiet);
    let d = &mut *d_scope;
    Ok(body(&rt::TempDir::path(d)).map_err(rt::OneOf2::A)?)
}

// std/test/temp_dir.blood
/// Runs `body` on a fresh temporary directory under `base`, removing it immediately via
/// `TempDir.close_quiet` on return or `fail` (ignoring cleanup errors), and returns `body`'s
/// result or forwards `E`. `base` must already exist; a test provides `std.sys.MemFs` to keep it
/// in memory. Because a failed `assert` or runtime trap bypasses `defer`, a directory under a
/// custom `base` outside the test runner's temporary root ([[tmp_root]]) is only removed on
/// structured return or `fail`.
#[inline]
#[cfg(test)]
pub fn with_temp_dir_in<E, T>(
    base: &str,
    prefix: &str,
    body: impl FnOnce(&str) -> Result<T, E>,
) -> Result<T, rt::OneOf2<E, IoError>> {
    let d: TempDir = rt::TempDir::new_in(base, prefix).map_err(rt::OneOf2::B)?;
    let mut d_scope = Scoped::new(d, rt::TempDir::close_quiet);
    let d = &mut *d_scope;
    Ok(body(&rt::TempDir::path(d)).map_err(rt::OneOf2::A)?)
}

// std/test/trap_tests.blood
#[cfg(test)]
/// Spawns a child held open on `hold_pipe` and passes `-1` as `read_fd` to
/// `collect_child_report`, returning `0` only if it fails with `EBADF` and already reaped the
/// child (`waitpid(WNOHANG)` returns `ECHILD`).
#[cfg(test)]
pub(crate) fn check_reap_on_ebadf() -> Result<i32, Errno> {
    let mut hold: PipePair = PipePair {
        read: -1,
        write: -1,
    };
    let _ = rt::raw::test::trap_child::pipe(&mut hold)?;
    let pid: i32 = rt::raw::test::trap_child::fork()?;
    if pid == 0 {
        let _ = rt::raw::test::trap_child::alarm(5);
        rt::os::close_quiet(rt::os::from_raw(hold.write));
        let hold_r: Fd = rt::os::from_raw(hold.read);
        let mut sink: Bytes = Bytes::with_capacity(1);
        let _ = rt::bytes::bytes_::read_from_fd(&mut sink, hold_r, 1);
        rt::os::close_quiet(hold_r);
        rt::raw::sys::proc_sys::_exit(0);
    }
    rt::os::close_quiet(rt::os::from_raw(hold.read));
    let hold_w: Fd = rt::os::from_raw(hold.write);
    let _hold_w_guard = Scoped::new(hold_w, rt::os::close_quiet);
    let read_code: i32 = match 'try_1: {
        let _ = match rt::test::collect_child_report(-1, pid) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(0)
    } {
        Ok(v) => v,
        Err(Errno { code }) => code,
    };
    if read_code != libc::EBADF {
        return Ok(20);
    }
    let mut st: SpawnStatus = SpawnStatus { value: 0 };
    let wait_code: i32 = match 'try_2: {
        let _ = match rt::raw::test::trap_child::wait(pid, &mut st, rt::sys::WNOHANG) {
            Ok(v) => v,
            Err(e) => break 'try_2 Err(e),
        };
        Ok(0)
    } {
        Ok(v) => v,
        Err(Errno { code }) => code,
    };
    if wait_code != libc::ECHILD {
        return Ok(21);
    }
    Ok(0)
}

// std/test/trap_tests.blood
#[cfg(test)]
/// Spawns a child held open on `hold_pipe` and passes a non-blocking empty stderr pipe to
/// `collect_child_report`, returning `0` only if the helper returns `EAGAIN`, closes the read
/// end, and stops/reaps the child (`waitpid(WNOHANG)` returns `ECHILD`). Runs inside a forked
/// single-threaded process so the closed-fd check cannot race with concurrent test threads.
#[cfg(test)]
pub(crate) fn check_reap_on_nonblock_eagain() -> Result<i32, Errno> {
    let mut hold: PipePair = PipePair {
        read: -1,
        write: -1,
    };
    let _ = rt::raw::test::trap_child::pipe(&mut hold)?;
    let mut errp: PipePair = PipePair {
        read: -1,
        write: -1,
    };
    let _ = rt::raw::test::trap_child::pipe(&mut errp)?;
    let flags: i32 = rt::raw::os::libc::fcntl(errp.read, rt::os::F_GETFL, 0)?;
    let _ = rt::raw::os::libc::fcntl(errp.read, rt::os::F_SETFL, flags | rt::os::O_NONBLOCK)?;
    let pid: i32 = rt::raw::test::trap_child::fork()?;
    if pid == 0 {
        let _ = rt::raw::test::trap_child::alarm(5);
        rt::os::close_quiet(rt::os::from_raw(hold.write));
        rt::os::close_quiet(rt::os::from_raw(errp.read));
        let hold_r: Fd = rt::os::from_raw(hold.read);
        let mut sink: Bytes = Bytes::with_capacity(1);
        let _ = rt::bytes::bytes_::read_from_fd(&mut sink, hold_r, 1);
        rt::os::close_quiet(hold_r);
        rt::os::close_quiet(rt::os::from_raw(errp.write));
        rt::raw::sys::proc_sys::_exit(0);
    }
    rt::os::close_quiet(rt::os::from_raw(hold.read));
    rt::os::close_quiet(rt::os::from_raw(errp.write));
    let hold_w: Fd = rt::os::from_raw(hold.write);
    let _hold_w_guard = Scoped::new(hold_w, rt::os::close_quiet);
    let read_code: i32 = match 'try_1: {
        let _ = match rt::test::collect_child_report(errp.read, pid) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(0)
    } {
        Ok(v) => v,
        Err(Errno { code }) => code,
    };
    if read_code != libc::EAGAIN {
        return Ok(10);
    }
    let fd_code: i32 = match 'try_2: {
        let _ = match rt::raw::os::libc::fcntl(errp.read, rt::os::F_GETFL, 0) {
            Ok(v) => v,
            Err(e) => break 'try_2 Err(e),
        };
        Ok(0)
    } {
        Ok(v) => v,
        Err(Errno { code }) => code,
    };
    if fd_code != libc::EBADF {
        return Ok(11);
    }
    let mut st: SpawnStatus = SpawnStatus { value: 0 };
    let wait_code: i32 = match 'try_3: {
        let _ = match rt::raw::test::trap_child::wait(pid, &mut st, rt::sys::WNOHANG) {
            Ok(v) => v,
            Err(e) => break 'try_3 Err(e),
        };
        Ok(0)
    } {
        Ok(v) => v,
        Err(Errno { code }) => code,
    };
    if wait_code != libc::ECHILD {
        return Ok(12);
    }
    Ok(0)
}

// std/memdb_layer_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn kv_stamped_put(rows: &mut Map<Str, u64>, k: &str) -> u64 {
    let stamp = rt::kv_prefix::tag();
    rows.insert(rt::owned(&k), stamp);
    stamp
}

// std/memdb_layer_tests.blood
#[cfg(test)]
#[inline]
#[cfg(test)]
pub(crate) fn kv_apply(x: u64, f: impl FnOnce(u64) -> u64) -> u64 {
    f(x)
}

// std/memdb_layer_tests.blood
#[cfg(test)]
#[inline]
#[cfg(test)]
pub(crate) fn kv_with_mut(acc: &mut u64, f: impl FnOnce(&mut u64) -> u64) -> u64 {
    f(acc)
}

// std/test/fs_contract.blood
/// `root` joined with `leaf`: `""` is a virtual filesystem's root, and an absolute host path
/// keeps one separator.
#[cfg(test)]
pub(crate) fn fs_contract_at(root: &str, leaf: &str) -> Str {
    let mut p: Str = if root.is_empty() {
        Str::lit("/")
    } else {
        rt::owned(&root)
    };
    if !p.is_empty() && p.as_bytes()[p.len() - 1] != b'/' {
        p.push_str("/");
    }
    p.push_str(leaf);
    p
}

// std/test/fs_contract.blood
/// A fresh directory named `leaf` under `root`, so each contract sees only its own entries.
#[cfg(test)]
pub(crate) fn fs_contract_dir(root: &str, leaf: &str) -> Result<Str, IoError> {
    let dir: Str = rt::test::fs_contract_at(root, leaf);
    rt::sys::fs::make_dir_all(&dir)?;
    Ok(dir)
}

// std/test/fs_contract.blood
#[cfg(test)]
pub(crate) fn fs_contract_copy_err(from: &str, to: &str) -> Option<IoError> {
    match 'try_1: {
        let _ = match rt::sys::fs::copy_file(from, to) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(None)
    } {
        Ok(v) => v,
        Err(e) => Some(e),
    }
}

// std/test/fs_contract.blood
#[cfg(test)]
pub(crate) fn fs_contract_copy_opts_err(
    from: &str,
    to: &str,
    opts: CopyOptions,
) -> Option<IoError> {
    match 'try_1: {
        let _ = match rt::sys::fs::copy_file_with(from, to, opts) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(None)
    } {
        Ok(v) => v,
        Err(e) => Some(e),
    }
}

// std/test/fs_contract.blood
/// An `IoError` of `kind` naming `path`, or `None` when the operation succeeded.
#[cfg(test)]
pub(crate) fn fs_contract_err(kind: IoKind, path: &str, got: &Option<IoError>) -> bool {
    match got {
        Some(e) => e.kind == kind && e.path == *path,
        None => false,
    }
}

// std/test/fs_contract.blood
/// `err` carries `EBADF`.
#[cfg(test)]
pub(crate) fn fs_contract_ebadf(got: &Option<IoError>) -> bool {
    match got {
        Some(IoError {
            kind: IoKind::Other(code),
            ..
        }) => *code == libc::EBADF,
        Some(_) => false,
        None => false,
    }
}

// std/test/fs_contract.blood
/// `err.kind` is `kind`.
#[cfg(test)]
pub(crate) fn fs_contract_kind(kind: IoKind, got: &Option<IoError>) -> bool {
    match got {
        Some(e) => e.kind == kind,
        None => false,
    }
}

// std/test/host_helpers.blood
/// Standard standalone Windows LLVM `clang.exe` paths probed before Visual Studio installs when
/// neither `BLOOD_CC` nor `PATH` names `clang.exe`.
#[cfg(test)]
pub const WIN_LLVM_CLANG_FALLBACKS: [&str; 2] = [
    "C:\\Program Files\\LLVM\\bin\\clang.exe",
    "C:\\Program Files (x86)\\LLVM\\bin\\clang.exe",
];

// std/test/host_helpers.blood
/// Standard Visual Studio LLVM roots (VS 2026 installs under major version `18`, with `2026` and
/// `2022` across editions, plus `(x86)` `BuildTools`). Keep aligned with `WINDOWS_VS_LLVM_ROOTS`
/// in `compiler/drive_core/toolchain/win_lld.blood` (`std` cannot import `blood.drive_core`).
#[cfg(test)]
pub const WIN_VS_LLVM_ROOTS: [&str; 18] = [
    "C:\\Program Files\\Microsoft Visual Studio\\18\\BuildTools\\VC\\Tools\\Llvm",
    "C:\\Program Files\\Microsoft Visual Studio\\18\\Community\\VC\\Tools\\Llvm",
    "C:\\Program Files\\Microsoft Visual Studio\\18\\Professional\\VC\\Tools\\Llvm",
    "C:\\Program Files\\Microsoft Visual Studio\\18\\Enterprise\\VC\\Tools\\Llvm",
    "C:\\Program Files\\Microsoft Visual Studio\\18\\Insiders\\VC\\Tools\\Llvm",
    "C:\\Program Files (x86)\\Microsoft Visual Studio\\18\\BuildTools\\VC\\Tools\\Llvm",
    "C:\\Program Files\\Microsoft Visual Studio\\2026\\BuildTools\\VC\\Tools\\Llvm",
    "C:\\Program Files\\Microsoft Visual Studio\\2026\\Community\\VC\\Tools\\Llvm",
    "C:\\Program Files\\Microsoft Visual Studio\\2026\\Professional\\VC\\Tools\\Llvm",
    "C:\\Program Files\\Microsoft Visual Studio\\2026\\Enterprise\\VC\\Tools\\Llvm",
    "C:\\Program Files\\Microsoft Visual Studio\\2026\\Insiders\\VC\\Tools\\Llvm",
    "C:\\Program Files (x86)\\Microsoft Visual Studio\\2026\\BuildTools\\VC\\Tools\\Llvm",
    "C:\\Program Files\\Microsoft Visual Studio\\2022\\BuildTools\\VC\\Tools\\Llvm",
    "C:\\Program Files\\Microsoft Visual Studio\\2022\\Community\\VC\\Tools\\Llvm",
    "C:\\Program Files\\Microsoft Visual Studio\\2022\\Professional\\VC\\Tools\\Llvm",
    "C:\\Program Files\\Microsoft Visual Studio\\2022\\Enterprise\\VC\\Tools\\Llvm",
    "C:\\Program Files\\Microsoft Visual Studio\\2022\\Insiders\\VC\\Tools\\Llvm",
    "C:\\Program Files (x86)\\Microsoft Visual Studio\\2022\\BuildTools\\VC\\Tools\\Llvm",
];

// std/test/host_helpers.blood
/// Whether `path` exists as a non-directory entry (file or symlink).
#[cfg(test)]
pub(crate) fn host_file_exists(path: &str) -> bool {
    match 'try_1: {
        let st: Stat = match rt::sys::fs::stat(path) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(!matches!(st.kind, FileKind::Dir))
    } {
        Ok(v) => v,
        Err(IoError { .. }) => false,
    }
}

// std/test/memfs_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn parity_copy_err(from: &str, to: &str, opts: CopyOptions) -> Option<IoError> {
    match 'try_1: {
        let _ = match rt::sys::fs::copy_file_with(from, to, opts) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(None)
    } {
        Ok(v) => v,
        Err(e) => Some(e),
    }
}

// std/test/memfs_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn parity_io_err(got: &Option<IoError>, want_kind: IoKind, want_path: &str) -> bool {
    matches!(got, Some(e) if e.kind == want_kind && e.path == *want_path)
}

// std/test/memfs_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn parity_is_ebadf(got: &Option<IoError>) -> bool {
    matches!(got, Some(IoError { kind: IoKind::Other(code), .. }) if *code == libc::EBADF)
}

// std/test/memfs_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn parity_lock_err(fd: Fd, how: FlockMode) -> Option<IoError> {
    match 'try_1: {
        match rt::sys::fs::lock(fd, how) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(None)
    } {
        Ok(v) => v,
        Err(e) => Some(e),
    }
}
