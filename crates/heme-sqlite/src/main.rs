//! hsqlite: a Rust port of Blood's bsqlite command line. It runs one SQL script against a SQLite
//! database, with the engine in `heme-sqlite-engine`.
mod startup;

use heme_sqlite_engine::{Error, Plan, error_text, execute_script_stdio, plan_text};
use std::io::{ErrorKind, Read, Write};
use std::os::unix::ffi::OsStringExt;
use std::process::ExitCode;

/// Queries build many large vectors, whose memory has to be used again, and make many small blocks for
/// each row. See the crate.
#[global_allocator]
static HEAP: heme_alloc::SmallHeap = heme_alloc::SmallHeap;

const VERSION: &str = concat!("hsqlite ", env!("CARGO_PKG_VERSION"), "\n");
const USAGE: &str = "Usage: hsqlite [OPTIONS] <DB> [SQL]";
const HELP: &str = "\
Run a SQL script against a SQLite database or :memory:.

Usage: hsqlite [OPTIONS] <DB> [SQL]

Arguments:
  <DB>   SQLite database file or :memory: for a private database
  [SQL]  SQL script (default: standard input)

Options:
      --header   print column names as the first row
      --plan     print the query plan on stderr
  -h, --help     Print help
  -V, --version  Print version
";
const FLAGS: [&str; 2] = ["header", "plan"];
/// Largest script accepted on standard input.
const MAX_STDIN: u64 = 128 << 20;

struct Cli {
    header: bool,
    plan: bool,
    db: String,
    sql: Option<String>,
}

enum Stop {
    /// Help, version or completions: print and exit 0.
    Info(String),
    Error(String),
}

fn usage(head: &str) -> Stop {
    Stop::Error(format!(
        "error: {head}\n\n{USAGE}\n\nFor more information, try '--help'."
    ))
}

/// Edit distance with adjacent transpositions, for "did you mean" tips.
fn distance(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut d = vec![vec![0; b.len() + 1]; a.len() + 1];
    for i in 0..=a.len() {
        for j in 0..=b.len() {
            d[i][j] = if i == 0 || j == 0 {
                i + j
            } else {
                let sub = d[i - 1][j - 1] + usize::from(a[i - 1] != b[j - 1]);
                sub.min(d[i - 1][j] + 1).min(d[i][j - 1] + 1)
            };
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                d[i][j] = d[i][j].min(d[i - 2][j - 2] + 1);
            }
        }
    }
    d[a.len()][b.len()]
}

fn unknown(flag: &str) -> Stop {
    let bare = flag.trim_start_matches('-');
    let limit = match bare.len() {
        0..=2 => 0,
        3..=6 => 2,
        7..=64 => 3,
        _ => 0,
    };
    let near = FLAGS
        .iter()
        .map(|f| (distance(f, bare), f))
        .filter(|(d, _)| *d <= limit && !bare.is_empty())
        .min_by_key(|(d, _)| *d);
    let tip = match near {
        Some((_, f)) => format!("a similar argument exists: '--{f}'"),
        None => format!("to pass '{flag}' as a value, use '-- {flag}'"),
    };
    usage(&format!(
        "unexpected argument '{flag}' found\n\n  tip: {tip}"
    ))
}

fn completions(shell: &str) -> Result<String, Stop> {
    Ok(match shell {
        "bash" => include_str!("completions/hsqlite.bash"),
        "zsh" => include_str!("completions/hsqlite.zsh"),
        "fish" => include_str!("completions/hsqlite.fish"),
        _ => {
            return Err(usage(&format!(
                "invalid value '{shell}' for '--completions': expected bash, zsh or fish"
            )));
        }
    }
    .into())
}

fn parse(words: &[String]) -> Result<Cli, Stop> {
    let unexpected_value = |v: &str, f: &str| {
        usage(&format!(
            "unexpected value '{v}' for '{f}' found; no more were expected"
        ))
    };
    let mut count = [0; 2];
    let mut operands: Vec<&String> = vec![];
    let mut info: Option<String> = None;
    let mut options = true;
    let mut it = words.iter();
    while let Some(w) = it.next() {
        if !options || w == "-" || !w.starts_with('-') {
            if operands.len() == 2 && info.is_none() {
                return Err(usage(&format!("unexpected argument '{w}' found")));
            }
            operands.push(w);
            continue;
        }
        if w == "--" {
            options = false;
            continue;
        }
        let Some(body) = w.strip_prefix("--") else {
            // No short option takes a value, so every letter must be -h or -V.
            for c in w[1..].chars() {
                match c {
                    'h' | 'V' => {
                        let bad = w[1..].chars().find(|c| !matches!(c, 'h' | 'V'));
                        if let Some(b) = bad.filter(|_| info.is_none()) {
                            return Err(unknown(&format!("-{b}")));
                        }
                        let text = if c == 'h' { HELP } else { VERSION };
                        info.get_or_insert(text.into());
                    }
                    _ if info.is_none() => return Err(unknown(&format!("-{c}"))),
                    _ => break,
                }
            }
            continue;
        };
        let (name, value) = match body.split_once('=') {
            Some((n, v)) => (n, Some(v)),
            None => (body, None),
        };
        let shown = format!("--{name}");
        if let Some(i) = FLAGS.iter().position(|f| *f == name) {
            match value {
                None => count[i] += 1,
                Some(v) if info.is_none() => return Err(unexpected_value(v, &shown)),
                Some(_) => {}
            }
            continue;
        }
        match (name, value) {
            ("completions", _) => {
                let shell = match value.or_else(|| it.next().map(String::as_str)) {
                    Some(s) => s,
                    None if info.is_some() => break,
                    None => {
                        return Err(usage(
                            "a value is required for '--completions' but none was supplied",
                        ));
                    }
                };
                if info.is_none() {
                    info = Some(completions(shell)?);
                }
            }
            ("help" | "help-all", None) => {
                info.get_or_insert(HELP.into());
            }
            ("version", None) => {
                info.get_or_insert(VERSION.into());
            }
            _ if info.is_some() => {}
            ("help" | "help-all" | "version", Some(v)) => return Err(unexpected_value(v, &shown)),
            _ => return Err(unknown(&shown)),
        }
    }
    if let Some(text) = info {
        // An informational action is the whole command line, never a part of one.
        let alone = match words {
            [w] => {
                matches!(
                    w.as_str(),
                    "-h" | "--help" | "--help-all" | "-V" | "--version"
                ) || w.starts_with("--completions=")
            }
            [w, _] => w == "--completions",
            _ => false,
        };
        return Err(if alone {
            Stop::Info(text)
        } else {
            Stop::Error("error: use help, version or completions on its own".into())
        });
    }
    let mut operands = operands.into_iter().cloned();
    let Some(db) = operands.next() else {
        return Err(usage(
            "the following required arguments were not provided:\n  <DB>",
        ));
    };
    for (f, n) in FLAGS.iter().zip(count) {
        if n > 1 {
            return Err(usage(&format!(
                "the argument '--{f}' cannot be used multiple times"
            )));
        }
    }
    Ok(Cli {
        header: count[0] == 1,
        plan: count[1] == 1,
        db,
        sql: operands.next(),
    })
}

/// Arguments as UTF-8, or a message naming the first bad byte.
fn words() -> Result<Vec<String>, String> {
    let mut out = vec![];
    for (i, a) in std::env::args_os().skip(1).enumerate() {
        out.push(String::from_utf8(a.into_vec()).map_err(|e| {
            let (start, b) = (e.utf8_error().valid_up_to(), e.as_bytes());
            // The offending byte is the one that breaks the sequence, not its lead byte.
            let at = start
                + match e.utf8_error().error_len() {
                    Some(1) if !matches!(b[start], 0xc2..=0xf4) => 0,
                    Some(n) => n,
                    None => b.len() - start,
                };
            let bad = b.get(at).copied().unwrap_or(0);
            format!(
                "error: argument {} is not valid UTF-8 (byte {at}: 0x{bad:02x})",
                i + 1
            )
        })?);
    }
    Ok(out)
}

/// The script, or `None` when it is not UTF-8 or holds a NUL byte.
fn script(operand: Option<String>) -> Result<Option<String>, Error> {
    let sql = match operand {
        Some(s) => s,
        None => {
            startup::check(0).map_err(|_| Error::Io)?;
            let mut b = vec![];
            std::io::stdin()
                .lock()
                .take(MAX_STDIN + 1)
                .read_to_end(&mut b)
                .map_err(|_| Error::Io)?;
            if b.len() as u64 > MAX_STDIN {
                return Err(Error::Io);
            }
            match String::from_utf8(b) {
                Ok(s) => s,
                Err(_) => return Ok(None),
            }
        }
    };
    Ok(Some(sql).filter(|s| !s.contains('\0')))
}

/// Where answers over 64 KiB wait: `TMPDIR`, or `/tmp` without it.
fn temp_dir() -> String {
    let dir = std::env::var("TMPDIR").unwrap_or_default();
    match dir.trim_end_matches('/') {
        "" if dir.is_empty() => "/tmp".into(),
        "" => "/".into(),
        d => d.into(),
    }
}

fn run(c: Cli) -> Result<u8, Error> {
    let Some(sql) = script(c.sql)? else {
        eprintln!("hsqlite: {}", error_text(Error::Usage));
        return Ok(2);
    };
    let res = execute_script_stdio(&c.db, &sql, c.header, &temp_dir())?;
    // A script without statements never ran and has no plan.
    if c.plan && (res.ran || !matches!(res.plan, Plan::NoTable)) {
        eprintln!("plan: {}", plan_text(res.plan));
    }
    Ok(0)
}

fn main() -> ExitCode {
    startup::refuse_closed_stdout();
    let parsed = words().map_err(Stop::Error).and_then(|w| parse(&w));
    let code = match parsed {
        Err(Stop::Error(m)) => {
            eprintln!("{m}");
            2
        }
        Err(Stop::Info(t)) => match startup::stdout().and_then(|mut o| o.write_all(t.as_bytes())) {
            Err(e) if e.kind() != ErrorKind::BrokenPipe => 1,
            _ => 0,
        },
        Ok(c) => match run(c) {
            Ok(code) => code,
            Err(Error::BrokenPipe) => 0,
            Err(e) => {
                eprintln!("hsqlite: {}", error_text(e));
                1
            }
        },
    };
    ExitCode::from(code)
}
