//! `std.slice.copy_bytes`, translated from `std/slice.blood`.
use super::bytes::{load_u32_le, load_u64_le, store_u32_le, store_u64_le};
use heme_simd::{U8x16, U8x32};

/// Copies `n = min(dst.len, src.len)` bytes from `src[0..n]` into `dst[0..n]` and returns `n`,
/// leaving `dst[n..]` as it was: the bulk `[u8]` form of [[std.slice.copy_from]], for the C-ABI
/// out-buffer a `--cdylib` library fills (UFCS `dst.copy_bytes(src)`). The slices must not
/// overlap, as borrowing states. Copies inline with overlapping `u8x16`/`u64`/`u32` loads and
/// stores (or direct byte moves for `0..=3`) below 32 bytes, and delegates `>= 32` bytes to a 2x32-byte SIMD
/// loop, so neither read nor write passes `n`: no allocation and nothing to fail.
#[inline]
pub fn copy_bytes(dst: &mut [u8], src: &[u8]) -> u64 {
    let n: u64 = if dst.len() < src.len() {
        dst.len() as u64
    } else {
        src.len() as u64
    };
    copy_bytes_upto(dst, src, n);
    n
}

/// Writes the first `n` bytes of `src` to the first `n` bytes of `dst`, for `n` no larger than
/// either length: inline overlapping `u8x16`/`u64`/`u32` (or direct byte moves for `0..=3`)
/// below 32 bytes, delegating `>= 32` bytes to [[copy_bytes_bulk]].
#[inline(always)]
fn copy_bytes_upto(dst: &mut [u8], src: &[u8], n: u64) {
    if n > dst.len() as u64 || n > src.len() as u64 {
        return;
    }
    if n >= 32 {
        copy_bytes_bulk(dst, src, n);
    } else if n >= 16 {
        let tail: u64 = n.wrapping_sub(16);
        U8x16::load(src, 0).store(dst, 0);
        U8x16::load(src, tail as usize).store(dst, tail as usize);
    } else if n >= 8 {
        let tail: u64 = n.wrapping_sub(8);
        store_u64_le(dst, 0, load_u64_le(src, 0));
        store_u64_le(dst, tail, load_u64_le(src, tail));
    } else if n >= 4 {
        store_u32_le(dst, 0, load_u32_le(src, 0));
        store_u32_le(dst, n.wrapping_sub(4), load_u32_le(src, n.wrapping_sub(4)));
    } else if n >= 2 {
        let b0: u8 = src[0];
        let b1: u8 = src[1];
        let b2: u8 = src[n.wrapping_sub(1) as usize];
        dst[0] = b0;
        dst[1] = b1;
        dst[n.wrapping_sub(1) as usize] = b2;
    } else if n == 1 {
        dst[0] = src[0];
    }
}

/// Out-of-line 2×32-byte SIMD bulk copy for `n >= 32`, keeping [[copy_bytes_upto]] small enough to
/// inline for `< 32`-byte copies without duplicating the SIMD loop at call sites.
fn copy_bytes_bulk(dst: &mut [u8], src: &[u8], n: u64) {
    if n < 32 || n > dst.len() as u64 || n > src.len() as u64 {
        return;
    }
    let mut i: u64 = 0;
    if n >= 64 {
        let end64: u64 = n.wrapping_sub(64);
        while i <= end64 {
            if i.wrapping_add(64) > src.len() as u64 || i.wrapping_add(64) > dst.len() as u64 {
                break;
            }
            U8x32::load(src, i as usize).store(dst, i as usize);
            U8x32::load(src, i.wrapping_add(32) as usize).store(dst, i.wrapping_add(32) as usize);
            i = i.wrapping_add(64);
        }
    }
    if i.wrapping_add(32) <= n {
        U8x32::load(src, i as usize).store(dst, i as usize);
        i = i.wrapping_add(32);
    }
    if i < n {
        let tail: u64 = n.wrapping_sub(32);
        U8x32::load(src, tail as usize).store(dst, tail as usize);
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copies_of_all_lengths_stay_within_their_bounds() {
        let src: Vec<u8> = (0..400).map(|i| (i % 251) as u8 + 1).collect();
        for n in (0..200).chain([255, 256, 257, 320, 399]) {
            for (d, s) in [(n, n), (n + 3, n), (n, n + 1)] {
                let mut dst = vec![0; d + 2];
                assert_eq!(copy_bytes(&mut dst[..d], &src[..s.min(400)]), n as u64);
                assert_eq!(dst[..n], src[..n]);
                assert!(dst[n..].iter().all(|&b| b == 0));
            }
        }
    }
}
