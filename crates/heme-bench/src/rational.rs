//! Positive decimal subset of `pkg/rational` used by the regression gate.
use crate::{
    DivByZero, Malformed,
    rt::{BigInt, OneOf2},
};

pub(crate) enum Rational {
    Small(u64, u64),
    Big(BigInt, BigInt),
}

impl Rational {
    fn gcd(mut a: u64, mut b: u64) -> u64 {
        while b != 0 {
            (a, b) = (b, a % b);
        }
        a
    }

    // Only called with a finite positive f64's shortest round-trip spelling.
    pub(crate) fn parse(s: &str) -> Result<Self, OneOf2<DivByZero, Malformed>> {
        let malformed = || OneOf2::B(Malformed { at: 0 });
        let (mantissa, exponent) = match s.split_once(['e', 'E']) {
            Some((m, e)) => (m, e.parse::<i32>().map_err(|_| malformed())?),
            None => (s, 0),
        };
        let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
        let shift = exponent - fraction.len() as i32;
        let n = whole
            .bytes()
            .chain(fraction.bytes())
            .try_fold(0u64, |n, digit| {
                digit.is_ascii_digit().then_some(())?;
                n.checked_mul(10)?.checked_add(u64::from(digit - b'0'))
            });
        if let (Some(n), Some(scale)) = (n, 10u64.checked_pow(shift.unsigned_abs())) {
            if shift < 0 {
                let g = Self::gcd(n, scale);
                return Ok(Self::Small(n / g, scale / g));
            }
            if let Some(n) = n.checked_mul(scale) {
                return Ok(Self::Small(n, 1));
            }
        }
        let digits = [whole, fraction].concat();
        let n = BigInt::parse_radix(&digits, 10).map_err(OneOf2::B)?;
        let scale = BigInt::from_u64(10).pow(shift.unsigned_abs());
        Ok(if shift < 0 {
            Self::Big(n, scale)
        } else {
            Self::Big(n.mul(&scale), BigInt::one())
        })
    }

    fn into_big(self) -> (BigInt, BigInt) {
        match self {
            Self::Small(n, d) => (BigInt::from_u64(n), BigInt::from_u64(d)),
            Self::Big(n, d) => (n, d),
        }
    }

    pub(crate) fn add_i64(self, k: i64) -> Self {
        if let Self::Small(n, d) = self
            && let Some(sum) = d.checked_mul(k as u64).and_then(|v| v.checked_add(n))
        {
            return Self::Small(sum, d);
        }
        let (n, d) = self.into_big();
        Self::Big(n.add(&d.mul(&BigInt::from_i64(k))), d)
    }

    pub(crate) fn mul_i64(self, k: i64) -> Self {
        self.mul(Self::Small(k as u64, 1))
    }

    pub(crate) fn mul(self, other: Self) -> Self {
        if let (Self::Small(a, b), Self::Small(c, d)) = (&self, &other) {
            // Blood's mul_small_small cancels across the products before promotion.
            let g1 = Self::gcd(*a, *d);
            let g2 = Self::gcd(*c, *b);
            if let (Some(n), Some(den)) =
                ((a / g1).checked_mul(c / g2), (b / g2).checked_mul(d / g1))
            {
                return Self::Small(n, den);
            }
        }
        let (a, b) = self.into_big();
        let (c, d) = other.into_big();
        Self::Big(a.mul(&c), b.mul(&d))
    }

    pub(crate) fn gt(self, other: Self) -> bool {
        if let (Self::Small(a, b), Self::Small(c, d)) = (&self, &other) {
            return u128::from(*a) * u128::from(*d) > u128::from(*b) * u128::from(*c);
        }
        let (a, b) = self.into_big();
        let (c, d) = other.into_big();
        a.mul(&d).sub(&b.mul(&c)).is_pos()
    }
}
