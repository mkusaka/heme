//! Translated from `std.bigint`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/bigint.blood
/// Compares magnitudes only, ignoring both signs.
pub(crate) fn big_cmp_mag(a: &BigInt, b: &BigInt) -> Ordering {
    let an: u64 = a.limbs.len() as u64;
    let bn: u64 = b.limbs.len() as u64;
    if an != bn {
        return if an < bn {
            Ordering::Less
        } else {
            Ordering::Greater
        };
    }
    let mut i: u64 = an;
    while i > 0 {
        i -= 1;
        let av: u64 = a.limbs[i as usize];
        let bv: u64 = b.limbs[i as usize];
        if av != bv {
            return if av < bv {
                Ordering::Less
            } else {
                Ordering::Greater
            };
        }
    }
    Ordering::Equal
}

// std/bigint/arith.blood
/// Checks `a == b` by OR-reducing 4 `u64` limbs (32 bytes) per branch.
pub(crate) fn slices_eq_u64(a: &[u64], b: &[u64]) -> bool {
    let n: u64 = a.len() as u64;
    if b.len() as u64 != n {
        return false;
    }
    assert!(a.len() as u64 == n && b.len() as u64 == n);
    let mut i: u64 = 0;
    if n >= 4 {
        let lim: u64 = n.wrapping_sub(4);
        while i <= lim {
            let d: u64 = (a[i as usize] ^ b[i as usize])
                | (a[i.wrapping_add(1) as usize] ^ b[i.wrapping_add(1) as usize])
                | (a[i.wrapping_add(2) as usize] ^ b[i.wrapping_add(2) as usize])
                | (a[i.wrapping_add(3) as usize] ^ b[i.wrapping_add(3) as usize]);
            if d != 0 {
                return false;
            }
            i = i.wrapping_add(4);
        }
    }
    while i < n {
        if a[i as usize] != b[i as usize] {
            return false;
        }
        i = i.wrapping_add(1);
    }
    true
}

// std/bigint.blood
/// The base-`radix` text of `x`, for a radix already known to be `2..=36`.
pub(crate) fn big_to_str(x: &BigInt, radix: u32) -> Str {
    let n: u64 = x.limbs.len() as u64;
    if n == 0 {
        return Str::lit("0");
    }
    if radix == 10 {
        // Single-limb `u64` magnitudes format to at most 21 ASCII bytes ("-" + 20 digits <= 23 SSO).
        // Single-limb `u64` magnitudes format to at most 21 ASCII bytes ("-" + 20 digits <= 23 SSO).
        if n == 1 {
            let mut tmp: [u8; 24] = [0u8; 24];
            let mut at: u64 = 0;
            if x.neg {
                tmp[0] = 45;
                at = 1;
            }
            at = rt::text::write_decimal(&mut tmp, at, x.limbs[0]);
            return Str::from(rt::raw_str_view(&tmp[..at as usize]));
        }
        if n <= 58 {
            let src = &x.limbs;
            let mut w_arr: [u64; 58] = [0u64; 58];
            let mut p_arr: [u64; 64] = [0u64; 64];
            let mut i: u64 = 0;
            while i < n {
                w_arr[i as usize] = src[i as usize];
                i += 1;
            }
            return rt::bigint::big_fmt_dec(x.neg, &mut w_arr, n, &mut p_arr);
        }
        let mut dwork: Vec<u64> = rt::clone_vec(&x.limbs);
        // `log_{10^18}(2^64) = 1.0703 < 1.125 = 1 + 1/8`.
        // `log_{10^18}(2^64) = 1.0703 < 1.125 = 1 + 1/8`.
        let pcap: u64 = n + (n >> 3u64) + 2;
        let mut dparts: Vec<u64> = vec![0; pcap as usize];
        let ws = &mut dwork[..n as usize];
        let ps = &mut dparts[..pcap as usize];
        return rt::bigint::big_fmt_dec(x.neg, ws, n, ps);
    }
    if radix >= 2 && radix <= 32 && (radix & (radix - 1)) == 0 {
        let k: u64 = radix.trailing_zeros() as u32 as u64;
        let bits: u64 = x.bit_len();
        let digits: u64 = (bits + k - 1) / k;
        let total: u64 = digits + (if x.neg { 1 } else { 0 });
        let src = &x.limbs;
        if total <= 23 {
            let mut tmp: [u8; 24] = [0u8; 24];
            let at: u64 = rt::bigint::big_write_pow2(&mut tmp, x.neg, src, k, digits);
            return Str::from(rt::raw_str_view(&tmp[..at as usize]));
        }
        let mut out: Vec<u8> = Vec::new();
        rt::grow_u8(&mut out, 0, total);
        let dst = &mut out[..total as usize];
        if radix == 16 {
            assert!(src.len() as u64 == n && dst.len() as u64 == total);
            let mut at: u64 = 0;
            if x.neg {
                dst[0] = 45;
                at = 1;
            }
            let top: u64 = src[(n - 1) as usize];
            let top_nib: u64 = ((64 - top.leading_zeros() as u64) + 3) >> 2u64;
            let mut s0: u64 = top_nib * 4;
            while s0 > 0 {
                s0 -= 4;
                dst[at as usize] = rt::bigint::big_digit_char(((top >> s0) & 15) as u32);
                at += 1;
            }
            let mut wi: u64 = n - 1;
            while wi > 0 {
                wi -= 1;
                let lv: u64 = src[wi as usize];
                store_u64_le(dst, at, rt::bigint::fmt_hex_u32_le((lv >> 32u64) as u32));
                store_u64_le(dst, at + 8, rt::bigint::fmt_hex_u32_le(lv as u32));
                at += 16;
            }
            return Str::from(rt::text_into_str(out, at));
        }
        if radix == 2 {
            assert!(src.len() as u64 == n && dst.len() as u64 == total);
            let mut at: u64 = 0;
            if x.neg {
                dst[0] = 45;
                at = 1;
            }
            let top: u64 = src[(n - 1) as usize];
            let mut s0: u64 = 64 - top.leading_zeros() as u64;
            while s0 > 0 {
                s0 -= 1;
                dst[at as usize] = 48 + ((top >> s0) & 1) as u8;
                at += 1;
            }
            let mut wi: u64 = n - 1;
            while wi > 0 {
                wi -= 1;
                let lv: u64 = src[wi as usize];
                let mut b: u64 = 0;
                while b < 8 {
                    let sh: u64 = (7 - b) * 8;
                    let xb: u64 = (((lv >> sh) & 0xff).wrapping_mul(0x8040_2010_0804_0201) >> 7u64)
                        & 0x0101_0101_0101_0101;
                    store_u64_le(dst, at + b * 8, xb | 0x3030_3030_3030_3030);
                    b += 1;
                }
                at += 64;
            }
            return Str::from(rt::text_into_str(out, at));
        }
        let at: u64 = rt::bigint::big_write_pow2(dst, x.neg, src, k, digits);
        return Str::from(rt::text_into_str(out, at));
    }
    let (chunk_len, chunk_mul): (u32, u64) = rt::bigint::big_radix_chunk(radix);
    let mut work: Vec<u64> = rt::clone_vec(&x.limbs);
    let bits: u64 = 64 - chunk_mul.leading_zeros() as u64;
    let shift_b: u64 = if bits > 1 { bits - 1 } else { 1 };
    let mut parts: Vec<u64> = Vec::with_capacity(((n * 64) / shift_b + 2) as usize);
    while !work.is_empty() {
        parts.push(rt::bigint::bigint_div_u64(&mut work, chunk_mul));
    }
    let mut s: Str = Str::with_capacity(
        (parts.len() as u64 * chunk_len as u64 + (if x.neg { 1 } else { 0 })) as usize,
    );
    if x.neg {
        rt::text::push_byte(&mut s, b'-');
    }
    let top: u64 = parts.len() as u64 - 1;
    rt::bigint::big_push_digits(&mut s, parts[top as usize], radix, 0);
    let mut k: u64 = top;
    while k > 0 {
        k -= 1;
        rt::bigint::big_push_digits(&mut s, parts[k as usize], radix, chunk_len as u64);
    }
    s
}

// std/bigint.blood
/// `v = v / d` in place and truncated, returning the remainder.
pub(crate) fn bigint_div_u64(v: &mut Vec<u64>, d: u64) -> u64 {
    assert!(d > 0);
    let n: u64 = v.len() as u64;
    if n == 0 || d == 1 {
        return 0;
    }
    if n == 1 {
        let top: u64 = v[0];
        let q: u64 = top / d;
        if q == 0 {
            v.truncate(0);
        } else {
            v[0] = q;
        }
        return top.wrapping_sub(q.wrapping_mul(d));
    }
    let sh: u64 = d.leading_zeros() as u64;
    let dn: u64 = d.wrapping_shl(sh as u32);
    let inv: u64 = rt::bigint::gm_inv_norm(dn);
    let mut rem: u64 = 0;
    let mut new_n: u64 = n;
    {
        let vs = &mut v[..n as usize];
        assert_eq!(vs.len() as u64, n);
        let mut i: u64 = n.wrapping_sub(1);
        let top: u64 = vs[i as usize];
        let q0: u64 = top / d;
        vs[i as usize] = q0;
        rem = top.wrapping_sub(q0.wrapping_mul(d));
        if sh == 0 {
            while i > 0 {
                i = i.wrapping_sub(1);
                let (q, nr): (u64, u64) = rt::bigint::gm_div_2by1(rem, vs[i as usize], dn, inv);
                vs[i as usize] = q;
                rem = nr;
            }
        } else {
            let rsh: u64 = 64u64.wrapping_sub(sh);
            let mut rem_n: u64 = rem.wrapping_shl(sh as u32);
            while i > 0 {
                i = i.wrapping_sub(1);
                let limb: u64 = vs[i as usize];
                let (q, nr): (u64, u64) = rt::bigint::gm_div_2by1(
                    rem_n | limb.wrapping_shr(rsh as u32),
                    limb.wrapping_shl(sh as u32),
                    dn,
                    inv,
                );
                vs[i as usize] = q;
                rem_n = nr;
            }
            rem = rem_n.wrapping_shr(sh as u32);
        }
        new_n = rt::bigint::trim_len(vs, 0, n);
    }
    v.truncate(new_n as usize);
    rem
}

// std/bigint.blood
#[inline]
pub(crate) fn trim_len(s: &[u64], off: u64, len: u64) -> u64 {
    let mut n: u64 = len;
    while n > 0 && s[off.wrapping_add(n).wrapping_sub(1) as usize] == 0 {
        n = n.wrapping_sub(1);
    }
    n
}

// std/bigint.blood
/// The largest `radix^k` that fits `u64`, and `k`: the digit chunk a parse or print splits on.
pub(crate) fn big_radix_chunk(radix: u32) -> (u32, u64) {
    assert!(radix >= 2 && radix <= 36);
    let r: u64 = radix as u64;
    let mut mul: u64 = r;
    let mut len: u32 = 1;
    while mul <= u64::MAX / r {
        mul = mul * r;
        len += 1;
    }
    (len, mul)
}

// std/bigint.blood
/// The ASCII digit for a value below 36.
pub(crate) fn big_digit_char(d: u32) -> u8 {
    if d < 10 {
        b'0' + d as u8
    } else {
        b'a' + (d - 10) as u8
    }
}

// std/bigint.blood
pub(crate) fn big_fmt_dec(neg: bool, w: &mut [u64], len: u64, parts: &mut [u64]) -> Str {
    let mut wlen: u64 = len;
    let mut pcount: u64 = 0;
    while wlen > 0 {
        let (next_n, r): (u64, u64) = rt::bigint::bigint_div_1e18(w, wlen);
        parts[pcount as usize] = r;
        pcount = pcount.wrapping_add(1);
        wlen = next_n;
    }
    let top: u64 = pcount.wrapping_sub(1);
    let total: u64 = u64::wrapping_add(
        (if neg { 1 } else { 0 }),
        rt::text::decimal_len(parts[top as usize]),
    )
    .wrapping_add(top.wrapping_mul(18));
    if total <= 23 {
        let mut tmp: [u8; 24] = [0u8; 24];
        let at: u64 = rt::bigint::big_write_dec_parts(&mut tmp, neg, parts, top);
        return Str::from(rt::raw_str_view(&tmp[..at as usize]));
    }
    let mut out: Vec<u8> = Vec::new();
    rt::grow_u8(&mut out, 0, total);
    let dst = &mut out[..total as usize];
    let at: u64 = rt::bigint::big_write_dec_parts(dst, neg, parts, top);
    Str::from(rt::text_into_str(out, at))
}

// std/bigint.blood
/// Appends `v` in `radix`, left-padded with zeros to `width` digits.
pub(crate) fn big_push_digits(s: &mut Str, v: u64, radix: u32, width: u64) {
    let mut buf: [u8; 64] = [0u8; 64];
    let r: u64 = radix as u64;
    let mut x: u64 = v;
    let mut n: u64 = 0;
    if x == 0 {
        buf[0] = b'0';
        n = 1;
    }
    while x > 0 {
        buf[n as usize] = rt::bigint::big_digit_char((x % r) as u32);
        n += 1;
        x = x / r;
    }
    while n < width {
        buf[n as usize] = b'0';
        n += 1;
    }
    let mut j: u64 = n;
    while j > 0 {
        j -= 1;
        let d: u8 = buf[j as usize];
        if d < 128 {
            rt::text::push_byte(s, d);
        } else {
            s.push_str(&rt::text::from_scalar(d as u32));
        }
    }
}

// std/bigint.blood
#[inline]
pub(crate) fn big_write_pow2(dst: &mut [u8], neg: bool, src: &[u64], k: u64, digits: u64) -> u64 {
    let n: u64 = src.len() as u64;
    let mut at: u64 = 0;
    if neg {
        dst[0] = 45;
        at = 1;
    }
    let mask: u64 = 1u64.wrapping_shl(k as u32).wrapping_sub(1);
    let mut j: u64 = digits;
    while j > 0 {
        j = j.wrapping_sub(1);
        let bitpos: u64 = j.wrapping_mul(k);
        let w: u64 = bitpos >> 6u64;
        let off: u64 = bitpos & 63;
        let lo: u64 = src[w as usize].wrapping_shr(off as u32);
        let bits: u64 = if off.wrapping_add(k) > 64 && w.wrapping_add(1) < n {
            lo | src[w.wrapping_add(1) as usize].wrapping_shl(64u64.wrapping_sub(off) as u32)
        } else {
            lo
        };
        dst[at as usize] = rt::bigint::big_digit_char((bits & mask) as u32);
        at = at.wrapping_add(1);
    }
    at
}

// std/bigint.blood
#[inline(always)]
pub(crate) fn fmt_hex_u32_le(x: u32) -> u64 {
    let t: u64 = x.swap_bytes() as u64;
    let p0: u64 = (t | (t << 16u64)) & 0x0000_ffff_0000_ffff;
    let p1: u64 = (p0 | (p0 << 8u64)) & 0x00ff_00ff_00ff_00ff;
    let nib: u64 = ((p1 >> 4u64) | (p1 << 8u64)) & 0x0f0f_0f0f_0f0f_0f0f;
    let gt9: u64 = (nib.wrapping_add(0x0606_0606_0606_0606) & 0x1010_1010_1010_1010) >> 4u64;
    nib.wrapping_add(0x3030_3030_3030_3030)
        .wrapping_add(gt9.wrapping_mul(39))
}

// std/bigint.blood
/// One Granlund-Moller Algorithm 4 2-by-1 normalized `u64` division step for `dn >= 2^63`,
/// `u1 < dn`, and `inv = gm_inv_norm(dn)`, returning `(q, r)` with `u1 * 2^64 + u0 = q * dn + r`.
#[inline(always)]
pub(crate) fn gm_div_2by1(u1: u64, u0: u64, dn: u64, inv: u64) -> (u64, u64) {
    let p: rt::u64_::Wide = rt::u64_::mul_wide(u1, inv);
    let (q0, c0): (u64, u64) = rt::u64_::add_carry(p.lo, u0, 0);
    let mut q1: u64 = p.hi.wrapping_add(u1).wrapping_add(c0).wrapping_add(1);
    let mut r: u64 = u0.wrapping_sub(q1.wrapping_mul(dn));
    if r > q0 {
        q1 = q1.wrapping_sub(1);
        r = r.wrapping_add(dn);
    }
    if r >= dn {
        q1 = q1.wrapping_add(1);
        r = r.wrapping_sub(dn);
    }
    (q1, r)
}

// std/bigint.blood
/// Exact `floor((2^128 - 1) / d) - 2^64` for normalized `d >= 2^63` (Granlund-Moller Alg 4
/// reciprocal word). Uses a strict 32-bit lower bound from `d_hi = (d >> 32) + 1` followed by one
/// remainder refinement (at most two `u64` divisions, plus a short `2^32`-step and unit-step adjustment).
#[inline]
pub(crate) fn gm_inv_norm(d: u64) -> u64 {
    assert!(d >= 0x8000_0000_0000_0000);
    if d == u64::MAX {
        return 1;
    }
    let d_hi: u64 = (d >> 32u64).wrapping_add(1);
    let mut v: u64 = if d_hi == 0x1_0000_0000 {
        0
    } else {
        (((0xffff_ffffu64.wrapping_sub(d_hi) << 32u64) | 0xffff_ffff) / d_hi) << 32u64
    };
    // Exact remainder `r = (2^128 - 1) - (2^64 + v) * d >= 0` since `(2^64 + v) * d < (2^64 + v) * d_hi * 2^32 <= 2^128`.
    // Exact remainder `r = (2^128 - 1) - (2^64 + v) * d >= 0` since `(2^64 + v) * d < (2^64 + v) * d_hi * 2^32 <= 2^128`.
    let p: rt::u64_::Wide = rt::u64_::mul_wide(v, d);
    let mut r_lo: u64 = u64::MAX.wrapping_sub(p.lo);
    let mut r_hi: u64 = u64::MAX.wrapping_sub(d).wrapping_sub(p.hi);
    while r_hi >= 0x1_0000_0000 {
        v = v.wrapping_add(0x1_0000_0000);
        let q: rt::u64_::Wide = rt::u64_::mul_wide(0x1_0000_0000u64, d);
        let b0: u64 = if r_lo < q.lo { 1 } else { 0 };
        r_lo = r_lo.wrapping_sub(q.lo);
        r_hi = r_hi.wrapping_sub(q.hi).wrapping_sub(b0);
    }
    let dq: u64 = ((r_hi << 32u64) | (r_lo >> 32u64)) / d_hi;
    v = v.wrapping_add(dq);
    let qp: rt::u64_::Wide = rt::u64_::mul_wide(dq, d);
    let b1: u64 = if r_lo < qp.lo { 1 } else { 0 };
    r_lo = r_lo.wrapping_sub(qp.lo);
    r_hi = r_hi.wrapping_sub(qp.hi).wrapping_sub(b1);
    while r_hi > 0 || r_lo >= d {
        v = v.wrapping_add(1);
        let b2: u64 = if r_lo < d { 1 } else { 0 };
        r_lo = r_lo.wrapping_sub(d);
        r_hi = r_hi.wrapping_sub(b2);
    }
    v
}

// std/bigint.blood
#[inline]
pub(crate) fn big_write_dec_parts(dst: &mut [u8], neg: bool, parts: &[u64], top: u64) -> u64 {
    let mut at: u64 = 0;
    if neg {
        dst[0] = 45;
        at = 1;
    }
    at = rt::text::write_decimal(dst, at, parts[top as usize]);
    let mut k: u64 = top;
    while k > 0 {
        k = k.wrapping_sub(1);
        let v: u64 = parts[k as usize];
        let pad: u64 = 18u64.wrapping_sub(rt::text::decimal_len(v));
        let mut p: u64 = 0;
        while p < pad {
            dst[at as usize] = 48;
            at = at.wrapping_add(1);
            p = p.wrapping_add(1);
        }
        at = rt::text::write_decimal(dst, at, v);
    }
    at
}

// std/bigint.blood
/// Divides `v[0..len]` by `10^18` in place using [[gm_div_2by1]] (`10^18 << 4 = 0xde0b6b3a76400000`,
/// `inv = 0x2725dd1d243aba0e`), returning `(new_len, rem)`.
pub(crate) fn bigint_div_1e18(v: &mut [u64], len: u64) -> (u64, u64) {
    assert!(v.len() as u64 >= len);
    let mut rem_n: u64 = 0;
    let mut i: u64 = len;
    while i > 0 {
        i = i.wrapping_sub(1);
        let limb: u64 = v[i as usize];
        let (q, nr): (u64, u64) = rt::bigint::gm_div_2by1(
            rem_n | (limb >> 60u64),
            limb << 4u64,
            0xde0b_6b3a_7640_0000,
            0x2725_dd1d_243a_ba0e,
        );
        v[i as usize] = q;
        rem_n = nr;
    }
    (rt::bigint::trim_len(v, 0, len), rem_n >> 4u64)
}
