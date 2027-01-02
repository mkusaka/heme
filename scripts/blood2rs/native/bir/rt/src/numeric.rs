//! IEEE binary16 helpers. Storage is a `u16`; conversions use round-to-nearest, ties-to-even.

pub fn half_extend(h: u16) -> f64 {
    let sign = u64::from(h & 0x8000) << 48;
    let exp = (h >> 10) & 31;
    let frac = u64::from(h & 0x03ff);
    match exp {
        0 if frac == 0 => f64::from_bits(sign),
        0 => {
            let x = (frac as f64) * (1.0 / 16_777_216.0);
            f64::from_bits(x.to_bits() | sign)
        }
        31 => {
            let quiet = if frac == 0 { 0 } else { 1u64 << 51 };
            f64::from_bits(sign | (0x7ffu64 << 52) | (frac << 42) | quiet)
        }
        _ => f64::from_bits(sign | ((u64::from(exp) + 1008) << 52) | (frac << 42)),
    }
}

pub fn half_truncate(x: f64) -> u16 {
    let bits = x.to_bits();
    let sign = (bits >> 48) as u16 & 0x8000;
    let exp = ((bits >> 52) & 0x7ff) as i32;
    let frac = bits & ((1u64 << 52) - 1);
    if exp == 0x7ff {
        let payload = if frac == 0 {
            0
        } else {
            (frac >> 42) as u16 | 0x0200
        };
        return sign | 0x7c00 | payload;
    }
    let e = exp - 1023;
    if e < -25 {
        return sign;
    }
    if e > 15 {
        return sign | 0x7c00;
    }
    let (bias, shift) = if e < -14 {
        (0, 28 - e)
    } else {
        (((e + 14) as u16) << 10, 42)
    };
    let sig = (1u64 << 52) | frac;
    let integral = sig >> shift;
    let midpoint = 1u64 << (shift - 1);
    let remainder = sig & ((1u64 << shift) - 1);
    let round_up = remainder > midpoint || (remainder == midpoint && integral & 1 != 0);
    // The leading bit promotes a rounded subnormal into a normal, and a carry out of the
    // significand promotes the largest normal into infinity.
    sign | (bias + integral as u16 + u16::from(round_up))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn binary16_round_trip_quiets_only_signaling_nans() {
        for bits in 0..=u16::MAX {
            let expected = if bits & 0x7fff > 0x7c00 {
                bits | 0x200
            } else {
                bits
            };
            assert_eq!(half_truncate(half_extend(bits)), expected, "{bits:04x}");
        }
    }

    #[test]
    fn binary16_truncation_rounds_directly_from_double() {
        let tie = 1.0f64 + 1.0 / 2048.0;
        assert_eq!(half_truncate(tie), 0x3c00);
        assert_eq!(half_truncate(tie.next_up()), 0x3c01);
        assert_eq!(half_truncate(-tie.next_up()), 0xbc01);
        assert_eq!(half_truncate(2f64.powi(-25)), 0);
        assert_eq!(half_truncate(2f64.powi(-25).next_up()), 1);
        assert_eq!(half_truncate(65520f64.next_down()), 0x7bff);
        assert_eq!(half_truncate(65520.0), 0x7c00);
    }
}
