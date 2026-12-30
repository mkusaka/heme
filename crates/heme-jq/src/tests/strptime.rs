//! `apps/bjq/strptime_tests.blood`.
#[allow(unused_imports)]
use crate::tests_add_fold::*;
#[allow(unused_imports)]
use crate::tests_builtins::*;
#[allow(unused_imports)]
use crate::tests_cli::*;
#[allow(unused_imports)]
use crate::tests_cli_path_fidelity::*;
#[allow(unused_imports)]
use crate::tests_engine::*;
#[allow(unused_imports)]
use crate::tests_execution::*;
#[allow(unused_imports)]
use crate::tests_fast_array_whole::*;
#[allow(unused_imports)]
use crate::tests_language::*;
#[allow(unused_imports)]
use crate::tests_path::*;
#[allow(unused_imports)]
use crate::tests_path_generator::*;
#[allow(unused_imports)]
use crate::tests_perf_mode_b::*;
#[allow(unused_imports)]
use crate::tests_projection_owned_modules::*;
#[allow(unused_imports)]
use crate::tests_read_origin::*;
#[allow(unused_imports)]
use crate::tests_scalar_eval::*;
#[allow(unused_imports)]
use crate::tests_stdlib::*;
#[allow(unused_imports)]
use crate::tests_test_support::*;
use crate::*;

pub(crate) fn strptime_err(filter: &str, input: &str) -> Str {
    let f = r2_fault(filter, input);
    assert!(matches!(f.kind, FaultKind::Runtime));
    f.msg
}

#[test]
fn strptime_defaults_sentinels_literals_whitespace_and_embedded_nul() {
    rt::testing::check(|| {
        assert_eq!(
            &*r2_run(r#"strptime("")"#, r#""""#)?,
            "[1900,0,0,0,0,0,8,367]"
        );
        assert_eq!(
            &*r2_run(r#"strptime("%H:%M:%S")"#, r#""03:04:05""#)?,
            "[1900,0,0,3,4,5,8,367]"
        );
        assert_eq!(
            &*r2_run(r#"strptime("%% %H%%")"#, r#""% 07%""#)?,
            "[1900,0,0,7,0,0,8,367]"
        );
        assert_eq!(
            &*r2_run(r#"strptime("a b")"#, r#""ab""#)?,
            "[1900,0,0,0,0,0,8,367]"
        );
        assert_eq!(
            &*r2_run(r#"strptime("a b")"#, r#""a \t\n\u000b\f\r b""#)?,
            "[1900,0,0,0,0,0,8,367]"
        );
        assert_eq!(
            &*r2_run(r#"strptime("a\tb")"#, r#""a   b""#)?,
            "[1900,0,0,0,0,0,8,367]"
        );
        assert_eq!(
            &*r2_run(r#"strptime("a%nb%tc")"#, r#""abc""#)?,
            "[1900,0,0,0,0,0,8,367]"
        );
        assert_eq!(
            &*r2_run(r#"strptime("a%nb%tc")"#, r#""a \n\u000b b\t\r\f c""#)?,
            "[1900,0,0,0,0,0,8,367]"
        );
        assert!(matches!(
            fault_kind(r#"strptime("T%H")"#, r#""t05""#),
            FaultKind::Runtime
        ));
        // Embedded NUL does not truncate either input or format.
        assert_eq!(
            &*r2_run(r#"strptime("a\u0000%H")"#, r#""a\u000009""#)?,
            "[1900,0,0,9,0,0,8,367]"
        );
        assert!(matches!(
            fault_kind(r#"strptime("a\u0000b")"#, r#""a\u0000c""#),
            FaultKind::Runtime
        ));
        assert!(matches!(
            fault_kind(r#"strptime("a")"#, r#""a\u0000""#),
            FaultKind::Runtime
        ));
        Ok(())
    });
}

#[test]
fn strptime_trailing_whitespace_becomes_ninth_element_and_non_whitespace_fails() {
    rt::testing::check(|| {
        for &tail in ["  hi", r"\t", r"\nnext", r"\u000bx", r"\fx", r"\rx", " "].iter() {
            assert_eq!(
                &*r2_run(
                    r#"strptime("%F")"#,
                    &rt::text(&[&"\"2024-01-02", &tail, &"\""])
                )?,
                &*rt::text(&[&"[2024,0,2,0,0,0,2,1,\"", &tail, &"\"]"])
            );
        }
        for &bad in ["2024-01-02x", "2024-01-02Z"].iter() {
            assert_eq!(
                &*strptime_err(r#"strptime("%F")"#, &rt::text(&[&"\"", &bad, &"\""])),
                &*rt::text(&[&"date \"", &bad, &"\" does not match format \"%F\""])
            );
        }
        Ok(())
    });
}

#[test]
fn strptime_numeric_directives_bounds_spacing_and_undelimited_splits() {
    rt::testing::check(|| {
        assert_eq!(
            &*r2_run(
                r#"strptime("%Y-%m-%dT%H:%M:%SZ")"#,
                r#""1969-12-31T23:59:59Z""#
            )?,
            "[1969,11,31,23,59,59,3,364]"
        );
        assert_eq!(
            &*r2_run(r#"strptime("%Y-%m-%d")"#, r#""0-1-1""#)?,
            "[0,0,1,0,0,0,6,0]"
        );
        assert_eq!(
            &*r2_run(r#"strptime("%Y-%m-%d")"#, r#""9999-12-31""#)?,
            "[9999,11,31,0,0,0,5,364]"
        );
        assert_eq!(
            &*r2_run(r#"strptime("%Y-%m-%d")"#, r#"" 2024- 3- 5""#)?,
            "[2024,2,5,0,0,0,2,64]"
        );
        assert_eq!(
            &*r2_run(r#"strptime("%Y-%m-%e")"#, r#""2024-03- 5""#)?,
            "[2024,2,5,0,0,0,2,64]"
        );
        assert_eq!(
            &*r2_run(r#"strptime("%Y%m%d")"#, r#""20240229""#)?,
            "[2024,1,29,0,0,0,4,59]"
        );
        // Early stop when val * 10 > max, versus reading the next digit when val * 10 <= max.
        assert_eq!(
            &*r2_run(r#"strptime("%m%d")"#, r#""315""#)?,
            "[1900,2,15,0,0,0,4,73]"
        );
        assert_eq!(
            &*r2_run(r#"strptime("%j%w")"#, r#""400""#)?,
            "[1900,0,0,0,0,0,0,39]"
        );
        // Calendar-impossible month/day is accepted as long as day is in 1..=31.
        assert_eq!(
            &*r2_run(r#"strptime("%Y-%m-%d")"#, r#""2015-02-30""#)?,
            "[2015,1,30,0,0,0,1,60]"
        );
        assert_eq!(
            &*r2_run(r#"strptime("%S")"#, r#""60""#)?,
            "[1900,0,0,0,0,60,8,367]"
        );
        assert_eq!(
            &*r2_run(r#"strptime("%S")"#, r#""61""#)?,
            "[1900,0,0,0,0,61,8,367]"
        );
        assert_eq!(
            &*r2_run(r#"strptime("%k:%M")"#, r#"" 9:05""#)?,
            "[1900,0,0,9,5,0,8,367]"
        );
        assert_eq!(
            &*r2_run(r#"strptime("%k")"#, r#""23""#)?,
            "[1900,0,0,23,0,0,8,367]"
        );
        assert_eq!(
            &*r2_run(r#"strptime("%u")"#, r#""1""#)?,
            "[1900,0,0,0,0,0,1,367]"
        );
        assert_eq!(
            &*r2_run(r#"strptime("%u")"#, r#""7""#)?,
            "[1900,0,0,0,0,0,0,367]"
        );
        assert_eq!(
            &*r2_run(r#"strptime("%w")"#, r#""0""#)?,
            "[1900,0,0,0,0,0,0,367]"
        );
        assert_eq!(
            &*r2_run(r#"strptime("%w")"#, r#""6""#)?,
            "[1900,0,0,0,0,0,6,367]"
        );
        // %g, %G, and %V validate and consume without changing calendar fields.
        assert_eq!(
            &*r2_run(r#"strptime("%G-W%V-%g")"#, r#""2024-W01-24""#)?,
            "[1900,0,0,0,0,0,8,367]"
        );
        assert_eq!(
            &*r2_run(r#"strptime("%G")"#, r#""123456""#)?,
            "[1900,0,0,0,0,0,8,367]"
        );
        assert_eq!(
            &*r2_run(r#"strptime("%V")"#, r#""53""#)?,
            "[1900,0,0,0,0,0,8,367]"
        );
        let rejected = [
            (Str::lit("%m"), Str::lit("19")),
            (Str::lit("%m%d"), Str::lit("195")),
            (Str::lit("%m"), Str::lit("0")),
            (Str::lit("%m"), Str::lit("13")),
            (Str::lit("%d"), Str::lit("0")),
            (Str::lit("%d"), Str::lit("32")),
            (Str::lit("%d"), Str::lit("+5")),
            (Str::lit("%H"), Str::lit("24")),
            (Str::lit("%k"), Str::lit("24")),
            (Str::lit("%M"), Str::lit("60")),
            (Str::lit("%S"), Str::lit("62")),
            (Str::lit("%u"), Str::lit("0")),
            (Str::lit("%u"), Str::lit("8")),
            (Str::lit("%w"), Str::lit("7")),
            (Str::lit("%j"), Str::lit("0")),
            (Str::lit("%j"), Str::lit("367")),
            (Str::lit("%U"), Str::lit("54")),
            (Str::lit("%W"), Str::lit("54")),
            (Str::lit("%V"), Str::lit("00")),
            (Str::lit("%V"), Str::lit("54")),
            (Str::lit("%G"), Str::lit(" 2024")),
            (Str::lit("%G"), Str::lit("-2024")),
            (Str::lit("%G"), Str::new()),
            (Str::lit("%Y"), Str::lit("+2024")),
            (Str::lit("%Y"), Str::lit("-1")),
        ];
        for (fmt, text) in rejected.iter() {
            assert!(matches!(
                fault_kind(
                    &rt::text(&[&"strptime(\"", &fmt, &"\")"]),
                    &rt::text(&[&"\"", &text, &"\""])
                ),
                FaultKind::Runtime
            ));
        }
        Ok(())
    });
}

#[test]
fn strptime_accepts_and_ignores_flag_and_width_prefixes() {
    rt::testing::check(|| {
        assert_eq!(
            &*r2_run(
                r#"strptime("%-_0^#4m/%-d/%099999999999999999999999Y")"#,
                r#""3/5/2015""#
            )?,
            "[2015,2,5,0,0,0,4,63]"
        );
        assert_eq!(
            &*r2_run(r#"strptime("%^B %#a %_e %02Y")"#, r#""march thu 5 2015""#)?,
            "[2015,2,5,0,0,0,4,63]"
        );
        assert!(matches!(
            fault_kind(r#"strptime("%-_0^#4")"#, r#""3""#),
            FaultKind::Runtime
        ));
        Ok(())
    });
}

#[test]
fn strptime_weekday_and_month_names_are_ascii_case_insensitive_longest_match() {
    rt::testing::check(|| {
        let wdays = [
            "Sunday",
            "Monday",
            "Tuesday",
            "Wednesday",
            "Thursday",
            "Friday",
            "Saturday",
        ];
        let wshort = ["sun", "MON", "tUe", "WeD", "tHu", "FRI", "sat"];
        for i in 0u64..7 {
            assert_eq!(
                &*r2_run(
                    r#"strptime("%a")[6]"#,
                    &rt::text(&[&"\"", &wdays[i as usize], &"\""])
                )?,
                &*rt::text(&[&i])
            );
            assert_eq!(
                &*r2_run(
                    r#"strptime("%A")[6]"#,
                    &rt::text(&[&"\"", &wshort[i as usize], &"\""])
                )?,
                &*rt::text(&[&i])
            );
        }
        let months = [
            "January",
            "February",
            "March",
            "April",
            "May",
            "June",
            "July",
            "August",
            "September",
            "October",
            "November",
            "December",
        ];
        let mshort = [
            "jan", "FEB", "mAr", "aPr", "MAY", "jUn", "JuL", "aug", "SEP", "oCt", "nOv", "dec",
        ];
        for i in 0u64..12 {
            assert_eq!(
                &*r2_run(
                    r#"strptime("%b")[1]"#,
                    &rt::text(&[&"\"", &months[i as usize], &"\""])
                )?,
                &*rt::text(&[&i])
            );
            assert_eq!(
                &*r2_run(
                    r#"strptime("%B")[1]"#,
                    &rt::text(&[&"\"", &mshort[i as usize], &"\""])
                )?,
                &*rt::text(&[&i])
            );
            assert_eq!(
                &*r2_run(
                    r#"strptime("%h")[1]"#,
                    &rt::text(&[&"\"", &months[i as usize], &"\""])
                )?,
                &*rt::text(&[&i])
            );
        }
        assert_eq!(
            &*r2_run(r#"strptime("%b%d")"#, r#""jAnUaRy05""#)?,
            "[1900,0,5,0,0,0,5,4]"
        );
        assert_eq!(
            &*r2_run(r#"strptime("%b%d")"#, r#""Jan05""#)?,
            "[1900,0,5,0,0,0,5,4]"
        );
        for (fmt, text) in [
            (Str::lit("%b"), Str::lit("Janu")),
            (Str::lit("%b"), Str::lit(" Jan")),
            (Str::lit("%a"), Str::lit(" Mon")),
        ]
        .iter()
        {
            assert!(matches!(
                fault_kind(
                    &rt::text(&[&"strptime(\"", &fmt, &"\")"]),
                    &rt::text(&[&"\"", &text, &"\""])
                ),
                FaultKind::Runtime
            ));
        }
        Ok(())
    });
}

#[test]
fn strptime_12_hour_clock_and_am_pm_ordering() {
    rt::testing::check(|| {
        let cases = [
            (Str::lit("%I %p"), Str::lit("12 AM"), Str::lit("0")),
            (Str::lit("%I %p"), Str::lit("12 PM"), Str::lit("12")),
            (Str::lit("%I %p"), Str::lit("01 am"), Str::lit("1")),
            (Str::lit("%I %p"), Str::lit("01 pM"), Str::lit("13")),
            (Str::lit("%l %p"), Str::lit("11 Pm"), Str::lit("23")),
            (Str::lit("%l %p"), Str::lit(" 9 aM"), Str::lit("9")),
            (Str::lit("%p %I"), Str::lit("PM 03"), Str::lit("15")),
            (Str::lit("%I %p %H"), Str::lit("03 PM 04"), Str::lit("4")),
            (Str::lit("%H %p"), Str::lit("04 PM"), Str::lit("4")),
            (Str::lit("%k %p"), Str::lit("04 PM"), Str::lit("4")),
            (Str::lit("%H %p %I"), Str::lit("04 PM 03"), Str::lit("15")),
            (Str::lit("%I"), Str::lit("12"), Str::lit("0")),
        ];
        for (fmt, text, want) in cases.iter() {
            assert_eq!(
                &*r2_run(
                    &rt::text(&[&"strptime(\"", &fmt, &"\")[3]"]),
                    &rt::text(&[&"\"", &text, &"\""])
                )?,
                AsRef::<str>::as_ref(&want)
            );
        }
        for (fmt, text) in [
            (Str::lit("%I"), Str::lit("00")),
            (Str::lit("%I"), Str::lit("13")),
            (Str::lit("%l"), Str::lit("0")),
            (Str::lit("%p"), Str::lit("XM")),
            (Str::lit("%p"), Str::lit(" AM")),
        ]
        .iter()
        {
            assert!(matches!(
                fault_kind(
                    &rt::text(&[&"strptime(\"", &fmt, &"\")"]),
                    &rt::text(&[&"\"", &text, &"\""])
                ),
                FaultKind::Runtime
            ));
        }
        Ok(())
    });
}

#[test]
fn strptime_century_and_two_digit_year_resolution() {
    rt::testing::check(|| {
        let cases = [
            (Str::lit("%y"), Str::lit("00"), Str::lit("2000")),
            (Str::lit("%y"), Str::lit("68"), Str::lit("2068")),
            (Str::lit("%y"), Str::lit("69"), Str::lit("1969")),
            (Str::lit("%y"), Str::lit("99"), Str::lit("1999")),
            (Str::lit("%C"), Str::lit("00"), Str::lit("0")),
            (Str::lit("%C"), Str::lit("18"), Str::lit("1800")),
            (Str::lit("%C"), Str::lit("99"), Str::lit("9900")),
            (Str::lit("%C %y"), Str::lit("18 69"), Str::lit("1869")),
            (Str::lit("%y %C"), Str::lit("05 19"), Str::lit("1905")),
            (Str::lit("%C %Y"), Str::lit("18 2024"), Str::lit("2024")),
            (
                Str::lit("%C %y %Y"),
                Str::lit("18 50 2024"),
                Str::lit("2024"),
            ),
            (Str::lit("%Y %C"), Str::lit("2024 18"), Str::lit("1800")),
            (
                Str::lit("%y %Y %C"),
                Str::lit("50 2024 18"),
                Str::lit("1800"),
            ),
            (
                Str::lit("%Y %C %y"),
                Str::lit("2024 18 07"),
                Str::lit("1807"),
            ),
        ];
        for (fmt, text, want) in cases.iter() {
            assert_eq!(
                &*r2_run(
                    &rt::text(&[&"strptime(\"", &fmt, &"\")[0]"]),
                    &rt::text(&[&"\"", &text, &"\""])
                )?,
                AsRef::<str>::as_ref(&want)
            );
        }
        Ok(())
    });
}

#[test]
fn strptime_composite_directives_share_outer_parse_state() {
    rt::testing::check(|| {
        assert_eq!(
            &*r2_run(r#"strptime("%c")"#, r#""Thu Jan  1 00:00:00 1970""#)?,
            "[1970,0,1,0,0,0,4,0]"
        );
        assert_eq!(
            &*r2_run(r#"strptime("%D")"#, r#""03/05/15""#)?,
            "[2015,2,5,0,0,0,4,63]"
        );
        assert_eq!(
            &*r2_run(r#"strptime("%x")"#, r#""12/31/69""#)?,
            "[1969,11,31,0,0,0,3,364]"
        );
        assert_eq!(
            &*r2_run(r#"strptime("%F")"#, r#""2024-02-29""#)?,
            "[2024,1,29,0,0,0,4,59]"
        );
        assert_eq!(
            &*r2_run(r#"strptime("%r")"#, r#""03:04:05 PM""#)?,
            "[1900,0,0,15,4,5,8,367]"
        );
        assert_eq!(
            &*r2_run(r#"strptime("%R")"#, r#""23:59""#)?,
            "[1900,0,0,23,59,0,8,367]"
        );
        assert_eq!(
            &*r2_run(r#"strptime("%T")"#, r#""23:59:60""#)?,
            "[1900,0,0,23,59,60,8,367]"
        );
        assert_eq!(
            &*r2_run(r#"strptime("%X")"#, r#""01:02:03""#)?,
            "[1900,0,0,1,2,3,8,367]"
        );
        assert_eq!(
            &*r2_run(r#"strptime("%C %D")[0]"#, r#""18 03/05/15""#)?,
            "1815"
        );
        assert_eq!(
            &*r2_run(r#"strptime("%r %H")[3]"#, r#""03:04:05 PM 06""#)?,
            "6"
        );
        Ok(())
    });
}

#[test]
fn strptime_e_and_o_modifiers_follow_posix_c_locale() {
    rt::testing::check(|| {
        assert_eq!(
            &*r2_run(r#"strptime("%Ec")"#, r#""Thu Jan  1 00:00:00 1970""#)?,
            "[1970,0,1,0,0,0,4,0]"
        );
        assert_eq!(&*r2_run(r#"strptime("%Ey")[0]"#, r#""24""#)?, "2024");
        assert_eq!(&*r2_run(r#"strptime("%EC %Ey")[0]"#, r#""19 95""#)?, "1995");
        assert_eq!(
            &*r2_run(r#"strptime("%Ex %EX")"#, r#""03/05/15 01:02:03""#)?,
            "[2015,2,5,1,2,3,4,63]"
        );
        assert_eq!(&*r2_run(r#"strptime("%EY")[0]"#, r#""2024""#)?, "2024");
        assert_eq!(
            &*r2_run(r#"strptime("%Ob %OB %Oh")[1]"#, r#""Jan February Mar""#)?,
            "2"
        );
        assert_eq!(
            &*r2_run(
                r#"strptime("%Oy-%Om-%Od %OH:%OM:%OS")"#,
                r#""24-02-29 13:14:15""#
            )?,
            "[2024,1,29,13,14,15,4,59]"
        );
        assert_eq!(
            &*r2_run(r#"strptime("%Oe %OI %p")"#, r#"" 5 03 PM""#)?,
            "[1900,0,5,15,0,0,5,4]"
        );
        assert_eq!(
            &*r2_run(r#"strptime("%Y %OU %Ow")"#, r#""2024 01 0""#)?,
            "[2024,0,7,0,0,0,0,6]"
        );
        assert_eq!(
            &*r2_run(r#"strptime("%Y %OW %Ow")"#, r#""2024 01 1""#)?,
            "[2024,0,1,0,0,0,1,0]"
        );
        assert_eq!(
            &*r2_run(r#"strptime("%OV")"#, r#""10""#)?,
            "[1900,0,0,0,0,0,8,367]"
        );
        // Pair each rejected format with an input valid for its unmodified directive
        // so a modifier-allowlist regression cannot stay masked by an input mismatch.
        for (bad, sample) in [
            (Str::lit("%E"), Str::lit("1")),
            (Str::lit("%O"), Str::lit("1")),
            (Str::lit("%"), Str::lit("1")),
            (Str::lit("%Ed"), Str::lit("1")),
            (Str::lit("%Em"), Str::lit("1")),
            (Str::lit("%EH"), Str::lit("1")),
            (Str::lit("%E%"), Str::lit("%")),
            (Str::lit("%Es"), Str::lit("1")),
            (Str::lit("%OY"), Str::lit("1")),
            (Str::lit("%OC"), Str::lit("1")),
            (Str::lit("%Ox"), Str::lit("03/05/15")),
            (Str::lit("%OX"), Str::lit("01:02:03")),
            (Str::lit("%Oc"), Str::lit("Thu Jan  1 00:00:00 1970")),
            (Str::lit("%Os"), Str::lit("1")),
            (Str::lit("%Ou"), Str::lit("1")),
            (Str::lit("%Oz"), Str::lit("+0000")),
            (Str::lit("%OZ"), Str::lit("1")),
            (Str::lit("%O%"), Str::lit("%")),
            (Str::lit("%Oj"), Str::lit("1")),
        ]
        .iter()
        {
            assert!(matches!(
                fault_kind(
                    &rt::text(&[&"strptime(\"", &bad, &"\")"]),
                    &rt::text(&[&"\"", &sample, &"\""])
                ),
                FaultKind::Runtime
            ));
        }
        for (plain, sample) in [
            (Str::lit("%%"), Str::lit("%")),
            (Str::lit("%x"), Str::lit("03/05/15")),
            (Str::lit("%X"), Str::lit("01:02:03")),
            (Str::lit("%c"), Str::lit("Thu Jan  1 00:00:00 1970")),
            (Str::lit("%z"), Str::lit("+0000")),
        ]
        .iter()
        {
            let _ = r2_run(
                &rt::text(&[&"strptime(\"", &plain, &"\")"]),
                &rt::text(&[&"\"", &sample, &"\""]),
            )?;
        }
        Ok(())
    });
}

#[test]
fn strptime_derives_month_day_weekday_and_day_of_year_including_leap_years_and_weeks() {
    rt::testing::check(|| {
        assert_eq!(
            &*r2_run(r#"strptime("%j")"#, r#""100""#)?,
            "[1900,0,0,0,0,0,8,99]"
        );
        assert_eq!(
            &*r2_run(r#"strptime("%Y %j")"#, r#""2024 060""#)?,
            "[2024,1,29,0,0,0,4,59]"
        );
        assert_eq!(
            &*r2_run(r#"strptime("%Y %j %w")"#, r#""2024 060 4""#)?,
            "[2024,1,29,0,0,0,4,59]"
        );
        assert_eq!(
            &*r2_run(r#"strptime("%Y %j")"#, r#""2024 366""#)?,
            "[2024,11,31,0,0,0,2,365]"
        );
        assert_eq!(
            &*r2_run(r#"strptime("%Y %j")"#, r#""2023 060""#)?,
            "[2023,2,1,0,0,0,3,59]"
        );
        assert_eq!(
            &*r2_run(r#"strptime("%Y %j")"#, r#""1900 060""#)?,
            "[1900,2,1,0,0,0,4,59]"
        );
        assert_eq!(
            &*r2_run(r#"strptime("%Y %j")"#, r#""2000 060""#)?,
            "[2000,1,29,0,0,0,2,59]"
        );
        // Non-leap %j = 366 rolls into Jan 1 of the next year when month and day are unset.
        assert_eq!(
            &*r2_run(r#"strptime("%Y %j")"#, r#""2023 366""#)?,
            "[2024,0,1,0,0,0,1,0]"
        );
        assert_eq!(
            &*r2_run(r#"strptime("%Y %j") | mktime"#, r#""2023 366""#)?,
            "1704067200"
        );
        assert_eq!(
            &*r2_run(r#"strptime("%Y %j") | strftime("%F")"#, r#""2023 366""#)?,
            r#""2024-01-01""#
        );
        // %j only fills missing month/day and keeps year when month or day is explicit.
        assert_eq!(
            &*r2_run(r#"strptime("%Y %m %j")"#, r#""2024 05 060""#)?,
            "[2024,4,29,0,0,0,3,59]"
        );
        assert_eq!(
            &*r2_run(r#"strptime("%Y %m %j")"#, r#""2023 05 366""#)?,
            "[2023,4,1,0,0,0,1,365]"
        );
        assert_eq!(
            &*r2_run(r#"strptime("%Y")"#, r#""2024""#)?,
            "[2024,0,0,0,0,0,0,-1]"
        );
        assert_eq!(
            &*r2_run(r#"strptime("%Y-%m-%d %w")"#, r#""2024-01-01 5""#)?,
            "[2024,0,1,0,0,0,5,0]"
        );
        // %U (Sunday-based) and %W (Monday-based) with weekday, including boundary rollovers.
        assert_eq!(
            &*r2_run(r#"strptime("%Y %U %w")"#, r#""2023 01 0""#)?,
            "[2023,0,1,0,0,0,0,0]"
        );
        assert_eq!(
            &*r2_run(r#"strptime("%Y %W %w")"#, r#""2023 00 0""#)?,
            "[2023,0,1,0,0,0,0,0]"
        );
        assert_eq!(
            &*r2_run(r#"strptime("%Y %W %w")"#, r#""2023 01 1""#)?,
            "[2023,0,2,0,0,0,1,1]"
        );
        assert_eq!(
            &*r2_run(r#"strptime("%Y %U %w")"#, r#""2024 00 1""#)?,
            "[2024,0,1,0,0,0,1,0]"
        );
        assert_eq!(
            &*r2_run(r#"strptime("%Y %U %w")"#, r#""2024 01 0""#)?,
            "[2024,0,7,0,0,0,0,6]"
        );
        assert_eq!(
            &*r2_run(r#"strptime("%Y %W %u")"#, r#""2024 01 1""#)?,
            "[2024,0,1,0,0,0,1,0]"
        );
        assert_eq!(
            &*r2_run(r#"strptime("%Y %W %u")"#, r#""2024 01 7""#)?,
            "[2024,0,7,0,0,0,0,6]"
        );
        assert_eq!(
            &*r2_run(r#"strptime("%Y %W %w")"#, r#""2024 53 1""#)?,
            "[2024,11,30,0,0,0,1,364]"
        );
        assert_eq!(
            &*r2_run(r#"strptime("%Y %U %a")"#, r#""2025 00 Wed""#)?,
            "[2025,0,1,0,0,0,3,0]"
        );
        assert_eq!(
            &*r2_run(r#"strptime("%Y %U %w")"#, r#""2024 00 0""#)?,
            "[2023,11,31,0,0,0,0,364]"
        );
        assert_eq!(
            &*r2_run(r#"strptime("%Y %W %w")"#, r#""2023 00 6""#)?,
            "[2022,11,31,0,0,0,6,364]"
        );
        assert_eq!(
            &*r2_run(r#"strptime("%Y %W %w")"#, r#""2024 53 5""#)?,
            "[2025,0,3,0,0,0,5,2]"
        );
        assert_eq!(
            &*r2_run(r#"strptime("%U")"#, r#""10""#)?,
            "[1900,0,0,0,0,0,8,367]"
        );
        Ok(())
    });
}

#[test]
fn strptime_epoch_s_handles_utc_bounds_later_overrides_and_rejects_invalid_inputs() {
    rt::testing::check(|| {
        assert_eq!(
            &*r2_run(r#"strptime("%s")"#, r#""0""#)?,
            "[1970,0,1,0,0,0,4,0]"
        );
        assert_eq!(
            &*r2_run(r#"strptime("%s")"#, r#""000000000000000000000000""#)?,
            "[1970,0,1,0,0,0,4,0]"
        );
        assert_eq!(
            &*r2_run(r#"strptime("%s")"#, r#""1425524467""#)?,
            "[2015,2,5,3,1,7,4,63]"
        );
        assert_eq!(
            &*r2_run(r#"strptime("%s")"#, r#""67768036191676799""#)?,
            "[2147485547,11,31,23,59,59,3,364]"
        );
        assert_eq!(
            &*r2_run(r#"strptime("%s")"#, r#""0 tail""#)?,
            r#"[1970,0,1,0,0,0,4,0," tail"]"#
        );
        assert_eq!(&*r2_run(r#"strptime("%s %p")[3]"#, r#""0 PM""#)?, "0");
        assert_eq!(
            &*r2_run(r#"strptime("%s %d")"#, r#""0 05""#)?,
            "[1970,0,5,0,0,0,1,4]"
        );
        assert_eq!(
            &*r2_run(r#"strptime("%s %d")"#, r#""0 15""#)?,
            "[1970,0,15,0,0,0,4,14]"
        );
        // Epoch-populated month/day do not block later %j, %U, or %W derivation.
        assert_eq!(
            &*r2_run(r#"strptime("%s %Y %j")"#, r#""0 2024 060""#)?,
            "[2024,1,29,0,0,0,4,59]"
        );
        assert_eq!(
            &*r2_run(r#"strptime("%s %j")"#, r#""0 060""#)?,
            "[1970,2,1,0,0,0,0,59]"
        );
        assert_eq!(
            &*r2_run(r#"strptime("%s %Y %W %w")"#, r#""0 2024 01 1""#)?,
            "[2024,0,1,0,0,0,1,0]"
        );
        assert_eq!(
            &*r2_run(r#"strptime("%s %Y %W %w")"#, r#""0 2024 02 3""#)?,
            "[2024,0,10,0,0,0,3,9]"
        );
        assert_eq!(
            &*r2_run(r#"strptime("%s %Y %U %w")"#, r#""0 2024 01 0""#)?,
            "[2024,0,7,0,0,0,0,6]"
        );
        for &bad in [
            "-1",
            "+0",
            " 0",
            "",
            "67768036191676800",
            "72057594037927937",
            "99999999999999999999999999",
        ]
        .iter()
        {
            assert!(matches!(
                fault_kind(r#"strptime("%s")"#, &rt::text(&[&"\"", &bad, &"\""])),
                FaultKind::Runtime
            ));
        }
        Ok(())
    });
}

#[test]
fn strptime_z_and_z_validate_and_consume_without_shifting_fields() {
    rt::testing::check(|| {
        assert_eq!(
            &*r2_run(r#"strptime("%H %z")"#, r#""10 Z""#)?,
            "[1900,0,0,10,0,0,8,367]"
        );
        for &ok in ["  Z", "+05", "-08", "+0530", "-05:59", "+2500"].iter() {
            assert_eq!(
                &*r2_run(r#"strptime("%z")"#, &rt::text(&[&"\"", &ok, &"\""]))?,
                "[1900,0,0,0,0,0,8,367]"
            );
        }
        assert_eq!(
            &*r2_run(r#"strptime("%z:x")"#, r#""+05:x""#)?,
            "[1900,0,0,0,0,0,8,367]"
        );
        assert_eq!(
            &*r2_run(r#"strptime("%z:")"#, r#""+05:""#)?,
            "[1900,0,0,0,0,0,8,367]"
        );
        assert_eq!(
            &*r2_run(r#"strptime("%z")"#, r#""+05 extra""#)?,
            r#"[1900,0,0,0,0,0,8,367," extra"]"#
        );
        for &bad in [
            "", "z", "+", "+5", "+053", "+05:3", "+0560", "+05:60", "+05:99", "+0a",
        ]
        .iter()
        {
            assert!(matches!(
                fault_kind(r#"strptime("%z")"#, &rt::text(&[&"\"", &bad, &"\""])),
                FaultKind::Runtime
            ));
        }
        assert!(matches!(
            fault_kind(r#"strptime("%z%d")"#, r#""+053""#),
            FaultKind::Runtime
        ));
        assert_eq!(
            &*r2_run(r#"strptime("%H %Z")"#, r#""10 UTC""#)?,
            "[1900,0,0,10,0,0,8,367]"
        );
        assert_eq!(
            &*r2_run(r#"strptime("%Z")"#, r#""  America/New_York""#)?,
            "[1900,0,0,0,0,0,8,367]"
        );
        assert_eq!(
            &*r2_run(r#"strptime("%Z")"#, r#""""#)?,
            "[1900,0,0,0,0,0,8,367]"
        );
        assert_eq!(
            &*r2_run(r#"strptime("%Z")"#, r#""PST tail""#)?,
            r#"[1900,0,0,0,0,0,8,367," tail"]"#
        );
        Ok(())
    });
}

#[test]
fn strptime_rejects_non_string_arguments_unknown_specifiers_and_truncated_inputs() {
    rt::testing::check(|| {
        assert_eq!(
            &*strptime_err(r#"strptime("%F")"#, "123"),
            "strptime/1 requires string inputs and arguments"
        );
        assert_eq!(
            &*strptime_err(r#"strptime("%F")"#, "null"),
            "strptime/1 requires string inputs and arguments"
        );
        assert_eq!(
            &*strptime_err(r"strptime(123)", r#""2024-01-01""#),
            "strptime/1 requires string inputs and arguments"
        );
        assert_eq!(
            &*strptime_err(r"strptime(null)", r#""2024-01-01""#),
            "strptime/1 requires string inputs and arguments"
        );
        assert_eq!(
            &*strptime_err(r#"strptime("%q")"#, r#""q""#),
            r#"date "q" does not match format "%q""#
        );
        assert_eq!(
            &*strptime_err(r#"strptime("%P")"#, r#""am""#),
            r#"date "am" does not match format "%P""#
        );
        assert_eq!(
            &*strptime_err(r#"strptime("%F")"#, r#""2024-01""#),
            r#"date "2024-01" does not match format "%F""#
        );
        assert_eq!(
            &*strptime_err(r#"strptime("%%")"#, r#""""#),
            r#"date "" does not match format "%%""#
        );
        Ok(())
    });
}
