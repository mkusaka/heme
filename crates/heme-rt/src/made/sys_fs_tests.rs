//! Translated from `std.sys.fs_tests`.
pub use crate::made::types::*;
use crate::sys::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys/fs_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn count_tmp_entries(dir: &str) -> Result<u64, IoError> {
    let entries: Vec<DirEntry> = rt::sys::fs::list(dir)?;
    let mut n: u64 = 0;
    for e in entries.iter() {
        if e.name.contains(".heme-tmp-") {
            n = n + 1;
        }
    }
    Ok(n)
}

// std/sys/fs_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn write_atomic_err(path: &str, data: &[u8]) -> Option<IoError> {
    match 'try_1: {
        match rt::sys::fs::write_atomic(path, data) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(None)
    } {
        Ok(v) => v,
        Err(e) => Some(e),
    }
}

// std/sys/fs_tests.blood
#[cfg(test)]
/// Asserts `result` failed with `std.os.EINVAL`.
#[cfg(test)]
pub(crate) fn assert_errno_inval(result: Result<(), Errno>) {
    let Err(err) = result else {
        assert!(false);
        return;
    };
    assert_eq!(err.code, libc::EINVAL);
}

// std/sys/fs_tests.blood
#[cfg(test)]
/// Validates the parsed leaf of `raw` under `flavor` using the shared single-leaf guard.
#[cfg(test)]
pub(crate) fn sibling_leaf_ok_in(flavor: PathFlavor, raw: &str) -> Result<(), Errno> {
    let os_p = rt::OsPath::from_str(raw);
    let Some(leaf) = os_p.file_name_in(flavor) else {
        return Err(Errno { code: libc::EINVAL });
    };
    rt::os::validate_single_leaf_bytes_in(matches!(flavor, PathFlavor::Windows), leaf)
}

// std/sys/fs_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn fault_cfg(
    exists_left: u64,
    fail_write: bool,
    fail_close: bool,
    fail_rename: bool,
) -> AtomicFaultCfg {
    AtomicFaultCfg {
        exists_left,
        fail_write,
        fail_sync: false,
        fail_close,
        fail_rename,
        fail_sync_dir: false,
        open_new_calls: 0,
        close_calls: 0,
        remove_calls: 0,
        rename_calls: 0,
        rename_before_close: false,
        sync_calls: 0,
        sync_dir_calls: 0,
        last_sync_stable: false,
    }
}

// std/sys/fs_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn is_uniform_payload(bytes: &Vec<u8>, want_len: u64) -> bool {
    if bytes.len() as u64 != want_len || want_len == 0 {
        return false;
    }
    let tag: u8 = bytes[0];
    if tag != 0xA1 && tag != 0xB2 && tag != 0xC3 && tag != 0xD4 {
        return false;
    }
    for i in 1u64..want_len {
        if bytes[i as usize] != tag {
            return false;
        }
    }
    true
}

// std/sys/fs_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn copy_err(from: &str, to: &str) -> Option<IoError> {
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

// std/sys/fs_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn same_bytes(a: &Vec<u8>, b: &Vec<u8>) -> bool {
    if a.len() != b.len() {
        return false;
    }
    for i in 0..a.len() as u64 {
        if a[i as usize] != b[i as usize] {
            return false;
        }
    }
    true
}

// std/sys/fs_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn encode_reparse_target(tag: u32, use_print: bool, target: &str) -> Option<Str> {
    let base: u64 = if tag == rt::sys::WIN_REPARSE_TAG_SYMLINK {
        20
    } else {
        16
    };
    let wide: Vec<u16> = rt::sys::utf8_to_utf16_nul(target);
    let units: u64 = wide.len() as u64 - 1;
    let byte_len: u64 = units * 2;
    let total: u64 = base + byte_len;
    let mut buf: Bytes = vec![0; total as usize];
    {
        let s = &mut buf[..total as usize];
        store_u32_le(s, 0, tag);
        let len_off: u64 = if use_print { 14 } else { 10 };
        s[len_off as usize] = (byte_len & 255) as u8;
        s[(len_off + 1) as usize] = ((byte_len >> 8u64) & 255) as u8;
        for i in 0u64..units {
            s[(base + (i * 2)) as usize] = (wide[i as usize] & 255) as u8;
            s[(base + (i * 2) + 1) as usize] = (wide[i as usize] >> 8u16) as u8;
        }
    }
    rt::sys::win_decode_reparse_target(&buf, total)
}

// std/sys/fs_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn win_join_utf8(base: &str, rel: &str) -> Result<Str, Utf16Invalid> {
    let base_w: Vec<u16> = rt::sys::utf8_to_utf16_nul(base);
    let got: Vec<u16> = rt::sys::win_join_wide_path(&base_w, rel);
    assert!(!got.is_empty() && got[got.len() - 1] == 0);
    rt::sys::utf16_to_utf8(&got)
}

// std/sys/fs_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn pack_dir_zero_alloc(src: &[u8], filled: u64, dst: &mut [u8]) -> u64 {
    let _budget = AllocBudget::new(0);
    rt::sys::win_pack_dir_info(src, filled, dst)
}

// std/sys/fs_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn write_durable_err(path: &str, data: &[u8], mode: SyncMode) -> Option<IoError> {
    match 'try_1: {
        match rt::sys::fs::write_durable(path, data, mode) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(None)
    } {
        Ok(v) => v,
        Err(e) => Some(e),
    }
}

// std/sys/fs_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn read_exact_err(fd: Fd, at: u64, len: u64) -> Option<IoError> {
    match 'try_1: {
        let _ = match rt::sys::fs::read_exact_at(fd, at, len) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(None)
    } {
        Ok(v) => v,
        Err(e) => Some(e),
    }
}

// std/sys/fs_tests.blood
#[cfg(test)]
/// Whether another open descriptor cannot take an exclusive lock on `path` right now: the call
/// opens and closes its own descriptor, unlocking first only when it accidentally won.
#[cfg(test)]
pub(crate) fn second_lock_blocked(path: &str) -> Result<bool, IoError> {
    let opened: Result<Fd, IoError> = match 'try_1: {
        Ok(Ok(
            match rt::sys::fs::open(path, OpenHow::ReadWriteCreate) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            },
        ))
    } {
        Ok(v) => v,
        Err(e) => Err(e.clone()),
    };
    let fd: Fd = match opened {
        Ok(value) => value,
        Err(error) => return Err(error),
    };
    let blocked: bool = match 'try_2: {
        match rt::sys::fs::lock(fd, FlockMode::ExclusiveNonBlocking) {
            Ok(v) => v,
            Err(e) => break 'try_2 Err(e),
        };
        Ok(false)
    } {
        Ok(v) => v,
        Err(IoError {
            kind: IoKind::WouldBlock,
            ..
        }) => true,
        Err(e) => {
            rt::sys::fs::close_quiet(fd);
            return Err(e);
        }
    };
    match 'try_3: {
        match rt::sys::fs::close(fd) {
            Ok(v) => v,
            Err(e) => break 'try_3 Err(e),
        };
        Ok(Ok(blocked))
    } {
        Ok(v) => v,
        Err(e) => Err(e),
    }
}

// std/sys/fs_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn read_regular_bounded_err(path: &str, max_bytes: u64) -> Option<IoError> {
    match 'try_1: {
        let _ = match rt::sys::fs::read_regular_bounded(path, max_bytes) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(None)
    } {
        Ok(v) => v,
        Err(e) => Some(e),
    }
}

// std/sys/fs_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn is_eloop_io(err: &IoError) -> bool {
    match err.kind {
        IoKind::Other(code) => code == libc::ELOOP,
        _ => false,
    }
}

// std/sys/fs_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn read_regular_bounded_nofollow_err(path: &str, max_bytes: u64) -> Option<IoError> {
    match 'try_1: {
        let _ = match rt::sys::fs::read_regular_bounded_nofollow(path, max_bytes) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(None)
    } {
        Ok(v) => v,
        Err(e) => Some(e),
    }
}

// std/sys/fs_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn atomic_fault_cfg_with(
    fail_sync: bool,
    fail_close: bool,
    fail_rename: bool,
    fail_sync_dir: bool,
) -> AtomicFaultCfg {
    let mut cfg: AtomicFaultCfg = rt::sys::fs_tests::fault_cfg(0, false, fail_close, fail_rename);
    cfg.fail_sync = fail_sync;
    cfg.fail_sync_dir = fail_sync_dir;
    cfg
}

// std/sys/fs_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn stage_and_commit_durable(
    target: &str,
    bytes: &[u8],
    mode: SyncMode,
) -> Result<(OsPath, Option<IoError>), IoError> {
    let af: AtomicFile = rt::AtomicFile::create(target, 420)?;
    let tmp: OsPath = rt::AtomicFile::temp_path(&af);
    let write_err: Option<IoError> = match 'try_1: {
        match rt::AtomicFile::write_all(&af, bytes) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(None)
    } {
        Ok(v) => v,
        Err(e) => Some(e.clone()),
    };
    if let Some(e) = &write_err {
        rt::AtomicFile::abort(af);
        return Err(e.clone());
    }
    let err: Option<IoError> = match 'try_2: {
        match rt::AtomicFile::commit_durable(af, mode) {
            Ok(v) => v,
            Err(e) => break 'try_2 Err(e),
        };
        Ok(None)
    } {
        Ok(v) => v,
        Err(e) => Some(e),
    };
    Ok((tmp, err))
}

// std/sys/fs_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn stage_and_commit_durable_staged(
    target: &str,
    bytes: &[u8],
    mode: SyncMode,
) -> Result<(OsPath, Option<AtomicCommitError>), IoError> {
    let af: AtomicFile = rt::AtomicFile::create(target, 420)?;
    let tmp: OsPath = rt::AtomicFile::temp_path(&af);
    let write_err: Option<IoError> = match 'try_1: {
        match rt::AtomicFile::write_all(&af, bytes) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(None)
    } {
        Ok(v) => v,
        Err(e) => Some(e.clone()),
    };
    if let Some(e) = &write_err {
        rt::AtomicFile::abort(af);
        return Err(e.clone());
    }
    let err: Option<AtomicCommitError> = match 'try_2: {
        match rt::AtomicFile::commit_durable_staged(af, mode) {
            Ok(v) => v,
            Err(e) => break 'try_2 Err(e),
        };
        Ok(None)
    } {
        Ok(v) => v,
        Err(e) => Some(e),
    };
    Ok((tmp, err))
}

// std/sys/fs_tests.blood
#[cfg(test)]
#[cfg(test)]
pub fn set_mode_kind(fd: Fd, mode: u32) -> Option<IoKind> {
    match 'try_1: {
        match rt::sys::set_file_mode(fd, mode) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(None)
    } {
        Ok(v) => v,
        Err(IoError { kind, .. }) => Some(kind),
    }
}

// std/sys/fs_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn win_rename_at_code(raw_dir: i32, old_name: &str, new_name: &str) -> i32 {
    let ob: Vec<u8> = old_name.as_bytes().to_vec();
    let nb: Vec<u8> = new_name.as_bytes().to_vec();
    match 'try_1: {
        match rt::rt::win_rename_at_noreplace(raw_dir, &ob, &nb) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(0)
    } {
        Ok(v) => v,
        Err(Errno { code }) => code,
    }
}

// std/sys/fs_tests.blood
#[cfg(test)]
#[cfg(test)]
pub fn resolve_err_is(path: &str, want: IoKind) -> bool {
    match 'try_1: {
        let _ = match rt::sys::fs::resolve(path) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(false)
    } {
        Ok(v) => v,
        Err(IoError {
            kind,
            path: err_path,
        }) => kind == want && err_path == *path,
    }
}

// std/sys/fs_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn assert_lock_closed_once() {
    let c: (u64, u64, u64, u64) = rt::growing_read_ctrl::counts();
    assert!(c.0 == 1 && c.1 == 1 && c.2 == 0 && c.3 == 1);
}

// std/sys/fs_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn lock_probe_state(kind: FileKind, fail_stat_fd: Option<IoKind>) -> GrowingReadState {
    GrowingReadState {
        kind,
        stat_len: 0,
        chunk_count: 0,
        fail_stat_fd,
        fail_read: None,
        last_open_how: None,
        open_calls: 0,
        stat_fd_calls: 0,
        read_some_calls: 0,
        close_calls: 0,
    }
}

// std/sys/fs_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn with_lock_err(path: &str) -> (Option<IoError>, bool) {
    let mut ran: bool = false;
    let err: Option<IoError> = match 'try_1: {
        let _ = match rt::sys::fs::with_lock(
            path,
            FlockMode::Exclusive,
            || -> Result<_, std::convert::Infallible> {
                ran = true;
                Ok(true)
            },
        ) {
            Ok(v) => v,
            Err(e) => {
                break 'try_1 Err(match e {
                    rt::OneOf2::A(e) => match e {},
                    rt::OneOf2::B(e) => e,
                });
            }
        };
        Ok(None)
    } {
        Ok(v) => v,
        Err(e) => Some(e),
    };
    (err, ran)
}

// std/sys/fs_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn lock_file_err(path: &str) -> i32 {
    match 'try_1: {
        let fd: Fd = match rt::os::lock_file(path) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        rt::os::close_quiet(fd);
        Ok(0)
    } {
        Ok(v) => v,
        Err(Errno { code }) => code,
    }
}

// std/sys/fs_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn read_some_max_err_kind(fd: Fd, into: &mut Bytes, max_bytes: u64) -> Option<IoKind> {
    match 'try_1: {
        let _ = match rt::sys::fs::read_some_max(fd, into, max_bytes) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(None)
    } {
        Ok(v) => v,
        Err(IoError { kind, .. }) => Some(kind),
    }
}

// std/sys/fs_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn check_virtual_read_some_max() -> Result<bool, IoError> {
    rt::sys::fs::write("/cap.txt", &"0123456789".as_bytes().to_vec())?;
    let ok1: bool = {
        let fd: Fd = rt::sys::fs::open("/cap.txt", OpenHow::Read)?;
        let _fd_guard = Scoped::new(fd, rt::sys::close_quiet);
        let mut buf: Bytes = Bytes::new();
        rt::push_bytes(&mut buf, "p:".as_bytes());
        let n0: u64 = rt::sys::fs::read_some_max(fd, &mut buf, 0)?;
        let c0: bool = n0 == 0 && &buf == b"p:";
        let n1: u64 = rt::sys::fs::read_some_max(fd, &mut buf, 4)?;
        let c1: bool = n1 == 4 && &buf == b"p:0123";
        let n2: u64 = rt::sys::fs::read_some_max(fd, &mut buf, 3)?;
        let c2: bool = n2 == 3 && &buf == b"p:0123456";
        let n3: u64 = rt::sys::fs::read_some_max(fd, &mut buf, u64::MAX)?;
        let c3: bool = n3 == 3 && &buf == b"p:0123456789";
        let n4: u64 = rt::sys::fs::read_some_max(fd, &mut buf, 10)?;
        let c4: bool = n4 == 0 && &buf == b"p:0123456789";
        c0 && c1 && c2 && c3 && c4
    };
    // Larger than READ_SPARE: reads one READ_SPARE chunk then the exact tail.
    // Larger than READ_SPARE: reads one READ_SPARE chunk then the exact tail.
    let big: Vec<u8> = vec![0x5A; (rt::sys::READ_SPARE + 10) as usize];
    rt::sys::fs::write("/big.bin", &big)?;
    let ok2: bool = {
        let bfd: Fd = rt::sys::fs::open("/big.bin", OpenHow::Read)?;
        let _bfd_guard = Scoped::new(bfd, rt::sys::close_quiet);
        let mut bbuf: Bytes = Bytes::new();
        let b1: u64 = rt::sys::fs::read_some_max(bfd, &mut bbuf, u64::MAX)?;
        let b2: u64 = rt::sys::fs::read_some_max(bfd, &mut bbuf, u64::MAX)?;
        let b3: u64 = rt::sys::fs::read_some_max(bfd, &mut bbuf, 8)?;
        b1 == rt::sys::READ_SPARE
            && b2 == 10
            && b3 == 0
            && bbuf.len() as u64 == rt::sys::READ_SPARE + 10
    };
    // Write-only descriptor fails Invalid for max_bytes > 0 without altering `into`.
    // Write-only descriptor fails Invalid for max_bytes > 0 without altering `into`.
    let ok3: bool = {
        let wfd: Fd = rt::sys::fs::open("/wo.bin", OpenHow::Truncate)?;
        let _wfd_guard = Scoped::new(wfd, rt::sys::close_quiet);
        let mut keep: Bytes = Bytes::new();
        rt::push_bytes(&mut keep, "keep".as_bytes());
        let wn: u64 = rt::sys::fs::read_some_max(wfd, &mut keep, 0)?;
        let wc0: bool = wn == 0 && &keep == b"keep";
        let wc1: bool =
            rt::sys::fs_tests::read_some_max_err_kind(wfd, &mut keep, 4) == Some(IoKind::Invalid);
        wc0 && wc1 && &keep == b"keep"
    };
    Ok(ok1 && ok2 && ok3)
}

// std/sys/fs_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn exchange_err_kind(from: &str, to: &str) -> Option<IoKind> {
    match 'try_1: {
        match rt::sys::fs::exchange(from, to) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(None)
    } {
        Ok(v) => v,
        Err(IoError { kind, .. }) => Some(kind),
    }
}

// std/sys/fs_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn exchange_is_unsupported(kind: IoKind) -> bool {
    kind == rt::sys::io_of(libc::ENOTSUP, "").kind
        || kind == rt::sys::io_of(libc::ENOSYS, "").kind
        || kind == IoKind::Invalid
}

// std/sys/fs_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn check_virtual_exchange() -> Result<bool, rt::OneOf2<IoError, Malformed>> {
    // 1. Regular file <-> regular file: contents, inodes, and pinned open fd follow original inode.
    // 1. Regular file <-> regular file: contents, inodes, and pinned open fd follow original inode.
    rt::sys::fs::write("/a.txt", &"alpha".as_bytes().to_vec()).map_err(rt::OneOf2::A)?;
    rt::sys::fs::write("/b.txt", &"beta-long".as_bytes().to_vec()).map_err(rt::OneOf2::A)?;
    let ino_a: u64 = rt::sys::fs::stat("/a.txt").map_err(rt::OneOf2::A)?.inode;
    let ino_b: u64 = rt::sys::fs::stat("/b.txt").map_err(rt::OneOf2::A)?.inode;
    let open_ok: bool = {
        let fd_a: Fd = rt::sys::fs::open("/a.txt", OpenHow::ReadWrite).map_err(rt::OneOf2::A)?;
        let _fd_a_guard = Scoped::new(fd_a, rt::sys::close_quiet);
        rt::sys::fs::exchange("/a.txt", "/b.txt").map_err(rt::OneOf2::A)?;
        let r1: bool = rt::sys::fs::read_text("/a.txt")? == "beta-long"
            && rt::sys::fs::read_text("/b.txt")? == "alpha"
            && rt::sys::fs::stat("/a.txt").map_err(rt::OneOf2::A)?.inode == ino_b
            && rt::sys::fs::stat("/b.txt").map_err(rt::OneOf2::A)?.inode == ino_a;
        let _ = rt::sys::fs::write_at(fd_a, 0, b"ALPHA").map_err(rt::OneOf2::A)?;
        r1 && rt::sys::fs::read_text("/b.txt")? == "ALPHA"
            && rt::sys::fs::read_text("/a.txt")? == "beta-long"
    };
    let reopen_ok: bool = rt::sys::fs::read_text("/a.txt")? == "beta-long"
        && rt::sys::fs::read_text("/b.txt")? == "ALPHA";
    // 2. Cross-directory swap.
    // 2. Cross-directory swap.
    rt::sys::fs::make_dir_all("/d1").map_err(rt::OneOf2::A)?;
    rt::sys::fs::make_dir_all("/d2").map_err(rt::OneOf2::A)?;
    rt::sys::fs::write("/d1/x", &"one".as_bytes().to_vec()).map_err(rt::OneOf2::A)?;
    rt::sys::fs::write("/d2/y", &"two".as_bytes().to_vec()).map_err(rt::OneOf2::A)?;
    rt::sys::fs::exchange("/d1/x", "/d2/y").map_err(rt::OneOf2::A)?;
    let cross_ok: bool =
        rt::sys::fs::read_text("/d1/x")? == "two" && rt::sys::fs::read_text("/d2/y")? == "one";
    // 3. File <-> directory (including nested child) and directory <-> directory.
    // 3. File <-> directory (including nested child) and directory <-> directory.
    rt::sys::fs::make_dir_all("/dir_a/sub").map_err(rt::OneOf2::A)?;
    rt::sys::fs::write("/dir_a/sub/leaf", &"inside".as_bytes().to_vec()).map_err(rt::OneOf2::A)?;
    rt::sys::fs::write("/file_b", &"plain".as_bytes().to_vec()).map_err(rt::OneOf2::A)?;
    rt::sys::fs::exchange("/dir_a", "/file_b").map_err(rt::OneOf2::A)?;
    let mix_ok: bool = matches!(
        rt::sys::fs::stat("/dir_a").map_err(rt::OneOf2::A)?.kind,
        FileKind::File
    ) && rt::sys::fs::read_text("/dir_a")? == "plain"
        && matches!(
            rt::sys::fs::stat("/file_b").map_err(rt::OneOf2::A)?.kind,
            FileKind::Dir
        )
        && rt::sys::fs::read_text("/file_b/sub/leaf")? == "inside";
    rt::sys::fs::make_dir_all("/dir_c").map_err(rt::OneOf2::A)?;
    rt::sys::fs::write("/dir_c/only", &"c".as_bytes().to_vec()).map_err(rt::OneOf2::A)?;
    rt::sys::fs::exchange("/file_b", "/dir_c").map_err(rt::OneOf2::A)?;
    let dirs_ok: bool = rt::sys::fs::read_text("/file_b/only")? == "c"
        && rt::sys::fs::read_text("/dir_c/sub/leaf")? == "inside";
    // 4. Same-path existing is a no-op; missing same-path and missing either side fail NotFound.
    // 4. Same-path existing is a no-op; missing same-path and missing either side fail NotFound.
    rt::sys::fs::exchange("/a.txt", "/a.txt").map_err(rt::OneOf2::A)?;
    let same_ok: bool = rt::sys::fs::read_text("/a.txt")? == "beta-long"
        && rt::sys::fs::stat("/a.txt").map_err(rt::OneOf2::A)?.inode == ino_b
        && rt::sys::fs_tests::exchange_err_kind("/nope", "/nope") == Some(IoKind::NotFound)
        && rt::sys::fs_tests::exchange_err_kind("/a.txt", "/nope") == Some(IoKind::NotFound)
        && rt::sys::fs_tests::exchange_err_kind("/nope", "/a.txt") == Some(IoKind::NotFound)
        && rt::sys::fs::read_text("/a.txt")? == "beta-long";
    // 5. Ancestor/descendant, root, empty, and interior NUL rejections leave tree untouched.
    // 5. Ancestor/descendant, root, empty, and interior NUL rejections leave tree untouched.
    let err_ok: bool = rt::sys::fs_tests::exchange_err_kind("/dir_c", "/dir_c/sub")
        == Some(IoKind::Invalid)
        && rt::sys::fs_tests::exchange_err_kind("/dir_c/sub", "/dir_c") == Some(IoKind::Invalid)
        && rt::sys::fs_tests::exchange_err_kind("/", "/a.txt") == Some(IoKind::Invalid)
        && rt::sys::fs_tests::exchange_err_kind("/a.txt", "/") == Some(IoKind::Invalid)
        && rt::sys::fs_tests::exchange_err_kind("", "/a.txt") == Some(IoKind::NotFound)
        && rt::sys::fs_tests::exchange_err_kind("/a.txt", "") == Some(IoKind::NotFound)
        && rt::sys::fs_tests::exchange_err_kind("/a\0x", "/b.txt") == Some(IoKind::Invalid)
        && rt::sys::fs_tests::exchange_err_kind("/a.txt", "/b\0x") == Some(IoKind::Invalid)
        && rt::sys::fs::read_text("/dir_c/sub/leaf")? == "inside"
        && rt::sys::fs::read_text("/a.txt")? == "beta-long"
        && rt::sys::fs::read_text("/b.txt")? == "ALPHA";
    Ok(open_ok && reopen_ok && cross_ok && mix_ok && dirs_ok && same_ok && err_ok)
}

// std/sys/fs_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn check_stat_nlink_lifecycle() -> Result<(), IoError> {
    rt::sys::fs::write("/source", &vec![1])?;
    rt::sys::fs::write("/target", &vec![2])?;
    let source = rt::sys::fs::open("/source", OpenHow::Read)?;
    let _source_guard = Scoped::new(source, rt::sys::close_quiet);
    let target = rt::sys::fs::open("/target", OpenHow::Read)?;
    let _target_guard = Scoped::new(target, rt::sys::close_quiet);
    let original = rt::sys::fs::stat_fd(source)?;
    let displaced = rt::sys::fs::stat_fd(target)?;
    assert_eq!(original.nlink, 1);
    assert_eq!(displaced.nlink, 1);
    assert!(original.file_id() != displaced.file_id());
    rt::sys::fs::link_os(
        &rt::OsPath::from_str("/source"),
        &rt::OsPath::from_str("/alias"),
    )?;
    assert_eq!(rt::sys::fs::stat("/source")?.nlink, 2);
    assert_eq!(rt::sys::fs::stat("/alias")?.nlink, 2);
    assert_eq!(rt::sys::fs::stat_fd(source)?.nlink, 2);
    // Renaming one of two names for the same inode preserves both.
    // Renaming one of two names for the same inode preserves both.
    rt::sys::fs::rename("/source", "/alias")?;
    assert!(rt::sys::fs::stat("/source")?.file_id() == original.file_id());
    assert!(rt::sys::fs::stat("/alias")?.file_id() == original.file_id());
    assert_eq!(rt::sys::fs::stat_fd(source)?.nlink, 2);
    // Replacing a distinct inode leaves its open descriptor unlinked.
    // Replacing a distinct inode leaves its open descriptor unlinked.
    rt::sys::fs::rename("/alias", "/target")?;
    assert!(!rt::sys::fs::exists("/alias")?);
    assert!(rt::sys::fs::stat("/target")?.file_id() == original.file_id());
    assert_eq!(rt::sys::fs::stat("/target")?.nlink, 2);
    assert_eq!(rt::sys::fs::stat_fd(target)?.nlink, 0);
    rt::sys::fs::remove("/source")?;
    assert_eq!(rt::sys::fs::stat("/target")?.nlink, 1);
    assert_eq!(rt::sys::fs::stat_fd(source)?.nlink, 1);
    rt::sys::fs::remove("/target")?;
    assert_eq!(rt::sys::fs::stat_fd(source)?.nlink, 0);
    rt::sys::fs::write("/target", &vec![3])?;
    let fresh = rt::sys::fs::stat("/target")?;
    assert_eq!(fresh.nlink, 1);
    assert!(fresh.file_id() != original.file_id());
    assert!(fresh.file_id() != displaced.file_id());
    assert_eq!(rt::sys::fs::stat_fd(source)?.nlink, 0);
    assert_eq!(rt::sys::fs::stat_fd(target)?.nlink, 0);
    Ok(())
}

// std/sys/fs_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn openhow_err_kind(path: &str, how: OpenHow) -> Option<IoKind> {
    match 'try_1: {
        let fd: Fd = match rt::sys::fs::open(path, how) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        rt::sys::close_quiet(fd);
        Ok(None)
    } {
        Ok(v) => v,
        Err(IoError { kind, .. }) => Some(kind),
    }
}

// std/sys/fs_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn is_read_refusal_kind(kind: IoKind) -> bool {
    match kind {
        IoKind::Invalid => true,
        IoKind::Other(code) => code == libc::EBADF,
        _ => false,
    }
}

// std/sys/fs_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn check_virtual_symlink_parity() -> Result<(), IoError> {
    rt::sys::fs::write("/real.txt", &"body".as_bytes().to_vec())?;
    rt::sys::fs::symlink("/real.txt", "/live")?;
    rt::sys::fs::symlink("/gone", "/dead")?;
    assert_eq!(&*rt::sys::fs::read_link("/live")?, "/real.txt");
    assert_eq!(&*rt::sys::fs::read_link("/dead")?, "/gone");
    assert!(matches!(
        rt::sys::fs::lstat("/live")?.kind,
        FileKind::Symlink
    ));
    assert!(matches!(
        rt::sys::fs::stat_follow_os(&rt::OsPath::from_str("/live"))?.kind,
        FileKind::File
    ));
    assert!(rt::sys::fs_tests::symlink_err_code("/x", "/live") == Some(IoKind::Exists));
    assert!(rt::sys::fs_tests::symlink_err_code("/x", "/dead") == Some(IoKind::Exists));
    assert!(rt::sys::fs_tests::symlink_err_code("", "/e") == Some(IoKind::NotFound));
    assert!(rt::sys::fs_tests::symlink_err_code("/x", "") == Some(IoKind::NotFound));
    assert!(rt::sys::fs_tests::symlink_err_code("a\0b", "/n") == Some(IoKind::Invalid));
    assert!(rt::sys::fs_tests::symlink_err_code("/x", "/n\0") == Some(IoKind::Invalid));
    Ok(())
}

// std/sys/fs_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn symlink_err_code(target: &str, link: &str) -> Option<IoKind> {
    match 'try_1: {
        match rt::sys::fs::symlink(target, link) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(None)
    } {
        Ok(v) => v,
        Err(IoError { kind, .. }) => Some(kind),
    }
}

// std/sys/fs_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn set_times_err(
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

// std/sys/fs_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn set_times_fd_err(fd: Fd, atime: FileTime, mtime: FileTime) -> Option<IoError> {
    match 'try_1: {
        match rt::sys::fs::set_times_fd(fd, atime, mtime) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(None)
    } {
        Ok(v) => v,
        Err(e) => Some(e),
    }
}

// std/sys/fs_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn fs_check_blocking_entries(file: &str, lock_path: &str, dir: &str) -> i32 {
    let b0 = rt::sys::fs_tests::fs_probe_block_token();
    if !rt::rt::block_token_held(b0) {
        return 100;
    }
    match 'try_1: {
        let b_open = rt::sys::fs_tests::fs_probe_block_token();
        let fd: Fd = match rt::sys::fs::open(file, OpenHow::ReadWriteCreateTrunc) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(rt::OneOf3::B(e)),
        };
        let _fd_guard = Scoped::new(fd, rt::sys::close_quiet);
        let a_open = rt::sys::fs_tests::fs_probe_block_token();
        if !rt::sys::fs_tests::fs_block_gen_delta_ok(b_open, a_open, 4) {
            return 11;
        }
        let b_we = rt::sys::fs_tests::fs_probe_block_token();
        match rt::sys::fs::write_all(fd, b"") {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(rt::OneOf3::B(e)),
        };
        let a_we = rt::sys::fs_tests::fs_probe_block_token();
        if !rt::sys::fs_tests::fs_block_gen_delta_ok(b_we, a_we, 2) {
            return 12;
        }
        let b_wh = rt::sys::fs_tests::fs_probe_block_token();
        match rt::sys::fs::write_all(fd, b"hello") {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(rt::OneOf3::B(e)),
        };
        let a_wh = rt::sys::fs_tests::fs_probe_block_token();
        if !rt::sys::fs_tests::fs_block_gen_delta_ok(b_wh, a_wh, 4) {
            return 13;
        }
        let mut buf: Bytes = Bytes::new();
        let b_rs = rt::sys::fs_tests::fs_probe_block_token();
        let rs_n: u64 = match rt::sys::fs::read_some_max(fd, &mut buf, 0) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(rt::OneOf3::B(e)),
        };
        let a_rs = rt::sys::fs_tests::fs_probe_block_token();
        if rs_n != 0 || !rt::sys::fs_tests::fs_block_gen_delta_ok(b_rs, a_rs, 2) {
            return 14;
        }
        let b_ra = rt::sys::fs_tests::fs_probe_block_token();
        let ra_n: u64 = match rt::sys::fs::read_at(fd, 0, 5, &mut buf) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(rt::OneOf3::B(e)),
        };
        let a_ra = rt::sys::fs_tests::fs_probe_block_token();
        if ra_n != 5
            || !(&buf == b"hello")
            || !rt::sys::fs_tests::fs_block_gen_delta_ok(b_ra, a_ra, 4)
        {
            return 15;
        }
        let mut zero_buf: Bytes = Bytes::new();
        let b_ra0 = rt::sys::fs_tests::fs_probe_block_token();
        let ra0_n: u64 = match rt::sys::fs::read_at(fd, 0, 0, &mut zero_buf) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(rt::OneOf3::B(e)),
        };
        let a_ra0 = rt::sys::fs_tests::fs_probe_block_token();
        if ra0_n != 0 || !rt::sys::fs_tests::fs_block_gen_delta_ok(b_ra0, a_ra0, 2) {
            return 25;
        }
        let b_wae = rt::sys::fs_tests::fs_probe_block_token();
        let wae_n: u64 = match rt::sys::fs::write_at(fd, 5, b"") {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(rt::OneOf3::B(e)),
        };
        let a_wae = rt::sys::fs_tests::fs_probe_block_token();
        if wae_n != 0 || !rt::sys::fs_tests::fs_block_gen_delta_ok(b_wae, a_wae, 2) {
            return 16;
        }
        let b_wa = rt::sys::fs_tests::fs_probe_block_token();
        let wa_n: u64 = match rt::sys::fs::write_at(fd, 5, b"!") {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(rt::OneOf3::B(e)),
        };
        let a_wa = rt::sys::fs_tests::fs_probe_block_token();
        if wa_n != 1 || !rt::sys::fs_tests::fs_block_gen_delta_ok(b_wa, a_wa, 4) {
            return 17;
        }
        let b_nba = rt::sys::fs_tests::fs_probe_block_token();
        let nba_n: u64 = match rt::sys::write_at_non_append_fd(fd, 0, b"h") {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(rt::OneOf3::B(e)),
        };
        let a_nba = rt::sys::fs_tests::fs_probe_block_token();
        if nba_n != 1 || !rt::sys::fs_tests::fs_block_gen_delta_ok(b_nba, a_nba, 4) {
            return 40;
        }
        let b_nbe = rt::sys::fs_tests::fs_probe_block_token();
        let nbe_n: u64 = match rt::sys::write_at_non_append_fd(fd, 0, b"") {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(rt::OneOf3::B(e)),
        };
        let a_nbe = rt::sys::fs_tests::fs_probe_block_token();
        if nbe_n != 0 || !rt::sys::fs_tests::fs_block_gen_delta_ok(b_nbe, a_nbe, 2) {
            return 41;
        }
        let b_nbm = rt::sys::fs_tests::fs_probe_block_token();
        let nbm_rejected: bool = match 'try_2: {
            let _ = match rt::sys::write_at_non_append_fd(fd, rt::sys::MAX_FILE_LEN, b"x") {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(IoError { kind, path }) => matches!(kind, IoKind::Invalid) && path == "",
        };
        let a_nbm = rt::sys::fs_tests::fs_probe_block_token();
        if !nbm_rejected || !rt::sys::fs_tests::fs_block_gen_delta_ok(b_nbm, a_nbm, 2) {
            return 42;
        }
        let mut rsm_buf: Bytes = Bytes::new();
        let b_rsm = rt::sys::fs_tests::fs_probe_block_token();
        let rsm_n: u64 = match rt::sys::fs::read_some_max(fd, &mut rsm_buf, 1) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(rt::OneOf3::B(e)),
        };
        let a_rsm = rt::sys::fs_tests::fs_probe_block_token();
        if rsm_n != 1
            || !(&rsm_buf == b"!")
            || !rt::sys::fs_tests::fs_block_gen_delta_ok(b_rsm, a_rsm, 4)
        {
            return 43;
        }
        let b_wmax = rt::sys::fs_tests::fs_probe_block_token();
        let wmax_rejected: bool = match 'try_3: {
            let _ = match rt::sys::fs::write_at(fd, rt::sys::MAX_FILE_LEN, b"x") {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(IoError { kind, path }) => matches!(kind, IoKind::Invalid) && path == "",
        };
        let a_wmax = rt::sys::fs_tests::fs_probe_block_token();
        if !wmax_rejected || !rt::sys::fs_tests::fs_block_gen_delta_ok(b_wmax, a_wmax, 2) {
            return 26;
        }
        let b_sy = rt::sys::fs_tests::fs_probe_block_token();
        match rt::sys::fs::sync(fd, SyncMode::Stable) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(rt::OneOf3::B(e)),
        };
        let a_sy = rt::sys::fs_tests::fs_probe_block_token();
        if !rt::sys::fs_tests::fs_block_gen_delta_ok(b_sy, a_sy, 4) {
            return 18;
        }
        let b_ln = rt::sys::fs_tests::fs_probe_block_token();
        match rt::sys::fs::lock(fd, FlockMode::ExclusiveNonBlocking) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(rt::OneOf3::B(e)),
        };
        let a_ln = rt::sys::fs_tests::fs_probe_block_token();
        if !rt::sys::fs_tests::fs_block_gen_delta_ok(b_ln, a_ln, 2) {
            return 19;
        }
        let b_lu = rt::sys::fs_tests::fs_probe_block_token();
        match rt::sys::fs::lock(fd, FlockMode::Unlock) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(rt::OneOf3::B(e)),
        };
        let a_lu = rt::sys::fs_tests::fs_probe_block_token();
        if !rt::sys::fs_tests::fs_block_gen_delta_ok(b_lu, a_lu, 2) {
            return 20;
        }
        let b_le = rt::sys::fs_tests::fs_probe_block_token();
        match rt::sys::fs::lock(fd, FlockMode::Exclusive) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(rt::OneOf3::B(e)),
        };
        let a_le = rt::sys::fs_tests::fs_probe_block_token();
        if !rt::sys::fs_tests::fs_block_gen_delta_ok(b_le, a_le, 4) {
            return 21;
        }
        let b_lu2 = rt::sys::fs_tests::fs_probe_block_token();
        match rt::sys::fs::lock(fd, FlockMode::Unlock) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(rt::OneOf3::B(e)),
        };
        let a_lu2 = rt::sys::fs_tests::fs_probe_block_token();
        if !rt::sys::fs_tests::fs_block_gen_delta_ok(b_lu2, a_lu2, 2) {
            return 22;
        }
        let b_ls = rt::sys::fs_tests::fs_probe_block_token();
        match rt::sys::fs::lock(fd, FlockMode::Shared) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(rt::OneOf3::B(e)),
        };
        let a_ls = rt::sys::fs_tests::fs_probe_block_token();
        if !rt::sys::fs_tests::fs_block_gen_delta_ok(b_ls, a_ls, 4) {
            return 27;
        }
        let b_lsu = rt::sys::fs_tests::fs_probe_block_token();
        match rt::sys::fs::lock(fd, FlockMode::Unlock) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(rt::OneOf3::B(e)),
        };
        let a_lsu = rt::sys::fs_tests::fs_probe_block_token();
        if !rt::sys::fs_tests::fs_block_gen_delta_ok(b_lsu, a_lsu, 2) {
            return 28;
        }
        let b_lnb = rt::sys::fs_tests::fs_probe_block_token();
        match rt::sys::fs::lock(fd, FlockMode::SharedNonBlocking) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(rt::OneOf3::B(e)),
        };
        let a_lnb = rt::sys::fs_tests::fs_probe_block_token();
        if !rt::sys::fs_tests::fs_block_gen_delta_ok(b_lnb, a_lnb, 2) {
            return 29;
        }
        match rt::sys::fs::lock(fd, FlockMode::Unlock) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(rt::OneOf3::B(e)),
        }; // macOS 27 takes the shared lock for a conflict below
        let b_lrs = rt::sys::fs_tests::fs_probe_block_token();
        match rt::sys::fs::lock(fd, FlockMode::RangeShared { start: 0, len: 4 }) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(rt::OneOf3::B(e)),
        };
        let a_lrs = rt::sys::fs_tests::fs_probe_block_token();
        if !rt::sys::fs_tests::fs_block_gen_delta_ok(b_lrs, a_lrs, 2) {
            return 30;
        }
        let b_lrt = rt::sys::fs_tests::fs_probe_block_token();
        match rt::sys::fs::lock(fd, FlockMode::RangeTestExclusive { start: 0, len: 4 }) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(rt::OneOf3::B(e)),
        };
        let a_lrt = rt::sys::fs_tests::fs_probe_block_token();
        if !rt::sys::fs_tests::fs_block_gen_delta_ok(b_lrt, a_lrt, 2) {
            return 31;
        }
        let b_lre = rt::sys::fs_tests::fs_probe_block_token();
        match rt::sys::fs::lock(fd, FlockMode::RangeExclusive { start: 0, len: 4 }) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(rt::OneOf3::B(e)),
        };
        let a_lre = rt::sys::fs_tests::fs_probe_block_token();
        if !rt::sys::fs_tests::fs_block_gen_delta_ok(b_lre, a_lre, 2) {
            return 32;
        }
        let b_lru = rt::sys::fs_tests::fs_probe_block_token();
        match rt::sys::fs::lock(fd, FlockMode::RangeUnlock { start: 0, len: 4 }) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(rt::OneOf3::B(e)),
        };
        let a_lru = rt::sys::fs_tests::fs_probe_block_token();
        if !rt::sys::fs_tests::fs_block_gen_delta_ok(b_lru, a_lru, 2) {
            return 33;
        }
        let b_rt = rt::sys::fs_tests::fs_probe_block_token();
        let rt: Str = match rt::sys::fs::read_text(file) {
            Ok(v) => v,
            Err(e) => {
                break 'try_1 Err(match e {
                    rt::OneOf2::A(e) => rt::OneOf3::B(e),
                    rt::OneOf2::B(e) => rt::OneOf3::C(e),
                });
            }
        };
        let a_rt = rt::sys::fs_tests::fs_probe_block_token();
        if rt != "hello!" || !rt::sys::fs_tests::fs_block_gen_delta_ok(b_rt, a_rt, 4) {
            return 34;
        }
        let b_lsdir = rt::sys::fs_tests::fs_probe_block_token();
        let ents: Vec<DirEntry> = match rt::sys::fs::list(dir) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(rt::OneOf3::B(e)),
        };
        let a_lsdir = rt::sys::fs_tests::fs_probe_block_token();
        if ents.is_empty() || !rt::sys::fs_tests::fs_block_gen_delta_ok(b_lsdir, a_lsdir, 4) {
            return 35;
        }
        let b_tr = rt::sys::fs_tests::fs_probe_block_token();
        match rt::sys::fs::truncate(fd, 6) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(rt::OneOf3::B(e)),
        };
        let a_tr = rt::sys::fs_tests::fs_probe_block_token();
        if !rt::sys::fs_tests::fs_block_gen_delta_ok(b_tr, a_tr, 4) {
            return 36;
        }
        let b_lf = rt::sys::fs_tests::fs_probe_block_token();
        let lf: Fd = match rt::os::lock_file(lock_path) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(rt::OneOf3::A(e)),
        };
        let a_lf = rt::sys::fs_tests::fs_probe_block_token();
        rt::os::close_quiet(lf);
        if !rt::sys::fs_tests::fs_block_gen_delta_ok(b_lf, a_lf, 2) {
            return 23;
        }
        let b_lfb = rt::sys::fs_tests::fs_probe_block_token();
        let lfb: Fd = match rt::os::lock_file_blocking(lock_path) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(rt::OneOf3::A(e)),
        };
        let a_lfb = rt::sys::fs_tests::fs_probe_block_token();
        rt::os::close_quiet(lfb);
        if !rt::sys::fs_tests::fs_block_gen_delta_ok(b_lfb, a_lfb, 4) {
            return 24;
        }
        let b_rd = rt::sys::fs_tests::fs_probe_block_token();
        let rd: Vec<u8> = match rt::sys::fs::read(file) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(rt::OneOf3::B(e)),
        };
        let a_rd = rt::sys::fs_tests::fs_probe_block_token();
        if rd.len() != 6 || !rt::sys::fs_tests::fs_block_gen_delta_ok(b_rd, a_rd, 4) {
            return 44;
        }
        let b_ri = rt::sys::fs_tests::fs_probe_block_token();
        let mut ri_buf: Bytes = Bytes::new();
        match rt::sys::fs::read_into(file, &mut ri_buf) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(rt::OneOf3::B(e)),
        };
        let a_ri = rt::sys::fs_tests::fs_probe_block_token();
        if ri_buf.len() != 6 || !rt::sys::fs_tests::fs_block_gen_delta_ok(b_ri, a_ri, 4) {
            return 45;
        }
        let b_wr = rt::sys::fs_tests::fs_probe_block_token();
        match rt::sys::fs::write(file, &"hi".as_bytes().to_vec()) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(rt::OneOf3::B(e)),
        };
        let a_wr = rt::sys::fs_tests::fs_probe_block_token();
        if !rt::sys::fs_tests::fs_block_gen_delta_ok(b_wr, a_wr, 4) {
            return 46;
        }
        let b_ll = rt::sys::fs_tests::fs_probe_block_token();
        let _ = match rt::sys::fs::list_lossless(dir) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(rt::OneOf3::B(e)),
        };
        let a_ll = rt::sys::fs_tests::fs_probe_block_token();
        if !rt::sys::fs_tests::fs_block_gen_delta_ok(b_ll, a_ll, 4) {
            return 47;
        }
        let copy_dst: Str = rt::path::join(dir, "copy.bin");
        let b_cp = rt::sys::fs_tests::fs_probe_block_token();
        let _ = match rt::sys::fs::copy_file_with(
            file,
            &copy_dst,
            CopyOptions {
                overwrite: CopyOverwrite::Replace,
                mode: CopyMode::Preserve,
            },
        ) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(rt::OneOf3::B(e)),
        };
        let a_cp = rt::sys::fs_tests::fs_probe_block_token();
        if !rt::sys::fs_tests::fs_block_gen_delta_ok(b_cp, a_cp, 4) {
            return 48;
        }
        let b_omo = rt::sys::fs_tests::fs_probe_block_token();
        let omo_fd: Fd =
            match rt::sys::fs::open_mode_os(&rt::OsPath::from_str(file), OpenHow::Read, 420) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(rt::OneOf3::B(e)),
            };
        rt::os::close_quiet(omo_fd);
        let a_omo = rt::sys::fs_tests::fs_probe_block_token();
        if !rt::sys::fs_tests::fs_block_gen_delta_ok(b_omo, a_omo, 4) {
            return 49;
        }
        let b_rio = rt::sys::fs_tests::fs_probe_block_token();
        let mut rio_buf: Bytes = Bytes::new();
        match rt::sys::fs::read_into_os(&rt::OsPath::from_str(file), &mut rio_buf) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(rt::OneOf3::B(e)),
        };
        let a_rio = rt::sys::fs_tests::fs_probe_block_token();
        if rio_buf.len() != 2 || !rt::sys::fs_tests::fs_block_gen_delta_ok(b_rio, a_rio, 4) {
            return 50;
        }
        let os_out: Str = rt::path::join(dir, "os_out.bin");
        let b_wos = rt::sys::fs_tests::fs_probe_block_token();
        match rt::sys::fs::write_os(&rt::OsPath::from_str(&os_out), &"os".as_bytes().to_vec()) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(rt::OneOf3::B(e)),
        };
        let a_wos = rt::sys::fs_tests::fs_probe_block_token();
        if !rt::sys::fs_tests::fs_block_gen_delta_ok(b_wos, a_wos, 4) {
            return 51;
        }
        let b_sdo = rt::sys::fs_tests::fs_probe_block_token();
        match rt::sys::fs::sync_dir_os(&rt::OsPath::from_str(dir)) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(rt::OneOf3::B(e)),
        };
        let a_sdo = rt::sys::fs_tests::fs_probe_block_token();
        if !rt::sys::fs_tests::fs_block_gen_delta_ok(b_sdo, a_sdo, 4) {
            return 52;
        }
        let b_mm = rt::sys::fs_tests::fs_probe_block_token();
        let mm: ReadMap = match rt::sys::fs::mmap_ro_os(&rt::OsPath::from_str(file)) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(rt::OneOf3::B(e)),
        };
        let a_mm = rt::sys::fs_tests::fs_probe_block_token();
        let mm_len: u64 = mm.len();
        let _ = rt::ReadMap::close(mm);
        if mm_len != 2 || !rt::sys::fs_tests::fs_block_gen_delta_ok(b_mm, a_mm, 4) {
            return 53;
        }
        let nested: Str = rt::path::join(&rt::path::join(dir, "nested"), "leaf");
        let b_md = rt::sys::fs_tests::fs_probe_block_token();
        match rt::sys::fs::make_dir_all(&nested) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(rt::OneOf3::B(e)),
        };
        let a_md = rt::sys::fs_tests::fs_probe_block_token();
        if !rt::sys::fs_tests::fs_block_gen_delta_ok(b_md, a_md, 4) {
            return 54;
        }
        let nested_root: Str = rt::path::join(dir, "nested");
        let b_rm = rt::sys::fs_tests::fs_probe_block_token();
        match rt::sys::fs::remove_tree(&nested_root) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(rt::OneOf3::B(e)),
        };
        let a_rm = rt::sys::fs_tests::fs_probe_block_token();
        if !rt::sys::fs_tests::fs_block_gen_delta_ok(b_rm, a_rm, 4) {
            return 55;
        }
        let missing: Str = rt::path::join(dir, "absent-entry.bin");
        let b_omo_miss = rt::sys::fs_tests::fs_probe_block_token();
        let omo_miss: bool = match 'try_4: {
            let fd: Fd = match rt::sys::fs::open_mode_os(
                &rt::OsPath::from_str(&missing),
                OpenHow::Read,
                420,
            ) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            match rt::sys::fs::close(fd) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(IoError { kind, .. }) => matches!(kind, IoKind::NotFound),
        };
        let a_omo_miss = rt::sys::fs_tests::fs_probe_block_token();
        if !omo_miss || !rt::sys::fs_tests::fs_block_gen_delta_ok(b_omo_miss, a_omo_miss, 4) {
            return 56;
        }
        let b_rd_miss = rt::sys::fs_tests::fs_probe_block_token();
        let rd_miss: bool = match 'try_5: {
            let _ = match rt::sys::fs::read(&missing) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(IoError { kind, .. }) => matches!(kind, IoKind::NotFound),
        };
        let a_rd_miss = rt::sys::fs_tests::fs_probe_block_token();
        if !rd_miss || !rt::sys::fs_tests::fs_block_gen_delta_ok(b_rd_miss, a_rd_miss, 4) {
            return 57;
        }
        Ok(0)
    } {
        Ok(v) => v,
        Err(rt::OneOf3::B(IoError { .. })) => 1,
        Err(rt::OneOf3::A(Errno { .. })) => 2,
        Err(rt::OneOf3::C(Malformed { .. })) => 3,
    }
}

// std/sys/fs_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn fs_pipe_reader(read_raw: i32, slot_a: &Atomic<u64>, gen_a: &Atomic<u64>) -> i32 {
    let fd: Fd = rt::os::from_raw(read_raw);
    let _fd_guard = Scoped::new(fd, rt::sys::close_quiet);
    let end_1__ = 'defer_1: {
        let mut buf: Bytes = Bytes::new();
        let b = rt::sys::fs_tests::fs_probe_block_token();
        if !rt::rt::block_token_held(b) {
            break 'defer_1 100;
        }
        gen_a.store(b.gen_, rt::sync::Ordering::Release);
        slot_a.store(
            if (b.slot - 1) < rt::rt::POOL_SLOTS {
                b.slot
            } else {
                0xFFFF_FFFF_FFFF_FFFE
            },
            rt::sync::Ordering::Release,
        );
        match 'try_2: {
            let n: u64 = match rt::sys::fs::read_some(fd, &mut buf) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            if n != 2 || !(&buf == b"ok") {
                break 'defer_1 2;
            }
            let a = rt::sys::fs_tests::fs_probe_block_token();
            if !rt::rt::block_token_held(a) || a.slot != b.slot || a.gen_ < b.gen_ + 4 {
                break 'defer_1 3;
            }
            Ok(0)
        } {
            Ok(v) => v,
            Err(IoError { .. }) => 1,
        }
    };
    if slot_a.load(rt::sync::Ordering::Acquire) == 0 {
        slot_a.store(0xFFFF_FFFF_FFFF_FFFF, rt::sync::Ordering::Release);
    }
    end_1__
}

// std/sys/fs_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn fs_pipe_writer(write_raw: i32, slot_a: &Atomic<u64>, gen_a: &Atomic<u64>) -> i32 {
    let fd: Fd = rt::os::from_raw(write_raw);
    let _fd_guard = Scoped::new(fd, rt::sys::close_quiet);
    match 'try_1: {
        if !rt::sys::fs_tests::fs_wait_slot_entered_blocking(slot_a, gen_a) {
            return 11;
        }
        match rt::sys::fs::write_all(fd, b"ok") {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(0)
    } {
        Ok(v) => v,
        Err(IoError { .. }) => 12,
    }
}

// std/sys/fs_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn default_growing_state() -> GrowingReadState {
    GrowingReadState {
        kind: FileKind::File,
        stat_len: 0,
        chunk_count: 0,
        fail_stat_fd: None,
        fail_read: None,
        last_open_how: None,
        open_calls: 0,
        stat_fd_calls: 0,
        read_some_calls: 0,
        close_calls: 0,
    }
}

// std/sys/fs_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn growing_fs_unsupported(path: &str) -> IoError {
    rt::sys::io(IoKind::Invalid, path)
}

// std/sys/fs_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn fs_block_gen_delta_ok(b: BlockToken, a: BlockToken, delta: u64) -> bool {
    rt::rt::block_token_held(b)
        && rt::rt::block_token_held(a)
        && a.slot == b.slot
        && a.gen_ == b.gen_ + delta
}

// std/sys/fs_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn fs_probe_block_token() -> BlockToken {
    let tok = rt::rt::enter_blocking(rt::rt::BlockKind::Syscall);
    rt::rt::exit_blocking(tok);
    tok
}

// std/sys/fs_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn fs_wait_slot_entered_blocking(slot_a: &Atomic<u64>, gen_a: &Atomic<u64>) -> bool {
    let wf: WaitFlag = rt::WaitFlag::new();
    let mut wf_scope = Scoped::new(wf, rt::WaitFlag::close);
    let wf = &mut *wf_scope;
    let start: u64 = rt::rt::monotonic_ns();
    while slot_a.load(rt::sync::Ordering::Acquire) == 0
        && rt::rt::monotonic_ns() < start + 5_000_000_000
    {
        let _ = rt::WaitFlag::wait_timeout(wf, 500_000);
    }
    let raw_slot: u64 = slot_a.load(rt::sync::Ordering::Acquire);
    if raw_slot == 0 {
        return false;
    }
    if raw_slot == 0xFFFF_FFFF_FFFF_FFFF {
        return false;
    }
    if raw_slot == 0xFFFF_FFFF_FFFF_FFFE {
        return true;
    }
    let idx: u64 = raw_slot - 1;
    let target_gen: u64 = gen_a.load(rt::sync::Ordering::Acquire);
    let page: u64 = rt::rt::atomic_load_at::<u64>(
        rt::rt::root_at(rt::rt::ROOT_POOL_PAGE),
        rt::sync::Ordering::Acquire,
    );
    if page == 0 || idx >= rt::rt::POOL_SLOTS {
        return false;
    }
    let addr: u64 = page + rt::rt::POOL_DEQUES_OFF + idx * rt::rt::DQ_BYTES + rt::rt::DQ_BLK_GEN;
    while rt::rt::monotonic_ns() < start + 5_000_000_000 {
        let g: u64 = rt::rt::atomic_load_at::<u64>(addr, rt::sync::Ordering::Acquire);
        if (g & 1) != 0 && g > target_gen {
            return true;
        }
        let _ = rt::WaitFlag::wait_timeout(wf, 500_000);
    }
    false
}
