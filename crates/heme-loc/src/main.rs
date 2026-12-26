//! `hloc`: files, lines, code, comments and blanks per language.
#![cfg_attr(not(test), no_main)]

mod lang;
mod report;
mod scan;
mod simd;
mod sys;
mod walk;

#[cfg(test)]
mod tests;

use heme_cli::{Attrs, Kind, ROOT, Spec};
use heme_walk::{Glob, compute_fd_plan, resolve_global_ignore_env};
use lang::LANGS;
use report::{Report, Sort};
use std::ffi::{OsString, c_char, c_int};
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::PathBuf;
use walk::{Results, Settings, count_root_file, count_tree, shown};

const MAX_THREADS: u64 = 32;

struct Options {
    settings: Settings,
    roots: Vec<PathBuf>,
    threads: usize,
    sort: Sort,
    json: bool,
    compact: bool,
}

enum Fault {
    /// Text for standard output.
    Info(String),
    Usage(String),
}

#[cfg_attr(not(test), unsafe(no_mangle))]
extern "C" fn main(argc: c_int, argv: *const *const c_char) -> c_int {
    // SAFETY: these are the arguments the C runtime passed to `main`.
    let args = unsafe { sys::init(argc, argv) };
    exec(&args)
}

/// Runs with these arguments and returns the exit code.
fn exec(args: &[Vec<u8>]) -> c_int {
    let (text, code) = match parse_args(args) {
        Ok(o) => run(o),
        Err(Fault::Info(s)) => (s, 0),
        Err(Fault::Usage(s)) => {
            sys::warn(format!("{s}\n").as_bytes());
            return 2;
        }
    };
    match print(&text) {
        0 => code,
        failed => failed,
    }
}

/// Writes to standard output. A reader that went away is not an error.
fn print(text: &str) -> c_int {
    match sys::write_all(sys::STDOUT, text.as_bytes()) {
        Ok(()) | Err(libc::EPIPE) => 0,
        Err(e) => {
            sys::warn(format!("hloc: stdout: {}\n", sys::message(e)).as_bytes());
            2
        }
    }
}

fn spec() -> Spec {
    let version = env!("CARGO_PKG_VERSION");
    let mut s = Spec::new("hloc", &format!("hloc {version} — fast code line counter"))
        .version(&format!("hloc {version}"));
    let value = |name: &str, help: &str| Attrs::option().value_name(name).help(help);
    let threads = value("N", "workers (0 = auto, 1 = serial, max 32)");
    let threads = threads.short("j").last_wins(true).default("0");
    s.arg(ROOT, "threads", Kind::One, threads);
    s.flag(ROOT, "hidden", "H", "include hidden files and directories");
    let no_ignore = "do not read .gitignore, .ignore, .rgignore or global ignore";
    s.flag(ROOT, "no_ignore", "", no_ignore);
    let exclude = value("GLOB", "skip entries matching GLOB (repeatable)");
    s.arg(ROOT, "exclude", Kind::Many, exclude.short("e"));
    let types = value(
        "LANG",
        "count only matching languages or extensions (repeatable, comma-separated)",
    );
    s.arg(ROOT, "types", Kind::Many, types.short("t").long("type"));
    let sort = value(
        "KEY",
        "files|lines|code|comments|blanks|bytes|name (default: code)",
    );
    s.arg(ROOT, "sort", Kind::Maybe, sort.last_wins(true));
    let files = "show per-file breakdown under each language";
    s.flag(ROOT, "files", "", files);
    s.flag(ROOT, "json", "", "emit compact deterministic JSON");
    s.flag(ROOT, "compact", "", "tight table without divider rules");
    let paths = Attrs::positional().value_name("PATH").raw_bytes(true);
    let paths = paths.help("paths to count (default: .)");
    s.arg(ROOT, "paths", Kind::Many, paths);
    s
}

/// The languages named by `-t`, or all of them.
fn languages(types: &[String]) -> Result<[bool; LANGS.len()], String> {
    let mut on = [types.is_empty(); LANGS.len()];
    for token in types.iter().flat_map(|t| t.split(',')) {
        let token = token.trim_matches([' ', '\t']);
        if token.is_empty() {
            return Err("hloc: empty language type in -t/--type".into());
        }
        let mut known = false;
        for (on, l) in on.iter_mut().zip(&LANGS) {
            if lang::matches_type(l, token) {
                *on = true;
                known = true;
            }
        }
        if !known {
            return Err(format!(
                "hloc: unknown language type '{token}'; try `hloc --help`"
            ));
        }
    }
    Ok(on)
}

fn parse_args(args: &[Vec<u8>]) -> Result<Options, Fault> {
    let spec = spec();
    let m = spec.matches_bytes(args).map_err(|u| {
        if u.code == 0 {
            Fault::Info(u.message)
        } else {
            Fault::Usage(u.message.trim_end().into())
        }
    })?;
    let threads: u64 = m
        .read(ROOT, "threads")
        .map_err(|u| Fault::Usage(u.message.trim_end().into()))?;
    let sort = match m.text(ROOT, "sort") {
        None => Sort::Code,
        Some(s) => Sort::parse(&s).ok_or_else(|| {
            Fault::Usage(format!(
                "hloc: invalid --sort value '{s}'; expected files, lines, code, comments, blanks, bytes, or name"
            ))
        })?,
    };
    let langs = languages(&m.texts(ROOT, "types")).map_err(Fault::Usage)?;
    let paths = m.raw_operands(ROOT, "paths").into_iter();
    let mut roots: Vec<PathBuf> = paths.map(|o| OsString::from_vec(o.path).into()).collect();
    if roots.is_empty() {
        roots.push(".".into());
    }
    let no_ignore = m.has(ROOT, "no_ignore");
    let excludes = m.texts(ROOT, "exclude");
    Ok(Options {
        settings: Settings {
            langs,
            hidden: m.has(ROOT, "hidden"),
            no_ignore,
            files: m.has(ROOT, "files"),
            relative: roots.len() == 1,
            excludes: excludes.iter().map(|g| Glob::parse(g.as_str())).collect(),
            global: if no_ignore {
                None
            } else {
                resolve_global_ignore_env()
            },
        },
        roots,
        threads: threads.min(MAX_THREADS) as usize,
        sort,
        json: m.has(ROOT, "json"),
        compact: m.has(ROOT, "compact"),
    })
}

/// The report and the exit code.
fn run(o: Options) -> (String, c_int) {
    let warn = |text: &str| sys::warn(format!("hloc: {text}\n").as_bytes());
    let mut code = 0;
    let mut roots = Vec::new();
    for r in &o.roots {
        let raw = r.as_os_str().as_bytes();
        match sys::stat(raw) {
            Ok(st) => roots.push((r, st.st_mode & libc::S_IFMT)),
            Err(e) => {
                warn(&format!("{}: {}", shown(raw), sys::message(e)));
                code = 2;
            }
        }
    }
    if roots.is_empty() && !o.json {
        return (String::new(), 2);
    }
    let workers = compute_fd_plan(o.threads).workers;
    let mut found = Results::new();
    for (r, kind) in &roots {
        match *kind {
            libc::S_IFDIR => count_tree(r, 0, &o.settings, workers, &mut found),
            libc::S_IFREG => count_root_file(r, &o.settings, &mut found),
            _ => {}
        }
    }
    found.errors.sort();
    for e in &found.errors {
        warn(e);
        code = 2;
    }
    let report = Report::new(&found.totals, found.rows, o.sort);
    let text = if o.json {
        report.json()
    } else {
        report.table(o.compact)
    };
    (text, code)
}
