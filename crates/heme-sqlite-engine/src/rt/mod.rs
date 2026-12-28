//! The parts of Blood's `std` that the engine is written against, from `heme-rt` under the names that
//! the engine has for them.

pub mod bytes;
mod copy;
pub mod fs;
#[cfg(test)]
pub mod layers;
pub mod shm;
#[cfg(test)]
pub mod sim;
pub mod simd;
#[cfg(test)]
pub mod testing;

pub use heme_rt::bytes::{
    cmp as cmp_bytes, common_prefix_len, eq as bytes_eq, eq_ignore_ascii_case as bytes_eq_ci,
    find as find_seq, find_byte, find_byte2, find_byte3, find_non_ascii, is_valid_utf8, mask64,
};
pub use heme_rt::bytes_::{
    push_hex_decoded, push_i64 as push_i64_text, push_scalar, push_u64 as push_u64_text,
};
pub use heme_rt::enc::hex_nibble;
pub use heme_rt::hash::{FNV_BASIS, FNV_PRIME};
pub use heme_rt::json::{bytes_encoded_len as json_encoded_len, push_str_bytes as push_json_str};
pub use heme_rt::num::{
    parse_f64, parse_f64_bytes, parse_i64, parse_i64_bytes, parse_u64, parse_u64_radix,
};
pub use heme_rt::path::PathFlavor;
pub use heme_rt::rand::{SPLITMIX_GAMMA, splitmix_mix};
pub use heme_rt::slice::{sort_i64, sort_u64, sort_unstable};
pub use heme_rt::spare::{SpareWriter, write_spare};
pub use heme_rt::sys::clock::now as now_ns;
pub use heme_rt::text::{decimal_len, fmt_f64_fixed, write_i64};
pub use heme_rt::time::{Date, civil_from_days, days_from_civil, days_in_month};
pub use heme_rt::{
    Bytes, DenseId, Duration, Malformed, NotFound, OneOf2, Os, Overflow, Rng, SecureMap, SipHash,
    SipKey, Span, Str, bytes_to_str, bytes_to_str as str_from_utf8, mul_hi, scope::Scoped,
    target_os,
};

/// `std.bytes.starts_with`.
#[inline]
pub fn bytes_start_with(d: &[u8], prefix: &[u8]) -> bool {
    d.get(..prefix.len()).is_some_and(|d| bytes_eq(d, prefix))
}
/// `std.text.eq_ignore_ascii_case`.
#[inline]
pub fn text_eq_ci(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}
/// Nanoseconds since 1970-01-01, in UTC.
pub fn clock_wall_now_ns() -> i64 {
    heme_rt::sys::clock::wall().ns
}

/// Text as a value of its own.
pub trait ToText {
    fn to_text(&self) -> Str;
}
impl ToText for str {
    #[inline]
    fn to_text(&self) -> Str {
        Str::from(self)
    }
}
macro_rules! numbers {
    ($($t:ty)*) => {$(
        impl ToText for $t {
            fn to_text(&self) -> Str {
                heme_rt::text(&[self])
            }
        }
    )*};
}
numbers!(u32 u64 i64);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_other_byte_at_any_place_of_any_length_is_noticed() {
        for n in (0..140).chain([255, 256, 257, 300]) {
            let a: Vec<u8> = (0..n).map(|i| b"aZ@[`{m\x00"[i % 8]).collect();
            assert!(bytes_eq(&a, &a.clone()) && bytes_start_with(&a, &a));
            assert!(!bytes_start_with(&a, &[&a[..], b"x"].concat()));
            for at in 0..n {
                for flip in [1, 0x20, 0x80] {
                    let mut b = a.clone();
                    b[at] ^= flip;
                    assert!(!bytes_eq(&a, &b), "{n} {at} {flip}");
                    let (Ok(s), Ok(t)) = (std::str::from_utf8(&a), std::str::from_utf8(&b)) else {
                        continue;
                    };
                    let want = s.eq_ignore_ascii_case(t);
                    assert_eq!(text_eq_ci(s, t), want, "{n} {at} {flip}");
                    let long = [b"..", &a[..], b"."].concat();
                    assert_eq!(
                        bytes_eq_ci(&long, 2, 2 + n as u64, t),
                        want,
                        "{n} {at} {flip}"
                    );
                }
            }
        }
    }

    #[test]
    fn case_is_ignored_for_ascii_letters_only() {
        for n in [1, 3, 7, 8, 9, 15, 16, 17, 31, 32, 33, 64, 65] {
            for x in 0..128 {
                for y in 0..128 {
                    let (s, t) = (
                        char::from(x).to_string().repeat(n),
                        char::from(y).to_string().repeat(n),
                    );
                    let want = x.eq_ignore_ascii_case(&y);
                    assert_eq!(text_eq_ci(&s, &t), want, "{n} {x} {y}");
                    assert_eq!(
                        bytes_eq_ci(s.as_bytes(), 0, n as u64, &t),
                        want,
                        "{n} {x} {y}"
                    );
                }
            }
        }
    }
}
