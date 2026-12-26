//! The search for the end of something, 16 to 64 bytes at once.
use heme_simd::{M8, ONE_REGISTER_OF_32, Raw, U8, U8x16, U8x32, U8x64};

/// The bytes at which a search ends.
pub trait Stops {
    /// The lanes with one of them.
    fn lanes<R: Raw>(&self, v: U8<R>) -> M8<R>;
    /// Whether this is one of them.
    fn one(&self, b: u8) -> bool;
}

/// The first byte from `at` on at which `stops` ends the search, or the length.
#[inline(always)]
pub fn find(s: &[u8], mut at: usize, stops: impl Stops) -> usize {
    let n = s.len();
    if at >= n {
        return n;
    }
    if n - at >= 32 {
        // Most keys and strings end here.
        if ONE_REGISTER_OF_32 {
            if let Some(i) = stops.lanes(U8x32::load(s, at)).first() {
                return at + i;
            }
            at += 32;
        } else {
            for _ in 0..2 {
                if let Some(i) = stops.lanes(U8x16::load(s, at)).first() {
                    return at + i;
                }
                at += 16;
            }
        }
        while n - at >= 64 && !stops.lanes(U8x64::load(s, at)).any() {
            at += 64;
        }
        while ONE_REGISTER_OF_32 && n - at >= 32 {
            if let Some(i) = stops.lanes(U8x32::load(s, at)).first() {
                return at + i;
            }
            at += 32;
        }
    }
    while n - at >= 16 {
        if let Some(i) = stops.lanes(U8x16::load(s, at)).first() {
            return at + i;
        }
        at += 16;
    }
    if n >= 16 {
        if at < n {
            // The last 16 bytes, of which the first ones are done.
            let base = n - 16;
            let hits = stops.lanes(U8x16::load(s, base)).bitmask() >> (at - base);
            return if hits == 0 {
                n
            } else {
                at + hits.trailing_zeros() as usize
            };
        }
        return n;
    }
    while at < n && !stops.one(s[at]) {
        at += 1;
    }
    at
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Demo;
    impl Stops for Demo {
        fn lanes<R: Raw>(&self, v: U8<R>) -> M8<R> {
            v.eq(111) | v.in_range(3, 5)
        }
        fn one(&self, b: u8) -> bool {
            b == 111 || (3..=5).contains(&b)
        }
    }

    #[test]
    fn find_agrees_with_a_byte_loop() {
        for n in 0..150usize {
            let s: Vec<u8> = (0..n).map(|i| (i * 37 % 251) as u8).collect();
            for at in [0, 1, 7, 15, 16, 40, 149] {
                let one = |b: u8| Demo.one(b);
                let want = (at.min(n)..n).find(|i| one(s[*i])).unwrap_or(n);
                assert_eq!(find(&s, at, Demo), want, "{n} {at}");
            }
        }
    }
}
