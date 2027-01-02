//! Checked `CpuHas` feature words, using LLVM Blood's CPUID/XCR0 rules.

use core::sync::atomic::{AtomicU32, Ordering};

const INITIALIZED: u32 = 1 << 31;

/// Cache for one compiled unit. The compiler selects which reported features
/// are allowed by its target attributes before issuing a query.
pub struct CpuFeatures(AtomicU32);

impl CpuFeatures {
    pub const fn new() -> Self {
        Self(AtomicU32::new(0))
    }

    #[inline]
    pub fn has(&self, requested: u16, allowed: u16) -> bool {
        if allowed == 0 {
            return false;
        }
        let mut word = self.0.load(Ordering::Relaxed);
        if word & INITIALIZED == 0 {
            word = INITIALIZED | u32::from(detect());
            self.0.store(word, Ordering::Relaxed);
        }
        let requested = u32::from(requested);
        requested != 0 && word & u32::from(allowed) & requested == requested
    }
}

impl Default for CpuFeatures {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(target_arch = "x86_64")]
#[cold]
#[inline(never)]
fn detect() -> u16 {
    use core::arch::x86_64::{__cpuid_count, _xgetbv};

    let max_leaf = __cpuid_count(0, 0).eax;
    if max_leaf == 0 {
        return 0;
    }
    let leaf1 = __cpuid_count(1, 0).ecx;
    let ext = if max_leaf >= 7 && x86::has_avx_state(leaf1) {
        // SAFETY: the exact native prerequisite predicate requires XSAVE and
        // OSXSAVE. The latter means the OS enabled XGETBV; XCR0 is the valid index.
        let xcr0 = unsafe { _xgetbv(0) };
        if xcr0 & x86::YMM_STATE == x86::YMM_STATE {
            let leaf7 = __cpuid_count(7, 0);
            Some(x86::Extended {
                xcr0,
                ebx: leaf7.ebx,
                ecx: leaf7.ecx,
            })
        } else {
            None
        }
    } else {
        None
    };
    x86::bits(leaf1, ext)
}

#[cfg(not(target_arch = "x86_64"))]
fn detect() -> u16 {
    0
}

#[cfg(any(target_arch = "x86_64", test))]
mod x86 {
    // Mirrors compiler/codegen/simd_target.blood's feature word.
    pub(super) const AVX512_V4: u16 = 1 << 0;
    const AVX512_VNNI: u16 = 1 << 1;
    const AVX512_VBMI2: u16 = 1 << 2;
    const AVX512_BITALG: u16 = 1 << 3;
    const AVX512_VBMI: u16 = 1 << 4;
    pub(super) const AES: u16 = 1 << 5;
    pub(super) const VAES: u16 = 1 << 6;

    const LEAF1_AES: u32 = 1 << 25;
    const LEAF1_AVX: u32 =
        (1 << 0) | (1 << 9) | (1 << 19) | (1 << 20) | (1 << 26) | (1 << 27) | (1 << 28);
    const LEAF1_V4: u32 = LEAF1_AVX | (1 << 12) | (1 << 29);
    const LEAF7_AVX2: u32 = 1 << 5;
    const LEAF7_V4: u32 = LEAF7_AVX2 | (1 << 16) | (1 << 17) | (1 << 28) | (1 << 30) | (1 << 31);
    pub(super) const YMM_STATE: u64 = (1 << 1) | (1 << 2);
    const ZMM_STATE: u64 = YMM_STATE | (1 << 5) | (1 << 6) | (1 << 7);

    pub(super) struct Extended {
        pub(super) xcr0: u64,
        pub(super) ebx: u32,
        pub(super) ecx: u32,
    }

    pub(super) fn has_avx_state(leaf1_ecx: u32) -> bool {
        leaf1_ecx & LEAF1_AVX == LEAF1_AVX
    }

    pub(super) fn bits(leaf1_ecx: u32, ext: Option<Extended>) -> u16 {
        let mut value = if leaf1_ecx & LEAF1_AES != 0 { AES } else { 0 };
        let Some(ext) = ext else { return value };
        if !has_avx_state(leaf1_ecx) || ext.xcr0 & YMM_STATE != YMM_STATE {
            return value;
        }
        if value & AES != 0 && ext.ebx & LEAF7_AVX2 != 0 && ext.ecx & (1 << 9) != 0 {
            value |= VAES;
        }
        if leaf1_ecx & LEAF1_V4 != LEAF1_V4
            || ext.xcr0 & ZMM_STATE != ZMM_STATE
            || ext.ebx & LEAF7_V4 != LEAF7_V4
        {
            return value;
        }
        value |= AVX512_V4;
        for (mask, feature) in [
            (1 << 11, AVX512_VNNI),
            (1 << 6, AVX512_VBMI2),
            (1 << 12, AVX512_BITALG),
            (1 << 1, AVX512_VBMI),
        ] {
            if ext.ecx & mask != 0 {
                value |= feature;
            }
        }
        value
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn lack_of_extended_leaf_or_os_state_still_allows_the_legacy_aes_bit() {
            assert_eq!(bits(0, None), 0);
            assert_eq!(bits(LEAF1_AES | LEAF1_V4, None), AES);
            for xcr0 in [0, 2, 4, (1 << 5) | (1 << 6) | (1 << 7)] {
                assert_eq!(
                    bits(
                        LEAF1_AES | LEAF1_V4,
                        Some(Extended {
                            xcr0,
                            ebx: LEAF7_V4,
                            ecx: u32::MAX
                        })
                    ),
                    AES
                );
            }
            let no_osxsave = (LEAF1_AES | LEAF1_V4) & !(1 << 27);
            assert_eq!(
                bits(
                    no_osxsave,
                    Some(Extended {
                        xcr0: ZMM_STATE,
                        ebx: LEAF7_V4,
                        ecx: u32::MAX
                    })
                ),
                AES
            );
        }

        #[test]
        fn vaes_needs_only_ymm_state_but_each_avx512_extension_needs_the_v4_base() {
            let leaf1 = LEAF1_AES | LEAF1_AVX;
            assert_eq!(
                bits(
                    leaf1,
                    Some(Extended {
                        xcr0: YMM_STATE,
                        ebx: LEAF7_AVX2,
                        ecx: 1 << 9
                    })
                ),
                AES | VAES
            );
            assert_eq!(
                bits(
                    LEAF1_V4,
                    Some(Extended {
                        xcr0: YMM_STATE,
                        ebx: LEAF7_V4,
                        ecx: u32::MAX
                    })
                ),
                0
            );
            for (cpuid, word) in [
                (1 << 11, AVX512_VNNI),
                (1 << 6, AVX512_VBMI2),
                (1 << 12, AVX512_BITALG),
                (1 << 1, AVX512_VBMI),
            ] {
                assert_eq!(
                    bits(
                        LEAF1_V4,
                        Some(Extended {
                            xcr0: ZMM_STATE,
                            ebx: LEAF7_V4,
                            ecx: cpuid
                        })
                    ),
                    AVX512_V4 | word
                );
                assert_eq!(
                    bits(
                        LEAF1_V4,
                        Some(Extended {
                            xcr0: ZMM_STATE,
                            ebx: LEAF7_V4 & !(1 << 31),
                            ecx: cpuid
                        })
                    ),
                    0
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{CpuFeatures, INITIALIZED, x86};
    use core::sync::atomic::{AtomicU32, Ordering};

    #[test]
    fn a_disabled_target_never_starts_probing() {
        let probe = CpuFeatures::new();
        assert!(!probe.has(x86::AVX512_V4, 0));
        assert_eq!(probe.0.load(Ordering::Relaxed), 0);
    }

    #[test]
    fn masks_require_every_requested_bit_and_zero_is_false() {
        let bits = x86::AVX512_V4 | x86::AES | x86::VAES;
        let cached = CpuFeatures(AtomicU32::new(INITIALIZED | u32::from(bits)));
        assert!(cached.has(x86::AES | x86::VAES, bits));
        assert!(!cached.has(0, bits));
        assert!(!cached.has(x86::VAES, x86::AES));
        assert!(!cached.has(bits, 0));
        assert!(!cached.has(x86::AES | (1 << 15), u16::MAX));
    }
}
