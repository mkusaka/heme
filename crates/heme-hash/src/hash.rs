//! `apps/bhash/hash.blood`.
use crate::*;

/// The digest algorithms `bhash` offers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Alg {
    Blake3,
    Sha256,
}

/// Streaming read buffer size: 256 KiB stays L2-resident and keeps RSS flat.
pub const READ_CHUNK: u64 = 262144;

pub(crate) const MMAP_MIN: u64 = 524288;

pub(crate) const B3_TILE_CHUNKS: u64 = 256;

pub(crate) const B3_TILE_BYTES: u64 = B3_TILE_CHUNKS * rt::hash::BLAKE3_CHUNK_LEN;

/// Minimum regular-file length before parallelizing BLAKE3 across `Tasks` workers (2 MiB = 8 tiles).
pub(crate) const B3_PAR_MIN: u64 = 8 * B3_TILE_BYTES;

/// Max 256 KiB tiles per MT BLAKE3 wave (64 MiB -> fixed 8 KiB CV buffer regardless of file size).
pub(crate) const MT_WAVE_TILES: u64 = 256;

/// Half the 64 KiB Linux pipe buffer so SHA-256 double-buffers with the upstream writer.
pub(crate) const SHA_PIPE_CHUNK: u64 = 32768;

pub(crate) const MODE_FMT_MASK: u16 = 61440;

pub(crate) const MODE_REG: u16 = 32768;

pub(crate) const MODE_DIR: u16 = 16384;

/// Execution knobs for `bhash`: `native_stdin` is true only from `main` (where `SystemStdio` owns
/// fd `0`); `parallel` enables multi-core BLAKE3 and multi-file/check dispatch when `cpus >= 2`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct RunCfg {
    pub(crate) native_stdin: bool,
    pub(crate) parallel: bool,
}

/// Where a digest comes from: standard input (`-`) or exact raw OS path bytes (no lossy UTF-8
/// replacement).
#[derive(Debug)]
pub enum Source {
    Stdin,
    File(Bytes),
}

/// A stream to hash or check: an open descriptor borrowed from its owner, or standard input.
#[derive(Clone, Copy, Debug)]
pub enum Reader {
    Fd(i32),
    Stdin,
}

pub(crate) fn is_posix_fast() -> bool {
    cfg!(target_os = "linux") || cfg!(target_os = "macos")
}

pub(crate) fn par_cpus(cfg: RunCfg) -> u64 {
    if cfg.parallel && is_posix_fast() {
        rt::os::cpu_count()
    } else {
        1
    }
}

/// Whether `path` under `base` is an independent regular file safe to hash concurrently (follows
/// symlinks via `fstatat(2)`, never `open`, so FIFOs/special files never block).
pub(crate) fn is_par_reg_file(base: &DirFd, path: &[u8]) -> bool {
    if rt::bytes::eq(path, b"-")
        || rt::bytes::eq(path, b"/dev/stdin")
        || path.starts_with(b"/dev/fd/")
        || path.starts_with(b"/proc/self/fd/")
        || path.starts_with(b"/proc/thread-self/fd/")
    {
        return false;
    }
    match 'try_1: {
        Ok((rt::sys::stat_mode(match base.fstatat_bytes(path, 0) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        }) & MODE_FMT_MASK)
            == MODE_REG)
    } {
        Ok(v) => v,
        Err(Errno { .. }) => false,
    }
}

impl Reader {
    /// Appends one read's bytes to `buf`: how many landed, `0` at end of stream.
    pub fn read(self, buf: &mut Bytes) -> Result<u64, IoError> {
        match self {
            Reader::Fd(raw) => {
                let fd: Fd = rt::os::from_raw(raw);
                rt::sys::fs::read_some(fd, buf)
            }
            Reader::Stdin => rt::sys::stdio::read_in(buf),
        }
    }
}

impl Reader {
    /// Clears `buf` and refills it up to `READ_CHUNK`; returns `true` at EOF.
    pub fn fill(self, buf: &mut Bytes) -> Result<bool, IoError> {
        buf.clear();
        while buf.len() as u64 + rt::sys::READ_SPARE <= READ_CHUNK {
            if self.read(buf)? == 0 {
                return Ok(true);
            }
        }
        Ok(false)
    }
}

/// Reads once from OS descriptor `raw` into `buf` up to `limit` without growing past `limit`.
pub(crate) fn read_raw_fd_once(
    raw: i32,
    buf: &mut Bytes,
    limit: u64,
    err_path: &str,
) -> Result<u64, IoError> {
    let fd: Fd = rt::os::from_raw(raw);
    Ok(
        match 'try_3: {
            let bfd: BorrowedFd = fd;
            let cap: u64 = buf.capacity() as u64;
            Ok(if cap > 0 && cap <= limit && (buf.len() as u64) < cap {
                match rt::bytes::bytes_::read_from_borrowed_fd(buf, bfd, 0) {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                }
            } else {
                match {
                    let max_bytes = limit - buf.len() as u64;
                    rt::bytes::bytes_::read_from_borrowed_fd_upto(buf, bfd, max_bytes)
                } {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                }
            })
        } {
            Ok(v) => v,
            Err(Errno { code }) => return Err(rt::sys::io_of(code, err_path)),
        },
    )
}

pub(crate) fn fill_raw_fd(
    raw: i32,
    buf: &mut Bytes,
    limit: u64,
    err_path: &str,
) -> Result<bool, IoError> {
    buf.clear();
    while (buf.len() as u64) < limit {
        if read_raw_fd_once(raw, buf, limit, err_path)? == 0 {
            return Ok(true);
        }
    }
    Ok(false)
}

/// BLAKE3 Merkle CV stack (`>= 2` leaves); defers one pending CV so `ROOT` runs only at finish.
#[derive(Debug)]
pub(crate) struct Blake3Tree {
    pub(crate) stack: [[u32; 8]; 54],
    pub(crate) sizes: [u64; 54],
    pub(crate) depth: u64,
    pub(crate) pending_cv: [u32; 8],
    pub(crate) pending_sz: u64,
    pub(crate) has_pending: bool,
}

pub(crate) fn b3_tree_new() -> Blake3Tree {
    Blake3Tree {
        stack: [[0u32; 8]; 54],
        sizes: [0u64; 54],
        depth: 0,
        pending_cv: [0u32; 8],
        pending_sz: 0,
        has_pending: false,
    }
}

pub(crate) fn b3_tree_merge(t: &mut Blake3Tree, cv_in: [u32; 8], sz_in: u64, is_final: bool) {
    let mut cv: [u32; 8] = cv_in;
    let mut sz: u64 = sz_in;
    while t.depth > 0 && t.sizes[(t.depth - 1) as usize] == sz && (!is_final || t.depth > 1) {
        t.depth -= 1;
        cv = rt::hash::blake3_parent_cv(t.stack[t.depth as usize], cv);
        sz = sz << 1u64;
    }
    t.stack[t.depth as usize] = cv;
    t.sizes[t.depth as usize] = sz;
    t.depth += 1;
}

pub(crate) fn b3_tree_push(t: &mut Blake3Tree, cv: [u32; 8], sz: u64) {
    if t.has_pending {
        {
            let cv_in = t.pending_cv;
            let sz_in = t.pending_sz;
            b3_tree_merge(t, cv_in, sz_in, false)
        };
    }
    t.pending_cv = cv;
    t.pending_sz = sz;
    t.has_pending = true;
}

pub(crate) fn b3_tree_push_tail(t: &mut Blake3Tree, tail: &[u8], counter_in: u64) {
    let full: u64 = tail.len() as u64 >> 10u64;
    let mut at: u64 = 0;
    let mut counter: u64 = counter_in;
    let mut bit: u64 = B3_TILE_CHUNKS >> 1u64;
    while bit > 0 {
        if (full & bit) != 0 {
            let bytes: u64 = bit << 10u64;
            b3_tree_push(
                t,
                rt::hash::blake3_subtree_cv(&tail[at as usize..(at + bytes) as usize], counter),
                bit,
            );
            at += bytes;
            counter += bit;
        }
        bit = bit >> 1u64;
    }
    if at < tail.len() as u64 {
        b3_tree_push(
            t,
            rt::hash::blake3_chunk_cv(&tail[at as usize..tail.len()], counter),
            1,
        );
    }
}

pub(crate) fn b3_tree_finish(t: &mut Blake3Tree) -> [u8; 32] {
    {
        let cv_in = t.pending_cv;
        let sz_in = t.pending_sz;
        b3_tree_merge(t, cv_in, sz_in, true)
    };
    let mut acc: [u32; 8] = t.stack[(t.depth - 1) as usize];
    let mut i: u64 = t.depth - 1;
    while i > 1 {
        i -= 1;
        acc = rt::hash::blake3_parent_cv(t.stack[i as usize], acc);
    }
    rt::hash::blake3_parent_root(t.stack[0], acc)
}

/// Hashes a contiguous byte slice in one shot.
pub(crate) fn digest_slice(alg: Alg, data: &[u8]) -> [u8; 32] {
    match alg {
        Alg::Blake3 => rt::hash::blake3(data),
        Alg::Sha256 => rt::crypto::sha256(data),
    }
}

pub(crate) fn pread_exact(raw: i32, buf: &mut Bytes, off_in: u64, want: u64) -> bool {
    buf.clear();
    let mut off: u64 = off_in;
    while (buf.len() as u64) < want {
        let got: u64 = match {
            let len = want - buf.len() as u64;
            rt::bytes::bytes_::read_at(buf, raw, off, len)
        } {
            Ok(v) => v,
            Err(Errno { .. }) => return false,
        };
        if got == 0 {
            return false;
        }
        off += got;
    }
    true
}

/// Parallel BLAKE3 over regular fd `raw` (`size >= B3_PAR_MIN`) in bounded `wave_tiles` waves via
/// positioned `read_at`, folding each wave into `Blake3Tree`. Returns `None` on short read, `Errno`,
/// or concurrent size change so the caller falls back cleanly to streaming.
pub(crate) fn try_blake3_par_fd(
    raw: i32,
    size: u64,
    cpus: u64,
    wave_tiles: u64,
    has_first: bool,
    first_cv: [u32; 8],
    tail_buf: &mut Bytes,
) -> Option<[u8; 32]> {
    let n_tiles: u64 = size / B3_TILE_BYTES;
    if n_tiles < 2 || size > rt::sys::MAX_FILE_LEN || wave_tiles == 0 {
        return None;
    }
    let start_tile: u64 = if has_first { 1 } else { 0 };
    let rem_tiles: u64 = n_tiles - start_tile;
    let wave_cap: u64 = rem_tiles.min(wave_tiles);
    let mut cvs: Vec<[u32; 8]> = vec![[0u32; 8]; wave_cap as usize];
    let mut tree: Blake3Tree = b3_tree_new();
    if has_first {
        b3_tree_push(&mut tree, first_cv, B3_TILE_CHUNKS);
    }
    let mut done: u64 = 0;
    while done < rem_tiles {
        let wave_len: u64 = wave_cap.min(rem_tiles - done);
        let wave_start: u64 = start_tile + done;
        cvs.truncate(wave_len as usize);
        let chunk_len: u64 = ((wave_len + cpus - 1) / cpus).max(1);
        let failed: Atomic<u64> = rt::Atomic::<u64>::new(0);
        rt::tasks::par_for_chunks_mut::<[u32; 8]>(&mut cvs, chunk_len, |ci, slot| {
            let base_t: u64 = wave_start + ci * chunk_len;
            let mut wbuf: Bytes = Bytes::with_capacity(B3_TILE_BYTES as usize);
            for k in 0..slot.len() as u64 {
                let t: u64 = base_t + k;
                if !pread_exact(raw, &mut wbuf, t * B3_TILE_BYTES, B3_TILE_BYTES) {
                    let _ = failed.store(1, rt::sync::Ordering::Relaxed);
                    return;
                }
                slot[k as usize] = rt::hash::blake3_subtree_cv(&wbuf, t * B3_TILE_CHUNKS);
            }
        });
        if rt::Atomic::<u64>::into_inner(failed) != 0 {
            return None;
        }
        for i in 0..wave_len {
            b3_tree_push(&mut tree, cvs[i as usize], B3_TILE_CHUNKS);
        }
        done += wave_len;
    }
    let covered: u64 = n_tiles * B3_TILE_BYTES;
    let tail_len: u64 = size - covered;
    if tail_len > 0 && !pread_exact(raw, tail_buf, covered, tail_len) {
        return None;
    }
    let fd: Fd = rt::os::from_raw(raw);
    let end_12__ = 'defer_12: {
        let cur_sz: i64 = match 'try_13: {
            Ok(rt::sys::stat_size(match fd.fstat() {
                Ok(v) => v,
                Err(e) => break 'try_13 Err(e),
            }))
        } {
            Ok(v) => v,
            Err(Errno { .. }) => break 'defer_12 None,
        };
        if cur_sz != size as i64 {
            break 'defer_12 None;
        }
        if tail_len > 0 {
            b3_tree_push_tail(&mut tree, tail_buf, n_tiles * B3_TILE_CHUNKS);
        }
        Some(b3_tree_finish(&mut tree))
    };
    {
        let _ = rt::os::into_raw(fd);
    }
    end_12__
}

/// Streams `raw` starting with any bytes already in `buf`. For pipes/FIFOs (`!is_reg`) or
/// SHA-256, feeds each `read(2)` immediately so producer and consumer overlap across the 64 KiB
/// OS pipe buffer. For regular BLAKE3 files (where `buf` holds a full `READ_CHUNK`), hashes full
/// 256 KiB subtrees through `Blake3Tree` to stay inside the 16-wide SIMD kernel.
pub(crate) fn digest_raw_stream(
    raw: i32,
    alg: Alg,
    is_reg: bool,
    buf: &mut Bytes,
    err_path: &str,
) -> Result<[u8; 32], IoError> {
    if matches!(alg, Alg::Sha256) {
        let step: u64 = if is_reg { READ_CHUNK } else { SHA_PIPE_CHUNK };
        let mut h: Sha256 = rt::Sha256::new();
        if !buf.is_empty() {
            h.update(buf);
        }
        loop {
            buf.clear();
            if read_raw_fd_once(raw, buf, step, err_path)? == 0 {
                break;
            }
            h.update(buf);
        }
        return Ok(h.finish());
    }
    if is_reg && buf.len() as u64 == B3_TILE_BYTES {
        let mut tree: Blake3Tree = b3_tree_new();
        let half_b: u64 = B3_TILE_BYTES >> 1u64;
        let half_c: u64 = B3_TILE_CHUNKS >> 1u64;
        {
            let v = &*buf;
            b3_tree_push(
                &mut tree,
                rt::hash::blake3_subtree_cv(&v[..half_b as usize], 0),
                half_c,
            );
            b3_tree_push(
                &mut tree,
                rt::hash::blake3_subtree_cv(&v[half_b as usize..B3_TILE_BYTES as usize], half_c),
                half_c,
            );
        }
        let mut chunks: u64 = B3_TILE_CHUNKS;
        loop {
            let eof: bool = fill_raw_fd(raw, buf, READ_CHUNK, err_path)?;
            let n: u64 = buf.len() as u64;
            if n == B3_TILE_BYTES {
                b3_tree_push(
                    &mut tree,
                    rt::hash::blake3_subtree_cv(buf, chunks),
                    B3_TILE_CHUNKS,
                );
                chunks += B3_TILE_CHUNKS;
            } else if n > 0 {
                b3_tree_push_tail(&mut tree, buf, chunks);
            }
            if eof {
                break;
            }
        }
        return Ok(b3_tree_finish(&mut tree));
    }
    let mut h: Blake3 = rt::Blake3::new();
    if !buf.is_empty() {
        h.update(buf);
    }
    loop {
        buf.clear();
        if read_raw_fd_once(raw, buf, READ_CHUNK, err_path)? == 0 {
            break;
        }
        h.update(buf);
    }
    Ok(h.finish())
}

pub(crate) fn cursor_at(fd: Fd, want: u64) -> bool {
    match 'try_17: {
        Ok((match fd.lseek(0, rt::os::SEEK_CUR) {
            Ok(v) => v,
            Err(e) => break 'try_17 Err(e),
        }) == want)
    } {
        Ok(v) => v,
        Err(Errno { .. }) => false,
    }
}

pub(crate) fn seek_set(fd: Fd, off: i64, err_path: &str) -> Result<(), IoError> {
    match 'try_18: {
        let _ = match fd.lseek(off, rt::os::SEEK_SET) {
            Ok(v) => v,
            Err(e) => break 'try_18 Err(e),
        };

        Ok(())
    } {
        Ok(()) => {}
        Err(Errno { code }) => return Err(rt::sys::io_of(code, err_path)),
    };
    Ok(())
}

/// Maps and SHA-256-hashes regular `fd` (`0..raw_sz`) only when its cursor equals `first_len`
/// (`0` unprobed, or `buf.len()` after a probe from offset 0). On `Some(d)`, advances `fd` to
/// `raw_sz` so shared-OFD callers see EOF; otherwise leaves `fd` untouched for streaming.
pub(crate) fn try_sha256_mapped_fd(
    fd: Fd,
    raw_sz: i64,
    first_len: u64,
    err_path: &str,
) -> Result<Option<[u8; 32]>, IoError> {
    if raw_sz <= 0 || !cursor_at(fd, first_len) {
        return Ok(None);
    }
    let map_opt: Option<ReadMap> = match 'try_19: {
        Ok(Some(match rt::os::mmap_ro_fd(fd, raw_sz as u64) {
            Ok(v) => v,
            Err(e) => break 'try_19 Err(e),
        }))
    } {
        Ok(v) => v,
        Err(Errno { .. }) => None,
    };
    let Some(m) = map_opt else {
        return Ok(None);
    };
    let d: [u8; 32] = {
        let map: ReadMap = m;
        let end_20__ = { rt::crypto::sha256(rt::ReadMap::view_of(&map)) };
        {
            let _ = rt::ReadMap::close(map);
        }
        end_20__
    };
    seek_set(fd, raw_sz, err_path)?;
    Ok(Some(d))
}

/// Hashes one stream, taking the one-shot slice path when the entire stream fits in one buffer.
pub fn digest_reader(r: Reader, alg: Alg, buf: &mut Bytes) -> Result<[u8; 32], IoError> {
    if r.fill(buf)? {
        return Ok(digest_slice(alg, buf));
    }
    match alg {
        Alg::Blake3 => {
            let mut h: Blake3 = rt::Blake3::new();
            h.update(buf);
            loop {
                let eof: bool = r.fill(buf)?;
                if !buf.is_empty() {
                    h.update(buf);
                }
                if eof {
                    break;
                }
            }
            Ok(h.finish())
        }
        Alg::Sha256 => {
            let mut h: Sha256 = rt::Sha256::new();
            h.update(buf);
            loop {
                let eof: bool = r.fill(buf)?;
                if !buf.is_empty() {
                    h.update(buf);
                }
                if eof {
                    break;
                }
            }
            Ok(h.finish())
        }
    }
}

/// Rejects directories; regular files, symlinks, and readable special files proceed.
pub fn reject_file_kind(path: &str, kind: FileKind) -> Result<(), IoError> {
    if matches!(kind, FileKind::Dir) {
        return Err(IoError {
            kind: IoKind::IsDir,
            path: rt::owned(&path),
        });
    };
    Ok(())
}

pub(crate) fn open_raw_ro_stat(base: &DirFd, path: &[u8]) -> Result<(Fd, Stat), IoError> {
    let fd: Fd = match base.open_at_bytes(path, rt::os::O_RDONLY, 0) {
        Ok(v) => v,
        Err(Errno { code }) => return Err(rt::sys::io_of(code, "")),
    };
    let st: Stat = match 'try_23: {
        let info: Stat = match rt::sys::fs::stat_fd(fd) {
            Ok(v) => v,
            Err(e) => break 'try_23 Err(e),
        };
        match reject_file_kind("", info.kind) {
            Ok(v) => v,
            Err(e) => break 'try_23 Err(e),
        };
        Ok(info)
    } {
        Ok(v) => v,
        Err(err) => {
            rt::sys::fs::close_quiet(fd);
            return Err(err);
        }
    };
    Ok((fd, st))
}

/// Opens raw OS `path` bytes read-only relative to `base` via `openat(base, ...)` and rejects
/// directories via a single `fstat(2)` on the open descriptor.
pub fn open_raw_ro(base: &DirFd, path: &[u8]) -> Result<Fd, IoError> {
    let (fd, _) = open_raw_ro_stat(base, path)?;
    Ok(fd)
}

/// Tries parallel BLAKE3 over regular `fd` (`raw_sz >= B3_PAR_MIN`) only when its cursor equals
/// `first_len` (`0` unprobed, or `B3_TILE_BYTES` after a probe from offset 0). On `Some(d)`,
/// advances `fd` to `raw_sz` so shared-OFD callers see EOF. Leaves `fd` and `buf` untouched on
/// mismatch or `Errno`; if `probed` and `try_blake3_par_fd` returns `None`, refills `buf` from `0`.
pub(crate) fn try_blake3_par_stat(
    fd: Fd,
    raw_sz: i64,
    probed: bool,
    cfg: RunCfg,
    buf: &mut Bytes,
    err_path: &str,
) -> Result<Option<[u8; 32]>, IoError> {
    if raw_sz < B3_PAR_MIN as i64 {
        return Ok(None);
    }
    let cpus: u64 = par_cpus(cfg);
    if cpus < 2 {
        return Ok(None);
    }
    let first_len: u64 = if probed { buf.len() as u64 } else { 0 };
    if probed && first_len != B3_TILE_BYTES {
        return Ok(None);
    }
    if !cursor_at(fd, first_len) {
        return Ok(None);
    }
    let raw: i32 = fd.raw;
    let first_cv: [u32; 8] = if probed {
        rt::hash::blake3_subtree_cv(buf, 0)
    } else {
        [0u32; 8]
    };
    if let Some(d) = try_blake3_par_fd(
        raw,
        raw_sz as u64,
        cpus,
        MT_WAVE_TILES,
        probed,
        first_cv,
        buf,
    ) {
        seek_set(fd, raw_sz, err_path)?;
        return Ok(Some(d));
    }
    if probed {
        seek_set(fd, 0, err_path)?;
        if fill_raw_fd(raw, buf, READ_CHUNK, err_path)? {
            return Ok(Some(digest_slice(Alg::Blake3, buf)));
        }
    }
    Ok(None)
}

pub(crate) fn digest_posix_stat_fd(
    fd: Fd,
    st: CStat,
    alg: Alg,
    buf: &mut Bytes,
    probed: bool,
    cfg: RunCfg,
) -> Result<[u8; 32], IoError> {
    let raw: i32 = fd.raw;
    let is_reg: bool = (rt::sys::stat_mode(st) & MODE_FMT_MASK) == MODE_REG;
    let raw_sz: i64 = rt::sys::stat_size(st);
    if is_reg && raw_sz >= MMAP_MIN as i64 {
        if matches!(alg, Alg::Sha256) {
            let first_len: u64 = if probed { buf.len() as u64 } else { 0 };
            if let Some(d) = try_sha256_mapped_fd(fd, raw_sz, first_len, "")? {
                return Ok(d);
            }
        } else if let Some(d) = try_blake3_par_stat(fd, raw_sz, probed, cfg, buf, "")? {
            return Ok(d);
        }
    }
    if !probed {
        if !is_reg {
            buf.clear();
        } else if fill_raw_fd(raw, buf, READ_CHUNK, "")? {
            return Ok(digest_slice(alg, buf));
        }
    }
    Ok(digest_raw_stream(raw, alg, is_reg, buf, "")?)
}

/// POSIX file digest; when `probe_first` is true, reads before `fstat(2)` so small files skip it.
pub(crate) fn digest_posix_file(
    base: &DirFd,
    path: &[u8],
    alg: Alg,
    buf: &mut Bytes,
    probe_first: bool,
    cfg: RunCfg,
) -> Result<[u8; 32], IoError> {
    let fd: Fd = match base.open_at_bytes(path, rt::os::O_RDONLY, 0) {
        Ok(v) => v,
        Err(Errno { code }) => return Err(rt::sys::io_of(code, "")),
    };
    let end_24__ = 'defer_24: {
        if probe_first
            && (match fill_raw_fd(fd.raw, buf, READ_CHUNK, "") {
                Ok(v) => v,
                Err(e) => break 'defer_24 Err(e),
            })
        {
            break 'defer_24 Ok(digest_slice(alg, buf));
        }
        let st: CStat = match fd.fstat() {
            Ok(v) => v,
            Err(Errno { code }) => break 'defer_24 Err(rt::sys::io_of(code, "")),
        };
        if !probe_first && (rt::sys::stat_mode(st) & MODE_FMT_MASK) == MODE_DIR {
            break 'defer_24 Err(rt::sys::io_of(libc::EISDIR, ""));
        }
        Ok(
            match digest_posix_stat_fd(fd, st, alg, buf, probe_first, cfg) {
                Ok(v) => v,
                Err(e) => break 'defer_24 Err(e),
            },
        )
    };
    {
        let _ = rt::os::close(fd);
    }
    end_24__
}

/// Parallel-worker digest: opens with `O_NONBLOCK` and checks `S_ISREG` before reading (`None` otherwise).
pub(crate) fn digest_posix_reg_only(
    base: &DirFd,
    path: &[u8],
    alg: Alg,
    buf: &mut Bytes,
    cfg: RunCfg,
) -> Result<Option<[u8; 32]>, IoError> {
    let fd: Fd = match base.open_at_bytes(path, rt::os::O_RDONLY | rt::os::O_NONBLOCK, 0) {
        Ok(v) => v,
        Err(Errno { code }) => return Err(rt::sys::io_of(code, "")),
    };
    let end_25__ = 'defer_25: {
        let st: CStat = match fd.fstat() {
            Ok(v) => v,
            Err(Errno { code }) => break 'defer_25 Err(rt::sys::io_of(code, "")),
        };
        if (rt::sys::stat_mode(st) & MODE_FMT_MASK) != MODE_REG {
            break 'defer_25 Ok(None);
        }
        Ok(Some(
            match digest_posix_stat_fd(fd, st, alg, buf, false, cfg) {
                Ok(v) => v,
                Err(e) => break 'defer_25 Err(e),
            },
        ))
    };
    {
        let _ = rt::os::close(fd);
    }
    end_25__
}

pub(crate) fn digest_file_fast(
    base: &DirFd,
    path: &[u8],
    alg: Alg,
    buf: &mut Bytes,
    probe_first: bool,
    cfg: RunCfg,
) -> Result<[u8; 32], IoError> {
    if is_posix_fast() {
        return Ok(digest_posix_file(base, path, alg, buf, probe_first, cfg)?);
    }
    let (fd, st) = open_raw_ro_stat(base, path)?;
    let end_26__ = 'defer_26: {
        if matches!(alg, Alg::Sha256) && matches!(st.kind, FileKind::File) && st.len >= MMAP_MIN {
            let map_opt: Option<ReadMap> = match 'try_27: {
                Ok(Some(match rt::sys::fs::mmap_ro_fd(fd) {
                    Ok(v) => v,
                    Err(e) => break 'try_27 Err(e),
                }))
            } {
                Ok(v) => v,
                Err(IoError { .. }) => None,
            };
            if let Some(m) = map_opt {
                let map: ReadMap = m;
                let end_28__: rt::Flow<
                    std::convert::Infallible,
                    _,
                    std::convert::Infallible,
                    std::convert::Infallible,
                > = 'defer_28: {
                    break 'defer_28 rt::Flow::Return(Ok(rt::crypto::sha256(
                        rt::ReadMap::view_of(&map),
                    )));
                };
                {
                    let _ = rt::ReadMap::close(map);
                }
                match end_28__ {
                    rt::Flow::Return(v) => break 'defer_26 v,
                }
            }
        }
        Ok(match digest_reader(Reader::Fd(fd.raw), alg, buf) {
            Ok(v) => v,
            Err(e) => break 'defer_26 Err(e),
        })
    };
    {
        let _ = rt::sys::fs::close(fd);
    }
    end_26__
}

pub(crate) fn digest_stdin_fd(
    raw: i32,
    alg: Alg,
    buf: &mut Bytes,
    cfg: RunCfg,
) -> Result<[u8; 32], IoError> {
    let fd: Fd = rt::os::from_raw(raw);
    let end_29__ = 'defer_29: {
        let st_opt: Option<CStat> = match 'try_30: {
            Ok(Some(match fd.fstat() {
                Ok(v) => v,
                Err(e) => break 'try_30 Err(e),
            }))
        } {
            Ok(v) => v,
            Err(Errno { .. }) => None,
        };
        let is_reg: bool =
            matches!(st_opt, Some(st0) if (rt::sys::stat_mode(st0) & MODE_FMT_MASK) == MODE_REG);
        if matches!(alg, Alg::Blake3)
            && is_reg
            && let Some(st) = st_opt
        {
            if let Some(d) =
                match try_blake3_par_stat(fd, rt::sys::stat_size(st), false, cfg, buf, "<stdin>") {
                    Ok(v) => v,
                    Err(e) => break 'defer_29 Err(e),
                }
            {
                break 'defer_29 Ok(d);
            }
        }
        if !is_reg {
            buf.clear();
        } else if match fill_raw_fd(raw, buf, READ_CHUNK, "<stdin>") {
            Ok(v) => v,
            Err(e) => break 'defer_29 Err(e),
        } {
            break 'defer_29 Ok(digest_slice(alg, buf));
        }
        Ok(match digest_raw_stream(raw, alg, is_reg, buf, "<stdin>") {
            Ok(v) => v,
            Err(e) => break 'defer_29 Err(e),
        })
    };
    {
        let _ = rt::os::into_raw(fd);
    }
    end_29__
}

pub(crate) fn digest_stdin_fast(
    alg: Alg,
    buf: &mut Bytes,
    cfg: RunCfg,
) -> Result<[u8; 32], IoError> {
    if !cfg.native_stdin || !is_posix_fast() {
        return Ok(digest_reader(Reader::Stdin, alg, buf)?);
    }
    Ok(digest_stdin_fd(0, alg, buf, cfg)?)
}

/// Test-facing entry matching `digest_file_fast` / `digest_reader` on a `Source`.
pub(crate) fn digest_source_with(
    base: &DirFd,
    src: &Source,
    alg: Alg,
    buf: &mut Bytes,
) -> Result<[u8; 32], IoError> {
    {
        let _layer_31 = rt::tasks::deterministic();

        let cfg: RunCfg = RunCfg {
            native_stdin: false,
            parallel: false,
        };
        match src {
            Source::File(path) => Ok(digest_file_fast(base, path, alg, buf, true, cfg)?),
            Source::Stdin => Ok(digest_reader(Reader::Stdin, alg, buf)?),
        }
    }
}
