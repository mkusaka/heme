//! `std.slice.copy_bytes`, and the doubling of a quote with `std.text.replace`. Translated from
//! `std/slice.blood`, `std/bytes/ops.blood` and `std/text.blood`.
use super::bytes::{load_u32_le, load_u64_le, store_u32_le, store_u64_le};
use super::find::{find_byte, mask64};
use compact_str::CompactString;
use heme_simd::{I16x16, U8x16, U8x32};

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
/// How many bytes of `d` equal `c`: `count_byte(d, 10u8)` is `wc -l`.
/// Uses overlapping 8/16/32-byte popcount probes for `8..=64` bytes, 4-way `u8x32` wrapping byte
/// accumulators (up to 255 steps = 32,640 bytes before widening to `i16x16`, max `32,640 <= i16.MAX`)
/// for `>= 512` bytes, and 64/32-byte bitmask popcount for remaining tails.
fn count_byte(d: &[u8], c: u8) -> u64 {
    let n: u64 = d.len() as u64;
    if n < 32 {
        if n >= 16 {
            let v: U8x16 = U8x16::splat(c);
            let m0: u64 = U8x16::load(d, 0).eq(v).bitmask() as u64;
            let m1: u64 = U8x16::load(d, n.wrapping_sub(16) as usize).eq(v).bitmask() as u64;
            return (m0 | (m1.wrapping_shr(32u64.wrapping_sub(n) as u32) << 16u64)).count_ones()
                as u64;
        }
        if n >= 8 {
            let k: u64 = eq_byte_mask_u64(load_u64_le(d, 0), c).count_ones() as u64;
            if n > 8 {
                let m1: u64 = eq_byte_mask_u64(load_u64_le(d, n.wrapping_sub(8)), c);
                return k.wrapping_add(
                    m1.wrapping_shr((16u64.wrapping_sub(n) << 3u64) as u32)
                        .count_ones() as u64,
                );
            }
            return k;
        }
        let mut k: u64 = 0;
        for i in 0u64..n {
            if d[i as usize] == c {
                k = k.wrapping_add(1);
            }
        }
        return k;
    }
    let vc: U8x32 = U8x32::splat(c);
    if n <= 64 {
        let m0: u64 = U8x32::load(d, 0).eq(vc).bitmask() as u64;
        let m1: u64 = U8x32::load(d, n.wrapping_sub(32) as usize).eq(vc).bitmask() as u64;
        return (m0 | (m1.wrapping_shr(64u64.wrapping_sub(n) as u32) << 32u64)).count_ones() as u64;
    }
    let mut total: u64 = 0;
    let mut at: u64 = 0;
    if n >= 512 {
        let vz: U8x32 = U8x32::splat(0);
        let vo: U8x32 = U8x32::splat(1);
        while n.wrapping_sub(at) >= 128 {
            let rem: u64 = n.wrapping_sub(at) >> 7u64;
            let steps: u64 = if rem < 255 { rem } else { 255 };
            let span: u64 = steps << 7u64;
            let blk = &d[at as usize..at.wrapping_add(span) as usize];
            let blen: u64 = blk.len() as u64;
            if blen >= 128 {
                let mut a0: U8x32 = vz;
                let mut a1: U8x32 = vz;
                let mut a2: U8x32 = vz;
                let mut a3: U8x32 = vz;
                let mut j: u64 = 0;
                let lim: u64 = blen.wrapping_sub(128);
                while j <= lim {
                    a0 += U8x32::load(blk, j as usize).eq(vc).select(vo, vz);
                    a1 += U8x32::load(blk, j.wrapping_add(32) as usize)
                        .eq(vc)
                        .select(vo, vz);
                    a2 += U8x32::load(blk, j.wrapping_add(64) as usize)
                        .eq(vc)
                        .select(vo, vz);
                    a3 += U8x32::load(blk, j.wrapping_add(96) as usize)
                        .eq(vc)
                        .select(vo, vz);
                    j = j.wrapping_add(128);
                }
                let sum: I16x16 =
                    (widen_u8x32(a0) + widen_u8x32(a1)) + (widen_u8x32(a2) + widen_u8x32(a3));
                total = total.wrapping_add(sum.to_array().iter().map(|&v| v as u64).sum::<u64>());
            }
            at = at.wrapping_add(span);
        }
    }
    let s = &d[..n as usize];
    if s.len() as u64 == n && n >= 64 {
        let lim64: u64 = n.wrapping_sub(64);
        while at <= lim64 {
            let m0: u64 = U8x32::load(s, at as usize).eq(vc).bitmask() as u64;
            let m1: u64 = U8x32::load(s, at.wrapping_add(32) as usize)
                .eq(vc)
                .bitmask() as u64;
            total = total.wrapping_add((m0 | (m1 << 32u64)).count_ones() as u64);
            at = at.wrapping_add(64);
        }
        if at <= n.wrapping_sub(32) {
            total = total.wrapping_add(
                U8x32::load(s, at as usize).eq(vc).bitmask().count_ones() as u32 as u64
            );
            at = at.wrapping_add(32);
        }
        if at < n {
            let base: u64 = n.wrapping_sub(32);
            let m: u64 = U8x32::load(s, base as usize).eq(vc).bitmask() as u64;
            total = total
                .wrapping_add(m.wrapping_shr(at.wrapping_sub(base) as u32).count_ones() as u64);
        }
    }
    total
}

/// Bit 7 of each byte lane in `w` set iff that byte equals `c`, with zero cross-lane carry/borrow.
#[inline]
fn eq_byte_mask_u64(w: u64, c: u8) -> u64 {
    let x: u64 = w ^ (c as u64).wrapping_mul(0x0101_0101_0101_0101);
    let lo: u64 = 0x7f7f_7f7f_7f7f_7f7f;
    !((x & lo).wrapping_add(lo) | x | lo)
}

/// Widens the two 16-byte halves of `v` to `i16x16` and sums them (each lane in `0..=510`).
#[inline]
fn widen_u8x32(v: U8x32) -> I16x16 {
    let a: [u8; 32] = v.to_array();
    I16x16::widen(U8x16::load(&a[..32], 0)) + I16x16::widen(U8x16::load(&a[..32], 16))
}

/// `s` with every `b` twice (`std.text.replace` of one byte by a longer text): the length is counted
/// first, so that there is one allocation at most.
pub fn double_byte(s: &str, b: u8) -> CompactString {
    assert!(b.is_ascii());
    let src = s.as_bytes();
    let n = src.len() as u64;
    let first = find_byte(src, 0, n, b);
    if first == n {
        return CompactString::from(s);
    }
    let tail = n - first - 1;
    let hits = 1 + count_byte(&src[first as usize + 1..], b);
    let mut out = CompactString::with_capacity((n + hits) as usize);
    // Each piece ends with the byte itself, which then comes once more.
    let twice = |out: &mut CompactString, from: u64, at: u64| {
        out.push_str(&s[from as usize..=at as usize]);
        out.push(char::from(b));
    };
    twice(&mut out, 0, first);
    let mut start = first + 1;
    if hits - 1 > tail >> 4 {
        let mut blk = start;
        while n - blk >= 64 {
            let mut m = mask64(src, blk, b);
            while m != 0 {
                let at = blk + u64::from(m.trailing_zeros());
                twice(&mut out, start, at);
                start = at + 1;
                m &= m - 1;
            }
            blk += 64;
        }
        for i in blk..n {
            if src[i as usize] == b {
                twice(&mut out, start, i);
                start = i + 1;
            }
        }
    } else {
        loop {
            let at = find_byte(src, start, n, b);
            if at == n {
                break;
            }
            twice(&mut out, start, at);
            start = at + 1;
        }
    }
    out.push_str(&s[start as usize..]);
    out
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

    #[test]
    fn quotes_are_doubled_as_by_replace() {
        for n in 0..300 {
            for every in [1, 2, 3, 7, 17, 64, 65, 1000] {
                for shift in [0, 1] {
                    let s: String = (0..n)
                        .map(|i| {
                            if (i + shift) % every == 0 {
                                '\''
                            } else if i % 5 == 0 {
                                '\u{e9}'
                            } else {
                                'x'
                            }
                        })
                        .collect();
                    assert_eq!(double_byte(&s, b'\''), s.replace('\'', "''"));
                    assert_eq!(
                        count_byte(s.as_bytes(), b'\''),
                        s.matches('\'').count() as u64
                    );
                }
            }
        }
        for n in [511, 512, 513, 40_000] {
            let s = "ab'cd''e".repeat(n / 8);
            assert_eq!(
                count_byte(s.as_bytes(), b'\''),
                s.matches('\'').count() as u64
            );
            assert_eq!(double_byte(&s, b'\''), s.replace('\'', "''"));
        }
    }
}
