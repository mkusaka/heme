//! Hardware-only SHA-512 block compression, following the native ARM schedule.
//! Unsupported targets leave the checked standard library's software path intact.

use crate::Slice;

/// Compress only complete blocks. Returning false leaves the state untouched so
/// the checked Blood caller can take its normal software path.
pub fn try_sha512_blocks(state: Slice<u64>, bytes: Slice<u8>) -> bool {
    #[cfg(all(
        target_arch = "aarch64",
        any(target_os = "macos", target_os = "linux", target_os = "android")
    ))]
    {
        if !arm::available() {
            return false;
        }
        let len = bytes.len & !127;
        if len == 0 {
            return true;
        }
        if len > isize::MAX as u64 {
            crate::memory::views::invalid_raw_parts();
        }
        let home = state.data.project::<[u64; 8]>(0);
        let mut words = home.read();
        {
            // SAFETY: The decoded BIR lends the complete input blocks and proves their
            // initialized extent. `words` is independent, and the CPU probe above
            // verifies the instruction features used by the compressor.
            unsafe {
                let input = core::slice::from_raw_parts(bytes.data.as_raw(), len as usize);
                arm::compress(&mut words, input.as_chunks::<128>().0);
            }
        }
        home.write(words);
        for word in &mut words {
            // SAFETY: These initialized local words have exclusive storage.
            unsafe { core::ptr::write_volatile(word, 0) };
        }
        true
    }
    #[cfg(not(all(
        target_arch = "aarch64",
        any(target_os = "macos", target_os = "linux", target_os = "android")
    )))]
    {
        let _ = (state, bytes);
        false
    }
}

#[cfg(all(
    target_arch = "aarch64",
    any(target_os = "macos", target_os = "linux", target_os = "android")
))]
mod arm {
    use core::arch::aarch64::*;
    use std::sync::OnceLock;

    pub(super) fn available() -> bool {
        static HAVE: OnceLock<bool> = OnceLock::new();
        *HAVE.get_or_init(have_features)
    }

    #[cfg(target_os = "macos")]
    fn have_features() -> bool {
        use core::ffi::{CStr, c_char, c_int, c_void};
        unsafe extern "C" {
            fn sysctlbyname(
                name: *const c_char,
                old: *mut c_void,
                oldlen: *mut usize,
                new: *const c_void,
                newlen: usize,
            ) -> c_int;
        }
        fn present(name: &CStr) -> bool {
            let mut result = 0i32;
            let mut size = core::mem::size_of_val(&result);
            // SAFETY: The feature name is terminated and the output cell and its
            // size remain live for this read-only sysctl query.
            let status = unsafe {
                sysctlbyname(
                    name.as_ptr(),
                    (&mut result as *mut i32).cast(),
                    &mut size,
                    core::ptr::null(),
                    0,
                )
            };
            status == 0 && size == core::mem::size_of::<i32>() && result == 1
        }
        present(c"hw.optional.arm.FEAT_SHA3") && present(c"hw.optional.arm.FEAT_SHA512")
    }

    #[cfg(any(target_os = "linux", target_os = "android"))]
    fn have_features() -> bool {
        unsafe extern "C" {
            fn getauxval(kind: u64) -> u64;
        }
        const AT_HWCAP: u64 = 16;
        const FEATURES: u64 = (1 << 17) | (1 << 21);
        // SAFETY: This is the target's read-only ELF auxiliary-vector query.
        unsafe { getauxval(AT_HWCAP) & FEATURES == FEATURES }
    }

    /// Paired rounds with the same eight rolling schedule vectors as native LLVM.
    ///
    /// # Safety
    /// The processor must support SHA-3 and SHA-512 instructions.
    #[target_feature(enable = "sha3")]
    pub(super) unsafe fn compress(state: &mut [u64; 8], blocks: &[[u8; 128]]) {
        // SAFETY: All vector loads/stores are in bounds of the complete arrays, and
        // the caller verified the required instructions on this processor.
        unsafe {
            let mut chain: [uint64x2_t; 4] =
                core::array::from_fn(|i| vld1q_u64(state.as_ptr().add(2 * i)));
            for block in blocks {
                let mut w: [uint64x2_t; 8] = core::array::from_fn(|i| {
                    vreinterpretq_u64_u8(vrev64q_u8(vld1q_u8(block.as_ptr().add(16 * i))))
                });
                let [mut ab, mut cd, mut ef, mut gh] = chain;
                for pair in 0..40 {
                    let i = pair & 7;
                    let wk = vaddq_u64(w[i], vld1q_u64(K.as_ptr().add(pair * 2)));
                    let sum = vaddq_u64(gh, vextq_u64::<1>(wk, wk));
                    let h = vsha512hq_u64(sum, vextq_u64::<1>(ef, gh), vextq_u64::<1>(cd, ef));
                    (gh, ef, cd, ab) = (ef, vaddq_u64(cd, h), ab, vsha512h2q_u64(h, cd, ab));
                    if pair < 32 {
                        let next = vsha512su0q_u64(w[i], w[(i + 1) & 7]);
                        let mid = vextq_u64::<1>(w[(i + 4) & 7], w[(i + 5) & 7]);
                        w[i] = vsha512su1q_u64(next, w[(i + 7) & 7], mid);
                    }
                }
                for (slot, value) in chain.iter_mut().zip([ab, cd, ef, gh]) {
                    *slot = vaddq_u64(*slot, value);
                }
            }
            for (i, value) in chain.into_iter().enumerate() {
                vst1q_u64(state.as_mut_ptr().add(2 * i), value);
            }
        }
    }
    // FIPS 180-4 §4.2.3, in the native schedule order.
    const K: [u64; 80] = [
        0x428a2f98d728ae22,
        0x7137449123ef65cd,
        0xb5c0fbcfec4d3b2f,
        0xe9b5dba58189dbbc,
        0x3956c25bf348b538,
        0x59f111f1b605d019,
        0x923f82a4af194f9b,
        0xab1c5ed5da6d8118,
        0xd807aa98a3030242,
        0x12835b0145706fbe,
        0x243185be4ee4b28c,
        0x550c7dc3d5ffb4e2,
        0x72be5d74f27b896f,
        0x80deb1fe3b1696b1,
        0x9bdc06a725c71235,
        0xc19bf174cf692694,
        0xe49b69c19ef14ad2,
        0xefbe4786384f25e3,
        0x0fc19dc68b8cd5b5,
        0x240ca1cc77ac9c65,
        0x2de92c6f592b0275,
        0x4a7484aa6ea6e483,
        0x5cb0a9dcbd41fbd4,
        0x76f988da831153b5,
        0x983e5152ee66dfab,
        0xa831c66d2db43210,
        0xb00327c898fb213f,
        0xbf597fc7beef0ee4,
        0xc6e00bf33da88fc2,
        0xd5a79147930aa725,
        0x06ca6351e003826f,
        0x142929670a0e6e70,
        0x27b70a8546d22ffc,
        0x2e1b21385c26c926,
        0x4d2c6dfc5ac42aed,
        0x53380d139d95b3df,
        0x650a73548baf63de,
        0x766a0abb3c77b2a8,
        0x81c2c92e47edaee6,
        0x92722c851482353b,
        0xa2bfe8a14cf10364,
        0xa81a664bbc423001,
        0xc24b8b70d0f89791,
        0xc76c51a30654be30,
        0xd192e819d6ef5218,
        0xd69906245565a910,
        0xf40e35855771202a,
        0x106aa07032bbd1b8,
        0x19a4c116b8d2d0c8,
        0x1e376c085141ab53,
        0x2748774cdf8eeb99,
        0x34b0bcb5e19b48a8,
        0x391c0cb3c5c95a63,
        0x4ed8aa4ae3418acb,
        0x5b9cca4f7763e373,
        0x682e6ff3d6b2b8a3,
        0x748f82ee5defb2fc,
        0x78a5636f43172f60,
        0x84c87814a1f0ab72,
        0x8cc702081a6439ec,
        0x90befffa23631e28,
        0xa4506cebde82bde9,
        0xbef9a3f7b2c67915,
        0xc67178f2e372532b,
        0xca273eceea26619c,
        0xd186b8c721c0c207,
        0xeada7dd6cde0eb1e,
        0xf57d4f7fee6ed178,
        0x06f067aa72176fba,
        0x0a637dc5a2c898a6,
        0x113f9804bef90dae,
        0x1b710b35131c471b,
        0x28db77f523047d84,
        0x32caab7b40c72493,
        0x3c9ebe0a15c9bebc,
        0x431d67c49c100d4c,
        0x4cc5d4becb3e42b6,
        0x597f299cfc657e2a,
        0x5fcb6fab3ad6faec,
        0x6c44198c4a475817,
    ];
}

#[cfg(test)]
mod tests {
    use super::try_sha512_blocks;
    use crate::{P, Slice, Slot};

    #[test]
    fn checked_slice_keeps_the_hardware_flag_and_ignores_trailing_bytes() {
        let initial: [u64; 9] = [
            0x6a09e667f3bcc908,
            0xbb67ae8584caa73b,
            0x3c6ef372fe94f82b,
            0xa54ff53a5f1d36f1,
            0x510e527fade682d1,
            0x9b05688c2b3e6c1f,
            0x1f83d9abfb41bd6b,
            0x5be0cd19137e2179,
            0xdeadbeef,
        ];
        let state = Slot::with(initial);
        let words = Slice {
            data: state.ptr().project(0),
            len: 9,
        };
        let mut input = [0u8; 131];
        input[..4].copy_from_slice(b"abc\x80");
        input[127] = 24;
        input[128..].fill(0x5a);
        let data = P::from_raw(input.as_mut_ptr());
        let available = try_sha512_blocks(words, Slice { data, len: 127 });
        assert_eq!(state.ptr().read(), initial);
        assert_eq!(
            try_sha512_blocks(words, Slice { data, len: 131 }),
            available
        );
        if cfg!(all(target_arch = "aarch64", target_os = "macos")) {
            assert!(available, "Apple Silicon exposes SHA-512");
        }
        let want = if available {
            [
                0xddaf35a193617aba,
                0xcc417349ae204131,
                0x12e6fa4e89a97ea2,
                0x0a9eeee64b55d39a,
                0x2192992a274fc1a8,
                0x36ba3c23a3feebbd,
                0x454d4423643ce80e,
                0x2a9ac94fa54ca49f,
                0xdeadbeef,
            ]
        } else {
            initial
        };
        assert_eq!(state.ptr().read(), want);
    }
}
