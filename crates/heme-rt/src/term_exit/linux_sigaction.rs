//! Translated from `std/rt/linux_sigaction.blood`.
use super::*;

/// `sa_flags` sentinel written into a `SIGKILL` query before calling `sigaction(2)`.
pub const LINUX_SA_PROBE_SENTINEL: i32 = -1;

/// Cached `RtRoot[ROOT_LINUX_SIGACTION_ABI]` states: `0` unset, `1` glibc/musl, `2` Bionic LP64.
pub const LINUX_SA_ABI_UNKNOWN: u32 = 0;

pub const LINUX_SA_ABI_GLIBC: u32 = 1;

pub const LINUX_SA_ABI_BIONIC: u32 = 2;

/// `act` in Bionic's little-endian LP64 `struct sigaction` (Android): `sa_flags` at 0,
/// `sa_handler` at 8, an 8-byte `sa_mask` at 16, and `sa_restorer` at 24, held in the leading
/// words of the glibc struct.
#[inline]
pub fn to_bionic_sigaction(act: LinuxSigaction) -> LinuxSigaction {
    let mut mask: [u64; 16] = [0u64; 16];
    mask[0] = act.handler;
    mask[1] = act.mask[0];
    mask[2] = act.restorer;
    LinuxSigaction {
        handler: act.flags as u32 as u64,
        mask,
        flags: 0,
        pad: 0,
        restorer: 0,
    }
}

/// Reads back what Bionic wrote over `raw`, ignoring the 4 padding bytes after `sa_flags`.
#[inline]
pub fn from_bionic_sigaction(raw: LinuxSigaction) -> LinuxSigaction {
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

/// Pre-filled `LinuxSigaction` buffer for a `SIGKILL` ABI layout probe.
#[inline]
pub fn linux_sigaction_probe_buf() -> LinuxSigaction {
    LinuxSigaction {
        handler: 0,
        mask: [0u64; 16],
        flags: LINUX_SA_PROBE_SENTINEL,
        pad: 0,
        restorer: 0,
    }
}

/// Encodes `act` for `sigaction(2)` in Bionic (`bionic == true`) or glibc/musl layout.
#[inline]
pub fn linux_sigaction_encode(bionic: bool, act: Option<LinuxSigaction>) -> Option<LinuxSigaction> {
    match act {
        Some(want) => Some(if bionic {
            to_bionic_sigaction(want)
        } else {
            want
        }),
        None => None,
    }
}

/// Decodes `raw` from `sigaction(2)` in Bionic (`bionic == true`) or glibc/musl layout.
#[inline]
pub fn linux_sigaction_decode(bionic: bool, raw: LinuxSigaction) -> LinuxSigaction {
    if bionic {
        from_bionic_sigaction(raw)
    } else {
        raw
    }
}

/// Maps a completed `SIGKILL` probe buffer to its cached ABI tag (`LINUX_SA_ABI_BIONIC` or
/// `LINUX_SA_ABI_GLIBC`).
#[inline]
pub fn linux_sigaction_abi_tag(probe: LinuxSigaction) -> u32 {
    if probe.flags == LINUX_SA_PROBE_SENTINEL {
        LINUX_SA_ABI_BIONIC
    } else {
        LINUX_SA_ABI_GLIBC
    }
}

/// Reads the cached `RtRoot[ROOT_LINUX_SIGACTION_ABI]` tag (`0` unset, `1` glibc/musl, `2` Bionic)
/// via `rt_root_addr<RtRoot>()` for normal-context and post-`fork` callers.
#[inline]
pub fn linux_sigaction_abi_load() -> u32 {
    atomic_load_at::<u32>(
        rt_root_addr::<RtRoot>().wrapping_add(ROOT_LINUX_SIGACTION_ABI),
        Ordering::Acquire,
    )
}

/// Publishes `tag` into `RtRoot[ROOT_LINUX_SIGACTION_ABI]` on the first `0 -> tag` transition
/// via `rt_root_addr<RtRoot>()` for normal-context and post-`fork` callers.
#[inline]
pub fn linux_sigaction_abi_publish(tag: u32) {
    let _ = atomic_cas_at::<u32>(
        rt_root_addr::<RtRoot>().wrapping_add(ROOT_LINUX_SIGACTION_ABI),
        LINUX_SA_ABI_UNKNOWN,
        tag,
        Ordering::AcqRel,
        Ordering::Acquire,
    );
}

/// Probes immutable `SIGKILL` through `raw` and returns the classified ABI tag, or
/// `LINUX_SA_ABI_UNKNOWN` when `raw` fails.
#[inline]
pub fn linux_sigaction_probe(
    mut raw: impl FnMut(i32, Option<LinuxSigaction>, &mut LinuxSigaction) -> i32,
) -> u32 {
    let mut probe = linux_sigaction_probe_buf();
    if raw(SIGKILL, None, &mut probe) != 0 {
        return LINUX_SA_ABI_UNKNOWN;
    }
    linux_sigaction_abi_tag(probe)
}

/// Shared probe-and-dispatch state machine for Linux `sigaction(2)`.
/// When `cache == LINUX_SA_ABI_UNKNOWN`, queries immutable `SIGKILL` through `raw` to distinguish
/// glibc/musl from Bionic LP64; if the probe fails, returns `-1` immediately (leaving `cache`
/// unset and skipping the target call) so Bionic never receives a malformed glibc-layout action.
pub fn linux_sigaction_core(
    cache: &mut u32,
    signo: i32,
    act: Option<LinuxSigaction>,
    old: &mut LinuxSigaction,
    mut raw: impl FnMut(i32, Option<LinuxSigaction>, &mut LinuxSigaction) -> i32,
) -> i32 {
    let mut tag = *cache;
    if tag == LINUX_SA_ABI_UNKNOWN {
        tag = linux_sigaction_probe(&mut raw);
        if tag == LINUX_SA_ABI_UNKNOWN {
            return -1;
        }
        *cache = tag;
    }
    let bionic = tag == LINUX_SA_ABI_BIONIC;
    let native = linux_sigaction_encode(bionic, act);
    if raw(signo, native, old) != 0 {
        return -1;
    }
    *old = linux_sigaction_decode(bionic, *old);
    0
}

/// [[linux_sigaction]] for normal-context callers: returns `0` or the errno (`ENOSYS` off Linux).
pub fn linux_sigaction_errno(
    signo: i32,
    act: Option<LinuxSigaction>,
    old: &mut LinuxSigaction,
) -> i32 {
    if !linux() {
        return libc::ENOSYS;
    }
    let rc = { linux_sigaction(signo, act, old) };
    if rc == 0 {
        0
    } else {
        rt_posix_errno(libc::EINVAL)
    }
}
