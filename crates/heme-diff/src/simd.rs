//! Comparisons of 32 bytes at once.
use heme_simd::U8x32;

#[inline(always)]
fn load(d: &[u8], at: usize) -> U8x32 {
    U8x32::load(d, at)
}

/// Lanes of the 32 bytes at `i` and `j` that differ, as bits.
#[inline(always)]
pub fn differs(a: &[u8], i: usize, b: &[u8], j: usize) -> u32 {
    !load(a, i).eq(load(b, j)).bitmask()
}

#[inline(always)]
pub fn word(d: &[u8], at: usize) -> u64 {
    u64::from_le_bytes(d[at..at + 8].try_into().expect("a slice of 8"))
}

#[inline(always)]
pub fn half(d: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(d[at..at + 4].try_into().expect("a slice of 4"))
}

/// Equality without a call for the usual lengths of a line.
#[inline(always)]
pub fn same(a: &[u8], b: &[u8]) -> bool {
    let n = a.len();
    if n != b.len() {
        return false;
    }
    if n > 64 {
        return a == b;
    }
    if n > 32 {
        let x = load(a, 0).eq(load(b, 0));
        return (x & load(a, n - 32).eq(load(b, n - 32))).all();
    }
    let x = |i: usize| word(a, i) ^ word(b, i);
    if n >= 8 {
        let d = x(0) | x(n - 8);
        if d != 0 || n <= 16 {
            return d == 0;
        }
        return x(8) | x(n - 16) == 0;
    }
    if n >= 4 {
        return (half(a, 0) ^ half(b, 0)) | (half(a, n - 4) ^ half(b, n - 4)) == 0;
    }
    n == 0 || (a[0] ^ b[0]) | (a[n / 2] ^ b[n / 2]) | (a[n - 1] ^ b[n - 1]) == 0
}

/// How many bytes agree at the start.
pub fn common_prefix(a: &[u8], b: &[u8]) -> usize {
    let n = a.len().min(b.len());
    let mut at = 0;
    while n - at >= 128 {
        let e = |i: usize| load(a, at + i).eq(load(b, at + i));
        if !(e(0) & e(32) & e(64) & e(96)).all() {
            break;
        }
        at += 128;
    }
    while n - at >= 32 {
        let d = differs(a, at, b, at);
        if d != 0 {
            return at + d.trailing_zeros() as usize;
        }
        at += 32;
    }
    while at < n && a[at] == b[at] {
        at += 1;
    }
    at
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_and_common_prefix_find_every_single_difference() {
        for n in 0..200 {
            let a: Vec<u8> = (0..n).map(|i| i as u8).collect();
            assert!(same(&a, &a));
            assert_eq!(common_prefix(&a, &a), n);
            for i in 0..n {
                let mut b = a.clone();
                b[i] ^= 1;
                assert!(!same(&a, &b), "{n} {i}");
                assert_eq!(common_prefix(&a, &b), i);
            }
        }
    }
}
