//! Translated from `std.bigint.BigInt`.
use crate::bigint::*;
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/bigint.blood
impl BigInt {
    pub fn abs(&self) -> BigInt {
        rt::bigint::make_bigint(Sign::Pos, rt::clone_vec(&self.limbs))
    }
}

// std/bigint.blood
impl BigInt {
    pub fn add(&self, b: &BigInt) -> BigInt {
        if self.neg == b.neg {
            rt::bigint::make_bigint(rt::bigint::sign_of(self), rt::bigint::big_add_mag(self, b))
        } else {
            match rt::bigint::big_cmp_mag(self, b) {
                Ordering::Equal => rt::BigInt::zero(),
                Ordering::Greater => rt::bigint::make_bigint(
                    rt::bigint::sign_of(self),
                    rt::bigint::big_sub_mag(self, b),
                ),
                Ordering::Less => rt::bigint::make_bigint(
                    rt::bigint::sign_of(b),
                    rt::bigint::big_sub_mag(b, self),
                ),
            }
        }
    }
}

// std/bigint/arith.blood
impl BigInt {
    pub fn bit_and(&self, b: &BigInt) -> BigInt {
        rt::bigint::big_bit_op(self, b, BitOp::And)
    }
}

// std/bigint.blood
impl BigInt {
    /// The number of significant bits; `0` for zero.
    pub fn bit_len(&self) -> u64 {
        let n: u64 = self.limbs.len() as u64;
        if n == 0 {
            0
        } else {
            let top: u64 = self.limbs[(n - 1) as usize];
            (n - 1) * 64 + (64 - top.leading_zeros() as u64)
        }
    }
}

// std/bigint/arith.blood
impl BigInt {
    /// Two's-complement bitwise NOT (`~x == -(x + 1)`): clones limbs in one copy and ripples the
    /// single carry/borrow in place, breaking at the first limb that does not wrap.
    pub fn bit_not(&self) -> BigInt {
        let n: u64 = self.limbs.len() as u64;
        if self.neg {
            if n == 1 && self.limbs[0] == 1 {
                return rt::BigInt::zero();
            }
            let mut out: Vec<u64> = rt::clone_vec(&self.limbs);
            let mut i: u64 = 0;
            while i < n {
                let av: u64 = out[i as usize];
                out[i as usize] = av.wrapping_sub(1);
                if av != 0 {
                    break;
                }
                i = i.wrapping_add(1);
            }
            rt::bigint::make_bigint(Sign::Pos, out)
        } else {
            if n == 0 {
                return BigInt {
                    neg: true,
                    limbs: vec![1],
                };
            }
            let mut out: Vec<u64> = rt::clone_vec(&self.limbs);
            let mut i: u64 = 0;
            while i < n {
                let av: u64 = out[i as usize].wrapping_add(1);
                out[i as usize] = av;
                if av != 0 {
                    return BigInt {
                        neg: true,
                        limbs: out,
                    };
                }
                i = i.wrapping_add(1);
            }
            out.push(1);
            BigInt {
                neg: true,
                limbs: out,
            }
        }
    }
}

// std/bigint/arith.blood
impl BigInt {
    pub fn bit_or(&self, b: &BigInt) -> BigInt {
        rt::bigint::big_bit_op(self, b, BitOp::Or)
    }
}

// std/bigint/arith.blood
impl BigInt {
    pub fn bit_xor(&self, b: &BigInt) -> BigInt {
        rt::bigint::big_bit_op(self, b, BitOp::Xor)
    }
}

// std/bigint/arith.blood
impl BigInt {
    /// `a / b`, rounded toward zero. [[BigInt.div_rem]] returns the remainder too.
    pub fn div(&self, b: &BigInt) -> Result<BigInt, DivByZero> {
        let (q, _r) = rt::bigint::div_rem_signed(self, b, true, false)?;
        Ok(q)
    }
}

// std/bigint/arith.blood
impl BigInt {
    /// Truncated division: `a == q * b + r`, `|r| < |b|`, `r` has `a`'s sign, `q` has `a.neg != b.neg`.
    pub fn div_rem(&self, b: &BigInt) -> Result<(BigInt, BigInt), DivByZero> {
        rt::bigint::div_rem_signed(self, b, true, true)
    }
}

// std/bigint.blood
impl BigInt {
    /// Exact for every `i64`, including `i64.MIN`, whose magnitude is `1u64 << 63`.
    pub fn from_i64(n: i64) -> BigInt {
        if n == 0 {
            rt::BigInt::zero()
        } else {
            BigInt {
                neg: n < 0,
                limbs: vec![rt::i64_::unsigned_abs(n)],
            }
        }
    }
}

// std/bigint.blood
impl BigInt {
    pub fn from_u64(n: u64) -> BigInt {
        if n == 0 {
            rt::BigInt::zero()
        } else {
            BigInt {
                neg: false,
                limbs: vec![n],
            }
        }
    }
}

// std/bigint.blood
impl BigInt {
    pub fn is_neg(&self) -> bool {
        self.neg
    }
}

// std/bigint.blood
impl BigInt {
    pub fn is_pos(&self) -> bool {
        !self.is_zero() && !self.neg
    }
}

// std/bigint.blood
impl BigInt {
    pub fn is_zero(&self) -> bool {
        self.limbs.is_empty()
    }
}

// std/bigint/arith.blood
impl BigInt {
    /// Product using native 64-bit schoolbook, dedicated squaring, and Karatsuba above [[KARATSUBA_MIN]].
    pub fn mul(&self, b: &BigInt) -> BigInt {
        let an: u64 = self.limbs.len() as u64;
        let bn: u64 = b.limbs.len() as u64;
        if an == 0 || bn == 0 {
            return rt::BigInt::zero();
        }
        let a_s = &self.limbs[..];
        let b_s = &b.limbs[..];
        if bn == 1 {
            return rt::bigint::mul_u64_vec(a_s, b_s[0], self.neg != b.neg);
        }
        if an == 1 {
            return rt::bigint::mul_u64_vec(b_s, a_s[0], self.neg != b.neg);
        }
        let mut out: Vec<u64> = vec![0; (an + bn) as usize];
        let out_s = &mut out[..(an + bn) as usize];
        if an == bn && an >= 4 && rt::bigint::slices_eq_u64(a_s, b_s) {
            rt::bigint::sqr_slice(a_s, 0, an, out_s, 0);
        } else {
            rt::bigint::mul_slice(a_s, 0, an, b_s, 0, bn, out_s, 0);
        }
        rt::bigint::make_bigint(
            if self.neg != b.neg {
                Sign::Neg
            } else {
                Sign::Pos
            },
            out,
        )
    }
}

// std/bigint.blood
impl BigInt {
    pub fn neg(&self) -> BigInt {
        rt::bigint::make_bigint(
            if self.neg { Sign::Pos } else { Sign::Neg },
            rt::clone_vec(&self.limbs),
        )
    }
}

// std/bigint.blood
impl BigInt {
    pub fn one() -> BigInt {
        BigInt {
            neg: false,
            limbs: vec![1],
        }
    }
}

// std/bigint.blood
impl BigInt {
    /// Parses an optional sign, then `0x`/`0X` (16), `0b`/`0B` (2), `0o`/`0O` (8), else decimal.
    pub fn parse(s: &str) -> Result<BigInt, Malformed> {
        if s.is_empty() {
            return Err(Malformed { at: 0 });
        }
        let c: u8 = s.as_bytes()[0];
        let neg: bool = c == b'-';
        let i: u64 = if c == b'-' || c == b'+' { 1 } else { 0 };
        let radix: u32 = if i + 1 < s.len() as u64 && s.as_bytes()[i as usize] == b'0' {
            let p: u8 = s.as_bytes()[(i + 1) as usize];
            if p == b'x' || p == b'X' {
                16
            } else if p == b'b' || p == b'B' {
                2
            } else if p == b'o' || p == b'O' {
                8
            } else {
                10
            }
        } else {
            10
        };
        let start: u64 = if radix == 10 { i } else { i + 2 };
        if start >= s.len() as u64 {
            return Err(Malformed { at: start });
        }
        let mag: Vec<u64> = rt::bigint::big_parse_mag(s, start, radix)?;
        Ok(rt::bigint::make_bigint(
            if neg { Sign::Neg } else { Sign::Pos },
            mag,
        ))
    }
}

// std/bigint.blood
impl BigInt {
    /// Parses `s` in `radix` (`2..=36`) with an optional leading `'+'` or `'-'`; `-0` canonicalizes to zero.
    pub fn parse_radix(s: &str, radix: u32) -> Result<BigInt, Malformed> {
        assert!(radix >= 2 && radix <= 36);
        if s.is_empty() {
            return Err(Malformed { at: 0 });
        }
        let c: u8 = s.as_bytes()[0];
        if c == b'-' || c == b'+' {
            if s.len() == 1 {
                return Err(Malformed { at: 1 });
            }
            let mag: Vec<u64> = rt::bigint::big_parse_mag(s, 1, radix)?;
            Ok(rt::bigint::make_bigint(
                if c == b'-' { Sign::Neg } else { Sign::Pos },
                mag,
            ))
        } else {
            Ok(rt::bigint::make_bigint(
                Sign::Pos,
                rt::bigint::big_parse_mag(s, 0, radix)?,
            ))
        }
    }
}

// std/bigint/arith.blood
impl BigInt {
    /// Raises `base` to `exp` (`0^0 == 1`, `0^n == 0` for `n > 0`, `(-1)^exp` in O(1)).
    /// Non-trivial powers (`|base| >= 2`, `exp > 0`) are bounded by [[MAX_LIMBS]] limbs.
    pub fn pow(&self, exp: u32) -> BigInt {
        assert!(
            exp == 0
                || self.bit_len() <= 1
                || (self.bit_len() <= rt::bigint::MAX_LIMBS * 64
                    && (exp as u64) <= (rt::bigint::MAX_LIMBS * 64) / self.bit_len())
        );
        if exp == 0 {
            return rt::BigInt::one();
        }
        if self.is_zero() {
            return rt::BigInt::zero();
        }
        if self.limbs.len() == 1 && self.limbs[0] == 1 {
            return if self.neg && (exp & 1) != 0 {
                rt::BigInt::from_i64(-1)
            } else {
                rt::BigInt::one()
            };
        }
        let mut b: BigInt = self.clone();
        if exp == 1 {
            return b;
        }
        let mut result: BigInt = rt::BigInt::one();
        let mut e: u32 = exp;
        while e > 0 {
            if (e & 1) != 0 {
                result = rt::BigInt::mul(&result, &b);
            }
            e = e >> 1;
            if e > 0 {
                b = rt::bigint::big_sqr(&b);
            }
        }
        result
    }
}

// std/bigint/arith.blood
impl BigInt {
    /// The remainder of `a / b`, with the sign of `a`.
    pub fn rem(&self, b: &BigInt) -> Result<BigInt, DivByZero> {
        let (_q, r) = rt::bigint::div_rem_signed(self, b, false, true)?;
        Ok(r)
    }
}

// std/bigint/arith.blood
impl BigInt {
    /// Shifts `x` left by `bits` (`x * 2^bits`), preserving sign. Non-zero shifts must stay within
    /// [[MAX_LIMBS]] limbs so unbounded shift counts fail deterministically at the contract boundary.
    pub fn shl(&self, bits: u64) -> BigInt {
        assert!(
            self.is_zero()
                || bits == 0
                || (bits <= rt::bigint::MAX_LIMBS.wrapping_mul(64)
                    && self.bit_len() <= rt::bigint::MAX_LIMBS.wrapping_mul(64).wrapping_sub(bits))
        );
        if self.is_zero() {
            return rt::BigInt::zero();
        }
        if bits == 0 {
            return self.clone();
        }
        let an: u64 = self.limbs.len() as u64;
        let word: u64 = bits >> 6u64;
        let r: u64 = bits & 63;
        let need_extra: bool =
            r > 0 && (self.limbs[an.wrapping_sub(1) as usize].leading_zeros() as u64) < r;
        let total: u64 = an
            .wrapping_add(word)
            .wrapping_add((if need_extra { 1 } else { 0 }));
        let mut out: Vec<u64> = vec![0; total as usize];
        {
            let xs = &self.limbs[..];
            let os = &mut out[..total as usize];
            assert!(xs.len() as u64 == an && os.len() as u64 == total);
            let mut i: u64 = 0;
            if r == 0 {
                while i < an {
                    os[word.wrapping_add(i) as usize] = xs[i as usize];
                    i = i.wrapping_add(1);
                }
            } else {
                let rsh: u64 = 64u64.wrapping_sub(r);
                let mut carry: u64 = 0;
                while i < an {
                    let v: u64 = xs[i as usize];
                    os[word.wrapping_add(i) as usize] = v.wrapping_shl(r as u32) | carry;
                    carry = v.wrapping_shr(rsh as u32);
                    i = i.wrapping_add(1);
                }
                if need_extra {
                    os[word.wrapping_add(an) as usize] = carry;
                }
            }
        }
        rt::bigint::make_bigint(rt::bigint::sign_of(self), out)
    }
}

// std/bigint/arith.blood
impl BigInt {
    /// Floor division by `2^bits`: a negative value rounds toward negative infinity.
    pub fn shr(&self, bits: u64) -> BigInt {
        if self.is_zero() {
            return rt::BigInt::zero();
        }
        if bits == 0 {
            return self.clone();
        }
        let (mag, lost): (Vec<u64>, bool) = rt::bigint::big_shr_mag(self, bits);
        if self.neg {
            let mut m: Vec<u64> = mag;
            if lost {
                let mut i: u64 = 0;
                let mut done: bool = false;
                while i < m.len() as u64 {
                    let nv: u64 = m[i as usize].wrapping_add(1);
                    m[i as usize] = nv;
                    if nv != 0 {
                        done = true;
                        break;
                    }
                    i += 1;
                }
                if !done {
                    m.push(1);
                }
            }
            rt::bigint::make_bigint(Sign::Neg, m)
        } else {
            rt::bigint::make_bigint(Sign::Pos, mag)
        }
    }
}

// std/bigint.blood
impl BigInt {
    pub fn sub(&self, b: &BigInt) -> BigInt {
        if self.neg != b.neg {
            rt::bigint::make_bigint(rt::bigint::sign_of(self), rt::bigint::big_add_mag(self, b))
        } else {
            match rt::bigint::big_cmp_mag(self, b) {
                Ordering::Equal => rt::BigInt::zero(),
                Ordering::Greater => rt::bigint::make_bigint(
                    rt::bigint::sign_of(self),
                    rt::bigint::big_sub_mag(self, b),
                ),
                Ordering::Less => rt::bigint::make_bigint(
                    if self.neg { Sign::Pos } else { Sign::Neg },
                    rt::bigint::big_sub_mag(b, self),
                ),
            }
        }
    }
}

// std/bigint.blood
impl BigInt {
    /// IEEE-754 binary64, round to nearest, ties to even, saturating at infinity.
    pub fn to_f64(&self) -> f64 {
        if self.is_zero() {
            return 0.0;
        }
        let bl: u64 = self.bit_len();
        let sign_bit: u64 = if self.neg { (1u64 << 63) } else { 0 };
        if bl <= 53 {
            let v: f64 = rt::bigint::big_low64(self) as f64;
            return if self.neg { -v } else { v };
        }
        if bl > 1024 {
            return f64::from_bits(sign_bit | rt::f64_::INF);
        }
        // Extract the top 53 bits directly from at most two adjacent `u64` limbs.
        // Extract the top 53 bits directly from at most two adjacent `u64` limbs.
        let shift_bot: u64 = bl - 53;
        let w_idx: u64 = shift_bot >> 6u64;
        let off: u64 = shift_bot & 63;
        let lo64: u64 = self.limbs[w_idx as usize];
        let mut sig: u64 = if off <= 11 {
            (lo64 >> off) & 0x001f_ffff_ffff_ffff
        } else {
            let hi64: u64 = self.limbs[(w_idx + 1) as usize];
            ((lo64 >> off) | (hi64 << (64 - off))) & 0x001f_ffff_ffff_ffff
        };
        let round: bool = rt::bigint::big_mag_bit(self, bl - 54);
        let mut sticky: bool = false;
        let sticky_bits: u64 = bl - 54;
        let full_limbs: u64 = sticky_bits >> 6u64;
        let mut i: u64 = 0;
        while i < full_limbs {
            if self.limbs[i as usize] != 0 {
                sticky = true;
                break;
            }
            i += 1;
        }
        let rem_bits: u64 = sticky_bits & 63;
        if !sticky
            && rem_bits != 0
            && (self.limbs[full_limbs as usize] & ((1u64 << rem_bits) - 1)) != 0
        {
            sticky = true;
        }
        let mut exp: u64 = bl - 1;
        if round && (sticky || (sig & 1) != 0) {
            sig += 1;
            if sig == (1u64 << 53u64) {
                sig = sig >> 1u64;
                exp += 1;
            }
        }
        if exp >= 1024 {
            return f64::from_bits(sign_bit | rt::f64_::INF);
        }
        f64::from_bits(sign_bit | ((exp + 1023) << 52u64) | (sig & 0x000f_ffff_ffff_ffff))
    }
}

// std/bigint.blood
impl BigInt {
    /// Exact in `i64.MIN..=i64.MAX`.
    pub fn to_i64_checked(&self) -> Result<i64, Overflow> {
        if self.limbs.len() > 1 {
            return Err(Overflow {});
        }
        let low: u64 = rt::bigint::big_low64(self);
        if self.neg {
            if low > 9_223_372_036_854_775_808 {
                return Err(Overflow {});
            }
            if low == 9_223_372_036_854_775_808 {
                Ok(i64::MIN)
            } else {
                Ok(0u64.wrapping_sub(low) as i64)
            }
        } else {
            if low > 9_223_372_036_854_775_807 {
                return Err(Overflow {});
            }
            Ok(low as i64)
        }
    }
}

// std/bigint.blood
impl BigInt {
    /// The low 64 bits of the infinite two's-complement form.
    pub fn to_i64_wrapping(&self) -> i64 {
        let low: u64 = rt::bigint::big_low64(self);
        (if self.neg {
            0u64.wrapping_sub(low)
        } else {
            low
        }) as i64
    }
}

// std/bigint.blood
impl BigInt {
    pub fn to_str(&self) -> Str {
        rt::bigint::big_to_str(self, 10)
    }
}

// std/bigint.blood
impl BigInt {
    /// Formats `x` in `radix` (`2..=36`) using lowercase digits `0-9a-z`, prefixed with `'-'` if negative.
    pub fn to_str_radix(&self, radix: u32) -> Str {
        assert!(radix >= 2 && radix <= 36);
        rt::bigint::big_to_str(self, radix)
    }
}

// std/bigint.blood
impl BigInt {
    /// Rejects negatives, which have no unsigned value.
    pub fn to_u64_checked(&self) -> Result<u64, Overflow> {
        if self.neg || self.limbs.len() > 1 {
            return Err(Overflow {});
        }
        Ok(rt::bigint::big_low64(self))
    }
}

// std/bigint.blood
impl BigInt {
    pub fn to_u64_wrapping(&self) -> u64 {
        let low: u64 = rt::bigint::big_low64(self);
        if self.neg {
            0u64.wrapping_sub(low)
        } else {
            low
        }
    }
}

// std/bigint.blood
impl BigInt {
    /// `0`, the canonical empty magnitude.
    pub fn zero() -> BigInt {
        BigInt {
            neg: false,
            limbs: Vec::new(),
        }
    }
}
