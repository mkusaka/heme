//! Checks this port adds beside the upstream tests. Not generated.

use super::*;

fn table_with(rows: u64) -> Result<(), Error> {
    let mut db = Database::open_writer("/n", "/")?;
    let mut sql = Str::from(
        "CREATE TABLE t(id INTEGER PRIMARY KEY, a TEXT, b INT); INSERT INTO t VALUES(0,'x',0)",
    );
    for i in 1..rows {
        sql.push_str(&Str::from(format!(",({i},'row {i}',{i})")));
    }
    let done = db.exec(&sql);
    Database::close(db);
    done.map(drop)
}

/// Allocations of one `query` on a connection that already ran it.
fn query_allocs(sql: &str) -> Result<u64, Error> {
    let mut db = Database::open("/n")?;
    db.query(sql)?;
    db.exec("BEGIN")?;
    db.query(sql)?;
    let start = heap_allocs();
    let got = db.query(sql)?;
    let n = heap_allocs() - start;
    drop(got);
    db.exec("COMMIT")?;
    Database::close(db);
    Ok(n)
}

// Beside `a_warm_rowid_seek_allocates_only_the_owned_projection_and_column_metadata`:
// a result owns one vector per row, and nothing else may grow with the rows.
#[test]
fn a_query_result_allocates_one_vector_per_row() -> TestResult {
    let _fs = MemRoot::new();
    table_with(400)?;
    for cols in ["b", "b, id", "b, id, b+1"] {
        let few = query_allocs(&Str::from(format!("SELECT {cols} FROM t WHERE id < 100")))?;
        let many = query_allocs(&Str::from(format!("SELECT {cols} FROM t WHERE id < 300")))?;
        let growth = many - few;
        assert!((200..=210).contains(&growth), "{cols}: {few} then {many}");
    }
    Ok(())
}

/// Each arm of a compound query joins its rows to those before it. Room for exactly the new rows would copy all of them for
/// every arm, so that the bytes asked for grow with the square of the arms.
#[test]
fn a_long_union_all_asks_for_memory_in_step_with_its_arms() -> TestResult {
    let _fs = MemRoot::new();
    table_with(400)?;
    let mut db = Database::open("/n")?;
    let mut bytes = |arms: usize| -> Result<u64, Error> {
        let sql = vec!["SELECT id FROM t"; arms].join(" UNION ALL ") + " ORDER BY 1";
        let start = heme_rt::testing::heap_bytes();
        let got = db.query(&sql)?;
        assert_eq!(got.rows.len(), 400 * arms);
        Ok(heme_rt::testing::heap_bytes() - start)
    };
    let (few, many) = (bytes(8)?, bytes(64)?);
    Database::close(db);
    assert!(
        many < 16 * few,
        "8 arms ask for {few} bytes, 64 arms for {many}"
    );
    Ok(())
}

// The command line streams rows instead of owning them, so its allocations
// must not follow the row count at all.
#[test]
fn a_script_answer_allocates_nothing_per_row() -> TestResult {
    let _fs = MemRoot::new();
    let _out = heme_rt::sys::stdio::Capture::provide();
    table_with(3000)?;
    let run = |sql: &str| -> Result<u64, Error> {
        execute_script_stdio("/n", sql, false, "/")?;
        let start = heap_allocs();
        execute_script_stdio("/n", sql, false, "/")?;
        Ok(heap_allocs() - start)
    };
    for cols in ["b", "id, b", "id, a, b"] {
        let few = run(&Str::from(format!("SELECT {cols} FROM t WHERE id < 100")))?;
        let many = run(&Str::from(format!("SELECT {cols} FROM t WHERE id < 2100")))?;
        assert!(many <= few + 24, "{cols}: {few} then {many}");
    }
    Ok(())
}

// Short labels live inside the column, so more columns cost no more
// allocations on a warm seek.
#[test]
fn more_columns_do_not_allocate_more() -> TestResult {
    let _fs = MemRoot::new();
    table_with(3)?;
    let mut db = Database::open("/n")?;
    db.exec("BEGIN")?;
    let mut seek = |cols: &str| -> Result<u64, Error> {
        let sql = Str::from(format!("SELECT {cols} FROM t WHERE id=?"));
        for id in [1, 2] {
            db.query_params(&sql, &[OwnedVal::Int(id)])?;
        }
        let start = heap_allocs();
        let hit = db.query_params(&sql, &[OwnedVal::Int(1)])?;
        let n = heap_allocs() - start;
        assert_eq!(hit.rows.len(), 1);
        Ok(n)
    };
    let one = seek("b AS one")?;
    let four = seek("b AS one, id AS two, b AS three, id AS four")?;
    let longer = seek("b AS a_name_longer_than_twenty_four_bytes")?;
    db.exec("COMMIT")?;
    Database::close(db);
    assert_eq!((one, four), (3, 3));
    // A long label must allocate, which shows that the count sees labels.
    assert!(longer > one);
    Ok(())
}

// Str keeps 24 bytes inline and Blood's str 23. Neither limit may show.
#[test]
fn names_around_the_inline_limit_behave_alike() -> TestResult {
    let _fs = MemRoot::new();
    for n in [1, 22, 23, 24, 25, 26, 200] {
        for c in ["n", "\u{e9}"] {
            let name = c.repeat(n / c.len() + n % c.len());
            let mut db = Database::open_writer(&Str::from(format!("/c{n}{}", c.len())), "/")?;
            db.exec(&Str::from(format!(
                "CREATE TABLE \"{name}\"(\"{name}\" \"{name}\", other INT)"
            )))?;
            db.exec(&Str::from(format!("INSERT INTO \"{name}\" VALUES('v', 1)")))?;
            for sql in [
                Str::from(format!(
                    "SELECT \"{name}\", other AS \"{name}\" FROM \"{name}\""
                )),
                Str::from(format!(
                    "SELECT a.\"{name}\", other AS \"{name}\" FROM (SELECT * FROM \"{name}\") AS a"
                )),
            ] {
                let got = db.query(&sql)?;
                assert_eq!(got.columns[0].name, name.as_str());
                assert_eq!(got.columns[1].name, name.as_str());
                assert!(matches!(&got.rows[0].vals[0], OwnedVal::Text(t) if t == b"v"));
            }
            let info = db.query(&Str::from(format!("PRAGMA table_info(\"{name}\")")))?;
            assert!(matches!(&info.rows[0].vals[1], OwnedVal::Text(t) if t == name.as_bytes()));
            assert!(matches!(&info.rows[0].vals[2], OwnedVal::Text(t) if t == name.as_bytes()));
            Database::close(db);
        }
    }
    Ok(())
}

/// Values of all types, with those that are close to each other or special in some collation.
fn values_to_order() -> Vec<OwnedVal> {
    let mut v = vec![OwnedVal::Null];
    for i in [
        0,
        1,
        -1,
        2,
        i64::MAX,
        i64::MAX - 1,
        i64::MIN,
        i64::MIN + 1,
        1 << 53,
        (1 << 53) + 1,
        (1 << 53) - 1,
    ] {
        v.push(OwnedVal::Int(i));
    }
    let p53 = 9_007_199_254_740_992.0;
    for f in [
        0.0,
        -0.0,
        0.5,
        1.0,
        1.5,
        -1.0,
        p53,
        p53 + 2.0,
        9.223_372_036_854_775_8e18,
        -9.223_372_036_854_775_8e18,
        1e300,
        -1e300,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::from_bits(1),
    ] {
        v.push(OwnedVal::Real(f));
    }
    for s in [
        "",
        " ",
        "  ",
        "\0",
        "\0a",
        "a",
        "A",
        "a ",
        "A  ",
        "a\0",
        "a\0b",
        "A\0c",
        "a\0\0",
        "ab",
        "aB",
        "AB ",
        "abc",
        "b",
        "[",
        "`",
        "{",
        "10",
        "9",
        "abcdefgh",
        "ABCDEFGH",
        "abcdefgh ",
        "abcdefgh\0",
        "abcdefgh\0x",
        "abcdefghi",
        "ABCDEFGHI ",
        "abcdefg\0",
        "abcdefg\0i",
        "\u{e9}",
        "\u{c9}",
        "abcdefghijklmnopqrstuvwxyz0123456789",
        "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789",
        "abcdefghijklmnopqrstuvwxyz0123456789  ",
        "abcdefghijklmnopqrstuvwxyz\x000123456789",
        "abcdefghijklmnopqrstuvwxyz012345678:",
    ] {
        v.push(OwnedVal::Text(own_bytes(s.as_bytes())));
        v.push(OwnedVal::Blob(own_bytes(s.as_bytes())));
    }
    v.push(OwnedVal::Text(vec![0xff, b'a']));
    v
}

/// Panics unless `cmp` is a total order in which equal items may be told apart. Rust's sorts may
/// stop the program otherwise; Blood's do not.
fn assert_total_order(what: &str, n: usize, cmp: impl Fn(usize, usize) -> Ordering) {
    let table: Vec<Ordering> = (0..n * n).map(|i| cmp(i / n, i % n)).collect();
    let at = |a: usize, b: usize| table[a * n + b];
    for a in 0..n {
        assert_eq!(at(a, a), Ordering::Equal, "{what}: {a} against itself");
        for b in 0..n {
            assert_eq!(at(a, b), at(b, a).reverse(), "{what}: {a} and {b}");
            for c in 0..n {
                if at(a, b) != Ordering::Greater && at(b, c) != Ordering::Greater {
                    let both_equal = at(a, b) == Ordering::Equal && at(b, c) == Ordering::Equal;
                    let want = if both_equal {
                        Ordering::Equal
                    } else {
                        Ordering::Less
                    };
                    assert_eq!(at(a, c), want, "{what}: {a}, {b} and {c}");
                }
            }
        }
    }
}

#[test]
fn every_comparison_of_values_that_a_sort_uses_is_a_total_order() {
    let mut v = values_to_order();
    for coll in [Collation::Binary, Collation::NoCase, Collation::RTrim] {
        // `UNION` and its relatives. No value is NaN here: all that reads or computes one makes it NULL.
        assert_total_order("compare_owned", v.len(), |a, b| {
            compare_owned(&v[a], &v[b], coll)
        });
    }
    // `ORDER BY` and windows take NaN for NULL.
    v.extend([f64::NAN, -f64::NAN].map(OwnedVal::Real));
    for coll in [Collation::Binary, Collation::NoCase, Collation::RTrim] {
        for desc in [false, true] {
            for nulls in [
                NullPlacement::Native,
                NullPlacement::First,
                NullPlacement::Last,
            ] {
                assert_total_order("compare_owned_term", v.len(), |a, b| {
                    compare_owned_term(nulls, desc, coll, &v[a], &v[b])
                });
            }
        }
        // The short cut over the first eight bytes says the same as the comparison of the whole.
        for a in &v {
            for b in &v {
                let (OwnedVal::Text(a), OwnedVal::Text(b)) = (a, b) else {
                    continue;
                };
                let (pa, pb) = (text_prefix_be(a, coll).0, text_prefix_be(b, coll).0);
                assert_eq!(
                    compare_text_fast(a, b, coll, pa, pb),
                    compare_text(a, b, coll),
                    "{a:?} {b:?}"
                );
                assert_eq!(
                    compare_text_slice(a, b, coll),
                    compare_text(a, b, coll),
                    "{a:?} {b:?}"
                );
            }
        }
    }
}

/// Without the room every CREATE asks for large blocks of a new size. macOS keeps those that are freed: 1,200 tables took
/// 115 MiB, Blood 25.
#[test]
fn a_shared_catalog_is_copied_with_the_room_that_it_has() -> TestResult {
    let _fs = MemRoot::new();
    let mut db = Database::open_writer("/r", "/")?;
    for i in 0..9 {
        db.exec(&Str::from(format!("CREATE TABLE t{i}(a INT)")))?;
    }
    let shared = db.session.catalog.clone().unwrap();
    let copy = catalog_to_append(shared.clone());
    assert_eq!(copy.schema.tables.len(), 9);
    assert!(copy.schema.tables.capacity() > 9);
    assert!(copy.trees.capacity() > copy.trees.len());
    drop(copy);
    drop(shared);
    Database::close(db);
    Ok(())
}
