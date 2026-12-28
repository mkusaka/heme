use super::*;

#[test]
fn datetime_decimal_modifiers_round_once_and_julianday_avoids_double_rounding() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/dt-prec.db", "/")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        let mod_cases: [(Str, &[u8]); 10] = [
            (Str::lit("+26.2865 seconds"), b"26.287"),
            (Str::lit("-23.3855 seconds"), b"36.614"),
            (Str::lit("+19.7025 seconds"), b"19.703"),
            (Str::lit("-10.7375 seconds"), b"49.262"),
            (Str::lit("+.5 seconds"), b"00.500"),
            (Str::lit("+1. seconds"), b"01.000"),
            (Str::lit("-.5 seconds"), b"59.500"),
            (Str::lit("+1e-2 seconds"), b"00.010"),
            (Str::lit("+1e-999 seconds"), b"00.000"),
            (Str::lit("+0.0 seconds"), b"00.000"),
        ];
        for (modifier, want) in mod_cases.iter() {
            let res = db.query(&format!(
                "SELECT strftime('%f', '2024-01-01', '{modifier}')"
            ))?;
            assert!(matches!(&res.rows[0].vals[0], OwnedVal::Text(got) if got == want));
        }
        for &bad in [
            "+. seconds",
            ".5 seconds",
            "+1e seconds",
            "+1e999 seconds",
            "+inf seconds",
        ]
        .iter()
        {
            let res = db.query(&format!("SELECT strftime('%f', '2024-01-01', '{bad}')"))?;
            assert!(matches!(res.rows[0].vals[0], OwnedVal::Null));
        }
        let jd = db.query("SELECT julianday(2487256.9570662), julianday(530542.504943829)")?;
        assert!(matches!(&jd.rows[0].vals[0], OwnedVal::Real(j1) if *j1 == 2487256.9570662039));
        assert!(matches!(&jd.rows[0].vals[1], OwnedVal::Real(j2) if *j2 == 530542.50494383101));
        let jd_q = db.query(
            "SELECT quote(julianday(2487256.9570662)), quote(julianday(530542.504943829))",
        )?;
        assert!(matches!(&jd_q.rows[0].vals[0], OwnedVal::Text(q1) if q1 == b"2487256.9570662039"));
        assert!(matches!(&jd_q.rows[0].vals[1], OwnedVal::Text(q2) if q2 == b"530542.50494383101"));
        // Single-division helper matches Julian-day boundaries and Unix epoch.
        let b_head = "SELECT julianday('-4713-11-24 12:00:00'), julianday('1970-01-01'), ";
        let b_tail = "julianday('9999-12-31 23:59:59.999')";
        let bounds = db.query(&format!("{b_head}{b_tail}"))?;
        assert!(matches!(&bounds.rows[0].vals[0], OwnedVal::Real(j_min) if *j_min == 0.0));
        assert!(matches!(&bounds.rows[0].vals[1], OwnedVal::Real(j_ep) if *j_ep == 2440587.5));
        assert!(
            matches!(&bounds.rows[0].vals[2], OwnedVal::Real(j_max) if *j_max == 5373484.4999999888)
        );
        // strftime('%J') also goes through dt_ms_to_jd (its separate 16-digit
        // general_body rounding on 530542.504943829 is tracked outside #3356).
        let fmt_j = db.query("SELECT strftime('%J', 2487256.9570662)")?;
        assert!(matches!(&fmt_j.rows[0].vals[0], OwnedVal::Text(f1) if f1 == b"2487256.957066204"));
        Ok(())
    }
}
