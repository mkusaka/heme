//! What the renderer needs on top of `heme-simd`: tests for sets of bytes, searches, and Blood's
//! UTF-8 validator.
//!
//! Masks have one bit per byte, bit 0 for the lowest address.
use crate::unicode::decode;
use heme_simd::{HAS_SWIZZLE, M8, M8x16, M8x32, Raw, U8, U8x16, U8x32};

/// A set of ASCII bytes with the two 16-entry nibble tables that test it: bit `h` of
/// `LO[i]` is set exactly when `h << 4 | i` is in the set, and `HI[h]` holds that one bit.
pub trait ByteSet {
    const SET: &'static [u8];
    const LO: [u8; 16] = {
        let mut t = [0; 16];
        let mut i = 0;
        while i < Self::SET.len() {
            let b = Self::SET[i];
            assert!(b < 128);
            t[(b & 15) as usize] |= 1 << (b >> 4);
            i += 1;
        }
        t
    };
    const HI: [u8; 16] = [1, 2, 4, 8, 16, 32, 64, 128, 0, 0, 0, 0, 0, 0, 0, 0];
    const LUT: [bool; 256] = {
        let mut t = [false; 256];
        let mut i = 0;
        while i < Self::SET.len() {
            t[Self::SET[i] as usize] = true;
            i += 1;
        }
        t
    };

    /// The lanes that hold a member.
    #[inline(always)]
    fn test<R: Raw>(v: U8<R>) -> M8<R> {
        if HAS_SWIZZLE {
            let low = v.low_nibbles(U8::table(&Self::LO));
            // `high` has a single bit or none; none must not count as a match.
            let high = v.high_nibbles(U8::table(&Self::HI));
            return !(low & high).eq(0);
        }
        let hits = Self::SET.iter().map(|b| v.eq(*b));
        hits.reduce(|a, b| a | b).expect("a set has members")
    }
}

/// Trailing zeros as an index.
#[inline(always)]
pub fn tz(m: u32) -> usize {
    m.trailing_zeros() as usize
}

/// First byte of `s[from..]` that `lanes` (vectors) and `one` (single bytes) agree to flag, or
/// `s.len()`: 64 bytes a step, then 32, 16, and an overlapping last 16.
#[inline(always)]
pub fn find_first(
    s: &[u8],
    from: usize,
    lanes: impl Fn(U8x32) -> M8x32,
    one: impl Fn(u8) -> bool,
) -> usize {
    let n = s.len();
    let mut at = from;
    if at >= n {
        return n;
    }
    if n - at < 16 {
        while at < n && !one(s[at]) {
            at += 1;
        }
        return at;
    }
    while n - at >= 64 {
        let m = lanes(U8x32::load(s, at)).join(lanes(U8x32::load(s, at + 32)));
        if m.any() {
            return at + m.bitmask().trailing_zeros() as usize;
        }
        at += 64;
    }
    if n - at >= 32 {
        let m = lanes(U8x32::load(s, at)).bitmask();
        if m != 0 {
            return at + tz(m);
        }
        at += 32;
    }
    if n - at >= 16 {
        let m = half(s, at, &lanes).bitmask();
        if m != 0 {
            return at + tz(m);
        }
        at += 16;
    }
    if at < n {
        let base = n - 16;
        let m = half(s, base, &lanes).bitmask() >> (at - base);
        if m != 0 {
            return at + tz(m);
        }
    }
    n
}

/// `lanes` for 16 bytes.
#[inline(always)]
pub fn half(s: &[u8], at: usize, lanes: impl Fn(U8x32) -> M8x32) -> M8x16 {
    let v = U8x16::load(s, at);
    lanes(v.join(v)).low()
}

fn ascii_prefix(s: &[u8]) -> usize {
    let n = s.len();
    let mut at = 0;
    while n - at >= 256 {
        let v = |k: usize| U8x32::load(s, at + k) | U8x32::load(s, at + k + 32);
        if ((v(0) | v(64)) | (v(128) | v(192))).any_high() {
            break;
        }
        at += 256;
    }
    while n - at >= 32 {
        if U8x32::load(s, at).any_high() {
            break;
        }
        at += 32;
    }
    at + s[at..].iter().take_while(|b| **b < 128).count()
}

/// Whether `s` is UTF-8: an ASCII prefix scan, then the Keiser-Lemire lookup over runs of 64-byte
/// blocks that double up to 64 KiB between error tests.
///
/// Without lookups, only the ASCII scan runs in front of the standard library's validator.
pub fn is_utf8(s: &[u8]) -> bool {
    const PREV_HI: [u8; 16] = [
        2, 2, 2, 2, 2, 2, 2, 2, 0x80, 0x80, 0x80, 0x80, 0x21, 0x01, 0x15, 0x49,
    ];
    const PREV_LO: [u8; 16] = [
        0xe7, 0xa3, 0x83, 0x83, 0x8b, 0xcb, 0xcb, 0xcb, 0xcb, 0xcb, 0xcb, 0xcb, 0xcb, 0xdb, 0xcb,
        0xcb,
    ];
    const CUR_HI: [u8; 16] = [1, 1, 1, 1, 1, 1, 1, 1, 0xe6, 0xae, 0xba, 0xba, 1, 1, 1, 1];
    const RUN_MAX: usize = 65_536;

    let n = s.len();
    let mut at = ascii_prefix(s);
    if at == n {
        return true;
    }
    if !HAS_SWIZZLE {
        return std::str::from_utf8(&s[at..]).is_ok();
    }
    // Each block looks three bytes back.
    while at < n.min(3) {
        let (_, next) = decode(s, at);
        if s[at] >= 128 && next == at + 1 {
            return false;
        }
        at = next;
    }
    if n - at < 64 {
        return std::str::from_utf8(&s[at..]).is_ok();
    }
    let prev_hi = U8x32::table(&PREV_HI);
    let prev_lo = U8x32::table(&PREV_LO);
    let cur_hi = U8x32::table(&CUR_HI);
    let zero = U8x32::splat(0);
    let (lead3, lead4) = (U8x32::splat(0x60), U8x32::splat(0x70));
    // A pair of adjacent bytes is malformed when the three lookups share a bit. Bit 7 marks
    // two continuations in a row, which are legal exactly where a longer lead asks for them.
    let check = |w: &[u8; 35]| {
        let (c, p1) = (U8x32::load(w, 3), U8x32::load(w, 2));
        let pair = p1.low_nibbles(prev_lo) & p1.high_nibbles(prev_hi) & c.high_nibbles(cur_hi);
        let p2 = U8x32::load(w, 1).sat_sub(lead3);
        let p3 = U8x32::load(w, 0).sat_sub(lead4);
        (pair, pair ^ p2 ^ p3)
    };
    let mut run = 64;
    while n - at >= 64 {
        if !(U8x32::load(s, at) | U8x32::load(s, at + 32)).any_high()
            && s[at - 3..at].iter().all(|b| *b < 128)
        {
            at += 64 + ascii_prefix(&s[at + 64..]) / 64 * 64;
            run = 64;
            continue;
        }
        let take = run.min((n - at) / 64 * 64);
        let (mut pairs, mut conts) = (zero, zero);
        for w in s[at - 3..at + take].windows(35).step_by(32) {
            let (p, c) = check(w.try_into().unwrap());
            pairs |= p;
            conts |= c;
        }
        let bad = (pairs & U8x32::splat(127)) | (conts & U8x32::splat(128));
        if bad.any() {
            return false;
        }
        at += take;
        run = (run * 2).min(RUN_MAX);
    }
    // The last scalar of the blocks may continue into the tail.
    let back = (1..=3)
        .find(|k| s[at - k] & 0xc0 != 0x80)
        .filter(|k| s[at - k] >= 0xc0)
        .unwrap_or(0);
    std::str::from_utf8(&s[at - back..]).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Demo;
    impl ByteSet for Demo {
        const SET: &'static [u8] = b"\0\n&<>[]~";
    }

    #[test]
    fn set_tests_match_membership_for_every_byte() {
        for b in 0..=255u8 {
            let want = Demo::SET.contains(&b);
            let m = Demo::test(U8x32::splat(b));
            assert_eq!(m.bitmask(), if want { u32::MAX } else { 0 }, "{b}");
            assert_eq!(Demo::LUT[usize::from(b)], want);
        }
    }

    #[test]
    fn find_first_agrees_with_a_byte_loop() {
        let is = |b: u8| b == b'&';
        for len in 0..150 {
            for at in 0..=len {
                let mut s = vec![b'a'; len];
                if at < len {
                    s[at] = b'&';
                }
                for from in [0, at / 2, at] {
                    let got = find_first(&s, from, |v| v.eq(b'&'), is);
                    assert_eq!(got, at, "{len} {from}");
                }
            }
        }
    }

    #[test]
    fn utf8_validation_agrees_with_std() {
        let bits = [
            "a",
            "é",
            "漢",
            "👩",
            "\u{7ff}",
            "\u{800}",
            "\u{d7ff}",
            "\u{e000}",
            "\u{10ffff}",
        ];
        let broken: [&[u8]; 12] = [
            b"\x80",
            b"\xc0\x80",
            b"\xc3",
            b"\xe0\x80\x80",
            b"\xe3\x81",
            b"\xed\xa0\x80",
            b"\xf0\x80\x80\x80",
            b"\xf0\x9f\x8c",
            b"\xf4\x90\x80\x80",
            b"\xf5\x80\x80\x80",
            b"\xff",
            b"\xe3\x81\x82\x82",
        ];
        let mut x = 1u64;
        let mut next = |n: usize| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x % n as u64) as usize
        };
        for round in 0..4000 {
            let mut s = vec![];
            for _ in 0..next(300) {
                let b = bits[if round % 3 == 0 {
                    next(9)
                } else {
                    next(9) * next(2)
                }];
                s.extend_from_slice(b.as_bytes());
            }
            if round % 2 == 0 {
                let at = next(s.len() + 1);
                s.splice(at..at, broken[next(12)].iter().copied());
            }
            s.truncate(s.len() - next(3).min(s.len()));
            assert_eq!(is_utf8(&s), std::str::from_utf8(&s).is_ok(), "{s:x?}");
        }
    }
}
