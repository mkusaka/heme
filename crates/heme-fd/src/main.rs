//! `hfd`: a Rust port of Blood's `bfd`, a file finder with fd's command line.
#![cfg_attr(not(test), no_main)]

mod cli;
mod exec;
mod filter;
mod fold;
mod git;
mod glob;
mod out;
mod pair;
mod par_walk;
mod paths;
mod pattern;
mod scan;
mod serial;
mod sys;
#[cfg(test)]
mod tests;
mod tracked;
mod walk;

use cli::{Fault, Options, When};
use heme_walk::{DirFd, FileKind, read_ignore_path_bytes};
use pattern::{Kind, Pattern};
use std::io;
use sys::complain;
use walk::{Outcome, Search, SearchRoot};

const USAGE: &str = concat!(
    "hfd ",
    env!("CARGO_PKG_VERSION"),
    " — a file finder in Rust\n",
    include_str!("usage.txt")
);
const VERSION: &str = concat!("hfd ", env!("CARGO_PKG_VERSION"), "\n");

/// Why a run ended without a search, already worded, and its exit status.
struct Quit(u8, String);

impl Quit {
    fn io(path: &str, e: &io::Error) -> Quit {
        Quit(2, format!("{path}: {}", sys::message(e)))
    }
}

impl From<Fault> for Quit {
    fn from(f: Fault) -> Quit {
        let text = match f {
            Fault::Message(m) => m,
            Fault::NotText => "a path, pattern, or ignore file is not UTF-8".into(),
            _ => "bad command line; try `hfd -h`".into(),
        };
        Quit(2, text)
    }
}

impl From<heme_regex::Refused> for Quit {
    fn from(r: heme_regex::Refused) -> Quit {
        Quit(2, format!("regex: {} (bytes {}..{})", r.why, r.from, r.to))
    }
}

fn env(key: &str) -> String {
    let value = sys::env_var(key).unwrap_or_default();
    String::from_utf8(value).unwrap_or_default()
}

fn wants_color(mode: When) -> bool {
    let force = |k| !matches!(&env(k)[..], "" | "0");
    match mode {
        When::Always => true,
        When::Never => false,
        When::Auto => {
            env("NO_COLOR").is_empty()
                && (force("FORCE_COLOR")
                    || force("CLICOLOR_FORCE")
                    || env("CLICOLOR") != "0" && env("TERM") != "dumb" && sys::stdout_is_tty())
        }
    }
}

/// Makes `-C`'s directory the one every root is resolved under.
fn enter_base(o: &mut Options, dir: &str) -> Result<(), Quit> {
    let base = paths::resolve(dir.as_bytes()).map_err(|e| Quit::io(dir, &e))?;
    let refuse = |why: &str| Quit(1, format!("--base-directory '{dir}': {why}"));
    let st = sys::stat_path(&base, true).map_err(|e| refuse(&sys::message(&e)))?;
    if st.kind() != FileKind::Dir {
        return Err(refuse("not a directory"));
    }
    sys::open_root(&base).map_err(|e| refuse(&sys::message(&e)))?;
    for r in &mut o.roots {
        *r = paths::absolute(&base, r);
    }
    o.base = Some(base);
    Ok(())
}

fn wall_clock() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos() as i64)
}

/// Turns the values of `--changed-*` into instants. Returns the first one that names none.
fn resolve_changed(o: &mut Options, now: i64) -> Option<String> {
    let specs = [(&o.newer, &mut o.meta.newer), (&o.older, &mut o.meta.older)];
    for (spec, cutoff) in specs {
        if let Some(spec) = spec {
            *cutoff = filter::cutoff(spec, now);
            if cutoff.is_none() {
                return Some(spec.clone());
            }
        }
    }
    None
}

/// Opens the roots that a search can start from and reports the others. Like `fd`, it refuses a
/// root that is a file.
fn usable_roots(o: &Options) -> Vec<SearchRoot> {
    let check = |path: &[u8]| -> Result<Option<DirFd>, String> {
        // `-d 0` prints nothing, so a root only has to exist.
        let opened = if o.max_depth == Some(0) {
            None
        } else {
            match sys::open_root(path) {
                Ok(dir) => return Ok(Some(dir)),
                Err(error) => Some(error),
            }
        };
        let st = sys::stat_path(path, true).map_err(|e| sys::message(&e))?;
        if st.kind() != FileKind::Dir {
            return Err("is not a directory".into());
        }
        opened.map_or(Ok(None), |error| Err(sys::message(&error)))
    };
    let mut usable = Vec::new();
    for path in &o.roots {
        match check(path) {
            Ok(dir) => usable.push(SearchRoot {
                path: path.clone(),
                dir,
            }),
            Err(why) => complain!("{}: {why}", String::from_utf8_lossy(path)),
        }
    }
    usable
}

fn compile(o: &Options) -> Result<Pattern, Quit> {
    let globs = (o.kind == Kind::Glob)
        .then(|| std::str::from_utf8(&o.pattern).unwrap_or_default())
        .into_iter()
        .chain(
            o.ands
                .iter()
                .filter(|_| o.and_kind == Kind::Glob)
                .map(|a| &a[..]),
        );
    for g in globs {
        if let Err(why) = glob::check_syntax(g) {
            return Err(Quit(1, format!("error parsing glob '{g}': {why}")));
        }
    }
    let mut pat = Pattern::new(&o.pattern, o.kind, o.fold, o.full_path)?;
    for a in &o.ands {
        pat.and(a.as_bytes(), o.and_kind, o.fold)?;
    }
    Ok(pat)
}

/// How results are printed: as arguments of a command, through a template, or as they are.
fn output_style(o: &Options, pat: &Pattern) -> Result<out::Style, Quit> {
    let runs = !o.exec.is_empty();
    let color = !runs && !o.quiet && wants_color(o.color);
    let linked = match o.hyperlink {
        When::Always => true,
        When::Never => false,
        When::Auto => color,
    };
    let link_base = match (&o.base, linked && !runs) {
        (_, false) => None,
        (Some(b), true) => Some(b.clone()),
        (None, true) => Some(paths::cwd().map_err(|e| Quit::io(".", &e))?),
    };
    let template = o.format.as_ref().filter(|_| !runs);
    Ok(out::Style {
        terminator: if o.print0 || runs { 0 } else { b'\n' },
        color: color && template.is_none() && !pat.is_empty(),
        separator: o.path_separator.clone().map(String::into_bytes),
        dir_slash: !runs && template.is_none(),
        template: template.map(|t| exec::parse_template(t.as_bytes())),
        link_base,
    })
}

fn search(args: &[Vec<u8>]) -> Result<u8, Quit> {
    let mut o = match cli::parse(args) {
        Err(Fault::Help) => return Ok(print(USAGE)),
        Err(Fault::Version) => return Ok(print(VERSION)),
        r => r?,
    };
    let mut custom = vec![];
    for f in &o.ignore_files {
        match read_ignore_path_bytes(f.as_bytes()) {
            Ok(data) => custom.extend(data),
            Err(e) => complain!("{f}: {}", sys::message(&e.into())),
        }
    }
    if let Some(spec) = &o.owner {
        o.meta.owner = filter::Owner::parse(spec).map_err(|m| Quit(2, m))?;
    }
    if let Some(dir) = o.base_dir.take() {
        enter_base(&mut o, &dir)?;
    }
    if let Some(spec) = resolve_changed(&mut o, wall_clock()) {
        return Err(Quit(1, format!("'{spec}' is not a valid date or duration")));
    }
    if !o.full_path && o.pattern.contains(&b'/') {
        let why = "the pattern holds a path separator, so it can only match a whole path; add -p/--full-path";
        return Err(Quit(1, why.into()));
    }
    let pat = compile(&o)?;
    let cwd = paths::cwd().map_err(|e| Quit::io(".", &e));
    let runs = !o.exec.is_empty();
    let style = output_style(&o, &pat)?;
    let cwd = if o.absolute || o.full_path {
        cwd?
    } else {
        cwd.unwrap_or_default()
    };
    let search = Search::new(&o, &pat, &style, cwd, custom);
    let stdout = |e: io::Error| Quit::io("<stdout>", &e);
    let command =
        |blob: &[u8]| exec::run(&o.exec, blob, o.threads, o.base.as_deref(), o.batch_size);
    if o.tracked {
        return Ok(match tracked::run(&search, &o.roots).map_err(stdout)? {
            None => 1,
            Some(r) if runs => command(&r.captured),
            Some(r) => u8::from(o.quiet && !r.found && !r.closed),
        });
    }
    let roots = usable_roots(&o);
    if roots.is_empty() {
        return Ok(1);
    }
    let r = run_search(&search, roots).map_err(stdout)?;
    if r.closed {
        return Ok(0);
    }
    if o.show_errors {
        r.diags.iter().for_each(|d| complain!("{d}"));
    }
    if runs {
        return Ok(command(&r.captured));
    }
    Ok(u8::from(o.quiet && !r.found))
}

/// One thread without `-L` walks depth first on open directories. Everything else takes the
/// engine that queues directories.
fn run_search(search: &Search<'_>, roots: Vec<SearchRoot>) -> io::Result<Outcome> {
    let plan = par_walk::resolve_plan(search.opts.threads);
    if plan.workers == 1 && !search.opts.follow {
        serial::run(search, roots)
    } else {
        par_walk::run(search, roots, plan)
    }
}

fn print(text: &str) -> u8 {
    match sys::write_stdout(text.as_bytes()) {
        Ok(_) => 0,
        Err(e) => {
            complain!("<stdout>: {}", sys::message(&e));
            2
        }
    }
}

fn run(args: &[Vec<u8>]) -> u8 {
    // SAFETY: ignoring a signal installs no handler. Writes then fail with EPIPE instead.
    unsafe { libc::signal(libc::SIGPIPE, libc::SIG_IGN) };
    search(args).unwrap_or_else(|Quit(code, text)| {
        complain!("{text}");
        code
    })
}

/// The C entry point, used instead of Rust's because the standard runtime reopens a closed
/// standard output as `/dev/null`, which would hide the write error `bfd` reports.
///
/// # Safety
///
/// `argv` must point to `argc` valid NUL-terminated strings, as the system guarantees.
#[cfg(not(test))]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn main(argc: libc::c_int, argv: *const *const libc::c_char) -> libc::c_int {
    let args: Vec<Vec<u8>> = (1..argc.max(1) as usize)
        .map(|i| {
            // SAFETY: the caller passes `argc` valid NUL-terminated strings.
            unsafe { std::ffi::CStr::from_ptr(*argv.add(i)) }
                .to_bytes()
                .to_vec()
        })
        .collect();
    libc::c_int::from(run(&args))
}
