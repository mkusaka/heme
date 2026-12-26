//! `hfd`: a Rust port of Blood's `bfd`, a file finder with fd's command line.
#![cfg_attr(not(test), no_main)]

mod cli;
mod exec;
mod filter;
mod glob;
mod ignore;
mod out;
mod paths;
mod pattern;
mod regex;
mod sys;
mod tracked;
mod walk;

use cli::{Fault, Options, When};
use pattern::{Kind, Pattern};
use std::io;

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

impl From<regex::Refused> for Quit {
    fn from(r: regex::Refused) -> Quit {
        Quit(2, format!("regex: {} (bytes {}..{})", r.why, r.from, r.to))
    }
}

fn env(key: &str) -> String {
    std::env::var(key).unwrap_or_default()
}

fn wants_color(mode: When) -> bool {
    let force = |k| !matches!(&env(k)[..], "" | "0");
    // SAFETY: `isatty` only inspects the descriptor.
    let tty = || unsafe { libc::isatty(1) == 1 };
    match mode {
        When::Always => true,
        When::Never => false,
        When::Auto => {
            env("NO_COLOR").is_empty()
                && (force("FORCE_COLOR")
                    || force("CLICOLOR_FORCE")
                    || env("CLICOLOR") != "0" && env("TERM") != "dumb" && tty())
        }
    }
}

/// Makes `-C`'s directory the one every root is resolved under.
fn enter_base(o: &mut Options, dir: &str) -> Result<(), Quit> {
    let base = paths::resolve(dir.as_bytes()).map_err(|e| Quit::io(dir, &e))?;
    let refuse = |why: &str| Quit(1, format!("--base-directory '{dir}': {why}"));
    let st = sys::stat_path(&base, true).map_err(|e| refuse(&sys::message(&e)))?;
    if sys::kind_of(&st) != sys::Kind::Dir {
        return Err(refuse("not a directory"));
    }
    sys::open_root(&base).map_err(|e| refuse(&sys::message(&e)))?;
    for r in &mut o.roots {
        *r = paths::absolute(&base, r);
    }
    o.base = Some(base);
    Ok(())
}

fn resolve_times(o: &mut Options) -> Result<(), Quit> {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos() as i64);
    let at = |spec: &Option<String>| match spec {
        None => Ok(None),
        Some(s) => match filter::cutoff(s, now) {
            Some(t) => Ok(Some(t)),
            None => Err(Quit(1, format!("'{s}' is not a valid date or duration"))),
        },
    };
    o.meta.newer = at(&o.newer)?;
    o.meta.older = at(&o.older)?;
    Ok(())
}

/// Keeps the roots a search can start from and reports the others.
fn usable_roots(o: &Options) -> Vec<Vec<u8>> {
    let check = |root: &[u8]| -> Result<(), String> {
        let st = sys::stat_path(root, true).map_err(|e| sys::message(&e))?;
        if sys::kind_of(&st) != sys::Kind::Dir {
            return Err("is not a directory".into());
        }
        if o.max_depth != Some(0) {
            sys::open_root(root).map_err(|e| sys::message(&e))?;
        }
        Ok(())
    };
    let ok = |root: &&Vec<u8>| match check(root) {
        Ok(()) => true,
        Err(why) => {
            eprintln!("hfd: {}: {why}", String::from_utf8_lossy(root));
            false
        }
    };
    o.roots.iter().filter(ok).cloned().collect()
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
    let leaf = !o.full_path;
    let mut pat = Pattern::new(&o.pattern, o.kind, o.fold, leaf)?;
    for a in &o.ands {
        pat.and(a.as_bytes(), o.and_kind, o.fold, leaf)?;
    }
    Ok(pat)
}

fn search(args: &[Vec<u8>]) -> Result<u8, Quit> {
    let mut o = match cli::parse(args) {
        Err(Fault::Help) => return Ok(print(USAGE)),
        Err(Fault::Version) => return Ok(print(VERSION)),
        r => r?,
    };
    let mut custom = vec![];
    for f in &o.ignore_files {
        match ignore::read_file(libc::AT_FDCWD, f.as_bytes()) {
            Ok(data) => custom.extend(data),
            Err(e) => eprintln!("hfd: {f}: {}", sys::message(&e)),
        }
    }
    if let Some(spec) = &o.owner {
        o.meta.owner = filter::Owner::parse(spec).map_err(|m| Quit(2, m))?;
    }
    if let Some(dir) = o.base_dir.take() {
        enter_base(&mut o, &dir)?;
    }
    resolve_times(&mut o)?;
    if !o.full_path && o.pattern.contains(&b'/') {
        let why = "the pattern holds a path separator, so it can only match a whole path; add -p/--full-path";
        return Err(Quit(1, why.into()));
    }
    let pat = compile(&o)?;
    let cwd = paths::cwd().map_err(|e| Quit::io(".", &e));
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
    let style = out::Style {
        terminator: if o.print0 || runs { 0 } else { b'\n' },
        color: color && template.is_none() && !pat.is_any(),
        separator: o.path_separator.clone().map(String::into_bytes),
        dir_slash: !runs && template.is_none(),
        template: template.map(|t| exec::parse_template(t.as_bytes())),
        link_base,
    };
    let use_git = !o.no_ignore && o.ignore_vcs;
    let needs_cwd = o.absolute || o.full_path;
    let search = walk::Search {
        opts: &o,
        pat: &pat,
        style: &style,
        capture: runs,
        cwd: if needs_cwd {
            cwd?
        } else {
            cwd.unwrap_or_default()
        },
        rules: ignore::Settings {
            no_ignore: o.no_ignore,
            policy: match (use_git, o.require_git) {
                (false, _) => ignore::GitPolicy::Never,
                (true, true) => ignore::GitPolicy::InRepository,
                (true, false) => ignore::GitPolicy::Always,
            },
            parents: o.ignore_parent,
            custom,
            global: if use_git { ignore::global_path() } else { None },
        },
    };
    let stdout = |e: io::Error| Quit::io("<stdout>", &e);
    let command =
        |blob: &[u8]| exec::run(&o.exec, blob, o.threads, o.base.as_deref(), o.batch_size);
    if o.tracked {
        let r = tracked::run(&search, &o.roots).map_err(stdout)?;
        return Ok(match r.searched {
            false => 1,
            true if runs => command(&r.captured),
            true => u8::from(o.quiet && !r.found && !r.closed),
        });
    }
    let roots = usable_roots(&o);
    if roots.is_empty() {
        return Ok(1);
    }
    let r = walk::run(&search, &roots, o.threads).map_err(stdout)?;
    if r.closed {
        return Ok(0);
    }
    if o.show_errors {
        r.diags.iter().for_each(|d| eprintln!("hfd: {d}"));
    }
    if runs {
        return Ok(command(&r.captured));
    }
    Ok(u8::from(o.quiet && !r.found))
}

fn print(text: &str) -> u8 {
    match sys::write_stdout(text.as_bytes()) {
        Ok(_) => 0,
        Err(e) => {
            eprintln!("hfd: <stdout>: {}", sys::message(&e));
            2
        }
    }
}

fn run(args: &[Vec<u8>]) -> u8 {
    // SAFETY: ignoring a signal installs no handler. Writes then fail with EPIPE instead.
    unsafe { libc::signal(libc::SIGPIPE, libc::SIG_IGN) };
    search(args).unwrap_or_else(|Quit(code, text)| {
        eprintln!("hfd: {text}");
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

#[cfg(test)]
mod tests {
    #[test]
    fn exit_codes_separate_bad_usage_from_empty_results() {
        let run = |args: &[&str]| {
            let args: Vec<_> = args.iter().map(|a| a.as_bytes().to_vec()).collect();
            super::run(&args)
        };
        assert_eq!(run(&["--bogus"]), 2);
        assert_eq!(run(&["-q", "no such file here"]), 1);
        assert_eq!(run(&["no such file here"]), 0);
    }
}
