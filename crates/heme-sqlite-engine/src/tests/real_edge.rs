use super::*;

pub fn fmt_lit(x: f64) -> Str {
    let mut out = Bytes::with_capacity(32);
    fmt_real_literal(x, &mut out);
    bytes_to_str(&out).unwrap_or_default()
}

pub fn bound_real_is(sql: &str, bits: u64, expected: &[u8]) -> Result<bool, Error> {
    let db = Database::open_writer("/db", "")?;
    let mut db_scope = Scoped::new(db, Database::close);
    let db = &mut *db_scope;
    let mut st = db.prepare(sql)?;
    let mut stepped = false;
    let mut ok = false;
    let run = 'try_1: {
        match st.bind(1, &OwnedVal::Real(f64::from_bits(bits))) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        if (match st.step(db) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        }) == StepResult::Row
        {
            stepped = true;
            ok = text_is(
                match st.column(0) {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                },
                expected,
            );
        }
        Ok(())
    };
    checked_finish(st, db)?;
    if let Err(e) = run {
        return Err(e);
    }
    Ok(stepped && ok)
}

#[test]
fn fmt_real_literal_spells_infinities_like_quote_while_fmt_real_keeps_inf() -> TestResult {
    assert_eq!(&*fmt_lit(f64::INFINITY), "9.0e+999");
    assert_eq!(&*fmt_lit(-f64::INFINITY), "-9.0e+999");
    assert_eq!(&*fmt_lit(0.0), "0.0");
    assert_eq!(&*fmt_lit(-0.0), "0.0");
    assert_eq!(&*fmt_lit(1.5), "1.5");
    assert_eq!(&*fmt_lit(9007199254740992.0), "9007199254740992.0");
    assert_eq!(&*fmt_lit(1e308), "1.0e+308");
    assert_eq!(&*fmt_lit(-1e308), "-1.0e+308");
    assert_eq!(&*fmt_lit(f64::from_bits(1)), "4.9406564584124654e-324");
    assert_eq!(&*fmt_one(f64::INFINITY), "Inf");
    assert_eq!(&*fmt_one(-f64::INFINITY), "-Inf");
    Ok(())
}

#[test]
fn quote_formats_infinities_as_9_0e_999_while_cast_as_text_stays_inf() -> TestResult {
    {
        let _fs = MemRoot::new();

        let q1 = drop_script(
            "SELECT quote(1e999), quote(-1e999), quote(0.0), quote(-0.0), quote(1.5), quote(9007199254740992.0), quote(1e999 - 1e999)",
        )?;
        assert_eq!(
            &*q1,
            "9.0e+999\t-9.0e+999\t0.0\t0.0\t1.5\t9007199254740992.0\tNULL\n"
        );
        let q2 = drop_script(
            "SELECT quote(1e308), quote(-1e308), quote(5e-324), CAST(1e999 AS TEXT), CAST(-1e999 AS TEXT), CAST(-0.0 AS TEXT)",
        )?;
        assert_eq!(
            &*q2,
            "1.0e+308\t-1.0e+308\t4.9406564584124654e-324\tInf\t-Inf\t0.0\n"
        );
        assert!(bound_real_is(
            "SELECT quote(?1)",
            0x8000_0000_0000_0000,
            b"0.0"
        )?);
        assert!(bound_real_is(
            "SELECT quote(?1)",
            0x7ff0_0000_0000_0000,
            b"9.0e+999"
        )?);
        assert!(bound_real_is(
            "SELECT quote(?1)",
            0xfff0_0000_0000_0000,
            b"-9.0e+999"
        )?);
        assert!(bound_real_is(
            "SELECT quote(?1)",
            0x7ff8_0000_0000_0000,
            b"NULL"
        )?);
        Ok(())
    }
}

#[test]
fn json1_formats_infinities_and_negative_zero_like_sqlite_3_55_0() -> TestResult {
    {
        let _fs = MemRoot::new();

        let j1 = drop_script(
            "SELECT json(1e999), json(-1e999), json('9e999'), json('-9e999'), json('9.0e+999'), json(0.0), json(-0.0)",
        )?;
        assert_eq!(&*j1, "9e999\t-9e999\t9e999\t-9e999\t9.0e+999\t0.0\t0.0\n");
        let j2 = drop_script(
            "SELECT json('Inf'), json('-Inf'), json('+Inf'), json('inf'), json('INFINITY')",
        )?;
        assert_eq!(&*j2, "9e999\t-9e999\t9e999\t9e999\t9e999\n");
        assert!(matches!(
            drop_script("SELECT json('Infi')"),
            Err(Error::Sql(..))
        ));
        let j3 = drop_script(
            "SELECT json_quote(1e999), json_quote(-1e999), json_quote(0.0), json_quote(-0.0), json_array(1e999, -1e999, 0.0, -0.0)",
        )?;
        assert_eq!(
            &*j3,
            "9.0e+999\t-9.0e+999\t0.0\t0.0\t[9.0e+999,-9.0e+999,0.0,0.0]\n"
        );
        let j4 = drop_script(
            "SELECT json_object('a', 1e999, 'b', -1e999, 'c', -0.0), json_insert('{}', '$.a', 1e999, '$.b', -1e999)",
        )?;
        assert_eq!(
            &*j4,
            "{\"a\":9.0e+999,\"b\":-9.0e+999,\"c\":0.0}\t{\"a\":9e999,\"b\":-9e999}\n"
        );
        let j5 = drop_script(
            "SELECT json_set('{}', '$.a', 1e999), json_replace('{\"a\":1}', '$.a', 1e999), json_set('1', '$', json_quote(1e999)), json_array(json(1e999))",
        )?;
        assert_eq!(&*j5, "{\"a\":9e999}\t{\"a\":9e999}\t9.0e+999\t[9e999]\n");
        let j6 = drop_script(
            "SELECT json_patch('{}', json_object('a', 1e999)), json_patch('{}', 1e999)",
        )?;
        assert_eq!(&*j6, "{\"a\":9.0e+999}\t9e999\n");
        let j7 = drop_script(
            "SELECT json_extract(json_array(1e999, -1e999), '$[0]'), json_extract(json_array(1e999, -1e999), '$[1]'), json_type(json_array(1e999), '$[0]'), json_type(1e999), json_error_position(1e999)",
        )?;
        assert_eq!(&*j7, "Inf\t-Inf\treal\treal\t0\n");
        let j8 = drop_script(
            "SELECT json_valid('9.0e+999'), json_valid('9e999'), json_valid('Inf'), json_valid('Inf', 2), json_valid('Infi', 2), json_valid(1e999), json_valid(1e999, 2)",
        )?;
        assert_eq!(&*j8, "1\t1\t0\t1\t0\t0\t1\n");
        let j9 = drop_script(
            "SELECT json_array(1e308), json_array(-1e308), json_array(5e-324), '{\"Inf\":1,\"9.0e+999\":2}' -> 1e999, 1e999 -> '$', 1e999 ->> '$'",
        )?;
        assert_eq!(
            &*j9,
            "[1.0e+308]\t[-1.0e+308]\t[4.9406564584124654e-324]\t1\t9e999\tInf\n"
        );
        assert!(bound_real_is(
            "SELECT json_quote(?1)",
            0x7ff8_0000_0000_0000,
            b"null"
        )?);
        assert!(bound_real_is(
            "SELECT json_quote(?1)",
            0x8000_0000_0000_0000,
            b"0.0"
        )?);
        assert!(bound_real_is(
            "SELECT json_array(?1)",
            0x7ff0_0000_0000_0000,
            b"[9.0e+999]"
        )?);
        assert!(bound_real_is(
            "SELECT json_set('{}', '$.a', ?1)",
            0x7ff0_0000_0000_0000,
            b"{\"a\":9e999}"
        )?);
        Ok(())
    }
}

#[test]
fn printf_and_format_drop_sign_on_negative_zero_while_keeping_it_on_tiny_negatives() -> TestResult {
    {
        let _fs = MemRoot::new();

        let p_neg = drop_script(
            "SELECT printf('%f|%e|%E|%g|%G|%.0f|%.1f|%.3g|%+g|% g|%#g|%#f|%06.1f|%-6.1f|%+06.1f|%+f|% f', -0.0,-0.0,-0.0,-0.0,-0.0,-0.0,-0.0,-0.0,-0.0,-0.0,-0.0,-0.0,-0.0,-0.0,-0.0,-0.0,-0.0)",
        )?;
        let expected = "0.000000|0.000000e+00|0.000000E+00|0|0|0|0.0|0|+0| 0|0.00000|0.000000|0000.0|0.0   |+000.0|+0.000000| 0.000000\n";
        assert_eq!(&*p_neg, &*expected);
        let p_pos = drop_script(
            "SELECT printf('%f|%e|%E|%g|%G|%.0f|%.1f|%.3g|%+g|% g|%#g|%#f|%06.1f|%-6.1f|%+06.1f|%+f|% f', 0.0,0.0,0.0,0.0,0.0,0.0,0.0,0.0,0.0,0.0,0.0,0.0,0.0,0.0,0.0,0.0,0.0)",
        )?;
        assert_eq!(&*p_pos, &*expected);
        let p_udf = drop_script(
            "SELECT printf('%f|%g|%+g|% g|%.1f|%06.1f', -1e-400, -1e-400, -1e-400, -1e-400, -1e-400, -1e-400)",
        )?;
        assert_eq!(&*p_udf, "0.000000|0|+0| 0|0.0|0000.0\n");
        let p_txt = drop_script("SELECT printf('%f|%g', '-0.0', '-0.0')")?;
        assert_eq!(&*p_txt, "0.000000|0\n");
        let p_tiny = drop_script(
            "SELECT printf('%f|%.0f|%.1f|%06.1f|%-6.1f|%+06.1f', -1e-10, -1e-10, -1e-10, -1e-10, -1e-10, -1e-10)",
        )?;
        assert_eq!(&*p_tiny, "-0.000000|-0|-0.0|-000.0|-0.0  |-000.0\n");
        let p_inf = drop_script(
            "SELECT printf('%f|%e|%E|%g|%G|%+f|% f|%+g|% g|%-6.1f|%10f', 1e999, -1e999, 1e999, 1e999, -1e999, 1e999, 1e999, 1e999, 1e999, 1e999, -1e999)",
        )?;
        assert_eq!(
            &*p_inf,
            "Inf|-Inf|Inf|Inf|-Inf|+Inf| Inf|+Inf| Inf|Inf   |      -Inf\n"
        );
        let f_alias =
            drop_script("SELECT format('%g|%f|%+g|%.0f|%g', -0.0, -0.0, -0.0, -1e-10, -1e999)")?;
        assert_eq!(&*f_alias, "0|0.000000|+0|-0|-Inf\n");
        assert!(bound_real_is(
            "SELECT printf('%f|%g|%+g|%06.1f', ?1, ?1, ?1, ?1)",
            0x8000_0000_0000_0000,
            b"0.000000|0|+0|0000.0"
        )?);
        assert!(bound_real_is(
            "SELECT printf('%f|%g', ?1, ?1)",
            0x7ff8_0000_0000_0000,
            b"0.000000|0"
        )?);
        Ok(())
    }
}

#[test]
fn find_bytes_handles_empty_needle_bounds_overflow_safe_from_and_long_haystacks() -> TestResult {
    assert!(find_bytes(b"hello", b"", 0) == Some(0));
    assert!(find_bytes(b"hello", b"", 5) == Some(5));
    assert!(find_bytes(b"hello", b"lo", 0) == Some(3));
    assert!(find_bytes(b"hello", b"lo", 3) == Some(3));
    assert!(find_bytes(b"hello", b"lo", 4) == None);
    assert!(find_bytes(b"hello", b"lo", 5) == None);
    assert!(find_bytes(b"hello", b"lo", 6) == None);
    assert!(find_bytes(b"hello", b"lo", u64::MAX) == None);
    let mut long = mem_repeat_str(200, b'x');
    long.push_str("needle");
    long.push_str(&mem_repeat_str(50, b'y'));
    assert!(find_bytes(long.as_bytes(), b"needle", 0) == Some(200));
    assert!(find_bytes(long.as_bytes(), b"needle", 200) == Some(200));
    assert!(find_bytes(long.as_bytes(), b"needle", 201) == None);
    assert!(find_bytes(long.as_bytes(), b"missing", 0) == None);
    Ok(())
}

#[test]
fn tanh_saturates_for_large_magnitudes_and_preserves_finite_and_null_edges() -> TestResult {
    {
        let _fs = MemRoot::new();

        let sat = drop_script(
            "SELECT tanh(1000.0), tanh(-1000.0), tanh(20.0), tanh(-20.0), tanh(0.0), tanh(-0.0), tanh(1e308), tanh(-1e308), tanh(1e999), tanh(-1e999)",
        )?;
        assert_eq!(
            &*sat,
            "1.0\t-1.0\t1.0\t-1.0\t0.0\t0.0\t1.0\t-1.0\t1.0\t-1.0\n"
        );
        let meta = drop_script(
            "SELECT typeof(tanh(1000.0)), typeof(tanh(-1000.0)), tanh(NULL) IS NULL, quote(tanh(NULL)), quote(tanh(1e999 - 1e999))",
        )?;
        assert_eq!(&*meta, "real\treal\t1\tNULL\tNULL\n");
        let edge = drop_script(
            "SELECT tanh(19.0) < 1.0, tanh(19.0) > 0.999999999999999, tanh(-19.0) > -1.0, tanh(-19.0) < -0.999999999999999, tanh(19.5) = 1.0, tanh(-19.5) = -1.0",
        )?;
        assert_eq!(&*edge, "1\t1\t1\t1\t1\t1\n");
        let mid = drop_script(
            "SELECT abs(tanh(1.0) - 0.7615941559557649) < 1e-14, abs(tanh(-0.5) + 0.46211715726000974) < 1e-14, tanh(1.0) = -tanh(-1.0)",
        )?;
        assert_eq!(&*mid, "1\t1\t1\n");
        assert!(bound_real_is(
            "SELECT quote(tanh(?1))",
            0x8000_0000_0000_0000,
            b"0.0"
        )?);
        assert!(bound_real_is(
            "SELECT quote(tanh(?1))",
            0x7ff0_0000_0000_0000,
            b"1.0"
        )?);
        assert!(bound_real_is(
            "SELECT quote(tanh(?1))",
            0xfff0_0000_0000_0000,
            b"-1.0"
        )?);
        assert!(bound_real_is(
            "SELECT quote(tanh(?1))",
            0x7ff8_0000_0000_0000,
            b"NULL"
        )?);
        Ok(())
    }
}

#[test]
fn asinh_and_acosh_avoid_cancellation_overflow_and_sign_loss_on_extreme_inputs() -> TestResult {
    {
        let _fs = MemRoot::new();

        let large = drop_script(
            "SELECT abs(asinh(-1e12) + 28.32416829648849) < 1e-12, abs(asinh(1e200) - 461.2101657793691) < 1e-11, abs(asinh(-1e200) + 461.2101657793691) < 1e-11, abs(asinh(1e308) - 709.889355822726) < 1e-11, abs(asinh(-1e308) + 709.889355822726) < 1e-11, abs(acosh(1e200) - 461.2101657793691) < 1e-11, abs(acosh(1e308) - 709.889355822726) < 1e-11",
        )?;
        assert_eq!(&*large, "1\t1\t1\t1\t1\t1\t1\n");
        let mid = drop_script(
            "SELECT abs(asinh(1e8) - 19.11382792451231) < 1e-12, abs(acosh(1e8) - 19.11382792451231) < 1e-12, abs(asinh(1.0) - 0.881373587019543) < 1e-14, abs(acosh(2.0) - 1.3169578969248166) < 1e-14, asinh(1.0) = -asinh(-1.0), asinh(1e-20) = 1e-20, asinh(-1e-20) = -1e-20",
        )?;
        assert_eq!(&*mid, "1\t1\t1\t1\t1\t1\t1\n");
        let edges = drop_script(
            "SELECT acosh(1.0), asinh(0.0), asinh(-0.0), quote(acosh(0.5)), quote(acosh(-1.0)), quote(asinh(NULL)), quote(acosh(NULL)), quote(asinh(1e999 - 1e999)), quote(acosh(1e999 - 1e999))",
        )?;
        assert_eq!(
            &*edges,
            "0.0\t0.0\t0.0\tNULL\tNULL\tNULL\tNULL\tNULL\tNULL\n"
        );
        assert!(bound_real_is(
            "SELECT quote(asinh(?1))",
            0x8000_0000_0000_0000,
            b"0.0"
        )?);
        assert!(bound_real_is(
            "SELECT quote(asinh(?1))",
            0x7ff0_0000_0000_0000,
            b"9.0e+999"
        )?);
        assert!(bound_real_is(
            "SELECT quote(asinh(?1))",
            0xfff0_0000_0000_0000,
            b"-9.0e+999"
        )?);
        assert!(bound_real_is(
            "SELECT quote(asinh(?1))",
            0x7ff8_0000_0000_0000,
            b"NULL"
        )?);
        assert!(bound_real_is(
            "SELECT quote(acosh(?1))",
            0x7ff0_0000_0000_0000,
            b"9.0e+999"
        )?);
        assert!(bound_real_is(
            "SELECT quote(acosh(?1))",
            0xfff0_0000_0000_0000,
            b"NULL"
        )?);
        assert!(bound_real_is(
            "SELECT quote(acosh(?1))",
            0x7ff8_0000_0000_0000,
            b"NULL"
        )?);
        Ok(())
    }
}

#[test]
fn sinh_cosh_atanh_and_near_boundary_asinh_acosh_tanh_avoid_overflow_and_cancellation() -> TestResult
{
    {
        let _fs = MemRoot::new();

        // |x| in (ln(f64::MAX), ln(2 * f64::MAX)) stays finite for sinh/cosh (710.0 overflows naive exp).
        let big = drop_script(
            "SELECT abs(cosh(710.0) - 1.1169973830808555e308) / 1.1169973830808555e308 < 1e-14, abs(sinh(710.0) - 1.1169973830808555e308) / 1.1169973830808555e308 < 1e-14, abs(sinh(-710.0) + 1.1169973830808555e308) / 1.1169973830808555e308 < 1e-14, cosh(-710.0) = cosh(710.0), quote(cosh(711.0)), quote(sinh(711.0)), quote(sinh(-711.0))",
        )?;
        assert_eq!(&*big, "1\t1\t1\t1\t9.0e+999\t9.0e+999\t-9.0e+999\n");
        // Tiny magnitudes preserve precision without catastrophic cancellation.
        let tiny = drop_script(
            "SELECT sinh(1e-20) = 1e-20, sinh(-1e-20) = -1e-20, tanh(1e-20) = 1e-20, tanh(-1e-20) = -1e-20, atanh(1e-20) = 1e-20, atanh(-1e-20) = -1e-20, cosh(1e-20) = 1.0",
        )?;
        assert_eq!(&*tiny, "1\t1\t1\t1\t1\t1\t1\n");
        // Standard values and near-boundary log1p precision (1 + 2^-40 for acosh, 1e-7 for asinh, near +-1 for atanh).
        let mid = drop_script(
            "SELECT abs(sinh(1.0) - 1.1752011936438014) < 1e-14, abs(cosh(1.0) - 1.5430806348152437) < 1e-14, abs(atanh(0.5) - 0.5493061443340549) < 1e-14, abs(atanh(0.999999999999) - 14.162095209226402) < 1e-13, abs(asinh(1e-7) - 9.999999999999984e-8) < 1e-22, abs(acosh(1.0 + 1.0 / 1099511627776.0) - 0.0000013486991523485068) < 1e-20, sinh(1.0) = -sinh(-1.0), atanh(0.5) = -atanh(-0.5)",
        )?;
        assert_eq!(&*mid, "1\t1\t1\t1\t1\t1\t1\t1\n");
        // Domain boundaries, signed zero, infinity, and NaN.
        let edges = drop_script(
            "SELECT quote(atanh(1.0)), quote(atanh(-1.0)), quote(atanh(1.5)), quote(atanh(-1.5)), quote(atanh(NULL)), quote(sinh(NULL)), quote(cosh(NULL)), quote(sinh(0.0)), quote(cosh(0.0)), quote(atanh(0.0))",
        )?;
        assert_eq!(
            &*edges,
            "NULL\tNULL\tNULL\tNULL\tNULL\tNULL\tNULL\t0.0\t1.0\t0.0\n"
        );
        assert!(bound_real_is(
            "SELECT quote(sinh(?1))",
            0x8000_0000_0000_0000,
            b"0.0"
        )?);
        assert!(bound_real_is(
            "SELECT quote(cosh(?1))",
            0x8000_0000_0000_0000,
            b"1.0"
        )?);
        assert!(bound_real_is(
            "SELECT quote(atanh(?1))",
            0x8000_0000_0000_0000,
            b"0.0"
        )?);
        assert!(bound_real_is(
            "SELECT quote(sinh(?1))",
            0x7ff0_0000_0000_0000,
            b"9.0e+999"
        )?);
        assert!(bound_real_is(
            "SELECT quote(sinh(?1))",
            0xfff0_0000_0000_0000,
            b"-9.0e+999"
        )?);
        assert!(bound_real_is(
            "SELECT quote(cosh(?1))",
            0x7ff0_0000_0000_0000,
            b"9.0e+999"
        )?);
        assert!(bound_real_is(
            "SELECT quote(cosh(?1))",
            0xfff0_0000_0000_0000,
            b"9.0e+999"
        )?);
        assert!(bound_real_is(
            "SELECT quote(atanh(?1))",
            0x7ff0_0000_0000_0000,
            b"NULL"
        )?);
        assert!(bound_real_is(
            "SELECT quote(atanh(?1))",
            0xfff0_0000_0000_0000,
            b"NULL"
        )?);
        assert!(bound_real_is(
            "SELECT quote(sinh(?1))",
            0x7ff8_0000_0000_0000,
            b"NULL"
        )?);
        assert!(bound_real_is(
            "SELECT quote(cosh(?1))",
            0x7ff8_0000_0000_0000,
            b"NULL"
        )?);
        assert!(bound_real_is(
            "SELECT quote(atanh(?1))",
            0x7ff8_0000_0000_0000,
            b"NULL"
        )?);
        Ok(())
    }
}

#[test]
fn mod_uses_exact_ieee_remainder_without_quotient_overflow_or_precision_loss() -> TestResult {
    {
        let _fs = MemRoot::new();

        let basic = drop_script(
            "SELECT quote(mod(5, 2)), quote(mod(-5, 2)), quote(mod(5, -2)), quote(mod(-5, -2)), quote(mod(5.5, 2)), quote(mod(1, 0)), quote(mod(1, -0.0)), quote(mod(-0.0, 2.0)), quote(mod(NULL, 2)), quote(mod(2, NULL))",
        )?;
        assert_eq!(
            &*basic,
            "1.0\t-1.0\t1.0\t-1.0\t1.5\tNULL\tNULL\t0.0\tNULL\tNULL\n"
        );
        // Large quotients lose precision under x - trunc(x / y) * y (all three previously returned 0.0).
        let exact = drop_script(
            "SELECT mod(1e17, 3), mod(1e20, 3), mod(1e25, 7), abs(mod(1.0, 0.3) - 0.10000000000000003) < 1e-17",
        )?;
        assert_eq!(&*exact, "1.0\t1.0\t1.0\t1\n");
        // x / y overflows to Inf on (1e308, 1e-308) and trunc(1.0 / Inf) * Inf is NaN; IEEE fmod matches SQLite.
        let extreme = drop_script(
            "SELECT abs(mod(1e308, 1e-308) - 3.4984455462456267e-309) < 1e-322, quote(mod(1.0, 9e999)), quote(mod(1.0, -9e999)), quote(mod(9e999, 1.0)), quote(mod(-9e999, 1.0)), pi() = 3.141592653589793",
        )?;
        assert_eq!(&*extreme, "1\t1.0\t1.0\tNULL\tNULL\t1\n");
        assert!(bound_real_is(
            "SELECT quote(mod(?1, 2.0))",
            0x8000_0000_0000_0000,
            b"0.0"
        )?);
        assert!(bound_real_is(
            "SELECT quote(mod(1.0, ?1))",
            0x7ff0_0000_0000_0000,
            b"1.0"
        )?);
        assert!(bound_real_is(
            "SELECT quote(mod(1.0, ?1))",
            0xfff0_0000_0000_0000,
            b"1.0"
        )?);
        assert!(bound_real_is(
            "SELECT quote(mod(?1, 1.0))",
            0x7ff0_0000_0000_0000,
            b"NULL"
        )?);
        assert!(bound_real_is(
            "SELECT quote(mod(?1, 1.0))",
            0x7ff8_0000_0000_0000,
            b"NULL"
        )?);
        assert!(bound_real_is(
            "SELECT quote(mod(1.0, ?1))",
            0x7ff8_0000_0000_0000,
            b"NULL"
        )?);
        Ok(())
    }
}

#[test]
fn glob_and_not_glob_match_sqlite_3_55_0_on_precedence_collation_and_null() -> TestResult {
    {
        let _fs = MemRoot::new();

        assert_eq!(
            &*drop_script(
                "SELECT 'a7' GLOB 'a[0-9]', glob('a[0-9]', 'a7'), 'a7' NOT GLOB 'a?', 'A' COLLATE NOCASE GLOB 'a'"
            )?,
            "1\t1\t0\t0\n"
        );
        assert_eq!(
            &*drop_script(
                "SELECT NULL GLOB '*', 'x' GLOB NULL, NULL NOT GLOB '*', 'x' NOT GLOB NULL"
            )?,
            "\t\t\t\n"
        );
        assert_eq!(
            &*drop_script("SELECT 'abc' GLOB 'a' || '*' = 1, 0 GLOB 2 < 3, NOT 'abc' GLOB 'z*'")?,
            "1\t0\t1\n"
        );
        assert!(matches!(
            parse_select("SELECT 'a' NOT GLOB 'a' ESCAPE '!'"),
            Err(Error::Sql(15))
        ));
        Ok(())
    }
}

#[test]
fn glob_decodes_malformed_text_and_blobs_like_sqlite_3_55_0() -> TestResult {
    {
        let _fs = MemRoot::new();

        assert_eq!(
            &*drop_script(
                "SELECT X'C261' GLOB '?a', X'FF' GLOB char(65533), X'C22E747874' GLOB '*.txt', glob('[Ã-a]', CAST(X'C3' AS TEXT))"
            )?,
            "1\t1\t1\t0\n"
        );
        assert_eq!(
            &*drop_script(
                "SELECT char(65533) GLOB X'FF', X'FF' GLOB X'5BC35D', 'β' GLOB X'5B612DFF5D', X'FF' GLOB '[Ã-�]'"
            )?,
            "1\t1\t1\t1\n"
        );
        assert_eq!(
            &*drop_script(
                "SELECT X'C2808061' GLOB '?a', X'80' GLOB char(128), X'EDA080' GLOB char(65533)"
            )?,
            "1\t1\t1\n"
        );
        Ok(())
    }
}

#[test]
fn like_and_glob_share_the_50000_byte_pattern_limit_across_entry_points() -> TestResult {
    let exact = vec![b'a'; 50_000];
    let over = vec![b'a'; 50_001];
    assert!(like_match(&exact, &exact, b"")?);
    assert!(!like_match(b"b", &exact, b"")?);
    assert!(glob_match(&exact, &exact)?);
    assert!(!glob_match(b"b", &exact)?);
    assert!(matches!(
        like_match(b"a", &over, b""),
        Err(Error::ResourceLimit)
    ));
    assert!(matches!(glob_match(b"a", &over), Err(Error::ResourceLimit)));
    {
        let _fs = MemRoot::new();

        let ok = drop_script(
            "SELECT 'a' LIKE printf('%.50000c', 'a'), like(printf('%.50000c', 'a'), 'a'), 'a' LIKE printf('%.50000c', 'a') ESCAPE '!', glob(printf('%.50000c', 'a'), 'a')",
        )?;
        assert_eq!(&*ok, "0\t0\t0\t0\n");
        assert!(matches!(
            drop_script("SELECT 'a' LIKE printf('%.50001c', 'a')"),
            Err(Error::ResourceLimit)
        ));
        assert!(matches!(
            drop_script("SELECT like(printf('%.50001c', 'a'), 'a')"),
            Err(Error::ResourceLimit)
        ));
        assert!(matches!(
            drop_script("SELECT 'a' LIKE printf('%.50001c', 'a') ESCAPE '!'"),
            Err(Error::ResourceLimit)
        ));
        assert!(matches!(
            drop_script("SELECT glob(printf('%.50001c', 'a'), 'a')"),
            Err(Error::ResourceLimit)
        ));
        assert!(matches!(
            drop_script("SELECT 'a' GLOB printf('%.50001c', 'a')"),
            Err(Error::ResourceLimit)
        ));
        assert!(matches!(
            drop_script("SELECT NULL NOT GLOB printf('%.50001c', 'a')"),
            Err(Error::ResourceLimit)
        ));
        assert!(matches!(
            drop_script("SELECT glob(zeroblob(50001), 'a')"),
            Err(Error::ResourceLimit)
        ));
        Ok(())
    }
}

#[test]
fn json1_simd_string_scanner_handles_plain_escaped_json5_single_quoted_tail_and_error_cases()
-> TestResult {
    {
        let _fs = MemRoot::new();

        let s32 = Str::lit("01234567890123456789012345678901");
        let s33 = Str::lit("012345678901234567890123456789012");
        let s40 = Str::lit("0123456789012345678901234567890123456789");
        let s64 = Str::from(format!("{s32}{s32}"));
        let s65 = Str::from(format!("{s32}{s33}"));
        assert_eq!(
            &*write_test_script(&Str::from(format!(
                "SELECT json('{{\"a\":\"{s32}\",\"b\":\"{s33}\",\"c\":\"{s40}\"}}')"
            )))?,
            &*Str::from(format!(
                "{{\"a\":\"{s32}\",\"b\":\"{s33}\",\"c\":\"{s40}\"}}\n"
            ))
        );
        assert_eq!(
            &*write_test_script(&Str::from(format!(
                "SELECT json_extract('{{\"a\":\"{s64}\",\"b\":\"{s65}\"}}', '$.b')"
            )))?,
            &*Str::from(format!("{s65}\n"))
        );
        // Multiple plain runs separated by escapes (SQLite keeps backslashes verbatim inside '...').
        assert_eq!(
            &*write_test_script(&Str::from(format!(
                "SELECT json('{{\"k\":\"{s40}\\n{s40}\\\"{s40}\"}}')"
            )))?,
            &*Str::from(format!("{{\"k\":\"{s40}\\n{s40}\\\"{s40}\"}}\n"))
        );
        assert_eq!(
            &*write_test_script(&Str::from(format!(
                "SELECT json_extract('{{\"k\":\"{s40}\\t{s40}\"}}', '$.k')"
            )))?,
            &*Str::from(format!("{s40}\t{s40}\n"))
        );
        // JSON5 single-quoted string with unescaped double quote at tail offset 35 (35 digits before '"') and escape inside >=32 B run.
        assert_eq!(
            &*write_test_script(&Str::from(format!(
                "SELECT json('{{k:''01234567890123456789012345678901234\"6789'',e:''{s33}\\n{s33}''}}')"
            )))?,
            &*Str::from(format!(
                "{{\"k\":\"01234567890123456789012345678901234\\\"6789\",\"e\":\"{s33}\\n{s33}\"}}\n"
            ))
        );
        // Surrogate pair and lone high surrogate followed by a plain run (prev_hi reset).
        assert_eq!(
            &*write_test_script(&Str::from(format!(
                "SELECT json_extract('{{\"k\":\"{s33}\\uD83D\\uDE00{s33}\"}}', '$.k')"
            )))?,
            &*Str::from(format!("{s33}\u{1F600}{s33}\n"))
        );
        assert_eq!(
            &*write_test_script(&Str::from(format!(
                "SELECT json('{{\"k\":\"\\uD83D{s33}\\uDE00\"}}')"
            )))?,
            &*Str::from(format!("{{\"k\":\"\\uD83D{s33}\\uDE00\"}}\n"))
        );
        // j_fast_skip_str / json_valid: valid with escapes at SIMD boundaries; invalid with raw control in first block (off 5) and overlap tail (off 37).
        assert_eq!(
            &*write_test_script(&Str::from(format!(
                "SELECT json_valid('\"{s32}\\n{s33}\"'), json_valid('\"01234' || char(1) || '{s40}\"'), json_valid('\"{s33}0123' || char(1) || 'xy\"')"
            )))?,
            "1\t0\t0\n"
        );
        Ok(())
    }
}

#[test]
fn glob_match_charges_bracket_scans_against_pattern_step_limit_and_keeps_bracket_edges()
-> TestResult {
    assert!(!glob_match(b"a", b"[abc")?);
    assert!(!glob_match(b"[abc", b"[abc")?);
    assert!(!glob_match(b"b", b"[^a")?);
    assert!(!glob_match(b"]", b"[]")?);
    assert!(!glob_match(b"a", b"[")?);
    assert!(!glob_match(b"a", b"[^a]")?);
    assert!(glob_match(b"b", b"[^a]")?);
    assert!(!glob_match(b"m", b"[^a-z]")?);
    assert!(glob_match(b"A", b"[^a-z]")?);
    assert!(glob_match(b"a", b"[a-z]")?);
    assert!(glob_match(b"m", b"[a-z]")?);
    assert!(glob_match(b"z", b"[a-z]")?);
    assert!(!glob_match(b"A", b"[a-z]")?);
    assert!(glob_match(b"-", b"[-a]")?);
    assert!(glob_match(b"-", b"[a-]")?);
    assert!(glob_match(b"]", b"[]a]")?);
    assert!(glob_match(b"a", b"[]a]")?);
    assert!(!glob_match(b"b", b"[]a]")?);
    assert!(!glob_match(b"]", b"[^]a]")?);
    assert!(glob_match(b"b", b"[^]a]")?);
    // Direct glob_bracket budget boundaries and early exit after locating ']'.
    let mut s_ok: u64 = 0;
    let r_hit = glob_bracket(b'a' as u32, b"[abbbbb]", 0, &mut s_ok, 8)?;
    let ok_hit = match r_hit {
        Some((h, nxt)) => h && nxt == 8,
        None => false,
    };
    assert!(ok_hit && s_ok == 8);
    let mut s_neg: u64 = 0;
    let r_neg = glob_bracket(b'a' as u32, b"[^abbbbb]", 0, &mut s_neg, 8)?;
    let ok_neg = match r_neg {
        Some((h, nxt)) => !h && nxt == 9,
        None => false,
    };
    assert!(ok_neg && s_neg == 8);
    let mut s_over_match: u64 = 0;
    assert!(matches!(
        glob_bracket(b'a' as u32, b"[abbbbb]", 0, &mut s_over_match, 7),
        Err(Error::ResourceLimit)
    ));
    let mut s_over_close: u64 = 0;
    assert!(matches!(
        glob_bracket(b'a' as u32, b"[abbbbb]", 0, &mut s_over_close, 6),
        Err(Error::ResourceLimit)
    ));
    let mut s_unc: u64 = 0;
    let r_unc = glob_bracket(b'a' as u32, b"[abc", 0, &mut s_unc, 3)?;
    let ok_unc = matches!(r_unc, None);
    assert!(ok_unc && s_unc == 3);
    let mut s_unc_over: u64 = 0;
    assert!(matches!(
        glob_bracket(b'a' as u32, b"[abc", 0, &mut s_unc_over, 2),
        Err(Error::ResourceLimit)
    ));
    // Exact step-limit threshold for closed bracket: 2 + 2002 * T vs 1_008_024 + 8 * T.
    let mut pat_closed = Bytes::new();
    pat_closed.extend_from_slice(b"*[");
    push_repeat_byte(&mut pat_closed, b'b', 1000);
    pat_closed.push(b']');
    let t_505 = vec![b'a'; 505];
    let t_506 = vec![b'a'; 506];
    assert!(!glob_match(&t_505, &pat_closed)?);
    assert!(matches!(
        glob_match(&t_506, &pat_closed),
        Err(Error::ResourceLimit)
    ));
    // Unclosed bracket aborts matching immediately without '*' backtracking blowup or ResourceLimit.
    let mut pat_unc = Bytes::new();
    pat_unc.extend_from_slice(b"*[");
    push_repeat_byte(&mut pat_unc, b'b', 1000);
    let t_1015 = vec![b'a'; 1015];
    let t_20000 = vec![b'a'; 20_000];
    assert!(!glob_match(&t_1015, &pat_unc)?);
    assert!(!glob_match(&t_20000, &pat_unc)?);
    // Early break on first matching bracket member charges 2 + 1004 * T vs 1_008_032 + 8 * T.
    let mut pat_early = Bytes::new();
    pat_early.extend_from_slice(b"*[a");
    push_repeat_byte(&mut pat_early, b'b', 999);
    pat_early.extend_from_slice(b"]x");
    let t_900 = vec![b'a'; 900];
    let t_1100 = vec![b'a'; 1100];
    assert!(!glob_match(&t_900, &pat_early)?);
    assert!(matches!(
        glob_match(&t_1100, &pat_early),
        Err(Error::ResourceLimit)
    ));
    {
        let _fs = MemRoot::new();

        let edges = drop_script(
            "SELECT glob('[abc','a'), glob('[abc','[abc'), glob('[^a]','b'), glob('[^a]','a'), glob('[a-z]','m'), glob('[]a]',']'), glob('[]a]','a'), glob('[]a]','b')",
        )?;
        assert_eq!(&*edges, "0\t0\t1\t0\t1\t1\t1\t0\n");
        assert!(matches!(
            drop_script(
                "SELECT glob('*[' || printf('%.4000c', 'b') || ']', printf('%.4000c', 'a'))"
            ),
            Err(Error::ResourceLimit)
        ));
        Ok(())
    }
}

#[test]
fn glob_matches_sqlite_patterncompare_on_unclosed_brackets_leading_ranges_and_utf_8() -> TestResult
{
    // Unclosed '[' never matches literally, directly or behind '*'/'?'/closed classes.
    assert!(!glob_match(b"[", b"[")?);
    assert!(!glob_match(b"[a", b"[a")?);
    assert!(!glob_match(b"a[", b"a[")?);
    assert!(!glob_match(b"a[b", b"a[b")?);
    assert!(!glob_match(b"a[", b"*[")?);
    assert!(!glob_match(b"a[^", b"a[^")?);
    assert!(!glob_match(b"a", b"[^")?);
    assert!(!glob_match(b"[^a", b"[^a")?);
    assert!(!glob_match(b"[]", b"[]")?);
    assert!(!glob_match(b"[^]", b"[^]")?);
    assert!(!glob_match(b"a", b"[^]")?);
    assert!(!glob_match(b"x[a", b"*[a")?);
    assert!(!glob_match(b"x[a", b"?[a")?);
    assert!(!glob_match(b"[[a", b"[[a")?);
    assert!(!glob_match(b"a[b", b"[a][b")?);
    assert!(!glob_match(b"", b"[a")?);
    assert!(!glob_match(b"axby[c", b"a*b*[c")?);
    assert!(glob_match(b"axbyc", b"a*b*[c]")?);
    // Leading ']' after '[' or '[^' is literal and cannot start a range (e.g. '[]-z]').
    assert!(glob_match(b"]", b"[]-z]")?);
    assert!(glob_match(b"-", b"[]-z]")?);
    assert!(glob_match(b"z", b"[]-z]")?);
    assert!(!glob_match(b"a", b"[]-z]")?);
    assert!(!glob_match(b"^", b"[]-z]")?);
    assert!(glob_match(b"a", b"[^]-z]")?);
    assert!(!glob_match(b"]", b"[^]-z]")?);
    assert!(!glob_match(b"-", b"[^]-z]")?);
    assert!(glob_match(b"]", b"[]-]")?);
    assert!(glob_match(b"-", b"[]-]")?);
    assert!(!glob_match(b"a", b"[]-]")?);
    assert!(glob_match(b"a", b"[^]-]")?);
    // Reversed, chained, and edge '-' ranges follow SQLite prior_c semantics.
    assert!(!glob_match(b"a", b"a[z-a]")?);
    assert!(glob_match(b"az", b"a[z-a]")?);
    assert!(!glob_match(b"aa", b"a[z-a]")?);
    assert!(!glob_match(b"am", b"a[z-a]")?);
    assert!(!glob_match(b"az", b"a[^z-a]")?);
    assert!(glob_match(b"am", b"a[^z-a]")?);
    assert!(glob_match(b"a", b"[a--z]")?);
    assert!(!glob_match(b"-", b"[a--z]")?);
    assert!(!glob_match(b"b", b"[a--z]")?);
    assert!(glob_match(b"z", b"[a--z]")?);
    assert!(glob_match(b"b", b"[a-c-e-g]")?);
    assert!(glob_match(b"-", b"[a-c-e-g]")?);
    assert!(!glob_match(b"d", b"[a-c-e-g]")?);
    assert!(glob_match(b"f", b"[a-c-e-g]")?);
    assert!(glob_match(b"0", b"[--z]")?);
    assert!(glob_match(b"-", b"[---]")?);
    assert!(!glob_match(b"a", b"[---]")?);
    {
        let _fs = MemRoot::new();

        let repro = drop_script(
            "SELECT glob('[abc', '[abc'), glob('a[', 'a['), glob('a[b', 'a[b'), glob('*[', 'a['), glob('a[^', 'a[^'), glob('[a', '[a'), glob('[', '['), glob('[^', 'a'), glob('[^a', 'b'), glob('[^a', '[^a')",
        )?;
        assert_eq!(&*repro, "0\t0\t0\t0\t0\t0\t0\t0\t0\t0\n");
        let rbr = drop_script(
            "SELECT glob('[]a]', ']'), glob('[]a]', 'a'), glob('[]', ']'), glob('[]', '[]'), glob('[^]', 'a'), glob('[^]', ']'), glob('[^]a]', 'b'), glob('[^]a]', ']'), glob('[]-z]', ']'), glob('[]-z]', '-'), glob('[]-z]', 'a'), glob('[^]-z]', 'a')",
        )?;
        assert_eq!(&*rbr, "1\t1\t0\t0\t0\t0\t1\t0\t1\t1\t0\t1\n");
        let ranges = drop_script(
            "SELECT glob('a[z-a]', 'a'), glob('a[z-a]', 'az'), glob('a[z-a]', 'aa'), glob('[a-]', '-'), glob('[-a]', '-'), glob('[a--z]', 'a'), glob('[a--z]', '-'), glob('[a--z]', 'z'), glob('[a-c-e-g]', '-'), glob('[a-c-e-g]', 'd'), glob('[a-c-e-g]', 'f'), glob('[\\]', '\\')",
        )?;
        assert_eq!(&*ranges, "0\t1\t0\t1\t1\t1\t0\t1\t1\t0\t1\t1\n");
        let utf8 = drop_script(
            "SELECT glob('[éü]', 'é'), glob('[é', '[é'), glob('[é', 'é'), glob('[^é', 'a'), glob('[]é]', ']'), glob('[]é]', 'é'), glob('[α-ω]', 'β'), glob('[ω-α]', 'ω'), glob('[ω-α]', 'α'), glob('[😀-🙏]', '😁'), glob('[😀', '[😀')",
        )?;
        assert_eq!(&*utf8, "1\t0\t0\t0\t1\t1\t1\t1\t0\t1\t0\n");
        let nulls_and_fast = drop_script(
            "SELECT glob(NULL, '[a'), glob('[a', NULL), glob(NULL, NULL), glob(CAST(x'5b005d' AS TEXT), '['), glob('*[' || printf('%.20000c', 'b'), printf('%.20000c', 'a')), glob('*[a-z0-9]', printf('%.260000c', '!') || 'a')",
        )?;
        assert_eq!(&*nulls_and_fast, "\t\t\t0\t0\t1\n");
        Ok(())
    }
}

#[test]
fn like_match_fast_contains_enforces_pattern_step_limit_and_keeps_case_insensitive_parity()
-> TestResult {
    assert!(like_match(b"Hello World", b"%LLO wOR%", b"")?);
    assert!(!like_match(b"Hello World", b"%LLO xOR%", b"")?);
    assert!(like_match(b"abcdef", b"%AB%", b"")?);
    assert!(like_match(b"abcdef", b"%EF%", b"")?);
    assert!(like_match(b"abcdef", b"%F%", b"")?);
    assert!(!like_match(b"abcdef", b"%Z%", b"")?);
    // Direct like_eq_ci_budget accounting across 32-byte, 16-byte, and scalar paths.
    let a50 = vec![b'a'; 50];
    let mut b50 = vec![b'A'; 50];
    let mut rem: u64 = 50;
    let r_eq = like_eq_ci_budget(&a50, 0, &b50, &mut rem);
    assert!(matches!(r_eq, Some(true)) && rem == 0);
    rem = 49;
    let r_short = like_eq_ci_budget(&a50, 0, &b50, &mut rem);
    assert!(matches!(r_short, None) && rem == 0);
    b50[49] = b'b';
    rem = 50;
    let r_tail = like_eq_ci_budget(&a50, 0, &b50, &mut rem);
    assert!(matches!(r_tail, Some(false)) && rem == 0);
    b50[35] = b'b';
    rem = 50;
    let r_16 = like_eq_ci_budget(&a50, 0, &b50, &mut rem);
    assert!(matches!(r_16, Some(false)) && rem == 14);
    rem = 36;
    let r_16_exact = like_eq_ci_budget(&a50, 0, &b50, &mut rem);
    assert!(matches!(r_16_exact, Some(false)) && rem == 0);
    rem = 35;
    let r_16_over = like_eq_ci_budget(&a50, 0, &b50, &mut rem);
    assert!(matches!(r_16_over, None) && rem == 0);
    b50[10] = b'b';
    rem = 50;
    let r_32 = like_eq_ci_budget(&a50, 0, &b50, &mut rem);
    assert!(matches!(r_32, Some(false)) && rem == 39);
    rem = 11;
    let r_32_exact = like_eq_ci_budget(&a50, 0, &b50, &mut rem);
    assert!(matches!(r_32_exact, Some(false)) && rem == 0);
    rem = 10;
    let r_32_over = like_eq_ci_budget(&a50, 0, &b50, &mut rem);
    assert!(matches!(r_32_over, None) && rem == 0);
    // Early inner mismatch charges only compared bytes, not full needle length.
    let mut pat_benign = Bytes::new();
    pat_benign.extend_from_slice(b"%a");
    push_repeat_byte(&mut pat_benign, b'b', 4000);
    pat_benign.extend_from_slice(b"a%");
    let hay_40k = vec![b'a'; 40_000];
    assert!(!like_match(&hay_40k, &pat_benign, b"")?);
    // Exact ASCII threshold: 1001 * (T - 1001) vs 1_008_032 + 8 * T (T=2024 fits, T=2025 trips).
    let mut pat_1k = Bytes::new();
    pat_1k.push(b'%');
    push_repeat_byte(&mut pat_1k, b'a', 1000);
    pat_1k.extend_from_slice(b"ba%");
    let t_2024 = vec![b'A'; 2024];
    let t_2025 = vec![b'A'; 2025];
    assert!(!like_match(&t_2024, &pat_1k, b"")?);
    assert!(matches!(
        like_match(&t_2025, &pat_1k, b""),
        Err(Error::ResourceLimit)
    ));
    let mut t_match = Bytes::new();
    push_repeat_byte(&mut t_match, b'A', 1500);
    t_match.extend_from_slice(b"bA");
    assert!(like_match(&t_match, &pat_1k, b"")?);
    // Valid non-ASCII UTF-8 contains fast path also enforces pattern_step_limit.
    let mut pat_u8 = Bytes::new();
    pat_u8.push(b'%');
    for _ in 0..1000u64 {
        pat_u8.push(0xc3);
        pat_u8.push(0xa9);
    }
    pat_u8.extend_from_slice(b"xx");
    pat_u8.push(0xc3);
    pat_u8.push(0xa9);
    pat_u8.push(b'%');
    let mut hay_u8 = Bytes::new();
    for _ in 0..1500u64 {
        hay_u8.push(0xc3);
        hay_u8.push(0xa9);
    }
    assert!(!like_match(&hay_u8, &pat_u8, b"")?);
    for _ in 0..100u64 {
        hay_u8.push(0xc3);
        hay_u8.push(0xa9);
    }
    assert!(matches!(
        like_match(&hay_u8, &pat_u8, b""),
        Err(Error::ResourceLimit)
    ));
    {
        let _fs = MemRoot::new();

        let ok = drop_script(
            "SELECT printf('%.2024c', 'A') LIKE '%' || printf('%.1000c', 'a') || 'ba%', printf('%.1000c', 'A') || 'BA' LIKE '%' || printf('%.1000c', 'a') || 'ba%'",
        )?;
        assert_eq!(&*ok, "0\t1\n");
        assert!(matches!(
            drop_script(
                "SELECT printf('%.2025c', 'a') LIKE '%' || printf('%.1000c', 'a') || 'ba%'"
            ),
            Err(Error::ResourceLimit)
        ));
        assert!(matches!(
            drop_script(
                "SELECT printf('%.40000c', 'a') LIKE '%' || printf('%.4000c', 'a') || 'ba%'"
            ),
            Err(Error::ResourceLimit)
        ));
        assert!(matches!(
            drop_script(
                "SELECT like('%' || printf('%.1000c', 'a') || 'ba%', printf('%.2025c', 'a'))"
            ),
            Err(Error::ResourceLimit)
        ));
        // Post-NUL bytes neither trigger a false ResourceLimit nor inflate the pre-NUL budget.
        assert_eq!(
            &*drop_script(
                "SELECT (x'6100' || printf('%.4000c', 'a')) LIKE '%' || printf('%.1000c', 'a') || 'ba%'"
            )?,
            "0\n"
        );
        assert!(matches!(
            drop_script(
                "SELECT (printf('%.4000c', 'a') || x'007a') LIKE '%' || printf('%.1000c', 'a') || 'ba%'"
            ),
            Err(Error::ResourceLimit)
        ));
        assert_eq!(
            &*drop_script(
                "SELECT (printf('%.2024c', 'a') || zeroblob(128)) LIKE '%' || printf('%.1000c', 'a') || 'ba%'"
            )?,
            "0\n"
        );
        assert!(matches!(
            drop_script(
                "SELECT (printf('%.2025c', 'a') || zeroblob(128)) LIKE '%' || printf('%.1000c', 'a') || 'ba%'"
            ),
            Err(Error::ResourceLimit)
        ));
        // Short SQL literal contains keeps parity; long SQL literal stays on the budgeted path.
        assert_eq!(
            &*drop_script("SELECT 'hello abc world' LIKE '%abc%', 'hello world' LIKE '%abc%'")?,
            "1\t0\n"
        );
        let mut lit_sql = Bytes::new();
        lit_sql.extend_from_slice(b"SELECT printf('%.2025c', 'a') LIKE '%");
        push_repeat_byte(&mut lit_sql, b'a', 1000);
        lit_sql.extend_from_slice(b"ba%'");
        assert!(matches!(
            drop_script(&bytes_to_str(&lit_sql).unwrap_or_default()),
            Err(Error::ResourceLimit)
        ));
        let _ = drop_script(
            "CREATE TABLE like_lit(c TEXT); INSERT INTO like_lit VALUES (printf('%.2025c', 'a'));",
        )?;
        let mut scan_sql = Bytes::new();
        scan_sql.extend_from_slice(b"SELECT count(*) FROM like_lit WHERE c LIKE '%");
        push_repeat_byte(&mut scan_sql, b'a', 1000);
        scan_sql.extend_from_slice(b"ba%'");
        assert!(matches!(
            drop_script(&bytes_to_str(&scan_sql).unwrap_or_default()),
            Err(Error::ResourceLimit)
        ));
        Ok(())
    }
}

#[test]
fn script_insert_values_parses_standalone_expressions_directly_c123_and_rename_keeps_offsets()
-> TestResult {
    // Direct parse_single_expr checks (bypassing run_statements' `;` splitting and verifying exact Error variants).
    for &bad_sql in [
        "",
        "   ",
        "1;",
        "1 LIMIT 0",
        "1 AS y",
        "1 WHERE 1",
        "DISTINCT 1",
        "ALL 1",
    ]
    .iter()
    {
        assert!(matches!(
            parse_single_expr(bad_sql.as_bytes(), None, SyntaxUse::Direct),
            Err(Error::Sql(..))
        ));
    }
    for &bad_unsup in [
        "count(1 ORDER BY 1)",
        "count(*)",
        "sum(1) OVER ()",
        "(SELECT 1)",
    ]
    .iter()
    {
        assert!(matches!(
            parse_single_expr(bad_unsup.as_bytes(), None, SyntaxUse::Direct),
            Err(Error::Unsupported)
        ));
    }
    // Multi-parameter standalone expression clears Query.parameter per read_syntax_into contract.
    let multi_uses: [SlotUse; 2] = [
        SlotUse {
            at: 0,
            end: 1,
            slot: ParamId { raw: 1 },
        },
        SlotUse {
            at: 4,
            end: 5,
            slot: ParamId { raw: 2 },
        },
    ];
    let multi_q = tuple_scalar(b"? + ?", &multi_uses, 0)?;
    assert!(matches!(multi_q.parameter, None));
    assert!(parse_single_expr(b"? + ?", None, SyntaxUse::Direct).is_err());
    {
        let _fs = MemRoot::new();

        let _ = drop_script("CREATE TABLE v_c123(x INT);")?;
        for &verb in [
            "INSERT INTO",
            "REPLACE INTO",
            "INSERT OR ABORT INTO",
            "INSERT OR IGNORE INTO",
        ]
        .iter()
        {
            for &bad in [
                "(1 LIMIT 0)",
                "(1 LIMIT -1)",
                "(1 LIMIT 1 OFFSET 5)",
                "(DISTINCT 1)",
                "(ALL 1)",
                "(1 GROUP BY 1 HAVING 0)",
                "(1 AS y)",
                "(1 WHERE 1)",
                "(1 ORDER BY 1)",
                "(1 UNION SELECT 2)",
            ]
            .iter()
            {
                assert!(matches!(
                    drop_script(&Str::from(format!("{verb} v_c123 VALUES {bad};"))),
                    Err(Error::Sql(..))
                ));
            }
            for &bad_u in [
                "(count(1 ORDER BY 1))",
                "(count(*))",
                "(sum(1) OVER ())",
                "((SELECT 1))",
            ]
            .iter()
            {
                assert!(matches!(
                    drop_script(&Str::from(format!("{verb} v_c123 VALUES {bad_u};"))),
                    Err(Error::Unsupported)
                ));
            }
        }
        assert_eq!(&*drop_script("SELECT count(*) FROM v_c123;")?, "0\n");
        let _ = drop_script(
            "INSERT INTO v_c123 VALUES (1 + 2), (abs(-4)), (coalesce(NULL, 5)), (NULL);",
        )?;
        assert_eq!(
            &*drop_script("SELECT coalesce(x, -1) FROM v_c123 ORDER BY rowid;")?,
            "3\n4\n5\n-1\n"
        );
        // ALTER TABLE RENAME COLUMN keeps exact byte offsets across CHECK, generated column, and partial index (including multibyte comment).
        let _ = drop_script(
            "CREATE TABLE r_c123(a INT CHECK(/* café */ a > 0), g INT GENERATED ALWAYS AS (a * 2) STORED); CREATE INDEX ix_r_c123 ON r_c123(a) WHERE /* café */ a > 1; ALTER TABLE r_c123 RENAME COLUMN a TO b; INSERT INTO r_c123(b) VALUES (3);",
        )?;
        assert_eq!(&*drop_script("SELECT b, g FROM r_c123;")?, "3\t6\n");
        assert!(matches!(
            drop_script("INSERT INTO r_c123(b) VALUES (0);"),
            Err(Error::Constraint)
        ));
        assert_eq!(
            &*drop_script("SELECT sql FROM sqlite_schema WHERE name = 'r_c123';")?,
            "CREATE TABLE r_c123(b INT CHECK(/* café */ b > 0), g INT GENERATED ALWAYS AS (b * 2) STORED)\n"
        );
        assert_eq!(
            &*drop_script("SELECT sql FROM sqlite_schema WHERE name = 'ix_r_c123';")?,
            "CREATE INDEX ix_r_c123 ON r_c123(b) WHERE /* café */ b > 1\n"
        );
        Ok(())
    }
}
