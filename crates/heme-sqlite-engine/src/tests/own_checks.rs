//! Checks this port adds beside the upstream tests. Not generated.

use super::*;

fn table_with(rows: u64) -> Result<(), Error> {
    let mut db = Database::open_writer("/n", "/")?;
    let mut sql = String::from(
        "CREATE TABLE t(id INTEGER PRIMARY KEY, a TEXT, b INT); INSERT INTO t VALUES(0,'x',0)",
    );
    for i in 1..rows {
        sql.push_str(&format!(",({i},'row {i}',{i})"));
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
        let few = query_allocs(&format!("SELECT {cols} FROM t WHERE id < 100"))?;
        let many = query_allocs(&format!("SELECT {cols} FROM t WHERE id < 300"))?;
        let growth = many - few;
        assert!((200..=210).contains(&growth), "{cols}: {few} then {many}");
    }
    Ok(())
}

// The command line streams rows instead of owning them, so its allocations
// must not follow the row count at all.
#[test]
fn a_script_answer_allocates_nothing_per_row() -> TestResult {
    let _fs = MemRoot::new();
    let _out = provide(&STDIO, Capture::provide());
    table_with(3000)?;
    let run = |sql: &str| -> Result<u64, Error> {
        execute_script_stdio("/n", sql, false, "/")?;
        let start = heap_allocs();
        execute_script_stdio("/n", sql, false, "/")?;
        Ok(heap_allocs() - start)
    };
    for cols in ["b", "id, b", "id, a, b"] {
        let few = run(&format!("SELECT {cols} FROM t WHERE id < 100"))?;
        let many = run(&format!("SELECT {cols} FROM t WHERE id < 2100"))?;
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
        let sql = format!("SELECT {cols} FROM t WHERE id=?");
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

// CompactString keeps 24 bytes inline and Blood's str 23. Neither limit may show.
#[test]
fn names_around_the_inline_limit_behave_alike() -> TestResult {
    let _fs = MemRoot::new();
    for n in [1, 22, 23, 24, 25, 26, 200] {
        for c in ["n", "\u{e9}"] {
            let name = c.repeat(n / c.len() + n % c.len());
            let mut db = Database::open_writer(&format!("/c{n}{}", c.len()), "/")?;
            db.exec(&format!(
                "CREATE TABLE \"{name}\"(\"{name}\" \"{name}\", other INT)"
            ))?;
            db.exec(&format!("INSERT INTO \"{name}\" VALUES('v', 1)"))?;
            for sql in [
                format!("SELECT \"{name}\", other AS \"{name}\" FROM \"{name}\""),
                format!(
                    "SELECT a.\"{name}\", other AS \"{name}\" FROM (SELECT * FROM \"{name}\") AS a"
                ),
            ] {
                let got = db.query(&sql)?;
                assert_eq!(got.columns[0].name, name.as_str());
                assert_eq!(got.columns[1].name, name.as_str());
                assert!(matches!(&got.rows[0].vals[0], OwnedVal::Text(t) if t == b"v"));
            }
            let info = db.query(&format!("PRAGMA table_info(\"{name}\")"))?;
            assert!(matches!(&info.rows[0].vals[1], OwnedVal::Text(t) if t == name.as_bytes()));
            assert!(matches!(&info.rows[0].vals[2], OwnedVal::Text(t) if t == name.as_bytes()));
            Database::close(db);
        }
    }
    Ok(())
}
