//! Equality of bytes, exact and without regard to ASCII case, as Blood's std has it. Translated from
//! `std/bytes.blood`, `std/bytes/ops.blood` and `std/text/case.blood`.
use super::bytes::{load_u32_le, load_u64_le};
use super::find::common_prefix_len_long;
use heme_simd::{M8x16, M8x32, U8x16, U8x32};

/// `std.bytes.eq`. `==` on slices calls `memcmp`.
#[inline]
pub fn bytes_eq(a: &[u8], b: &[u8]) -> bool {
    let n = a.len() as u64;
    if n != b.len() as u64 {
        false
    } else if n == 0 {
        true
    } else if (8..=16).contains(&n) {
        let t = n - 8;
        ((load_u64_le(a, 0) ^ load_u64_le(b, 0)) | (load_u64_le(a, t) ^ load_u64_le(b, t))) == 0
    } else if (4..8).contains(&n) {
        let t = n - 4;
        ((load_u32_le(a, 0) ^ load_u32_le(b, 0)) | (load_u32_le(a, t) ^ load_u32_le(b, t))) == 0
    } else {
        eq_other(a, b)
    }
}

#[inline(never)]
fn eq_other(a: &[u8], b: &[u8]) -> bool {
    let n = a.len();
    if n != b.len() {
        false
    } else if n == 0 {
        true
    } else if n == 1 {
        a[0] == b[0]
    } else if n < 4 {
        a[0] == b[0] && a[1] == b[1] && (n == 2 || a[2] == b[2])
    } else if n < 16 {
        eq_long(a, b)
    } else if n <= 32 {
        let d = (U8x16::load(a, 0) ^ U8x16::load(b, 0))
            | (U8x16::load(a, n - 16) ^ U8x16::load(b, n - 16));
        d.eq(U8x16::splat(0)).bitmask() == 0xffff
    } else if n <= 64 {
        let d = (U8x32::load(a, 0) ^ U8x32::load(b, 0))
            | (U8x32::load(a, n - 32) ^ U8x32::load(b, n - 32));
        d.eq(U8x32::splat(0)).bitmask() == 0xffff_ffff
    } else {
        eq_long(a, b)
    }
}

fn eq_long(a: &[u8], b: &[u8]) -> bool {
    common_prefix_len_long(a, b) == a.len() as u64
}

/// `std.bytes.starts_with`.
#[inline]
pub fn bytes_start_with(d: &[u8], prefix: &[u8]) -> bool {
    prefix.len() <= d.len() && bytes_eq(&d[..prefix.len()], prefix)
}

/// `std.bytes.eq_ignore_ascii_case`: whether `bytes[from..to]` is `lit`.
pub fn bytes_eq_ci(bytes: &[u8], from: u64, to: u64, lit: &str) -> bool {
    assert!(from <= to && to <= bytes.len() as u64);
    let n = lit.len();
    if (to - from) as usize != n {
        return false;
    }
    let sub = &bytes[from as usize..to as usize];
    let lb = lit.as_bytes();
    let mut i = 0;
    let same32 = |i: usize| {
        U8x32::load(sub, i)
            .to_ascii_lower()
            .eq(U8x32::load(lb, i).to_ascii_lower())
    };
    if n >= 64 {
        while i <= n - 64 {
            if (same32(i) & same32(i + 32)).bitmask() != 0xffff_ffff {
                return false;
            }
            i += 64;
        }
    }
    if n - i >= 32 {
        if same32(i).bitmask() != 0xffff_ffff {
            return false;
        }
        i += 32;
    }
    if n - i >= 16 {
        let a = U8x16::load(sub, i).to_ascii_lower();
        if a.eq(U8x16::load(lb, i).to_ascii_lower()).bitmask() != 0xffff {
            return false;
        }
        i += 16;
    }
    (i..n).all(|k| sub[k].to_ascii_lowercase() == lb[k].to_ascii_lowercase())
}

/// `std.text.eq_ignore_ascii_case`.
pub fn text_eq_ci(a: &str, b: &str) -> bool {
    let (ab, bb) = (a.as_bytes(), b.as_bytes());
    let n = ab.len() as u64;
    if bb.len() as u64 != n {
        return false;
    }
    if n >= 16 {
        return text_eq_icase_simd(ab, bb);
    }
    if n >= 8 {
        eq_icase_u64(load_u64_le(ab, 0), load_u64_le(bb, 0))
            && ((n & 7) == 0 || eq_icase_u64(load_u64_le(ab, n - 8), load_u64_le(bb, n - 8)))
    } else {
        for i in 0..n as usize {
            if ab[i].to_ascii_lowercase() != bb[i].to_ascii_lowercase() {
                return false;
            }
        }
        true
    }
}

fn text_eq_icase_simd(ab: &[u8], bb: &[u8]) -> bool {
    let n: u64 = ab.len() as u64;
    if ab.len() as u64 != n || bb.len() as u64 != n {
        return false;
    }
    if n >= 64 {
        let lim: u64 = n.wrapping_sub(64);
        let blocks: u64 = n >> 6u64;
        let mut i: u64 = 0;
        for _ in 0u64..blocks {
            if i > lim {
                break;
            }
            let b0: U8x32 =
                diff_icase_vec32(U8x32::load(ab, i as usize), U8x32::load(bb, i as usize));
            let b1: U8x32 = diff_icase_vec32(
                U8x32::load(ab, i.wrapping_add(32) as usize),
                U8x32::load(bb, i.wrapping_add(32) as usize),
            );
            if (b0 | b1).eq(U8x32::splat(0u8)).bitmask() != 0xffff_ffff {
                return false;
            }
            i = i.wrapping_add(64);
        }
        if i == n {
            return true;
        }
        let b0: U8x32 =
            diff_icase_vec32(U8x32::load(ab, lim as usize), U8x32::load(bb, lim as usize));
        let b1: U8x32 = diff_icase_vec32(
            U8x32::load(ab, lim.wrapping_add(32) as usize),
            U8x32::load(bb, lim.wrapping_add(32) as usize),
        );
        return (b0 | b1).eq(U8x32::splat(0u8)).bitmask() == 0xffff_ffff;
    }
    if n >= 32 {
        let lim: u64 = n.wrapping_sub(32);
        if diff_icase_vec32(U8x32::load(ab, 0), U8x32::load(bb, 0))
            .eq(U8x32::splat(0u8))
            .bitmask()
            != 0xffff_ffff
        {
            return false;
        }
        return lim == 0
            || diff_icase_vec32(U8x32::load(ab, lim as usize), U8x32::load(bb, lim as usize))
                .eq(U8x32::splat(0u8))
                .bitmask()
                == 0xffff_ffff;
    }
    if n >= 16 {
        let lim: u64 = n.wrapping_sub(16);
        if diff_icase_vec16(U8x16::load(ab, 0), U8x16::load(bb, 0))
            .eq(U8x16::splat(0u8))
            .bitmask()
            != 0xffff
        {
            return false;
        }
        return lim == 0
            || diff_icase_vec16(U8x16::load(ab, lim as usize), U8x16::load(bb, lim as usize))
                .eq(U8x16::splat(0u8))
                .bitmask()
                == 0xffff;
    }
    false
}
/// SWAR ASCII-case-insensitive 8-byte equality: differing bytes may flip only bit `0x20` and only
/// when the byte is an ASCII letter (`'A'..'Z'` / `'a'..'z'`, high bit clear).
#[inline(always)]
fn eq_icase_u64(x: u64, y: u64) -> bool {
    let d: u64 = x ^ y;
    if d == 0 {
        return true;
    }
    if (d & 0xdfdf_dfdf_dfdf_dfdf) != 0 {
        return false;
    }
    let lo7: u64 = (x | 0x2020_2020_2020_2020) & 0x7f7f_7f7f_7f7f_7f7f;
    let ge_a: u64 = lo7.wrapping_add(0x1f1f_1f1f_1f1f_1f1f) & 0x8080_8080_8080_8080;
    let gt_z: u64 = lo7.wrapping_add(0x0505_0505_0505_0505) & 0x8080_8080_8080_8080;
    let alpha: u64 = ge_a & !gt_z;
    ((d << 2u64) & (x | !alpha)) == 0
}
/// Zero in every lane where `x` and `y` match ignoring ASCII case; non-zero otherwise.
#[inline(always)]
fn diff_icase_vec32(x: U8x32, y: U8x32) -> U8x32 {
    let d: U8x32 = x ^ y;
    let alpha: M8x32 = (x | U8x32::splat(32)).in_range(97, 122);
    d & !alpha.select_u8(32, 0)
}
/// Zero in every lane where `x` and `y` match ignoring ASCII case; non-zero otherwise.
#[inline(always)]
fn diff_icase_vec16(x: U8x16, y: U8x16) -> U8x16 {
    let d: U8x16 = x ^ y;
    let alpha: M8x16 = (x | U8x16::splat(32)).in_range(97, 122);
    d & !alpha.select_u8(32, 0)
}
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
