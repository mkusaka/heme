//! Translated from `std.bigint`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/bigint.blood
/// Maximum `u64` limb count permitted by [[BigInt.shl]] and [[BigInt.pow]] (8,388,608 limbs =
/// 536,870,912 bits / 64 MiB), preventing runaway multi-exabyte allocation on unbounded shifts.
pub const MAX_LIMBS: u64 = 8_388_608;

// std/bigint.blood
/// The one constructor: strips leading zero limbs and forces zero to be non-negative.
pub(crate) fn make_bigint(sign: Sign, limbs: Vec<u64>) -> BigInt {
    let mut v: Vec<u64> = limbs;
    let mut len: u64 = v.len() as u64;
    while len > 0 && v[(len - 1) as usize] == 0 {
        len -= 1;
    }
    v.truncate(len as usize);
    if len == 0 {
        BigInt {
            neg: false,
            limbs: v,
        }
    } else {
        BigInt {
            neg: matches!(sign, Sign::Neg),
            limbs: v,
        }
    }
}

// std/bigint.blood
/// `|a| + |b|`.
pub(crate) fn big_add_mag(a: &BigInt, b: &BigInt) -> Vec<u64> {
    let as_ = &a.limbs[..];
    let bs_ = &b.limbs[..];
    let (lo, hi) = if as_.len() <= bs_.len() {
        (as_, bs_)
    } else {
        (bs_, as_)
    };
    let ln: u64 = lo.len() as u64;
    let hn: u64 = hi.len() as u64;
    let mut out: Vec<u64> = vec![0; hn.wrapping_add(1) as usize];
    let os = &mut out[..hn.wrapping_add(1) as usize];
    assert!(
        lo.len() as u64 == ln
            && hi.len() as u64 == hn
            && os.len() as u64 == hn.wrapping_add(1)
            && ln <= hn
    );
    let mut carry: u64 = 0;
    let mut i: u64 = 0;
    while i < ln {
        let av: u64 = lo[i as usize];
        let s0: u64 = av.wrapping_add(hi[i as usize]);
        let sum: u64 = s0.wrapping_add(carry);
        os[i as usize] = sum;
        // If `s0 < av` then `s0 <= u64.MAX - 1`, so `s0 + carry` cannot also wrap.
        // If `s0 < av` then `s0 <= u64.MAX - 1`, so `s0 + carry` cannot also wrap.
        carry = (if s0 < av { 1 } else { 0 }) | (if sum < s0 { 1 } else { 0 });
        i = i.wrapping_add(1);
    }
    while i < hn && carry != 0 {
        let sum: u64 = hi[i as usize].wrapping_add(1);
        os[i as usize] = sum;
        carry = if sum == 0 { 1 } else { 0 };
        i = i.wrapping_add(1);
    }
    while i < hn {
        os[i as usize] = hi[i as usize];
        i = i.wrapping_add(1);
    }
    if carry != 0 {
        os[hn as usize] = 1;
    } else {
        out.truncate(hn as usize);
    }
    out
}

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

// std/bigint.blood
/// `|a| - |b|`, requiring `|a| >= |b|`.
pub(crate) fn big_sub_mag(a: &BigInt, b: &BigInt) -> Vec<u64> {
    let as_ = &a.limbs[..];
    let bs_ = &b.limbs[..];
    let an: u64 = as_.len() as u64;
    let bn: u64 = bs_.len() as u64;
    let mut out: Vec<u64> = vec![0; an as usize];
    let os = &mut out[..an as usize];
    assert!(as_.len() as u64 == an && bs_.len() as u64 == bn && os.len() as u64 == an && bn <= an);
    let mut borrow: u64 = 0;
    let mut i: u64 = 0;
    while i < bn {
        let av: u64 = as_[i as usize];
        let (sub_v, c0): (u64, u64) = rt::u64_::add_carry(bs_[i as usize], borrow, 0);
        os[i as usize] = av.wrapping_sub(sub_v);
        borrow = c0 | (if av < sub_v { 1 } else { 0 });
        i = i.wrapping_add(1);
    }
    while i < an && borrow != 0 {
        let av: u64 = as_[i as usize];
        os[i as usize] = av.wrapping_sub(1);
        borrow = if av == 0 { 1 } else { 0 };
        i = i.wrapping_add(1);
    }
    while i < an {
        os[i as usize] = as_[i as usize];
        i = i.wrapping_add(1);
    }
    out
}

// std/bigint.blood
pub(crate) fn sign_of(x: &BigInt) -> Sign {
    if x.neg { Sign::Neg } else { Sign::Pos }
}

// std/bigint/arith.blood
/// One bitwise pass over the two's-complement forms, so all four sign pairs share one path.
pub(crate) fn big_bit_op(a: &BigInt, b: &BigInt, op: BitOp) -> BigInt {
    let an: u64 = a.limbs.len() as u64;
    let bn: u64 = b.limbs.len() as u64;
    if !a.neg && !b.neg {
        let lo: u64 = if an < bn { an } else { bn };
        let hi: u64 = if an > bn { an } else { bn };
        let cap: u64 = if matches!(op, BitOp::And) { lo } else { hi };
        let mut out: Vec<u64> = vec![0; cap as usize];
        {
            let as_ = &a.limbs[..];
            let bs_ = &b.limbs[..];
            let os = &mut out[..cap as usize];
            assert!(
                as_.len() as u64 == an
                    && bs_.len() as u64 == bn
                    && os.len() as u64 == cap
                    && lo <= cap
            );
            let mut i: u64 = 0;
            match op {
                BitOp::And => {
                    while i < lo {
                        os[i as usize] = as_[i as usize] & bs_[i as usize];
                        i = i.wrapping_add(1);
                    }
                }
                BitOp::Or => {
                    while i < lo {
                        os[i as usize] = as_[i as usize] | bs_[i as usize];
                        i = i.wrapping_add(1);
                    }
                    let (tail, tn) = if an >= bn { (as_, an) } else { (bs_, bn) };
                    assert!(tail.len() as u64 == tn && tn == cap);
                    while i < tn {
                        os[i as usize] = tail[i as usize];
                        i = i.wrapping_add(1);
                    }
                }
                BitOp::Xor => {
                    while i < lo {
                        os[i as usize] = as_[i as usize] ^ bs_[i as usize];
                        i = i.wrapping_add(1);
                    }
                    let (tail, tn) = if an >= bn { (as_, an) } else { (bs_, bn) };
                    assert!(tail.len() as u64 == tn && tn == cap);
                    while i < tn {
                        os[i as usize] = tail[i as usize];
                        i = i.wrapping_add(1);
                    }
                }
            }
        }
        return rt::bigint::make_bigint(Sign::Pos, out);
    }
    let res_neg: bool = match op {
        BitOp::And => a.neg && b.neg,
        BitOp::Or => a.neg || b.neg,
        BitOp::Xor => a.neg != b.neg,
    };
    let hi: u64 = if an > bn { an } else { bn };
    let width: u64 = hi.wrapping_add((if res_neg { 1 } else { 0 }));
    let mut out: Vec<u64> = vec![0; width as usize];
    {
        let as_ = &a.limbs[..];
        let bs_ = &b.limbs[..];
        let os = &mut out[..width as usize];
        assert!(as_.len() as u64 == an && bs_.len() as u64 == bn && os.len() as u64 == width);
        let aneg: bool = a.neg;
        let bneg: bool = b.neg;
        let mut ca: u64 = if aneg { 1 } else { 0 };
        let mut cb: u64 = if bneg { 1 } else { 0 };
        let mut cr: u64 = if res_neg { 1 } else { 0 };
        let mut i: u64 = 0;
        while i < hi {
            let ma: u64 = if i < an { as_[i as usize] } else { 0 };
            let xa: u64 = if aneg {
                let (t, c): (u64, u64) = rt::u64_::add_carry((!ma), ca, 0);
                ca = c;
                t
            } else {
                ma
            };
            let mb: u64 = if i < bn { bs_[i as usize] } else { 0 };
            let xb: u64 = if bneg {
                let (t, c): (u64, u64) = rt::u64_::add_carry((!mb), cb, 0);
                cb = c;
                t
            } else {
                mb
            };
            let limb: u64 = match op {
                BitOp::And => xa & xb,
                BitOp::Or => xa | xb,
                BitOp::Xor => xa ^ xb,
            };
            os[i as usize] = if res_neg {
                let (t, c): (u64, u64) = rt::u64_::add_carry((!limb), cr, 0);
                cr = c;
                t
            } else {
                limb
            };
            i = i.wrapping_add(1);
        }
        if res_neg {
            os[hi as usize] = cr;
        }
    }
    rt::bigint::make_bigint(if res_neg { Sign::Neg } else { Sign::Pos }, out)
}

// std/bigint/arith.blood
pub(crate) fn div_rem_signed(
    a: &BigInt,
    b: &BigInt,
    want_q: bool,
    want_r: bool,
) -> Result<(BigInt, BigInt), DivByZero> {
    if b.is_zero() {
        return Err(DivByZero {});
    }
    if matches!(rt::bigint::big_cmp_mag(a, b), Ordering::Less) {
        return Ok((
            rt::BigInt::zero(),
            if want_r {
                a.clone()
            } else {
                rt::BigInt::zero()
            },
        ));
    }
    let q_sign: Sign = if a.neg != b.neg { Sign::Neg } else { Sign::Pos };
    let r_sign: Sign = if a.neg { Sign::Neg } else { Sign::Pos };
    if b.limbs.len() == 1 {
        let d: u64 = b.limbs[0];
        if !want_q {
            let rem: u64 = rt::bigint::bigint_rem_u64(&a.limbs, d);
            let rm: Vec<u64> = if !want_r || rem == 0 {
                Vec::new()
            } else {
                vec![rem]
            };
            return Ok((rt::BigInt::zero(), rt::bigint::make_bigint(r_sign, rm)));
        }
        let mut qm: Vec<u64> = rt::clone_vec(&a.limbs);
        let rem: u64 = rt::bigint::bigint_div_u64(&mut qm, d);
        let rm: Vec<u64> = if !want_r || rem == 0 {
            Vec::new()
        } else {
            vec![rem]
        };
        return Ok((
            rt::bigint::make_bigint(q_sign, qm),
            rt::bigint::make_bigint(r_sign, rm),
        ));
    }
    let (qm, rm): (Vec<u64>, Vec<u64>) =
        rt::bigint::div_rem_mag(&a.limbs, &b.limbs, want_q, want_r);
    Ok((
        rt::bigint::make_bigint(q_sign, qm),
        rt::bigint::make_bigint(r_sign, rm),
    ))
}

// std/bigint/arith.blood
pub(crate) fn mul_slice(
    a: &[u64],
    a_off: u64,
    a_len: u64,
    b: &[u64],
    b_off: u64,
    b_len: u64,
    out: &mut [u64],
    out_off: u64,
) {
    let an: u64 = rt::bigint::trim_len(a, a_off, a_len);
    let bn: u64 = rt::bigint::trim_len(b, b_off, b_len);
    if an == 0 || bn == 0 {
        return;
    }
    let mx: u64 = if an > bn { an } else { bn };
    let mid: u64 = mx.wrapping_add(1) >> 1u64;
    if an >= rt::bigint::KARATSUBA_MIN && bn >= rt::bigint::KARATSUBA_MIN && an > mid && bn > mid {
        let a1n: u64 = an.wrapping_sub(mid);
        let b1n: u64 = bn.wrapping_sub(mid);
        rt::bigint::mul_slice(a, a_off, mid, b, b_off, mid, out, out_off);
        rt::bigint::mul_slice(
            a,
            a_off.wrapping_add(mid),
            a1n,
            b,
            b_off.wrapping_add(mid),
            b1n,
            out,
            out_off.wrapping_add(2u64.wrapping_mul(mid)),
        );
        let stride: u64 = mid.wrapping_add(1);
        if stride <= rt::bigint::KARATSUBA_STACK_STRIDE {
            let mut ss: [u64; 132] = [0u64; 132];
            let mut z1_s: [u64; 132] = [0u64; 132];
            let sa_len: u64 = rt::bigint::add_slices_into(
                &mut ss,
                0,
                a,
                a_off,
                mid,
                a,
                a_off.wrapping_add(mid),
                a1n,
            );
            let sb_len: u64 = rt::bigint::add_slices_into(
                &mut ss,
                stride,
                b,
                b_off,
                mid,
                b,
                b_off.wrapping_add(mid),
                b1n,
            );
            rt::bigint::mul_slice(&ss, 0, sa_len, &ss, stride, sb_len, &mut z1_s, 0);
            rt::bigint::karatsuba_combine(
                out,
                out_off,
                mid,
                a1n.wrapping_add(b1n),
                &mut z1_s,
                sa_len.wrapping_add(sb_len),
            );
        } else {
            let mut sums: Vec<u64> = vec![0; 2u64.wrapping_mul(stride) as usize];
            let ss = &mut sums[..2u64.wrapping_mul(stride) as usize];
            let sa_len: u64 =
                rt::bigint::add_slices_into(ss, 0, a, a_off, mid, a, a_off.wrapping_add(mid), a1n);
            let sb_len: u64 = rt::bigint::add_slices_into(
                ss,
                stride,
                b,
                b_off,
                mid,
                b,
                b_off.wrapping_add(mid),
                b1n,
            );
            let mut z1: Vec<u64> = vec![0; sa_len.wrapping_add(sb_len) as usize];
            let z1_s = &mut z1[..sa_len.wrapping_add(sb_len) as usize];
            rt::bigint::mul_slice(ss, 0, sa_len, ss, stride, sb_len, z1_s, 0);
            rt::bigint::karatsuba_combine(
                out,
                out_off,
                mid,
                a1n.wrapping_add(b1n),
                z1_s,
                sa_len.wrapping_add(sb_len),
            );
        }
        return;
    }
    if an >= rt::bigint::KARATSUBA_MIN && bn >= rt::bigint::KARATSUBA_MIN {
        if an < bn {
            rt::bigint::mul_slice(b, b_off, bn, a, a_off, an, out, out_off);
            return;
        }
        rt::bigint::mul_slice(a, a_off, bn, b, b_off, bn, out, out_off);
        let mut tmp: Vec<u64> = vec![0; 2u64.wrapping_mul(bn) as usize];
        let tmp_s = &mut tmp[..2u64.wrapping_mul(bn) as usize];
        let mut off: u64 = bn;
        while off < an {
            let rem: u64 = an.wrapping_sub(off);
            let cn: u64 = if rem < bn { rem } else { bn };
            let tlen: u64 = cn.wrapping_add(bn);
            for k in 0u64..tlen {
                tmp_s[k as usize] = 0;
            }
            rt::bigint::mul_slice(a, a_off.wrapping_add(off), cn, b, b_off, bn, tmp_s, 0);
            rt::bigint::add_into_at(out, out_off.wrapping_add(off), tmp_s, tlen);
            off = off.wrapping_add(cn);
        }
        return;
    }
    rt::bigint::mul_schoolbook(a, a_off, an, b, b_off, bn, out, out_off);
}

// std/bigint/arith.blood
/// Single-limb product `a * m` written directly via `mul_wide`/`add_carry`.
pub(crate) fn mul_u64_vec(a: &[u64], m: u64, neg: bool) -> BigInt {
    let n: u64 = a.len() as u64;
    let mut out: Vec<u64> = vec![0; n.wrapping_add(1) as usize];
    let os = &mut out[..n.wrapping_add(1) as usize];
    assert!(a.len() as u64 == n && os.len() as u64 == n.wrapping_add(1));
    let mut carry: u64 = 0;
    let mut i: u64 = 0;
    while i < n {
        let p: rt::u64_::Wide = rt::u64_::mul_wide(a[i as usize], m);
        let (lo, c0): (u64, u64) = rt::u64_::add_carry(p.lo, carry, 0);
        os[i as usize] = lo;
        carry = p.hi.wrapping_add(c0);
        i = i.wrapping_add(1);
    }
    os[n as usize] = carry;
    rt::bigint::make_bigint(if neg { Sign::Neg } else { Sign::Pos }, out)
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

// std/bigint/arith.blood
pub(crate) fn sqr_slice(a: &[u64], a_off: u64, a_len: u64, out: &mut [u64], out_off: u64) {
    let an: u64 = rt::bigint::trim_len(a, a_off, a_len);
    if an == 0 {
        return;
    }
    if an >= rt::bigint::KARATSUBA_MIN {
        let mid: u64 = an.wrapping_add(1) >> 1u64;
        let a1n: u64 = an.wrapping_sub(mid);
        rt::bigint::sqr_slice(a, a_off, mid, out, out_off);
        rt::bigint::sqr_slice(
            a,
            a_off.wrapping_add(mid),
            a1n,
            out,
            out_off.wrapping_add(2u64.wrapping_mul(mid)),
        );
        let stride: u64 = mid.wrapping_add(1);
        if stride <= rt::bigint::KARATSUBA_STACK_STRIDE {
            let mut sa_s: [u64; 66] = [0u64; 66];
            let mut z1_s: [u64; 132] = [0u64; 132];
            let sa_len: u64 = rt::bigint::add_slices_into(
                &mut sa_s,
                0,
                a,
                a_off,
                mid,
                a,
                a_off.wrapping_add(mid),
                a1n,
            );
            rt::bigint::sqr_slice(&sa_s, 0, sa_len, &mut z1_s, 0);
            rt::bigint::karatsuba_combine(
                out,
                out_off,
                mid,
                2u64.wrapping_mul(a1n),
                &mut z1_s,
                2u64.wrapping_mul(sa_len),
            );
        } else {
            let mut sa: Vec<u64> = vec![0; stride as usize];
            let sa_s = &mut sa[..stride as usize];
            let sa_len: u64 = rt::bigint::add_slices_into(
                sa_s,
                0,
                a,
                a_off,
                mid,
                a,
                a_off.wrapping_add(mid),
                a1n,
            );
            let mut z1: Vec<u64> = vec![0; 2u64.wrapping_mul(sa_len) as usize];
            let z1_s = &mut z1[..2u64.wrapping_mul(sa_len) as usize];
            rt::bigint::sqr_slice(sa_s, 0, sa_len, z1_s, 0);
            rt::bigint::karatsuba_combine(
                out,
                out_off,
                mid,
                2u64.wrapping_mul(a1n),
                z1_s,
                2u64.wrapping_mul(sa_len),
            );
        }
        return;
    }
    rt::bigint::sqr_schoolbook(a, a_off, an, out, out_off);
}

// std/bigint.blood
/// Parses digits of `s[start..]` in `radix`, with no sign and at least one digit.
pub(crate) fn big_parse_mag(s: &str, start: u64, radix: u32) -> Result<Vec<u64>, Malformed> {
    let src = s.as_bytes();
    let slen: u64 = src.len() as u64;
    let dlen: u64 = slen.wrapping_sub(start);
    if radix == 10 {
        if dlen <= 19 {
            let mut acc: u64 = 0;
            let mut di: u64 = start;
            while slen >= 8 && di <= slen.wrapping_sub(8) {
                let (ok0, v0): (bool, u64) = rt::bigint::big_swar8_dec(load_u64_le(src, di));
                if !ok0 {
                    break;
                }
                acc = acc.wrapping_mul(100_000_000).wrapping_add(v0);
                di = di.wrapping_add(8);
            }
            while di < slen {
                let d: u8 = src[di as usize].wrapping_sub(48);
                if d > 9 {
                    return Err(Malformed { at: di });
                }
                acc = acc.wrapping_mul(10).wrapping_add(d as u64);
                di = di.wrapping_add(1);
            }
            return Ok(if acc == 0 { Vec::new() } else { vec![acc] });
        }
        let mut dec: Vec<u64> = Vec::with_capacity((dlen / 19).wrapping_add(2) as usize);
        let mut di: u64 = start;
        if slen >= 16 {
            let lim: u64 = slen.wrapping_sub(16);
            while di <= lim {
                let (ok0, v0): (bool, u64) = rt::bigint::big_swar8_dec(load_u64_le(src, di));
                if !ok0 {
                    break;
                }
                let (ok1, v1): (bool, u64) =
                    rt::bigint::big_swar8_dec(load_u64_le(src, di.wrapping_add(8)));
                if !ok1 {
                    break;
                }
                rt::bigint::big_mul_add_u64(
                    &mut dec,
                    10_000_000_000_000_000,
                    v0.wrapping_mul(100_000_000).wrapping_add(v1),
                );
                di = di.wrapping_add(16);
            }
        }
        // Remaining valid digits (or up to the first invalid byte inside a rejected chunk): cnt <= 15.
        // Remaining valid digits (or up to the first invalid byte inside a rejected chunk): cnt <= 15.
        let mut acc: u64 = 0;
        let mut cnt: u64 = 0;
        while di < slen {
            let d: u8 = src[di as usize].wrapping_sub(48);
            if d > 9 {
                return Err(Malformed { at: di });
            }
            acc = acc.wrapping_mul(10).wrapping_add(d as u64);
            cnt = cnt.wrapping_add(1);
            di = di.wrapping_add(1);
        }
        if cnt > 0 {
            let mut pm: u64 = 1;
            let mut pk: u64 = 0;
            while pk < cnt {
                pm = pm.wrapping_mul(10);
                pk = pk.wrapping_add(1);
            }
            rt::bigint::big_mul_add_u64(&mut dec, pm, acc);
        }
        return Ok(dec);
    }
    if radix == 16 {
        let mut first: u64 = start;
        while first < slen && src[first as usize] == 48 {
            first = first.wrapping_add(1);
        }
        if first == slen {
            return Ok(Vec::new());
        }
        let digits: u64 = slen.wrapping_sub(first);
        let nlimbs: u64 = digits.wrapping_add(15) >> 4u64;
        let mut limbs: Vec<u64> = vec![0; nlimbs as usize];
        let dst = &mut limbs[..nlimbs as usize];
        assert!(src.len() as u64 == slen && dst.len() as u64 == nlimbs);
        let rem: u64 = digits & 15;
        let mut i: u64 = first;
        let mut wi: u64 = nlimbs;
        if rem != 0 {
            let mut v: u64 = 0;
            let end_r: u64 = first.wrapping_add(rem);
            while i < end_r {
                let d: u8 = rt::enc::HEX_VALUES[src[i as usize] as u64 as usize];
                if d >= 16 {
                    return Err(Malformed { at: i });
                }
                v = (v << 4u64) | d as u64;
                i = i.wrapping_add(1);
            }
            wi = wi.wrapping_sub(1);
            dst[wi as usize] = v;
        }
        while wi > 0 {
            wi = wi.wrapping_sub(1);
            let (ok0, h0): (bool, u64) = rt::bigint::big_swar8_hex(load_u64_le(src, i));
            let (ok1, h1): (bool, u64) =
                rt::bigint::big_swar8_hex(load_u64_le(src, i.wrapping_add(8)));
            if !ok0 || !ok1 {
                let mut k: u64 = 0;
                while k < 16 {
                    if rt::enc::HEX_VALUES[src[i.wrapping_add(k) as usize] as u64 as usize] >= 16 {
                        return Err(Malformed {
                            at: i.wrapping_add(k),
                        });
                    }
                    k = k.wrapping_add(1);
                }
                return Err(Malformed { at: i });
            }
            dst[wi as usize] = (h0 << 32u64) | h1;
            i = i.wrapping_add(16);
        }
        return Ok(limbs);
    }
    if radix == 2 {
        let mut first: u64 = start;
        while first < slen && src[first as usize] == 48 {
            first = first.wrapping_add(1);
        }
        if first == slen {
            return Ok(Vec::new());
        }
        let digits: u64 = slen.wrapping_sub(first);
        let nlimbs: u64 = digits.wrapping_add(63) >> 6u64;
        let mut limbs: Vec<u64> = vec![0; nlimbs as usize];
        let dst = &mut limbs[..nlimbs as usize];
        assert!(src.len() as u64 == slen && dst.len() as u64 == nlimbs);
        let rem: u64 = digits & 63;
        let mut i: u64 = first;
        let mut wi: u64 = nlimbs;
        if rem != 0 {
            let mut v: u64 = 0;
            let end_r: u64 = first.wrapping_add(rem);
            while i < end_r {
                let d: u8 = src[i as usize].wrapping_sub(48);
                if d > 1 {
                    return Err(Malformed { at: i });
                }
                v = (v << 1u64) | d as u64;
                i = i.wrapping_add(1);
            }
            wi = wi.wrapping_sub(1);
            dst[wi as usize] = v;
        }
        while wi > 0 {
            wi = wi.wrapping_sub(1);
            let mut v: u64 = 0;
            let mut b: u64 = 0;
            while b < 8 {
                let w: u64 = load_u64_le(src, i);
                if (w & 0xfefe_fefe_fefe_fefe) != 0x3030_3030_3030_3030 {
                    let mut k: u64 = 0;
                    while k < 8 {
                        if (src[i.wrapping_add(k) as usize] & 0xfe) != 48 {
                            return Err(Malformed {
                                at: i.wrapping_add(k),
                            });
                        }
                        k = k.wrapping_add(1);
                    }
                    return Err(Malformed { at: i });
                }
                let bits: u64 =
                    (w & 0x0101_0101_0101_0101).wrapping_mul(0x8040_2010_0804_0201) >> 56u64;
                v = (v << 8u64) | bits;
                i = i.wrapping_add(8);
                b = b.wrapping_add(1);
            }
            dst[wi as usize] = v;
        }
        return Ok(limbs);
    }
    if radix >= 2 && radix <= 32 && (radix & radix.wrapping_sub(1)) == 0 {
        let mut first: u64 = slen;
        let mut hi: u64 = start;
        while hi < slen {
            let dv: u32 = rt::num::digit_value(src[hi as usize]) as u32;
            if dv >= radix {
                return Err(Malformed { at: hi });
            }
            if first == slen && dv != 0 {
                first = hi;
            }
            hi = hi.wrapping_add(1);
        }
        if first == slen {
            return Ok(Vec::new());
        }
        let k: u64 = radix.trailing_zeros() as u32 as u64;
        let digits: u64 = slen.wrapping_sub(first);
        let nlimbs: u64 = digits.wrapping_mul(k).wrapping_add(63) >> 6u64;
        let mut limbs: Vec<u64> = vec![0; nlimbs as usize];
        let dst = &mut limbs[..nlimbs as usize];
        let mut i: u64 = first;
        while i < slen {
            let dv: u64 = rt::num::digit_value(src[i as usize]) as u64;
            let bitpos: u64 = slen.wrapping_sub(1).wrapping_sub(i).wrapping_mul(k);
            let w: u64 = bitpos >> 6u64;
            let shift: u64 = bitpos & 63;
            dst[w as usize] = dst[w as usize] | dv.wrapping_shl(shift as u32);
            if shift.wrapping_add(k) > 64 {
                dst[w.wrapping_add(1) as usize] = dst[w.wrapping_add(1) as usize]
                    | dv.wrapping_shr(64u64.wrapping_sub(shift) as u32);
            }
            i = i.wrapping_add(1);
        }
        return Ok(limbs);
    }
    let (chunk_len, chunk_mul): (u32, u64) = rt::bigint::big_radix_chunk(radix);
    let r64: u64 = radix as u64;
    let mut mag: Vec<u64> = Vec::with_capacity((dlen / chunk_len as u64).wrapping_add(2) as usize);
    let mut chunk: u64 = 0;
    let mut count: u32 = 0;
    let mut i: u64 = start;
    while i < s.len() as u64 {
        let dv: u32 = rt::num::digit_value(src[i as usize]) as u32;
        if dv >= radix {
            return Err(Malformed { at: i });
        }
        if count == chunk_len {
            rt::bigint::big_mul_add_u64(&mut mag, chunk_mul, chunk);
            chunk = 0;
            count = 0;
        }
        chunk = chunk.wrapping_mul(r64).wrapping_add(dv as u64);
        count = count.wrapping_add(1);
        i = i.wrapping_add(1);
    }
    if count > 0 {
        let mut tail_mul: u64 = 1;
        let mut k: u32 = 0;
        while k < count {
            tail_mul = tail_mul.wrapping_mul(r64);
            k = k.wrapping_add(1);
        }
        rt::bigint::big_mul_add_u64(&mut mag, tail_mul, chunk);
    }
    Ok(mag)
}

// std/bigint/arith.blood
pub(crate) fn big_sqr(x: &BigInt) -> BigInt {
    let n: u64 = x.limbs.len() as u64;
    if n == 0 {
        return rt::BigInt::zero();
    }
    let mut out: Vec<u64> = vec![0; (2 * n) as usize];
    let out_s = &mut out[..(2 * n) as usize];
    rt::bigint::sqr_slice(&x.limbs, 0, n, out_s, 0);
    rt::bigint::make_bigint(Sign::Pos, out)
}

// std/bigint/arith.blood
/// `|x| >> bits`, and whether any shifted-out bit was set.
pub(crate) fn big_shr_mag(x: &BigInt, bits: u64) -> (Vec<u64>, bool) {
    let len: u64 = x.limbs.len() as u64;
    let word: u64 = bits >> 6u64;
    let r: u64 = bits & 63;
    let mut lost: bool = false;
    let lim: u64 = if word < len { word } else { len };
    let mut i: u64 = 0;
    while i < lim {
        if x.limbs[i as usize] != 0 {
            lost = true;
            break;
        }
        i = i.wrapping_add(1);
    }
    if r > 0
        && word < len
        && (x.limbs[word as usize] & 1u64.wrapping_shl(r as u32).wrapping_sub(1)) != 0
    {
        lost = true;
    }
    let keep: u64 = if word < len {
        len.wrapping_sub(word)
    } else {
        0
    };
    let mut out: Vec<u64> = vec![0; keep as usize];
    if keep > 0 {
        let xs = &x.limbs[..];
        let os = &mut out[..keep as usize];
        assert!(
            xs.len() as u64 == len && os.len() as u64 == keep && word.wrapping_add(keep) == len
        );
        i = 0;
        if r == 0 {
            while i < keep {
                os[i as usize] = xs[word.wrapping_add(i) as usize];
                i = i.wrapping_add(1);
            }
        } else {
            let rsh: u64 = 64u64.wrapping_sub(r);
            while i.wrapping_add(1) < keep {
                os[i as usize] = xs[word.wrapping_add(i) as usize].wrapping_shr(r as u32)
                    | xs[word.wrapping_add(i).wrapping_add(1) as usize].wrapping_shl(rsh as u32);
                i = i.wrapping_add(1);
            }
            os[keep.wrapping_sub(1) as usize] =
                xs[len.wrapping_sub(1) as usize].wrapping_shr(r as u32);
        }
    }
    (out, lost)
}

// std/bigint.blood
/// The lowest 64 bits of `|x|`.
#[inline]
pub(crate) fn big_low64(x: &BigInt) -> u64 {
    if !x.limbs.is_empty() { x.limbs[0] } else { 0 }
}

// std/bigint.blood
/// Bit `i` of `|x|`.
pub(crate) fn big_mag_bit(x: &BigInt, i: u64) -> bool {
    let w: u64 = i >> 6u64;
    if w >= x.limbs.len() as u64 {
        false
    } else {
        ((x.limbs[w as usize] >> (i & 63)) & 1) != 0
    }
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
            let src = &x.limbs[..];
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
        let src = &x.limbs[..];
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
/// `limbs % d` without allocating or writing quotient limbs.
pub(crate) fn bigint_rem_u64(limbs: &[u64], d: u64) -> u64 {
    assert!(d > 0);
    let n: u64 = limbs.len() as u64;
    if n == 0 || d == 1 {
        return 0;
    }
    if n == 1 {
        return limbs[0] % d;
    }
    assert_eq!(limbs.len() as u64, n);
    let sh: u64 = d.leading_zeros() as u64;
    let dn: u64 = d.wrapping_shl(sh as u32);
    let inv: u64 = rt::bigint::gm_inv_norm(dn);
    let mut i: u64 = n.wrapping_sub(1);
    let mut rem: u64 = limbs[i as usize] % d;
    if sh == 0 {
        while i > 0 {
            i = i.wrapping_sub(1);
            let (_q, nr): (u64, u64) = rt::bigint::gm_div_2by1(rem, limbs[i as usize], dn, inv);
            rem = nr;
        }
        return rem;
    }
    let rsh: u64 = 64u64.wrapping_sub(sh);
    let mut rem_n: u64 = rem.wrapping_shl(sh as u32);
    while i > 0 {
        i = i.wrapping_sub(1);
        let limb: u64 = limbs[i as usize];
        let (_q, nr): (u64, u64) = rt::bigint::gm_div_2by1(
            rem_n | limb.wrapping_shr(rsh as u32),
            limb.wrapping_shl(sh as u32),
            dn,
            inv,
        );
        rem_n = nr;
    }
    rem_n.wrapping_shr(sh as u32)
}

// std/bigint/arith.blood
pub(crate) fn div_rem_mag(
    a: &[u64],
    b: &[u64],
    want_q: bool,
    want_r: bool,
) -> (Vec<u64>, Vec<u64>) {
    let an: u64 = a.len() as u64;
    let n: u64 = b.len() as u64;
    if n >= 2
        && (an == n || (an == n.wrapping_add(1) && a[n as usize] < b[n.wrapping_sub(1) as usize]))
    {
        return rt::bigint::div_rem_1q(a, b, want_q, want_r);
    }
    let qlen: u64 = if want_q {
        an.wrapping_sub(n).wrapping_add(1)
    } else {
        0
    };
    let mut q: Vec<u64> = if want_q {
        vec![0; qlen as usize]
    } else {
        Vec::new()
    };
    let qs = &mut q[..qlen as usize];
    if !want_r && an <= 64 {
        let mut ubuf: [u64; 65] = [0u64; 65];
        rt::bigint::div_rem_mag_into(
            a,
            b,
            &mut ubuf[..an.wrapping_add(1) as usize],
            qs,
            want_q,
            false,
        );
        return (q, Vec::new());
    }
    let mut u: Vec<u64> = vec![0; an.wrapping_add(1) as usize];
    let us = &mut u[..an.wrapping_add(1) as usize];
    rt::bigint::div_rem_mag_into(a, b, us, qs, want_q, want_r);
    if want_r {
        u.truncate(n as usize);
        (q, u)
    } else {
        (q, Vec::new())
    }
}

// std/bigint.blood
pub const KARATSUBA_MIN: u64 = 20;

// std/bigint.blood
/// Maximum Karatsuba half-sum stride (`mid + 1`) served from stack scratch instead of two heap
/// `Vec.filled` allocations (~2.1 KiB in `mul_slice`, ~1.6 KiB in `sqr_slice`). Even if the
/// backend hoists fixed arrays across all <= 19 Karatsuba frames at `MAX_LIMBS = 2^23`, total
/// scratch stays ~40 KiB; only the bottom 3 levels execute this branch.
pub const KARATSUBA_STACK_STRIDE: u64 = 66;

// std/bigint/arith.blood
/// Adds `src[0..sn]` into `out[out_off..]` in place with carry propagation.
pub(crate) fn add_into_at(out: &mut [u64], out_off: u64, src: &[u64], sn: u64) {
    assert!(
        out_off <= out.len() as u64
            && (out.len() as u64).wrapping_sub(out_off) >= sn
            && src.len() as u64 >= sn
    );
    let mut carry: u64 = 0;
    let mut i: u64 = 0;
    while i < sn {
        let (s0, c0): (u64, u64) =
            rt::u64_::add_carry(out[out_off.wrapping_add(i) as usize], src[i as usize], 0);
        let (s1, c1): (u64, u64) = rt::u64_::add_carry(s0, carry, 0);
        out[out_off.wrapping_add(i) as usize] = s1;
        carry = c0 | c1;
        i = i.wrapping_add(1);
    }
    let mut pos: u64 = out_off.wrapping_add(sn);
    loop {
        if !(carry != 0) {
            break;
        }

        let nv: u64 = out[pos as usize].wrapping_add(1);
        out[pos as usize] = nv;
        if nv != 0 {
            break;
        }
        pos = pos.wrapping_add(1);
    }
}

// std/bigint/arith.blood
/// Writes `x[x_off..x_off + xn] + y[y_off..y_off + yn]` (`yn <= xn`) into `dst[dst_off..]`
/// (with carry into `dst[dst_off + xn]`) and returns the trimmed limb count.
pub(crate) fn add_slices_into(
    dst: &mut [u64],
    dst_off: u64,
    x: &[u64],
    x_off: u64,
    xn: u64,
    y: &[u64],
    y_off: u64,
    yn: u64,
) -> u64 {
    assert!(
        yn <= xn
            && dst_off <= dst.len() as u64
            && (dst.len() as u64).wrapping_sub(dst_off) > xn
            && x_off <= x.len() as u64
            && (x.len() as u64).wrapping_sub(x_off) >= xn
            && y_off <= y.len() as u64
            && (y.len() as u64).wrapping_sub(y_off) >= yn
    );
    let mut carry: u64 = 0;
    let mut i: u64 = 0;
    while i < yn {
        let (s0, c0): (u64, u64) = rt::u64_::add_carry(
            x[x_off.wrapping_add(i) as usize],
            y[y_off.wrapping_add(i) as usize],
            0,
        );
        let (s1, c1): (u64, u64) = rt::u64_::add_carry(s0, carry, 0);
        dst[dst_off.wrapping_add(i) as usize] = s1;
        carry = c0 | c1;
        i = i.wrapping_add(1);
    }
    while i < xn && carry != 0 {
        let s0: u64 = x[x_off.wrapping_add(i) as usize].wrapping_add(1);
        dst[dst_off.wrapping_add(i) as usize] = s0;
        carry = if s0 == 0 { 1 } else { 0 };
        i = i.wrapping_add(1);
    }
    while i < xn {
        dst[dst_off.wrapping_add(i) as usize] = x[x_off.wrapping_add(i) as usize];
        i = i.wrapping_add(1);
    }
    let mut len: u64 = xn;
    if carry != 0 {
        dst[dst_off.wrapping_add(len) as usize] = 1;
        len = len.wrapping_add(1);
    }
    rt::bigint::trim_len(dst, dst_off, len)
}

// std/bigint/arith.blood
pub(crate) fn karatsuba_combine(
    out: &mut [u64],
    out_off: u64,
    mid: u64,
    z2_max: u64,
    z1: &mut [u64],
    z1_cap: u64,
) {
    let z0_len: u64 = rt::bigint::trim_len(out, out_off, 2u64.wrapping_mul(mid));
    let z2_len: u64 =
        rt::bigint::trim_len(out, out_off.wrapping_add(2u64.wrapping_mul(mid)), z2_max);
    if z0_len > 0 {
        rt::bigint::sub_into(z1, out, out_off, z0_len);
    }
    if z2_len > 0 {
        rt::bigint::sub_into(
            z1,
            out,
            out_off.wrapping_add(2u64.wrapping_mul(mid)),
            z2_len,
        );
    }
    let z1_len: u64 = rt::bigint::trim_len(z1, 0, z1_cap);
    if z1_len > 0 {
        rt::bigint::add_into_at(out, out_off.wrapping_add(mid), z1, z1_len);
    }
}

// std/bigint/arith.blood
pub(crate) fn mul_schoolbook(
    a: &[u64],
    a_off: u64,
    an: u64,
    b: &[u64],
    b_off: u64,
    bn: u64,
    out: &mut [u64],
    out_off: u64,
) {
    let mut i: u64 = 0;
    while i < an {
        let av: u64 = a[a_off.wrapping_add(i) as usize];
        let mut carry: u64 = 0;
        let mut j: u64 = 0;
        while j < bn {
            let (lo, hi): (u64, u64) = rt::bigint::mac_u64(
                av,
                b[b_off.wrapping_add(j) as usize],
                out[out_off.wrapping_add(i).wrapping_add(j) as usize],
                carry,
            );
            out[out_off.wrapping_add(i).wrapping_add(j) as usize] = lo;
            carry = hi;
            j = j.wrapping_add(1);
        }
        out[out_off.wrapping_add(i).wrapping_add(bn) as usize] = carry;
        i = i.wrapping_add(1);
    }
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

// std/bigint/arith.blood
pub(crate) fn sqr_schoolbook(a: &[u64], a_off: u64, an: u64, out: &mut [u64], out_off: u64) {
    if an >= 2 {
        let mut i: u64 = 0;
        while i.wrapping_add(1) < an {
            let av: u64 = a[a_off.wrapping_add(i) as usize];
            let mut carry: u64 = 0;
            let mut j: u64 = i.wrapping_add(1);
            while j < an {
                let (lo, hi): (u64, u64) = rt::bigint::mac_u64(
                    av,
                    a[a_off.wrapping_add(j) as usize],
                    out[out_off.wrapping_add(i).wrapping_add(j) as usize],
                    carry,
                );
                out[out_off.wrapping_add(i).wrapping_add(j) as usize] = lo;
                carry = hi;
                j = j.wrapping_add(1);
            }
            out[out_off.wrapping_add(i).wrapping_add(an) as usize] = carry;
            i = i.wrapping_add(1);
        }
        let mut sh: u64 = 0;
        let off_end: u64 = 2u64.wrapping_mul(an).wrapping_sub(1);
        let mut k: u64 = 1;
        while k < off_end {
            let w: u64 = out[out_off.wrapping_add(k) as usize];
            out[out_off.wrapping_add(k) as usize] = (w << 1u64) | sh;
            sh = w >> 63u64;
            k = k.wrapping_add(1);
        }
        out[out_off.wrapping_add(off_end) as usize] = sh;
    }
    let mut dc: u64 = 0;
    let mut di: u64 = 0;
    while di < an {
        let av: u64 = a[a_off.wrapping_add(di) as usize];
        let idx: u64 = out_off.wrapping_add(2u64.wrapping_mul(di));
        let (lo, mid_c): (u64, u64) = rt::bigint::mac_u64(av, av, out[idx as usize], dc);
        out[idx as usize] = lo;
        let (hi, c_out): (u64, u64) =
            rt::u64_::add_carry(out[idx.wrapping_add(1) as usize], mid_c, 0);
        out[idx.wrapping_add(1) as usize] = hi;
        dc = c_out;
        di = di.wrapping_add(1);
    }
}

// std/bigint.blood
/// `v = v * m + add` in place using native 64x64->128 wide multiplies.
pub(crate) fn big_mul_add_u64(v: &mut Vec<u64>, m: u64, add: u64) {
    let n: u64 = v.len() as u64;
    let mut carry: u64 = add;
    if n > 0 {
        let vs = &mut v[..n as usize];
        assert_eq!(vs.len() as u64, n);
        let mut i: u64 = 0;
        while i < n {
            let p: rt::u64_::Wide = rt::u64_::mul_wide(vs[i as usize], m);
            let (lo, c0): (u64, u64) = rt::u64_::add_carry(p.lo, carry, 0);
            vs[i as usize] = lo;
            carry = p.hi.wrapping_add(c0);
            i = i.wrapping_add(1);
        }
    }
    if carry != 0 {
        v.push(carry);
    }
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
#[inline(always)]
pub(crate) fn big_swar8_dec(w: u64) -> (bool, u64) {
    let d: u64 = w.wrapping_sub(0x3030_3030_3030_3030);
    if rt::swar8_non_dec(d) != 0 {
        (false, 0)
    } else {
        (true, rt::swar8_dec(d))
    }
}

// std/bigint.blood
#[inline(always)]
pub(crate) fn big_swar8_hex(w: u64) -> (bool, u64) {
    if rt::swar8_non_hex(w) != 0 {
        (false, 0)
    } else {
        (true, rt::swar8_hex(w))
    }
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

// std/bigint/arith.blood
/// Single-limb-quotient fast path for `div_rem_mag` when `n >= 2` and either `an == n` or
/// `an == n + 1` with `a[n] < b[n - 1]` (caller `div_rem_signed` ensures `a >= b`).
/// Estimates `qhat` in `[q, q + 1]` in registers using only the top 2-3 limbs, skipping full-array
/// normalize/denormalize shifts and temporary divisor allocation.
pub(crate) fn div_rem_1q(a: &[u64], b: &[u64], want_q: bool, want_r: bool) -> (Vec<u64>, Vec<u64>) {
    let an: u64 = a.len() as u64;
    let n: u64 = b.len() as u64;
    let sh: u64 = b[n.wrapping_sub(1) as usize].leading_zeros() as u64;
    let a_top: u64 = if an > n { a[n as usize] } else { 0 };
    let (u2, u1, u0, vn1, vn2): (u64, u64, u64, u64, u64) = if sh == 0 {
        (
            a_top,
            a[n.wrapping_sub(1) as usize],
            a[n.wrapping_sub(2) as usize],
            b[n.wrapping_sub(1) as usize],
            b[n.wrapping_sub(2) as usize],
        )
    } else {
        let rsh: u64 = 64u64.wrapping_sub(sh);
        let a_3: u64 = if n >= 3 {
            a[n.wrapping_sub(3) as usize].wrapping_shr(rsh as u32)
        } else {
            0
        };
        let b_3: u64 = if n >= 3 {
            b[n.wrapping_sub(3) as usize].wrapping_shr(rsh as u32)
        } else {
            0
        };
        (
            a_top.wrapping_shl(sh as u32) | a[n.wrapping_sub(1) as usize].wrapping_shr(rsh as u32),
            a[n.wrapping_sub(1) as usize].wrapping_shl(sh as u32)
                | a[n.wrapping_sub(2) as usize].wrapping_shr(rsh as u32),
            a[n.wrapping_sub(2) as usize].wrapping_shl(sh as u32) | a_3,
            b[n.wrapping_sub(1) as usize].wrapping_shl(sh as u32)
                | b[n.wrapping_sub(2) as usize].wrapping_shr(rsh as u32),
            b[n.wrapping_sub(2) as usize].wrapping_shl(sh as u32) | b_3,
        )
    };
    let mut qhat: u64 = if u2 == 0 {
        let q0: u64 = u1 / vn1;
        rt::bigint::knuth_qhat_refine(
            q0,
            u1.wrapping_sub(q0.wrapping_mul(vn1)),
            false,
            u0,
            vn1,
            vn2,
        )
    } else {
        // Caller guarantees an == n or a[n] < b[n - 1], so normalized u2 < vn1 strictly.
        // Caller guarantees an == n or a[n] < b[n - 1], so normalized u2 < vn1 strictly.
        let (qh, rh): (u64, u64) =
            rt::bigint::gm_div_2by1(u2, u1, vn1, rt::bigint::gm_inv_norm(vn1));
        rt::bigint::knuth_qhat_refine(qh, rh, false, u0, vn1, vn2)
    };
    if !want_r {
        assert!(a.len() as u64 >= n && b.len() as u64 == n);
        let mut borrow: u64 = 0;
        let mut k: u64 = 0;
        while k < n {
            let p: rt::u64_::Wide = rt::u64_::mul_wide(b[k as usize], qhat);
            let (sub_lo, c0): (u64, u64) = rt::u64_::add_carry(p.lo, borrow, 0);
            borrow =
                p.hi.wrapping_add(c0)
                    .wrapping_add((if a[k as usize] < sub_lo { 1 } else { 0 }));
            k = k.wrapping_add(1);
        }
        if a_top < borrow {
            qhat = qhat.wrapping_sub(1);
        }
        return (if want_q { vec![qhat] } else { Vec::new() }, Vec::new());
    }
    let mut u: Vec<u64> = vec![0; n as usize];
    let us = &mut u[..n as usize];
    assert!(a.len() as u64 >= n && b.len() as u64 == n && us.len() as u64 == n);
    let mut borrow: u64 = 0;
    let mut k: u64 = 0;
    while k < n {
        let p: rt::u64_::Wide = rt::u64_::mul_wide(b[k as usize], qhat);
        let (sub_lo, c0): (u64, u64) = rt::u64_::add_carry(p.lo, borrow, 0);
        let av: u64 = a[k as usize];
        us[k as usize] = av.wrapping_sub(sub_lo);
        borrow =
            p.hi.wrapping_add(c0)
                .wrapping_add((if av < sub_lo { 1 } else { 0 }));
        k = k.wrapping_add(1);
    }
    if a_top < borrow {
        qhat = qhat.wrapping_sub(1);
        let mut carry: u64 = 0;
        let mut z: u64 = 0;
        while z < n {
            let (s0, c0): (u64, u64) = rt::u64_::add_carry(us[z as usize], b[z as usize], 0);
            let (s1, c1): (u64, u64) = rt::u64_::add_carry(s0, carry, 0);
            us[z as usize] = s1;
            carry = c0 | c1;
            z = z.wrapping_add(1);
        }
    }
    (if want_q { vec![qhat] } else { Vec::new() }, u)
}

// std/bigint/arith.blood
/// Shared Knuth D driver writing normalized dividend/remainder into `us` (`us.len == a.len + 1`)
/// and quotient into `qs` when `want_q`. Uses a 64-limb (512 B) stack divisor scratch when
/// `b.len <= 64`, and skips the unshift pass when `!want_r`.
pub(crate) fn div_rem_mag_into(
    a: &[u64],
    b: &[u64],
    us: &mut [u64],
    qs: &mut [u64],
    want_q: bool,
    want_r: bool,
) {
    let an: u64 = a.len() as u64;
    let n: u64 = b.len() as u64;
    let shift: u64 = b[n.wrapping_sub(1) as usize].leading_zeros() as u64;
    if shift == 0 {
        let mut i: u64 = 0;
        while i < an {
            us[i as usize] = a[i as usize];
            i = i.wrapping_add(1);
        }
        rt::bigint::div_rem_norm(us, b, qs, want_q);
    } else {
        us[an as usize] = rt::bigint::shl_into(us, a, shift);
        if n <= 64 {
            let mut vbuf: [u64; 64] = [0u64; 64];
            let _top: u64 = rt::bigint::shl_into(&mut vbuf[..n as usize], b, shift);
            rt::bigint::div_rem_norm(us, &vbuf[..n as usize], qs, want_q);
        } else {
            let mut v: Vec<u64> = vec![0; n as usize];
            let vs = &mut v[..n as usize];
            let _top: u64 = rt::bigint::shl_into(vs, b, shift);
            rt::bigint::div_rem_norm(us, vs, qs, want_q);
        }
        if want_r {
            assert!(shift >= 1 && shift < 64 && us.len() as u64 >= n && n >= 1);
            let rshift: u64 = 64u64.wrapping_sub(shift);
            let mut i: u64 = 0;
            while i.wrapping_add(1) < n {
                us[i as usize] = us[i as usize].wrapping_shr(shift as u32)
                    | us[i.wrapping_add(1) as usize].wrapping_shl(rshift as u32);
                i = i.wrapping_add(1);
            }
            us[n.wrapping_sub(1) as usize] =
                us[n.wrapping_sub(1) as usize].wrapping_shr(shift as u32);
        }
    }
}

// std/bigint/arith.blood
/// Subtracts `src[src_off..src_off + sn]` from `dst[0..]` in place (caller guarantees `dst >= src`).
pub(crate) fn sub_into(dst: &mut [u64], src: &[u64], src_off: u64, sn: u64) {
    assert!(
        dst.len() as u64 >= sn
            && src_off <= src.len() as u64
            && (src.len() as u64).wrapping_sub(src_off) >= sn
    );
    let mut borrow: u64 = 0;
    let mut i: u64 = 0;
    while i < sn {
        let dv: u64 = dst[i as usize];
        let (sv, c0): (u64, u64) =
            rt::u64_::add_carry(src[src_off.wrapping_add(i) as usize], borrow, 0);
        dst[i as usize] = dv.wrapping_sub(sv);
        borrow = c0 | (if dv < sv { 1 } else { 0 });
        i = i.wrapping_add(1);
    }
    let mut pos: u64 = sn;
    loop {
        if !(borrow != 0) {
            break;
        }

        let dv: u64 = dst[pos as usize];
        dst[pos as usize] = dv.wrapping_sub(1);
        if dv != 0 {
            break;
        }
        pos = pos.wrapping_add(1);
    }
}

// std/bigint.blood
#[inline]
pub(crate) fn mac_u64(a: u64, b: u64, acc: u64, carry: u64) -> (u64, u64) {
    let p: rt::u64_::Wide = rt::u64_::mul_wide(a, b);
    let (lo0, c0): (u64, u64) = rt::u64_::add_carry(p.lo, acc, 0);
    let (lo1, c1): (u64, u64) = rt::u64_::add_carry(lo0, carry, 0);
    (lo1, p.hi.wrapping_add(c0).wrapping_add(c1))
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

// std/bigint/arith.blood
/// Knuth Algorithm D two-limb trial-quotient refinement (`qhat * vn2 <= rhat * 2^64 + u0`).
#[inline(always)]
pub(crate) fn knuth_qhat_refine(q0: u64, r0: u64, r_ov0: bool, u0: u64, vn1: u64, vn2: u64) -> u64 {
    let mut qhat: u64 = q0;
    let mut rhat: u64 = r0;
    let mut r_ov: bool = r_ov0;
    while !r_ov {
        let p: rt::u64_::Wide = rt::u64_::mul_wide(qhat, vn2);
        if p.hi < rhat || (p.hi == rhat && p.lo <= u0) {
            break;
        }
        qhat = qhat.wrapping_sub(1);
        let (nr, c): (u64, u64) = rt::u64_::add_carry(rhat, vn1, 0);
        rhat = nr;
        if c != 0 {
            r_ov = true;
        }
    }
    qhat
}

// std/bigint/arith.blood
pub(crate) fn div_rem_norm(us: &mut [u64], vs: &[u64], qs: &mut [u64], want_q: bool) {
    let n: u64 = vs.len() as u64;
    let vn1: u64 = vs[n.wrapping_sub(1) as usize];
    let vn2: u64 = vs[n.wrapping_sub(2) as usize];
    let inv: u64 = rt::bigint::gm_inv_norm(vn1);
    let mut j: u64 = (us.len() as u64).wrapping_sub(n);
    while j > 0 {
        j = j.wrapping_sub(1);
        let u2: u64 = us[j.wrapping_add(n) as usize];
        let u1: u64 = us[j.wrapping_add(n).wrapping_sub(1) as usize];
        let u0: u64 = us[j.wrapping_add(n).wrapping_sub(2) as usize];
        let mut qhat: u64 = if u2 >= vn1 {
            let (r, c): (u64, u64) = rt::u64_::add_carry(u1, vn1, 0);
            rt::bigint::knuth_qhat_refine(u64::MAX, r, c != 0, u0, vn1, vn2)
        } else {
            let (qh, rh): (u64, u64) = rt::bigint::gm_div_2by1(u2, u1, vn1, inv);
            rt::bigint::knuth_qhat_refine(qh, rh, false, u0, vn1, vn2)
        };
        assert!(j.wrapping_add(n) < us.len() as u64 && vs.len() as u64 == n);
        let mut borrow: u64 = 0;
        let mut k: u64 = 0;
        while k < n {
            let p: rt::u64_::Wide = rt::u64_::mul_wide(vs[k as usize], qhat);
            let (sub_lo, c0): (u64, u64) = rt::u64_::add_carry(p.lo, borrow, 0);
            let uv: u64 = us[j.wrapping_add(k) as usize];
            us[j.wrapping_add(k) as usize] = uv.wrapping_sub(sub_lo);
            borrow =
                p.hi.wrapping_add(c0)
                    .wrapping_add((if uv < sub_lo { 1 } else { 0 }));
            k = k.wrapping_add(1);
        }
        let top_u: u64 = us[j.wrapping_add(n) as usize];
        us[j.wrapping_add(n) as usize] = top_u.wrapping_sub(borrow);
        if top_u < borrow {
            qhat = qhat.wrapping_sub(1);
            let mut carry: u64 = 0;
            let mut z: u64 = 0;
            while z < n {
                let (s0, c0): (u64, u64) =
                    rt::u64_::add_carry(us[j.wrapping_add(z) as usize], vs[z as usize], 0);
                let (s1, c1): (u64, u64) = rt::u64_::add_carry(s0, carry, 0);
                us[j.wrapping_add(z) as usize] = s1;
                carry = c0 | c1;
                z = z.wrapping_add(1);
            }
            us[j.wrapping_add(n) as usize] = us[j.wrapping_add(n) as usize].wrapping_add(carry);
        }
        if want_q {
            qs[j as usize] = qhat;
        }
    }
}

// std/bigint/arith.blood
pub(crate) fn shl_into(dst: &mut [u64], src: &[u64], shift: u64) -> u64 {
    let n: u64 = src.len() as u64;
    assert!(shift >= 1 && shift < 64 && dst.len() as u64 >= n);
    let rsh: u64 = 64u64.wrapping_sub(shift);
    let mut carry: u64 = 0;
    let mut i: u64 = 0;
    while i < n {
        let v: u64 = src[i as usize];
        dst[i as usize] = v.wrapping_shl(shift as u32) | carry;
        carry = v.wrapping_shr(rsh as u32);
        i = i.wrapping_add(1);
    }
    carry
}
