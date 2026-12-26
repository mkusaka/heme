//! Runs the stock `sqlite3` for the upstream tests. Not generated.

use super::*;

/// Blood's `Process.run_status`. For `sqlite3` it first asks for stock behaviour:
/// vendor builds keep -wal and -shm on close, or create databases with
/// auto-vacuum or the old schema format, which this engine refuses as Blood
/// does. The settings echo lines, which are thrown away.
pub fn run_status(c: &Command) -> Result<ProcOutput, IoError> {
    let first = c.args.first().map(String::as_str);
    if first != Some("sqlite3") || c.args.iter().any(|a| a == "-version") {
        return run_command(c);
    }
    let setup = [
        ".output /dev/null",
        ".filectrl persist_wal 0",
        ".dbconfig legacy_file_format off",
        "PRAGMA auto_vacuum=0",
        ".output stdout",
    ];
    let mut stock = c.clone();
    let settings = setup.iter().flat_map(|cmd| ["-cmd", cmd]);
    stock.args.splice(1..1, settings.map(str::to_string));
    let out = run_command(&stock);
    describe_sqlite(&c.args);
    out
}

/// Tell what wrote the database. The test runner shows this only on failure.
fn describe_sqlite(args: &[String]) {
    let version = std::process::Command::new("sqlite3")
        .arg("-version")
        .output();
    let version = version.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string());
    eprintln!("sqlite3 {}", version.unwrap_or_default());
    for path in args.iter().filter(|a| a.starts_with('/')) {
        if let Ok(bytes) = std::fs::read(path) {
            eprintln!("{path} header {:02x?}", &bytes[..bytes.len().min(100)]);
        }
    }
}
