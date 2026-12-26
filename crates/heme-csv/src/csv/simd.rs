//! 64- and 16-byte vectors. Bit `i` of a mask describes byte `i`.
#[cfg(target_arch = "aarch64")]
#[path = "simd/neon.rs"]
mod arch;
#[cfg(target_arch = "x86_64")]
#[path = "simd/sse2.rs"]
mod arch;
#[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
#[path = "simd/scalar.rs"]
mod arch;

pub use arch::{M64, V16, V64};

/// Which bytes of 16 `keep` selects, moved to the front. Returns their number.
#[inline(always)]
pub(crate) fn compress16(v: V16, keep: u64) -> (V16, usize) {
    let keep = keep & 0xffff;
    (v.compress(keep as u16), keep.count_ones() as usize)
}

/// Bit `i` is the parity of bits `0..=i` of `x`.
#[inline(always)]
pub(crate) fn prefix_xor(mut x: u64) -> u64 {
    x ^= x << 1;
    x ^= x << 2;
    x ^= x << 4;
    x ^= x << 8;
    x ^= x << 16;
    x ^ (x << 32)
}

/// The bits below `n`, all 64 of them for `n >= 64`.
#[inline(always)]
pub fn below(n: usize) -> u64 {
    if n >= 64 { u64::MAX } else { (1 << n) - 1 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masks_describe_every_byte() {
        let data: Vec<u8> = (0..64u32).map(|i| (i * 37 % 251) as u8).collect();
        let v = V64::load(&data, 0);
        for b in [0, 1, 37, 128, 200, 255] {
            let bits =
                |f: fn(u8, u8) -> bool| (0..64).fold(0, |m, i| m | u64::from(f(data[i], b)) << i);
            assert_eq!(v.eq(b).bits(), bits(|x, y| x == y));
            assert_eq!(v.below(b).bits(), bits(|x, y| x < y));
            assert_eq!(v.eq(b).count(), bits(|x, y| x == y).count_ones() as usize);
            assert_eq!(v.eq(b).any(), data.contains(&b));
            let mut out = vec![0; 66];
            v.replace(b, 7).store(&mut out, 1);
            let want = data.iter().map(|x| if *x == b { 7 } else { *x });
            assert!(out[1..65].iter().copied().eq(want));
        }
    }

    #[test]
    fn compress_keeps_the_selected_bytes_in_order() {
        let data: [u8; 16] = std::array::from_fn(|i| i as u8 + 1);
        for keep in 0..=0xffffu64 {
            if cfg!(miri) && !keep.is_multiple_of(257) {
                continue;
            }
            let (v, n) = compress16(V16::load(&data, 0), keep);
            let mut out = [0; 16];
            v.store(&mut out, 0);
            let want = (0..16).filter(|i| keep >> i & 1 == 1).map(|i| data[i]);
            assert!(out[..n].iter().copied().eq(want));
        }
    }

    #[test]
    fn prefix_xor_is_a_running_parity() {
        let x = 0x8000_1234_5678_9ABD;
        let mut parity = 0;
        for i in 0..64 {
            parity ^= x >> i & 1;
            assert_eq!(prefix_xor(x) >> i & 1, parity);
        }
    }
}
