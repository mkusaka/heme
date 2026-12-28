use super::*;

#[test]
fn negating_runtime_zero_clears_sign_while_literal_0_0_preserves_it() -> TestResult {
    let empty = Buf {
        row: b"",
        lits: b"",
        agg: b"",
    };
    assert!(matches!(arith_neg(Val::Real(0.0), empty), Val::Real(pz) if pz.to_bits() == 0));
    assert!(matches!(arith_neg(Val::Real(-0.0), empty), Val::Real(nz) if nz.to_bits() == 0));
    assert!(matches!(arith_neg(Val::Real(1.5), empty), Val::Real(pos) if pos == -1.5));
    assert!(matches!(arith_neg(Val::Real(-1.5), empty), Val::Real(neg) if neg == 1.5));
    assert!(
        matches!(arith_neg(Val::Real(f64::INFINITY), empty), Val::Real(ni) if ni == f64::NEG_INFINITY)
    );
    assert!(
        matches!(arith_neg(Val::Real(f64::NEG_INFINITY), empty), Val::Real(pi) if pi == f64::INFINITY)
    );
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/neg-zero.db", "/")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        // Issue #3354 repro 1: UPDATE with negated stored 0.0 stores INTEGER 0.
        let _ = db.exec("CREATE TABLE t(a REAL, b INT); INSERT INTO t VALUES(0.0, 1)")?;
        let _ = db.exec("UPDATE t SET b = -a")?;
        let r1 = db.query("SELECT b, typeof(b) FROM t")?;
        assert!(matches!(r1.rows[0].vals[0], OwnedVal::Int(0)));
        assert!(matches!(&r1.rows[0].vals[1], OwnedVal::Text(ty1) if ty1 == b"integer"));
        // Issue #3354 repro 2: STRICT stored generated column accepts -a for a = 0.0.
        let _ = db.exec("CREATE TABLE s(a REAL, b INT AS (-a) STORED) STRICT")?;
        let _ = db.exec("INSERT INTO s(a) VALUES(0.0)")?;
        let r2 = db.query("SELECT b, typeof(b) FROM s")?;
        assert!(matches!(r2.rows[0].vals[0], OwnedVal::Int(0)));
        assert!(matches!(&r2.rows[0].vals[1], OwnedVal::Text(ty2) if ty2 == b"integer"));
        // Literal -0.0 and -(+...0.0) keep the sign bit and remain REAL in INT columns.
        let real_exprs: [Str; 14] = [
            Str::lit("-0.0"),
            Str::lit("-(0.0)"),
            Str::lit("-(+0.0)"),
            Str::lit("-+(+0.0)"),
            Str::lit("-(+(+(0.0)))"),
            Str::lit("+(-0.0)"),
            Str::lit("-0.0e0"),
            Str::lit("-0e0"),
            Str::lit("-1e-999"),
            Str::lit("-(+1e-999)"),
            Str::lit("(-0.0) COLLATE BINARY"),
            Str::lit("- 0.0 COLLATE BINARY"),
            Str::lit("-(+0.0) COLLATE BINARY"),
            Str::lit("CASE WHEN 1 THEN -0.0 END"),
        ];
        let _ = db.exec("CREATE TABLE keep_real(a INT)")?;
        for expr in real_exprs.iter() {
            let _ = db.exec("DELETE FROM keep_real")?;
            let _ = db.exec(&format!("INSERT INTO keep_real VALUES({expr})"))?;
            let row = db.query("SELECT a, typeof(a) FROM keep_real")?;
            assert!(
                matches!(&row.rows[0].vals[0], OwnedVal::Real(fv) if (*fv).to_bits() == (1u64 << 63))
            );
            assert!(matches!(&row.rows[0].vals[1], OwnedVal::Text(ty) if ty == b"real"));
        }
        // Double/triple negation, COLLATE on the inner literal, and non-literals fold to INT 0.
        let int_exprs: [Str; 13] = [
            Str::lit("-(-0.0)"),
            Str::lit("- -0.0"),
            Str::lit("- - -0.0"),
            Str::lit("-(+(-0.0))"),
            Str::lit("-(-(+0.0))"),
            Str::lit("-(0.0 COLLATE BINARY)"),
            Str::lit("-(+0.0 COLLATE BINARY)"),
            Str::lit("-'0.0'"),
            Str::lit("-'-0.0'"),
            Str::lit("-(1.0 - 1.0)"),
            Str::lit("-CAST(0 AS REAL)"),
            Str::lit("-X'302e30'"),
            Str::lit("0 - 0.0"),
        ];
        let _ = db.exec("CREATE TABLE to_int(a INT)")?;
        for expr in int_exprs.iter() {
            let _ = db.exec("DELETE FROM to_int")?;
            let _ = db.exec(&format!("INSERT INTO to_int VALUES({expr})"))?;
            let row = db.query("SELECT a, typeof(a) FROM to_int")?;
            assert!(matches!(row.rows[0].vals[0], OwnedVal::Int(0)));
            assert!(matches!(&row.rows[0].vals[1], OwnedVal::Text(ty) if ty == b"integer"));
        }
        let _ = db.exec("DELETE FROM to_int; INSERT INTO to_int SELECT -(SELECT 0.0)")?;
        let sub_row = db.query("SELECT a, typeof(a) FROM to_int")?;
        assert!(matches!(sub_row.rows[0].vals[0], OwnedVal::Int(0)));
        assert!(matches!(&sub_row.rows[0].vals[1], OwnedVal::Text(st) if st == b"integer"));
        // Stored -0.0 and 0.0 both yield INT 0 when negated; UPSERT DO UPDATE does the same.
        let _ =
            db.exec("CREATE TABLE stored_r(x REAL); INSERT INTO stored_r VALUES(-0.0), (0.0)")?;
        let _ = db.exec("DELETE FROM to_int; INSERT INTO to_int SELECT -x FROM stored_r")?;
        let neg_rows = db.query("SELECT typeof(a) FROM to_int ORDER BY rowid")?;
        assert!(matches!(&neg_rows.rows[0].vals[0], OwnedVal::Text(nt0) if nt0 == b"integer"));
        assert!(matches!(&neg_rows.rows[1].vals[0], OwnedVal::Text(nt1) if nt1 == b"integer"));
        let _ = db.exec("CREATE TABLE up(id INT PRIMARY KEY, a REAL, b INT)")?;
        let _ = db.exec("INSERT INTO up VALUES(1, 0.0, 9)")?;
        let _ = db.exec(
            "INSERT INTO up VALUES(1, 0.0, 9) ON CONFLICT(id) DO UPDATE SET b = -excluded.a",
        )?;
        let up_row = db.query("SELECT b, typeof(b) FROM up WHERE id = 1")?;
        assert!(matches!(up_row.rows[0].vals[0], OwnedVal::Int(0)));
        assert!(matches!(&up_row.rows[0].vals[1], OwnedVal::Text(ut) if ut == b"integer"));
        // DEFAULT expressions preserve literal -0.0 and clear repeated negation (even and odd).
        let defs_head = "CREATE TABLE defs(k INT, a INT DEFAULT -0.0, b INT DEFAULT (-(+0.0)), ";
        let defs_mid = "c INT DEFAULT (-(-0.0)), d INT DEFAULT (- -0.0), ";
        let defs_end =
            "e INT DEFAULT (-(-(-0.0))), f INT DEFAULT (- - -0.0), g INT DEFAULT (-0.0))";
        let _ = db.exec(&format!("{defs_head}{defs_mid}{defs_end}"))?;
        let _ = db.exec("INSERT INTO defs(k) VALUES(1)")?;
        let dr_sql = "SELECT typeof(a), typeof(b), typeof(c), typeof(d), ";
        let dr = db.query(&format!(
            "{dr_sql}typeof(e), typeof(f), typeof(g) FROM defs"
        ))?;
        assert!(matches!(&dr.rows[0].vals[0], OwnedVal::Text(da) if da == b"real"));
        assert!(matches!(&dr.rows[0].vals[1], OwnedVal::Text(db_ty) if db_ty == b"real"));
        assert!(matches!(&dr.rows[0].vals[2], OwnedVal::Text(dc) if dc == b"integer"));
        assert!(matches!(&dr.rows[0].vals[3], OwnedVal::Text(dd) if dd == b"integer"));
        assert!(matches!(&dr.rows[0].vals[4], OwnedVal::Text(de) if de == b"integer"));
        assert!(matches!(&dr.rows[0].vals[5], OwnedVal::Text(df) if df == b"integer"));
        assert!(matches!(&dr.rows[0].vals[6], OwnedVal::Text(dg) if dg == b"real"));
        // STRICT CREATE TABLE and ALTER TABLE ADD COLUMN accept triple-negated 0.0 defaults.
        let sd_head = "CREATE TABLE strict_d(k INT, a INT DEFAULT (-(-(-0.0))), ";
        let sd_tail = "b INT DEFAULT (- - -0.0), c INT DEFAULT (-(-0.0))) STRICT";
        let _ = db.exec(&format!("{sd_head}{sd_tail}"))?;
        let _ = db.exec("INSERT INTO strict_d(k) VALUES(1)")?;
        let sdr = db.query("SELECT a, typeof(a), b, typeof(b), c, typeof(c) FROM strict_d")?;
        assert!(matches!(sdr.rows[0].vals[0], OwnedVal::Int(0)));
        assert!(matches!(&sdr.rows[0].vals[1], OwnedVal::Text(sda) if sda == b"integer"));
        assert!(matches!(sdr.rows[0].vals[2], OwnedVal::Int(0)));
        assert!(matches!(&sdr.rows[0].vals[3], OwnedVal::Text(sdb) if sdb == b"integer"));
        assert!(matches!(sdr.rows[0].vals[4], OwnedVal::Int(0)));
        assert!(matches!(&sdr.rows[0].vals[5], OwnedVal::Text(sdc) if sdc == b"integer"));
        let _ = db.exec("CREATE TABLE strict_d_bad(k INT, a INT DEFAULT (-0.0)) STRICT")?;
        assert!(matches!(
            db.exec("INSERT INTO strict_d_bad(k) VALUES(1)"),
            Err(Error::Constraint)
        ));
        // Separate DB: re-admitting a STRICT INT short record with any REAL default
        // (even 0.0) on a later CREATE TABLE hits admit.blood's strict_default refusal.
        let alt_db = Database::open_writer("/neg-zero-alter.db", "/")?;
        let mut alt_db_scope = Scoped::new(alt_db, Database::close);
        let alt_db = &mut *alt_db_scope;
        let _ = alt_db.exec("CREATE TABLE s(k INT) STRICT; INSERT INTO s VALUES(1)")?;
        let _ = alt_db.exec("ALTER TABLE s ADD COLUMN a INT DEFAULT (-(-(-0.0)))")?;
        let _ = alt_db.exec("INSERT INTO s(k) VALUES(2)")?;
        let sar = alt_db.query("SELECT a, typeof(a) FROM s ORDER BY k")?;
        assert_eq!(sar.rows.len() as u64, 2);
        assert!(matches!(sar.rows[0].vals[0], OwnedVal::Int(0)));
        assert!(matches!(&sar.rows[0].vals[1], OwnedVal::Text(sa0) if sa0 == b"integer"));
        assert!(matches!(sar.rows[1].vals[0], OwnedVal::Int(0)));
        assert!(matches!(&sar.rows[1].vals[1], OwnedVal::Text(sa1) if sa1 == b"integer"));
        assert!(matches!(
            alt_db.exec("ALTER TABLE s ADD COLUMN bad INT DEFAULT (-0.0)"),
            Err(Error::Sql(_))
        ));
        // negate_default fallback clears zero signs and negates nonzero values and infinities.
        assert!(
            matches!(negate_default(&Dflt::Real(0.0), None), Dflt::Real(nd_pz) if nd_pz.to_bits() == 0)
        );
        assert!(
            matches!(negate_default(&Dflt::Real(-0.0), None), Dflt::Real(nd_nz) if nd_nz.to_bits() == 0)
        );
        assert!(matches!(negate_default(&Dflt::Real(1.5), None), Dflt::Real(nd_p) if nd_p == -1.5));
        assert!(matches!(negate_default(&Dflt::Real(-1.5), None), Dflt::Real(nd_n) if nd_n == 1.5));
        assert!(
            matches!(negate_default(&Dflt::Real(f64::INFINITY), None), Dflt::Real(nd_i) if nd_i == f64::NEG_INFINITY)
        );
        // Bound parameters behave like runtime values, not negated float literals.
        let _ = db.exec("CREATE TABLE strict_i(a INT) STRICT")?;
        let _ = db.exec_params("INSERT INTO strict_i VALUES(-?1)", &[OwnedVal::Real(0.0)])?;
        let _ = db.exec_params(
            "INSERT INTO strict_i VALUES(-(?1))",
            &[OwnedVal::Real(-0.0)],
        )?;
        let _ = db.exec_params(
            "INSERT INTO strict_i VALUES(-(+?1))",
            &[OwnedVal::Real(0.0)],
        )?;
        let p_rows = db.query("SELECT a, typeof(a) FROM strict_i ORDER BY rowid")?;
        assert_eq!(p_rows.rows.len() as u64, 3);
        assert!(matches!(p_rows.rows[0].vals[0], OwnedVal::Int(0)));
        assert!(matches!(p_rows.rows[1].vals[0], OwnedVal::Int(0)));
        assert!(matches!(p_rows.rows[2].vals[0], OwnedVal::Int(0)));
        let _ = db.exec("DELETE FROM keep_real")?;
        let _ = db.exec_params(
            "INSERT INTO keep_real VALUES(?1)",
            &[OwnedVal::Real(f64::from_bits((1u64 << 63)))],
        )?;
        let pb = db.query("SELECT a, typeof(a) FROM keep_real")?;
        assert!(
            matches!(&pb.rows[0].vals[0], OwnedVal::Real(pf) if (*pf).to_bits() == (1u64 << 63))
        );
        // Literal provenance is per node: a literal after -?1 still keeps -0.0.
        let _ = db.exec("CREATE TABLE mix(a INT, b INT, c INT, d INT)")?;
        let _ = db.exec_params(
            "INSERT INTO mix VALUES(-?1, -0.0, -(+0.0), -?1)",
            &[OwnedVal::Real(0.0)],
        )?;
        let mr = db.query("SELECT typeof(a), typeof(b), typeof(c), typeof(d) FROM mix")?;
        assert!(matches!(&mr.rows[0].vals[0], OwnedVal::Text(ma) if ma == b"integer"));
        assert!(matches!(&mr.rows[0].vals[1], OwnedVal::Text(mb) if mb == b"real"));
        assert!(matches!(&mr.rows[0].vals[2], OwnedVal::Text(mc) if mc == b"real"));
        assert!(matches!(&mr.rows[0].vals[3], OwnedVal::Text(md) if md == b"integer"));
        // query_params takes parse_bound (slots: .None), pushing bound values as .Lit nodes.
        let zero_bounds: [f64; 2] = [0.0, -0.0];
        for &bound in zero_bounds.iter() {
            let qp = db.query_params("SELECT -?1, -0.0, -(+0.0), -?1", &[OwnedVal::Real(bound)])?;
            assert!(matches!(&qp.rows[0].vals[0], OwnedVal::Real(q0) if (*q0).to_bits() == 0));
            assert!(
                matches!(&qp.rows[0].vals[1], OwnedVal::Real(q1) if (*q1).to_bits() == (1u64 << 63))
            );
            assert!(
                matches!(&qp.rows[0].vals[2], OwnedVal::Real(q2) if (*q2).to_bits() == (1u64 << 63))
            );
            assert!(matches!(&qp.rows[0].vals[3], OwnedVal::Real(q3) if (*q3).to_bits() == 0));
        }
        // STRICT rejects literal -0.0 and -(+0.0).
        assert!(matches!(
            db.exec("INSERT INTO strict_i VALUES(-0.0)"),
            Err(Error::Constraint)
        ));
        assert!(matches!(
            db.exec("INSERT INTO strict_i VALUES(-(+0.0))"),
            Err(Error::Constraint)
        ));
        let _ = db.exec("CREATE TABLE strict_g(k INT, b INT AS (-0.0) STORED) STRICT")?;
        assert!(matches!(
            db.exec("INSERT INTO strict_g(k) VALUES(1)"),
            Err(Error::Constraint)
        ));
        // likelihood() still rejects literal -0.0 forms.
        assert!(matches!(
            db.query("SELECT likelihood(1, -0.0)"),
            Err(Error::Sql(_))
        ));
        assert!(matches!(
            db.query("SELECT likelihood(1, -(0.0))"),
            Err(Error::Sql(_))
        ));
        assert!(matches!(
            db.query("SELECT likelihood(1, -(+0.0))"),
            Err(Error::Sql(_))
        ));
        Ok(())
    }
}
