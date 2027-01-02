//! The native hardware AES-CTR operation consumes pre-expanded round keys.
//! It keeps the first twelve counter bytes and increments the last word in big endian.

use crate::Slice;

#[cfg(target_endian = "little")]
fn counter_block(mut nonce: [u8; 16], counter: u32) -> [u8; 16] {
    nonce[12..].copy_from_slice(&counter.to_be_bytes());
    nonce
}

#[cfg(target_endian = "little")]
fn xor_block(plain: [u8; 16], stream: [u8; 16]) -> [u8; 16] {
    core::array::from_fn(|i| plain[i] ^ stream[i])
}

// Use complete four-block input groups before any stores, then one-block and
// byte tails. Exact src == dst keeps the same semantics as the native helper.
#[cfg(target_endian = "little")]
macro_rules! ctr_loop {
    ($n:ident, $dst:ident, $iv:ident, $src:ident, $keys:ident, $enc:ident) => {{
        let nonce = $iv.data.project::<[u8; 16]>(0).read();
        let mut counter = u32::from_be_bytes(nonce[12..].try_into().unwrap());
        let mut offset = 0usize;
        let len = $src.len as usize;
        while len - offset >= 64 {
            let plain: [[u8; 16]; 4] = $src.data.project(offset).read();
            let input =
                core::array::from_fn(|i| counter_block(nonce, counter.wrapping_add(i as u32)));
            let stream = $enc::<$n, 4>(input, &$keys);
            let output: [[u8; 16]; 4] = core::array::from_fn(|i| xor_block(plain[i], stream[i]));
            $dst.data.project(offset).write(output);
            offset += 64;
            counter = counter.wrapping_add(4);
        }
        while len - offset >= 16 {
            let plain = $src.data.project::<[u8; 16]>(offset).read();
            let [stream] = $enc::<$n, 1>([counter_block(nonce, counter)], &$keys);
            $dst.data
                .project::<[u8; 16]>(offset)
                .write(xor_block(plain, stream));
            offset += 16;
            counter = counter.wrapping_add(1);
        }
        if offset < len {
            let [stream] = $enc::<$n, 1>([counter_block(nonce, counter)], &$keys);
            for (i, &key) in stream[..len - offset].iter().enumerate() {
                let plain = $src.data.element(offset + i).read();
                $dst.data.element(offset + i).write(plain ^ key);
            }
        }
    }};
}

/// Returning false leaves the destination untouched for the Blood fallback.
/// The lowering performs all native shape checks before calling this helper.
pub fn try_aes_ctr_xor(dst: Slice<u8>, keys: Slice<u8>, iv: Slice<u8>, src: Slice<u8>) -> bool {
    #[cfg(all(
        target_endian = "little",
        target_arch = "aarch64",
        any(
            target_os = "macos",
            target_os = "linux",
            target_os = "android",
            target_os = "windows"
        )
    ))]
    {
        if !std::arch::is_aarch64_feature_detected!("aes") {
            return false;
        }
        if src.len != 0 {
            // SAFETY: The CPU supports AES and BIR checked writable/readable slices,
            // the IV, and the key schedule length. The helper uses no aliased refs.
            unsafe { arm::run(dst, keys, iv, src) };
        }
        return true;
    }
    #[cfg(target_arch = "x86_64")]
    {
        if !std::arch::is_x86_feature_detected!("aes") {
            return false;
        }
        if src.len != 0 {
            // SAFETY: The CPU supports AES and BIR checked writable/readable slices,
            // the IV, and the key schedule length. The helper uses no aliased refs.
            unsafe { x86::run(dst, keys, iv, src) };
        }
        return true;
    }
    #[cfg(not(any(
        target_arch = "x86_64",
        all(
            target_endian = "little",
            target_arch = "aarch64",
            any(
                target_os = "macos",
                target_os = "linux",
                target_os = "android",
                target_os = "windows"
            )
        )
    )))]
    {
        let _ = (dst, keys, iv, src);
        false
    }
}

#[cfg(all(
    target_endian = "little",
    target_arch = "aarch64",
    any(
        target_os = "macos",
        target_os = "linux",
        target_os = "android",
        target_os = "windows"
    )
))]
mod arm {
    use super::*;
    use core::arch::aarch64::*;

    #[target_feature(enable = "aes")]
    fn enc<const N: usize, const LANES: usize>(
        input: [[u8; 16]; LANES],
        keys: &[uint8x16_t; N],
    ) -> [[u8; 16]; LANES] {
        // SAFETY: Input and output each contain LANES complete 16-byte blocks.
        unsafe {
            let mut state = input.map(|v| vld1q_u8(v.as_ptr()));
            for &key in &keys[..N - 2] {
                for v in &mut state {
                    *v = vaesmcq_u8(vaeseq_u8(*v, key));
                }
            }
            core::array::from_fn(|i| {
                let mut output = [0; 16];
                vst1q_u8(
                    output.as_mut_ptr(),
                    veorq_u8(vaeseq_u8(state[i], keys[N - 2]), keys[N - 1]),
                );
                output
            })
        }
    }

    #[target_feature(enable = "aes")]
    fn xor<const N: usize>(dst: Slice<u8>, keys: Slice<u8>, iv: Slice<u8>, src: Slice<u8>) {
        let keys: [uint8x16_t; N] = core::array::from_fn(|i| {
            // SAFETY: Lowering checked that the readable key schedule holds N blocks.
            unsafe { vld1q_u8(keys.data.element(i * 16).as_raw()) }
        });
        ctr_loop!(N, dst, iv, src, keys, enc);
    }

    /// # Safety
    /// The CPU has AES and all slice extents and key lengths have been checked.
    #[target_feature(enable = "aes")]
    pub(super) unsafe fn run(dst: Slice<u8>, keys: Slice<u8>, iv: Slice<u8>, src: Slice<u8>) {
        match keys.len {
            176 => xor::<11>(dst, keys, iv, src),
            208 => xor::<13>(dst, keys, iv, src),
            240 => xor::<15>(dst, keys, iv, src),
            _ => unreachable!("checked AES round-key length"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::P;

    fn hex<const N: usize>(text: &str) -> [u8; N] {
        let digits: String = text.chars().filter(|c| !c.is_whitespace()).collect();
        assert_eq!(digits.len(), N * 2);
        core::array::from_fn(|i| u8::from_str_radix(&digits[2 * i..2 * i + 2], 16).unwrap())
    }

    fn slice(bytes: &mut [u8]) -> Slice<u8> {
        Slice {
            data: P::from_raw(bytes.as_mut_ptr()),
            len: bytes.len() as u64,
        }
    }

    #[test]
    fn sp800_38a_ctr_vector_preserves_iv_and_unwritten_tail() {
        let mut keys = hex::<176>(
            "2b7e151628aed2a6abf7158809cf4f3c
            a0fafe1788542cb123a339392a6c7605 f2c295f27a96b9435935807a7359f67f
            3d80477d4716fe3e1e237e446d7a883b ef44a541a8525b7fb671253bdb0bad00
            d4d1c6f87c839d87caf2b8bc11f915bc 6d88a37a110b3efddbf98641ca0093fd
            4e54f70e5f5fc9f384a64fb24ea6dc4f ead27321b58dbad2312bf5607f8d292f
            ac7766f319fadc2128d12941575c006e d014f9a8c9ee2589e13f0cc8b6630ca6",
        );
        let mut iv = hex::<16>("f0f1f2f3f4f5f6f7f8f9fafbfcfdfeff");
        let original_iv = iv;
        let mut input = hex::<64>(
            "6bc1bee22e409f96e93d7e117393172a
            ae2d8a571e03ac9c9eb76fac45af8e51 30c81c46a35ce411e5fbc1191a0a52ef
            f69f2445df4f9b17ad2b417be66c3710",
        );
        let expected = hex::<64>(
            "874d6191b620e3261bef6864990db6ce
            9806f66b7970fdff8617187bb9fffdff 5ae4df3edbd5d35e5b4f09020db03eab
            1e031dda2fbe03d1792170a0f3009cee",
        );
        for len in [0, 1, 15, 16, 17, 63, 64] {
            let mut out = [0xa5; 65];
            let ran = try_aes_ctr_xor(
                slice(&mut out),
                slice(&mut keys),
                slice(&mut iv),
                slice(&mut input[..len]),
            );
            #[cfg(all(target_arch = "aarch64", target_os = "macos"))]
            assert!(ran);
            if ran {
                assert_eq!(&out[..len], &expected[..len]);
            }
            assert_eq!(iv, original_iv);
            assert!(
                out[if ran { len } else { 0 }..]
                    .iter()
                    .all(|&byte| byte == 0xa5)
            );
        }
    }
}

#[cfg(target_arch = "x86_64")]
mod x86 {
    use super::*;
    use core::arch::x86_64::*;

    #[target_feature(enable = "aes")]
    fn enc<const N: usize, const LANES: usize>(
        input: [[u8; 16]; LANES],
        keys: &[__m128i; N],
    ) -> [[u8; 16]; LANES] {
        // SAFETY: Input and output each contain LANES complete 16-byte blocks.
        unsafe {
            let mut state =
                input.map(|v| _mm_xor_si128(_mm_loadu_si128(v.as_ptr().cast()), keys[0]));
            for &key in &keys[1..N - 1] {
                for v in &mut state {
                    *v = _mm_aesenc_si128(*v, key);
                }
            }
            core::array::from_fn(|i| {
                let mut output = [0; 16];
                _mm_storeu_si128(
                    output.as_mut_ptr().cast(),
                    _mm_aesenclast_si128(state[i], keys[N - 1]),
                );
                output
            })
        }
    }

    #[target_feature(enable = "aes")]
    fn xor<const N: usize>(dst: Slice<u8>, keys: Slice<u8>, iv: Slice<u8>, src: Slice<u8>) {
        let keys: [__m128i; N] = core::array::from_fn(|i| {
            // SAFETY: Lowering checked that the readable key schedule holds N blocks.
            unsafe { _mm_loadu_si128(keys.data.element(i * 16).as_raw().cast()) }
        });
        ctr_loop!(N, dst, iv, src, keys, enc);
    }

    /// # Safety
    /// The CPU has AES and all slice extents and key lengths have been checked.
    #[target_feature(enable = "aes")]
    pub(super) unsafe fn run(dst: Slice<u8>, keys: Slice<u8>, iv: Slice<u8>, src: Slice<u8>) {
        match keys.len {
            176 => xor::<11>(dst, keys, iv, src),
            208 => xor::<13>(dst, keys, iv, src),
            240 => xor::<15>(dst, keys, iv, src),
            _ => unreachable!("checked AES round-key length"),
        }
    }
}
