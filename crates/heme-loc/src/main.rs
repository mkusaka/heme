//! `hloc`: files, lines, code, comments and blanks per language.
#![cfg_attr(not(test), no_main)]

mod cli;
mod glob;
mod ignore;
mod lang;
mod report;
mod scan;
mod sys;
mod walk;

use cli::{Opt, Shell, Stop};
use lang::LANGS;
use report::{Report, Sort};
use std::ffi::{OsString, c_char, c_int};
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::PathBuf;
use walk::{Results, Settings, count_root_file, count_tree, shown};

const VERSION: &str = concat!("hloc ", env!("CARGO_PKG_VERSION"), "\n");
const USAGE: &str = "Usage: hloc [OPTIONS] [PATH]...";
const HELP: &str = concat!(
    "hloc ",
    env!("CARGO_PKG_VERSION"),
    " — fast code line counter

Usage: hloc [OPTIONS] [PATH]...

Arguments:
  [PATH]...  paths to count (default: .)

Options:
  -j, --threads <N>     workers (0 = auto, 1 = serial, max 32) [default: 0]
  -H, --hidden          include hidden files and directories
      --no-ignore       do not read .gitignore, .ignore, .rgignore or global ignore
  -e, --exclude <GLOB>  skip entries matching GLOB (repeatable)
  -t, --type <LANG>     count only matching languages or extensions (repeatable, comma-separated)
      --sort <KEY>      files|lines|code|comments|blanks|bytes|name (default: code)
      --files           show per-file breakdown under each language
      --json            emit compact deterministic JSON
      --compact         tight table without divider rules
  -h, --help            Print help
  -V, --version         Print version
"
);
const OPTS: &[Opt] = &[
    Opt::value(b'j', "threads", "N"),
    Opt::flag(b'H', "hidden"),
    Opt::flag(0, "no-ignore"),
    Opt::value(b'e', "exclude", "GLOB"),
    Opt::value(b't', "type", "LANG"),
    Opt::value(0, "sort", "KEY"),
    Opt::flag(0, "files"),
    Opt::flag(0, "json"),
    Opt::flag(0, "compact"),
];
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
    Info(&'static str),
    Usage(String),
}

#[cfg_attr(not(test), unsafe(no_mangle))]
extern "C" fn main(argc: c_int, argv: *const *const c_char) -> c_int {
    // SAFETY: these are the arguments the C runtime passed to `main`.
    let args = unsafe { sys::init(argc, argv) };
    let (text, code) = match parse_args(&args) {
        Ok(o) => run(o),
        Err(Fault::Info(s)) => (s.into(), 0),
        Err(Fault::Usage(s)) => {
            sys::warn(format!("{s}\n").as_bytes());
            return 2;
        }
    };
    match sys::write_all(sys::STDOUT, text.as_bytes()) {
        // A reader that went away is not an error.
        Ok(()) | Err(libc::EPIPE) => code,
        Err(e) => {
            sys::warn(format!("hloc: stdout: {}\n", sys::message(e)).as_bytes());
            2
        }
    }
}

fn number(s: &str) -> Result<u64, String> {
    s.parse().map_err(|e: std::num::ParseIntError| {
        let limit = if *e.kind() == std::num::IntErrorKind::PosOverflow {
            format!(" at most {}", u64::MAX)
        } else {
            String::new()
        };
        format!("invalid value '{s}' for '--threads <N>': expected a number{limit}")
    })
}

/// The languages named by `-t`, or all of them.
fn languages(types: &[&str]) -> Result<[bool; LANGS.len()], String> {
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
    let refuse = |text: &str| Fault::Usage(cli::report(text, USAGE).trim_end().into());
    let m = cli::parse(OPTS, args, true).map_err(|s| match s {
        Stop::Help => Fault::Info(HELP),
        Stop::Version => Fault::Info(VERSION),
        Stop::Completions(Shell::Bash) => Fault::Info(include_str!("completions/hloc.bash")),
        Stop::Completions(Shell::Zsh) => Fault::Info(include_str!("completions/hloc.zsh")),
        Stop::Completions(Shell::Fish) => Fault::Info(include_str!("completions/hloc.fish")),
        Stop::Error(e) => refuse(&cli::describe(&e, OPTS, true)),
    })?;
    let mut threads = 0;
    for t in m.all("threads") {
        // The last one wins, but each has to be a number.
        threads = number(t).map_err(|e| refuse(&e))?;
    }
    let sort = match m.last("sort") {
        None => Sort::Code,
        Some(s) => Sort::parse(s).ok_or_else(|| {
            Fault::Usage(format!(
                "hloc: invalid --sort value '{s}'; expected files, lines, code, comments, blanks, bytes, or name"
            ))
        })?,
    };
    let langs = languages(&m.all("type")).map_err(Fault::Usage)?;
    let mut roots: Vec<PathBuf> = m
        .operands
        .iter()
        .map(|o| OsString::from_vec(o.text.clone()).into())
        .collect();
    if roots.is_empty() {
        roots.push(".".into());
    }
    let no_ignore = m.has("no-ignore");
    let excludes = m.all("exclude").into_iter();
    Ok(Options {
        settings: Settings {
            langs,
            hidden: m.has("hidden"),
            no_ignore,
            files: m.has("files"),
            relative: roots.len() == 1,
            excludes: excludes.filter_map(|g| glob::parse(g.as_bytes())).collect(),
            global: if no_ignore {
                None
            } else {
                ignore::global_file()
            },
        },
        roots,
        threads: threads.min(MAX_THREADS) as usize,
        sort,
        json: m.has("json"),
        compact: m.has("compact"),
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
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(o.threads)
        .build();
    let count = || {
        let mut out = Results::new();
        for (r, kind) in &roots {
            match *kind {
                libc::S_IFDIR => count_tree(r, &o.settings, &mut out),
                libc::S_IFREG => count_root_file(r, &o.settings, &mut out),
                _ => {}
            }
        }
        out
    };
    let mut found = match pool {
        Ok(p) => p.install(count),
        Err(e) => {
            warn(&e.to_string());
            return (String::new(), 2);
        }
    };
    found.errors.sort();
    for e in &found.errors {
        warn(e);
        code = 2;
    }
    let report = Report::new(&found.totals, found.rows, o.sort, o.settings.files);
    let text = if o.json {
        report.json()
    } else {
        report.table(o.compact)
    };
    (text, code)
}
