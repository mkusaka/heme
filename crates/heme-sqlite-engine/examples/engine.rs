//! Runs one SQL script through the engine, for comparison with Blood and
//! `sqlite3`: `engine DB SQL [--header]`. Not for real databases yet.

use heme_sqlite_engine::{error_text, execute_script_stdio};
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [db, sql, rest @ ..] = args.as_slice() else {
        eprintln!("usage: engine DB SQL [--header]");
        return ExitCode::from(2);
    };
    let header = rest.iter().any(|a| a == "--header");
    let scratch = std::env::temp_dir();
    match execute_script_stdio(db, sql, header, &scratch.to_string_lossy()) {
        Ok(_) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("engine: {}", error_text(e));
            ExitCode::from(1)
        }
    }
}
