//! Translated from `std/bigint_tests.blood`.
#![allow(unused_imports)]
use crate::*;
use std::cmp::Ordering;

pub fn bi(n: i64) -> BigInt {
    rt::BigInt::from_i64(n)
}

pub fn bu(n: u64) -> BigInt {
    rt::BigInt::from_u64(n)
}

/// 2 raised to `bits`, the shape most boundary cases below need.
pub fn two_pow(bits: u64) -> BigInt {
    rt::BigInt::one().shl(bits)
}

pub fn dec(s: &str) -> Result<BigInt, Malformed> {
    rt::BigInt::parse(s)
}

pub fn shown(x: &BigInt) -> Str {
    let mut s: Str = Str::new();
    Piece::put(x, &mut s);
    s
}

/// The byte offset where `parse` refuses `s`, or `u64.MAX` when it accepts it.
pub fn parse_err_at(s: &str) -> u64 {
    match 'try_1: {
        let _ = match rt::BigInt::parse(s) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(u64::MAX)
    } {
        Ok(v) => v,
        Err(Malformed { at }) => at,
    }
}

/// The byte offset where `parse_radix` refuses `s`, or `u64.MAX` when it accepts it.
pub fn parse_radix_err_at(s: &str, radix: u32) -> u64 {
    match 'try_1: {
        let _ = match rt::BigInt::parse_radix(s, radix) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(u64::MAX)
    } {
        Ok(v) => v,
        Err(Malformed { at }) => at,
    }
}

/// Whether every division identity holds for `a / b`: the tuple, `div` and `rem` agree,
/// `q * b + r == a`, the remainder is smaller than the divisor, and its sign is `a`'s.
pub fn div_holds(a: &BigInt, b: &BigInt) -> Result<bool, DivByZero> {
    let (q, r) = a.div_rem(b)?;
    let q_alone: BigInt = a.div(b)?;
    let r_alone: BigInt = a.rem(b)?;
    Ok(q == q_alone
        && r == r_alone
        && q.mul(b).add(&r) == *a
        && matches!(r.abs().cmp(&b.abs()), Ordering::Less)
        && (r.is_zero() || (r.is_neg() == a.is_neg())))
}

pub fn add_sub_holds(a: &BigInt, b: &BigInt) -> bool {
    let sum: BigInt = a.add(b);
    let diff: BigInt = a.sub(b);
    sum.sub(b) == *a
        && diff.add(b) == *a
        && sum == b.add(a)
        && diff == b.sub(a).neg()
        && a.sub(a).is_zero()
}

pub fn mul_holds(a: &BigInt, b: &BigInt, c: &BigInt) -> bool {
    let ab: BigInt = a.mul(b);
    ab == b.mul(a) && a.mul(&b.add(c)) == ab.add(&a.mul(c)) && a.mul(b).mul(c) == a.mul(&b.mul(c))
}

/// A deterministic 32-bit-limb value with the top limb's high bit set, so no case silently
/// collapses to a single limb.
pub fn pseudo(seed: u64, limbs: u64) -> BigInt {
    let mut x: BigInt = rt::BigInt::zero();
    let mut state: u64 = seed;
    let mut i: u64 = 0;
    while i < limbs {
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        x = x.shl(32).bit_or(&bu((state >> 32) | 0x8000_0000));
        i += 1;
    }
    x
}

#[test]
fn zero_and_one_stay_canonical_across_constructors_negation_and_cancellation() {
    rt::testing::check(|| {
        let z: BigInt = rt::BigInt::zero();
        let o: BigInt = rt::BigInt::one();
        assert!(z.is_zero() && !z.is_neg() && !z.is_pos());
        assert_eq!(z.bit_len(), 0);
        assert!(o.is_pos() && !o.is_neg() && !o.is_zero());
        assert_eq!(o.bit_len(), 1);
        assert!(bi(0) == z && bu(0) == z);
        assert!(bi(1) == o);
        assert!(bi(-1).is_neg() && !bi(-1).is_pos() && bi(-1).bit_len() == 1);
        assert!(!bi(-1).is_zero());
        assert!(z.neg() == z && o.neg() == bi(-1));
        assert!(dec("-0")? == z);
        assert!(dec("+000")? == z);
        assert!(bu(2).bit_len() == 2 && bu(3).bit_len() == 2 && bu(4).bit_len() == 3);
        assert_eq!(two_pow(31).bit_len(), 32);
        assert_eq!(two_pow(32).bit_len(), 33);
        assert_eq!(two_pow(63).bit_len(), 64);
        assert_eq!(bu(u64::MAX).bit_len(), 64);
        assert_eq!(bi(i64::MIN).bit_len(), 64);
        assert_eq!(two_pow(100).bit_len(), 101);
        assert_eq!(two_pow(100).neg().bit_len(), 101);
        let x: BigInt = dec("123456789012345678901234567890")?;
        assert!(x.sub(&x) == z);
        assert!(x.mul(&z) == z);
        assert!(bi(-7).mul(&z).is_zero());
        assert!(bi(i64::MAX) == dec("9223372036854775807")?);
        assert!(bi(i64::MIN) == dec("-9223372036854775808")?);
        assert!(bu(u32::MAX as u64) == dec("4294967295")?);
        assert!(bu(u32::MAX as u64 + 1) == two_pow(32));
        assert!(bu(u64::MAX) == dec("18446744073709551615")?);
        Ok(())
    });
}

#[test]
fn parse_radix_reads_bases_two_through_thirty_six_and_round_trips_every_magnitude() {
    rt::testing::check(|| {
        assert!(rt::BigInt::parse_radix("1010", 2)? == bu(10));
        assert!(rt::BigInt::parse_radix("777", 8)? == bu(511));
        assert!(rt::BigInt::parse_radix("-777", 8)? == bi(-511));
        assert!(rt::BigInt::parse_radix("ff", 16)? == bu(255));
        assert!(rt::BigInt::parse_radix("FF", 16)? == bu(255));
        assert!(rt::BigInt::parse_radix("-fF", 16)? == bi(-255));
        assert!(rt::BigInt::parse_radix("+ff", 16)? == bu(255));
        assert!(rt::BigInt::parse_radix("z", 36)? == bu(35));
        assert!(rt::BigInt::parse_radix("Z", 36)? == bu(35));
        assert!(rt::BigInt::parse_radix("10", 36)? == bu(36));
        assert!(rt::BigInt::parse_radix("zz", 36)? == bu(1295));
        assert!(rt::BigInt::parse_radix("AbCdEf", 16)? == rt::BigInt::parse_radix("abcdef", 16)?);
        assert!(rt::BigInt::parse_radix("0", 10)?.is_zero());
        let x: BigInt = two_pow(300).add(&bu(123_456_789));
        let radices: [u32; 5] = [2, 8, 10, 16, 36];
        let mut checked: u64 = 0;
        for i in 0..radices.len() as u64 {
            let r: u32 = radices[i as usize];
            let text: Str = x.to_str_radix(r);
            assert!(rt::BigInt::parse_radix(&text, r)? == x);
            let neg_text: Str = x.neg().to_str_radix(r);
            assert!(rt::BigInt::parse_radix(&neg_text, r)? == x.neg());
            checked += 1;
        }
        assert_eq!(checked, 5);
        assert_eq!(&*bu(0).to_str_radix(36), "0");
        assert_eq!(bu(255).to_str_radix(16).len() as u64, 2);
        assert_eq!(bu(255).to_str_radix(2).len() as u64, 8);
        Ok(())
    });
}

#[test]
fn parse_reads_decimal_and_base_prefixes_and_rejects_malformed_input_at_the_first_bad_byte() {
    rt::testing::check(|| {
        assert!(dec("0x1f")? == bu(31));
        assert!(dec("0X1F")? == bu(31));
        assert!(dec("0b1010")? == bu(10));
        assert!(dec("0B1010")? == bu(10));
        assert!(dec("0o777")? == bu(511));
        assert!(dec("0O777")? == bu(511));
        assert!(dec("-0xff")? == bi(-255));
        assert!(dec("-0XFF")? == bi(-255));
        assert!(dec("+0b1010")? == bu(10));
        assert!(dec("+0o10")? == bu(8));
        assert!(dec("-0")? == rt::BigInt::zero());
        assert!(dec("-0o0")? == rt::BigInt::zero());
        assert_eq!(parse_err_at(""), 0);
        assert_eq!(parse_err_at("+"), 1);
        assert_eq!(parse_err_at("-"), 1);
        assert_eq!(parse_err_at("0x"), 2);
        assert_eq!(parse_err_at("-0b"), 3);
        assert_eq!(parse_err_at("12a"), 2);
        assert_eq!(parse_err_at(" 12"), 0);
        assert_eq!(parse_err_at("12 "), 2);
        assert_eq!(parse_err_at("0x1g"), 3);
        assert_eq!(parse_err_at("++1"), 1);
        assert_eq!(parse_radix_err_at("012", 2), 2);
        assert_eq!(parse_radix_err_at("", 10), 0);
        assert_eq!(parse_radix_err_at("+", 10), 1);
        assert_eq!(parse_radix_err_at("2", 2), 0);
        assert_eq!(parse_radix_err_at("g", 16), 0);
        assert_eq!(parse_radix_err_at("0x10", 10), 1);
        Ok(())
    });
}

#[test]
fn power_of_two_radices_round_trip_zero_signs_limb_boundaries_and_a_500_bit_value() {
    rt::testing::check(|| {
        let wide: BigInt = two_pow(500).sub(&bu(1));
        let sparse: BigInt = two_pow(499)
            .add(&two_pow(497))
            .add(&two_pow(495))
            .add(&two_pow(128))
            .add(&bu(0xdead_beef));
        assert_eq!(wide.bit_len(), 500);
        assert_eq!(sparse.bit_len(), 500);
        let cases: Vec<BigInt> = vec![
            rt::BigInt::zero(),
            bi(1),
            bi(-1),
            two_pow(31).sub(&bu(1)),
            two_pow(32),
            two_pow(32).add(&bu(1)),
            two_pow(63),
            two_pow(64).sub(&bu(1)),
            two_pow(64),
            two_pow(128).sub(&bu(1)),
            wide.clone(),
            sparse,
        ];
        let radices: [u32; 5] = [2, 4, 8, 16, 32];
        let mut checked: u64 = 0;
        for i in 0..radices.len() as u64 {
            let r: u32 = radices[i as usize];
            for j in 0..cases.len() as u64 {
                let target: BigInt = cases[j as usize].clone();
                let text: Str = target.to_str_radix(r);
                let parsed: BigInt = rt::BigInt::parse_radix(&text, r)?;
                let decimal: BigInt = rt::BigInt::parse_radix(&target.to_str(), 10)?;
                assert!(parsed == target);
                assert!(parsed == decimal);
                assert_eq!(&*parsed.to_str(), &*target.to_str());
                assert_eq!(&*parsed.to_str_radix(10), &*target.to_str_radix(10));
                assert!((text.as_bytes()[0] == b'-') == target.is_neg());
                let neg_text: Str = target.neg().to_str_radix(r);
                assert!((neg_text.as_bytes()[0] == b'-') == target.is_pos());
                assert!(rt::BigInt::parse_radix(&neg_text, r)? == target.neg());
                checked += 1;
            }
        }
        assert_eq!(checked, 60);
        assert_eq!(&*rt::BigInt::zero().to_str_radix(32), "0");
        assert_eq!(&*bi(-1).to_str_radix(2), "-1");
        assert_eq!(&*bi(-1).to_str_radix(32), "-1");
        assert!(rt::BigInt::parse_radix("v", 32)? == bu(31));
        assert!(rt::BigInt::parse_radix("3v", 32)? == bu(127));
        assert_eq!(&*two_pow(31).sub(&bu(1)).to_str_radix(32), "1vvvvvv");
        assert_eq!(&*two_pow(32).to_str_radix(32), "4000000");
        assert_eq!(&*two_pow(32).sub(&bu(1)).to_str_radix(32), "3vvvvvv");
        assert_eq!(&*bu(0xdead_beef).to_str_radix(16), "deadbeef");
        assert_eq!(
            &*bu(0xdead_beef).to_str_radix(2),
            "11011110101011011011111011101111"
        );
        assert_eq!(wide.to_str_radix(2).len() as u64, 500);
        assert_eq!(wide.to_str_radix(4).len() as u64, 250);
        assert_eq!(wide.to_str_radix(8).len() as u64, 167);
        assert_eq!(wide.to_str_radix(16).len() as u64, 125);
        assert_eq!(wide.to_str_radix(32).len() as u64, 100);
        Ok(())
    });
}

#[test]
fn power_of_two_radices_reject_digits_at_or_above_the_radix() {
    rt::testing::check(|| {
        assert_eq!(parse_radix_err_at("1012", 2), 3);
        assert_eq!(parse_radix_err_at("0002", 2), 3);
        assert_eq!(parse_radix_err_at("-12", 2), 2);
        assert_eq!(parse_radix_err_at("1234", 4), 3);
        assert_eq!(parse_radix_err_at("78", 8), 1);
        assert_eq!(parse_radix_err_at("fg", 16), 1);
        assert_eq!(parse_radix_err_at("FG", 16), 1);
        assert_eq!(parse_radix_err_at("vw", 32), 1);
        assert_eq!(parse_radix_err_at("VW", 32), 1);
        assert_eq!(parse_radix_err_at("0?", 4), 1);
        assert_eq!(parse_radix_err_at("12_3", 8), 2);
        assert_eq!(parse_radix_err_at("-0x1", 16), 2);
        Ok(())
    });
}

#[test]
fn checked_conversions_accept_the_i64_and_u64_boundaries_and_refuse_one_past_them() {
    rt::testing::check(|| {
        assert_eq!(bi(i64::MIN).to_i64_checked()?, i64::MIN);
        assert_eq!(bi(i64::MAX).to_i64_checked()?, i64::MAX);
        assert_eq!(bi(0).to_i64_checked()?, 0);
        assert_eq!(bi(-1).to_i64_checked()?, -1);
        assert_eq!(bu(0).to_u64_checked()?, 0);
        assert_eq!(bu(u64::MAX).to_u64_checked()?, u64::MAX);
        assert_eq!(bi(i64::MAX).add(&bi(1)).to_u64_checked()?, (1u64 << 63));
        assert!(
            (match 'try_1: {
                let _ = match bi(i64::MAX).add(&bi(1)).to_i64_checked() {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Overflow {}) => true,
            })
        );
        assert!(
            (match 'try_2: {
                let _ = match bi(i64::MIN).sub(&bi(1)).to_i64_checked() {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Overflow {}) => true,
            })
        );
        assert!(
            (match 'try_3: {
                let _ = match bi(-1).to_u64_checked() {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Overflow {}) => true,
            })
        );
        assert!(
            (match 'try_4: {
                let _ = match bu(u64::MAX).add(&bu(1)).to_u64_checked() {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Overflow {}) => true,
            })
        );
        assert!(
            (match 'try_5: {
                let _ = match bu(u64::MAX).to_i64_checked() {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Overflow {}) => true,
            })
        );
        Ok(())
    });
}

#[test]
fn wrapping_conversions_fold_values_across_64_bit_and_128_bit_boundaries() {
    rt::testing::check(|| {
        assert_eq!(bi(-1).to_u64_wrapping(), u64::MAX);
        assert_eq!(bi(-1).to_i64_wrapping(), -1);
        assert_eq!(two_pow(64).to_u64_wrapping(), 0);
        assert_eq!(two_pow(64).sub(&bu(1)).to_u64_wrapping(), u64::MAX);
        assert_eq!(two_pow(64).sub(&bu(1)).to_i64_wrapping(), -1);
        assert_eq!(bi(i64::MIN).to_u64_wrapping(), (1u64 << 63));
        assert_eq!(bi(i64::MIN).to_i64_wrapping(), i64::MIN);
        assert_eq!(bu(1u64 << 63).to_i64_wrapping(), i64::MIN);
        assert_eq!(two_pow(96).add(&bu(5)).to_u64_wrapping(), 5);
        assert_eq!(two_pow(96).add(&bu(5)).to_i64_wrapping(), 5);
        assert_eq!(two_pow(127).to_u64_wrapping(), 0);
        assert_eq!(two_pow(127).add(&two_pow(63)).to_i64_wrapping(), i64::MIN);
        assert_eq!(two_pow(128).to_u64_wrapping(), 0);
        assert_eq!(two_pow(128).sub(&bu(1)).to_i64_wrapping(), -1);
        assert_eq!(two_pow(128).neg().to_u64_wrapping(), 0);
        Ok(())
    });
}

#[test]
fn to_f64_stays_exact_to_2_53_rounds_ties_to_even_and_overflows_at_2_1024() {
    rt::testing::check(|| {
        let mut p: f64 = 1.0;
        let mut bits: u64 = 0;
        while bits <= 53 {
            assert!(two_pow(bits).to_f64() == p);
            p *= 2.0;
            bits += 1;
        }
        assert!(bu((1u64 << 53) + 1).to_f64() == 9007199254740992.0);
        assert!(bu((1u64 << 53) + 3).to_f64() == 9007199254740996.0);
        assert!(bu((1u64 << 54) + 2).to_f64() == 18014398509481984.0);
        assert!(bu((1u64 << 54) + 6).to_f64() == 18014398509481992.0);
        assert!(bu((1u64 << 53) + 1).neg().to_f64() == -9007199254740992.0);
        assert!(bu((1u64 << 53) + 3).neg().to_f64() == -9007199254740996.0);
        assert!(bu((1u64 << 54) + 2).neg().to_f64() == -18014398509481984.0);
        assert!(bu((1u64 << 54) + 6).neg().to_f64() == -18014398509481992.0);
        assert!(two_pow(1023).to_f64() == f64::from_bits(0x7fe0_0000_0000_0000));
        assert!(two_pow(1023).neg().to_f64() == f64::from_bits(0xffe0_0000_0000_0000));
        assert!(two_pow(1024).sub(&two_pow(971)).to_f64() == f64::from_bits(0x7fef_ffff_ffff_ffff));
        assert!(two_pow(1024).to_f64() == f64::INFINITY);
        assert!(two_pow(1024).neg().to_f64() == f64::NEG_INFINITY);
        assert!(two_pow(2000).to_f64() == f64::INFINITY);
        assert!(two_pow(2000).neg().to_f64() == f64::NEG_INFINITY);
        Ok(())
    });
}

#[test]
fn add_and_sub_agree_across_all_sign_combinations_and_every_limb_width() {
    rt::testing::check(|| {
        let one_limb: BigInt = bu(u32::MAX as u64);
        let two_limbs: BigInt = dec("18446744073709551615")?;
        let four_limbs: BigInt = dec("340282366920938463463374607431768211455")?;
        let ten_limbs: BigInt = dec(
            "1234567890123456789012345678901234567890123456789012345678901234567890123456789012345678901234567890",
        )?;
        let neg_ten: BigInt = ten_limbs.neg();
        assert!(add_sub_holds(&one_limb, &two_limbs));
        assert!(add_sub_holds(&one_limb.neg(), &two_limbs));
        assert!(add_sub_holds(&one_limb, &two_limbs.neg()));
        assert!(add_sub_holds(&one_limb.neg(), &two_limbs.neg()));
        assert!(add_sub_holds(&four_limbs, &ten_limbs));
        assert!(add_sub_holds(&four_limbs.neg(), &ten_limbs));
        assert!(add_sub_holds(&four_limbs, &ten_limbs.neg()));
        assert!(add_sub_holds(&four_limbs.neg(), &ten_limbs.neg()));
        assert!(add_sub_holds(&neg_ten, &two_limbs));
        assert!(add_sub_holds(&neg_ten, &two_limbs.neg()));
        assert!(add_sub_holds(&ten_limbs, &neg_ten));
        assert!(add_sub_holds(&ten_limbs.neg(), &neg_ten));
        assert!(bi(7).add(&bi(-3)) == bi(4));
        assert!(bi(7).sub(&bi(-3)) == bi(10));
        assert!(bi(-7).add(&bi(-3)) == bi(-10));
        assert!(bi(-7).sub(&bi(-3)) == bi(-4));
        assert!(bi(i64::MAX).add(&bi(1)) == two_pow(63));
        assert!(bi(i64::MIN).sub(&bi(1)) == two_pow(63).neg().sub(&bu(1)));
        assert!(bu(u64::MAX).add(&bu(1)) == two_pow(64));
        assert!(two_pow(64).sub(&two_pow(64)) == rt::BigInt::zero());
        Ok(())
    });
}

#[test]
fn mul_is_exact_for_one_to_ten_limbs_including_u32_squares_factorial_and_fibonacci() {
    rt::testing::check(|| {
        assert!(bu(u32::MAX as u64).mul(&bu(u32::MAX as u64)) == dec("18446744065119617025")?);
        assert!(
            bu(u32::MAX as u64).mul(&bu(u32::MAX as u64))
                == two_pow(64).sub(&two_pow(33)).add(&bu(1))
        );
        assert!(bu(u64::MAX).mul(&bu(u64::MAX)) == dec("340282366920938463426481119284349108225")?);
        assert!(bi(-7).mul(&bi(6)) == bi(-42));
        assert!(bi(7).mul(&bi(-6)) == bi(-42));
        assert!(bi(-7).mul(&bi(-6)) == bi(42));
        assert!(bi(0).mul(&bi(-6)).is_zero());
        assert!(bu(u64::MAX).mul(&bi(-1)) == bu(u64::MAX).neg());
        assert!(bu(12_345).mul(&two_pow(32)) == bu(12_345).shl(32));
        let four_limbs: BigInt = two_pow(128).sub(&bu(1));
        assert!(four_limbs.mul(&four_limbs) == four_limbs.shl(128).sub(&four_limbs));
        assert!(four_limbs.mul(&bu(0)).is_zero());
        assert!(two_pow(64).sub(&bu(1)).mul(&bi(-2)) == two_pow(65).neg().add(&bu(2)));
        assert!(four_limbs.neg().mul(&four_limbs) == four_limbs.mul(&four_limbs).neg());
        let mut fact: BigInt = rt::BigInt::one();
        let mut n: u64 = 1;
        while n <= 50 {
            fact = fact.mul(&bu(n));
            n += 1;
        }
        assert!(fact == dec("30414093201713378043612608166064768844377641568960512000000000000")?);
        let mut f0: BigInt = rt::BigInt::zero();
        let mut f1: BigInt = rt::BigInt::one();
        let mut i: u64 = 0;
        while i < 200 {
            let next: BigInt = f0.add(&f1);
            f0 = f1.clone();
            f1 = next;
            i += 1;
        }
        assert!(f0 == dec("280571172992510140037611932413038677189525")?);
        let ten_limbs: BigInt = dec(
            "1234567890123456789012345678901234567890123456789012345678901234567890123456789012345678901234567890",
        )?;
        assert!(
            ten_limbs.mul(&bu(10))
                == dec(
                    "12345678901234567890123456789012345678901234567890123456789012345678901234567890123456789012345678900"
                )?
        );
        assert!(ten_limbs.mul(&bu(u32::MAX as u64)) == ten_limbs.shl(32).sub(&ten_limbs));
        assert!(ten_limbs.mul(&bi(-1)) == ten_limbs.neg());
        assert!(ten_limbs.mul(&ten_limbs).div(&ten_limbs)? == ten_limbs);
        assert!(ten_limbs.mul(&ten_limbs).rem(&ten_limbs)?.is_zero());
        Ok(())
    });
}

#[test]
fn mul_distributes_and_associates_over_deterministic_multi_limb_operands() {
    rt::testing::check(|| {
        let a: BigInt = pseudo(1, 10);
        let b: BigInt = pseudo(2, 10);
        let c: BigInt = pseudo(3, 10);
        assert!(mul_holds(&a, &b, &c));
        assert!(mul_holds(&a, &b.neg(), &c));
        assert!(mul_holds(&a.neg(), &b, &c.neg()));
        assert!(mul_holds(&a, &b, &c.neg()));
        assert!(mul_holds(&b, &c, &a));
        assert!(a.mul(&b.sub(&c)) == a.mul(&b).sub(&a.mul(&c)));
        assert!(a.add(&b).mul(&c) == a.mul(&c).add(&b.mul(&c)));
        assert!(a.mul(&b).mul(&c) == c.mul(&b).mul(&a));
        Ok(())
    });
}

#[test]
fn div_rem_div_and_rem_refuse_a_zero_divisor_for_every_dividend() {
    rt::testing::check(|| {
        let zero: BigInt = rt::BigInt::zero();
        let huge: BigInt = dec("1234567890123456789012345678901234567890")?;
        assert!(
            (match 'try_1: {
                let _ = match zero.div_rem(&zero) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(DivByZero {}) => true,
            })
        );
        assert!(
            (match 'try_2: {
                let _ = match rt::BigInt::one().div(&zero) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(DivByZero {}) => true,
            })
        );
        assert!(
            (match 'try_3: {
                let _ = match bi(-1).rem(&zero) {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(DivByZero {}) => true,
            })
        );
        assert!(
            (match 'try_4: {
                let _ = match huge.div_rem(&zero) {
                    Ok(v) => v,
                    Err(e) => break 'try_4 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(DivByZero {}) => true,
            })
        );
        assert!(
            (match 'try_5: {
                let _ = match huge.div(&zero) {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(DivByZero {}) => true,
            })
        );
        assert!(
            (match 'try_6: {
                let _ = match huge.rem(&zero) {
                    Ok(v) => v,
                    Err(e) => break 'try_6 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(DivByZero {}) => true,
            })
        );
        Ok(())
    });
}

#[test]
fn div_rem_truncates_toward_zero_for_every_dividend_and_divisor_sign() {
    rt::testing::check(|| {
        let (q1, r1) = bi(7).div_rem(&bi(3))?;
        assert!(q1 == bi(2) && r1 == bi(1));
        let (q2, r2) = bi(-7).div_rem(&bi(3))?;
        assert!(q2 == bi(-2) && r2 == bi(-1));
        let (q3, r3) = bi(7).div_rem(&bi(-3))?;
        assert!(q3 == bi(-2) && r3 == bi(1));
        let (q4, r4) = bi(-7).div_rem(&bi(-3))?;
        assert!(q4 == bi(2) && r4 == bi(-1));
        assert!(bi(7).div(&bi(3))? == bi(2));
        assert!(bi(7).rem(&bi(3))? == bi(1));
        assert!(bi(-7).div(&bi(3))? == bi(-2));
        assert!(bi(-7).rem(&bi(3))? == bi(-1));
        assert!(bi(i64::MIN).div(&bi(-1))? == two_pow(63));
        assert!(bi(i64::MIN).rem(&bi(-1))?.is_zero());
        let huge: BigInt = dec("12345678901234567890123456789012345678901234567890")?;
        assert!(div_holds(&huge, &bu(1))?);
        assert!(div_holds(&huge, &bu(2))?);
        assert!(div_holds(&huge, &bu(10))?);
        assert!(div_holds(&huge, &bu(u32::MAX as u64))?);
        assert!(div_holds(&huge.neg(), &bu(10))?);
        assert!(div_holds(&huge, &bi(-10))?);
        assert!(div_holds(&huge.neg(), &bi(-10))?);
        Ok(())
    });
}

#[test]
fn knuth_d_addback_keeps_the_classic_d6_quotient_exact() {
    rt::testing::check(|| {
        // v = [0x1_0000, 0, 2^31] and u = [0, 0, 2^31, 2^31 - 1]: the estimate from the two
        // top limbs survives the D3 test one too high, so only D6's addback yields qhat.
        let v: BigInt = two_pow(95).add(&bu(65_536));
        let u: BigInt = two_pow(127).sub(&two_pow(95));
        let (q, r) = u.div_rem(&v)?;
        assert!(q == bu(4_294_967_294));
        assert!(r == two_pow(95).sub(&two_pow(48)).add(&two_pow(17)));
        assert!(q.mul(&v).add(&r) == u);
        assert!(matches!(r.cmp(&v), Ordering::Less));
        assert_eq!(&*r.to_str(), "39614081257131887321795395584");
        let v2: BigInt = two_pow(93).add(&bu(65_536));
        let u2: BigInt = two_pow(95).add(&bu(3));
        let (q2, r2) = u2.div_rem(&v2)?;
        assert!(q2 == bi(3));
        assert!(r2 == two_pow(93).sub(&bu(196_605)));
        assert!(q2.mul(&v2).add(&r2) == u2);
        assert_eq!(&*r2.to_str(), "9903520314283042199192797187");
        Ok(())
    });
}

#[test]
fn div_rem_handles_a_qhat_equal_to_the_base_exact_multiples_and_off_by_one_neighbors() {
    rt::testing::check(|| {
        let u: BigInt = two_pow(96).sub(&bu(1));
        let v: BigInt = two_pow(64).sub(&bu(1));
        let (q, r) = u.div_rem(&v)?;
        assert!(q == two_pow(32));
        assert!(r == bu(4_294_967_295));
        assert!(q.mul(&v).add(&r) == u);
        let d: BigInt = two_pow(80).add(&bu(12_345));
        let quot: BigInt = two_pow(100).sub(&bu(777));
        let p: BigInt = quot.mul(&d);
        assert!(p.div(&d)? == quot);
        assert!(p.rem(&d)?.is_zero());
        let (q_lo, r_lo) = p.sub(&bu(1)).div_rem(&d)?;
        assert!(q_lo == quot.sub(&bu(1)) && r_lo == d.sub(&bu(1)));
        let (q_hi, r_hi) = p.add(&bu(1)).div_rem(&d)?;
        assert!(q_hi == quot && r_hi == bu(1));
        let (q_eq, r_eq) = d.div_rem(&d)?;
        assert!(q_eq == bi(1) && r_eq.is_zero());
        Ok(())
    });
}

#[test]
fn div_rem_returns_a_zero_quotient_when_the_divisor_is_larger_or_equal() {
    rt::testing::check(|| {
        let (q1, r1) = bi(5).div_rem(&bi(7))?;
        assert!(q1.is_zero() && r1 == bi(5));
        let (q2, r2) = bi(-5).div_rem(&bi(7))?;
        assert!(q2.is_zero() && r2 == bi(-5));
        let (q3, r3) = bi(5).div_rem(&bi(-7))?;
        assert!(q3.is_zero() && r3 == bi(5));
        let (q4, r4) = bi(-5).div_rem(&bi(-7))?;
        assert!(q4.is_zero() && r4 == bi(-5));
        let (q5, r5) = bi(7).div_rem(&bi(7))?;
        assert!(q5 == bi(1) && r5.is_zero());
        let (q6, r6) = bi(-7).div_rem(&bi(7))?;
        assert!(q6 == bi(-1) && r6.is_zero());
        let (q7, r7) = bi(7).div_rem(&bi(-7))?;
        assert!(q7 == bi(-1) && r7.is_zero());
        let (q8, r8) = bi(-7).div_rem(&bi(-7))?;
        assert!(q8 == bi(1) && r8.is_zero());
        Ok(())
    });
}

#[test]
fn div_rem_preserves_q_times_b_plus_r_and_the_dividend_sign_across_a_sign_matrix() {
    rt::testing::check(|| {
        let bases: Vec<BigInt> = vec![
            bu(1),
            bu(7),
            two_pow(64).sub(&bu(1)),
            two_pow(96).sub(&bu(1)),
            two_pow(200).add(&bu(123_456_789)),
            dec("1234567890123456789012345678901234567890")?,
        ];
        let mut checked: u64 = 0;
        for i in 0..bases.len() as u64 {
            for j in 0..bases.len() as u64 {
                let a: BigInt = bases[i as usize].clone();
                let b: BigInt = bases[j as usize].clone();
                assert!(div_holds(&a, &b)?);
                assert!(div_holds(&a.neg(), &b)?);
                assert!(div_holds(&a, &b.neg())?);
                assert!(div_holds(&a.neg(), &b.neg())?);
                checked += 4;
            }
        }
        assert_eq!(checked, 144);
        let q256: BigInt = two_pow(256).sub(&bu(1));
        let v256: BigInt = two_pow(128).add(&bu(39));
        let r256: BigInt = two_pow(100).add(&bu(7));
        let u256: BigInt = q256.mul(&v256).add(&r256);
        let (qa, ra) = u256.div_rem(&v256)?;
        assert!(qa == q256 && ra == r256);
        let q512: BigInt = two_pow(500).add(&two_pow(250)).add(&bu(99));
        let v512: BigInt = two_pow(200).add(&bu(777_777));
        let r512: BigInt = two_pow(150).sub(&bu(1));
        let u512: BigInt = q512.mul(&v512).add(&r512);
        let (qb, rb) = u512.div_rem(&v512)?;
        assert!(qb == q512 && rb == r512);
        Ok(())
    });
}

#[test]
fn pow_covers_zero_one_negative_bases_and_multi_limb_exponents() {
    rt::testing::check(|| {
        assert!(bi(0).pow(0) == rt::BigInt::one());
        assert!(bi(0).pow(5).is_zero());
        assert!(rt::BigInt::one().pow(1_000_000) == rt::BigInt::one());
        assert!(bi(-1).pow(999_999) == bi(-1));
        assert!(bi(-1).pow(1_000_000) == bi(1));
        assert!(bi(2).pow(100) == two_pow(100));
        assert_eq!(&*two_pow(100).to_str(), "1267650600228229401496703205376");
        assert!(bi(3).pow(35) == bi(50_031_545_098_999_707));
        assert!(bi(-3).pow(35) == bi(-50_031_545_098_999_707));
        assert!(bi(-3).pow(34) == bi(16_677_181_699_666_569));
        assert_eq!(
            &*bi(10).pow(40).to_str(),
            "10000000000000000000000000000000000000000"
        );
        assert!(bi(7).pow(1) == bi(7));
        assert!(bi(7).pow(2) == bi(49));
        assert!(bi(7).pow(3) == bi(343));
        Ok(())
    });
}

#[test]
fn shl_moves_bits_across_32_bit_word_boundaries_for_positive_negative_and_zero_values() {
    rt::testing::check(|| {
        assert!(bu(1).shl(0) == bu(1));
        assert!(bu(1).shl(1) == bu(2));
        assert!(bu(1).shl(31) == bu(1u64 << 31));
        assert!(bu(1).shl(32) == bu(1u64 << 32));
        assert!(bu(1).shl(33) == bu(1u64 << 33));
        assert!(bu(1).shl(63) == bu(1u64 << 63));
        assert!(bu(1).shl(64) == two_pow(64));
        assert!(bu(1).shl(100) == two_pow(100));
        assert!(bu(12_345).shl(64) == bu(12_345).mul(&two_pow(64)));
        assert!(bi(-1).shl(1) == bi(-2));
        assert!(bi(-3).shl(5) == bi(-96));
        assert!(bi(-1).shl(64) == two_pow(64).neg());
        assert!(two_pow(64).neg().shl(32) == two_pow(96).neg());
        assert!(rt::BigInt::zero().shl(1_000).is_zero());
        assert!(bu(u64::MAX).shl(32) == two_pow(96).sub(&two_pow(32)));
        Ok(())
    });
}

#[test]
fn shr_floors_negative_values_arithmetically_at_every_shift_width() {
    rt::testing::check(|| {
        assert!(rt::BigInt::zero().shr(10) == rt::BigInt::zero());
        assert!(bu(7).shr(1) == bu(3));
        assert!(bi(-1).shr(0) == bi(-1));
        assert!(bi(-1).shr(1) == bi(-1));
        assert!(bi(-1).shr(100) == bi(-1));
        assert!(bi(-8).shr(1) == bi(-4));
        assert!(bi(-7).shr(1) == bi(-4));
        assert!(two_pow(64).neg().shr(64) == bi(-1));
        assert!(two_pow(64).add(&bu(1)).neg().shr(64) == bi(-2));
        assert!(bu(u64::MAX).shl(64).shr(64) == bu(u64::MAX));
        assert!(two_pow(100).sub(&bu(1)).shr(64) == two_pow(36).sub(&bu(1)));
        assert!(bu(1).shr(100).is_zero());
        assert!(bi(-3).shr(64) == bi(-1));
        Ok(())
    });
}

#[test]
fn bit_not_is_two_s_complement_negation_minus_one_on_every_magnitude() {
    rt::testing::check(|| {
        let a: BigInt = bu(0);
        let b: BigInt = bu(u64::MAX);
        let c: BigInt = two_pow(100).add(&bu(7));
        let d: BigInt = bi(i64::MIN);
        let e: BigInt = two_pow(200).neg().sub(&bu(3));
        assert!(rt::BigInt::zero().bit_not() == bi(-1));
        assert!(bi(-1).bit_not() == rt::BigInt::zero());
        assert!(bu(1).bit_not() == bi(-2));
        assert!(bi(-2).bit_not() == bu(1));
        assert!(bu(255).bit_not() == bi(-256));
        assert!(bi(-256).bit_not() == bu(255));
        assert!(a.bit_not() == a.add(&bu(1)).neg());
        assert!(b.bit_not() == b.add(&bu(1)).neg());
        assert!(c.bit_not() == c.add(&bu(1)).neg());
        assert!(d.bit_not() == d.add(&bu(1)).neg());
        assert!(e.bit_not() == e.add(&bu(1)).neg());
        assert!(a.bit_not().bit_not() == a);
        assert!(b.bit_not().bit_not() == b);
        assert!(c.bit_not().bit_not() == c);
        assert!(d.bit_not().bit_not() == d);
        assert!(e.bit_not().bit_not() == e);
        Ok(())
    });
}

#[test]
fn bit_and_bit_or_and_bit_xor_satisfy_de_morgan_and_match_i64_exactly() {
    rt::testing::check(|| {
        let a: BigInt = dec("123456789012345678901234567890")?;
        let b: BigInt = dec("987654321098765432109876543210")?;
        let na: BigInt = a.neg();
        let nb: BigInt = b.neg();
        assert!(a.bit_and(&b) == b.bit_and(&a));
        assert!(a.bit_or(&b) == b.bit_or(&a));
        assert!(a.bit_xor(&b) == b.bit_xor(&a));
        assert!(a.bit_xor(&a).is_zero());
        assert!(a.bit_and(&a) == a && a.bit_or(&a) == a);
        assert!(a.bit_and(&b).bit_or(&b) == b);
        assert!(a.bit_or(&b).bit_and(&b) == b);
        assert!(a.bit_xor(&b).bit_xor(&a) == b);
        assert!(a.bit_not().bit_and(&b.bit_not()) == a.bit_or(&b).bit_not());
        assert!(a.bit_not().bit_or(&b.bit_not()) == a.bit_and(&b).bit_not());
        assert!(na.bit_and(&nb).bit_not() == na.bit_not().bit_or(&nb.bit_not()));
        assert!(na.bit_or(&nb).bit_not() == na.bit_not().bit_and(&nb.bit_not()));
        assert!(a.bit_and(&nb).bit_not() == a.bit_not().bit_or(&nb.bit_not()));
        assert!(na.bit_or(&b).bit_not() == na.bit_not().bit_and(&b.bit_not()));
        assert!(bi(-1).bit_and(&bi(255)) == bi(255));
        assert!(bi(-2).bit_and(&bi(255)) == bi(254));
        assert!(bi(-1).bit_or(&bi(255)) == bi(-1));
        assert!(bi(-2).bit_xor(&bi(1)) == bi(-1));
        let vals: [i64; 8] = [
            0,
            1,
            -1,
            255,
            -256,
            i64::MAX,
            i64::MIN,
            0x0123_4567_89ab_cdef,
        ];
        let mut checked: u64 = 0;
        for i in 0..vals.len() as u64 {
            for j in 0..vals.len() as u64 {
                let x: i64 = vals[i as usize];
                let y: i64 = vals[j as usize];
                assert_eq!(bi(x).bit_and(&bi(y)).to_i64_wrapping(), (x & y));
                assert_eq!(bi(x).bit_or(&bi(y)).to_i64_wrapping(), (x | y));
                assert_eq!(bi(x).bit_xor(&bi(y)).to_i64_wrapping(), (x ^ y));
                assert_eq!(bi(x).bit_not().to_i64_wrapping(), !x);
                checked += 1;
            }
        }
        assert_eq!(checked, 64);
        Ok(())
    });
}

#[test]
fn eq_ord_hash_show_default_and_clone_agree_across_construction_paths() {
    rt::testing::check(|| {
        let a: BigInt = dec("123456789012345678901234567890")?;
        let b: BigInt = a.add(&bu(0));
        assert!(a == b);
        assert!(dec("-0")? == rt::BigInt::zero());
        assert!(bi(255) == bu(255));
        assert!(bi(-255) != bu(255));
        assert_eq!(Hash::hash(&bi(255)), Hash::hash(&bu(255)));
        assert_eq!(Hash::hash(&dec("-0")?), Hash::hash(&rt::BigInt::zero()));
        assert_eq!(Hash::hash(&bi(255).add(&bi(0))), Hash::hash(&bi(255)));
        assert_eq!(Hash::hash(&bi(1000).sub(&bi(1))), Hash::hash(&bi(999)));
        assert_eq!(
            Hash::hash(&two_pow(128).sub(&bu(1))),
            Hash::hash(&dec("340282366920938463463374607431768211455")?)
        );
        let big_neg: BigInt = a.neg().mul(&two_pow(200));
        let imin: BigInt = bi(i64::MIN);
        let mone: BigInt = bi(-1);
        let zero: BigInt = rt::BigInt::zero();
        let one: BigInt = bi(1);
        let umax: BigInt = bu(u64::MAX);
        let big_pos: BigInt = a.mul(&a);
        assert!(matches!(big_neg.cmp(&imin), Ordering::Less));
        assert!(matches!(imin.cmp(&mone), Ordering::Less));
        assert!(matches!(mone.cmp(&zero), Ordering::Less));
        assert!(matches!(zero.cmp(&one), Ordering::Less));
        assert!(matches!(one.cmp(&umax), Ordering::Less));
        assert!(matches!(umax.cmp(&big_pos), Ordering::Less));
        assert!(matches!(big_neg.cmp(&big_pos), Ordering::Less));
        assert!(matches!(a.cmp(&a), Ordering::Equal));
        assert!(matches!(big_pos.cmp(&umax), Ordering::Greater));
        assert_eq!(&*shown(&zero), "0");
        assert_eq!(&*shown(&mone), "-1");
        assert_eq!(&*shown(&umax), "18446744073709551615");
        assert_eq!(&*shown(&a), &*a.to_str());
        assert_eq!(&*shown(&a.neg()), &*a.neg().to_str());
        let d: BigInt = Default::default();
        assert!(d.is_zero());
        assert!(d == zero);
        let c: BigInt = a.clone();
        assert!(c == a);
        assert_eq!(Hash::hash(&c), Hash::hash(&a));
        let n: BigInt = a.neg();
        let nc: BigInt = n.clone();
        assert!(nc == n && nc.is_neg());
        Ok(())
    });
}

// The four edges of f64's largest finite exponent. `f64.MAX` is 2^1024 - 2^971, whose significand
// is fifty-three ones (odd), so the exact halfway value 2^1024 - 2^970 ties *up* to infinity instead
// of down to MAX: the tie is one unit wide at bit 970 and anything below it still lands on MAX.
#[test]
fn to_f64_resolves_the_f64_max_cliff_and_ties_the_halfway_value_up_to_infinity() {
    rt::testing::check(|| {
        let max_bits: u64 = 0x7fef_ffff_ffff_ffff;
        let max_value: f64 = f64::from_bits(max_bits);
        let top: BigInt = two_pow(1024).sub(&two_pow(971));
        assert!(top.to_f64() == max_value && top.to_f64().to_bits() == max_bits);
        assert!(top.add(&bu(1)).to_f64() == max_value);
        assert!(top.add(&two_pow(970)).sub(&bu(1)).to_f64() == max_value);
        assert!(top.add(&two_pow(969)).to_f64() == max_value);
        assert!(top.add(&two_pow(970)).to_f64() == f64::INFINITY);
        assert!(top.add(&two_pow(970)).add(&bu(1)).to_f64() == f64::INFINITY);
        assert!(two_pow(1024).sub(&two_pow(970)).to_f64() == f64::INFINITY);
        assert!(two_pow(1024).sub(&two_pow(970)).sub(&bu(1)).to_f64() == max_value);
        assert!(two_pow(1024).sub(&bu(1)).to_f64() == f64::INFINITY);
        assert!(top.neg().to_f64() == -max_value);
        assert!(top.add(&bu(1)).neg().to_f64() == -max_value);
        assert!(top.add(&two_pow(970)).sub(&bu(1)).neg().to_f64() == -max_value);
        assert!(top.add(&two_pow(969)).neg().to_f64() == -max_value);
        assert!(top.add(&two_pow(970)).neg().to_f64() == f64::NEG_INFINITY);
        assert!(top.add(&two_pow(970)).add(&bu(1)).neg().to_f64() == f64::NEG_INFINITY);
        assert!(two_pow(1024).sub(&two_pow(970)).neg().to_f64() == f64::NEG_INFINITY);
        assert!(two_pow(1024).sub(&two_pow(970)).sub(&bu(1)).neg().to_f64() == -max_value);
        assert!(two_pow(1024).sub(&bu(1)).neg().to_f64() == f64::NEG_INFINITY);
        assert!(top.to_f64() < f64::INFINITY && max_value.to_bits() == max_bits);
        Ok(())
    });
}

// Divisors of the form 2^k + 1 are three limbs whose top word is 2^(31 - shift), so these four cover
// the D1/D8 normalization shift at 0, 1, 15 and 31. `2 * v - 1` makes D3 estimate one too high,
// which only D6's addback repairs; `v * 2^32 - 1` pushes the estimate to exactly the base.
#[test]
fn knuth_d_addback_and_qhat_overflow_hold_at_every_normalization_shift() {
    rt::testing::check(|| {
        let lens: [u64; 4] = [96, 95, 81, 65];
        let shifts: [u64; 4] = [0, 1, 15, 31];
        let mut checked: u64 = 0;
        for i in 0..lens.len() as u64 {
            let shift: u64 = shifts[i as usize];
            let v: BigInt = two_pow(lens[i as usize] - 1).add(&bu(1));
            assert_eq!(v.bit_len(), lens[i as usize]);
            assert_eq!(v.shr(64).to_u64_wrapping(), (1u64 << (31 - shift)));
            let addback_dividend: BigInt = v.mul(&bu(2)).sub(&bu(1));
            let (q, r) = addback_dividend.div_rem(&v)?;
            assert!(q == bu(1));
            assert!(r == v.sub(&bu(1)));
            assert!(q.mul(&v).add(&r) == addback_dividend);
            let base_dividend: BigInt = v.mul(&two_pow(32)).sub(&bu(1));
            let (qb, rb) = base_dividend.div_rem(&v)?;
            assert!(qb == bu(4_294_967_295));
            assert!(rb == v.sub(&bu(1)));
            assert!(qb.mul(&v).add(&rb) == base_dividend);
            let (qn, rn) = addback_dividend.neg().div_rem(&v)?;
            assert!(qn == bi(-1) && rn == v.sub(&bu(1)).neg());
            let (qs, rs) = addback_dividend.div_rem(&v.neg())?;
            assert!(qs == bi(-1) && rs == v.sub(&bu(1)));
            checked += 4;
        }
        assert_eq!(checked, 16);
        // D8 unnormalizes through a non-zero shift, so keep low remainder bits that survive it.
        let w: BigInt = two_pow(80).add(&bu(1));
        let quot: BigInt = bu(12_345);
        let rem: BigInt = two_pow(80).sub(&two_pow(33)).add(&bu(7));
        let u: BigInt = quot.mul(&w).add(&rem);
        let (qu, ru) = u.div_rem(&w)?;
        assert!(qu == quot);
        assert!(ru == rem);
        assert!(qu.mul(&w).add(&ru) == u);
        Ok(())
    });
}

// -2^128 and -2^64 are five- and three-limb two's-complement values whose low words are all zero,
// so every pass sign-extends the shorter operand and carries the negation across empty limbs.
#[test]
fn two_s_complement_bitwise_ops_sign_extend_mismatched_limb_widths() {
    rt::testing::check(|| {
        let neg128: BigInt = two_pow(128).neg();
        let neg64: BigInt = two_pow(64).neg();
        let max128: BigInt = two_pow(128).sub(&bu(1));
        let excess: BigInt = two_pow(128).add(&bu(1)).neg();
        assert!(neg128.bit_and(&max128).is_zero());
        assert!(neg128.bit_or(&max128) == bi(-1));
        assert!(neg128.bit_xor(&max128) == bi(-1));
        assert!(neg64.bit_and(&max128) == two_pow(128).sub(&two_pow(64)));
        assert!(neg64.bit_or(&max128) == bi(-1));
        assert!(neg64.bit_xor(&max128) == two_pow(128).sub(&two_pow(64)).add(&bu(1)).neg());
        assert!(neg64.bit_and(&neg128) == neg128);
        assert!(neg64.bit_or(&neg128) == neg64);
        assert!(neg64.bit_xor(&neg128) == two_pow(128).sub(&two_pow(64)));
        assert!(bu(1).bit_and(&neg128).is_zero());
        assert!(bu(1).bit_or(&neg128) == max128.neg());
        assert!(bu(1).bit_xor(&neg128) == max128.neg());
        assert!(neg64.bit_and(&two_pow(64).sub(&bu(1))).is_zero());
        assert!(neg64.bit_or(&two_pow(64).sub(&bu(1))) == bi(-1));
        assert!(neg64.bit_not() == two_pow(64).sub(&bu(1)));
        assert!(neg128.bit_not() == max128);
        assert!(excess.bit_not() == two_pow(128));
        assert!(excess.bit_and(&max128) == max128);
        assert!(excess.bit_or(&bu(1)) == excess);
        assert!(neg128.bit_and(&bu(u64::MAX)).is_zero());
        assert!(neg128.bit_or(&bu(u64::MAX)) == two_pow(128).sub(&two_pow(64)).add(&bu(1)).neg());
        let vals: Vec<BigInt> = vec![rt::BigInt::zero(), bu(1), bi(-1), neg64, max128, neg128];
        let mut checked: u64 = 0;
        for i in 0..vals.len() as u64 {
            for j in 0..vals.len() as u64 {
                let a: BigInt = vals[i as usize].clone();
                let b: BigInt = vals[j as usize].clone();
                assert!(a.bit_and(&b) == b.bit_and(&a));
                assert!(a.bit_or(&b) == b.bit_or(&a));
                assert!(a.bit_xor(&b) == b.bit_xor(&a));
                assert!(a.bit_xor(&a).is_zero());
                assert!(a.bit_and(&a) == a && a.bit_or(&a) == a);
                assert!(a.bit_and(&b).bit_or(&b) == b);
                assert!(a.bit_or(&b).bit_and(&b) == b);
                assert!(a.bit_xor(&b).bit_xor(&a) == b);
                assert!(a.bit_not().bit_not() == a);
                assert!(a.bit_not() == a.add(&bu(1)).neg());
                assert!(a.bit_and(&b).bit_not() == a.bit_not().bit_or(&b.bit_not()));
                assert!(a.bit_or(&b).bit_not() == a.bit_not().bit_and(&b.bit_not()));
                checked += 1;
            }
        }
        assert_eq!(checked, 36);
        Ok(())
    });
}

// `shr` is floor division by 2^bits: the fold `x >> b == (x >> (b - 1)) >> 1` holds at every width,
// and past the magnitude's bit length a positive value collapses to 0 while a negative stops at -1.
#[test]
fn shr_floors_a_signed_value_at_zero_word_and_multi_word_widths() {
    rt::testing::check(|| {
        let vals: Vec<BigInt> = vec![
            rt::BigInt::zero(),
            bu(1),
            bu(2),
            bi(-1),
            bi(-2),
            two_pow(128),
            two_pow(128).neg(),
            two_pow(128).add(&bu(1)).neg(),
            two_pow(128).sub(&bu(1)).neg(),
        ];
        let widths: [u64; 9] = [0, 31, 32, 33, 63, 64, 65, 256, 10_000];
        let mut checked: u64 = 0;
        for i in 0..vals.len() as u64 {
            let x: BigInt = vals[i as usize].clone();
            let mut folded: BigInt = x.clone();
            assert!(x.shr(0) == x);
            let mut step: u64 = 0;
            while step < 260 {
                step += 1;
                folded = folded.shr(1);
                assert!(folded == x.shr(step));
                checked += 1;
            }
        }
        assert_eq!(checked, 2_340);
        let mut wide: u64 = 0;
        for i in 0..widths.len() as u64 {
            let b: u64 = widths[i as usize];
            let one_shift: BigInt = if b == 0 { bu(1) } else { rt::BigInt::zero() };
            assert!(bi(-1).shr(b) == bi(-1));
            assert!(bu(1).shr(b) == one_shift);
            assert!(rt::BigInt::zero().shr(b).is_zero());
            if b < 128 {
                assert!(two_pow(128).shr(b) == two_pow(128 - b));
                assert!(two_pow(128).neg().shr(b) == two_pow(128 - b).neg());
                assert!(
                    two_pow(128).add(&bu(1)).neg().shr(b) == two_pow(128 - b).add(&bu(1)).neg()
                );
            } else {
                assert!(two_pow(128).shr(b).is_zero());
                assert!(two_pow(128).neg().shr(b) == bi(-1));
                assert!(two_pow(128).add(&bu(1)).neg().shr(b) == bi(-1));
            }
            let floor_low: BigInt = if b == 0 {
                two_pow(128).sub(&bu(1)).neg()
            } else if b < 128 {
                two_pow(128 - b).neg()
            } else {
                bi(-1)
            };
            assert!(two_pow(128).sub(&bu(1)).neg().shr(b) == floor_low);
            wide += 7;
        }
        assert_eq!(wide, 63);
        Ok(())
    });
}

// 2 and 3 share the seven-bit h2 control tag the SwissTable probe matches first (both 41), so a hit
// on either key has to fall through to `Eq`; the rest prove that a key rebuilt by `add`, `mul` or
// `parse` lands on the entry its value names, including -0.
#[test]
fn bigint_keys_collide_replace_and_resolve_inside_std_map() {
    rt::testing::check(|| {
        let mut m: Map<BigInt, u64> = rt::Map::new();
        m.insert(bi(2), 20);
        m.insert(bi(3), 30);
        assert_eq!(m.len(), 2);
        assert!(m.get(&bi(2)).unwrap_or(0) == 20 && m.get(&bi(3)).unwrap_or(0) == 30);
        assert!(m.contains(&bi(2)) && m.contains(&bi(3)) && !m.contains(&bi(4)));
        let keys: Vec<BigInt> = m.keys();
        let first: BigInt = keys[0].clone();
        let second: BigInt = keys[1].clone();
        assert!(keys.len() == 2 && first == bi(2) && second == bi(3));
        m.insert(bi(1).add(&bi(1)), 21);
        assert_eq!(m.len(), 2);
        assert!(m.get(&bi(2)).unwrap_or(0) == 21 && m.get(&bi(3)).unwrap_or(0) == 30);
        let zero: BigInt = rt::BigInt::zero();
        m.insert(zero.clone(), 7);
        assert_eq!(m.get(&zero.clone()).unwrap_or(0), 7);
        m.insert(dec("-0")?, 8);
        m.insert(dec("+000")?, 9);
        assert!(m.len() == 3 && m.get(&zero.clone()).unwrap_or(0) == 9);
        let ordered: Vec<BigInt> = m.keys();
        let third: BigInt = ordered[2].clone();
        assert!(third == zero);
        let max128: BigInt = two_pow(128).sub(&bu(1));
        let via_mul: BigInt = two_pow(64).sub(&bu(1)).mul(&two_pow(64).add(&bu(1)));
        let via_parse: BigInt = dec("340282366920938463463374607431768211455")?;
        assert!(via_mul == max128 && via_parse == max128);
        m.insert(via_mul.clone(), 128);
        assert_eq!(m.get(&max128.clone()).unwrap_or(0), 128);
        m.insert(via_parse, 129);
        assert!(m.len() == 4 && m.get(&max128.clone()).unwrap_or(0) == 129);
        m.insert(max128.neg(), 130);
        m.insert(max128.neg().sub(&bu(1)), 131);
        assert_eq!(m.len(), 6);
        assert_eq!(m.get(&max128.neg()).unwrap_or(0), 130);
        assert_eq!(m.get(&max128.neg().sub(&bu(1))).unwrap_or(0), 131);
        assert_eq!(m.get(&max128.clone()).unwrap_or(0), 129);
        assert!(!m.contains(&two_pow(128)));
        let mut grown: u64 = 0;
        while grown < 64 {
            m.insert(two_pow(64).add(&bu(grown)), grown);
            grown += 1;
        }
        assert_eq!(m.len(), 70);
        let mut found: u64 = 0;
        while found < 64 {
            assert_eq!(m.get(&two_pow(64).add(&bu(found))).unwrap_or(0), found);
            found += 1;
        }
        assert_eq!(m.get(&two_pow(64).add(&bu(0))).unwrap_or(99), 0);
        assert!(!m.contains(&two_pow(64).add(&bu(64))));
        assert_eq!(m.keys().len() as u64, 70);
        Ok(())
    });
}

// Each radix prints and parses in chunks of its largest power that fits a u32, so values one below
// and exactly at radix^chunk are where a dropped leading or padded middle chunk would show up.
#[test]
fn to_str_radix_and_parse_cross_each_radix_s_u32_chunk_boundary() {
    rt::testing::check(|| {
        assert_eq!(two_pow(31).sub(&bu(1)).to_str_radix(2).len() as u64, 31);
        assert_eq!(two_pow(31).to_str_radix(2).len() as u64, 32);
        assert_eq!(two_pow(62).to_str_radix(2).len() as u64, 63);
        assert_eq!(bi(3).pow(20).sub(&bu(1)).to_str_radix(3).len() as u64, 20);
        assert_eq!(bi(3).pow(20).to_str_radix(3).len() as u64, 21);
        assert_eq!(bu(1_073_741_823).to_str_radix(8).len() as u64, 10);
        assert_eq!(bu(1_073_741_824).to_str_radix(8).len() as u64, 11);
        assert_eq!(bu(999_999_999).to_str_radix(10).len() as u64, 9);
        assert_eq!(bu(1_000_000_000).to_str_radix(10).len() as u64, 10);
        assert_eq!(
            bu(999_999_999_999_999_999).to_str_radix(10).len() as u64,
            18
        );
        assert_eq!(
            bu(1_000_000_000_000_000_000).to_str_radix(10).len() as u64,
            19
        );
        assert_eq!(bu(268_435_455).to_str_radix(16).len() as u64, 7);
        assert_eq!(bu(268_435_456).to_str_radix(16).len() as u64, 8);
        assert_eq!(bu(2_176_782_335).to_str_radix(36).len() as u64, 6);
        assert_eq!(bu(2_176_782_336).to_str_radix(36).len() as u64, 7);
        let boundaries: Vec<BigInt> = vec![
            two_pow(31),
            two_pow(31).sub(&bu(1)),
            two_pow(62),
            bu(1_073_741_823),
            bu(1_073_741_824),
            bu(999_999_999),
            bu(1_000_000_000),
            bu(999_999_999_999_999_999),
            bu(1_000_000_000_000_000_000),
            bu(268_435_455),
            bu(268_435_456),
            bu(2_176_782_335),
            bu(2_176_782_336),
        ];
        let radices: [u32; 6] = [2, 3, 8, 10, 16, 36];
        let mut checked: u64 = 0;
        for i in 0..radices.len() as u64 {
            for j in 0..boundaries.len() as u64 {
                let target: BigInt = boundaries[j as usize].clone();
                let text: Str = target.to_str_radix(radices[i as usize]);
                assert!(rt::BigInt::parse_radix(&text, radices[i as usize])? == target);
                assert!(
                    rt::BigInt::parse_radix(&rt::text(&[&"000", &text]), radices[i as usize])?
                        == target
                );
                assert_eq!(
                    Hash::hash(&rt::BigInt::parse_radix(&text, radices[i as usize])?),
                    Hash::hash(&target)
                );
                checked += 1;
            }
        }
        assert_eq!(checked, 78);
        Ok(())
    });
}

// Chunked parsing flushes every chunk_len-th digit, but `Malformed { at }` still reports the
// absolute byte index into the original string, leading zeros included.
#[test]
fn parse_reports_an_absolute_byte_offset_inside_every_chunked_digit_run() {
    rt::testing::check(|| {
        assert_eq!(parse_err_at("1234567890x"), 10);
        assert_eq!(parse_err_at("123456789012345678x"), 18);
        assert_eq!(parse_err_at("0000000000000000000x"), 19);
        assert_eq!(parse_err_at("0x00000000000g"), 13);
        assert_eq!(parse_err_at("-0000000000000001x"), 17);
        assert_eq!(parse_err_at("-0x0000000000000000030x"), 22);
        assert_eq!(parse_radix_err_at("0000000000000000000012", 2), 21);
        assert!(dec("000000000000000000000000000000000123456789")? == bu(123_456_789));
        assert!(rt::BigInt::parse_radix("000000000000000000000000000000000000000z", 36)? == bu(35));
        assert!(rt::BigInt::parse_radix("-0000", 10)?.is_zero());
        Ok(())
    });
}

// 2^255 + 2^128 + 12345 is eight limbs with empty words between its low and high parts, so a chunk
// that drops a zero limb in either direction shows up as a short, shifted or misparsed string.
#[test]
fn every_radix_two_through_thirty_six_round_trips_a_256_bit_value_with_empty_limbs() {
    rt::testing::check(|| {
        let x: BigInt = two_pow(255).add(&two_pow(128)).add(&bu(12_345));
        assert_eq!(x.bit_len(), 256);
        assert_eq!(
            &*x.to_str_radix(16),
            "8000000000000000000000000000000100000000000000000000000000003039"
        );
        assert_eq!(x.to_str_radix(2).len() as u64, 256);
        assert_eq!(
            &*x.to_str_radix(10),
            "57896044618658097711785492504343953926975274699741220483192166611388333043769"
        );
        assert_eq!(&*bu(255).to_str_radix(16), "ff");
        assert_eq!(&*bu(1_295).to_str_radix(36), "zz");
        let mut radix: u32 = 2;
        let mut checked: u64 = 0;
        while radix <= 36 {
            let text: Str = x.to_str_radix(radix);
            let neg_text: Str = x.neg().to_str_radix(radix);
            assert!(rt::BigInt::parse_radix(&text, radix)? == x);
            assert!(rt::BigInt::parse_radix(&neg_text, radix)? == x.neg());
            assert!(rt::BigInt::parse_radix(&rt::text(&[&"000", &text]), radix)? == x);
            assert!(text.as_bytes()[0] != b'0');
            assert_eq!(neg_text.as_bytes()[0], b'-');
            checked += 2;
            radix += 1;
        }
        assert_eq!(checked, 70);
        Ok(())
    });
}

#[test]
fn shl_and_shr_with_zero_shift_return_equal_canonical_values_without_mutating_sign() {
    rt::testing::check(|| {
        let vals: Vec<BigInt> = vec![
            rt::BigInt::zero(),
            bi(1),
            bi(-1),
            bi(i64::MIN),
            bu(u64::MAX),
            two_pow(128).neg(),
            dec("9876543210987654321098765432109876543210")?,
        ];
        let mut count: u64 = 0;
        for i in 0..vals.len() as u64 {
            let v: BigInt = vals[i as usize].clone();
            assert!(v.shl(0) == v);
            assert!(v.shr(0) == v);
            assert!(v.shl(0).is_neg() == v.is_neg());
            assert!(v.shr(0).is_neg() == v.is_neg());
            count += 1;
        }
        assert!(rt::BigInt::zero().shl(u64::MAX).is_zero());
        assert!(rt::BigInt::zero().shr(u64::MAX).is_zero());
        assert_eq!(count, 7);
        Ok(())
    });
}

#[test]
fn pow_handles_trivial_extreme_exponents_under_max_limbs_contract_and_shl_handles_word_aligned_shifts()
 {
    rt::testing::check(|| {
        assert!(rt::BigInt::zero().pow(0) == bi(1));
        assert!(rt::BigInt::zero().pow(u32::MAX).is_zero());
        assert!(bi(1).pow(u32::MAX) == bi(1));
        assert!(bi(-1).pow(u32::MAX) == bi(-1));
        assert!(bi(-1).pow(u32::MAX - 1) == bi(1));
        assert!(bi(2).pow(100) == two_pow(100));
        assert!(bi(-2).pow(100) == two_pow(100));
        assert!(bi(-2).pow(99) == two_pow(99).neg());
        // Word-aligned shl (bits % 32 == 0) allocates exact limbs without spill and preserves value.
        let v: BigInt = bu(u64::MAX);
        assert!(v.shl(32).shr(32) == v);
        assert!(v.shl(64).shr(64) == v);
        assert!(v.neg().shl(96).shr(96) == v.neg());
        Ok(())
    });
}

#[test]
fn single_limb_rem_matches_div_rem_across_signs_edge_divisors_and_reciprocal_limb_widths() {
    rt::testing::check(|| {
        let zero: BigInt = rt::BigInt::zero();
        let divs: Vec<u64> = vec![1, 2, 10, 0x8000_0000, 0xffff_ffff];
        let sparse_hi: BigInt = two_pow(160)
            .add(&two_pow(96).sub(&two_pow(64)))
            .add(&bu(0xffff_ffff));
        let mids: Vec<BigInt> = vec![
            zero.clone(),
            bu(1),
            bu(9),
            two_pow(32).sub(&bu(1)),
            two_pow(64),
            two_pow(96).sub(&bu(1)),
            two_pow(128),
            two_pow(128).sub(&bu(1)),
            sparse_hi,
            pseudo(17, 3),
            pseudo(42, 4),
            pseudo(99, 6),
        ];
        let mut checked: u64 = 0;
        for di in 0..divs.len() as u64 {
            let d_pos: BigInt = bu(divs[di as usize]);
            let d_neg: BigInt = d_pos.neg();
            let mut cases: Vec<BigInt> = vec![
                d_pos.clone(),
                d_pos.sub(&bu(1)),
                d_pos.add(&bu(1)),
                d_pos.mul(&pseudo(7 + di, 5)),
                d_pos
                    .mul(&pseudo(31 + di, 2))
                    .add(&bu(divs[di as usize] - 1)),
            ];
            for mi in 0..mids.len() as u64 {
                cases.push(mids[mi as usize].clone());
            }
            for ci in 0..cases.len() as u64 {
                let a_pos: BigInt = cases[ci as usize].clone();
                let a_neg: BigInt = a_pos.neg();
                let pairs: Vec<(BigInt, BigInt)> = vec![
                    (a_pos.clone(), d_pos.clone()),
                    (a_neg.clone(), d_pos.clone()),
                    (a_pos, d_neg.clone()),
                    (a_neg, d_neg.clone()),
                ];
                for pi in 0..pairs.len() as u64 {
                    let (a, b) = pairs[pi as usize].clone();
                    assert!(div_holds(&a, &b)?);
                    let (q, r_dr) = a.div_rem(&b)?;
                    let r_only: BigInt = a.rem(&b)?;
                    assert!(r_only == r_dr);
                    assert!(q.mul(&b).add(&r_only) == a);
                    if r_only.is_zero() {
                        assert!(r_only == zero && !r_only.is_neg());
                    }
                    checked += 1;
                }
            }
        }
        assert_eq!(checked, 340);
        Ok(())
    });
}

#[test]
fn pow_matches_repeated_multiplication_across_exponent_bit_patterns_and_multi_limb_bases() {
    rt::testing::check(|| {
        assert!(bi(0).pow(0) == rt::BigInt::one());
        assert!(bi(0).pow(5) == rt::BigInt::zero());
        assert!(bi(1).pow(99) == rt::BigInt::one());
        assert!(bi(-1).pow(2) == rt::BigInt::one());
        assert!(bi(-1).pow(3) == bi(-1));
        let exps: Vec<u32> = vec![0, 1, 2, 3, 5, 16, 17, 0x15, 0x1f, 63, 64];
        let bases: Vec<BigInt> = vec![
            bi(2),
            bi(-2),
            bi(3),
            bi(-3),
            two_pow(32).add(&bu(5)),
            two_pow(32).add(&bu(5)).neg(),
            two_pow(64).add(&bu(3)),
            pseudo(13, 3).neg(),
        ];
        let mut checked: u64 = 0;
        for bi_idx in 0..bases.len() as u64 {
            let base: BigInt = bases[bi_idx as usize].clone();
            let mut cur_exp: u32 = 0;
            let mut expected: BigInt = rt::BigInt::one();
            for ei in 0..exps.len() as u64 {
                let target: u32 = exps[ei as usize];
                while cur_exp < target {
                    expected = expected.mul(&base);
                    cur_exp += 1;
                }
                let got: BigInt = base.pow(target);
                assert!(got == expected);
                if target == 1 {
                    assert!(got.is_neg() == base.is_neg());
                }
                checked += 1;
            }
        }
        assert_eq!(checked, 88);
        Ok(())
    });
}

pub fn zero_ops_zero_alloc(u: u64, i: i64, neg_one: &BigInt) -> (bool, u64) {
    let _budget = AllocBudget::new(0);
    let z0: BigInt = rt::BigInt::zero();
    let zu: BigInt = rt::BigInt::from_u64(u);
    let zi: BigInt = rt::BigInt::from_i64(i);
    let zd: BigInt = Default::default();
    let zn: BigInt = neg_one.bit_not();
    let ok: bool = z0.is_zero()
        && !z0.is_neg()
        && !z0.is_pos()
        && zu.is_zero()
        && !zu.is_neg()
        && !zu.is_pos()
        && zi.is_zero()
        && !zi.is_neg()
        && !zi.is_pos()
        && zd.is_zero()
        && !zd.is_neg()
        && !zd.is_pos()
        && zn.is_zero()
        && !zn.is_neg()
        && !zn.is_pos()
        && zu == z0
        && zn == z0;
    let bits: u64 = z0.bit_len() + zu.bit_len() + zi.bit_len() + zd.bit_len() + zn.bit_len();
    (ok, bits)
}

pub fn bit_not_one_alloc(x: &BigInt, expected: &BigInt) -> bool {
    let _budget = AllocBudget::new(1);
    x.bit_not() == *expected
}

#[test]
fn zero_constructors_predicates_and_bit_not_1_perform_zero_heap_allocations() {
    rt::testing::check(|| {
        let neg_one: BigInt = bi(-1);
        let (ok, bits) = zero_ops_zero_alloc(0, 0, &neg_one);
        assert!(ok && bits == 0);
        Ok(())
    });
}

#[test]
fn bit_not_handles_carry_borrow_limb_count_changes_and_stays_within_one_heap_allocation() {
    rt::testing::check(|| {
        let p32: BigInt = two_pow(32);
        let p64: BigInt = two_pow(64);
        let p96: BigInt = two_pow(96);
        let p32_m1: BigInt = bu(u32::MAX as u64);
        let p64_m1: BigInt = bu(u64::MAX);
        let p96_m1: BigInt = p96.sub(&bu(1));
        let partial_hi: BigInt = p32.mul(&bu(6));
        let partial_lo: BigInt = partial_hi.sub(&bu(1));
        let partial_wide_hi: BigInt = p96.mul(&bu(4));
        let partial_wide_lo: BigInt = partial_wide_hi.sub(&bu(1));
        let p32_p1: BigInt = p32.add(&bu(1));
        let p96_p1: BigInt = p96.add(&bu(1));
        assert!(bit_not_one_alloc(&rt::BigInt::zero(), &bi(-1)));
        assert!(bit_not_one_alloc(&bu(1), &bi(-2)));
        assert!(bit_not_one_alloc(&bi(-2), &bu(1)));
        assert!(bit_not_one_alloc(&p32_m1, &p32.neg()));
        assert!(bit_not_one_alloc(&p32.neg(), &p32_m1));
        assert!(bit_not_one_alloc(&p64_m1, &p64.neg()));
        assert!(bit_not_one_alloc(&p64.neg(), &p64_m1));
        assert!(bit_not_one_alloc(&p96_m1, &p96.neg()));
        assert!(bit_not_one_alloc(&p96.neg(), &p96_m1));
        assert!(bit_not_one_alloc(&partial_lo, &partial_hi.neg()));
        assert!(bit_not_one_alloc(&partial_hi.neg(), &partial_lo));
        assert!(bit_not_one_alloc(&partial_wide_lo, &partial_wide_hi.neg()));
        assert!(bit_not_one_alloc(&partial_wide_hi.neg(), &partial_wide_lo));
        assert!(bit_not_one_alloc(&p32_p1.neg(), &p32));
        assert!(bit_not_one_alloc(&p96_p1.neg(), &p96));
        assert!(bit_not_one_alloc(&p32, &p32_p1.neg()));
        assert!(bit_not_one_alloc(&p96, &p96_p1.neg()));
        Ok(())
    });
}

#[test]
fn bigint_div_rem_single_limb_quotient_fast_path_handles_add_back_shifts_0_30_and_boundary_quotients()
 {
    rt::testing::check(|| {
        let base32: BigInt = rt::BigInt::from_u64(0x1_0000_0000);
        let one: BigInt = rt::BigInt::from_u64(1);
        let max32: BigInt = rt::BigInt::from_u64(0xffff_ffff);
        // 1. an == n == 3 exact add-back: b = [0xffff_ffff, 0, 1], a = [0, 0, 2] => qhat=2, true q=1.
        let b3: BigInt = base32.mul(&base32).add(&max32);
        let a3: BigInt = base32.mul(&base32).mul(&rt::BigInt::from_u64(2));
        let (q3, r3) = a3.div_rem(&b3.clone())?;
        assert!(q3 == one && r3 == a3.sub(&b3));
        // 2. an == n + 1 across leading-zero shifts sh in {0, 1, 15, 30} (30 is the max reachable shift
        // because 0 < a[n] < b[n - 1] requires b[n - 1] >= 2) plus sh == 31 (exercises an == n), n in {2, 3, 4}.
        for &sh in [0u64, 1u64, 15u64, 30u64, 31u64].iter() {
            let top_limb: u64 = 0x8000_0000u64 >> sh;
            for &n in [2u64, 3u64, 4u64].iter() {
                let mut b: BigInt = rt::BigInt::from_u64(top_limb);
                for _ in 1u64..n {
                    b = b.mul(&base32);
                }
                let b_hi: BigInt = b.add(&max32);
                for &qv in [
                    1u64,
                    2u64,
                    9u64,
                    10u64,
                    0x10000u64,
                    0x7fff_ffffu64,
                    0xffff_fffeu64,
                ]
                .iter()
                {
                    let qb: BigInt = rt::BigInt::from_u64(qv);
                    let rem_in: BigInt = rt::BigInt::from_u64(qv ^ 0x55aa_1234);
                    let a: BigInt = qb.mul(&b_hi.clone()).add(&rem_in.clone());
                    let (q, r) = a.div_rem(&b_hi.clone())?;
                    assert!(q == qb && r == rem_in);
                    assert!(a.rem(&b_hi.clone())? == rem_in);
                }
                // Add-back when sh == 0 and n >= 3 (a = 2 * b_hi - 1, an == n).
                let a_eq: BigInt = b_hi.mul(&rt::BigInt::from_u64(2)).sub(&one);
                let (qe, re) = a_eq.div_rem(&b_hi.clone())?;
                assert!(qe == one && re == b_hi.sub(&one));
            }
        }
        // 3. Max reachable shift (sh == 30, b = 2 * BASE^2) with maximum single-limb quotient BASE - 1 and zero remainder.
        let b30: BigInt = rt::BigInt::from_u64(2).mul(&base32).mul(&base32);
        let a30: BigInt = max32.mul(&b30.clone());
        let (q30, r30) = a30.div_rem(&b30)?;
        assert!(q30 == max32 && r30 == rt::BigInt::zero());
        // 4. Two-step estimator decrement (an == n + 1, sh == 0): b = [BASE-1, BASE-2, BASE/2], a = (BASE/2 - 1) * BASE^3.
        let bd: BigInt = rt::BigInt::from_u64(0x8000_0000)
            .mul(&base32)
            .add(&rt::BigInt::from_u64(0xffff_fffe))
            .mul(&base32)
            .add(&max32);
        let ad: BigInt = rt::BigInt::from_u64(0x7fff_ffff)
            .mul(&base32)
            .mul(&base32)
            .mul(&base32);
        let (qd, rd) = ad.div_rem(&bd.clone())?;
        assert!(qd == rt::BigInt::from_u64(0xffff_fffc) && qd.mul(&bd).add(&rd) == ad);
        // 5. Exact an == n + 1 add-back at sh == 0 (vn2 == 0, low limb == BASE - 1, a_lo == 0 => q0 = BASE - 1,
        // true q = BASE - 2 after borrow add-back), plus a matching sh == 15 near-max quotient check.
        let ba0: BigInt = rt::BigInt::from_u64(0x8000_0000)
            .mul(&base32)
            .mul(&base32)
            .add(&max32);
        let aa0: BigInt = rt::BigInt::from_u64(0x7fff_ffff)
            .mul(&base32)
            .add(&rt::BigInt::from_u64(0x8000_0000))
            .mul(&base32)
            .mul(&base32);
        let (qa0, ra0) = aa0.div_rem(&ba0.clone())?;
        assert!(qa0 == rt::BigInt::from_u64(0xffff_fffe) && qa0.mul(&ba0).add(&ra0) == aa0);
        let ba15: BigInt = rt::BigInt::from_u64(0x0001_0000)
            .mul(&base32)
            .mul(&base32)
            .add(&max32);
        let aa15: BigInt = rt::BigInt::from_u64(0x0000_ffff)
            .mul(&base32)
            .add(&rt::BigInt::from_u64(0x4000_0000))
            .mul(&base32)
            .mul(&base32);
        let (qa15, ra15) = aa15.div_rem(&ba15.clone())?;
        assert!(qa15.mul(&ba15.clone()).add(&ra15.clone()) == aa15 && ra15 < ba15);
        // 6. u64-paired carry/borrow corners (odd n = 5 and even n = 4) with qhat = 3:
        // bc has pair 0 = 2^64 - 1 and pair 1 = 0x5555_5555_5555_5555 (3 * pair 1 = u64.MAX, p.hi = 0).
        // - ac1 = 3 * bc: pair 0 borrow = 2, pair 1 p.lo + 2 wraps (c0 = 1, sub_lo = 1 == av).
        // - ac2 = 3 * bc - 1: at/bt yields qhat = 3 before add-back; pair 0 underflows (borrow = 3),
        //   pair 1 wraps (c0 = 1, sub_lo = 2 > av = 1), exercising simultaneous c0 == 1 and av < sub_lo.
        let b64: BigInt = base32.mul(&base32);
        let bc_lo: BigInt = rt::BigInt::from_u64(0xffff_ffff_ffff_ffff);
        let bc_hi: BigInt = rt::BigInt::from_u64(0x5555_5555_5555_5555);
        let bc4: BigInt = bc_hi.mul(&b64).add(&bc_lo);
        let bc5: BigInt = one.mul(&b64).mul(&b64).add(&bc4);
        let three: BigInt = rt::BigInt::from_u64(3);
        for bc in [bc5, bc4].iter() {
            let ac1: BigInt = bc.mul(&three);
            let (qc1, rc1) = ac1.div_rem(bc)?;
            assert!(qc1 == three && rc1 == rt::BigInt::zero());
            let ac2: BigInt = ac1.sub(&one);
            let (qc2, rc2) = ac2.div_rem(bc)?;
            assert!(qc2 == rt::BigInt::from_u64(2) && rc2 == bc.sub(&one));
        }
        Ok(())
    });
}

#[test]
fn bigint_mul_single_limb_u64_paired_fast_path_covers_odd_even_lengths_max_carry_and_signs() {
    rt::testing::check(|| {
        let base32: BigInt = rt::BigInt::from_u64(0x1_0000_0000);
        let one: BigInt = rt::BigInt::from_u64(1);
        let max32: BigInt = rt::BigInt::from_u64(0xffff_ffff);
        // All-ones (BASE^n - 1) for n in 1..=6 (both odd & even limb counts): (BASE^n - 1) * (BASE - 1) = BASE^(n+1) - BASE^n - BASE + 1
        let mut pow: BigInt = rt::BigInt::from_u64(0x1_0000_0000);
        for _n in 1u64..7 {
            let all1: BigInt = pow.sub(&one);
            let want: BigInt = pow.mul(&base32).sub(&pow).sub(&base32).add(&one);
            assert!(all1.mul(&max32) == want);
            assert!(max32.mul(&all1) == want);
            assert!(all1.mul(&one) == all1);
            assert!(one.mul(&all1) == all1);
            // Negative signs
            let neg_all1: BigInt = all1.neg();
            let neg_m: BigInt = max32.neg();
            assert!(neg_all1.mul(&max32) == want.neg());
            assert!(all1.mul(&neg_m) == want.neg());
            assert!(neg_all1.mul(&neg_m) == want);
            pow = pow.mul(&base32);
        }
        // Check an == 1, bn == 1 max product
        assert!(max32.mul(&max32) == rt::BigInt::from_u64(0xffff_fffe_0000_0001));
        // Force c0 == 1 in add_carry(p.lo, carry, 0): 0x5555555555555555_ffffffffffffffff * 3
        //   pair 0: 0xffffffffffffffff * 3 = 0x2_fffffffffffffffd (carry = 2)
        //   pair 1: 0x5555555555555555 * 3 = 0x0_ffffffffffffffff; p.lo + 2 wraps with c0 = 1 -> 0x1_0000000000000001
        let b64: BigInt = base32.mul(&base32);
        let c_in: BigInt = rt::BigInt::from_u64(0x5555_5555_5555_5555)
            .mul(&b64)
            .add(&rt::BigInt::from_u64(0xffff_ffff_ffff_ffff));
        let c_want: BigInt = b64
            .mul(&b64)
            .add(&b64)
            .add(&rt::BigInt::from_u64(0xffff_ffff_ffff_fffd));
        let three: BigInt = rt::BigInt::from_u64(3);
        assert!(c_in.mul(&three) == c_want && three.mul(&c_in) == c_want);
        // Zero operand never yields negative zero
        let z: BigInt = rt::BigInt::zero();
        assert!(z.mul(&max32) == z && z.mul(&max32.neg()) == z && max32.neg().mul(&z) == z);
        Ok(())
    });
}

#[test]
fn bigint_div_rem_multi_limb_div_rem_norm_u64_paired_loop_covers_even_odd_divisors_borrow_corners_and_rem()
 {
    rt::testing::check(|| {
        let base32: BigInt = rt::BigInt::from_u64(0x1_0000_0000);
        let b64: BigInt = base32.mul(&base32);
        let one: BigInt = rt::BigInt::from_u64(1);
        let zero: BigInt = rt::BigInt::zero();
        let max32: BigInt = rt::BigInt::from_u64(0xffff_ffff);
        // 1. Multi-limb normalized (sh == 0) & unnormalized (sh == 1, 15, 31) divisors across even (4) and odd (5) limb counts
        //    with a 3-limb quotient q = 3 * BASE^2 + u32.MAX * BASE + 3 (exact and a - 1 remainder, plus .rem).
        let q_multi: BigInt = rt::BigInt::from_u64(3)
            .mul(&b64)
            .add(&max32.mul(&base32))
            .add(&rt::BigInt::from_u64(3));
        let lo64: BigInt = rt::BigInt::from_u64(0xffff_ffff_ffff_ffff);
        let mid64: BigInt = rt::BigInt::from_u64(0x5555_5555_5555_5555);
        let b4_norm: BigInt = rt::BigInt::from_u64(0xd555_5555_5555_5555)
            .mul(&b64)
            .add(&lo64);
        let b4_un: BigInt = mid64.mul(&b64).add(&lo64);
        let b5_norm: BigInt = rt::BigInt::from_u64(0x8000_0000)
            .mul(&b64)
            .mul(&b64)
            .add(&b4_un);
        let b5_sh15: BigInt = rt::BigInt::from_u64(0x0001_0000)
            .mul(&b64)
            .mul(&b64)
            .add(&b4_un);
        let b5_sh31: BigInt = one.mul(&b64).mul(&b64).add(&b4_un);
        for b in [b4_norm, b4_un, b5_norm, b5_sh15, b5_sh31].iter() {
            let a_exact: BigInt = q_multi.mul(b);
            let (qe, re) = a_exact.div_rem(b)?;
            assert!(qe == q_multi && re == zero && a_exact.rem(b)? == zero);
            let a_minus: BigInt = a_exact.sub(&one);
            let (qm, rm) = a_minus.div_rem(b)?;
            let r_want: BigInt = b.sub(&one);
            assert!(qm == q_multi.sub(&one) && rm == r_want && a_minus.rem(b)? == r_want);
        }
        // 2. Multi-limb division with top divisor limb vn1 = BASE / 2 and high trailing low limb.
        let bk: BigInt = rt::BigInt::from_u64(0x8000_0000).mul(&b64).add(&max32);
        let ak: BigInt = rt::BigInt::from_u64(0x8000_0000)
            .mul(&b64)
            .mul(&b64)
            .mul(&base32);
        let (qk, rk) = ak.div_rem(&bk)?;
        assert!(qk.mul(&bk).add(&rk) == ak && rk >= zero && rk < bk);
        Ok(())
    });
}

#[test]
fn bigint_add_and_sub_u64_paired_magnitude_loops_cover_parity_carry_chains_and_borrow_corners() {
    rt::testing::check(|| {
        let zero: BigInt = rt::BigInt::zero();
        let one: BigInt = rt::BigInt::from_u64(1);
        let base32: BigInt = rt::BigInt::from_u64(0x1_0000_0000);
        let max32: BigInt = rt::BigInt::from_u64(0xffff_ffff);
        let max64: BigInt = rt::BigInt::from_u64(0xffff_ffff_ffff_ffff);
        let b64: BigInt = base32.mul(&base32);
        let b96: BigInt = b64.mul(&base32);
        let b128: BigInt = b64.mul(&b64);
        let b160: BigInt = b128.mul(&base32);
        let b192: BigInt = b128.mul(&b64);
        let b224: BigInt = b192.mul(&base32);
        // Full carry chain across 1..7 limbs (2^32..2^224, both operand orders) and round-trip subtraction.
        let pows: [BigInt; 7] = [
            base32.clone(),
            b64.clone(),
            b96.clone(),
            b128.clone(),
            b160.clone(),
            b192.clone(),
            b224.clone(),
        ];
        for p in pows.iter() {
            let all_ones: BigInt = p.sub(&one);
            assert!(all_ones.add(&one) == *p);
            assert!(one.add(&all_ones) == *p);
            assert!(p.sub(&all_ones) == one);
            assert!(all_ones.sub(&all_ones) == zero);
            let doubled: BigInt = all_ones.add(&all_ones);
            assert!(doubled.sub(&all_ones) == all_ones);
        }
        // Even shorter operand (2 limbs) + odd longer operand (3 limbs) with carry running through the
        // final odd tail limb at index 2 into a new top limb at index 3.
        let even2_max: BigInt = b64.sub(&one);
        let odd3_max: BigInt = b96.sub(&one);
        let eo_sum: BigInt = even2_max.add(&odd3_max);
        assert!(eo_sum == odd3_max.add(&even2_max));
        assert!(eo_sum.sub(&even2_max) == odd3_max);
        assert!(eo_sum.sub(&odd3_max) == even2_max);
        // Odd shorter operand (3 limbs) with even/odd longer operands (4, 5, 6, 7 limbs): scalar tail at
        // index 3 for 4 limbs, and unaligned u64 pair at index 3 for 5..7 limbs.
        let odd5_max: BigInt = b160.sub(&one);
        let hi_pows: [BigInt; 4] = [b128, b160, b192.clone(), b224];
        for hi_pow in hi_pows.iter() {
            let hi_max: BigInt = hi_pow.sub(&one);
            let s1: BigInt = odd3_max.add(&hi_max);
            let s2: BigInt = hi_max.add(&odd3_max);
            assert!(s1 == s2);
            assert!(s1.sub(&odd3_max) == hi_max);
            assert!(s1.sub(&hi_max) == odd3_max);
            assert!(hi_pow.sub(&odd3_max).add(&odd3_max) == *hi_pow);
            // c0 == 1 corner: bv == u64.MAX in limbs [2..4] with incoming borrow 1 from limbs [0..2].
            let a_big: BigInt = hi_pow.mul(&base32).add(&max32);
            let b_mid: BigInt = max64.mul(&b64).add(&max64);
            let diff: BigInt = a_big.sub(&b_mid);
            assert!(diff.add(&b_mid) == a_big);
        }
        assert!(odd5_max.add(&odd3_max).sub(&odd3_max) == odd5_max);
        assert!(odd3_max.add(&odd5_max).sub(&odd5_max) == odd3_max);
        // Mixed signs and zero identity.
        assert!(zero.add(&odd5_max) == odd5_max && odd5_max.add(&zero) == odd5_max);
        assert!(odd5_max.sub(&zero) == odd5_max && zero.sub(&odd5_max) == odd5_max.neg());
        assert!(b192.neg().add(&odd3_max) == b192.sub(&odd3_max).neg());
        assert!(odd3_max.add(&b192.neg()) == b192.sub(&odd3_max).neg());
        Ok(())
    });
}

#[test]
fn bigint_single_limb_div_rem_and_rem_gm_path_covers_threshold_parity_all_shift_edges_and_radix_36()
{
    rt::testing::check(|| {
        let one: BigInt = rt::BigInt::from_u64(1);
        let zero: BigInt = rt::BigInt::zero();
        let base32: BigInt = rt::BigInt::from_u64(0x1_0000_0000);
        let b15: BigInt = base32.pow(15);
        let b16: BigInt = b15.mul(&base32);
        let b17: BigInt = b16.mul(&base32);
        let b32: BigInt = b16.mul(&b16);
        let b33: BigInt = b32.mul(&base32);
        // Exact 15-, 16-, 17-, 32-, and 33-limb all-ones dividends (2^32k - 1), plus a 20-limb mixed value.
        let mixed20: BigInt = b16
            .mul(&rt::BigInt::from_u64(0x8000_0001_1234_5678))
            .mul(&base32)
            .mul(&base32)
            .add(&rt::BigInt::from_u64(0xfedc_ba98_7654_3210));
        let dividends: [BigInt; 6] = [
            b15.sub(&one),
            b16.sub(&one),
            b17.sub(&one),
            b32.sub(&one),
            b33.sub(&one),
            mixed20,
        ];
        // Divisors spanning d = 1, sh = 62 (d = 2, 3), powers of two, and sh = 33/32 (0x7fff_ffff..0xffff_ffff).
        let divs: [u64; 10] = [
            1,
            2,
            3,
            4,
            7,
            1_000_000_007,
            0x7fff_ffff,
            0x8000_0000,
            0x8000_0001,
            0xffff_ffff,
        ];
        for a in dividends.iter() {
            for &dv in divs.iter() {
                let d: BigInt = rt::BigInt::from_u64(dv);
                let (q, r) = a.div_rem(&d)?;
                assert!(q.mul(&d).add(&r) == *a && r >= zero && r < d);
                assert!(a.rem(&d)? == r);
                // Exact multiple and (multiple - 1) checks for maximum remainder d - 1.
                if dv >= 2 {
                    let exact: BigInt = a.mul(&d);
                    let (qe, re) = exact.div_rem(&d)?;
                    assert!(qe == *a && re == zero && exact.rem(&d)? == zero);
                    let minus1: BigInt = exact.sub(&one);
                    let (qm, rm) = minus1.div_rem(&d)?;
                    let r_want: BigInt = d.sub(&one);
                    assert!(qm == a.sub(&one) && rm == r_want && minus1.rem(&d)? == r_want);
                }
            }
            // Negative dividend reconstructs and matches `.rem`.
            let neg_a: BigInt = a.neg();
            let d7: BigInt = rt::BigInt::from_u64(0x8000_0001);
            let (qn, rn) = neg_a.div_rem(&d7)?;
            assert!(qn.mul(&d7).add(&rn) == neg_a && neg_a.rem(&d7)? == rn);
        }
        // Round-trip non-power-of-two radix-36 formatting (which calls bigint_div_small repeatedly).
        let r36_in: BigInt = b33.sub(&rt::BigInt::from_u64(0xdead_beef_cafe_babe));
        assert!(rt::BigInt::parse_radix(&r36_in.to_str_radix(36), 36)? == r36_in);
        Ok(())
    });
}

#[test]
fn bigint_shl_shr_and_non_negative_bitwise_ops_u64_paired_loops_cover_parity_word_offsets_and_tails()
 {
    rt::testing::check(|| {
        let one: BigInt = rt::BigInt::from_u64(1);
        let zero: BigInt = rt::BigInt::zero();
        let base32: BigInt = rt::BigInt::from_u64(0x1_0000_0000);
        let b96: BigInt = base32.pow(3);
        let b160: BigInt = base32.pow(5);
        let b192: BigInt = base32.pow(6);
        let b224: BigInt = base32.pow(7);
        // Shifts across 1, 2, 3, 5, 6, 7 limbs with r = 0, 1, 13, 31 and even/odd word offsets (0, 1, 2, 3).
        let vals: [BigInt; 6] = [
            rt::BigInt::from_u64(0x89ab_cdef),
            rt::BigInt::from_u64(0xfedc_ba98_7654_3211),
            b96.sub(&rt::BigInt::from_u64(0x1234_5678)),
            b160.sub(&rt::BigInt::from_u64(0x3333_7777)),
            b192.sub(&rt::BigInt::from_u64(0x55aa_11ee)),
            b224.sub(&one),
        ];
        let shifts: [u64; 9] = [0, 1, 13, 31, 32, 33, 63, 65, 96];
        for v in vals.iter() {
            for &sh in shifts.iter() {
                let shifted: BigInt = v.shl(sh);
                assert!(shifted.shr(sh) == *v);
                // Compare against multiplication by 2^sh for exact bit positions.
                let p2: BigInt = rt::BigInt::from_u64(2).pow(sh as u32);
                assert!(shifted == v.mul(&p2));
                assert!(shifted.shr(sh + 1) == v.shr(1));
            }
            // Negative floor right shift preserves `lost` rounding across odd/even word offsets.
            let nv: BigInt = v.neg();
            assert!(nv.shr(1) == v.add(&one).shr(1).neg());
            assert!(
                nv.shr(33)
                    == v.add(&base32.mul(&rt::BigInt::from_u64(2)).sub(&one))
                        .shr(33)
                        .neg()
            );
            assert!(v.shr(512) == zero && nv.shr(512) == one.neg());
        }
        // Non-negative bitwise identities across unequal odd/even limb counts (3 vs 5, 3 vs 6, 3 vs 7, both orders).
        let odd3: BigInt = b96.sub(&rt::BigInt::from_u64(0x0f0f_f0f0_1357_9bdf));
        let his: [BigInt; 4] = [
            zero.clone(),
            b160.sub(&rt::BigInt::from_u64(0x2468_ace0)),
            b192.sub(&one),
            b224.sub(&rt::BigInt::from_u64(0x7777_3333)),
        ];
        for hi in his.iter() {
            let a_and: BigInt = odd3.bit_and(hi);
            let a_or: BigInt = odd3.bit_or(hi);
            let a_xor: BigInt = odd3.bit_xor(hi);
            assert!(
                a_and == hi.bit_and(&odd3)
                    && a_or == hi.bit_or(&odd3)
                    && a_xor == hi.bit_xor(&odd3)
            );
            // Fundamental arithmetic identity for non-negative integers: a + b == (a & b) + (a | b) == 2*(a & b) + (a ^ b).
            let sum: BigInt = odd3.add(hi);
            assert!(a_and.add(&a_or) == sum);
            assert!(a_and.add(&a_and).add(&a_xor) == sum);
            assert!(a_xor.bit_xor(&odd3) == *hi && a_xor.bit_xor(hi) == odd3);
        }
        // Even-length shorter operand (2 limbs) entering Or/Xor tail at an even limb index.
        let even2: BigInt = rt::BigInt::from_u64(0xdead_beef_cafe_babe);
        let e_hi: BigInt = b224.sub(&rt::BigInt::from_u64(0x1122_3344));
        assert!(even2.bit_and(&e_hi).add(&even2.bit_or(&e_hi)) == even2.add(&e_hi));
        assert!(
            even2.bit_xor(&e_hi).bit_xor(&even2) == e_hi
                && e_hi.bit_or(&even2) == even2.bit_or(&e_hi)
        );
        // Cancellation to zero and odd-limb self-ops.
        assert!(
            odd3.bit_xor(&odd3) == zero
                && odd3.bit_and(&zero) == zero
                && odd3.bit_or(&zero) == odd3
        );
        Ok(())
    });
}

#[test]
fn bigint_to_str_and_power_of_two_to_str_radix_23_byte_sso_paths_cover_boundaries_and_0_allocs() {
    rt::testing::check(|| {
        let one: BigInt = rt::BigInt::from_u64(1);
        let ten: BigInt = rt::BigInt::from_u64(10);
        let u32max: BigInt = rt::BigInt::from_u64(0xffff_ffff);
        let u64max: BigInt = rt::BigInt::from_u64(0xffff_ffff_ffff_ffff);
        let p22: BigInt = ten.pow(21).add(&one);
        let p23: BigInt = ten.pow(23).sub(&one);
        let p24: BigInt = ten.pow(23);
        let hex23: BigInt = rt::BigInt::from_u64(16).pow(23).sub(&one);
        let hex24: BigInt = rt::BigInt::from_u64(16).pow(23);
        let bin23: BigInt = rt::BigInt::from_u64(0x7f_ffff);
        let bin24: BigInt = rt::BigInt::from_u64(0xff_ffff);
        assert_eq!(&*rt::BigInt::zero().to_str(), "0");
        assert!(one.to_str() == "1" && one.neg().to_str() == "-1");
        assert!(u32max.to_str() == "4294967295" && u32max.neg().to_str() == "-4294967295");
        assert!(
            u64max.to_str() == "18446744073709551615"
                && u64max.neg().to_str() == "-18446744073709551615"
        );
        // Asymmetric two-limb value verifies load_u64_at little-endian limb ordering.
        assert_eq!(
            &*rt::BigInt::from_u64(0x0000_0001_0000_0002).to_str(),
            "4294967298"
        );
        assert_eq!(&*p22.neg().to_str(), "-1000000000000000000001");
        assert_eq!(&*p23.to_str(), "99999999999999999999999");
        assert_eq!(&*p24.to_str(), "100000000000000000000000");
        assert_eq!(&*p23.neg().to_str(), "-99999999999999999999999");
        assert_eq!(&*hex23.to_str_radix(16), "fffffffffffffffffffffff");
        assert_eq!(&*hex24.to_str_radix(16), "100000000000000000000000");
        assert_eq!(&*u64max.neg().to_str_radix(16), "-ffffffffffffffff");
        assert_eq!(&*bin23.to_str_radix(2), "11111111111111111111111");
        assert_eq!(&*bin24.to_str_radix(2), "111111111111111111111111");
        assert_eq!(&*u64max.to_str_radix(8), "1777777777777777777777");
        assert_eq!(&*u64max.neg().to_str_radix(8), "-1777777777777777777777");
        assert_eq!(&*u64max.to_str_radix(32), "fvvvvvvvvvvvv");
        // Precompute negated operands outside the thread-local heap_allocs() window.
        let u32_neg: BigInt = u32max.neg();
        let u64_neg: BigInt = u64max.neg();
        let a0: u64 = heap_allocs();
        let s1: Str = u32_neg.to_str();
        let s2: Str = u64_neg.to_str();
        let s3: Str = p23.to_str();
        let s4: Str = hex23.to_str_radix(16);
        let s5: Str = bin23.to_str_radix(2);
        let a1: u64 = heap_allocs();
        assert_eq!(a1, a0);
        // Re-check full contents after intervening calls to confirm SSO inline copy survived stack return.
        let _clobber: Str = p24.to_str();
        assert!(
            s1 == "-4294967295" && s2 == "-18446744073709551615" && s3 == "99999999999999999999999"
        );
        assert!(s4 == "fffffffffffffffffffffff" && s5 == "11111111111111111111111");
        Ok(())
    });
}

#[test]
fn bigint_parse_and_parse_radix_u64_paired_mul_add_loops_cover_even_odd_limbs_and_max_digit_carry()
{
    rt::testing::check(|| {
        let one: BigInt = rt::BigInt::from_u64(1);
        let ten: BigInt = rt::BigInt::from_u64(10);
        let base32: BigInt = rt::BigInt::from_u64(0x1_0000_0000);
        // Exercise nl and nl+1-limb magnitudes (nl in [1,2,3,4,5,16,17]) through both base-10 (big_mul_add_u64) and
        // non-power-of-two radices 3, 12, 36 (big_mul_add_u32), including all-ones and carry-out growth.
        let limbs_counts: [u32; 7] = [1, 2, 3, 4, 5, 16, 17];
        let radices: [u32; 4] = [3, 10, 12, 36];
        for &nl in limbs_counts.iter() {
            let hi: BigInt = base32.pow(nl);
            let all_ones: BigInt = hi.sub(&one);
            let mixed: BigInt = all_ones.sub(&rt::BigInt::from_u64(0x1234_5678));
            for &rx in radices.iter() {
                assert!(rt::BigInt::parse_radix(&all_ones.to_str_radix(rx), rx)? == all_ones);
                assert!(rt::BigInt::parse_radix(&hi.to_str_radix(rx), rx)? == hi);
                assert!(rt::BigInt::parse_radix(&mixed.neg().to_str_radix(rx), rx)? == mixed.neg());
            }
            assert!(rt::BigInt::parse(&all_ones.to_str())? == all_ones);
        }
        // 72 consecutive '9' digits (4 full 18-digit chunks -> 10^72 - 1) and 73 '9's (4 chunks + 1 tail digit).
        let n72: Str = rt::text::repeat("9", 72);
        let n73: Str = rt::text::repeat("9", 73);
        assert!(rt::BigInt::parse(&n72)? == ten.pow(72).sub(&one));
        assert!(rt::BigInt::parse(&n73)? == ten.pow(73).sub(&one));
        // 24 consecutive 'z' digits in radix 36 (4 full 6-digit chunks -> 36^24 - 1).
        let z24: Str = rt::text::repeat("z", 24);
        assert!(rt::BigInt::parse_radix(&z24, 36)? == rt::BigInt::from_u64(36).pow(24).sub(&one));
        Ok(())
    });
}

#[test]
fn bigint_eq_and_slices_eq_u32_8_limb_or_reduced_loop_covers_lengths_0_18_and_every_mismatch_limb()
{
    rt::testing::check(|| {
        let zero: BigInt = rt::BigInt::zero();
        let one: BigInt = rt::BigInt::from_u64(1);
        let base32: BigInt = rt::BigInt::from_u64(0x1_0000_0000);
        assert!(zero == zero && zero == zero.neg() && zero != one && one != zero);
        let mut nl: u32 = 1;
        while nl <= 18 {
            // Exact nl-limb value with nonzero top limb (2^(32*nl) - 1) and cloned equal copy.
            let a: BigInt = base32.pow(nl).sub(&one);
            let b: BigInt = a.clone();
            assert!(a == b && a.neg() == b.neg() && a != a.neg());
            // Flip bit 0 in every single limb k in 0..nl (covering limb 0, interior 8-limb lanes 0..7, tail, and top limb).
            let mut k: u64 = 0;
            while k < nl as u64 {
                let delta: BigInt = one.shl(k * 32);
                let c: BigInt = a.sub(&delta);
                assert!(a != c && c != a && a.neg() != c.neg());
                k += 1;
            }
            // Unequal limb count.
            assert!(a != a.add(&one));
            nl += 1;
        }
        // Exercise BigInt.mul squaring path (which calls slices_eq_u32) on 17-limb equal & 1-bit-different operands.
        let s17: BigInt = base32.pow(17).sub(&rt::BigInt::from_u64(0x12345));
        let s17_copy: BigInt = s17.clone();
        let s17_diff: BigInt = s17.sub(&one.shl(8 * 32));
        assert!(s17.mul(&s17) == s17.mul(&s17_copy));
        assert!(s17.mul(&s17_diff) != s17.mul(&s17));
        Ok(())
    });
}

#[test]
fn bigint_karatsuba_stack_scratch_matches_algebraic_identities_across_stack_heap_boundary() {
    rt::testing::check(|| {
        let one: BigInt = rt::BigInt::one();
        let two: BigInt = rt::BigInt::from_u64(2);
        let base32: BigInt = rt::BigInt::from_u64(0x1_0000_0000);
        // Cover schoolbook/Karatsuba edge (39..41), power-of-two, and exact KARATSUBA_STACK_STRIDE=132
        // boundary under `mid = ((n + 3) >> 1) & ~1` (n=258,260 -> mid=130, stride=131 stack; n=261 -> mid=132, stride=133 heap).
        let sizes: [u32; 11] = [39, 40, 41, 64, 128, 256, 258, 260, 261, 264, 512];
        for &nl in sizes.iter() {
            // All-ones (2^(32*nl) - 1) forces carry into limb `mid` so `sa_len == stride` hits full stack capacity.
            let a: BigInt = base32.pow(nl).sub(&one);
            let b: BigInt = a.sub(&one.shl(nl as u64 * 16));
            // Exact closed-form: (2^k - 1)^2 == 2^(2k) - 2^(k+1) + 1.
            let k: u64 = nl as u64 * 32;
            let sq_a: BigInt = a.mul(&a);
            let exp_sq: BigInt = one.shl(2 * k).sub(&one.shl(k + 1)).add(&one);
            assert!(sq_a == exp_sq);
            // Exact closed-form for distinct operands: (2^k - 1) * (2^k - 1 - 2^(k/2)) == sq_a - a * 2^(k/2).
            let prod: BigInt = a.mul(&b);
            assert!(prod == sq_a.sub(&a.shl(k / 2)));
            assert!(prod == b.mul(&a));
            // (a + b)^2 == a^2 + 2ab + b^2 via distinct-limb squaring + carry-out to nl + 1 limbs.
            let sum: BigInt = a.add(&b);
            assert!(sum.mul(&sum) == sq_a.add(&prod.mul(&two)).add(&b.mul(&b)));
        }
        // Asymmetric product hitting Karatsuba with carry-out: 260 x 140 limbs.
        let x: BigInt = base32.pow(260).sub(&one);
        let y: BigInt = base32.pow(140).sub(&rt::BigInt::from_u64(0x1234_5678));
        assert!(x.mul(&y) == y.shl(260 * 32).sub(&y));
        // Verify 256-limb mul and sqr (stride = 129 <= 132) perform only the single output Vec allocation.
        let p256: BigInt = base32.pow(256).sub(&one);
        let q256: BigInt = p256.sub(&one);
        let a0: u64 = heap_allocs();
        let _pm: BigInt = p256.mul(&q256);
        let a1: u64 = heap_allocs();
        let _ps: BigInt = p256.mul(&p256);
        let a2: u64 = heap_allocs();
        assert!(a1 - a0 == 1 && a2 - a1 == 1);
        Ok(())
    });
}

#[test]
fn bigint_div_skips_remainder_allocation_and_unshift_across_1q_borrow_adjust_and_128_limb_stack_boundaries()
 {
    rt::testing::check(|| {
        let one: BigInt = rt::BigInt::one();
        let base32: BigInt = rt::BigInt::from_u64(0x1_0000_0000);
        // 1q overestimate path (top_a < borrow -> qhat -= 1) for both even and odd n, an == n and an == n + 1.
        let ns: [u32; 5] = [2, 3, 4, 33, 128];
        for &nl in ns.iter() {
            let b: BigInt = base32
                .pow(nl - 1)
                .mul(&rt::BigInt::from_u64(3))
                .add(&rt::BigInt::from_u64(5));
            // an == n, qhat = 2 but 2*b exceeds a by 1 -> q = 1.
            let a_eq: BigInt = b.mul(&rt::BigInt::from_u64(2)).sub(&one);
            let (q1, r1) = a_eq.div_rem(&b)?;
            assert!(a_eq.div(&b)? == q1 && a_eq.rem(&b)? == r1 && q1 == one);
            // an == n + 1 with a[n] < b[n - 1], exact and off-by-one below q*b.
            let qk: BigInt = rt::BigInt::from_u64(0x8000_0005);
            let a_ex: BigInt = b.mul(&qk);
            assert!(a_ex.div(&b)? == qk && a_ex.rem(&b)? == rt::BigInt::zero());
            let a_hi: BigInt = a_ex.sub(&one);
            let (q2, r2) = a_hi.div_rem(&b)?;
            assert!(a_hi.div(&b)? == q2 && a_hi.rem(&b)? == r2 && q2 == qk.sub(&one));
            // Signed and |a| < |b| paths.
            assert!(a_eq.neg().div(&b)? == q1.neg());
            assert!(a_eq.div(&b.neg())? == q1.neg());
            assert!(a_eq.neg().div(&b.neg())? == q1);
            assert!(b.div(&a_eq.add(&one))? == rt::BigInt::zero());
        }
        // Single-limb divisor with nonzero remainder skips remainder Vec allocation when calling div.
        let big1: BigInt = base32.pow(10).add(&rt::BigInt::from_u64(7));
        let d7: BigInt = rt::BigInt::from_u64(9);
        let (qs, rs) = big1.div_rem(&d7)?;
        assert!(big1.div(&d7)? == qs && big1.rem(&d7)? == rs && rs.to_u64_checked()? != 0);
        // Multi-limb stack/heap boundary: an = 127 (stack u) vs 128 (heap u), n = 128 (stack v) vs 129 (heap v), shift == 0 and shift > 0.
        let an_list: [u32; 4] = [127, 128, 132, 260];
        let bn_list: [u32; 4] = [32, 33, 128, 129];
        for &an in an_list.iter() {
            for &bn in bn_list.iter() {
                if an >= bn + 2 {
                    let a: BigInt = base32.pow(an).sub(&rt::BigInt::from_u64(17));
                    let b0: BigInt = base32.pow(bn).sub(&one); // shift == 0
                    let b1: BigInt = b0.shr(7).add(&one); // shift == 6 > 0
                    let (q0, r0) = a.div_rem(&b0)?;
                    assert!(a.div(&b0)? == q0 && a.rem(&b0)? == r0);
                    let (q1, r1) = a.div_rem(&b1)?;
                    assert!(a.div(&b1)? == q1 && a.rem(&b1)? == r1);
                }
            }
        }
        // Zero extra scratch allocations: div returns only the 1 quotient Vec (and 0 allocs when |a| < |b|).
        let a127: BigInt = base32.pow(127).sub(&one);
        let b32s: BigInt = base32.pow(32).sub(&one).shr(5).add(&one); // shift > 0
        let a128: BigInt = base32.pow(128).sub(&one);
        let b128: BigInt = base32.pow(128).shr(3).add(&one);
        let x0: u64 = heap_allocs();
        let _q1q: BigInt = a128.div(&b128)?;
        let x1: u64 = heap_allocs();
        let _qm: BigInt = a127.div(&b32s)?;
        let x2: u64 = heap_allocs();
        let _q1l: BigInt = big1.div(&d7)?;
        let x3: u64 = heap_allocs();
        let _qz: BigInt = b32s.div(&a127)?;
        let x4: u64 = heap_allocs();
        assert!(x1 - x0 == 1 && x2 - x1 == 1 && x3 - x2 == 1 && x4 - x3 == 0);
        Ok(())
    });
}

#[test]
fn bigint_bit_not_in_place_carry_borrow_and_to_str_radix_16_swar_nibble_packing() {
    rt::testing::check(|| {
        let z: BigInt = rt::BigInt::zero();
        let one: BigInt = rt::BigInt::one();
        let m1: BigInt = one.neg();
        assert!(
            z.bit_not() == m1 && m1.bit_not() == z && one.bit_not() == rt::BigInt::from_i64(-2)
        );
        // Carry-out across all 0xFFFF_FFFF limbs and borrow shrink across -2^(32*k) for k in 1, 2, 4, 33.
        let ks: [u64; 4] = [32, 64, 128, 1056];
        for &bits in ks.iter() {
            let p2: BigInt = one.shl(bits);
            let all1: BigInt = p2.sub(&one);
            let np2: BigInt = p2.neg();
            assert!(all1.bit_not() == np2);
            assert!(np2.bit_not() == all1);
            assert!(all1.bit_not().bit_not() == all1);
            assert!(np2.bit_not().bit_not() == np2);
            // Original operands must remain unchanged (no aliasing with cloned limb Vec).
            assert!(all1.add(&one) == p2 && np2.add(&p2) == z);
            // Single-limb carry/borrow in limb 0 plus interior carry across an all-1 low limb.
            let mid: BigInt = p2.add(&rt::BigInt::from_u64(0x1234_5678));
            assert!(mid.bit_not() == mid.add(&one).neg());
            assert!(mid.neg().bit_not() == mid.sub(&one));
            let low1: BigInt = p2.add(&one.shl(32).sub(&one));
            assert!(low1.bit_not() == low1.add(&one).neg());
            assert!(low1.neg().bit_not() == low1.sub(&one));
        }
        // to_str_radix(16) SWAR path (total > 23 B): every top-limb nibble width 1..=8, all 16 hex digits,
        // embedded zero limbs, exact 23 B SSO vs 24 B heap boundary, and round-trip via parse_radix(16).
        let tops: [Str; 8] = [
            Str::from("1"),
            Str::from("2a"),
            Str::from("3bc"),
            Str::from("4def"),
            Str::from("50123"),
            Str::from("645678"),
            Str::from("79abcde"),
            Str::from("f0e1d2c3"),
        ];
        for tp in tops.iter() {
            let hex: Str = rt::text(&[&tp, &"0123456789abcdef00000000fedcba98"]);
            let v: BigInt = rt::BigInt::parse_radix(&hex, 16)?;
            assert_eq!(&*v.to_str_radix(16), &*hex);
            assert_eq!(&*v.neg().to_str_radix(16), &*rt::text(&[&"-", &hex]));
        }
        // Exact 23 B (22 digits + '-') vs 24 B (23 digits + '-', and 24 positive digits).
        let h22: Str = Str::from("123456789abcdef0123456");
        let h23: Str = Str::from("123456789abcdef01234567");
        let h24: Str = Str::from("123456789abcdef012345678");
        assert_eq!(
            &*rt::BigInt::parse_radix(&h22, 16)?.neg().to_str_radix(16),
            &*rt::text(&[&"-", &h22])
        );
        assert_eq!(
            &*rt::BigInt::parse_radix(&h23, 16)?.neg().to_str_radix(16),
            &*rt::text(&[&"-", &h23])
        );
        assert_eq!(&*rt::BigInt::parse_radix(&h23, 16)?.to_str_radix(16), &*h23);
        assert_eq!(&*rt::BigInt::parse_radix(&h24, 16)?.to_str_radix(16), &*h24);
        // Power of two crossing into 24+ digits (1 followed by 24 zeros = 2^96).
        assert_eq!(&*one.shl(96).to_str_radix(16), "1000000000000000000000000");
        assert!(
            z.to_str_radix(16) == "0"
                && rt::BigInt::from_u64(0xdead_beef).to_str_radix(16) == "deadbeef"
        );
        Ok(())
    });
}

#[test]
fn bigint_parse_radix_16_2_and_to_str_radix_2_swar_paths_remainders_and_exact_malformed_offsets() {
    rt::testing::check(|| {
        let z: BigInt = rt::BigInt::zero();
        // Zeros, signs, leading zeros, and empty/lone-sign rejection.
        assert!(rt::BigInt::parse_radix("0", 16)? == z);
        assert!(rt::BigInt::parse_radix("-0000000000", 16)? == z);
        assert!(rt::BigInt::parse_radix("+0000", 2)? == z);
        assert!(rt::BigInt::parse_radix("-000000000000000000000000000000000", 2)? == z);
        for &bad_emp in ["", "-", "+"].iter() {
            let e16: bool = match 'try_2: {
                let _ = match rt::BigInt::parse_radix(bad_emp, 16) {
                    Ok(v) => v,
                    Err(e) => break 'try_2 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Malformed { .. }) => true,
            };
            let e2: bool = match 'try_3: {
                let _ = match rt::BigInt::parse_radix(bad_emp, 2) {
                    Ok(v) => v,
                    Err(e) => break 'try_3 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Malformed { .. }) => true,
            };
            assert!(e16 && e2);
        }
        // Hex: all 8 top-limb remainders (1..=8), mixed upper/lower case, leading zeros, and negative.
        let h_tail: Str = Str::from("0123456789ABCDEFfedcba98");
        let h_tail_lo: Str = Str::from("0123456789abcdeffedcba98");
        let h_tops: [Str; 8] = [
            Str::from("1"),
            Str::from("aB"),
            Str::from("3Cd"),
            Str::from("4eF0"),
            Str::from("51234"),
            Str::from("656789"),
            Str::from("7aBcDeF"),
            Str::from("F0e1D2c3"),
        ];
        let h_tops_lo: [Str; 8] = [
            Str::from("1"),
            Str::from("ab"),
            Str::from("3cd"),
            Str::from("4ef0"),
            Str::from("51234"),
            Str::from("656789"),
            Str::from("7abcdef"),
            Str::from("f0e1d2c3"),
        ];
        for ti in 0u64..8 {
            let s_pos: Str = rt::text(&[&"000", &h_tops[ti as usize], &h_tail]);
            let v: BigInt = rt::BigInt::parse_radix(&s_pos, 16)?;
            assert_eq!(
                &*v.to_str_radix(16),
                &*rt::text(&[&h_tops_lo[ti as usize], &h_tail_lo])
            );
            assert!(rt::BigInt::parse_radix(&rt::text(&[&"-", &s_pos]), 16)? == v.neg());
        }
        // Hex: exact Malformed offset in leading-zero tail, rem prefix, every lane 0..7, and second 8-digit block.
        let h_bad0: u64 = match 'try_5: {
            let _ = match rt::BigInt::parse_radix("0x10", 16) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            Ok(999)
        } {
            Ok(v) => v,
            Err(Malformed { at }) => at,
        };
        assert_eq!(h_bad0, 1);
        let h_bad_rem: u64 = match 'try_6: {
            let _ = match rt::BigInt::parse_radix("-001g01234567", 16) {
                Ok(v) => v,
                Err(e) => break 'try_6 Err(e),
            };
            Ok(999)
        } {
            Ok(v) => v,
            Err(Malformed { at }) => at,
        };
        assert_eq!(h_bad_rem, 4);
        let h_bad_blk2: u64 = match 'try_7: {
            let _ = match rt::BigInt::parse_radix("0123456789abZdef", 16) {
                Ok(v) => v,
                Err(e) => break 'try_7 Err(e),
            };
            Ok(999)
        } {
            Ok(v) => v,
            Err(Malformed { at }) => at,
        };
        assert_eq!(h_bad_blk2, 12);
        let mut lane: u64 = 0;
        while lane < 8 {
            let mut s: Str = Str::from("+12");
            let mut j: u64 = 0;
            while j < 8 {
                s.push_str(if j == lane { "G" } else { "a" });
                j += 1;
            }
            s.push_str("01234567");
            let got: u64 = match 'try_10: {
                let _ = match rt::BigInt::parse_radix(&s, 16) {
                    Ok(v) => v,
                    Err(e) => break 'try_10 Err(e),
                };
                Ok(999)
            } {
                Ok(v) => v,
                Err(Malformed { at }) => at,
            };
            assert_eq!(got, 3 + lane);
            lane += 1;
        }
        // Binary: every top-limb remainder 1..=32, embedded zeros/ones bytes, negative, and 23/24-byte lengths.
        let b_body: Str = Str::from("10110010010011011111000000001111");
        let mut rlen: u64 = 1;
        while rlen <= 32 {
            let mut bs: Str = Str::from("1");
            let mut k: u64 = 1;
            while k < rlen {
                bs.push_str(if (k & 1) == 0 { "1" } else { "0" });
                k += 1;
            }
            bs.push_str(&b_body);
            let bv: BigInt = rt::BigInt::parse_radix(&rt::text(&[&"00", &bs]), 2)?;
            assert_eq!(&*bv.to_str_radix(2), &*bs);
            assert_eq!(&*bv.neg().to_str_radix(2), &*rt::text(&[&"-", &bs]));
            assert!(rt::BigInt::parse_radix(&rt::text(&[&"-", &bs]), 2)? == bv.neg());
            rlen += 1;
        }
        assert_eq!(
            &*rt::BigInt::parse_radix("10101010101010101010101", 2)?.to_str_radix(2),
            "10101010101010101010101"
        );
        assert_eq!(
            &*rt::BigInt::parse_radix("101010101010101010101010", 2)?.to_str_radix(2),
            "101010101010101010101010"
        );
        assert_eq!(
            &*rt::BigInt::one().shl(64).to_str_radix(2),
            "10000000000000000000000000000000000000000000000000000000000000000"
        );
        // Binary: exact Malformed offset in rem prefix, every lane 0..7, later SWAR word (b=3), and NUL/high-bit bytes.
        let b_bad_rem: u64 = match 'try_13: {
            let _ = match rt::BigInt::parse_radix("1/0", 2) {
                Ok(v) => v,
                Err(e) => break 'try_13 Err(e),
            };
            Ok(999)
        } {
            Ok(v) => v,
            Err(Malformed { at }) => at,
        };
        assert_eq!(b_bad_rem, 1);
        let b_bad_w3: u64 = match 'try_14: {
            let _ = match rt::BigInt::parse_radix("10101010010101011010101011101201", 2) {
                Ok(v) => v,
                Err(e) => break 'try_14 Err(e),
            };
            Ok(999)
        } {
            Ok(v) => v,
            Err(Malformed { at }) => at,
        };
        assert_eq!(b_bad_w3, 29);
        let b_bad_hi: u64 = match 'try_15: {
            let _ = match rt::BigInt::parse_radix("1010é010010101011010101011101001", 2) {
                Ok(v) => v,
                Err(e) => break 'try_15 Err(e),
            };
            Ok(999)
        } {
            Ok(v) => v,
            Err(Malformed { at }) => at,
        };
        assert_eq!(b_bad_hi, 4);
        let b_bad_nul: u64 = match 'try_16: {
            let _ = match rt::BigInt::parse_radix("10\001010010101011010101011101001", 2) {
                Ok(v) => v,
                Err(e) => break 'try_16 Err(e),
            };
            Ok(999)
        } {
            Ok(v) => v,
            Err(Malformed { at }) => at,
        };
        assert_eq!(b_bad_nul, 2);
        lane = 0;
        while lane < 8 {
            let mut s: Str = Str::from("1");
            let mut j: u64 = 0;
            while j < 8 {
                s.push_str(if j == lane { "2" } else { "1" });
                j += 1;
            }
            s.push_str("010101010101010101010101");
            let got: u64 = match 'try_19: {
                let _ = match rt::BigInt::parse_radix(&s, 2) {
                    Ok(v) => v,
                    Err(e) => break 'try_19 Err(e),
                };
                Ok(999)
            } {
                Ok(v) => v,
                Err(Malformed { at }) => at,
            };
            assert_eq!(got, 1 + lane);
            lane += 1;
        }
        Ok(())
    });
}

#[test]
fn bigint_single_pass_negative_bitwise_ops_and_swar_radix_10_parsing() {
    rt::testing::check(|| {
        let z: BigInt = rt::BigInt::zero();
        let one: BigInt = rt::BigInt::one();
        let p32: BigInt = one.shl(32);
        let p64: BigInt = one.shl(64);
        let all1_32: BigInt = p32.sub(&one);
        // Carry-out into limb `hi`: -(2^32 - 1) & -2 == -2^32, plus exact zero / power-of-two / asymmetric widths.
        let vals: Vec<BigInt> = vec![
            z.clone(),
            one.clone(),
            one.neg(),
            rt::BigInt::from_i64(-2),
            all1_32.neg(),
            p32.neg(),
            p64.neg(),
            p64.add(&rt::BigInt::from_u64(0x1234_5678_9abc_def0)).neg(),
            one.shl(160).sub(&rt::BigInt::from_u64(5)),
        ];
        assert!(all1_32.neg().bit_and(&rt::BigInt::from_i64(-2)) == p32.neg());
        assert!(
            z.bit_and(&p32.neg()) == z
                && z.bit_or(&p32.neg()) == p32.neg()
                && z.bit_xor(&p32.neg()) == p32.neg()
        );
        // Cross-check De Morgan and XOR identities across every signed pair (9 x 9 = 81 pairs).
        for i in 0u64..9 {
            for j in 0u64..9 {
                let ab_and: BigInt = vals[i as usize].bit_and(&vals[j as usize]);
                let ab_or: BigInt = vals[i as usize].bit_or(&vals[j as usize]);
                let ab_xor: BigInt = vals[i as usize].bit_xor(&vals[j as usize]);
                assert!(
                    ab_and == vals[j as usize].bit_and(&vals[i as usize])
                        && ab_or == vals[j as usize].bit_or(&vals[i as usize])
                        && ab_xor == vals[j as usize].bit_xor(&vals[i as usize])
                );
                assert!(
                    ab_and.bit_not()
                        == vals[i as usize]
                            .bit_not()
                            .bit_or(&vals[j as usize].bit_not())
                );
                assert!(
                    ab_or.bit_not()
                        == vals[i as usize]
                            .bit_not()
                            .bit_and(&vals[j as usize].bit_not())
                );
                assert!(ab_xor == ab_or.bit_and(&ab_and.bit_not()));
            }
        }
        // Single heap allocation for negative-result bitwise op (down from 4).
        let n1: BigInt = vals[7].clone();
        let n2: BigInt = p64.sub(&one).neg();
        let a0: u64 = heap_allocs();
        let _r: BigInt = n1.bit_and(&n2);
        let a1: u64 = heap_allocs();
        assert_eq!(a1 - a0, 1);
        // Decimal parse: dlen <= 18 (0, 1-limb, 2-limb, exact 18), 19..=36 (1-2 SWAR 16-digit chunks + tails),
        // and exact Malformed offset in dlen <= 18 and at every position 0..15 of a 16-digit SWAR chunk.
        assert!(rt::BigInt::parse_radix("000000000000000000", 10)? == z);
        assert_eq!(
            &*rt::BigInt::parse_radix("999999999999999999", 10)?.to_str(),
            "999999999999999999"
        );
        assert_eq!(
            &*rt::BigInt::parse_radix("-999999999999999999", 10)?.to_str(),
            "-999999999999999999"
        );
        assert_eq!(
            &*rt::BigInt::parse_radix("1000000000000000000", 10)?.to_str(),
            "1000000000000000000"
        );
        assert_eq!(
            &*rt::BigInt::parse_radix("-123456789012345678901234567890123456", 10)?.to_str(),
            "-123456789012345678901234567890123456"
        );
        let e_short: u64 = match 'try_3: {
            let _ = match rt::BigInt::parse_radix("-1234/6", 10) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            Ok(999)
        } {
            Ok(v) => v,
            Err(Malformed { at }) => at,
        };
        assert_eq!(e_short, 5);
        let e_c0: u64 = match 'try_4: {
            let _ = match rt::BigInt::parse_radix("123/5678901234567890", 10) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            Ok(999)
        } {
            Ok(v) => v,
            Err(Malformed { at }) => at,
        };
        assert_eq!(e_c0, 3);
        let e_hi: u64 = match 'try_5: {
            let _ = match rt::BigInt::parse_radix("123456789012345é7890", 10) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            Ok(999)
        } {
            Ok(v) => v,
            Err(Malformed { at }) => at,
        };
        assert_eq!(e_hi, 15);
        let e_slash: u64 = match 'try_6: {
            let _ = match rt::BigInt::parse_radix("-1234567890123456/999999999999999", 10) {
                Ok(v) => v,
                Err(e) => break 'try_6 Err(e),
            };
            Ok(999)
        } {
            Ok(v) => v,
            Err(Malformed { at }) => at,
        };
        assert_eq!(e_slash, 17);
        let mut pos: u64 = 0;
        while pos < 16 {
            let mut s: Str = Str::from("-1234567890123456"); // 17 bytes (1 sign + 16 digits)
            let mut k: u64 = 0;
            while k < 16 {
                s.push_str(if k == pos { ":" } else { "9" });
                k += 1;
            }
            s.push_str("7");
            let got: u64 = match 'try_9: {
                let _ = match rt::BigInt::parse_radix(&s, 10) {
                    Ok(v) => v,
                    Err(e) => break 'try_9 Err(e),
                };
                Ok(999)
            } {
                Ok(v) => v,
                Err(Malformed { at }) => at,
            };
            assert_eq!(got, 17 + pos);
            pos += 1;
        }
        Ok(())
    });
}

#[test]
fn bigint_karatsuba_u64_paired_add_slices_into_sub_into_and_add_into_at_carry_borrow_tails() {
    rt::testing::check(|| {
        let one: BigInt = rt::BigInt::one();
        let base32: BigInt = rt::BigInt::from_u64(0x1_0000_0000);
        // Exercise odd & even yn < xn, full carry propagation across high half, odd-limb tail, and borrow propagation.
        let pairs: [(u32, u32); 6] = [
            (80, 45),
            (81, 42),
            (129, 67),
            (256, 131),
            (300, 151),
            (301, 300),
        ];
        for &pair in pairs.iter() {
            let an: u32 = pair.0;
            let bn: u32 = pair.1;
            let a: BigInt = base32.pow(an).sub(&one); // all-ones -> max carry chain in add_slices_into
            let b: BigInt = base32.pow(bn).sub(&one);
            let ka: u64 = an as u64 * 32;
            let kb: u64 = bn as u64 * 32;
            // (2^ka - 1)(2^kb - 1) == 2^(ka + kb) - 2^ka - 2^kb + 1
            assert!(
                a.mul(&b)
                    == one
                        .shl(ka + kb)
                        .sub(&one.shl(ka))
                        .sub(&one.shl(kb))
                        .add(&one)
            );
            assert!(b.mul(&a) == a.mul(&b));
            // High-bit-only * all-ones triggers borrow ripple past sn in sub_into and carry ripple past sn in add_into_at.
            let c: BigInt = one.shl(ka - 1).add(&one);
            assert!(c.mul(&b) == b.shl(ka - 1).add(&b));
        }
        // Check odd-sized squaring through Karatsuba (43, 85, 133, 265 limbs).
        let sqs: [u32; 4] = [43, 85, 133, 265];
        for &nl in sqs.iter() {
            let k: u64 = nl as u64 * 32;
            let a: BigInt = base32.pow(nl).sub(&rt::BigInt::from_u64(3));
            // (2^k - 3)^2 == 2^(2k) - 6*2^k + 9
            let exp: BigInt = one
                .shl(2 * k)
                .sub(&one.shl(k).mul(&rt::BigInt::from_u64(6)))
                .add(&rt::BigInt::from_u64(9));
            assert!(a.mul(&a) == exp);
        }
        Ok(())
    });
}

#[test]
fn shl_into_and_div_rem_mag_into_u64_paired_shifts_and_big_shr_mag_early_exit() {
    rt::testing::check(|| {
        let one = rt::BigInt::from_u64(1);
        let zero = rt::BigInt::from_u64(0);
        let lens: [u64; 6] = [2, 3, 4, 5, 65, 130];
        let shifts: [u64; 3] = [1, 15, 31];
        for &nl in lens.iter() {
            for &sh in shifts.iter() {
                // Top bit of divisor is at bit (nl * 32 - 1 - sh), so leading_zeros() == sh.
                let b = one
                    .shl(nl * 32 - 1 - sh)
                    .add(&rt::BigInt::from_u64(0x9e37_79b9));
                let a = one.shl(nl * 32 + 37).sub(&rt::BigInt::from_u64(12345));
                let (q, r) = a.div_rem(&b)?;
                assert!(q.mul(&b).add(&r) == a && r >= zero && r < b);
                let r_only = a.rem(&b)?;
                assert!(r_only == r);
            }
        }
        // Negative right shift rounding (floor toward -inf): lowest dropped limb nonzero, middle/highest nonzero, all zero.
        let top = one.shl(256);
        assert!(zero.sub(&top.add(&one)).shr(160) == zero.sub(&one.shl(96).add(&one)));
        assert!(zero.sub(&top.add(&one.shl(64))).shr(160) == zero.sub(&one.shl(96).add(&one)));
        assert!(zero.sub(&top.add(&one.shl(128))).shr(160) == zero.sub(&one.shl(96).add(&one)));
        assert!(zero.sub(&top).shr(160) == zero.sub(&one.shl(96)));
        assert!(zero.sub(&top.add(&one.shl(160))).shr(165) == zero.sub(&one.shl(91).add(&one)));
        assert!(zero.sub(&top).shr(165) == zero.sub(&one.shl(91)));
        Ok(())
    });
}

#[test]
fn u64_limb_boundaries_max_limbs_64_bit_gm_divisors_u2_vn1_knuth_d_shl_shr_64_and_to_f64() {
    rt::testing::check(|| {
        assert_eq!(rt::bigint::MAX_LIMBS, 8_388_608);
        // Edge single-u64 divisors exercising gm_inv_norm & sh==0/1/62.
        let divs: [u64; 10] = [
            2,
            3,
            10,
            0x8000_0000_0000_0000,
            0x8000_0000_0000_0001,
            0x8000_0000_ffff_ffff,
            0xffff_ffff_0000_0000,
            0xffff_ffff_0000_0001,
            u64::MAX - 1,
            u64::MAX,
        ];
        let big_a: BigInt = two_pow(256).sub(&bu(1));
        let big_b: BigInt = two_pow(192)
            .add(&bu(0x1234_5678_9abc_def0).shl(64))
            .add(&bu(u64::MAX));
        for &d in divs.iter() {
            let bd: BigInt = bu(d);
            for num in [
                big_a.clone(),
                big_b.clone(),
                two_pow(128).sub(&bu(1)),
                bu(d).shl(64).sub(&bu(1)),
            ]
            .iter()
            {
                let (q, r) = num.div_rem(&bd)?;
                assert!(q.mul(&bd).add(&r) == *num);
                assert!(!r.is_neg() && r < bd);
                assert!(num.rem(&bd)? == r);
            }
        }
        // Knuth D (div_rem_norm, a[n] == b[n-1], sh == 0) and div_rem_1q (an == n+1, u2 == vn1 - 1, sh > 0).
        let d1: BigInt = two_pow(127).add(&bu(1));
        let n1: BigInt = d1.shl(64).sub(&bu(1));
        let (q1, r1) = n1.div_rem(&d1)?;
        assert!(q1 == bu(u64::MAX) && q1.mul(&d1).add(&r1) == n1 && r1 < d1);
        let d2: BigInt = bu(2).shl(64);
        let n2: BigInt = bu(1).shl(128).add(&bu(u64::MAX).shl(64)).add(&bu(u64::MAX));
        let (q2, r2) = n2.div_rem(&d2)?;
        assert!(q2.mul(&d2).add(&r2) == n2 && r2 < d2);
        // Non-1q Knuth D (3-limb divisor, 5-limb dividend) and div_rem_1q add-back ((2*d3 - 1) / d3).
        let d3: BigInt = two_pow(191).add(&two_pow(64)).add(&bu(u64::MAX));
        let n3: BigInt = d3.mul(&two_pow(128).sub(&bu(1))).add(&d3.sub(&bu(1)));
        let (q3, r3) = n3.div_rem(&d3)?;
        assert!(q3 == two_pow(128).sub(&bu(1)) && r3 == d3.sub(&bu(1)));
        let n1q: BigInt = d3.mul(&bu(2)).sub(&bu(1));
        let (q1q, r1q) = n1q.div_rem(&d3)?;
        assert!(q1q == bu(1) && r1q == d3.sub(&bu(1)) && n1q.div(&d3)? == bu(1));
        // 64-bit limb boundary shl/shr (need_extra false vs true) and asymmetric parse/to_str (hex, bin, oct, base36, dec 19/20 & 58/59 limbs).
        let x: BigInt = bu(u64::MAX);
        assert!(x.shl(64).shr(64) == x);
        assert!(x.neg().shl(64).shr(64) == x.neg());
        assert!(x.shl(63).shr(63) == x);
        assert!(rt::BigInt::parse("9999999999999999999")? == bu(9_999_999_999_999_999_999));
        assert!(rt::BigInt::parse("10000000000000000000")? == bu(10_000_000_000_000_000_000));
        assert!(rt::BigInt::parse("18446744073709551615")? == x);
        assert!(rt::BigInt::parse("18446744073709551616")? == two_pow(64));
        assert!(
            rt::BigInt::parse("0xffffffffffffffffffffffffffffffff")? == two_pow(128).sub(&bu(1))
        );
        assert_eq!(
            &*two_pow(128).sub(&bu(1)).to_str_radix(16),
            "ffffffffffffffffffffffffffffffff"
        );
        assert_eq!(two_pow(129).to_str_radix(2).len() as u64, 130);
        assert!(bu(1).shl(63).shr(63) == bu(1) && bu(1).shl(63).bit_len() == 64);
        assert!(bu(3).shl(63).shr(63) == bu(3) && bu(3).shl(63).bit_len() == 65);
        let asym: Str = Str::from("0123456789abcdeffedcba9876543210");
        let asym_v: BigInt = rt::BigInt::parse_radix(&asym, 16)?;
        assert_eq!(&*asym_v.to_str_radix(16), "123456789abcdeffedcba9876543210");
        let bin_s: Str = Str::from(
            "101100101001110101100111100001001101001010111100010011011110000101100101011110101001100011000011101010100001011011110011000011101",
        );
        assert_eq!(
            &*rt::BigInt::parse_radix(&bin_s, 2)?.to_str_radix(2),
            &*bin_s
        );
        assert!(rt::BigInt::parse_radix(&asym_v.to_str_radix(8), 8)? == asym_v);
        assert!(rt::BigInt::parse_radix(&asym_v.to_str_radix(36), 36)? == asym_v);
        let bad_h0: u64 = match 'try_3: {
            let _ = match rt::BigInt::parse_radix("1234z67890abcdef", 16) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            Ok(999)
        } {
            Ok(v) => v,
            Err(Malformed { at }) => at,
        };
        let bad_h1: u64 = match 'try_4: {
            let _ = match rt::BigInt::parse_radix("1234567890abcdez", 16) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            Ok(999)
        } {
            Ok(v) => v,
            Err(Malformed { at }) => at,
        };
        let bad_b: u64 = match 'try_5: {
            let _ = match rt::BigInt::parse_radix(
                "1010101010101010101010101010101010101010101010101010101010102010",
                2,
            ) {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            Ok(999)
        } {
            Ok(v) => v,
            Err(Malformed { at }) => at,
        };
        assert!(bad_h0 == 4 && bad_h1 == 15 && bad_b == 60);
        let d58: BigInt = two_pow(58 * 64).sub(&bu(1));
        let d59: BigInt = two_pow(58 * 64);
        assert!(
            rt::BigInt::parse(&d58.to_str())? == d58 && rt::BigInt::parse(&d59.to_str())? == d59
        );
        // to_f64 across 64-bit limb boundary (bl = 64, 65, 116, 117, 128).
        for &bl in [64u64, 65u64, 116u64, 117u64, 128u64].iter() {
            let p: BigInt = two_pow(bl - 1);
            assert!(p.add(&bu(1)).to_f64() == p.to_f64());
            assert!(p.add(&two_pow(bl - 54)).to_f64() == p.to_f64());
            assert!(p.add(&two_pow(bl - 54)).add(&bu(1)).to_f64() > p.to_f64());
        }
        // Karatsuba boundary (KARATSUBA_MIN = 20 u64 limbs = 1280 bits) and squaring.
        // Stack/heap boundary at KARATSUBA_STACK_STRIDE = 66 (130 limbs = 8320 bits stack, 131 limbs = 8384 bits heap).
        for &bits in [1216u64, 1280u64, 1344u64, 8320u64, 8384u64].iter() {
            let k1: BigInt = two_pow(bits).sub(&bu(37));
            let k2: BigInt = two_pow(bits).add(&bu(37));
            assert!(k1.mul(&k2) == two_pow(2 * bits).sub(&bu(37 * 37)));
            assert!(k1.mul(&k1) == two_pow(2 * bits).sub(&bu(74).shl(bits)).add(&bu(37 * 37)));
        }
        // Hash consistency across u64 limbs.
        assert_eq!(
            Hash::hash(&two_pow(64).sub(&bu(1))),
            Hash::hash(&bu(u64::MAX))
        );
        assert_eq!(
            Hash::hash(&two_pow(128)),
            Hash::hash(&rt::BigInt::parse("0x100000000000000000000000000000000")?)
        );
        Ok(())
    });
}
