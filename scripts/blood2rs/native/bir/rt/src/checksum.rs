//! Reflected IEEE CRC-32. This is the checked checksum intrinsic, not the
//! short-input table fast path in `std.hash.crc32_from`.

use crate::Slice;

#[derive(Clone, Copy)]
pub enum IeeeCrcMode {
    Software,
    Arm { probe: bool, shuffle: bool },
    X86 { shuffle: bool },
}

/// Continue an already complemented IEEE checksum with the checked byte slice.
pub fn ieee_crc32(crc: u32, bytes: Slice<u8>, mode: IeeeCrcMode) -> u32 {
    let data = if bytes.len == 0 {
        &[]
    } else {
        // SAFETY: Checked BIR supplies a live initialized byte slice whose
        // extent fits in a Rust slice. An empty native slice may be null.
        unsafe { core::slice::from_raw_parts(bytes.data.as_raw(), bytes.len as usize) }
    };
    match mode {
        IeeeCrcMode::Software => software(crc, data),
        #[cfg(target_arch = "aarch64")]
        IeeeCrcMode::Arm { probe, shuffle } => {
            if probe && !arm::has_pmull() {
                return software(crc, data);
            }
            // SAFETY: The native profile guarantees PMULL for a direct call,
            // or the matching runtime probe just checked it on this CPU.
            unsafe { arm::checksum(crc, data, shuffle) }
        }
        #[cfg(target_arch = "x86_64")]
        IeeeCrcMode::X86 { shuffle } => {
            if !std::arch::is_x86_feature_detected!("pclmulqdq") {
                return software(crc, data);
            }
            // SAFETY: PCLMUL was probed. The checked profile only selects the
            // byte-shuffle variant when SSSE3 is part of the target contract.
            unsafe { x86::checksum(crc, data, shuffle) }
        }
        _ => unreachable!("CRC profile does not match the generated target"),
    }
}

fn software(crc: u32, data: &[u8]) -> u32 {
    let mut raw = !crc;
    for &byte in data {
        raw ^= u32::from(byte);
        for _ in 0..8 {
            let mask = 0u32.wrapping_sub(raw & 1);
            raw = (raw >> 1) ^ (mask & 0xedb8_8320);
        }
    }
    !raw
}

#[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
mod folding {
    // Entry N advances by N blocks (128 bits per block).
    const K: [(u64, u64); 5] = [
        (0x1751997d0, 0x0ccaa009e),
        (0x0f1da05aa, 0x15a546366),
        (0x154442bd4, 0x1c6e41596),
        (0x1e88ef372, 0x14a7fe880),
        (0x11542778a, 0x1322d1430),
    ];

    #[inline(always)]
    fn constants(ways: usize) -> (u64, u64) {
        K[ways.trailing_zeros() as usize]
    }

    pub(super) trait Kernel {
        type Block: Copy;
        fn from_bits(x: u128) -> Self::Block;
        fn bits(x: Self::Block) -> u128;
        fn fold(x: Self::Block, d: Self::Block, k: (u64, u64)) -> Self::Block;
        fn mul(a: u64, b: u64) -> u128;
        fn tail(acc: Self::Block, last: Self::Block, rem: usize) -> Self::Block;
    }

    const fn shuffle_window() -> [u8; 48] {
        let mut bytes = [128; 48];
        let mut i = 0;
        while i < 16 {
            bytes[16 + i] = i as u8;
            i += 1;
        }
        bytes
    }

    pub(super) const SHUFFLE: [u8; 48] = shuffle_window();

    #[inline(always)]
    pub(super) fn block(data: &[u8]) -> u128 {
        u128::from_le_bytes(data[..16].try_into().unwrap())
    }

    #[inline(always)]
    pub(super) fn shift_tail<F: Kernel>(acc: F::Block, last: F::Block, rem: usize) -> F::Block {
        let n = rem * 8;
        let hi = F::bits(acc) << (128 - n);
        let lo = (F::bits(acc) >> n) | (F::bits(last) & (u128::MAX << (128 - n)));
        F::fold(F::from_bits(hi), F::from_bits(lo), K[0])
    }

    #[inline(always)]
    fn stride<F: Kernel, const N: usize>(raw: u32, data: &[u8]) -> ([F::Block; N], usize) {
        let mut streams = core::array::from_fn(|i| F::from_bits(block(&data[i * 16..])));
        streams[0] = F::from_bits(F::bits(streams[0]) ^ u128::from(raw));
        let mut at = N * 16;
        let k = constants(N);
        while data.len() - at >= N * 16 {
            for i in 0..N {
                streams[i] = F::fold(streams[i], F::from_bits(block(&data[at + i * 16..])), k);
            }
            at += N * 16;
        }
        (streams, at)
    }

    #[inline(always)]
    fn halve<F: Kernel, const N: usize, const HALF: usize>(
        streams: [F::Block; N],
    ) -> [F::Block; HALF] {
        core::array::from_fn(|i| F::fold(streams[i], streams[i + HALF], constants(HALF)))
    }

    #[inline(always)]
    fn absorb<F: Kernel, const N: usize>(
        streams: &mut [F::Block; N],
        data: &[u8],
        offset: &mut usize,
    ) {
        if data.len() - *offset >= N * 16 {
            for i in 0..N {
                streams[i] = F::fold(
                    streams[i],
                    F::from_bits(block(&data[*offset + i * 16..])),
                    constants(N),
                );
            }
            *offset += N * 16;
        }
    }

    #[inline(always)]
    pub(super) fn run<F: Kernel, const WIDE: usize, const TABLE: bool>(
        crc: u32,
        data: &[u8],
    ) -> u32 {
        if data.len() < 16 {
            return super::software(crc, data);
        }
        let raw = !crc;
        let at;
        let mut acc;
        if data.len() >= 64 {
            let four;
            if data.len() >= WIDE * 16 {
                let (eight, mut pos) = if WIDE == 16 {
                    let (wide, mut pos) = stride::<F, 16>(raw, data);
                    let mut eight = halve::<F, 16, 8>(wide);
                    absorb::<F, 8>(&mut eight, data, &mut pos);
                    (eight, pos)
                } else {
                    stride::<F, 8>(raw, data)
                };
                four = {
                    let mut down = halve::<F, 8, 4>(eight);
                    absorb::<F, 4>(&mut down, data, &mut pos);
                    down
                };
                at = pos;
            } else if WIDE == 16 {
                (four, at) = stride::<F, 4>(raw, data);
            } else {
                let mut initial = core::array::from_fn(|i| F::from_bits(block(&data[i * 16..])));
                initial[0] = F::from_bits(F::bits(initial[0]) ^ u128::from(raw));
                (four, at) = (initial, 64);
            }
            let [left, right] = halve::<F, 4, 2>(four);
            acc = F::fold(left, right, K[0]);
        } else {
            at = 16;
            acc = F::from_bits(block(data) ^ u128::from(raw));
        }
        let mut offset = at;
        while data.len() - offset >= 16 {
            acc = F::fold(acc, F::from_bits(block(&data[offset..])), K[0]);
            offset += 16;
        }
        let rem = data.len() - offset;
        if rem != 0 {
            let last = F::from_bits(block(&data[data.len() - 16..]));
            acc = if TABLE {
                F::tail(acc, last, rem)
            } else {
                shift_tail::<F>(acc, last, rem)
            };
        }
        let bits = F::bits(acc);
        let g1 = F::mul(bits as u64, K[0].1) ^ (bits >> 64);
        let g2 = (F::mul(g1 as u32 as u64, 0x163cd6124) ^ (g1 >> 32)) as u64;
        let q = F::mul(g2 as u32 as u64, 0x1f7011641) as u32;
        let g3 = g2 ^ F::mul(u64::from(q), 0x1db710641) as u64;
        !((g3 >> 32) as u32)
    }
}

#[cfg(target_arch = "aarch64")]
#[path = "checksum_arm.rs"]
mod arm;
#[cfg(target_arch = "x86_64")]
#[path = "checksum_x86.rs"]
mod x86;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::P;

    fn slice(bytes: &[u8]) -> Slice<u8> {
        Slice {
            data: P::from_raw(bytes.as_ptr().cast_mut()),
            len: bytes.len() as u64,
        }
    }

    #[test]
    fn crc_seed_chains_and_null_empty_input_is_identity() {
        let native = IeeeCrcMode::Software;
        let start = ieee_crc32(0, slice(b"1234"), native);
        assert_eq!(ieee_crc32(start, slice(b"56789"), native), 0xcbf4_3926);
        let empty = Slice {
            data: P::from_raw(core::ptr::null_mut()),
            len: 0,
        };
        assert_eq!(ieee_crc32(start, empty, native), start);
    }

    #[test]
    fn folding_matches_the_native_bit_loop_across_tiers_and_unaligned_tails() {
        #[cfg(target_arch = "aarch64")]
        let modes = [
            IeeeCrcMode::Arm {
                probe: true,
                shuffle: false,
            },
            IeeeCrcMode::Arm {
                probe: true,
                shuffle: true,
            },
        ];
        #[cfg(target_arch = "x86_64")]
        let modes = [
            IeeeCrcMode::X86 { shuffle: false },
            IeeeCrcMode::X86 {
                shuffle: std::arch::is_x86_feature_detected!("ssse3"),
            },
        ];
        #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
        let modes = [IeeeCrcMode::Software];
        let bytes: Vec<u8> = (0..1100u64).map(|i| (i * 37 + i / 7) as u8).collect();
        for seed in [0, 0xdf20_5678] {
            for len in 0..1050 {
                let data = &bytes[3..3 + len];
                for mode in modes {
                    assert_eq!(
                        ieee_crc32(seed, slice(data), mode),
                        software(seed, data),
                        "length {len}, seed {seed:#x}"
                    );
                }
            }
        }
    }
}
