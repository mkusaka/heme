//! `apps/bsqlite/main.blood`.
use crate::*;

pub(crate) const VERSION_TRIPLE: &str = env!("CARGO_PKG_VERSION");

pub(crate) const VERSION: &str = concat!("hsqlite ", env!("CARGO_PKG_VERSION"));

/// Run a SQL script against a SQLite database or :memory:.
#[derive(Debug)]
pub(crate) struct Cli {
// The two switches are counts, not bools: a count keeps the parser total, so a second
// occurrence is refused here with the same `Duplicate` block a single-value option renders.
pub(crate) header: u8,
pub(crate) plan: u8,
pub(crate) db: Str,
pub(crate) sql: Option<Str>,
}

/// Writes an informational page (help, version, completions) to stdout. `cli.report` would
/// swallow a failed write, and a page that never landed must not look like success: a broken
/// pipe is the reader hanging up, a quiet success, and any other write failure is an I/O error.
pub(crate) fn info(words: &Vec<Str>, u: heme_cli::Usage) -> u8 {
// The shared parser short-circuits at -h or -V even inside a cluster.
// Here an informational action is the entire command, never a prefix.
let standalone: bool = match u.kind {
heme_cli::UsageKind::Version => words.len() == 1 && (words[0] == "--version" || words[0] == "-V"),
heme_cli::UsageKind::Help(_) => words.len() == 1 && (words[0] == "-h" || words[0] == "--help" || words[0] == "--help-all"),
heme_cli::UsageKind::Completion(_) => (words.len() == 2 && words[0] == "--completions") || (words.len() == 1 && words[0].starts_with("--completions=")),
heme_cli::UsageKind::Error(_) => false,
};
if !standalone {
return heme_cli::report(heme_cli::refuse(Str::lit("error: use help, version or completions on its own")));
}
match 'try_1: {
let _ = match rt::sys::stdio::write_out_or_broken_pipe(u.message.as_bytes()) { Ok(v) => v, Err(e) => break 'try_1 Err(e) };
Ok(0)
} { Ok(v) => v, Err(IoError { .. }) => 1, }
}

/// The refusal of a boolean flag named twice, rendered from the one `Spec` like every other
/// command-line error, so this app writes no error prose of its own.
pub(crate) fn repeated_flag(field: &str) -> heme_cli::Usage {
let spec: heme_cli::Spec = heme_cli::describe::<Cli>("hsqlite");
let Some(arg) = spec.find_arg(heme_cli::ROOT_CMD, field) else {
return heme_cli::refuse(rt::text(&[&"the argument '--", &field, &"' cannot be used multiple times"]));
};
let err: heme_cli::ParseError = heme_cli::ParseError::Duplicate { cmd: heme_cli::ROOT_CMD, arg, flag: rt::text(&[&"--", &field]) };
heme_cli::Usage { message: heme_cli::render_error(&spec, &err, &heme_cli::ErrorStyle::Clap), usage: heme_cli::usage(&spec, heme_cli::ROOT_CMD), code: 2, kind: heme_cli::UsageKind::Error(err) }
}

/// Reports a repeated flag and returns its exit code, so the two checks stay one line each.
pub(crate) fn report_repeated(field: &str) -> u8 {
let u: heme_cli::Usage = repeated_flag(field);
heme_cli::report(u)
}

/// The script to run: the SQL operand, or all of standard input. `.None` when it is not
/// UTF-8 or carries a NUL byte, input the CLI refuses as usage before the engine sees it.
pub(crate) fn script_text(operand: &Option<Str>) -> Result<Option<Str>, crate::engine::Error> {
let sql: Str = if let Some(text) = operand {
rt::owned(&text)
} else {
let bytes: Bytes = rt::sys::stdio::read_all_bytes(134_217_728).map_err(|_| crate::engine::Error::Io)?;
let Some(text) = bytes_to_str(&bytes).ok() else {
return Ok(None);
};
text
};
let b = sql.as_bytes();
if rt::bytes::find_byte(b, 0, b.len() as u64, 0) != b.len() as u64 {
return Ok(None);
}
Ok(Some(sql))
}

/// Runs the script and publishes its answer through `std.sys.Stdio`, so `Stdio.Capture` captures
/// it and a hung-up reader is `BrokenPipe` (a quiet success). Only an answer past 64 KiB
/// spills to the temp directory; a failed script writes nothing to stdout. Unusable input
/// is exit 2 here, at the CLI boundary; every engine failure is exit 1.
pub(crate) fn run(c: &Cli) -> Result<u8, crate::engine::Error> {
let Some(sql) = script_text(&c.sql)? else {
rt::sys::stdio::eprintln(&rt::text(&[&"hsqlite: ", &crate::engine::error_text(crate::engine::Error::Usage)]));
return Ok(2);
};
let res: crate::engine::Outcome = crate::engine::execute_script_stdio(&c.db, &sql, c.header == 1, &rt::sys::temp_dir())?;
if c.plan == 1 && (!matches!(res.plan, crate::engine::Plan::NoTable) || res.ran) {
// `eprintln` writes the newline: the text must not carry a second one
rt::sys::stdio::eprintln(&rt::text(&[&"plan: ", &crate::engine::plan_text(res.plan)]));
}
Ok(0)
}

pub fn exec_words(words: &Vec<Str>) -> u8 {
let c: Cli = match heme_cli::parse_versioned::<Cli>("hsqlite", VERSION, words) { Ok(v) => v, Err(u) => return match u.kind {
heme_cli::UsageKind::Version | heme_cli::UsageKind::Help(..) | heme_cli::UsageKind::Completion(..) => info(words, u),
heme_cli::UsageKind::Error(..) => heme_cli::report(u),
}, };
if c.header > 1 {
return report_repeated("header");
}
if c.plan > 1 {
return report_repeated("plan");
}
match run(&c) { Ok(v) => v, Err(crate::engine::Error::BrokenPipe) => 0, Err(e) => report_failure(e), }
}

/// Says on stderr why the script failed. Every engine failure is exit 1, `Usage` included:
/// the engine raises it for SQL semantics (an unbound `?`, an `INSERT ... SELECT` arity
/// mismatch), never for how the CLI was called.
pub(crate) fn report_failure(e: crate::engine::Error) -> u8 {
rt::sys::stdio::eprintln(&rt::text(&[&"hsqlite: ", &crate::engine::error_text(e)]));
1
}

pub fn exec_raw_words(raw_args: &[Bytes]) -> u8 {
let words: Vec<Str> = match heme_cli::decode_words(raw_args) { Ok(v) => v, Err(err) => return heme_cli::report(heme_cli::refuse(rt::text(&[&"error: ", &err.message()]))), };
exec_words(&words)
}

pub fn main() -> u8 {
{
rt::sys::process::ignore_sigpipe();
let raw_args: Vec<Bytes> = rt::os::args_bytes();
exec_raw_words(&raw_args)
}
}
