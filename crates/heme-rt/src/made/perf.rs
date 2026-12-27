//! Translated from `std.perf`.
pub use crate::made::perf_stats as stats;
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/perf.blood
/// Returns the host 1-minute load average via POSIX `getloadavg(3)` on Linux and macOS,
/// or `None` on unsupported targets (Windows, WASM) or when unavailable.
/// Requires `std.os.Libc` so sandboxed packages cannot observe host load.
pub fn host_loadavg_1m() -> Option<f64> {
    let mut buf: CLoadAvg = CLoadAvg {
        vals: [0.0, 0.0, 0.0],
    };
    let n: i32 = rt::raw::sys::perf_sys::getloadavg(&mut buf, 1);
    if n < 1 {
        return None;
    }
    let v: f64 = buf.vals[0];
    if !(v >= 0.0) || v == 1.0 / 0.0 {
        return None;
    }
    Some(v)
}

// std/perf.blood
/// Returns `true` iff both `enabled` and `running` are present with `enabled > 0` and
/// `running >= enabled` (no PMU time-multiplexing).
pub fn is_full_mux(enabled: Option<u64>, running: Option<u64>) -> bool {
    match (enabled, running) {
        (Some(e), Some(r)) => e > 0 && r >= e,
        _ => false,
    }
}

// std/perf.blood
/// Returns PMU scheduling residency as a percentage in `0.0..=100.0`, or `Option.None` when
/// either counter is absent or `enabled == 0`. Values with `running >= enabled` clamp to `100.0`.
pub fn mux_residency_pct(enabled: Option<u64>, running: Option<u64>) -> Option<f64> {
    match (enabled, running) {
        (Some(e), Some(r)) => {
            if e == 0 {
                None
            } else if r >= e {
                Some(100.0)
            } else {
                let pct: f64 = (r as f64 * 100.0) / e as f64;
                Some(if pct > 100.0 { 100.0 } else { pct })
            }
        }
        _ => None,
    }
}

// std/perf.blood
/// Peak resident set size of this process in bytes, or `None` when unavailable.
/// On Linux, reads `/proc/self/status` `VmHWM` with zero heap allocations so child processes
/// spawned from a larger parent via `fork`/`posix_spawnp` + `execve` report their own
/// post-`execve` high-water RSS rather than inheriting the parent's `mm->hiwater_rss` through
/// `signal->maxrss`; falls back to `getrusage(RUSAGE_SELF)` when `/proc/self/status` is
/// unavailable. Uses `getrusage(RUSAGE_SELF)` on macOS and `K32GetProcessMemoryInfo`
/// (`PeakWorkingSetSize`) on Windows.
pub fn peak_rss_bytes() -> Option<u64> {
    if cfg!(target_os = "linux") {
        if let Some(bytes) = rt::perf::linux_proc_vmhwm_bytes() {
            return Some(bytes);
        }
    }
    let mut ru: CRusage = CRusage { words: [0i64; 18] };
    if rt::raw::sys::perf_sys::getrusage(rt::perf::RUSAGE_SELF, &mut ru) != 0 {
        return None;
    }
    rt::perf::rusage_rss(ru.words[rt::perf::CRUSAGE_MAXRSS_WORD as usize])
}

// std/perf.blood
/// Reaps child `pid` with `wait4(2)` (retrying `EINTR`) and returns its exit status and `rusage`.
/// Fails `ENOSYS` on Windows and WASM where POSIX `wait4(2)` does not exist, and `EPERM` when the
/// active `std.sys.Process` layer is not [[std.sys.SystemProcess]].
pub fn wait4_rusage(pid: i32) -> Result<(Exit, RusageDelta), Errno> {
    if !rt::sys::allows_native_spawn() {
        return Err(Errno { code: libc::EPERM });
    }
    let mut st: SpawnStatus = SpawnStatus { value: 0 };
    let mut ru: CRusage = CRusage { words: [0i64; 18] };
    loop {
        let done: bool = match 'try_2: {
            let _ = match rt::raw::sys::perf_exec_sys::wait4(pid, &mut st, 0, &mut ru) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            Ok(true)
        } {
            Ok(v) => v,
            Err(Errno { code }) => {
                if code == libc::EINTR {
                    false
                } else {
                    return Err(Errno { code });
                }
            }
        };
        if done {
            break;
        }
        continue;
    }
    let is_linux: bool = cfg!(target_os = "linux");
    let user_ns: u64 = rt::perf::ru_timeval_ns(
        ru.words[rt::perf::CRUSAGE_UTIME_SEC_WORD as usize],
        ru.words[rt::perf::CRUSAGE_UTIME_USEC_WORD as usize],
        is_linux,
    );
    let sys_ns: u64 = rt::perf::ru_timeval_ns(
        ru.words[rt::perf::CRUSAGE_STIME_SEC_WORD as usize],
        ru.words[rt::perf::CRUSAGE_STIME_USEC_WORD as usize],
        is_linux,
    );
    Ok((
        rt::sys::wait_exit(st.value),
        RusageDelta {
            peak_rss_bytes: rt::perf::rusage_rss(ru.words[rt::perf::CRUSAGE_MAXRSS_WORD as usize]),
            minor_faults: rt::perf::ru_u64(ru.words[rt::perf::CRUSAGE_MINFLT_WORD as usize]),
            major_faults: rt::perf::ru_u64(ru.words[rt::perf::CRUSAGE_MAJFLT_WORD as usize]),
            voluntary_csw: rt::perf::ru_u64(ru.words[rt::perf::CRUSAGE_NVCSW_WORD as usize]),
            involuntary_csw: rt::perf::ru_u64(ru.words[rt::perf::CRUSAGE_NIVCSW_WORD as usize]),
            user_ns,
            sys_ns,
        },
    ))
}

// std/perf/epoch_lock.blood
pub(crate) fn elock_read(dir: &str, epoch: u64) -> Result<ElockSeen, IoError> {
    let text: Str =
        match rt::sys::fs::read_text(&rt::path::join(dir, &rt::perf::epoch_lock_name(epoch))) {
            Ok(v) => v,
            Err(rt::OneOf2::A(IoError {
                kind: IoKind::NotFound,
                ..
            })) => return Ok(ElockSeen::Gone),
            Err(rt::OneOf2::B(Malformed { .. })) => return Ok(ElockSeen::Corrupt),
            Err(rt::OneOf2::A(e)) => return Err(e),
        };
    let record: EpochRecord = match rt::json::decode::<EpochRecord>(&text) {
        Ok(v) => v,
        Err(Bad { .. }) => return Ok(ElockSeen::Corrupt),
    };
    if record.epoch != epoch {
        return Ok(ElockSeen::Corrupt);
    }
    Ok(ElockSeen::Found(record))
}

// std/perf/epoch_lock.blood
/// The highest published epoch in `dir`; `None` when it holds none.
pub(crate) fn elock_top(dir: &str) -> Result<Option<u64>, IoError> {
    let mut top: Option<u64> = None;
    for e in rt::sys::fs::list(dir)?.iter() {
        if let Some(n) = rt::perf::elock_lock_epoch(&e.name) {
            let higher: bool = match top {
                Some(t) => n > t,
                None => true,
            };
            if higher {
                top = Some(n);
            }
        }
    }
    Ok(top)
}

// std/perf/epoch_lock.blood
/// Fails `LockLost` unless `epoch` is still the directory's top epoch, held by `owner`.
pub(crate) fn elock_check_owned(
    dir: &str,
    epoch: u64,
    owner: &str,
) -> Result<(), rt::OneOf2<IoError, LockLost>> {
    let top: Option<u64> = rt::perf::elock_top(dir).map_err(rt::OneOf2::A)?;
    if top != Some(epoch) {
        return Err(rt::OneOf2::B(LockLost { epoch, top }));
    }
    let held: bool = match rt::perf::elock_read(dir, epoch).map_err(rt::OneOf2::A)? {
        ElockSeen::Found(record) => {
            record.owner == *owner && matches!(record.state, EpochState::Held)
        }
        ElockSeen::Gone => false,
        ElockSeen::Corrupt => false,
    };
    if !held {
        return Err(rt::OneOf2::B(LockLost { epoch, top }));
    };
    Ok(())
}

// std/perf/epoch_lock.blood
pub(crate) fn elock_remove_quiet(path: &str) {
    let _ = rt::sys::fs::remove(path);
}

// std/perf/epoch_lock.blood
pub(crate) fn elock_rewrite(dir: &str, record: &EpochRecord) -> Result<(), IoError> {
    let path: Str = rt::path::join(dir, &rt::perf::epoch_lock_name(record.epoch));
    rt::sys::fs::write(
        &path,
        &rt::json::encode::<EpochRecord>(record).as_bytes().to_vec(),
    )
}

// std/perf/epoch_lock.blood
/// The file name epoch `epoch` is published under.
pub fn epoch_lock_name(epoch: u64) -> Str {
    let mut name: Str = rt::perf::elock_digits(epoch);
    name.push_str(".lock");
    name
}

// std/perf/epoch_lock.blood
/// The epoch after `epoch`, failing `Invalid` when `epoch` is the last one a name can carry.
pub(crate) fn elock_next(dir: &str, epoch: u64) -> Result<u64, IoError> {
    if epoch == rt::perf::ELOCK_MAX_EPOCH {
        return Err(rt::sys::io(IoKind::Invalid, dir));
    }
    Ok(epoch + 1)
}

// std/perf/epoch_lock.blood
/// Removes every lock and claim file older than `keep`, best effort: a file another pruner
/// already removed, or one that cannot be removed now, is left to the next winner.
pub(crate) fn elock_prune(dir: &str, keep: u64) {
    let entries: Vec<DirEntry> = match rt::sys::fs::list(dir) {
        Ok(v) => v,
        Err(IoError { .. }) => return,
    };
    for e in entries.iter() {
        if let Some(n) = rt::perf::elock_entry_epoch(&e.name) {
            if n < keep {
                rt::perf::elock_remove_quiet(&rt::path::join(dir, &e.name));
            }
        }
    }
}

// std/perf/epoch_lock.blood
/// Publishes `record` under its epoch's name unless another contender already did: the record
/// is written whole to a claim file of this call's own (created exclusively, so contenders whose
/// claim names collide never share one), and the claim is hard-linked to the lock name, which
/// refuses with `Exists` when the name is taken. A newer winner prunes older lock files, so a
/// slow contender's link can land on an older name after the fact; the directory's top is
/// checked once more and such a late lock file is removed. Answers whether this call published
/// the top epoch.
pub(crate) fn elock_publish(dir: &str, record: &EpochRecord) -> Result<bool, IoError> {
    let name: Str = rt::perf::epoch_lock_name(record.epoch);
    let (pid, seed): (i32, u64) = rt::sys::fs::temp_seed(&name);
    let bytes: Vec<u8> = rt::json::encode::<EpochRecord>(record).as_bytes().to_vec();
    let claim: Str = 'find_1: {
        for attempt in 0..rt::perf::ELOCK_CLAIM_ATTEMPTS {
            let path: Str = rt::path::join(
                dir,
                &rt::perf::elock_claim_name(record.epoch, pid, seed.wrapping_add(attempt)),
            );
            if rt::perf::elock_write_new(&path, &bytes)? {
                break 'find_1 path;
            }
        }
        return Err(rt::sys::io(IoKind::Exists, dir));
    };
    let target: Str = rt::path::join(dir, &name);
    // A newer winner pruned this claim before it could be linked.
    let linked: bool = match 'try_3: {
        match rt::sys::fs::link_os(
            &rt::OsPath::from_str(&claim),
            &rt::OsPath::from_str(&target),
        ) {
            Ok(v) => v,
            Err(e) => break 'try_3 Err(e),
        };
        Ok(true)
    } {
        Ok(v) => v,
        Err(IoError {
            kind: IoKind::Exists,
            ..
        }) => false, // A newer winner pruned this claim before it could be linked.
        Err(IoError {
            kind: IoKind::NotFound,
            ..
        }) => false,
        Err(e) => {
            rt::perf::elock_remove_quiet(&claim);
            return Err(e);
        }
    };
    rt::perf::elock_remove_quiet(&claim);
    if !linked {
        return Ok(false);
    }
    if rt::perf::elock_top(dir)? != Some(record.epoch) {
        rt::perf::elock_remove_quiet(&target);
        return Ok(false);
    }
    Ok(true)
}

// std/perf/epoch_lock.blood
/// Attempts `try_acquire` makes when another contender changes the directory under it.
pub const ELOCK_RETRIES: u64 = 8;

// std/perf/epoch_lock.blood
pub(crate) fn elock_attempt(
    dir: &str,
    owner: &str,
    cfg: EpochLockConfig,
) -> Result<ElockStep, IoError> {
    // Sample the clock after reading the epoch record so a concurrent acquisition cannot look
    // like a monotonic clock reset.
    // Sample the clock after reading the epoch record so a concurrent acquisition cannot look
    // like a monotonic clock reset.
    let (next, now): (u64, u64) = match rt::perf::elock_top(dir)? {
        None => (1, rt::sys::clock::now()),
        Some(top) => match rt::perf::elock_read(dir, top)? {
            ElockSeen::Gone => return Ok(ElockStep::Raced),
            ElockSeen::Corrupt => (rt::perf::elock_next(dir, top)?, rt::sys::clock::now()),
            ElockSeen::Found(record) => {
                let seen_now: u64 = rt::sys::clock::now();
                if record.is_live(seen_now, cfg) {
                    return Ok(ElockStep::Busy(record));
                }
                (rt::perf::elock_next(dir, top)?, seen_now)
            }
        },
    };
    let record: EpochRecord = EpochRecord {
        epoch: next,
        owner: rt::owned(&owner),
        since_ns: now,
        state: EpochState::Held,
    };
    if rt::perf::elock_publish(dir, &record)? {
        Ok(ElockStep::Won(next))
    } else {
        Ok(ElockStep::Raced)
    }
}

// std/perf.blood
pub(crate) fn perf_close_raw(fd: i32) {
    if !cfg!(target_os = "linux") {
        return;
    }
    if fd >= 0 {
        {
            let _ = rt::raw::sys::perf_sys::close_fd(fd);
        }
    }
}

// std/perf.blood
pub const SLOT_NONE: u8 = 255;

// std/perf.blood
pub const PERF_ATTR_EXCLUDE_KERNEL_HV: u64 = 96;

// std/perf.blood
/// Bitfield flags: `inherit = 1` (bit 1), `exclude_kernel = 1` (bit 5) | `exclude_hv = 1` (bit 6).
pub const PERF_ATTR_INHERIT: u64 = 2;

// std/perf.blood
pub const PERF_COUNT_HW_BRANCH_MISSES: u64 = 5;

// std/perf.blood
pub const PERF_COUNT_HW_CPU_CYCLES: u64 = 0;

// std/perf.blood
pub const PERF_COUNT_HW_INSTRUCTIONS: u64 = 1;

// std/perf.blood
pub const PERF_FORMAT_SCALED: u64 = 3;

// std/perf.blood
/// Linux `perf_event_open(2)` constants (`PERF_ATTR_SIZE_VER0` = 64 bytes).
pub const PERF_TYPE_HARDWARE: u32 = 0;

// std/perf.blood
pub(crate) fn perf_open_typed(
    kind: u32,
    config: u64,
    group_fd: i32,
    read_format: u64,
    flags: u64,
) -> i32 {
    if !cfg!(target_os = "linux") {
        return -1;
    }
    let nr: i64 = match rt::os::host_cpu() {
        CpuArch::X86_64 => rt::perf::SYS_PERF_EVENT_OPEN_X86_64,
        CpuArch::Aarch64 => rt::perf::SYS_PERF_EVENT_OPEN_AARCH64,
    };
    let mut attr: PerfEventAttr = PerfEventAttr {
        kind,
        size: rt::perf::PERF_ATTR_SIZE_VER0,
        config,
        sample_period: 0,
        sample_type: 0,
        read_format,
        flags,
        wakeup_events: 0,
        bp_type: 0,
        config1: 0,
    };
    let rc: i64 = rt::raw::sys::perf_sys::perf_event_open(
        nr,
        &mut attr,
        0,
        -1,
        group_fd as i64,
        rt::perf::PERF_FLAG_FD_CLOEXEC,
    );
    if rc < 0 || rc > 2147483647 {
        -1
    } else {
        rc as i32
    }
}

// std/perf.blood
/// Refunds the `want - opened` descriptors a bank reserved from the process-wide self-PMU budget
/// but never opened, answering the count its `HwCounters.close` releases: the budget neither leaks
/// nor is given back twice.
pub(crate) fn perf_self_fd_settle(want: u32, opened: u8) -> u8 {
    let held: u32 = if (opened as u32) < want {
        opened as u32
    } else {
        want
    };
    rt::rt::perf_self_fd_release(want - held);
    held as u8
}

// std/perf.blood
/// Scales a multiplexed `perf_event_open` counter delta by `time_enabled / time_running`.
/// Returns `None` when unavailable, regressed, or never scheduled (`delta_running == 0`).
pub(crate) fn scale_perf_delta(
    after: Option<PerfScaledCount>,
    before: Option<PerfScaledCount>,
) -> Option<u64> {
    match (after, before) {
        (Some(a), Some(b)) => {
            if a.value < b.value
                || a.time_enabled < b.time_enabled
                || a.time_running < b.time_running
            {
                return None;
            }
            let dv: u64 = a.value - b.value;
            let de: u64 = a.time_enabled - b.time_enabled;
            let dr: u64 = a.time_running - b.time_running;
            if dr == 0 {
                return None;
            }
            if de <= dr || dv == 0 {
                return Some(dv);
            }
            let scaled: f64 = dv as f64 * (de as f64 / dr as f64) + 0.5;
            if scaled >= 18446744073709549568.0 {
                None
            } else {
                Some(scaled as u64)
            }
        }
        _ => None,
    }
}

// std/perf.blood
pub const CRUSAGE_MAXRSS_WORD: u64 = 4;

// std/perf.blood
/// `getrusage(2)` constants shared by LP64 Linux (x86_64, aarch64) and macOS (arm64, x86_64).
/// `sizeof(struct rusage) == 144` (18 `i64` words); `ru_maxrss` sits at byte offset 32 (word 4).
pub const RUSAGE_SELF: i32 = 0;

// std/perf.blood
/// Reads `/proc/self/status` `VmHWM:` on Linux in zero-allocation 1 KiB chunks, returning bytes.
/// Unlike `getrusage(RUSAGE_SELF)`, `VmHWM` reads only the current `mm_struct`'s high-water
/// RSS after `execve`, so it is not floored by a larger parent process's `mm->hiwater_rss`
/// folded into `signal->maxrss` across `fork`/`posix_spawnp` + `execve`.
pub(crate) fn linux_proc_vmhwm_bytes() -> Option<u64> {
    if !cfg!(target_os = "linux") {
        return None;
    }
    let fd: i32 = rt::perf::retry_eintr_8(-1i32, || {
        rt::raw::sys::perf_sys::open_path(
            "/proc/self/status",
            rt::os::O_RDONLY | rt::os::O_CLOEXEC,
            0,
        )
    });
    if fd < 0 {
        return None;
    }
    let mut buf: ProcStatusBuf = ProcStatusBuf { bytes: [0u8; 1024] };
    let mut scan: ProcStatusScan = rt::perf::proc_status_scan_new();
    let mut found: Option<u64> = None;
    for _chunk in 0u64..256 {
        let n: i64 = rt::perf::retry_eintr_8(-1i64, || {
            rt::raw::sys::perf_sys::read_proc_status(fd, &mut buf, 1024)
        });
        if n < 0 {
            found = None;
            break;
        }
        if n == 0 {
            found = rt::perf::finish_proc_status_scan(&scan);
            break;
        }
        if let Some(bytes) = rt::perf::scan_proc_status_chunk(&mut scan, &buf, n as u64) {
            found = Some(bytes);
            break;
        }
    }
    rt::perf::perf_close_raw(fd);
    found
}

// std/perf.blood
/// Scales Linux's KiB `ru_maxrss` by 1024; reads macOS's byte `ru_maxrss` directly.
pub(crate) fn rusage_rss(raw: i64) -> Option<u64> {
    if raw <= 0 {
        None
    } else if cfg!(target_os = "linux") {
        rt::perf::mul_checked_u64(raw as u64, 1024)
    } else {
        Some(raw as u64)
    }
}

// std/perf.blood
pub const CRUSAGE_MAJFLT_WORD: u64 = 9;

// std/perf.blood
pub const CRUSAGE_MINFLT_WORD: u64 = 8;

// std/perf.blood
pub const CRUSAGE_NIVCSW_WORD: u64 = 17;

// std/perf.blood
pub const CRUSAGE_NVCSW_WORD: u64 = 16;

// std/perf.blood
pub const CRUSAGE_STIME_SEC_WORD: u64 = 2;

// std/perf.blood
pub const CRUSAGE_STIME_USEC_WORD: u64 = 3;

// std/perf.blood
pub const CRUSAGE_UTIME_SEC_WORD: u64 = 0;

// std/perf.blood
pub const CRUSAGE_UTIME_USEC_WORD: u64 = 1;

// std/perf.blood
/// Converts a `struct timeval` word pair from `CRusage` into nanoseconds without overflowing.
/// On macOS `suseconds_t` is a signed 32-bit integer in a 64-bit slot, so mask and sign-extend
/// the low 32 bits before clamping negatives to zero.
pub(crate) fn ru_timeval_ns(sec_word: i64, usec_word: i64, is_linux: bool) -> u64 {
    let sec: u64 = if sec_word > 0 { sec_word as u64 } else { 0 };
    let usec_i64: i64 = if is_linux {
        usec_word
    } else {
        (usec_word as u64 & 0xffff_ffff) as i32 as i64
    };
    let usec: u64 = if usec_i64 > 0 { usec_i64 as u64 } else { 0 };
    let sec_ns: u64 = match rt::perf::mul_checked_u64(sec, 1_000_000_000) {
        Some(value) => value,
        None => return rt::perf::U64_MAX,
    };
    let usec_ns: u64 = match rt::perf::mul_checked_u64(usec, 1_000) {
        Some(value) => value,
        None => return rt::perf::U64_MAX,
    };
    if sec_ns > rt::perf::U64_MAX - usec_ns {
        rt::perf::U64_MAX
    } else {
        sec_ns + usec_ns
    }
}

// std/perf.blood
pub(crate) fn ru_u64(v: i64) -> u64 {
    if v > 0 { v as u64 } else { 0 }
}

// std/perf/epoch_lock.blood
/// The epoch an entry publishes when it is a lock file rather than a claim.
pub(crate) fn elock_lock_epoch(name: &str) -> Option<u64> {
    if name.len() as u64 != rt::perf::ELOCK_DIGITS + 5
        || name.as_bytes()[rt::perf::ELOCK_DIGITS as usize] != b'.'
        || name.as_bytes()[(rt::perf::ELOCK_DIGITS + 1) as usize] != b'l'
        || name.as_bytes()[(rt::perf::ELOCK_DIGITS + 2) as usize] != b'o'
        || name.as_bytes()[(rt::perf::ELOCK_DIGITS + 3) as usize] != b'c'
        || name.as_bytes()[(rt::perf::ELOCK_DIGITS + 4) as usize] != b'k'
    {
        return None;
    }
    rt::perf::elock_prefix(name)
}

// std/perf/epoch_lock.blood
pub(crate) fn elock_digits(epoch: u64) -> Str {
    let mut out: Str = Str::new();
    rt::text::push_u64_pad_start(&mut out, epoch, rt::perf::ELOCK_DIGITS, rt::text::Char(48));
    out
}

// std/perf/epoch_lock.blood
/// The last epoch a file name can carry; no epoch follows it.
pub const ELOCK_MAX_EPOCH: u64 = 18_446_744_073_709_551_615;

// std/perf/epoch_lock.blood
/// The epoch an entry belongs to when it is a lock or claim file written by `EpochLock`.
pub(crate) fn elock_entry_epoch(name: &str) -> Option<u64> {
    if let Some(n) = rt::perf::elock_lock_epoch(name) {
        return Some(n);
    }
    rt::perf::elock_claim_epoch(name)
}

// std/perf/epoch_lock.blood
/// Claim names `elock_publish` tries before giving up, when other contenders hold them.
pub const ELOCK_CLAIM_ATTEMPTS: u64 = 64;

// std/perf/epoch_lock.blood
/// The claim file name `elock_publish` writes for `epoch`, `pid`, and `nonce`.
pub(crate) fn elock_claim_name(epoch: u64, pid: i32, nonce: u64) -> Str {
    rt::text(&[
        &rt::perf::elock_digits(epoch),
        &".claim-",
        &pid,
        &"-",
        &nonce,
    ])
}

// std/perf/epoch_lock.blood
/// Writes `bytes` to a new file at `path`, answering `false` when an entry already stands there.
/// The file is created exclusively, so no other writer's file is ever opened or replaced; a failed
/// write removes it again.
pub(crate) fn elock_write_new(path: &str, bytes: &[u8]) -> Result<bool, IoError> {
    let fd: Fd = match rt::sys::fs::open(path, OpenHow::CreateNew) {
        Ok(v) => v,
        Err(IoError {
            kind: IoKind::Exists,
            ..
        }) => return Ok(false),
        Err(e) => return Err(e),
    };
    let end_1__ = 'defer_1: {
        {
            let end_2__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_2: {
                rt::Flow::Value({
                    match rt::sys::fs::write_all(fd, bytes) {
                        Ok(v) => v,
                        Err(e) => break 'defer_2 rt::Flow::Return(Err(e)),
                    };
                })
            };

            match end_2__ {
                rt::Flow::Value(()) => {}
                rt::Flow::Return(left_2__) => {
                    if left_2__.is_err() {
                        rt::sys::fs::close_quiet(fd);
                    }
                    break 'defer_1 left_2__;
                }
            }
        }
        match rt::sys::fs::close(fd) {
            Ok(v) => v,
            Err(e) => break 'defer_1 Err(e),
        };
        Ok(true)
    };
    if end_1__.is_err() {
        rt::perf::elock_remove_quiet(path);
    }
    end_1__
}

// std/perf.blood
pub const PERF_ATTR_SIZE_VER0: u32 = 64;

// std/perf.blood
pub const PERF_FLAG_FD_CLOEXEC: u64 = 8;

// std/perf.blood
pub const SYS_PERF_EVENT_OPEN_AARCH64: i64 = 241;

// std/perf.blood
pub const SYS_PERF_EVENT_OPEN_X86_64: i64 = 298;

// std/perf.blood
pub(crate) fn perf_read_scaled_opt(fd: i32) -> Option<PerfScaledCount> {
    if !cfg!(target_os = "linux") {
        return None;
    }
    if fd < 0 {
        return None;
    }
    let mut out: PerfScaledCount = PerfScaledCount {
        value: 0,
        time_enabled: 0,
        time_running: 0,
    };
    let n: i64 = rt::perf::retry_eintr_8(-1i64, || {
        rt::raw::sys::perf_sys::read_scaled(fd, &mut out, 24)
    });
    if n == 24 { Some(out) } else { None }
}

// std/perf.blood
pub(crate) fn finish_proc_status_scan(st: &ProcStatusScan) -> Option<u64> {
    if !st.overflow && st.len >= 6 {
        rt::perf::parse_proc_status_vmhwm_line(st.line, st.len)
    } else {
        None
    }
}

// std/perf.blood
pub(crate) fn proc_status_scan_new() -> ProcStatusScan {
    ProcStatusScan {
        line: [0u8; 128],
        len: 0,
        overflow: false,
    }
}

// std/perf.blood
/// Runs `op`, retrying up to 8 times on `EINTR` (9 attempts total); returns `on_err` on exhaustion or any other `Errno`.
#[inline]
pub(crate) fn retry_eintr_8<T: Copy>(on_err: T, mut op: impl FnMut() -> Result<T, Errno>) -> T {
    {
        let mut tries: u64 = 0;
        loop {
            match op() {
                Ok(value) => break value,
                Err(err) => {
                    if err.code == libc::EINTR && tries < 8 {
                        {
                            tries = tries + 1;
                            continue;
                        };
                    } else {
                        break on_err;
                    }
                }
            }
        }
    }
}

// std/perf.blood
/// Feeds `n` bytes from `chunk` into the line scanner and returns `Some(bytes)` as soon as a
/// valid `VmHWM:` line completes. Lines longer than 128 bytes (such as wide `Groups:` lists)
/// are skipped until the next newline without allocating.
pub(crate) fn scan_proc_status_chunk(
    st: &mut ProcStatusScan,
    chunk: &ProcStatusBuf,
    n: u64,
) -> Option<u64> {
    let limit: u64 = if n > 1024 { 1024 } else { n };
    for i in 0u64..limit {
        let b: u8 = chunk.bytes[i as usize];
        if b == b'\n' {
            if !st.overflow && st.len >= 6 {
                if let Some(bytes) = rt::perf::parse_proc_status_vmhwm_line(st.line, st.len) {
                    return Some(bytes);
                }
            }
            st.len = 0;
            st.overflow = false;
        } else if !st.overflow {
            if st.len < 128 {
                st.line[st.len as usize] = b;
                st.len = st.len + 1;
            } else {
                st.overflow = true;
            }
        }
    }
    None
}

// std/perf.blood
pub(crate) fn mul_checked_u64(a: u64, b: u64) -> Option<u64> {
    if a == 0 || b == 0 {
        Some(0)
    } else if a > rt::perf::U64_MAX / b {
        None
    } else {
        Some(a * b)
    }
}

// std/perf.blood
pub const U64_MAX: u64 = 18446744073709551615;

// std/perf/epoch_lock.blood
/// Digits in an epoch file name, enough for every `u64`.
pub const ELOCK_DIGITS: u64 = 20;

// std/perf/epoch_lock.blood
/// The epoch encoded in a leading 20-digit prefix followed by `.`.
/// Callers must also match the exact `.lock` or `.claim-<pid>-<nonce>` suffix.
pub(crate) fn elock_prefix(name: &str) -> Option<u64> {
    if (name.len() as u64) <= rt::perf::ELOCK_DIGITS
        || name.as_bytes()[rt::perf::ELOCK_DIGITS as usize] != b'.'
    {
        return None;
    }
    let mut v: u64 = 0;
    for i in 0..rt::perf::ELOCK_DIGITS {
        let b: u8 = name.as_bytes()[i as usize];
        if b < b'0' || b > b'9' {
            return None;
        }
        let d: u64 = (b - b'0') as u64;
        if v > 1_844_674_407_370_955_161 || (v == 1_844_674_407_370_955_161 && d > 5) {
            return None;
        }
        v = v * 10 + d;
    }
    Some(v)
}

// std/perf/epoch_lock.blood
/// The epoch an entry belongs to when it is a claim file (`<epoch>.claim-<pid>-<nonce>`).
pub(crate) fn elock_claim_epoch(name: &str) -> Option<u64> {
    if (name.len() as u64) < rt::perf::ELOCK_DIGITS + 10
        || name.as_bytes()[rt::perf::ELOCK_DIGITS as usize] != b'.'
        || name.as_bytes()[(rt::perf::ELOCK_DIGITS + 1) as usize] != b'c'
        || name.as_bytes()[(rt::perf::ELOCK_DIGITS + 2) as usize] != b'l'
        || name.as_bytes()[(rt::perf::ELOCK_DIGITS + 3) as usize] != b'a'
        || name.as_bytes()[(rt::perf::ELOCK_DIGITS + 4) as usize] != b'i'
        || name.as_bytes()[(rt::perf::ELOCK_DIGITS + 5) as usize] != b'm'
        || name.as_bytes()[(rt::perf::ELOCK_DIGITS + 6) as usize] != b'-'
    {
        return None;
    }
    let mut at: u64 = rt::perf::ELOCK_DIGITS + 7;
    let pid_limit: u64 = if name.as_bytes()[at as usize] == b'-' {
        at += 1;
        if name.as_bytes()[at as usize] == b'0' {
            return None;
        }
        2_147_483_648
    } else {
        2_147_483_647
    };
    let Some(dash) = rt::perf::elock_scan_uint(name, at, pid_limit) else {
        return None;
    };
    if dash >= name.len() as u64 || name.as_bytes()[dash as usize] != b'-' {
        return None;
    }
    let Some(end) = rt::perf::elock_scan_uint(name, dash + 1, rt::perf::ELOCK_MAX_EPOCH) else {
        return None;
    };
    if end != name.len() as u64 {
        return None;
    }
    rt::perf::elock_prefix(name)
}

// std/perf.blood
/// Parses a single `/proc/self/status` `VmHWM:` line (in KiB) into bytes.
/// Rejects other keys, zero, non-`kB` units, trailing junk, and `u64` overflow.
pub(crate) fn parse_proc_status_vmhwm_line(bytes: [u8; 128], len: u64) -> Option<u64> {
    let limit: u64 = if len > 128 { 128 } else { len };
    if limit < 6 || !rt::perf::buf_has(bytes, 0, limit, "VmHWM:") {
        return None;
    }
    let mut at: u64 = 6;
    while at < limit && rt::perf::is_ascii_hspace(bytes[at as usize]) {
        at = at + 1;
    }
    let kib: u64 = match rt::perf::parse_statm_uint(bytes, limit, &mut at) {
        Some(value) => value,
        None => return None,
    };
    if kib == 0 {
        return None;
    }
    let ws_start: u64 = at;
    while at < limit && rt::perf::is_ascii_hspace(bytes[at as usize]) {
        at = at + 1;
    }
    if at == ws_start || !rt::perf::buf_has(bytes, at, limit, "kB") {
        return None;
    }
    at = at + 2;
    while at < limit
        && (rt::perf::is_ascii_hspace(bytes[at as usize]) || bytes[at as usize] == b'\r')
    {
        at = at + 1;
    }
    if at != limit {
        return None;
    }
    rt::perf::mul_checked_u64(kib, 1024)
}

// std/perf/epoch_lock.blood
/// Scans a canonical base-10 integer (`0`, or `[1-9][0-9]*`) in `0..=limit` starting at `start`,
/// returning the index immediately after its last digit.
pub(crate) fn elock_scan_uint(name: &str, start: u64, limit: u64) -> Option<u64> {
    if start >= name.len() as u64 {
        return None;
    }
    let first: u8 = name.as_bytes()[start as usize];
    if first < b'0' || first > b'9' {
        return None;
    }
    if first == b'0' {
        if start + 1 < name.len() as u64 {
            let next: u8 = name.as_bytes()[(start + 1) as usize];
            if next >= b'0' && next <= b'9' {
                return None;
            }
        }
        return Some(start + 1);
    }
    let mut v: u64 = 0;
    let mut i: u64 = start;
    while i < name.len() as u64 {
        let b: u8 = name.as_bytes()[i as usize];
        if b < b'0' || b > b'9' {
            break;
        }
        let d: u64 = (b - b'0') as u64;
        if v > limit / 10 || (v == limit / 10 && d > limit % 10) {
            return None;
        }
        v = v * 10 + d;
        i += 1;
    }
    Some(i)
}

// std/perf.blood
pub(crate) fn buf_has(bytes: [u8; 128], at: u64, end: u64, lit: &str) -> bool {
    if at + lit.len() as u64 > end {
        return false;
    }
    for k in 0..lit.len() as u64 {
        if bytes[(at + k) as usize] != lit.as_bytes()[k as usize] {
            return false;
        }
    }
    true
}

// std/perf.blood
pub(crate) fn is_ascii_hspace(b: u8) -> bool {
    b == b' ' || b == b'\t'
}

// std/perf.blood
/// Parses an unsigned decimal integer starting at `at`, advancing `at` past its digits.
/// Rejects empty runs, non-whitespace trailing junk, and `u64` overflow.
pub(crate) fn parse_statm_uint(bytes: [u8; 128], len: u64, at: &mut u64) -> Option<u64> {
    let mut i: u64 = *at;
    let mut val: u64 = 0;
    let mut digits: u64 = 0;
    while i < len {
        let b: u8 = bytes[i as usize];
        if b >= b'0' && b <= b'9' {
            let d: u64 = (b - 48) as u64;
            if val > (rt::perf::U64_MAX - d) / 10 {
                return None;
            }
            val = val * 10 + d;
            digits = digits + 1;
            i = i + 1;
        } else if rt::perf::is_ascii_ws(b) {
            break;
        } else {
            return None;
        }
    }
    if digits == 0 {
        None
    } else {
        *at = i;
        Some(val)
    }
}

// std/perf.blood
pub(crate) fn is_ascii_ws(b: u8) -> bool {
    b == b' ' || b == b'\t' || b == b'\n' || b == b'\r'
}

// std/perf_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn statm_from_str(s: &str) -> Option<u64> {
    let mut arr: [u8; 128] = [0u8; 128];
    let raw: Vec<u8> = s.as_bytes().to_vec();
    let n: u64 = if raw.len() > 128 {
        128
    } else {
        raw.len() as u64
    };
    for i in 0..n {
        arr[i as usize] = raw[i as usize];
    }
    rt::perf::parse_statm_resident(arr, n)
}

// std/perf.blood
/// Current resident set size of this process in bytes, or `None` if the host cannot report it.
/// Reads `/proc/self/statm` with zero heap allocations on Linux, `proc_pid_rusage`
/// (`RUSAGE_INFO_V4.ri_resident_size`) on macOS, and `K32GetProcessMemoryInfo` (`WorkingSetSize`)
/// on Windows.
#[cfg(test)]
pub fn rss_bytes() -> Option<u64> {
    if cfg!(target_os = "linux") {
        let mut buf: StatmBuf = StatmBuf { bytes: [0u8; 128] };
        let n: i64 = rt::perf::read_proc_small("/proc/self/statm", &mut buf);
        if n <= 0 {
            return None;
        }
        let pages: u64 = match rt::perf::parse_statm_resident(buf.bytes, n as u64) {
            Some(value) => value,
            None => return None,
        };
        let pg: i32 = rt::raw::sys::perf_sys::getpagesize();
        if pg <= 0 || pages == 0 {
            return None;
        }
        rt::perf::mul_checked_u64(pages, pg as u64)
    } else if cfg!(target_os = "macos") {
        match rt::perf::darwin_read_rusage_info() {
            Some(value) => {
                let res: u64 = value.words[rt::perf::RI_RESIDENT_SIZE_WORD as usize];
                if res > 0 { Some(res) } else { None }
            }
            None => None,
        }
    } else {
        None
    }
}

// std/perf_tests.blood
#[cfg(test)]
#[cfg(test)]
pub fn test_ext_snap(
    instructions: Option<PerfScaledCount>,
    cycles: Option<PerfScaledCount>,
    branch_misses: Option<PerfScaledCount>,
    cache_misses: Option<PerfScaledCount>,
    stlf_stalls: Option<PerfScaledCount>,
) -> HwExtSnap {
    HwExtSnap {
        instructions,
        cycles,
        branch_misses,
        cache_misses,
        l1d_misses: None,
        dtlb_misses: None,
        llc_misses: None,
        fe_stalls: None,
        be_stall_slots: None,
        stlf_stalls,
        be_dispatch_width: 0,
    }
}

// std/perf_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn perf_test_line_buf(s: &str) -> ([u8; 128], u64) {
    let mut b: [u8; 128] = [0u8; 128];
    let n: u64 = if s.len() > 128 { 128 } else { s.len() as u64 };
    for i in 0u64..n {
        b[i as usize] = s.as_bytes()[i as usize];
    }
    (b, n)
}

// std/perf_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn perf_test_scan_str_split(text: &str, split_at: u64) -> Option<u64> {
    let mut scan: ProcStatusScan = rt::perf::proc_status_scan_new();
    let total: u64 = text.len() as u64;
    let mut pos: u64 = 0;
    let mut first: bool = true;
    while pos < total {
        let step: u64 = if first && split_at > 0 && split_at < total - pos {
            split_at
        } else {
            total - pos
        };
        let n: u64 = if step > 1024 { 1024 } else { step };
        let mut chunk: ProcStatusBuf = ProcStatusBuf { bytes: [0u8; 1024] };
        for i in 0u64..n {
            chunk.bytes[i as usize] = text.as_bytes()[(pos + i) as usize];
        }
        if let Some(bytes) = rt::perf::scan_proc_status_chunk(&mut scan, &chunk, n) {
            return Some(bytes);
        }
        pos = pos + n;
        first = false;
    }
    rt::perf::finish_proc_status_scan(&scan)
}

// std/perf/paired_tests.blood
#[cfg(test)]
/// The live holder `try_acquire` met, or `None` when it took (and gave back) the lock.
#[cfg(test)]
pub(crate) fn ptest_busy_holder(
    dir: &str,
    owner: &str,
    cfg: EpochLockConfig,
) -> Result<Option<EpochRecord>, rt::OneOf2<IoError, LockLost>> {
    Ok(
        match 'try_1: {
            let l: EpochLock = match rt::EpochLock::try_acquire(dir, owner, cfg) {
                Ok(v) => v,
                Err(e) => {
                    break 'try_1 Err(match e {
                        rt::OneOf2::A(e) => rt::OneOf3::A(e),
                        rt::OneOf2::B(e) => rt::OneOf3::B(e),
                    });
                }
            };
            match rt::EpochLock::release(l) {
                Ok(v) => v,
                Err(e) => {
                    break 'try_1 Err(match e {
                        rt::OneOf2::A(e) => rt::OneOf3::A(e),
                        rt::OneOf2::B(e) => rt::OneOf3::C(e),
                    });
                }
            };
            Ok(None)
        } {
            Ok(v) => v,
            Err(rt::OneOf3::B(LockBusy { holder })) => Some(holder),
            Err(e) => {
                let e = match e {
                    rt::OneOf3::A(e) => rt::OneOf2::A(e),
                    rt::OneOf3::B(_) => unreachable!(),
                    rt::OneOf3::C(e) => rt::OneOf2::B(e),
                };
                return Err(e);
            }
        },
    )
}

// std/perf/paired_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn ptest_lock_files(dir: &str) -> Result<u64, IoError> {
    let mut n: u64 = 0;
    for e in rt::sys::fs::list(dir)?.iter() {
        if e.name.ends_with(".lock") {
            n += 1;
        }
    }
    Ok(n)
}

// std/perf.blood
/// Parses the second whitespace-separated field (`resident` pages) of Linux `/proc/self/statm`.
#[cfg(test)]
pub(crate) fn parse_statm_resident(bytes: [u8; 128], len: u64) -> Option<u64> {
    let limit: u64 = if len > 128 { 128 } else { len };
    let mut at: u64 = 0;
    while at < limit && rt::perf::is_ascii_ws(bytes[at as usize]) {
        at = at + 1;
    }
    let _size: u64 = match rt::perf::parse_statm_uint(bytes, limit, &mut at) {
        Some(value) => value,
        None => return None,
    };
    let ws_start: u64 = at;
    while at < limit && rt::perf::is_ascii_ws(bytes[at as usize]) {
        at = at + 1;
    }
    if at == ws_start {
        return None;
    }
    rt::perf::parse_statm_uint(bytes, limit, &mut at)
}

// std/perf.blood
#[cfg(test)]
pub const RI_RESIDENT_SIZE_WORD: u64 = 8;

// std/perf.blood
#[cfg(test)]
pub(crate) fn darwin_read_rusage_info() -> Option<CRusageInfoV4> {
    rt::perf::darwin_read_rusage_with_fp(rt::perf::darwin_rusage_fp())
}

// std/perf.blood
#[cfg(test)]
pub(crate) fn read_proc_small(path: &str, buf: &mut StatmBuf) -> i64 {
    if !cfg!(target_os = "linux") {
        return -1;
    }
    let fd: i32 = rt::perf::retry_eintr_8(-1i32, || {
        rt::raw::sys::perf_sys::open_path(path, rt::os::O_RDONLY | rt::os::O_CLOEXEC, 0)
    });
    if fd < 0 {
        return -1;
    }
    let n: i64 =
        rt::perf::retry_eintr_8(-1i64, || rt::raw::sys::perf_sys::read_statm(fd, buf, 128));
    rt::perf::perf_close_raw(fd);
    n
}

// std/perf.blood
#[cfg(test)]
pub(crate) fn darwin_read_rusage_with_fp(fp: u64) -> Option<CRusageInfoV4> {
    if !cfg!(target_os = "macos") {
        return None;
    }
    if fp == 0 {
        None
    } else {
        let pid: i32 = rt::perf::perf_getpid();
        let mut info: CRusageInfoV4 = CRusageInfoV4 { words: [0u64; 37] };
        let rc: i32 = rt::raw::sys::perf_sys::call_proc_pid_rusage(
            fp,
            pid,
            rt::perf::RUSAGE_INFO_V4,
            &mut info,
        );
        if rc == 0 { Some(info) } else { None }
    }
}

// std/perf.blood
/// Resolves `proc_pid_rusage` via `dlsym(RTLD_DEFAULT, ...)` on Darwin so non-Darwin links carry
/// zero undefined Darwin symbols.
#[cfg(test)]
pub(crate) fn darwin_rusage_fp() -> u64 {
    if !cfg!(target_os = "macos") {
        0
    } else {
        rt::raw::sys::perf_sys::dlsym(rt::perf::DARWIN_RTLD_DEFAULT, "proc_pid_rusage")
    }
}

// std/perf.blood
/// Darwin `proc_pid_rusage(2)` constants (`<sys/resource.h>` / `<libproc.h>`).
/// `sizeof(struct rusage_info_v4) == 296` (37 `u64` words).
#[cfg(test)]
pub const RUSAGE_INFO_V4: i32 = 4;

// std/perf.blood
/// Current OS process identifier (`GetCurrentProcessId` on Windows, `getpid` on POSIX, `0` on WASM).
#[cfg(test)]
pub(crate) fn perf_getpid() -> i32 {
    rt::os::current_pid() as i32
}

// std/perf.blood
/// Darwin `RTLD_DEFAULT` (`(void *)-2`).
#[cfg(test)]
pub const DARWIN_RTLD_DEFAULT: u64 = 0xffff_ffff_ffff_fffe;
