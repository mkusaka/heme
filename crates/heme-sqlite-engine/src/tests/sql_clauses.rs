use super::*;

#[test]
fn order_by_and_group_by_treat_only_integer_literals_up_to_2147483647_as_ordinals() -> TestResult {
    let _fs = MemRoot::new();
    let mut db = Scoped::new(
        Database::open_writer("/clauses_ord.db", "/")?,
        Database::close,
    );
    db.exec("CREATE TABLE t(a INT, b TEXT); INSERT INTO t VALUES (2, 'y'), (1, 'x'), (3, 'z');")?;
    let order = "SELECT a FROM t ORDER BY";
    let group = "SELECT count(*) FROM t GROUP BY";
    let union = "SELECT a FROM t UNION SELECT a FROM t ORDER BY";
    let list = |db: &mut Database, sql: &str| -> Result<Vec<i64>, Error> {
        db.query(sql)?
            .rows
            .iter()
            .map(|r| integer_cell(&r.vals[0]))
            .collect()
    };
    for term in [
        "1",
        "+1",
        "- -1",
        "0x0000000000000001",
        "0_1",
        "2147483648, a",
    ] {
        assert_eq!(list(&mut db, &format!("{order} {term}"))?, [1, 2, 3]);
    }
    assert_eq!(list(&mut db, &format!("{union} 1 DESC"))?, [3, 2, 1]);
    for (prefix, terms) in [
        (
            order,
            &[
                "0",
                "-1",
                "2147483647",
                "+2147483647",
                "(2147483647)",
                "-2147483647",
                "-(-2147483647)",
                "2_147_483_647",
                "0x7fffffff",
                "-0x7fffffff",
                "00000000002147483647",
            ][..],
        ),
        (group, &["0", "-1", "2147483647", "-2147483647"]),
        (union, &["2147483647"]),
    ] {
        for term in terms {
            assert!(
                matches!(db.query(&format!("{prefix} {term}")), Err(Error::Sql(_))),
                "{prefix} {term}"
            );
        }
    }
    for term in [
        "2147483648",
        "+2147483648",
        "(2147483648)",
        "-2147483648",
        "(-2147483648)",
        "-(-2147483648)",
        "-2147483649",
        "2_147_483_648",
        "00000000002147483648",
        "9223372036854775807",
        "-9223372036854775808",
        "0x80000000",
        "-0x80000000",
        "0xffffffff",
        "0xffffffffffffffff",
        "-0xffffffffffffffff",
        "0xffffffff80000001",
        "2147483648 DESC NULLS FIRST",
        "2147483648 COLLATE NOCASE",
    ] {
        assert_eq!(
            list(&mut db, &format!("{order} {term}"))?,
            [2, 1, 3],
            "{term}"
        );
    }
    for term in [
        "2147483648",
        "-2147483648",
        "(-2147483648)",
        "-2147483649",
        "9223372036854775807",
        "0xffffffffffffffff",
    ] {
        assert_eq!(list(&mut db, &format!("{group} {term}"))?, [3]);
    }
    assert_eq!(
        list(&mut db, "SELECT rank() OVER (ORDER BY 2147483648) FROM t")?,
        [1, 1, 1]
    );
    for op in ["UNION", "UNION ALL"] {
        assert!(matches!(
            db.query(&format!(
                "SELECT a FROM t {op} SELECT a FROM t ORDER BY 2147483648"
            )),
            Err(Error::Unsupported)
        ));
    }
    Ok(())
}
