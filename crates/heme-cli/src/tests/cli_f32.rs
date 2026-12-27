//! `std/cli/cli_f32_tests.blood`.
use crate::*;

pub(crate) fn f32_bits(s: &str) -> u32 {
    match 'try_1: {
        Ok((match <f32 as Value>::read(vec![rt::owned(&s)]) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        })
        .to_bits())
    } {
        Ok(v) => v,
        Err(ValueError { .. }) => 0x7fc0_1234,
    }
}

pub(crate) fn is_bad_number(s: &str) -> bool {
    let f32_bad: bool = match 'try_2: {
        let _ = match <f32 as Value>::read(vec![rt::owned(&s)]) {
            Ok(v) => v,
            Err(e) => break 'try_2 Err(e),
        };
        Ok(false)
    } {
        Ok(v) => v,
        Err(ValueError {
            text,
            expected,
            detail,
        }) => text == *s && expected == "a number" && detail == "",
    };
    let f64_bad: bool = match 'try_3: {
        let _ = match <f64 as Value>::read(vec![rt::owned(&s)]) {
            Ok(v) => v,
            Err(e) => break 'try_3 Err(e),
        };
        Ok(false)
    } {
        Ok(v) => v,
        Err(ValueError {
            text,
            expected,
            detail,
        }) => text == *s && expected == "a number" && detail == "",
    };
    f32_bad && f64_bad
}

#[test]
fn cli_f32_parses_with_single_rounding_across_double_rounding_and_boundary_witnesses() {
    rt::testing::check(|| {
        // 18 BigInt-verified witnesses where parse_f64(s).to_f32() differs by 1 ULP or overflows.
        assert_eq!(f32_bits("7.038531e-26"), 0x15ae_43fd);
        assert_eq!(f32_bits("-7.038531e-26"), 0x95ae_43fd);
        assert_eq!(f32_bits("+7.038531E-0026"), 0x15ae_43fd);
        assert_eq!(f32_bits("1.0000001788139343"), 0x3f80_0001);
        assert_eq!(f32_bits("-1.0000001788139343"), 0xbf80_0001);
        assert_eq!(f32_bits("0.9999999701976776"), 0x3f7f_ffff);
        assert_eq!(f32_bits("1.0000000596046447753906250001"), 0x3f80_0001);
        assert_eq!(f32_bits("1.0000001788139343261718749999"), 0x3f80_0001);
        assert_eq!(f32_bits("16777217.00000000000000001"), 0x4b80_0001);
        assert_eq!(f32_bits("-16777217.00000000000000001"), 0xcb80_0001);
        assert_eq!(f32_bits("16777218.99999999999999999"), 0x4b80_0001);
        assert_eq!(f32_bits("7.006492321624086e-46"), 0x0000_0001);
        assert_eq!(f32_bits("-7.006492321624086e-46"), 0x8000_0001);
        assert_eq!(f32_bits("2.1019476964872256e-45"), 0x0000_0001);
        assert_eq!(f32_bits("1.17549428075736429e-38"), 0x007f_ffff);
        assert_eq!(f32_bits("3.4028235677973366e38"), 0x7f7f_ffff);
        assert_eq!(f32_bits("-3.4028235677973366e38"), 0xff7f_ffff);
        assert_eq!(
            f32_bits("340282356779733661637539395458142568447.99999999999999999999"),
            0x7f7f_ffff
        );
        // Exact ties-to-even, subnormal-to-normal, and overflow midpoint (2^25 - 1) * 2^103.
        assert_eq!(f32_bits("1.000000059604644775390625"), 0x3f80_0000);
        assert_eq!(f32_bits("1.000000178813934326171875"), 0x3f80_0002);
        assert!(f32_bits("16777216.0") == 0x4b80_0000 && f32_bits("16777217.0") == 0x4b80_0000);
        assert!(f32_bits("16777218.0") == 0x4b80_0001 && f32_bits("16777219.0") == 0x4b80_0002);
        assert!(
            f32_bits("7.006492321624085e-46") == 0x0000_0000
                && f32_bits("1.1754942807573643e-38") == 0x0080_0000
        );
        assert_eq!(
            f32_bits("340282356779733661637539395458142568448"),
            0x7f80_0000
        );
        assert_eq!(
            f32_bits("-340282356779733661637539395458142568448"),
            0xff80_0000
        );
        assert!(
            f32_bits("3.4028235677973367e38") == 0x7f80_0000
                && f32_bits("-3.4028235677973367e38") == 0xff80_0000
        );
        assert!(f32_bits("1e39") == 0x7f80_0000 && f32_bits("-1e39") == 0xff80_0000);
        assert!(f32_bits("1e309") == 0x7f80_0000 && f32_bits("-1e309") == 0xff80_0000);
        // Signed zeros, underflow, optional signs/dots, and non-finite specials matching f64.
        assert!(f32_bits("0") == 0x0000_0000 && f32_bits("+0.0") == 0x0000_0000);
        assert!(f32_bits("-0") == 0x8000_0000 && f32_bits("-0.0") == 0x8000_0000);
        assert!(f32_bits("1e-50") == 0x0000_0000 && f32_bits("-1e-50") == 0x8000_0000);
        assert!(
            f32_bits("+1.5") == 0x3fc0_0000
                && f32_bits(".5") == 0x3f00_0000
                && f32_bits("1.") == 0x3f80_0000
        );
        assert!(
            f32_bits("inf") == 0x7f80_0000
                && f32_bits("+INFINITY") == 0x7f80_0000
                && f32_bits("-InF") == 0xff80_0000
        );
        assert!(
            <f32 as Value>::read(vec![Str::lit("NaN")])?.is_nan()
                && <f32 as Value>::read(vec![Str::lit("-nan")])?.is_nan()
        );
        assert!(
            <f64 as Value>::read(vec![Str::lit("1e309")])?.to_bits() == f64::INFINITY.to_bits()
                && <f64 as Value>::read(vec![Str::lit("NaN")])?.is_nan()
        );
        Ok(())
    });
}

#[test]
fn cli_f32_matches_f64_errors_and_composes_with_multi_token_option_and_vec() {
    rt::testing::check(|| {
        assert!(
            matches!(<f32 as Value>::kind(), Kind::One) && <f32 as Value>::choices().is_empty()
        );
        for &s in [
            "",
            " 1",
            "1 ",
            "1_0",
            "1.5x",
            "1.5 2",
            "+",
            "-",
            ".",
            "1e",
            "1e+",
            "1.2.3",
            "7.038531e-26x",
        ]
        .iter()
        {
            assert!(is_bad_number(s));
        }
        assert!(
            (match 'try_5: {
                let _ = match <f32 as Value>::read(Vec::new()) {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(ValueError {
                    text,
                    expected,
                    detail,
                }) => text == "" && expected == "a number" && detail == "",
            })
        );
        assert!(
            (match 'try_6: {
                let _ = match <f32 as Value>::read(vec![Str::lit("bad"), Str::lit("1.5")]) {
                    Ok(v) => v,
                    Err(e) => break 'try_6 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(ValueError {
                    text,
                    expected,
                    detail,
                }) => text == "bad" && expected == "a number" && detail == "",
            })
        );
        assert_eq!(
            <f32 as Value>::read(vec![Str::lit("1.5"), Str::lit("7.038531e-26")])?.to_bits(),
            0x15ae_43fd
        );
        assert!(matches!(<Option<f32> as Value>::read(Vec::new())?, None));
        assert!(
            <Option<f32> as Value>::read(vec![Str::lit("3.4028235677973366e38")])?
                == Some(f32::from_bits(0x7f7f_ffff))
        );
        let xs: Vec<f32> = <Vec<f32> as Value>::read(vec![
            Str::lit("7.038531e-26"),
            Str::lit("-7.006492321624086e-46"),
            Str::lit("3.4028235677973367e38"),
        ])?;
        assert!(xs.len() == 3 && xs[0].to_bits() == 0x15ae_43fd);
        assert!(xs[1].to_bits() == 0x8000_0001 && xs[2].to_bits() == 0x7f80_0000);
        Ok(())
    });
}
