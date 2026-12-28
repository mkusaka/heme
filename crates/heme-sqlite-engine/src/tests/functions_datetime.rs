use super::*;

pub fn dt_format_inline_zero_alloc(sample: i64) -> (Str, Str, Str) {
    let _budget = AllocBudget::new(0);
    let r1 = dt_date_str(sample);
    let r2 = dt_time_str(sample, true);
    let r3 = dt_datetime_str(sample, true);
    (r1, r2, r3)
}

pub fn dt_civil_is(days: i64, y: i64, m: i64, d: i64) -> bool {
    let (gy, gm, gd) = dt_civil_from_days(days);
    gy == y && gm == m && gd == d
}

#[test]
fn dt_civil_helpers_match_proleptic_gregorian_boundaries_and_day_rollover() -> TestResult {
    assert_eq!(dt_days_from_civil(-4713, 11, 24), -2440588);
    assert!(dt_civil_is(-2440588, -4713, 11, 24));
    assert_eq!(dt_days_from_civil(-1, 12, 31), -719529);
    assert_eq!(dt_days_from_civil(0, 1, 1), -719528);
    assert_eq!(dt_days_from_civil(0, 2, 29), -719469);
    assert!(dt_civil_is(-719528, 0, 1, 1));
    assert!(dt_civil_is(-719469, 0, 2, 29));
    // Proleptic Gregorian has no 1582 October gap.
    assert_eq!(dt_days_from_civil(1582, 10, 4), -141438);
    assert_eq!(dt_days_from_civil(1582, 10, 5), -141437);
    // Century leap rules and SQLite's non-clamping day rollover.
    assert_eq!(dt_days_from_civil(1900, 2, 28), -25509);
    assert_eq!(
        dt_days_from_civil(1900, 2, 29),
        dt_days_from_civil(1900, 3, 1)
    );
    assert_eq!(dt_days_from_civil(1969, 12, 31), -1);
    assert_eq!(dt_days_from_civil(1970, 1, 1), 0);
    assert_eq!(dt_days_from_civil(2000, 2, 29), 11016);
    assert_eq!(
        dt_days_from_civil(2024, 2, 31),
        dt_days_from_civil(2024, 3, 2)
    );
    assert_eq!(dt_days_from_civil(2100, 2, 28), 47540);
    assert_eq!(
        dt_days_from_civil(2100, 2, 29),
        dt_days_from_civil(2100, 3, 1)
    );
    assert_eq!(dt_days_from_civil(9999, 12, 31), 2932896);
    assert!(dt_civil_is(2932896, 9999, 12, 31));
    Ok(())
}

#[test]
fn dt_civil_helpers_round_trip_a_400_year_cycle_and_i64_extremes() -> TestResult {
    let mut y: i64 = 0;
    while y < 400 {
        let jan1 = dt_days_from_civil(y, 1, 1);
        let feb28 = dt_days_from_civil(y, 2, 28);
        let mar1 = dt_days_from_civil(y, 3, 1);
        let dec31 = dt_days_from_civil(y, 12, 31);
        assert!(dt_civil_is(jan1, y, 1, 1));
        assert!(dt_civil_is(feb28, y, 2, 28));
        assert!(dt_civil_is(mar1, y, 3, 1));
        assert!(dt_civil_is(dec31, y, 12, 31));
        assert_eq!(dt_days_from_civil(y, 2, 29), feb28 + 1);
        assert_eq!(dt_days_from_civil(y, 2, 31), feb28 + 3);
        assert_eq!(dec31 + 1, dt_days_from_civil(y + 1, 1, 1));
        let leap = y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
        assert_eq!(mar1 - feb28, (if leap { 2 } else { 1 }));
        y += 1;
    }
    assert_eq!(
        dt_days_from_civil(400, 1, 1) - dt_days_from_civil(0, 1, 1),
        146097
    );
    // One day past std.time.civil_from_days's i32-year bounds in both directions.
    assert!(dt_civil_is(-784_353_015_833i64 - 1, -2147483649, 12, 31));
    assert!(dt_civil_is(784_351_576_776i64 + 1, 2147483648, 1, 1));
    assert_eq!(
        dt_days_from_civil(-2147483649, 12, 31),
        -784_353_015_833i64 - 1
    );
    assert_eq!(dt_days_from_civil(2147483648, 1, 1), 784_351_576_776i64 + 1);
    // Full i64 day extremes (rem_floor avoids era * 146097 overflow near i64.MIN).
    assert!(dt_civil_is(i64::MIN, -25252734927764585, 6, 7));
    assert!(dt_civil_is(i64::MAX, 25252734927768524, 7, 27));
    Ok(())
}

#[test]
fn date_modifiers_preserve_whitespace_outside_the_unit_separator() -> TestResult {
    {
        let _fs = MemRoot::new();

        assert_eq!(
            &*drop_sql(
                "SELECT quote(date('2024-01-01',' +1 day')), quote(date('2024-01-01','+1 day ')), date('2024-01-01','+1  day')"
            )?,
            "NULL\tNULL\t2024-01-02\n"
        );
        assert_eq!(
            &*drop_sql(
                "SELECT date('2024-01-01','+1'||char(11)||'day'), date('2024-01-01','weekday 1'||char(11)), quote(date('2024-01-01','weekday'||char(9)||'1'))"
            )?,
            "2024-01-02\t2024-01-01\tNULL\n"
        );
        assert_eq!(
            &*drop_sql(
                "SELECT date('2024-01-01','weekday  2.0'), quote(date('2024-01-01','weekday 2.5'))"
            )?,
            "2024-01-02\tNULL\n"
        );
        assert_eq!(
            &*drop_sql(
                "SELECT date('2024-01-01','weekday  -0'), date('2024-01-01','weekday -2'), date('2024-01-01','weekday -1')"
            )?,
            "2023-12-31\t2023-12-26\t2024-01-01\n"
        );
        assert_eq!(
            &*drop_sql("SELECT date('2024-01-01','weekday 2e-0')")?,
            "2023-12-26\n"
        );
        assert_eq!(
            &*drop_sql("SELECT date('2024-01-01','weekday 20e-1')")?,
            "2023-12-26\n"
        );
        assert_eq!(
            &*drop_sql("SELECT date('2024-01-01','weekday +2e-0')")?,
            "2023-12-26\n"
        );
        assert_eq!(
            &*drop_sql("SELECT date('2024-01-01','weekday 0e-1')")?,
            "2023-12-31\n"
        );
        assert_eq!(
            &*drop_sql("SELECT date('2024-01-01','weekday -0e-1')")?,
            "2023-12-31\n"
        );
        assert_eq!(
            &*drop_sql("SELECT date('2024-01-01','weekday 2e+0')")?,
            "2024-01-02\n"
        );
        assert_eq!(
            &*drop_sql("SELECT date('2024-01-01','weekday 1e-0')")?,
            "2024-01-01\n"
        );
        assert_eq!(
            &*drop_sql(
                "SELECT quote(date(0,' auto')), quote(date(0,'unixepoch ')), quote(date('2024-01-01','start of year '))"
            )?,
            "NULL\tNULL\tNULL\n"
        );
        Ok(())
    }
}

#[test]
fn julianday_modifier_accepts_numbers_and_numeric_text_before_other_modifiers() -> TestResult {
    {
        let _fs = MemRoot::new();

        assert_eq!(
            &*drop_sql(
                "SELECT datetime(2451545.0,'julianday'), date(' 2451545.0 ','julianday','+1 day'), time(2451545,'JuLiAnDaY')"
            )?,
            "2000-01-01 12:00:00\t2000-01-02\t12:00:00\n"
        );
        assert_eq!(
            &*drop_sql(
                "SELECT quote(julianday('2.451545e6','julianday')), unixepoch(2440587.5,'julianday'), strftime('%Y-%m-%d %H:%M',2451545.25,'julianday')"
            )?,
            "2451545.0\t0\t2000-01-01 18:00\n"
        );
        assert_eq!(
            &*drop_sql(
                "SELECT timediff(datetime(2451545,'julianday'),2451544.5), timediff(2451545,'julianday') IS NULL"
            )?,
            "+0000-00-00 12:00:00.000\t1\n"
        );
        assert!(matches!(
            drop_sql("SELECT timediff(2451545,2451544.5,'julianday')"),
            Err(Error::Sql(..))
        ));
        Ok(())
    }
}

#[test]
fn julianday_modifier_rounds_to_milliseconds_before_applying_shifts() -> TestResult {
    {
        let _fs = MemRoot::new();

        assert_eq!(
            &*drop_sql("SELECT date(2451545.5000462905,'julianday','-4 seconds')")?,
            "2000-01-02\n"
        );
        assert_eq!(
            &*drop_sql("SELECT datetime(5373484.499999994,'julianday','-1 day')")?,
            "9999-12-31 00:00:00\n"
        );
        assert_eq!(
            &*drop_sql("SELECT datetime(5373484.499999994,'julianday') IS NULL")?,
            "1\n"
        );
        assert_eq!(
            &*drop_sql("SELECT datetime(5373484.5,'julianday','-1 day') IS NULL")?,
            "1\n"
        );
        assert_eq!(
            &*drop_sql("SELECT timediff(5373484.499999994,2451545) IS NULL")?,
            "1\n"
        );
        assert_eq!(
            &*drop_sql("SELECT timediff(2451545,5373484.499999994) IS NULL")?,
            "1\n"
        );
        Ok(())
    }
}

#[test]
fn julianday_modifier_requires_an_in_range_number_as_the_initial_time_value() -> TestResult {
    {
        let _fs = MemRoot::new();

        assert_eq!(
            &*drop_sql(
                "SELECT datetime(0,'julianday'), datetime('5373484.499999','julianday'), date(-0.1,'julianday') IS NULL, date(5373484.5,'julianday') IS NULL"
            )?,
            "-4713-11-24 12:00:00\t9999-12-31 23:59:59\t1\t1\n"
        );
        assert_eq!(
            &*drop_sql(
                "SELECT date('5373484.5','julianday') IS NULL, date(1700000000,'julianday') IS NULL, date(5373484.499999994,'julianday') IS NULL, date(9e999,'julianday') IS NULL"
            )?,
            "1\t1\t1\t1\n"
        );
        assert_eq!(
            &*drop_sql(
                "SELECT date('2000-01-01','julianday') IS NULL, time('12:00','julianday') IS NULL, datetime('now','julianday') IS NULL, date('2451545x','julianday') IS NULL"
            )?,
            "1\t1\t1\t1\n"
        );
        assert_eq!(
            &*drop_sql(
                "SELECT date(2451545,'+1 day','julianday') IS NULL, date(2451545,'julianday','julianday') IS NULL, date(2451545,'auto','julianday') IS NULL"
            )?,
            "1\t1\t1\n"
        );
        assert_eq!(
            &*drop_sql(
                "SELECT date(2451545,'unixepoch','julianday') IS NULL, date(2451545,'julianday','auto') IS NULL, date(2451545,'julianday','unixepoch') IS NULL"
            )?,
            "1\t1\t1\n"
        );
        assert_eq!(
            &*drop_sql(
                "SELECT date(2451545,' julianday') IS NULL, date(2451545,'julianday ') IS NULL, date(NULL,'julianday') IS NULL, date(2451545,'julianday',NULL) IS NULL"
            )?,
            "1\t1\t1\t1\n"
        );
        Ok(())
    }
}

#[test]
fn timediff_avoids_negative_days_on_multi_step_month_overshoot() -> TestResult {
    {
        let _fs = MemRoot::new();

        let got = drop_sql(
            "SELECT timediff('2024-03-01','2024-01-31'), timediff('2023-03-01','2023-01-31'), timediff('2024-03-02','2024-01-31'), timediff('2023-03-03','2023-01-31'), timediff('2024-03-01','2023-01-31')",
        )?;
        assert_eq!(
            &*got,
            "+0000-00-30 00:00:00.000\t+0000-00-29 00:00:00.000\t+0000-01-00 00:00:00.000\t+0000-01-00 00:00:00.000\t+0001-00-30 00:00:00.000\n"
        );
        Ok(())
    }
}

#[test]
fn timediff_steps_backward_from_b_for_negative_spans_across_month_ends_leap_years_and_times()
-> TestResult {
    {
        let _fs = MemRoot::new();

        // Issue #1373 cases and their reversed positive spans.
        assert_eq!(
            &*drop_sql(
                "SELECT timediff('2024-03-31','2024-05-01'), timediff('2024-01-31','2024-03-01'), timediff('2024-07-07','2025-05-06'), timediff('2024-05-01','2024-03-31'), timediff('2025-05-06','2024-07-07')"
            )?,
            "-0000-01-01 00:00:00.000\t-0000-01-01 00:00:00.000\t-0000-09-30 00:00:00.000\t+0000-01-00 00:00:00.000\t+0000-09-29 00:00:00.000\n"
        );
        // Month-end asymmetry, same-month rollover ceiling, and non-canonical day inputs.
        assert_eq!(
            &*drop_sql(
                "SELECT timediff('2023-01-31','2023-03-01'), timediff('2024-01-31','2024-03-02'), timediff('2023-01-31','2023-03-03'), timediff('2024-01-31','2024-03-30'), timediff('2024-03-31','2024-05-30')"
            )?,
            "-0000-01-01 00:00:00.000\t-0000-01-02 00:00:00.000\t-0000-01-03 00:00:00.000\t-0000-01-30 00:00:00.000\t-0000-01-30 00:00:00.000\n"
        );
        assert_eq!(
            &*drop_sql(
                "SELECT timediff('2024-03-01','2024-03-31'), timediff('2024-03-02','2024-03-31'), timediff('2024-02-01','2024-03-31'), timediff('2023-02-28','2023-04-30'), timediff('2024-02-29','2024-04-30')"
            )?,
            "-0000-00-30 00:00:00.000\t-0000-00-29 00:00:00.000\t-0000-01-30 00:00:00.000\t-0000-02-02 00:00:00.000\t-0000-02-01 00:00:00.000\n"
        );
        assert_eq!(
            &*drop_sql(
                "SELECT timediff('2024-02-30','2024-05-01'), timediff('2024-01-31','2024-02-31'), timediff('2024-03-30 24:00:00','2024-05-01 00:00:00')"
            )?,
            "-0000-02-00 00:00:00.000\t-0000-01-02 00:00:00.000\t-0000-01-01 00:00:00.000\n"
        );
        // SQLite 3.54.1+ normalizes 24:00:00 midnight to the next day's 00:00:00.
        assert_eq!(
            &*drop_sql(
                "SELECT timediff('2023-01-31','2023-02-28 24:00:00'), timediff('2024-01-31','2024-02-29 24:00:00'), timediff('2023-02-28 24:00:00','2023-03-01 00:00:00'), timediff('2024-02-29 24:00:00','2024-03-01 00:00:00'), timediff('2024-03-30 24:00:00','2024-03-31 00:00:00')"
            )?,
            "-0000-01-01 00:00:00.000\t-0000-01-01 00:00:00.000\t+0000-00-00 00:00:00.000\t+0000-00-00 00:00:00.000\t+0000-00-00 00:00:00.000\n"
        );
        // Leap years, century boundaries, year 0, and negative years in both directions.
        assert_eq!(
            &*drop_sql(
                "SELECT timediff('2024-02-29','2025-02-28'), timediff('2024-02-29','2025-03-01'), timediff('2025-02-28','2024-02-29'), timediff('2025-03-01','2024-02-29'), timediff('2000-02-29','2001-02-28')"
            )?,
            "-0000-11-28 00:00:00.000\t-0001-00-01 00:00:00.000\t+0000-11-30 00:00:00.000\t+0001-00-00 00:00:00.000\t-0000-11-28 00:00:00.000\n"
        );
        assert_eq!(
            &*drop_sql(
                "SELECT timediff('1900-01-31','1900-03-01'), timediff('2000-01-31','2000-03-01'), timediff('2100-01-31','2100-03-01'), timediff('0000-01-31','0000-03-01'), timediff('-0001-03-31','0000-05-01')"
            )?,
            "-0000-01-01 00:00:00.000\t-0000-01-01 00:00:00.000\t-0000-01-01 00:00:00.000\t-0000-01-01 00:00:00.000\t-0001-01-01 00:00:00.000\n"
        );
        // Millisecond borrows, sub-millisecond rounding, timezone offsets, and Julian days.
        assert_eq!(
            &*drop_sql(
                "SELECT timediff('2024-03-31 23:59:59.999','2024-05-01 00:00:00.000'), timediff('2024-03-01 00:00:00.001','2024-05-01 00:00:00.000'), timediff('2024-01-31 00:00:00.001','2024-03-31 00:00:00.000'), timediff('2023-01-31 23:59:59.999','2023-03-31 00:00:00.000')"
            )?,
            "-0000-01-00 00:00:00.001\t-0000-01-30 23:59:59.999\t-0000-01-30 23:59:59.999\t-0000-01-30 00:00:00.001\n"
        );
        assert_eq!(
            &*drop_sql(
                "SELECT timediff('2024-01-01 00:00:00.000','2024-01-01 00:00:00.0005'), timediff('2024-01-01 00:00:00.000','2024-01-01 00:00:00.0004'), timediff('2024-03-31 23:00:00-02:00','2024-05-01 00:00:00+02:00'), timediff(2460400.5, 2460431.5)"
            )?,
            "-0000-00-00 00:00:00.001\t+0000-00-00 00:00:00.000\t-0000-00-29 21:00:00.000\t-0000-01-01 00:00:00.000\n"
        );
        // JD 0 boundary (initial backward candidate steps below DT_MS_MIN) and 5-digit year span.
        assert_eq!(
            &*drop_sql(
                "SELECT timediff('-4713-11-24 12:00:00','-4713-12-20 00:00:00'), timediff('-4713-11-24 12:00:00','-4713-12-24 11:59:59.999'), timediff('-4713-11-24 12:00:00','-4713-12-24 12:00:00.000'), timediff('-4713-11-24 12:00:00','9999-12-31 23:59:59.999'), timediff('9999-12-31 23:59:59.999','-4713-11-24 12:00:00')"
            )?,
            "-0000-00-25 12:00:00.000\t-0000-00-29 23:59:59.999\t-0000-01-00 00:00:00.000\t-14712-01-07 11:59:59.999\t+14712-01-07 11:59:59.999\n"
        );
        Ok(())
    }
}

// `Error.Sql` carries only `at: u64` (no error-message string exists on `Error`,
// `Database`, `Session`, or `Pager`). Determinism rejections in `generated.blood` and
// `datetime.blood` always fail with `Error.Sql { at: 0 }` (rejecting parse errors at `at > 0`),
// while the matching deterministic positive controls below rule out unrelated semantic `at: 0` errors.
pub fn dt_assert_nondet_sql(db: &mut Database, sql: &str) -> Result<(), Error> {
    let before = integer_cell(&db.query("SELECT count(*) FROM sqlite_schema")?.rows[0].vals[0])?;
    match db.exec(sql) {
        Err(Error::Sql(at)) => {
            assert_eq!(at, 0);
        }
        _ => {
            assert!(false);
        }
    }
    assert!(db.session.pager.err_primary == 0 && db.session.pager.err_ext == 0);
    assert_eq!(
        integer_cell(&db.query("SELECT count(*) FROM sqlite_schema")?.rows[0].vals[0])?,
        before
    );
    Ok(())
}

#[test]
fn schema_datetime_determinism_rejects_blob_now_literals_and_runtime_values() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/dt-det", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let _ = db.exec("CREATE TABLE base(a INT)")?;
        let _ = db.exec("CREATE TABLE padded(a TEXT, b AS (date(a)) STORED, c AS (date(' now')), d AS (date('2024-01-01','utc ')))")?;
        let _ = db.exec("INSERT INTO padded(a) VALUES(' now')")?;
        assert_eq!(
            integer_cell(
                &db.query("SELECT b IS NULL AND c IS NULL AND d IS NULL FROM padded")?
                    .rows[0]
                    .vals[0]
            )?,
            1
        );
        // Positive DDL controls confirm the exact BLOB datetime shapes are accepted when deterministic.
        let _ = db.exec("CREATE TABLE g_ok(a INT, b INT GENERATED ALWAYS AS (unixepoch(x'323032342d30312d3031')) VIRTUAL)")?;
        let _ = db.exec("CREATE TABLE g_ok2(a INT, b TEXT GENERATED ALWAYS AS (datetime(x'323032342d30312d3031')) STORED)")?;
        let _ = db.exec("CREATE TABLE g_ok3(a INT, b TEXT GENERATED ALWAYS AS (timediff(x'323032342d30312d3031', '2024-01-01')) STORED)")?;
        let _ = db.exec("CREATE TABLE g_ok4(a INT, b TEXT GENERATED ALWAYS AS (timediff('2024-01-01', x'323032342d30312d3031')) STORED)")?;
        let _ = db.exec("CREATE TABLE g_ok5(a INT, b TEXT GENERATED ALWAYS AS (datetime(x'323032342d30312d30310061')) STORED)")?;
        let _ = db.exec(
            "CREATE INDEX i_ok ON base(a) WHERE datetime(x'323032342d30312d3031') IS NOT NULL",
        )?;
        let _ = db.exec("CREATE INDEX i_ok2 ON base(a) WHERE datetime('2024-01-01', x'2b3120646179') IS NOT NULL")?;
        // Literal BLOB 'now' and modifiers fail at DDL time just like text literals.
        dt_assert_nondet_sql(
            db,
            "CREATE TABLE g1(a INT, b INT GENERATED ALWAYS AS (unixepoch(x'6e6f77')) VIRTUAL)",
        )?;
        dt_assert_nondet_sql(
            db,
            "CREATE TABLE g2(a INT, b TEXT GENERATED ALWAYS AS (datetime(x'6e6f77')) STORED)",
        )?;
        dt_assert_nondet_sql(
            db,
            "CREATE TABLE g3(a INT, b TEXT GENERATED ALWAYS AS (timediff(x'6e6f77', '2024-01-01')) STORED)",
        )?;
        dt_assert_nondet_sql(
            db,
            "CREATE TABLE g4(a INT, b TEXT GENERATED ALWAYS AS (timediff('2024-01-01', x'4e4f57')) STORED)",
        )?;
        dt_assert_nondet_sql(
            db,
            "CREATE TABLE g5(a INT, b TEXT GENERATED ALWAYS AS (datetime(x'6e6f770061')) STORED)",
        )?;
        dt_assert_nondet_sql(
            db,
            "CREATE INDEX i1 ON base(a) WHERE datetime(x'6e6f77') IS NOT NULL",
        )?;
        dt_assert_nondet_sql(
            db,
            "CREATE INDEX i2 ON base(a) WHERE datetime('2024-01-01', x'6c6f63616c74696d65') IS NOT NULL",
        )?;
        // Non-literal text/blob stays accepted at DDL time and is rejected at runtime on 'now'.
        let _ =
            db.exec("CREATE TABLE tg_rt(a BLOB, b INT GENERATED ALWAYS AS (unixepoch(a)) STORED)")?;
        dt_assert_nondet_sql(db, "INSERT INTO tg_rt(a) VALUES(x'6e6f77')")?;
        assert_eq!(
            integer_cell(&db.query("SELECT count(*) FROM tg_rt")?.rows[0].vals[0])?,
            0
        );
        let _ = db.exec("INSERT INTO tg_rt(a) VALUES(x'323032342d30312d3031')")?;
        let _ = db.exec("CREATE TABLE tg_td1(a BLOB, b TEXT GENERATED ALWAYS AS (timediff(a, '2024-01-01')) STORED)")?;
        dt_assert_nondet_sql(db, "INSERT INTO tg_td1(a) VALUES(x'4e4f57')")?;
        assert_eq!(
            integer_cell(&db.query("SELECT count(*) FROM tg_td1")?.rows[0].vals[0])?,
            0
        );
        let _ = db.exec("INSERT INTO tg_td1(a) VALUES(x'323032342d30312d3031')")?;
        let _ = db.exec("CREATE TABLE tg_td2(a BLOB, b TEXT GENERATED ALWAYS AS (timediff('2024-01-01', a)) STORED)")?;
        dt_assert_nondet_sql(db, "INSERT INTO tg_td2(a) VALUES(x'6e6f77')")?;
        assert_eq!(
            integer_cell(&db.query("SELECT count(*) FROM tg_td2")?.rows[0].vals[0])?,
            0
        );
        let _ = db.exec("INSERT INTO tg_td2(a) VALUES(x'323032342d30312d3031')")?;
        let _ = db.exec("CREATE TABLE ti_rt(a INT, b BLOB); CREATE INDEX idx_rt ON ti_rt(a) WHERE datetime(b) IS NOT NULL")?;
        dt_assert_nondet_sql(db, "INSERT INTO ti_rt VALUES(1, x'6e6f77')")?;
        assert_eq!(
            integer_cell(&db.query("SELECT count(*) FROM ti_rt")?.rows[0].vals[0])?,
            0
        );
        let _ = db.exec("INSERT INTO ti_rt VALUES(1, x'323032342d30312d3031')")?;
        let _ = db
            .exec("CREATE TABLE tg_txt(a TEXT, b TEXT GENERATED ALWAYS AS (datetime(a)) STORED)")?;
        dt_assert_nondet_sql(db, "INSERT INTO tg_txt(a) VALUES('now')")?;
        assert_eq!(
            integer_cell(&db.query("SELECT count(*) FROM tg_txt")?.rows[0].vals[0])?,
            0
        );
        let _ = db.exec("INSERT INTO tg_txt(a) VALUES('2024-01-01')")?;
        Ok(())
    }
}

#[test]
fn dt_date_str_dt_time_str_and_dt_datetime_str_stack_fast_path_and_year_boundary_fallback()
-> TestResult {
    let ep: i64 = 0;
    let sample: i64 = 1797772809123;
    let pad: i64 = 1772683568007;
    let y0: i64 = -62167219200000;
    let y42: i64 = -60825423476960;
    let y9999: i64 = 253402300799999;
    assert_eq!(&*dt_date_str(ep), "1970-01-01");
    assert_eq!(&*dt_time_str(ep, false), "00:00:00");
    assert_eq!(&*dt_time_str(ep, true), "00:00:00.000");
    assert_eq!(&*dt_datetime_str(ep, false), "1970-01-01 00:00:00");
    assert_eq!(&*dt_datetime_str(ep, true), "1970-01-01 00:00:00.000");
    assert_eq!(&*dt_datetime_str(sample, true), "2026-12-20 13:20:09.123");
    assert_eq!(&*dt_datetime_str(pad, true), "2026-03-05 04:06:08.007");
    assert_eq!(&*dt_datetime_str(y0, true), "0000-01-01 00:00:00.000");
    assert_eq!(&*dt_datetime_str(y42, true), "0042-07-09 01:02:03.040");
    assert_eq!(&*dt_datetime_str(y9999, true), "9999-12-31 23:59:59.999");
    assert_eq!(&*dt_date_str(253_402_300_800_000), "10000-01-01");
    assert_eq!(&*dt_date_str(y0 - 1), "-0001-12-31");
    // Zero heap allocations on <= 23-byte stack-formatted outputs; verify owned copies survive clobber.
    let (r1, r2, r3) = dt_format_inline_zero_alloc(sample);
    let _clobber = dt_datetime_str(253_402_300_800_000, true);
    assert!(r1 == "2026-12-20" && r2 == "13:20:09.123" && r3 == "2026-12-20 13:20:09.123");
    Ok(())
}

pub fn dt_computed_date_budget(p: DtParts, tmp: &mut Bytes) -> Result<Val, Error> {
    let _budget = AllocBudget::new(0);
    dt_computed_date(p, tmp)
}

pub fn dt_computed_time_budget(p: DtParts, sub: bool, tmp: &mut Bytes) -> Result<Val, Error> {
    let _budget = AllocBudget::new(0);
    dt_computed_time(p, sub, tmp)
}

pub fn dt_computed_dt_budget(p: DtParts, sub: bool, tmp: &mut Bytes) -> Result<Val, Error> {
    let _budget = AllocBudget::new(0);
    dt_computed_datetime(p, sub, tmp)
}

pub fn default_int_text_budget(lits: &mut Vec<u8>, n: i64) -> Result<Val, Error> {
    let _budget = AllocBudget::new(0);
    default_int_val(lits, n, Affinity::Text)
}

#[test]
fn dt_computed_helpers_and_default_int_val_stack_paths_cover_0_alloc_h24_i64_min_and_year_fallback()
-> TestResult {
    let mut tmp = Bytes::with_capacity(64);
    let p = dt_parts(1797772809123);
    let v_dt = dt_computed_dt_budget(p, true, &mut tmp)?;
    assert!(
        bytes_to_str(&tmp).unwrap_or_default() == "2026-12-20 13:20:09.123"
            && matches!(v_dt, Val::AggText { off: 0, len: 23 })
    );
    tmp.clear();
    let _ = dt_computed_date_budget(p, &mut tmp)?;
    assert_eq!(&*bytes_to_str(&tmp).unwrap_or_default(), "2026-12-20");
    tmp.clear();
    let _ = dt_computed_time_budget(p, false, &mut tmp)?;
    assert_eq!(&*bytes_to_str(&tmp).unwrap_or_default(), "13:20:09");
    // Out-of-range hour (hour == 24) and year 10000 take the existing heap fallback unchanged.
    tmp.clear();
    let p24 = DtParts {
        year: 1969,
        month: 12,
        day: 31,
        hour: 24,
        minute: 0,
        second: 0,
        milli: 0,
    };
    let _ = dt_computed_time(p24, false, &mut tmp)?;
    assert_eq!(&*bytes_to_str(&tmp).unwrap_or_default(), "24:00:00");
    tmp.clear();
    let _ = dt_computed_date(dt_parts(253_402_300_800_000), &mut tmp)?;
    assert_eq!(&*bytes_to_str(&tmp).unwrap_or_default(), "10000-01-01");
    // default_int_val .Text formats i64.MIN (-9223372036854775808, 20 B) and 0 without heap allocation.
    let mut lits = Vec::with_capacity(64);
    let _ = default_int_text_budget(&mut lits, -9223372036854775808)?;
    assert_eq!(
        &*bytes_to_str(&lits).unwrap_or_default(),
        "-9223372036854775808"
    );
    lits.clear();
    let _ = default_int_text_budget(&mut lits, 0)?;
    assert_eq!(&*bytes_to_str(&lits).unwrap_or_default(), "0");
    // Stripped LIKE_FAST_PREFIX needle match and end-to-end eval_like_fast .Int + datetime SQL.
    let mut sb = [0; 24];
    let n1 = write_i64(&mut sb, 0, -9223372036854775808);
    assert!(like_ascii_match_raw(
        &sb[..n1 as usize],
        b"-922",
        LIKE_FAST_PREFIX
    ));
    assert!(!like_ascii_match_raw(
        &sb[..n1 as usize],
        b"922",
        LIKE_FAST_PREFIX
    ));
    {
        let _fs = MemRoot::new();

        let _ = write_test_script(
            "CREATE TABLE ti_j67(x INT); INSERT INTO ti_j67 VALUES(-9223372036854775808),(0),(9223372036854775807)",
        )?;
        assert_eq!(
            &*write_test_script("SELECT x FROM ti_j67 WHERE x LIKE '-922%' ORDER BY x")?,
            "-9223372036854775808\n"
        );
        assert_eq!(
            &*write_test_script("SELECT x FROM ti_j67 WHERE x LIKE '922%' ORDER BY x")?,
            "9223372036854775807\n"
        );
        assert_eq!(
            &*write_test_script("SELECT x FROM ti_j67 WHERE x LIKE '0'")?,
            "0\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT date('2026-12-20 13:20:09'), time('2026-12-20 13:20:09'), datetime('2026-12-20 13:20:09')"
            )?,
            "2026-12-20\t13:20:09\t2026-12-20 13:20:09\n"
        );
        Ok(())
    }
}

#[test]
fn timediff_24_byte_stack_path_matches_positive_negative_zero_and_multi_year_differences()
-> TestResult {
    {
        let _fs = MemRoot::new();

        assert_eq!(
            &*write_test_script(
                "SELECT timediff('2026-12-20 13:20:09.123', '2026-12-20 13:20:09.123')"
            )?,
            "+0000-00-00 00:00:00.000\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT timediff('2026-12-20 23:59:59.987', '2000-01-01 00:00:00.000')"
            )?,
            "+0026-11-19 23:59:59.987\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT timediff('2000-01-01 00:00:00.000', '2026-12-20 23:59:59.987')"
            )?,
            "-0026-11-19 23:59:59.987\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT timediff('9999-12-31 23:59:59.999', '0000-01-01 00:00:00.000')"
            )?,
            "+9999-11-30 23:59:59.999\n"
        );
        Ok(())
    }
}

#[test]
fn datetime_matches_sqlite_on_date_only_tz_offset_hour_limit_24_00_normalization_modifier_order_and_unit_spacing()
-> TestResult {
    {
        let _fs = MemRoot::new();

        // 1. Date-only strings with timezone suffix are rejected; time-bearing and time-only accept them.
        assert_eq!(
            &*write_test_script("SELECT quote(datetime('2024-01-01Z'))")?,
            "NULL\n"
        );
        assert_eq!(
            &*write_test_script("SELECT quote(datetime('2024-01-01 +05:00'))")?,
            "NULL\n"
        );
        assert_eq!(
            &*write_test_script("SELECT quote(datetime('2024-01-01T+05:00'))")?,
            "NULL\n"
        );
        assert_eq!(
            &*write_test_script("SELECT datetime('00:00Z')")?,
            "2000-01-01 00:00:00\n"
        );
        assert_eq!(
            &*write_test_script("SELECT datetime('2024-01-01T00:00Z')")?,
            "2024-01-01 00:00:00\n"
        );
        // 2. Timezone offset hours allow 00..=14 (including +14:59) and reject >= 15.
        assert_eq!(
            &*write_test_script("SELECT datetime('2024-01-01 00:00+14:00')")?,
            "2023-12-31 10:00:00\n"
        );
        assert_eq!(
            &*write_test_script("SELECT datetime('2024-01-01 00:00+14:59')")?,
            "2023-12-31 09:01:00\n"
        );
        assert_eq!(
            &*write_test_script("SELECT quote(datetime('2024-01-01 00:00+15:00'))")?,
            "NULL\n"
        );
        assert_eq!(
            &*write_test_script("SELECT quote(datetime('2024-01-01 00:00-15:00'))")?,
            "NULL\n"
        );
        // 3. SQLite 3.54.1+ normalizes exact 24:00 or 24:00:00[.000...] to next-day 00:00:00 and rejects >24:00.
        assert_eq!(
            &*write_test_script(
                "SELECT datetime('-2024-01-01 24:00'), datetime('-2024-01-01 24:00Z'), datetime('-2024-01-01 24:00+00:00'), datetime('-2024-01-01 24:00-00:00'), datetime('-2024-01-01 24:00+01:00'), datetime('-2024-01-01 24:00-01:00'), datetime('-2024-01-01 24:00+01:00', 'start of day'), datetime('-2024-01-01 24:00+00:00', 'start of day')"
            )?,
            "-2024-01-02 00:00:00\t-2024-01-02 00:00:00\t-2024-01-02 00:00:00\t-2024-01-02 00:00:00\t-2024-01-01 23:00:00\t-2024-01-02 01:00:00\t-2024-01-01 00:00:00\t-2024-01-02 00:00:00\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT quote(datetime('2024-01-01 24:00:00.000')), quote(datetime('2024-01-01 24:00:00.000000')), quote(datetime('2024-01-01 24:00:00.0001')), quote(datetime('2024-01-01 24:00:01')), quote(datetime('2024-01-01 24:01')), quote(datetime('24:00:01')), quote(datetime('-2024-01-01 24:30')), quote(datetime('2024-01-01 24:30+01:00'))"
            )?,
            "'2024-01-02 00:00:00'\t'2024-01-02 00:00:00'\tNULL\tNULL\tNULL\tNULL\tNULL\tNULL\n"
        );
        // 4. unixepoch and auto modifiers are only accepted in the first modifier position.
        assert_eq!(
            &*write_test_script("SELECT quote(datetime(1700000000, '+1 day', 'unixepoch'))")?,
            "NULL\n"
        );
        assert_eq!(
            &*write_test_script("SELECT quote(datetime(1700000000, '+1 day', 'auto'))")?,
            "NULL\n"
        );
        assert_eq!(
            &*write_test_script("SELECT quote(datetime(1700000000, 'unixepoch', 'unixepoch'))")?,
            "NULL\n"
        );
        assert_eq!(
            &*write_test_script("SELECT quote(datetime(1700000000, 'unixepoch', 'auto'))")?,
            "NULL\n"
        );
        assert_eq!(
            &*write_test_script("SELECT datetime('1700000000', 'auto', '+1 day')")?,
            "2023-11-15 22:13:20\n"
        );
        // 5. Numeric offset modifiers require whitespace between count and unit.
        assert_eq!(
            &*write_test_script("SELECT quote(date('2024-01-01', '+1day'))")?,
            "NULL\n"
        );
        assert_eq!(
            &*write_test_script("SELECT date('2024-01-01', '+1  day')")?,
            "2024-01-02\n"
        );
        assert_eq!(
            &*write_test_script("SELECT date('2024-01-01', '+1\tday')")?,
            "2024-01-02\n"
        );
        Ok(())
    }
}

#[test]
fn dt_unix_to_ms_covers_full_jd_0_range_and_numeric_modifiers_allow_unsigned_digits() -> TestResult
{
    {
        let _fs = MemRoot::new();

        assert_eq!(
            &*write_test_script(
                "SELECT quote(datetime(-100000000001, 'unixepoch')), quote(datetime(-210866760000, 'unixepoch')), quote(datetime(-210866760001, 'unixepoch')), quote(datetime(-210866760000.0004, 'unixepoch')), quote(datetime(-150000000000, 'auto'))"
            )?,
            "'-1199-02-15 14:13:19'\t'-4713-11-24 12:00:00'\tNULL\tNULL\t'-2784-09-08 21:20:00'\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT date('2024-01-01', '1 day'), datetime('2024-01-01', '1.5 days'), date('2024-01-01', '0 days'), date('2024-01-01', '1e2 days'), datetime('2024-01-01', '0.5 days'), quote(date('2024-01-01', '.5 days')), quote(date('2024-01-01', '1day'))"
            )?,
            "2024-01-02\t2024-01-02 12:00:00\t2024-01-01\t2024-04-10\t2024-01-01 12:00:00\tNULL\tNULL\n"
        );
        Ok(())
    }
}

#[test]
fn t_1_arg_strftime_defaults_time_value_to_now_while_rejecting_0_arg_and_schema_expressions()
-> TestResult {
    {
        let _fs = MemRoot::new();

        assert_eq!(
            &*write_test_script(
                "SELECT strftime('%Y-%m-%dT%H:%M:%f') = strftime('%Y-%m-%dT%H:%M:%f', 'now')"
            )?,
            "1\n"
        );
        assert_eq!(
            &*write_test_script("SELECT quote(strftime(NULL))")?,
            "NULL\n"
        );
        let zero_err = match 'try_1: {
            let _ = match write_test_script("SELECT strftime()") {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(Error::Sql(..)) => true,
            Err(other) => return Err(other.into()),
        };
        assert!(zero_err);
        let gen_err = match 'try_2: {
            let _ = match write_test_script(
                "CREATE TABLE t(a INT, g TEXT GENERATED ALWAYS AS (strftime('%Y')))",
            ) {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(Error::Sql(..)) => true,
            Err(other) => return Err(other.into()),
        };
        assert!(gen_err);
        Ok(())
    }
}

#[test]
fn ceil_ceiling_floor_and_trunc_preserve_integer_and_match_sqlite_across_storage_classes()
-> TestResult {
    {
        let _fs = MemRoot::new();

        // Exact #426 repro and signed/zero/i64-extreme integers (no f64 rounding loss).
        assert_eq!(
            &*write_test_script(
                "SELECT ceil(5), typeof(ceil(5)), ceiling(5), typeof(ceiling(5)), floor(5), typeof(floor(5)), trunc(5), typeof(trunc(5))"
            )?,
            "5\tinteger\t5\tinteger\t5\tinteger\t5\tinteger\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT quote(ceil(0)), typeof(ceil(0)), quote(floor(-5)), typeof(floor(-5)), quote(trunc(-5)), typeof(trunc(-5))"
            )?,
            "0\tinteger\t-5\tinteger\t-5\tinteger\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT quote(ceil(9223372036854775807)), typeof(ceil(9223372036854775807)), quote(floor(-9223372036854775807 - 1)), typeof(floor(-9223372036854775807 - 1)), quote(trunc(9223372036854775806)), typeof(trunc(9223372036854775806))"
            )?,
            "9223372036854775807\tinteger\t-9223372036854775808\tinteger\t9223372036854775806\tinteger\n"
        );
        // REAL inputs stay REAL (including integral floats, -0.0 sign preservation, and infinities).
        assert_eq!(
            &*write_test_script(
                "SELECT quote(ceil(5.0)), typeof(ceil(5.0)), quote(floor(-5.0)), typeof(floor(-5.0)), quote(trunc(0.0)), typeof(trunc(0.0))"
            )?,
            "5.0\treal\t-5.0\treal\t0.0\treal\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT quote(ceil(5.2)), quote(ceiling(5.2)), quote(floor(5.2)), quote(trunc(5.2)), quote(ceil(-5.2)), quote(floor(-5.2)), quote(trunc(-5.2))"
            )?,
            "6.0\t6.0\t5.0\t5.0\t-5.0\t-6.0\t-5.0\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT quote(ceil(-0.3)), typeof(ceil(-0.3)), quote(floor(-0.3)), quote(trunc(-0.3)), atan2(ceil(-0.3), -1.0) < -3.0, quote(ceil(9e999)), quote(floor(-9e999))"
            )?,
            "0.0\treal\t-1.0\t0.0\t1\t9.0e+999\t-9.0e+999\n"
        );
        // TEXT coercion: exact int64 strings yield INTEGER; decimal/exponent/overflow strings yield REAL; malformed or NUL-bearing strings yield NULL.
        assert_eq!(
            &*write_test_script(
                "SELECT quote(ceil('5')), typeof(ceil('5')), quote(floor(' -5 ')), typeof(floor(' -5 ')), quote(trunc('+5')), typeof(trunc('+5')), quote(ceil('9223372036854775807')), typeof(ceil('9223372036854775807')), quote(floor('-9223372036854775808')), typeof(floor('-9223372036854775808'))"
            )?,
            "5\tinteger\t-5\tinteger\t5\tinteger\t9223372036854775807\tinteger\t-9223372036854775808\tinteger\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT quote(ceil('5.0')), typeof(ceil('5.0')), quote(ceil(' 5.2 ')), quote(floor('-5.2')), quote(trunc('1e5')), typeof(trunc('1e5')), typeof(ceil('9223372036854775808')), quote(ceil('.5')), quote(ceil('-.5')), quote(floor('5.'))"
            )?,
            "5.0\treal\t6.0\t-6.0\t100000.0\treal\treal\t1.0\t0.0\t5.0\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT quote(ceil('abc')), quote(floor('5abc')), quote(trunc('5.2abc')), quote(ceil('')), quote(floor('   ')), quote(trunc('0x10')), quote(ceil('NaN')), quote(floor('Inf')), quote(ceil('5' || char(0))), quote(ceil('5' || char(0) || 'abc'))"
            )?,
            "NULL\tNULL\tNULL\tNULL\tNULL\tNULL\tNULL\tNULL\tNULL\tNULL\n"
        );
        // BLOB and NULL inputs yield NULL, and stored table columns preserve affinity/class.
        assert_eq!(
            &*write_test_script(
                "SELECT quote(ceil(NULL)), quote(floor(NULL)), quote(trunc(NULL)), quote(ceil(X'35')), quote(floor(X'352e32')), quote(trunc(X''))"
            )?,
            "NULL\tNULL\tNULL\tNULL\tNULL\tNULL\n"
        );
        assert_eq!(
            &*write_test_script(
                "CREATE TABLE m426(id INT, v ANY); INSERT INTO m426 VALUES(1, 7), (2, 7.25), (3, '7'), (4, '7.25'), (5, X'37'), (6, NULL); SELECT id, quote(ceil(v)), typeof(ceil(v)), quote(floor(v)), quote(trunc(v)) FROM m426 ORDER BY id"
            )?,
            "1\t7\tinteger\t7\t7\n2\t8.0\treal\t7.0\t7.0\n3\t7\tinteger\t7\t7\n4\t8.0\treal\t7.0\t7.0\n5\tNULL\tnull\tNULL\tNULL\n6\tNULL\tnull\tNULL\tNULL\n"
        );
        Ok(())
    }
}

#[test]
fn datetime_time_shift_modifiers_match_sqlite_across_signed_unsigned_fractional_and_invalid_forms()
-> TestResult {
    {
        let _fs = MemRoot::new();

        assert_eq!(
            &*write_test_script(
                "SELECT datetime('2024-01-01', '+01:30'), datetime('2024-01-01', '-01:30'), datetime('2024-01-01', '+01:02:03'), datetime('2024-01-01', '-02:15:30'), datetime('2024-01-01 10:00:00', '-00:30')"
            )?,
            "2024-01-01 01:30:00\t2023-12-31 22:30:00\t2024-01-01 01:02:03\t2023-12-31 21:44:30\t2024-01-01 09:30:00\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT datetime('2024-01-01 05:00:00', '01:30'), datetime('2024-01-01', '01:30:45'), time('12:00', '+01:30'), datetime('12:00', '+01:30'), datetime('2024-01-01 24:00', '+01:30')"
            )?,
            "2024-01-01 06:30:00\t2024-01-01 01:30:45\t13:30:00\t2000-01-01 13:30:00\t2024-01-02 01:30:00\n"
        );
        // Match SQLite 3.55 combined (s + ms) rounding and .999 sub-millisecond clamping.
        assert_eq!(
            &*write_test_script(
                "SELECT datetime('2024-01-01', '+01:02:03.456'), datetime('2024-01-01', '+01:02:03.456', 'subsec'), datetime('2024-01-01', '+00:00:01.5005', 'subsec'), datetime('2024-01-01', '+00:00:00.5005', 'subsec'), datetime('2024-01-01', '+01:02:03.9994', 'subsec'), datetime('2024-01-01', '+01:02:03.9995', 'subsec'), datetime('2024-01-01', '+23:59:59.9995', 'subsec'), datetime('2024-01-01', '-23:59:59.9995', 'subsec'), datetime('2024-01-01', '+0000-00-00 23:59:59.9995', 'subsec')"
            )?,
            "2024-01-01 01:02:03\t2024-01-01 01:02:03.456\t2024-01-01 00:00:01.501\t2024-01-01 00:00:00.500\t2024-01-01 01:02:03.999\t2024-01-01 01:02:03.999\t2024-01-01 23:59:59.999\t2023-12-31 00:00:00.001\t2024-01-01 23:59:59.999\n"
        );
        // SQLite 3.55 shifts +/-24:00 (and 24:00:00.000) by a full day and rejects >24:00.
        assert_eq!(
            &*write_test_script(
                "SELECT datetime('2024-01-01', '+24:00'), datetime('2024-01-01', '-24:00'), datetime('2024-01-01', '+24:00:00.000'), datetime('2024-01-01', '24:00'), datetime('2024-01-01', '+0000-00-00 24:00'), datetime('2024-01-01', '-0000-00-00 24:00'), datetime('2024-01-01', '+01:30 '), datetime('2024-01-01', '+01:30' || char(11))"
            )?,
            "2024-01-02 00:00:00\t2023-12-31 00:00:00\t2024-01-02 00:00:00\t2024-01-02 00:00:00\t2024-01-02 00:00:00\t2023-12-31 00:00:00\t2024-01-01 01:30:00\t2024-01-01 01:30:00\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT quote(datetime('2024-01-01', '+24:01')), quote(datetime('2024-01-01', '-24:01')), quote(datetime('2024-01-01', '+24:00:01')), quote(datetime('2024-01-01', '+24:00:00.5')), quote(datetime('2024-01-01', '+24:00:00.0001'))"
            )?,
            "NULL\tNULL\tNULL\tNULL\tNULL\n"
        );
        // SQLite 3.55 rejects timezone suffixes on time-shift and date-time-shift modifiers.
        assert_eq!(
            &*write_test_script(
                "SELECT quote(datetime('2024-01-01', '+01:30+02:00')), quote(datetime('2024-01-01', '+01:30-02:00')), quote(datetime('2024-01-01', '-01:30+02:00')), quote(datetime('2024-01-01', '+01:30Z')), quote(datetime('2024-01-01', '+01:30 +02:00')), quote(datetime('2024-01-01', '01:30+02:00')), quote(datetime('2024-01-01', '+0001-02-03 01:30+02:00')), quote(datetime('2024-01-01', '+0001-02-03 01:30Z'))"
            )?,
            "NULL\tNULL\tNULL\tNULL\tNULL\tNULL\tNULL\tNULL\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT quote(datetime('2024-01-01', '+1:30')), quote(datetime('2024-01-01', '+01:3')), quote(datetime('2024-01-01', '+01:30:5')), quote(datetime('2024-01-01', '+25:00')), quote(datetime('2024-01-01', '+00:60')), quote(datetime('2024-01-01', '+00:00:60')), quote(datetime('2024-01-01', '+01:02:03.')), quote(datetime('2024-01-01', ' +01:30')), quote(datetime('2024-01-01', '+01:30 extra'))"
            )?,
            "NULL\tNULL\tNULL\tNULL\tNULL\tNULL\tNULL\tNULL\tNULL\n"
        );
        Ok(())
    }
}

#[test]
fn datetime_date_shift_modifiers_match_sqlite_across_ymd_ymd_hms_bounds_and_invalid_forms()
-> TestResult {
    {
        let _fs = MemRoot::new();

        assert_eq!(
            &*write_test_script(
                "SELECT datetime('2024-01-01', '-0001-02-03'), datetime('2024-01-01', '+0001-02-03'), datetime('2024-01-01', '+0001-02-03 04:05'), datetime('2024-01-01', '+0001-02-03 04:05:06'), datetime('2024-01-01', '+0001-02-03 04:05:06.789', 'subsec')"
            )?,
            "2022-10-29 00:00:00\t2025-03-04 00:00:00\t2025-03-04 04:05:00\t2025-03-04 04:05:06\t2025-03-04 04:05:06.789\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT datetime('2024-01-01 10:00:00', '-0000-00-00 01:30'), datetime('2024-01-01 10:00:00', '-0001-02-03 04:05:06.789', 'subsec'), datetime('12:00', '+0001-02-03'), datetime('2024-01-01 24:00', '-0001-02-03'), date('2024-01-01', '+05000-00-00')"
            )?,
            "2024-01-01 08:30:00\t2022-10-29 05:54:53.211\t2001-03-04 12:00:00\t2022-10-30 00:00:00\t7024-01-01\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT date('2024-01-31', '+0000-01-01'), date('2024-03-31', '-0000-01-01'), date('2024-02-29', '+0001-00-01'), date('2024-02-29', '-0001-01-01'), date('2024-02-29', '+0001-01-00'), date('0000-01-01', '-0000-00-01')"
            )?,
            "2024-03-03\t2024-03-01\t2025-03-02\t2023-01-28\t2025-03-29\t-0001-12-31\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT quote(datetime('2024-01-01', '2025-05-06')), quote(datetime('2024-01-01', '+0001-02-03T04:05:06')), quote(datetime('2024-01-01', '+0001-02-03  04:05:06')), quote(datetime('2024-01-01', '+0001-02-03 ')), quote(datetime('2024-01-01', ' -0001-02-03')), quote(datetime('2024-01-01', '+0000-12-00')), quote(datetime('2024-01-01', '+0000-00-31')), quote(datetime('2024-01-01', '-1-02-03')), quote(date('9999-12-31', '+0000-00-01')), quote(date('2024-01-01', '+9000-00-00', '-9000-00-00'))"
            )?,
            "NULL\tNULL\tNULL\tNULL\tNULL\tNULL\tNULL\tNULL\tNULL\tNULL\n"
        );
        Ok(())
    }
}

#[test]
fn datetime_floor_and_ceiling_modifiers_match_sqlite_3_46_overflow_semantics() -> TestResult {
    {
        let _fs = MemRoot::new();

        // Exact #426 repros plus leap, non-leap, 30-day, multi-month, year, and negative-year shifts.
        assert_eq!(
            &*write_test_script(
                "SELECT date('2024-01-31', '+1 month', 'floor'), date('2024-01-31', '+1 month', 'ceiling'), date('2023-01-31', '+1 month', 'floor'), date('2023-01-31', '+1 month', 'ceiling')"
            )?,
            "2024-02-29\t2024-03-02\t2023-02-28\t2023-03-03\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT date('2024-03-31', '-1 month', 'floor'), date('2024-03-31', '-1 month', 'ceiling'), date('2023-03-31', '-1 month', 'floor'), date('2023-03-31', '-1 month', 'ceiling'), date('2024-05-31', '-1 month', 'floor'), date('2024-05-31', '-1 month', 'ceiling')"
            )?,
            "2024-02-29\t2024-03-02\t2023-02-28\t2023-03-03\t2024-04-30\t2024-05-01\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT date('2024-02-29', '+1 year', 'floor'), date('2024-02-29', '+1 year', 'ceiling'), date('2024-02-29', '-1 year', 'floor'), date('2024-02-29', '-1 year', 'ceiling'), date('2024-01-31', '+13 months', 'floor'), date('2024-01-31', '+13 months', 'ceiling')"
            )?,
            "2025-02-28\t2025-03-01\t2023-02-28\t2023-03-01\t2025-02-28\t2025-03-03\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT date('0000-03-31', '-0000-01-00', 'floor'), date('-0001-03-31', '-0000-01-00', 'floor'), date('-0004-03-31', '-0000-01-00', 'floor')"
            )?,
            "0000-02-29\t-0001-02-28\t-0004-02-29\n"
        );
        // Modifier order, chaining, date-shifts, initial invalid dates, case-insensitivity, and strict whitespace.
        assert_eq!(
            &*write_test_script(
                "SELECT date('2024-01-31', 'floor', '+1 month'), date('2024-01-31', 'ceiling', '+1 month'), date('2024-01-31', '+1 month', '+1 month', 'floor'), date('2024-01-31', '+1 month', 'floor', '+1 month'), date('2024-01-31', '+1 month', 'floor', 'ceiling'), date('2024-01-31', '+1 month', 'ceiling', 'floor')"
            )?,
            "2024-03-02\t2024-03-02\t2024-04-02\t2024-03-29\t2024-02-29\t2024-03-02\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT date('2024-01-31', '+0000-01-00', 'floor'), date('2024-01-31', '+0000-01-05', 'floor'), date('2024-01-31', '+0000-01-05', 'ceiling'), date('2024-01-31', '+1.5 months', 'floor'), date('2024-01-31', '+1 month', '+0 days', 'floor'), date('2024-02-31', 'floor'), date('2024-02-31', 'ceiling')"
            )?,
            "2024-02-29\t2024-03-05\t2024-03-07\t2024-03-15\t2024-03-02\t2024-02-29\t2024-03-02\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT date('2024-01-31', '+1 month', 'FLOOR'), date('2024-01-31', '+1 month', 'CEILING'), quote(date('2024-01-31', '+1 month', ' floor ')), quote(date('2024-01-31', '+1 month', 'floor ')), quote(date('2024-01-31', '+1 month', ' ceiling')), quote(date('2024-01-31', '+1 month', 'ceil')), quote(date('2024-01-31', '+1 month', 'trunc'))"
            )?,
            "2024-02-29\t2024-03-02\tNULL\tNULL\tNULL\tNULL\tNULL\n"
        );
        // Pending overflow clears after floor, start of month/year, weekday, and standalone
        // time shifts (while start of day, subsec, and combined YMD+HMS shifts preserve it).
        assert_eq!(
            &*write_test_script(
                "SELECT date('2024-01-31', '+1 month', 'floor', 'floor'), date('2024-02-31', 'floor', 'floor'), date('2024-01-31', '+1 month', 'start of month', 'floor'), date('2024-01-31', '+1 month', 'start of year', 'floor'), date('2024-01-31', '+1 month', 'weekday 0', 'floor'), date('2024-01-31', '+1 month', '+02:00', 'floor'), date('2024-01-31', '+1 month', '-02:00', 'floor')"
            )?,
            "2024-02-29\t2024-02-29\t2024-03-01\t2024-01-01\t2024-03-03\t2024-03-02\t2024-03-01\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT datetime('2024-01-31 12:34:56', '+1 month', 'start of day', 'floor'), date('2024-01-31', '+1 month', 'subsec', 'floor'), datetime('2024-01-31 10:00', '+0000-01-00 02:00', 'floor')"
            )?,
            "2024-02-29 00:00:00\t2024-02-29\t2024-02-29 12:00:00\n"
        );
        // Deterministic in STORED generated columns.
        assert_eq!(
            &*write_test_script(
                "CREATE TABLE g426(a TEXT, b TEXT GENERATED ALWAYS AS (date(a, '+1 month', 'floor')) STORED, c TEXT GENERATED ALWAYS AS (datetime(a, '+01:30')) STORED, d TEXT GENERATED ALWAYS AS (datetime(a, '-0001-02-03')) STORED); INSERT INTO g426(a) VALUES('2024-01-31'); SELECT a, b, c, d FROM g426"
            )?,
            "2024-01-31\t2024-02-29\t2024-01-31 01:30:00\t2022-11-28 00:00:00\n"
        );
        Ok(())
    }
}

pub fn assert_dt_row_at_zone(offset_s: i64, sql: &str, want: &[&[u8]]) -> Result<(), Error> {
    let rows = {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/db", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        db.set_zone_offset_s(offset_s);
        db.query(sql)?
    };
    assert_eq!(rows.rows.len() as u64, 1);
    let v = &rows.rows[0].vals;
    assert_eq!(v.len() as u64, want.len() as u64);
    for i in 0..want.len() as u64 {
        assert!(
            matches!(&v[i as usize], OwnedVal::Text(got) if dropin_text_is(got, want[i as usize]))
        );
    }
    Ok(())
}

#[test]
fn datetime_range_guards_cached_ymd_zone_tracking_and_utc_floor_clearing_match_sqlite() -> TestResult
{
    {
        let _fs = MemRoot::new();

        // Julian day 5373484.499999994 rounds to DT_MS_MAX (10000-01-01): fixed-offset, subsec,
        // floor, and ceiling modifiers stay deferred, while calendar/timezone modifiers return NULL.
        assert_eq!(
            &*write_test_script(
                "SELECT datetime(5373484.499999994, 'julianday', 'subsec', '-1 day'), datetime(5373484.499999994, 'julianday', 'floor', '-1 day'), datetime(5373484.499999994, 'julianday', 'ceiling', '-1 day'), datetime(5373484.499999994, 'julianday', '-00:00:01'), datetime(5373484.499999994, '-1 day')"
            )?,
            "9999-12-31 00:00:00.000\t9999-12-31 00:00:00\t9999-12-31 00:00:00\t9999-12-31 23:59:59\t9999-12-31 00:00:00\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT quote(datetime(5373484.499999994, 'julianday', '-1 year')), quote(datetime(5373484.499999994, 'julianday', '-1 month')), quote(datetime(5373484.499999994, 'julianday', '-0001-00-00')), quote(datetime(5373484.499999994, 'julianday', '-0000-01-00')), quote(datetime(5373484.499999994, 'julianday', '-0000-00-01')), quote(datetime(5373484.499999994, 'julianday', 'start of day', '-1 day')), quote(datetime(5373484.499999994, 'julianday', 'start of month', '-1 day')), quote(datetime(5373484.499999994, 'julianday', 'start of year', '-1 day')), quote(datetime(5373484.499999994, 'julianday', 'weekday 0', '-10 days')), quote(datetime(5373484.499999994, '-1 year'))"
            )?,
            "NULL\tNULL\tNULL\tNULL\tNULL\tNULL\tNULL\tNULL\tNULL\tNULL\n"
        );
        // Below DT_MS_MIN also rejects calendar/timezone modifiers while allowing fixed shifts back.
        assert_eq!(
            &*write_test_script(
                "SELECT datetime(0, '-1 second', '+1 second'), quote(datetime(0, '-1 second', 'start of day', '+1 day')), quote(datetime(0, '-1 second', '+1 month')), quote(datetime(0, '-1 second', 'utc', '+1 day')), quote(datetime(0, '-1 second', 'localtime', '+1 day'))"
            )?,
            "-4713-11-24 12:00:00\tNULL\tNULL\tNULL\tNULL\n"
        );
        // YMD date-shift keeps the year/month target in range, deferring day/time delta range checks
        // to the final validation (or the next calendar/timezone modifier).
        assert_eq!(
            &*write_test_script(
                "SELECT datetime('9999-12-31', '+0000-00-01', '-1 day'), datetime('9999-12-31', '+0000-00-00 24:00', '-1 day'), datetime('-4713-11-24 12:00:00', '-0000-00-01', '+1 day'), datetime('9999-12-31', '+0000-00-01', 'subsec', '-1 day'), datetime('9999-12-31', '+0000-00-01', 'floor', '-1 day'), datetime('9999-12-31', '+0000-00-01', 'ceiling', '-1 day'), datetime('9999-12-31', '+0000-00-01', '-00:00:01')"
            )?,
            "9999-12-31 00:00:00\t9999-12-31 00:00:00\t-4713-11-24 12:00:00\t9999-12-31 00:00:00.000\t9999-12-31 00:00:00\t9999-12-31 00:00:00\t9999-12-31 23:59:59\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT quote(datetime('9999-12-31', '+0000-01-00', '-1 month')), quote(datetime('9999-12-31', '+0000-00-01', 'start of day', '-1 day')), quote(datetime('9999-12-31', '+0000-00-01', '-0000-00-01')), quote(datetime('9999-12-31', '+0000-00-01', '-1 month')), quote(datetime('-4713-11-24 12:00:00', '-0000-00-01', '+0000-00-01'))"
            )?,
            "NULL\tNULL\tNULL\tNULL\tNULL\n"
        );
        // Cached civil date lets valid calendar chains near DT_MS_MIN continue after
        // start of day/month/year or localtime steps below JD 0. Active utc/localtime require
        // valid in-range ms immediately; weekday consumes a cached civil date and then clears it;
        // floor/ceiling and fixed shifts clear the cache without checking ms, so a subsequent
        // calendar modifier requires in-range ms.
        assert_eq!(
            &*write_test_script(
                "SELECT datetime(0, 'start of day', '+1 month'), datetime(0, 'start of month', '+1 month'), datetime(0, 'start of year', '+1 year'), datetime(0, 'start of day', 'start of day', '+1 day'), datetime(0, 'start of day', 'start of month', '+30 days'), datetime(0, 'start of day', 'weekday 0'), datetime('-4713-11-24 12:00:00', 'start of day', '+0000-01-00'), datetime('-4713-11-24 12:00:00', 'start of year', '+0001-00-00')"
            )?,
            "-4713-12-24 00:00:00\t-4713-12-01 00:00:00\t-4712-01-01 00:00:00\t-4713-11-25 00:00:00\t-4713-12-01 00:00:00\t-4713-11-30 00:00:00\t-4713-12-24 00:00:00\t-4712-01-01 00:00:00\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT datetime('-4713-11-24 12:00:00', 'start of day', 'subsec', '+1 month'), datetime('-4713-11-31', 'start of month', '+1 month'), datetime(0, 'start of day', 'weekday 0', '+1 month'), datetime(0, 'start of day', 'weekday 1', '+1 day'), datetime(0, 'start of month', 'weekday 6', '+23 days'), datetime(0, 'start of year', 'weekday 0', '+350 days'), datetime(0, 'start of year', 'weekday 6', '+350 days')"
            )?,
            "-4713-12-24 00:00:00.000\t-4713-12-01 00:00:00\t-4713-12-30 00:00:00\t-4713-11-25 00:00:00\t-4713-12-01 00:00:00\t-4713-12-21 00:00:00\t-4713-12-27 00:00:00\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT quote(datetime(0, 'start of day', 'utc', '+1 day')), quote(datetime(0, 'start of day', 'localtime', '+1 day')), quote(datetime(0, 'start of day', 'floor', '+1 month')), quote(datetime(0, 'start of day', 'ceiling', '+1 month')), quote(datetime(0, 'start of day', '+0 days', '+1 month')), quote(datetime(0, 'start of day', '+00:00', '+1 month')), quote(datetime(0, 'start of day', 'weekday 1', '+1 month'))"
            )?,
            "NULL\tNULL\tNULL\tNULL\tNULL\tNULL\tNULL\n"
        );
        // Civil-year eligibility (-4713..=9999) is distinct from Julian instant range (DT_MS_MIN..DT_MS_MAX).
        assert_eq!(
            &*write_test_script(
                "SELECT datetime(0, 'start of day', '+0000-00-01'), datetime(0, 'start of day', '+0.5 months'), datetime(0, 'start of day', '+0 months', '+1 day'), datetime('-4713-11-24 00:00:00', '+1 month'), datetime('-4713-01-01', '+328 days'), datetime('0000-01-01', '-4713 years', '+328 days'), datetime('9999-12-31 23:00:00-02:00', 'utc', '-1 day'), datetime('9999-12-31', '+0.5 months', '-15 days')"
            )?,
            "-4713-11-25 00:00:00\t-4713-12-09 00:00:00\t-4713-11-25 00:00:00\t-4713-12-24 00:00:00\t-4713-11-25 00:00:00\t-4713-11-25 00:00:00\t9999-12-31 01:00:00\t9999-12-31 00:00:00\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT quote(datetime('-4714-12-31', '+1 year')), quote(datetime('0000-01-01', '-4714 years', '+4714 years')), quote(datetime('9999-12-31 23:00:00-02:00', 'start of day')), quote(datetime('9999-12-31 23:00:00-02:00', '-1 month')), quote(datetime('-4713-11-24 12:00:00+02:00', '+1 month')), quote(datetime('-4713-11-24 12:00:00', '-11 months', '+350 days')), quote(datetime('9999-01-01', '+12 months', '-1 month')), quote(datetime('9999-12-31 23:00:00-02:00'))"
            )?,
            "NULL\tNULL\tNULL\tNULL\tNULL\tNULL\tNULL\tNULL\n"
        );
        // Exact 24:00 midnight rollover in dt_parse_iso_bytes (day/month/year boundaries and -4714/9999 edges).
        assert_eq!(
            &*write_test_script(
                "SELECT datetime('-4713-11-24 24:00:00', 'start of day', '+1 month'), datetime('-4713-11-30 24:00:00', 'start of month', '+30 days'), datetime('-4713-12-31 24:00:00', 'start of year'), datetime('-4713-11-23 24:00:00', '+1 month'), datetime('-4714-12-31 24:00:00', '+1 year'), datetime('2024-02-29 24:00:00', 'start of month'), quote(datetime('9999-12-31 24:00:00', '-1 day')), quote(datetime('9999-12-31 24:00:00+02:00'))"
            )?,
            "-4713-12-25 00:00:00\t-4713-12-31 00:00:00\t-4712-01-01 00:00:00\t-4713-12-24 00:00:00\t-4712-01-01 00:00:00\t2024-03-01 00:00:00\tNULL\tNULL\n"
        );
        // Time-only 24:00 keeps unmaterialized 2000-01-01 for start of *, and rolls over to 2000-01-02 otherwise.
        assert_eq!(
            &*write_test_script(
                "SELECT datetime('24:00'), datetime('24:00', 'start of day'), datetime('24:00', 'start of month'), datetime('24:00', 'weekday 0'), datetime('24:00', 'weekday 6'), datetime('24:00', '+0 months')"
            )?,
            "2000-01-02 00:00:00\t2000-01-01 00:00:00\t2000-01-01 00:00:00\t2000-01-02 00:00:00\t2000-01-08 00:00:00\t2000-01-02 00:00:00\n"
        );
        // Cached ISO YMD survives until a modifier invalidates it (preserved across subsec,
        // start of day, and no-op utc/localtime; cleared on shifts, floor/ceiling, fixed offsets,
        // active timezone conversions, and non-zero ISO timezone offsets; dated 24:00 normalizes
        // to the next civil day first).
        assert_eq!(
            &*write_test_script(
                "SELECT datetime('2024-02-31', '+0 months', 'floor'), datetime('2024-02-31', '+0000-00-00', 'floor'), datetime('2024-02-31', '+12 months', 'floor'), datetime('2024-02-31', '+0000-01-00', 'floor'), datetime('2024-02-31', 'subsec', '+0 months', 'floor'), datetime('2024-02-31 12:34:56', 'start of day', '+0 months', 'floor'), datetime('2024-02-31', 'start of month')"
            )?,
            "2024-02-29 00:00:00\t2024-02-29 00:00:00\t2025-02-28 00:00:00\t2024-03-31 00:00:00\t2024-02-29 00:00:00.000\t2024-02-29 00:00:00\t2024-02-01 00:00:00\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT datetime('2024-02-31', 'start of day', 'start of month'), datetime('2024-02-31 12:00:00Z', '+0 months', 'floor'), datetime('2024-02-31 12:00:00+00:00', '+0 months', 'floor'), datetime('2024-02-31 12:00:00+02:00', '+0 months', 'floor'), datetime('2024-02-31 12:00:00+02:00', 'floor'), datetime('2024-02-31 24:00:00', 'floor'), datetime('2024-02-31 24:00:00', '+0 months', 'floor')"
            )?,
            "2024-02-01 00:00:00\t2024-02-29 12:00:00\t2024-02-29 12:00:00\t2024-03-02 10:00:00\t2024-02-29 10:00:00\t2024-03-03 00:00:00\t2024-03-03 00:00:00\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT datetime('2024-01-31', '+1 month', '+0 months', 'floor'), datetime('2024-02-31', '+0 months', '+0 months', 'floor'), datetime('2024-02-31', '+0 months', 'start of month'), datetime('2024-02-31', '+0 days', '+0 months', 'floor'), datetime('2024-02-31', '+00:00', '+0 months', 'floor'), datetime('2024-02-31', 'ceiling', '+0 months', 'floor'), datetime('2024-02-31', 'floor', '+1 month')"
            )?,
            "2024-03-02 00:00:00\t2024-03-02 00:00:00\t2024-03-01 00:00:00\t2024-03-02 00:00:00\t2024-03-02 00:00:00\t2024-03-02 00:00:00\t2024-03-29 00:00:00\n"
        );
        // Negative/century leap years via std.time.days_in_month.
        assert_eq!(
            &*write_test_script(
                "SELECT date('-0400-02-31', '+0 months', 'floor'), date('-0100-02-31', '+0 months', 'floor'), date('1900-02-31', '+0 months', 'floor'), date('2000-02-31', '+0 months', 'floor')"
            )?,
            "-0400-02-29\t-0100-02-28\t1900-02-28\t2000-02-29\n"
        );
        // Redundant utc (after dated Z/±HH:MM, time-only zero offsets, 'now', or earlier 'utc') is a no-op; numeric inputs start Unset.
        assert_eq!(
            &*write_test_script(
                "SELECT datetime('2024-02-31 12:00:00+00:00', 'utc', 'floor'), datetime('2024-02-31 12:00:00-00:00', 'utc', 'floor'), datetime('2024-02-31 12:00:00Z', 'utc', 'start of month'), datetime('2024-02-31 12:00:00Z', 'utc', '+0 months', 'floor'), datetime('2024-02-31 12:00:00+02:00', 'utc', 'start of month'), datetime('2024-02-31 12:00:00+02:00', 'utc', '+0 months', 'floor'), datetime('2024-02-31 12:00:00Z', 'localtime', 'start of month')"
            )?,
            "2024-02-29 12:00:00\t2024-02-29 12:00:00\t2024-02-01 00:00:00\t2024-02-29 12:00:00\t2024-03-01 00:00:00\t2024-03-02 10:00:00\t2024-03-01 00:00:00\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT datetime('9999-12-31T23:59:59Z', '+1 second', 'utc', '-1 day'), datetime('-4713-11-24 12:00:00Z', '-1 second', 'utc', '+1 day'), datetime('-4713-11-24 12:00:00Z', 'start of day', 'utc', '+1 day'), datetime('now', '+4000000 days', 'utc', '-4000000 days') IS NOT NULL, datetime('12:00:00Z', '+4000000 days', 'utc', '-4000000 days'), quote(datetime('12:00:00', '+4000000 days', 'utc', '-4000000 days')), quote(datetime('9999-12-31T00:00:00Z', '+1 day', 'localtime', '-1 day'))"
            )?,
            "9999-12-31 00:00:00\t-4713-11-25 11:59:59\t-4713-11-25 00:00:00\t1\t2000-01-01 12:00:00\tNULL\tNULL\n"
        );
        assert_eq!(
            &*write_test_script(
                "SELECT datetime(1706659200, 'unixepoch', '+1 month', 'utc', 'floor'), datetime(2460340.5, 'julianday', '+1 month', 'utc', 'floor'), datetime(2460340.5, '+1 month', 'utc', 'floor')"
            )?,
            "2024-03-02 00:00:00\t2024-03-02 00:00:00\t2024-03-02 00:00:00\n"
        );
    }
    // Active utc clears pending n_floor and cached YMD; active localtime preserves n_floor,
    // rejects local_ms >= DT_MS_MAX immediately, and refreshes cached YMD. Already-UTC / already-local
    // inputs are no-ops.
    let tz_sql = "SELECT quote(datetime('2024-01-31', '+1 month', 'utc', 'floor')), quote(datetime('2024-01-31', '+1 month', 'localtime', 'floor')), quote(datetime('2024-02-31', 'utc', '+0 months', 'floor')), quote(datetime('2024-02-31', 'localtime', '+0 months', 'floor')), quote(datetime(5373484.499999994, 'julianday', 'utc', '-1 day')), quote(datetime(5373484.499999994, 'julianday', 'localtime', '-1 day')), quote(datetime('2024-02-31 12:00:00Z', 'utc', 'floor')), quote(datetime('2024-02-31 12:00:00+02:00', 'utc', 'floor')), quote(datetime('2024-01-31 12:00:00Z', '+1 month', 'utc', 'floor')), quote(datetime('2024-01-31', 'utc', '+1 month', 'utc', 'floor')), quote(datetime('2024-01-31', 'localtime', '+1 month', 'localtime', 'floor')), quote(datetime('2024-01-31 12:00:00Z', '+1 month', 'localtime', 'utc', 'floor')), quote(datetime('9999-12-31 12:00:00', 'localtime', '+2 days', 'localtime', '-2 days')), quote(datetime('9999-12-31 12:00:00', 'utc', '+2 days', 'utc', '-2 days'))";
    assert_dt_row_at_zone(
        0,
        tz_sql,
        &[
            b"'2024-03-02 00:00:00'",
            b"'2024-02-29 00:00:00'",
            b"'2024-03-02 00:00:00'",
            b"'2024-03-02 00:00:00'",
            b"NULL",
            b"NULL",
            b"'2024-02-29 12:00:00'",
            b"'2024-02-29 10:00:00'",
            b"'2024-02-29 12:00:00'",
            b"'2024-02-29 00:00:00'",
            b"'2024-02-29 00:00:00'",
            b"'2024-03-02 12:00:00'",
            b"'9999-12-31 12:00:00'",
            b"'9999-12-31 12:00:00'",
        ],
    )?;
    assert_dt_row_at_zone(
        -28800,
        tz_sql,
        &[
            b"'2024-03-02 08:00:00'",
            b"'2024-02-28 16:00:00'",
            b"'2024-03-02 08:00:00'",
            b"'2024-03-01 16:00:00'",
            b"NULL",
            b"NULL",
            b"'2024-02-29 12:00:00'",
            b"'2024-02-29 10:00:00'",
            b"'2024-02-29 12:00:00'",
            b"'2024-02-29 08:00:00'",
            b"'2024-02-29 16:00:00'",
            b"'2024-03-02 12:00:00'",
            b"'9999-12-31 04:00:00'",
            b"'9999-12-31 20:00:00'",
        ],
    )?;
    assert_dt_row_at_zone(
        32400,
        tz_sql,
        &[
            b"'2024-03-01 15:00:00'",
            b"'2024-02-29 09:00:00'",
            b"'2024-03-01 15:00:00'",
            b"'2024-03-02 09:00:00'",
            b"NULL",
            b"NULL",
            b"'2024-02-29 12:00:00'",
            b"'2024-02-29 10:00:00'",
            b"'2024-02-29 12:00:00'",
            b"'2024-02-29 15:00:00'",
            b"'2024-02-29 09:00:00'",
            b"'2024-03-02 12:00:00'",
            b"'9999-12-31 21:00:00'",
            b"'9999-12-31 03:00:00'",
        ],
    )?;
    // localtime near DT_MS_MIN retains cached YMD for calendar recovery; localtime rejects
    // local_ms >= DT_MS_MAX immediately; active utc checks toLocaltime on both input and utc_ms.
    assert_dt_row_at_zone(
        -28800,
        "SELECT quote(datetime('-4713-11-24 12:00:00', 'localtime', '+1 month')), quote(datetime('-4713-11-24 12:00:00', 'localtime', 'start of day', '+1 day')), quote(datetime('-4713-11-24 12:00:00', 'localtime', 'weekday 0')), quote(datetime('-4713-11-24 12:00:00', 'localtime', 'utc', '+1 day')), quote(datetime('-4713-11-24 12:00:00', 'localtime', '+0000-00-01')), quote(datetime('-4713-11-24 12:00:00', 'localtime', '+0.5 months')), quote(datetime('9999-12-31 16:00:00', 'utc', '-1 day')), quote(datetime('9999-12-31 15:59:59.999', 'utc', 'subsec'))",
        &[
            b"'-4713-12-24 04:00:00'",
            b"'-4713-11-25 00:00:00'",
            b"'-4713-11-30 04:00:00'",
            b"NULL",
            b"'-4713-11-25 04:00:00'",
            b"'-4713-12-09 04:00:00'",
            b"NULL",
            b"'9999-12-31 23:59:59.999'",
        ],
    )?;
    assert_dt_row_at_zone(
        32400,
        "SELECT quote(datetime('9999-12-31 15:00:00', 'localtime', '-1 second')), quote(datetime('9999-12-31 23:00:00', 'localtime', '-1 day')), quote(datetime('9999-12-31 23:00:00', 'localtime', '-1 month')), quote(datetime('9999-12-31 14:59:59.999', 'localtime', 'subsec')), quote(datetime('9999-12-31 15:00:00', 'utc')), quote(datetime('9999-12-31 14:59:59.999', 'utc', 'subsec')), quote(datetime('-4713-11-24 20:59:59.999', 'utc', '+1 day')), quote(datetime('-4713-11-24 21:00:00', 'utc')), quote(datetime(0, 'utc', '+1 day')), quote(datetime('-4713-11-24 12:00:00', 'localtime', 'utc', '+1 day'))",
        &[
            b"NULL",
            b"NULL",
            b"NULL",
            b"'9999-12-31 23:59:59.999'",
            b"NULL",
            b"'9999-12-31 05:59:59.999'",
            b"NULL",
            b"'-4713-11-24 12:00:00'",
            b"NULL",
            b"'-4713-11-25 12:00:00'",
        ],
    )?;
    // Time-only inputs stay unmaterialized until computeJD runs: direct/post-subsec utc converts;
    // +0 days/floor/ceiling/+0 months promote nonzero offsets to UTC; ±YYYY-MM-DD shifts the
    // unmaterialized 2000-01-01 civil date before materializing tz_off_ms; start of */weekday
    // drop the pending offset without setting UTC. Dated inputs with an explicit timezone and
    // time-only inputs with an explicit zero offset start UTC (unsuffixed inputs start Unset).
    assert_dt_row_at_zone(
        -28800,
        "SELECT quote(datetime('12:00:00+02:00', 'utc')), quote(datetime('12:00:00+02:00', 'subsec', 'utc')), quote(datetime('12:00:00+02:00', '+0 days', 'utc')), quote(datetime('12:00:00+02:00', 'floor', 'utc')), quote(datetime('12:00:00+02:00', 'ceiling', 'utc')), quote(datetime('12:00:00+02:00', '+0 months', 'utc')), quote(datetime('12:00:00+02:00', 'localtime')), quote(datetime('12:00:00+02:00', 'start of day', 'utc')), quote(datetime('01:00:00+02:00', 'start of day')), quote(datetime('01:00:00+02:00', 'start of month', 'utc')), quote(datetime('01:00:00+02:00', 'start of year', 'utc')), quote(datetime('12:00:00+02:00', 'weekday 0')), quote(datetime('12:00:00+02:00', 'weekday 0', 'utc')), quote(datetime('12:00:00+00:00', 'utc')), quote(datetime('12:00:00Z', 'utc')), quote(datetime('2000-01-01 12:00:00+02:00', 'utc'))",
        &[
            b"'2000-01-01 18:00:00'",
            b"'2000-01-01 18:00:00.000'",
            b"'2000-01-01 10:00:00'",
            b"'2000-01-01 10:00:00'",
            b"'2000-01-01 10:00:00'",
            b"'2000-01-01 10:00:00'",
            b"'2000-01-01 02:00:00'",
            b"'2000-01-01 08:00:00'",
            b"'2000-01-01 00:00:00'",
            b"'2000-01-01 08:00:00'",
            b"'2000-01-01 08:00:00'",
            b"'2000-01-02 12:00:00'",
            b"'2000-01-02 20:00:00'",
            b"'2000-01-01 12:00:00'",
            b"'2000-01-01 12:00:00'",
            b"'2000-01-01 10:00:00'",
        ],
    )?;
    assert_dt_row_at_zone(
        -28800,
        "SELECT quote(datetime('24:00+02:00', 'utc')), quote(datetime('24:00+02:00', 'start of day', 'utc')), quote(datetime('24:00+02:00', 'weekday 0', 'utc')), quote(datetime('24:00Z', 'start of day', 'utc')), quote(datetime('24:00+02:00', '+0000-02-00')), quote(datetime('01:00:00+02:00', '+0000-02-00')), quote(datetime('01:00:00+02:00', '+0000-02-00', 'floor')), quote(datetime('01:00:00+02:00', '+0000-04-00')), quote(datetime('01:00:00+02:00', '-0000-01-00')), quote(datetime('01:00:00+02:00', '+0000-00-00', 'utc')), quote(datetime('01:00:00+02:00', 'subsec', '+0000-02-00')), quote(datetime('01:00:00.123+02:00', 'subsec', '+0000-02-00')), quote(datetime('01:00:00+02:00', '+8000-00-00')), quote(datetime('01:00:00+02:00', '-6713-00-00', '+328 days'))",
        &[
            b"'2000-01-02 06:00:00'",
            b"'2000-01-01 08:00:00'",
            b"'2000-01-02 08:00:00'",
            b"'2000-01-01 00:00:00'",
            b"'2000-03-01 22:00:00'",
            b"'2000-02-29 23:00:00'",
            b"'2000-02-29 23:00:00'",
            b"'2000-04-30 23:00:00'",
            b"'1999-11-30 23:00:00'",
            b"'1999-12-31 23:00:00'",
            b"'2000-02-29 23:00:00.000'",
            b"'2000-02-29 23:00:00.123'",
            b"NULL",
            b"'-4713-11-24 23:00:00'",
        ],
    )?;
    // Deliberate strict/exact-Gregorian contracts vs. SQLite date.c quirks:
    // eager out-of-range year rejection before tz recovery, digit-level 24:00 zero check
    // (even past f64 underflow at 309+ digits), and fixed-offset Gregorian localtime without
    // POSIX localtime_r proxy years on non-leap centuries (1900, 2100).
    assert_dt_row_at_zone(
        0,
        "SELECT quote(datetime('9999-12-31 24:00', 'localtime')), quote(datetime('9999-12-31 24:00', 'utc')), quote(datetime('-4714-12-31', 'utc')), quote(datetime('24:00:00.' || printf('%0309d', 1))), quote(datetime('1900-02-29', 'localtime', 'start of month'))",
        &[b"NULL", b"NULL", b"NULL", b"NULL", b"'1900-03-01 00:00:00'"],
    )?;
    assert_dt_row_at_zone(
        32400,
        "SELECT quote(datetime('2100-02-28 23:00', 'localtime', '+1 month'))",
        &[b"'2100-04-01 08:00:00'"],
    )?;
    Ok(())
}

#[test]
fn subsecond_modifier_and_subsec_subsecond_time_values_match_sqlite() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/dt-subsec", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        db.set_clock_wall_ns(1_700_000_000_123_000_000);
        db.set_zone_offset_s(3600);
        let cases: &[(Str, &[u8])] = &[
            (
                Str::lit("SELECT date('2020-01-01 12:34:56.789','subsecond')"),
                b"2020-01-01",
            ),
            (
                Str::lit("SELECT time('2020-01-01 12:34:56.789','SUBSECOND')"),
                b"12:34:56.789",
            ),
            (
                Str::lit("SELECT datetime('2020-01-01 12:34:56.789','SubSecond')"),
                b"2020-01-01 12:34:56.789",
            ),
            (
                Str::lit("SELECT quote(julianday('2020-01-01','subsecond'))"),
                b"2458849.5",
            ),
            (
                Str::lit("SELECT typeof(unixepoch('2020-01-01','subsecond'))"),
                b"real",
            ),
            (
                Str::lit("SELECT quote(unixepoch('2020-01-01','subsecond'))"),
                b"1577836800.0",
            ),
            (
                Str::lit(
                    "SELECT strftime('%Y-%m-%d %H:%M:%f','2020-01-01 12:34:56.789','subsecond')",
                ),
                b"2020-01-01 12:34:56.789",
            ),
            (
                Str::lit("SELECT strftime('%s','2020-01-01 12:34:56.789')"),
                b"1577882096",
            ),
            (
                Str::lit("SELECT strftime('%s','2020-01-01 12:34:56.789','subsec')"),
                b"1577882096.789",
            ),
            (
                Str::lit("SELECT strftime('%s','2020-01-01 12:34:56.789','subsecond')"),
                b"1577882096.789",
            ),
            (
                Str::lit("SELECT strftime('%S','2020-01-01 12:34:56.789','subsecond')"),
                b"56",
            ),
            (
                Str::lit("SELECT strftime('%s','2020-01-01','subsecond')"),
                b"1577836800.000",
            ),
            (
                Str::lit("SELECT strftime('%s','1970-01-01 00:00:00.000','subsecond')"),
                b"0.000",
            ),
            (
                Str::lit("SELECT strftime('%s','1969-12-31 23:59:59.5','subsecond')"),
                b"-0.500",
            ),
            (
                Str::lit("SELECT strftime('%s','1969-12-31 23:59:59.999','subsecond')"),
                b"-0.001",
            ),
            (
                Str::lit("SELECT strftime('%s','1969-12-31 23:59:59.0','subsecond')"),
                b"-1.000",
            ),
            (
                Str::lit("SELECT strftime('%s','0000-01-01 00:00:00.000','subsecond')"),
                b"-62167219200.000",
            ),
            (
                Str::lit("SELECT strftime('%s','9999-12-31 23:59:59.999','subsecond')"),
                b"253402300799.999",
            ),
            (
                Str::lit("SELECT typeof(unixepoch(0,'unixepoch','subsecond'))"),
                b"real",
            ),
            (
                Str::lit("SELECT quote(unixepoch(0,'unixepoch','subsecond'))"),
                b"0.0",
            ),
            (
                Str::lit("SELECT quote(unixepoch(0,'subsecond','unixepoch'))"),
                b"NULL",
            ),
            (
                Str::lit("SELECT quote(unixepoch(1700000000,'auto','subsecond'))"),
                b"1700000000.0",
            ),
            (
                Str::lit("SELECT quote(unixepoch(1700000000,'subsecond','auto'))"),
                b"NULL",
            ),
            (Str::lit("SELECT date('subsec')"), b"2023-11-14"),
            (Str::lit("SELECT time('subsecond')"), b"22:13:20.123"),
            (
                Str::lit("SELECT datetime('SUBSEC')"),
                b"2023-11-14 22:13:20.123",
            ),
            (
                Str::lit("SELECT quote(julianday('subsec'))"),
                b"2460263.4259273494",
            ),
            (Str::lit("SELECT typeof(unixepoch('subsec'))"), b"real"),
            (
                Str::lit("SELECT quote(unixepoch('subsec'))"),
                b"1700000000.123",
            ),
            (
                Str::lit("SELECT quote(unixepoch('subsecond'))"),
                b"1700000000.123",
            ),
            (
                Str::lit("SELECT strftime('%Y-%m-%d %H:%M:%f','subsec')"),
                b"2023-11-14 22:13:20.123",
            ),
            (
                Str::lit("SELECT strftime('%s','subsec')"),
                b"1700000000.123",
            ),
            (
                Str::lit("SELECT strftime('%s','subsecond')"),
                b"1700000000.123",
            ),
            (
                Str::lit("SELECT timediff('subsec','2023-11-14 22:13:20.000')"),
                b"+0000-00-00 00:00:00.123",
            ),
            (
                Str::lit("SELECT timediff('2023-11-14 22:13:20.000','subsecond')"),
                b"-0000-00-00 00:00:00.123",
            ),
            (
                Str::lit("SELECT datetime('subsec','+1 hour')"),
                b"2023-11-14 23:13:20.123",
            ),
            (
                Str::lit("SELECT datetime('subsec','utc')"),
                b"2023-11-14 22:13:20.123",
            ),
            (
                Str::lit("SELECT datetime('subsec','localtime')"),
                b"2023-11-14 23:13:20.123",
            ),
            (
                Str::lit("SELECT quote(unixepoch('subsec','auto'))"),
                b"1700000000.123",
            ),
            (
                Str::lit("SELECT quote(unixepoch('subsec','unixepoch'))"),
                b"NULL",
            ),
            (
                Str::lit("SELECT quote(unixepoch('subsec','julianday'))"),
                b"NULL",
            ),
            (
                Str::lit("SELECT quote(unixepoch(x'737562736563'))"),
                b"1700000000.123",
            ),
            (
                Str::lit("SELECT quote(unixepoch('subsec' || char(0) || 'x'))"),
                b"1700000000.123",
            ),
        ];
        for (sql, want) in cases.iter() {
            let v = &db.query(sql)?.rows[0].vals[0];
            assert!(matches!(v, OwnedVal::Text(got) if dropin_text_is(got, want)));
        }
        let _ = db.exec("CREATE TABLE bad(s TEXT)")?;
        let _ = db.exec("INSERT INTO bad VALUES(' subsec'),('subsec '),(' subsecond ')")?;
        let _ = db.exec("INSERT INTO bad VALUES('subseconds'),('subse')")?;
        let q = "SELECT count(unixepoch(s)) + count(unixepoch('2020-01-01',s)) FROM bad";
        assert_eq!(integer_cell(&db.query(q)?.rows[0].vals[0])?, 0);
        for &ddl in [
            "CREATE TABLE g1(a INT, g AS (unixepoch('subsec')))",
            "CREATE TABLE g2(a INT, g AS (datetime('subsecond')))",
            "CREATE TABLE g3(a INT, g AS (timediff('subsec','2020-01-01')))",
            "CREATE TABLE g4(a INT, g AS (timediff('2020-01-01','subsecond')))",
        ]
        .iter()
        {
            dt_assert_nondet_sql(db, ddl)?;
        }
        let _ = db.exec("CREATE TABLE rt(a TEXT, g AS (unixepoch(a)) STORED)")?;
        dt_assert_nondet_sql(db, "INSERT INTO rt(a) VALUES('subsec')")?;
        dt_assert_nondet_sql(db, "INSERT INTO rt(a) VALUES('subsecond')")?;
        assert_eq!(
            integer_cell(&db.query("SELECT count(*) FROM rt")?.rows[0].vals[0])?,
            0
        );
        Ok(())
    }
}

#[test]
fn dt_strftime_and_printf_helpers_enforce_max_buffered_record_before_growing() -> TestResult {
    let mut out = Bytes::with_capacity(MAX_BUFFERED_RECORD as usize);
    push_repeat_byte(&mut out, b'a', MAX_BUFFERED_RECORD - 9);
    let cap0 = out.capacity() as u64;
    assert!(matches!(
        dt_strftime(0, false, b"%F", &mut out),
        Err(Error::ResourceLimit)
    ));
    assert_eq!(out.len() as u64, MAX_BUFFERED_RECORD - 9);
    assert_eq!(out.capacity() as u64, cap0);
    assert!(dt_strftime(0, false, b"%T", &mut out)?);
    assert_eq!(out.len() as u64, MAX_BUFFERED_RECORD - 1);
    assert!(matches!(
        dt_strftime(-500, true, b"%s", &mut out),
        Err(Error::ResourceLimit)
    ));
    assert!(dt_strftime(0, false, b"%s", &mut out)?);
    assert_eq!(out.len() as u64, MAX_BUFFERED_RECORD);
    for &spec in [&b"x"[..], &b"%Y"[..], &b"%f"[..], &b"%J"[..]].iter() {
        assert!(matches!(
            dt_strftime(0, false, spec, &mut out),
            Err(Error::ResourceLimit)
        ));
        assert_eq!(out.len() as u64, MAX_BUFFERED_RECORD);
    }
    assert!(!dt_strftime(0, false, b"%q", &mut out)?);
    assert!(out.len() as u64 == MAX_BUFFERED_RECORD && out.capacity() as u64 == cap0);
    let mut gb = Bytes::new();
    assert!(matches!(
        push_grouped_digits(&mut gb, b"1234", 4, true, MAX_BUFFERED_RECORD - 4),
        Err(Error::ResourceLimit)
    ));
    assert_eq!(gb.len() as u64, 0);
    push_grouped_digits(&mut gb, b"1234", 4, true, MAX_BUFFERED_RECORD - 5)?;
    assert!(gb == b"1,234");
    assert!(matches!(
        group_float_int(b"1234.5", MAX_BUFFERED_RECORD - 6),
        Err(Error::ResourceLimit)
    ));
    let Some(gf) = group_float_int(b"1234.5", MAX_BUFFERED_RECORD - 7)? else {
        return Err(Error::Corrupt.into());
    };
    assert!(gf == b"1,234.5");
    let mut fb = Bytes::new();
    let mut tb = Bytes::new();
    let f2 = FloatFormat {
        conv: b'f',
        precision: 2,
        alt: false,
        alt2: false,
    };
    assert!(matches!(
        render_float_reserved(f2, 1.0, MAX_BUFFERED_RECORD - 3, FloatSign::Absent, &mut fb),
        Err(Error::ResourceLimit)
    ));
    assert_eq!(fb.len() as u64, 0);
    let _ = render_float_reserved(f2, 1.0, MAX_BUFFERED_RECORD - 4, FloatSign::Absent, &mut fb)?;
    assert!(fb == b"1.00");
    let gmax = FloatFormat {
        conv: b'g',
        precision: MAX_BUFFERED_RECORD,
        alt: false,
        alt2: false,
    };
    let _ = render_float_reserved(
        gmax,
        1.0,
        MAX_BUFFERED_RECORD - 1,
        FloatSign::Absent,
        &mut tb,
    )?;
    assert!(tb == b"1");
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/fmt-cap", "")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let m1 = 1_048_576u64;
        let m100 = 100_000_000u64;
        for (sql, lim) in [
            (Str::lit("SELECT printf('x%.*d', 67108864, 1)"), m1),
            (Str::lit("SELECT printf('%+.*d', 67108864, 1)"), m1),
            (Str::lit("SELECT printf('x%.*x', 67108864, 1)"), m1),
            (Str::lit("SELECT printf('%#.*x', 67108863, 1)"), m1),
            (Str::lit("SELECT printf('x%.*f', 67108862, 1.0)"), m1),
            (Str::lit("SELECT printf('%.*f', 67108862, -1.0)"), m1),
            (Str::lit("SELECT printf('%+.*f', 67108862, 1.0)"), m1),
            (Str::lit("SELECT printf('%#.*f', 67108862, -1.0)"), m1),
            (Str::lit("SELECT printf('x%.*c', 67108864, 'a')"), m1),
            (Str::lit("SELECT printf('x%.*c', 67108864, '')"), m1),
            (Str::lit("SELECT printf('x%.*c', 33554432, char(233))"), m1),
            (Str::lit("SELECT printf('%67108860s%Q', '', 'a''')"), m100),
            (Str::lit("SELECT printf('%,.*f', 67108858, -1000.0)"), m100),
            (Str::lit("SELECT printf('x%,.*f', 67108858, 1000.0)"), m100),
        ]
        .iter()
        {
            let h0 = heap_bytes();
            assert!(matches!(db.exec(sql), Err(Error::ResourceLimit)));
            assert!(heap_bytes().saturating_sub(h0) < *lim);
        }
        let hx = heap_bytes();
        assert!(matches!(
            db.query("SELECT length(printf('%.*x', 1000000, 1))")?.rows[0].vals[0],
            OwnedVal::Int(1_000_000)
        ));
        assert!(heap_bytes().saturating_sub(hx) < 4_000_000);
        for &sql in [
            "SELECT length(printf('%67108860s%Q', '', 'ab'))",
            "SELECT length(printf('%67108862s%#.0f', '', -0.1))",
        ]
        .iter()
        {
            assert!(matches!(
                db.query(sql)?.rows[0].vals[0],
                OwnedVal::Int(67108864)
            ));
        }
        let mut sq = db.prepare("SELECT length(printf('%q', ?1))")?;
        let rq = 'try_3: {
            match sq.bind(1, &OwnedVal::Text(vec![b'a'; 33_554_432])) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            if (match sq.step(db) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            }) != StepResult::Row
            {
                break 'try_3 Err(Error::Corrupt);
            }
            Ok((match sq.column(0) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            })
            .clone())
        };
        checked_finish(sq, db)?;
        assert!(matches!(rq, Ok(OwnedVal::Int(33_554_432))));
        let mut s2 = db.prepare("SELECT printf('%59108864s%Q', '', ?1)")?;
        let r2 = 'try_4: {
            match s2.bind(1, &OwnedVal::Text(vec![b'\''; 6_000_000])) {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            let hq = heap_bytes();
            let er = s2.step(db);
            Ok((
                matches!(er, Err(Error::ResourceLimit)),
                heap_bytes().saturating_sub(hq),
            ))
        };
        assert!(matches!(checked_finish(s2, db), Err(Error::ResourceLimit)));
        let Ok((q_err, q_hb)) = r2 else {
            return Err(Error::Corrupt.into());
        };
        assert!(q_err);
        assert!(q_hb < 68_000_000);
    }
    assert_dt_row_at_zone(0, "SELECT printf('x%.*g', 67108864, 1.0)", &[b"x1"])?;
    Ok(())
}
