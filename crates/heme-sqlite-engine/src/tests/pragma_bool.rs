use super::*;

// sqlite3GetBoolean parity (SQLite 3.55.0): exact case-insensitive "on"/"yes"/"true",
// or a non-zero leading signed 32-bit integer (SQLite 3.55.0 removed the <=3.54 u8 truncation).
pub fn pragma_bool_read_i64(db: &mut Database, sql: &str) -> Result<i64, Error> {
    let mut st = db.prepare(sql)?;
    let res = 'try_1: {
        if (match st.step(db) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        }) != StepResult::Row
        {
            break 'try_1 Err(Error::Corrupt);
        }
        let v = (match st.column(0) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        })
        .clone();
        if (match st.step(db) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        }) != StepResult::Done
        {
            break 'try_1 Err(Error::Corrupt);
        }
        Ok(v)
    };
    checked_finish(st, db)?;
    match res {
        Ok(OwnedVal::Int(n)) => Ok(n),
        Ok(_) => Err(Error::Corrupt),
        Err(e) => Err(e),
    }
}

#[test]
fn pragma_boolean_values_match_sqlite3getboolean_32_bit_rules_sqlite_3_55_0() -> TestResult {
    {
        let _fs = MemRoot::new();

        let db = Database::open_writer("/pragma_bool.db", "/")?;
        let mut db_scope = Scoped::new(db, Database::close);
        let db = &mut *db_scope;
        // Oracle: SQLite 3.55.0 (matches #1745 target; <=3.54 returned 0 for 256/2147483392/0x100/'256abc').
        let cases: [(Str, i64); 44] = [
            (Str::lit("0"), 0),
            (Str::lit("1"), 1),
            (Str::lit("-1"), 0),
            (Str::lit("2"), 1),
            (Str::lit("255"), 1),
            (Str::lit("256"), 1),
            (Str::lit("257"), 1),
            (Str::lit("2147483392"), 1),
            (Str::lit("2147483647"), 1),
            (Str::lit("2147483648"), 0),
            (Str::lit("2147483649"), 0),
            (Str::lit("-2147483648"), 0),
            (Str::lit("-2147483649"), 0),
            (Str::lit("4294967296"), 0),
            (Str::lit("99999999999999999999"), 0),
            (
                Str::lit(
                    "1000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000",
                ),
                0,
            ),
            (Str::lit("+2147483647"), 1),
            (Str::lit("+2147483648"), 0),
            (Str::lit("0x10"), 1),
            (Str::lit("0x100"), 1),
            (Str::lit("0x101"), 1),
            (Str::lit("0x7fffffff"), 1),
            (Str::lit("0x80000000"), 0),
            (Str::lit("'on'"), 1),
            (Str::lit("'off'"), 0),
            (Str::lit("'true'"), 1),
            (Str::lit("'false'"), 0),
            (Str::lit("'yes'"), 1),
            (Str::lit("'no'"), 0),
            (Str::lit("'1'"), 1),
            (Str::lit("'0'"), 0),
            (Str::lit("'+1'"), 0),
            (Str::lit("' 1'"), 0),
            (Str::lit("'00000000000000000001'"), 1),
            (Str::lit("'0x00000000000000000000000000000001'"), 1),
            (Str::lit("'256abc'"), 1),
            (Str::lit("'2147483648'"), 0),
            (Str::lit("'-1'"), 0),
            (Str::lit("'1abc'"), 1),
            (Str::lit("'1é'"), 1),
            (Str::lit("'0x'"), 0),
            (Str::lit("'0xg'"), 0),
            (Str::lit("'0x10garbage'"), 1),
            (Str::lit("''"), 0),
        ];
        for &pragma in ["trusted_schema", "foreign_keys"].iter() {
            for pair in cases.iter() {
                let lit = &pair.0;
                let want = pair.1;
                // Seed the opposite state so a false value must clear an ON
                // pragma and a true value must set an OFF one.
                let seed = if want == 1 { "0" } else { "1" };
                let _ = db.exec(&Str::from(format!("PRAGMA {pragma} = {seed}")))?;
                let _ = db.exec(&Str::from(format!("PRAGMA {pragma} = {lit}")))?;
                assert_eq!(
                    pragma_bool_read_i64(db, &Str::from(format!("PRAGMA {pragma}")))?,
                    want
                );
            }
        }
        Ok(())
    }
}
