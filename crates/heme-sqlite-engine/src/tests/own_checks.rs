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
