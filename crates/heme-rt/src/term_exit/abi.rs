//! Translated from `std/rt/term_exit/abi.blood`.
use super::*;

/// Transparent raw-pointer wrapper for C `ptr` parameters (`Option.None` = `NULL`,
/// `Option.Some` = non-null address), matching `WinPtr` in `std/sys/pal/win/kernel.blood`.
#[derive(Clone, Copy, Debug)]
#[repr(transparent)]
pub struct TePtr {
    pub addr: u64,
}

#[inline(always)]
pub fn te_opt_ptr(addr: u64) -> Option<TePtr> {
    if addr == 0 {
        None
    } else {
        Some(TePtr { addr })
    }
}

/// POSIX `struct timeval` (16 bytes, 8-aligned on both Linux LP64 and Darwin LP64).
/// `usec` is always in `0..=100` (sub-millisecond `select` sleep), so keeping `pad = 0` gives
/// the exact 64-bit `suseconds_t` bytes on little-endian Linux (`x86_64`/`aarch64`) and the
/// exact 32-bit `suseconds_t` + 4-byte tail padding on Darwin (`arm64`/`x86_64`).
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct TeTimeval {
    pub sec: i64,
    pub usec: i32,
    pub pad: i32,
}

/// Number of signals managed by `te_scope` / `te_unscope` (`HUP`, `INT`, `QUIT`, `TERM`, `TSTP`).
pub const TE_NSIGNALS: u64 = 5;

/// Stride of each saved `struct sigaction` entry in `TermExitState` (8-aligned, `>= 152`).
pub const TE_SIGACTION_STRIDE: u64 = 160;

/// Inline double-buffered crash-snapshot payload capacity (bytes).
pub const TE_CRASH_SNAP_CAP: u64 = 8192;

/// Owner-tagged in-flight TTY syscall slots.
pub const TE_TTY_OP_SLOTS: u64 = 64;

/// Number of replaceable fixed-size property slots (`0..3`).
pub const TE_PROP_SLOTS: u64 = 3;

/// Replaceable palette property identifier.
pub const TE_PROP_PALETTE: i32 = 3;

/// Replaceable inline-area reservation property identifier.
pub const TE_PROP_INLINE: i32 = 4;

/// Maximum byte length for each fixed-size property slot (`0..3`) and inline teardown slice.
pub const TE_PROP_CAP: u64 = 32;

/// Maximum byte length for the replaceable palette replay buffer.
pub const TE_PAL_CAP: u64 = 8192;

/// POSIX `SA_SIGINFO` (`0x4` on Linux, `0x40` on Darwin; pinned in `std/os/sys_abi_tests.blood`).
pub const TE_SA_SIGINFO: i32 = if linux() { 0x4 } else { 0x40 };

/// POSIX `F_DUPFD_CLOEXEC` (`1030` on Linux, `67` on Darwin; pinned in `std/os/sys_abi_tests.blood`).
pub const TE_F_DUPFD_CLOEXEC: i32 = if linux() { 1030 } else { 67 };

/// Linux `TIOCGPTN` ioctl request (`_IOR('T', 0x30, unsigned int)`).
pub const TE_LINUX_TIOCGPTN: u64 = 0x8004_5430;

/// Kernel-managed `termios.c_lflag` `PENDIN` bit masked during structural comparison.
pub const TE_LINUX_PENDIN: u64 = 0x4000;

pub const TE_DARWIN_PENDIN: u64 = 0x2000_0000;

/// POSIX `S_IFMT` and `S_IFCHR` mode bits.
pub const TE_S_IFMT: u16 = 0xF000;

pub const TE_S_IFCHR: u16 = 0x2000;

/// Length of `"\x1b]8;;\x1b\\"` OSC 8 hyperlink close sequence stored in `TermExitState`.
pub const TE_OSC8_LEN: u64 = 7;

/// Scalar bounds used without relying on trapping casts.
pub const TE_INT32_MAX: i64 = 0x7FFF_FFFF;

pub const TE_INT64_MAX: i64 = 0x7FFF_FFFF_FFFF_FFFF;

pub const TE_INT64_MAX_U64: u64 = 0x7FFF_FFFF_FFFF_FFFF;

pub const TE_SIZE_MAX: u64 = 0xFFFF_FFFF_FFFF_FFFF;

pub const TE_NS_PER_SEC: i64 = 1_000_000_000;

pub const TE_NS_PER_MS: i64 = 1_000_000;

/// `phase` state machine values (positive values store a deferred signal number).
pub const TE_IDLE: i32 = 0;

pub const TE_WRITING: i32 = -1;

pub const TE_TERMINATING: i32 = -2;

pub const TE_SUSPENDING: i32 = -3;

pub const TE_STOPPED: i32 = -4;

/// `te_write_until` abort-checking mode.
pub const TE_WRITE_UNBOUNDED: i32 = 0;

pub const TE_WRITE_TRANSACTION: i32 = 1;

pub const TE_WRITE_RESUME: i32 = 2;

/// Futex mutex states (`0` unlocked, `1` locked uncontended, `2` locked contended).
pub const TE_LOCK_UNLOCKED: u32 = 0;

pub const TE_LOCK_LOCKED: u32 = 1;

pub const TE_LOCK_CONTENDED: u32 = 2;

/// Returns the `idx`-th managed signal (`0..5`) without variable array indexing.
#[inline]
pub fn te_signal_at(idx: u64) -> i32 {
    match idx {
        0 => SIGHUP,
        1 => SIGINT,
        2 => SIGQUIT,
        3 => SIGTERM,
        _ => SIGTSTP,
    }
}

#[inline]
pub fn te_errno_addr() -> u64 {
    if target_os() as u8 == 0 {
        match sys::linux_errno() {
            Some(p) => p.addr,
            None => 0,
        }
    } else if target_os() as u8 == 1 {
        match sys::darwin_errno() {
            Some(p) => p.addr,
            None => 0,
        }
    } else {
        0
    }
}

#[inline]
pub fn te_get_errno() -> i32 {
    let a: u64 = te_errno_addr();
    if a == 0 {
        0
    } else {
        atomic_load_at::<u32>(a, Ordering::Relaxed) as i32
    }
}

#[inline]
pub fn te_set_errno(code: i32) {
    let a: u64 = te_errno_addr();
    if a != 0 {
        atomic_store_at::<u32>(a, code as u32, Ordering::Relaxed);
    }
}

/// Bitmask for `signo` inside the low 64-bit word of `sigset_t` (`0` if out of `1..=64`).
#[inline]
pub fn te_sig_bit(signo: i32) -> u64 {
    if signo <= 0 || signo > 64 {
        return 0;
    }
    let shift: u64 = signo.wrapping_sub(1) as u64 & 63;
    1u64.wrapping_shl(shift as u32)
}

#[inline]
pub fn te_sigset_empty() -> SigSet {
    SigSet { words: [0u64; 16] }
}

/// `sigfillset` equivalent: all 32 bits on Darwin; all 128 bytes on Linux minus glibc's reserved
/// internal signals 32 and 33 (`SIGCANCEL` / `SIGSETXID`, bits 31 and 32).
#[inline]
pub fn te_sigset_fill() -> SigSet {
    if target_os() as u8 == 0 {
        let all: u64 = 0xFFFF_FFFF_FFFF_FFFF;
        SigSet {
            words: [
                0xFFFF_FFFE_7FFF_FFFF,
                all,
                all,
                all,
                all,
                all,
                all,
                all,
                all,
                all,
                all,
                all,
                all,
                all,
                all,
                all,
            ],
        }
    } else {
        SigSet {
            words: [
                0x0000_0000_FFFF_FFFF,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
            ],
        }
    }
}

#[inline]
pub fn te_sigset_single(signo: i32) -> SigSet {
    SigSet {
        words: [
            te_sig_bit(signo),
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
        ],
    }
}

#[inline]
pub fn te_sigset_fill_except(signo: i32) -> SigSet {
    let keep: u64 = te_sig_bit(signo) ^ 0xFFFF_FFFF_FFFF_FFFF;
    if target_os() as u8 == 0 {
        let all: u64 = 0xFFFF_FFFF_FFFF_FFFF;
        SigSet {
            words: [
                0xFFFF_FFFE_7FFF_FFFF & keep,
                all,
                all,
                all,
                all,
                all,
                all,
                all,
                all,
                all,
                all,
                all,
                all,
                all,
                all,
                all,
            ],
        }
    } else {
        SigSet {
            words: [
                0x0000_0000_FFFF_FFFF & keep,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
            ],
        }
    }
}

#[inline]
pub fn te_mask_lo_has(lo: u64, signo: i32) -> bool {
    let b: u64 = te_sig_bit(signo);
    b != 0 && (lo & b) != 0
}

#[inline]
pub fn te_sigset_lo(set: SigSet) -> u64 {
    if target_os() as u8 == 1 {
        set.words[0] & 0xFFFF_FFFF
    } else {
        set.words[0]
    }
}

#[inline]
pub fn te_sigset_has(set: SigSet, signo: i32) -> bool {
    te_mask_lo_has(te_sigset_lo(set), signo)
}

#[inline]
pub fn te_empty_linux_sa() -> LinuxSigaction {
    LinuxSigaction {
        handler: 0,
        mask: [0u64; 16],
        flags: 0,
        pad: 0,
        restorer: 0,
    }
}

#[inline]
pub fn te_empty_darwin_sa() -> DarwinSigaction {
    DarwinSigaction {
        handler: 0,
        mask: 0,
        flags: 0,
    }
}

/// Signal-safe `SIGKILL` ABI probe buffer exclusive to `term_exit/abi.blood`.
#[inline]
pub fn te_linux_sigaction_probe_buf() -> LinuxSigaction {
    LinuxSigaction {
        handler: 0,
        mask: [0u64; 16],
        flags: LINUX_SA_PROBE_SENTINEL,
        pad: 0,
        restorer: 0,
    }
}

/// Signal-safe ABI tag decode from a completed `SIGKILL` probe exclusive to `term_exit/abi.blood`.
#[inline]
pub fn te_linux_sigaction_abi_tag(probe: LinuxSigaction) -> u32 {
    if probe.flags == LINUX_SA_PROBE_SENTINEL {
        LINUX_SA_ABI_BIONIC
    } else {
        LINUX_SA_ABI_GLIBC
    }
}

/// Signal-safe Linux/Bionic `sigaction` encode exclusive to `term_exit/abi.blood`.
#[inline]
pub fn te_linux_sigaction_encode(
    bionic: bool,
    act: Option<LinuxSigaction>,
) -> Option<LinuxSigaction> {
    match act {
        Some(want) => {
            if !bionic {
                return Some(want);
            }
            let mut mask: [u64; 16] = [0u64; 16];
            mask[0] = want.handler;
            mask[1] = want.mask[0];
            mask[2] = want.restorer;
            Some(LinuxSigaction {
                handler: want.flags as u32 as u64,
                mask,
                flags: 0,
                pad: 0,
                restorer: 0,
            })
        }
        None => None,
    }
}

/// Signal-safe Linux/Bionic `sigaction` decode exclusive to `term_exit/abi.blood`.
#[inline]
pub fn te_linux_sigaction_decode(bionic: bool, raw: LinuxSigaction) -> LinuxSigaction {
    if !bionic {
        return raw;
    }
    let mut mask: [u64; 16] = [0u64; 16];
    mask[0] = raw.mask[1];
    LinuxSigaction {
        handler: raw.mask[0],
        mask,
        flags: (raw.handler & 0xffff_ffff) as u32 as i32,
        pad: 0,
        restorer: raw.mask[2],
    }
}

/// Async-signal-safe Linux `sigaction(2)` over `TermExitSigSys`.
///
/// Calls only `@intrinsic`s, `TermExitSigSys.linux_sigaction`, shared constants, and its own
/// `te_linux_sigaction_*` helpers (zero `provide` blocks, zero closures, zero `root_at` edges,
/// and zero `priv fn` calls into `std/rt/linux_sigaction.blood`): `step_cone_ids` is
/// context-insensitive and `emit_direct_leaf_prefilter` rejects counted helpers outright, so
/// sharing even `@inline` helpers with `linux_sigaction_errno` would pull this signal-handler
/// path into `StepCount.Shared` TLS step checks whenever any `@budget` caller reaches
/// `linux_sigaction_errno`.
/// Returns `-1` on failure (with `errno` set on Linux, or without setting `errno` on non-Linux).
pub fn linux_sigaction_signal_safe(
    signo: i32,
    act: Option<LinuxSigaction>,
    old: &mut LinuxSigaction,
) -> i32 {
    if !linux() {
        return -1;
    }
    let slot = rt_root_addr::<RtRoot>().wrapping_add(ROOT_LINUX_SIGACTION_ABI);
    let mut tag = atomic_load_at::<u32>(slot, Ordering::Acquire);
    if tag == LINUX_SA_ABI_UNKNOWN {
        let mut probe = te_linux_sigaction_probe_buf();
        if sys::c_linux_sigaction(SIGKILL, None, &mut probe) != 0 {
            return -1;
        }
        tag = te_linux_sigaction_abi_tag(probe);
        let _ = atomic_cas_at::<u32>(
            slot,
            LINUX_SA_ABI_UNKNOWN,
            tag,
            Ordering::AcqRel,
            Ordering::Acquire,
        );
    }
    let bionic = tag == LINUX_SA_ABI_BIONIC;
    let native = te_linux_sigaction_encode(bionic, act);
    if sys::c_linux_sigaction(signo, native, old) != 0 {
        return -1;
    }
    *old = te_linux_sigaction_decode(bionic, *old);
    0
}

#[inline]
pub fn te_sigaction_set(signo: i32, handler: u64, flags: i32, mask: SigSet) -> i32 {
    if target_os() as u8 == 0 {
        let act: LinuxSigaction = LinuxSigaction {
            handler,
            mask: mask.words,
            flags,
            pad: 0,
            restorer: 0,
        };
        let mut dummy: LinuxSigaction = te_empty_linux_sa();
        linux_sigaction_signal_safe(signo, Some(act), &mut dummy)
    } else if target_os() as u8 == 1 {
        let act: DarwinSigaction = DarwinSigaction {
            handler,
            mask: (mask.words[0] & 0xFFFF_FFFF) as u32,
            flags,
        };
        let mut dummy: DarwinSigaction = te_empty_darwin_sa();
        sys::darwin_sigaction(signo, Some(act), &mut dummy)
    } else {
        -1
    }
}

/// Queries the current disposition of `signo`, returning `(ok, handler, flags)`.
#[inline]
pub fn te_sigaction_query(signo: i32) -> (bool, u64, i32) {
    if target_os() as u8 == 0 {
        let mut old: LinuxSigaction = te_empty_linux_sa();
        if linux_sigaction_signal_safe(signo, None, &mut old) == 0 {
            (true, old.handler, old.flags)
        } else {
            (false, 0, 0)
        }
    } else if target_os() as u8 == 1 {
        let mut old: DarwinSigaction = te_empty_darwin_sa();
        if sys::darwin_sigaction(signo, None, &mut old) == 0 {
            (true, old.handler, old.flags)
        } else {
            (false, 0, 0)
        }
    } else {
        (false, 0, 0)
    }
}

/// Queries `signo` and saves its full raw `struct sigaction` into `dst_addr`. Returns
/// `(ok, handler, flags)`. Called only outside signal context (`te_scope`).
pub fn te_sigaction_save(signo: i32, dst_addr: u64) -> (bool, u64, i32) {
    if target_os() as u8 == 0 {
        let mut old: LinuxSigaction = te_empty_linux_sa();
        if linux_sigaction_signal_safe(signo, None, &mut old) != 0 {
            return (false, 0, 0);
        }
        rt_store_u64(dst_addr, 0, old.handler);
        for i in 0u64..16 {
            rt_store_u64(
                dst_addr,
                8u64.wrapping_add(i.wrapping_mul(8)),
                old.mask[i as usize],
            );
        }
        atomic_store_at::<u32>(
            dst_addr.wrapping_add(136),
            old.flags as u32,
            Ordering::Relaxed,
        );
        atomic_store_at::<u32>(
            dst_addr.wrapping_add(140),
            old.pad as u32,
            Ordering::Relaxed,
        );
        rt_store_u64(dst_addr, 144, old.restorer);
        (true, old.handler, old.flags)
    } else if target_os() as u8 == 1 {
        let mut old: DarwinSigaction = te_empty_darwin_sa();
        if sys::darwin_sigaction(signo, None, &mut old) != 0 {
            return (false, 0, 0);
        }
        rt_store_u64(dst_addr, 0, old.handler);
        atomic_store_at::<u32>(dst_addr.wrapping_add(8), old.mask, Ordering::Relaxed);
        atomic_store_at::<u32>(
            dst_addr.wrapping_add(12),
            old.flags as u32,
            Ordering::Relaxed,
        );
        (true, old.handler, old.flags)
    } else {
        (false, 0, 0)
    }
}

/// Installs a previously saved raw `struct sigaction` from `src_addr`. Called only outside
/// signal context (`te_unscope`).
pub fn te_sigaction_restore(signo: i32, src_addr: u64) -> i32 {
    if target_os() as u8 == 0 {
        let mut mask: [u64; 16] = [0u64; 16];
        for i in 0u64..16 {
            mask[i as usize] = rt_load_u64(src_addr, 8u64.wrapping_add(i.wrapping_mul(8)));
        }
        let act: LinuxSigaction = LinuxSigaction {
            handler: rt_load_u64(src_addr, 0),
            mask,
            flags: atomic_load_at::<u32>(src_addr.wrapping_add(136), Ordering::Relaxed) as i32,
            pad: atomic_load_at::<u32>(src_addr.wrapping_add(140), Ordering::Relaxed) as i32,
            restorer: rt_load_u64(src_addr, 144),
        };
        let mut dummy: LinuxSigaction = te_empty_linux_sa();
        linux_sigaction_signal_safe(signo, Some(act), &mut dummy)
    } else if target_os() as u8 == 1 {
        let act: DarwinSigaction = DarwinSigaction {
            handler: rt_load_u64(src_addr, 0),
            mask: atomic_load_at::<u32>(src_addr.wrapping_add(8), Ordering::Relaxed),
            flags: atomic_load_at::<u32>(src_addr.wrapping_add(12), Ordering::Relaxed) as i32,
        };
        let mut dummy: DarwinSigaction = te_empty_darwin_sa();
        sys::darwin_sigaction(signo, Some(act), &mut dummy)
    } else {
        -1
    }
}

#[inline]
pub fn te_zero_termios() -> TtyMode {
    TtyMode { words: [0u64; 9] }
}

#[inline]
pub fn te_load_termios(base: u64, off: u64) -> TtyMode {
    TtyMode {
        words: [
            rt_load_u64(base, off),
            rt_load_u64(base, off.wrapping_add(8)),
            rt_load_u64(base, off.wrapping_add(16)),
            rt_load_u64(base, off.wrapping_add(24)),
            rt_load_u64(base, off.wrapping_add(32)),
            rt_load_u64(base, off.wrapping_add(40)),
            rt_load_u64(base, off.wrapping_add(48)),
            rt_load_u64(base, off.wrapping_add(56)),
            rt_load_u64(base, off.wrapping_add(64)),
        ],
    }
}

#[inline]
pub fn te_store_termios(base: u64, off: u64, m: TtyMode) {
    rt_store_u64(base, off, m.words[0]);
    rt_store_u64(base, off.wrapping_add(8), m.words[1]);
    rt_store_u64(base, off.wrapping_add(16), m.words[2]);
    rt_store_u64(base, off.wrapping_add(24), m.words[3]);
    rt_store_u64(base, off.wrapping_add(32), m.words[4]);
    rt_store_u64(base, off.wrapping_add(40), m.words[5]);
    rt_store_u64(base, off.wrapping_add(48), m.words[6]);
    rt_store_u64(base, off.wrapping_add(56), m.words[7]);
    rt_store_u64(base, off.wrapping_add(64), m.words[8]);
}

#[inline]
pub fn te_copy_termios(dst: u64, doff: u64, src: u64, soff: u64) {
    rt_store_u64(dst, doff, rt_load_u64(src, soff));
    rt_store_u64(
        dst,
        doff.wrapping_add(8),
        rt_load_u64(src, soff.wrapping_add(8)),
    );
    rt_store_u64(
        dst,
        doff.wrapping_add(16),
        rt_load_u64(src, soff.wrapping_add(16)),
    );
    rt_store_u64(
        dst,
        doff.wrapping_add(24),
        rt_load_u64(src, soff.wrapping_add(24)),
    );
    rt_store_u64(
        dst,
        doff.wrapping_add(32),
        rt_load_u64(src, soff.wrapping_add(32)),
    );
    rt_store_u64(
        dst,
        doff.wrapping_add(40),
        rt_load_u64(src, soff.wrapping_add(40)),
    );
    rt_store_u64(
        dst,
        doff.wrapping_add(48),
        rt_load_u64(src, soff.wrapping_add(48)),
    );
    rt_store_u64(
        dst,
        doff.wrapping_add(56),
        rt_load_u64(src, soff.wrapping_add(56)),
    );
    rt_store_u64(
        dst,
        doff.wrapping_add(64),
        rt_load_u64(src, soff.wrapping_add(64)),
    );
}

/// Async-signal-safe structural equality on POSIX `termios` fields (skipping struct padding and
/// masking kernel-managed `PENDIN`) so a partial `tcsetattr(TCSANOW)` is rejected. Callers
/// zero-initialize `a` and `b` via [[te_zero_termios]] before `tcgetattr`.
pub fn te_termios_eq(a: TtyMode, b: TtyMode) -> bool {
    if target_os() as u8 == 0 {
        // Linux (x86_64 and aarch64): iflag@0 (u32), oflag@4 (u32), cflag@8 (u32), lflag@12 (u32),
        // c_line@16 (u8, ignored), c_cc@17..49 (32 bytes = NCCS).
        let lmask: u64 = 0xFFFF_FFFF & (TE_LINUX_PENDIN ^ 0xFFFF_FFFF);
        if a.words[0] != b.words[0] {
            return false;
        }
        if (a.words[1] & 0xFFFF_FFFF) != (b.words[1] & 0xFFFF_FFFF) {
            return false;
        }
        if ((a.words[1] >> 32u64) & lmask) != ((b.words[1] >> 32u64) & lmask) {
            return false;
        }
        if sys::linux_cfgetispeed(a) != sys::linux_cfgetispeed(b) {
            return false;
        }
        if sys::linux_cfgetospeed(a) != sys::linux_cfgetospeed(b) {
            return false;
        }
        if (a.words[2] >> 8u64) != (b.words[2] >> 8u64) {
            return false;
        }
        if a.words[3] != b.words[3] {
            return false;
        }
        if a.words[4] != b.words[4] {
            return false;
        }
        if a.words[5] != b.words[5] {
            return false;
        }
        (a.words[6] & 0xFF) == (b.words[6] & 0xFF)
    } else if target_os() as u8 == 1 {
        // Darwin (arm64 and x86_64): iflag@0, oflag@8, cflag@16, lflag@24 (all u64),
        // c_cc@32..52 (20 bytes = NCCS).
        let lmask: u64 = TE_DARWIN_PENDIN ^ 0xFFFF_FFFF_FFFF_FFFF;
        if a.words[0] != b.words[0] {
            return false;
        }
        if a.words[1] != b.words[1] {
            return false;
        }
        if a.words[2] != b.words[2] {
            return false;
        }
        if (a.words[3] & lmask) != (b.words[3] & lmask) {
            return false;
        }
        if sys::darwin_cfgetispeed(a) != sys::darwin_cfgetispeed(b) {
            return false;
        }
        if sys::darwin_cfgetospeed(a) != sys::darwin_cfgetospeed(b) {
            return false;
        }
        if a.words[4] != b.words[4] {
            return false;
        }
        if a.words[5] != b.words[5] {
            return false;
        }
        (a.words[6] & 0xFFFF_FFFF) == (b.words[6] & 0xFFFF_FFFF)
    } else {
        false
    }
}

/// Drains a thread-directed `SIGPIPE` raised while `SIGPIPE` was blocked on this thread.
/// Mirrors `th_drain_sigpipe` in `std/rt/term_exit/host.blood` (Linux non-blocking `sigtimedwait` on
/// `EPIPE` or short write; Darwin `sigwait` strictly on `EPIPE` with `SIGPIPE` pending).
pub fn te_drain_sigpipe(set: SigSet, had: bool, saw_epipe: bool, saw_short: bool) {
    if had || target_os() as u8 >= 2 {
        return;
    }
    if target_os() as u8 == 0 {
        if saw_epipe || saw_short {
            let zero: Timespec = Timespec { sec: 0, nsec: 0 };
            loop {
                let rc: i32 = sys::sigtimedwait(set, 0, zero);
                if rc >= 0 || te_get_errno() != libc::EINTR {
                    break;
                }
            }
        }
    } else if target_os() as u8 == 1 {
        let mut pending: SigSet = te_sigset_empty();
        if saw_epipe && sys::sigpending(&mut pending) == 0 && te_sigset_has(pending, SIGPIPE) {
            let mut sig: i32 = 0;
            let _ = sys::sigwait(set, &mut sig);
        }
    }
}
