//! Decimals from text (`std.num`).
use super::ParseError;

#[inline(always)]
pub fn parse_f64_bytes(bytes: &[u8]) -> Result<f64, ParseError> {
    heme_rt::num::parse_f64_bytes(bytes).map_err(|_| ParseError::Malformed)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Rust's parser documents the same grammar and rounding.
    fn same(s: &str) {
        let got = parse_f64_bytes(s.as_bytes()).ok().map(f64::to_bits);
        let want = s.parse::<f64>().ok().map(f64::to_bits);
        let nan = |x: Option<u64>| x.is_some_and(|x| f64::from_bits(x).is_nan());
        assert!(
            got == want || nan(got) && nan(want),
            "{s:?}: {got:x?} {want:x?}"
        );
    }

    fn next(x: &mut u64) -> u64 {
        *x = x
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        *x ^ (*x >> 29)
    }

    #[test]
    fn numbers_of_all_sizes_read_back_and_agree_with_rust() {
        let mut r = 7;
        for _ in 0..40_000 {
            let x = f64::from_bits(next(&mut r));
            if x.is_finite() {
                same(&format!("{x}"));
                same(&format!("{x:e}"));
                same(&format!("{x:.17e}"));
                same(&format!("{x:.25e}"));
            }
            let (a, b) = (next(&mut r) >> (r % 64), next(&mut r) >> (r % 61));
            same(&format!("{a}.{b}"));
            same(&format!("-{a}.{b}e{}", (r % 700) as i64 - 350));
            same(&format!("+.{b}"));
            same(&format!("{a}{b}{a}"));
        }
    }

    #[test]
    fn ties_and_limits_agree_with_rust() {
        for bits in [
            0,
            1,
            2,
            0xf_ffff_ffff_ffff,
            0x10_0000_0000_0000,
            0x7fef_ffff_ffff_ffff,
            0x3ff0_0000_0000_0000,
        ] {
            // Exactly between two neighbors, and one digit to each side of it.
            let x = f64::from_bits(bits);
            let up = f64::from_bits(bits + 1);
            if up.is_finite() {
                let (a, b) = (format!("{x:.1100}"), format!("{up:.1100}"));
                let mut mid = Vec::new();
                let mut rem = 0;
                for (p, q) in a.bytes().zip(b.bytes()).skip(a.len().abs_diff(b.len())) {
                    if p == b'.' {
                        mid.push(b'.');
                        continue;
                    }
                    let sum = rem * 10 + (p - b'0') + (q - b'0');
                    mid.push(b'0' + sum / 2 % 10);
                    rem = sum % 2;
                }
                let mid = String::from_utf8(mid).unwrap();
                for s in [mid.clone(), format!("{mid}1"), format!("{mid}0")] {
                    same(&s);
                }
            }
        }
        for s in [
            "",
            "+",
            "-",
            ".",
            "e",
            "1e",
            "1e+",
            "1e-",
            ".e1",
            "1.",
            ".1",
            "1..2",
            "1.2.3",
            " 1",
            "1 ",
            "0x1",
            "1_0",
            "inf",
            "-Infinity",
            "+iNf",
            "nan",
            "-NaN",
            "infinit",
            "nano",
            "1e400",
            "1e-400",
            "-0",
            "-0.0e5",
            "0e999999999999999999999",
            "1e99999999999999999999",
            "1e-99999999999999999999",
            "2.2250738585072011e-308",
            "4.9406564584124654e-324",
            "2.4703282292062327e-324",
            "2.4703282292062328e-324",
            "1.7976931348623157e308",
            "1.7976931348623159e308",
            "9007199254740993",
            "9007199254740992.99999999999999999999",
            "18446744073709551616",
            "0.000000000000000000000000000001",
        ] {
            same(s);
        }
        for n in 0..60 {
            let (zeros, nines) = ("0".repeat(n), "9".repeat(n));
            for s in [
                format!("{zeros}1"),
                format!("0.{zeros}1"),
                format!("1{zeros}"),
                format!("1{zeros}.5"),
                nines.clone(),
                format!("{nines}.{nines}"),
                format!("0.{nines}"),
                format!("{nines}x"),
                format!("{nines}."),
                format!("{nines}e-{n}"),
            ] {
                same(&s);
            }
        }
    }
}
