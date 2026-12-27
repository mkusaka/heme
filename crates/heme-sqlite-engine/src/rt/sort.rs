//! Radix sorts of `u64` and `i64` (`std.slice`).
//!
//! Sorts that call a comparison are Rust's: they need 0.08 to 0.40 times the instructions of
//! Blood's (see `docs/tools/hsqlite.md`).
pub use heme_rt::slice::{sort_i64, sort_u64};

/// `std.slice.sort_unstable` of `u64`.
pub fn sort_unstable_u64(xs: &mut [u64]) {
    heme_rt::slice::sort_unstable(xs);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(v: &[u64]) {
        let mut want = v.to_vec();
        want.sort_unstable();
        let mut got = v.to_vec();
        sort_u64(&mut got);
        assert!(got == want, "sort_u64 of {}", v.len());
        let mut got = v.to_vec();
        sort_unstable_u64(&mut got);
        assert!(got == want, "sort_unstable_u64 of {}", v.len());
        let signed: Vec<i64> = v.iter().map(|&x| x as i64).collect();
        let mut want = signed.clone();
        want.sort_unstable();
        let mut got = signed;
        sort_i64(&mut got);
        assert!(got == want, "sort_i64 of {}", v.len());
    }

    #[test]
    fn all_lengths_and_shapes_are_sorted_as_rust_sorts_them() {
        let mut x = 7u64;
        let mut next = || {
            x = x
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            x ^ (x >> 29)
        };
        let lengths = (0..=130).chain([
            255, 256, 257, 511, 512, 513, 1023, 1024, 1025, 4095, 4096, 4097, 9000, 16384, 16385,
            40_000,
        ]);
        for n in lengths {
            let random: Vec<u64> = (0..n).map(|_| next()).collect();
            check(&random);
            for shift in [1, 20, 33, 48, 56, 60, 63] {
                check(&random.iter().map(|v| v >> shift).collect::<Vec<_>>());
                check(&random.iter().map(|v| v << shift).collect::<Vec<_>>());
            }
            // Many equal keys, keys that differ only at one end, and one crowded bucket.
            check(&random.iter().map(|v| (v & 3) << 40 | 5).collect::<Vec<_>>());
            check(
                &random
                    .iter()
                    .map(|v| if v & 7 == 0 { *v } else { v & 0xffff })
                    .collect::<Vec<_>>(),
            );
            let mut sorted = random.clone();
            sorted.sort_unstable();
            check(&sorted);
            for _ in 0..3 {
                if n > 1 {
                    let (i, j) = (next() as usize % n, next() as usize % n);
                    sorted.swap(i, j);
                    check(&sorted);
                }
            }
            sorted.reverse();
            check(&sorted);
        }
    }
}
