//! Translated from `std/rt/term_exit/abi.blood`.
use super::*;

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
