//! `hhash`: BLAKE3 and SHA-256 checksums in the format of GNU `sha256sum`.
#![cfg_attr(not(test), no_main)]

mod check;
mod digest;
mod sys;

use digest::{Alg, digest_fd, digest_if_regular, digest_many, digest_path};
use heme_cli::{Attrs, Kind, ROOT, Spec, UsageKind};
use std::ffi::{c_char, c_int};

const HELP: &str = "\
usage: hhash [OPTION]... [FILE]...
Print or check BLAKE3 (default) or SHA-256 checksums.
  -a, --algorithm NAME   blake3 (default) or sha256
      --blake3           same as -a blake3
      --sha256           same as -a sha256
  -c, --check            verify the checksums listed in the FILEs (standard input when none)
      --tag              BSD-style output: ALG (FILE) = HEX
  -q, --quiet            print only failed checks when checking
  -h, --help             show this help
  -V, --version          show the version
With no FILE, or when FILE is -, read standard input (use -- - for a literal -).
";

/// Files hashed before their digests are printed.
const WINDOW: usize = 1024;
const FLUSH: usize = 64 * 1024;

impl Alg {
    fn parse(name: &str) -> Option<Alg> {
        match name {
            "blake3" => Some(Alg::Blake3),
            "sha256" => Some(Alg::Sha256),
            _ => None,
        }
    }
    fn name(self) -> &'static str {
        match self {
            Alg::Blake3 => "BLAKE3",
            Alg::Sha256 => "SHA256",
        }
    }
}

enum Source {
    Stdin,
    File(Vec<u8>),
}

struct Options {
    /// `None` when no option chose one.
    alg: Option<Alg>,
    check: bool,
    tag: bool,
    quiet: bool,
}

enum Fault {
    Help,
    /// The line to print.
    Version(String),
    Usage,
}

#[cfg_attr(not(test), unsafe(no_mangle))]
extern "C" fn main(argc: c_int, argv: *const *const c_char) -> c_int {
    // SAFETY: these are the arguments the C runtime passed to `main`.
    let args = unsafe { sys::init(argc, argv) };
    let print = |s: &str| sys::write_all(sys::STDOUT, s.as_bytes()).map(|()| 0);
    let result = match parse_args(args) {
        Ok((o, files)) if o.check => check::check_all(&o, &files),
        Ok((o, files)) => hash_all(&o, &files),
        Err(Fault::Help) => print(HELP),
        Err(Fault::Version(line)) => print(&line),
        Err(Fault::Usage) => {
            sys::warn(b"hhash: bad command line; try `hhash --help`\n");
            Ok(2)
        }
    };
    match result {
        Ok(code) => code,
        // A reader that went away is not an error.
        Err(libc::EPIPE) => 0,
        Err(e) => {
            sys::warn(format!("hhash: <stdout>: {}\n", sys::message(e)).as_bytes());
            2
        }
    }
}

fn spec() -> Spec {
    let mut s = Spec::new("hhash", "").version(concat!("hhash ", env!("CARGO_PKG_VERSION")));
    s.arg(ROOT, "algorithm", Kind::Many, Attrs::option().short("a"));
    s.flag(ROOT, "blake3", "", "");
    s.flag(ROOT, "sha256", "", "");
    s.flag(ROOT, "check", "c", "");
    s.flag(ROOT, "tag", "", "");
    s.flag(ROOT, "quiet", "q", "");
    s
}

/// Whether the word after `w` is an algorithm name.
fn wants_algorithm(w: &[u8]) -> bool {
    let cluster = w.len() > 1 && w[0] == b'-' && w[1] != b'-';
    w == b"--algorithm" || cluster && memchr::memchr(b'a', w) == Some(w.len() - 1)
}

/// Options and operands are separated first, so only an algorithm name can follow an option:
/// `--completions bash` is refused because `bash` is an operand.
fn parse_args(args: Vec<Vec<u8>>) -> Result<(Options, Vec<Source>), Fault> {
    let (mut words, mut files) = (Vec::new(), Vec::new());
    let (mut literal, mut algorithm) = (false, false);
    for w in args {
        if algorithm {
            algorithm = false;
            words.push(String::from_utf8(w).map_err(|_| Fault::Usage)?);
        } else if literal {
            files.push(Source::File(w));
        } else if w == b"--" {
            literal = true;
        } else if w == b"-" {
            files.push(Source::Stdin);
        } else if w.first() == Some(&b'-') {
            algorithm = wants_algorithm(&w);
            words.push(String::from_utf8(w).map_err(|_| Fault::Usage)?);
        } else {
            files.push(Source::File(w));
        }
    }
    let spec = spec();
    let m = spec.matches(&words).map_err(|u| match u.kind {
        UsageKind::Version => Fault::Version(u.message),
        UsageKind::Help(_) | UsageKind::Completion(_) => Fault::Help,
        UsageKind::Error(_) => Fault::Usage,
    })?;
    let mut named = None;
    for name in m.texts(ROOT, "algorithm") {
        named = Some(Alg::parse(&name).ok_or(Fault::Usage)?);
    }
    let alg = match m.last_of(ROOT, &["algorithm", "blake3", "sha256"]) {
        None => None,
        Some("algorithm") => named,
        Some(name) => Alg::parse(name),
    };
    if files.is_empty() {
        files.push(Source::Stdin);
    }
    let opts = Options {
        alg,
        check: m.has(ROOT, "check"),
        tag: m.has(ROOT, "tag"),
        quiet: m.has(ROOT, "quiet"),
    };
    Ok((opts, files))
}

fn needs_escape(path: &[u8]) -> bool {
    memchr::memchr3(b'\\', b'\n', b'\r', path).is_some()
}

fn push_escaped(out: &mut Vec<u8>, path: &[u8]) {
    for &b in path {
        match b {
            b'\\' => out.extend_from_slice(b"\\\\"),
            b'\n' => out.extend_from_slice(b"\\n"),
            b'\r' => out.extend_from_slice(b"\\r"),
            b => out.push(b),
        }
    }
}

/// `path`, with a leading backslash when it had to be escaped.
fn push_path(out: &mut Vec<u8>, path: &[u8]) {
    if needs_escape(path) {
        out.push(b'\\');
    }
    push_escaped(out, path);
}

fn report(path: &[u8], text: &str) {
    let mut line = b"hhash: ".to_vec();
    push_path(&mut line, path);
    line.extend_from_slice(format!(": {text}\n").as_bytes());
    sys::warn(&line);
}

fn push_row(out: &mut Vec<u8>, tag: Option<Alg>, path: &[u8], digest: &[u8; 32]) {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let hex: Vec<u8> = digest
        .iter()
        .flat_map(|b| [HEX[usize::from(b >> 4)], HEX[usize::from(b & 15)]])
        .collect();
    if needs_escape(path) {
        out.push(b'\\');
    }
    if let Some(alg) = tag {
        out.extend_from_slice(alg.name().as_bytes());
        out.extend_from_slice(b" (");
        push_escaped(out, path);
        out.extend_from_slice(b") = ");
        out.extend_from_slice(&hex);
    } else {
        out.extend_from_slice(&hex);
        out.extend_from_slice(b"  ");
        push_escaped(out, path);
    }
    out.push(b'\n');
}

fn hash_all(o: &Options, files: &[Source]) -> Result<c_int, i32> {
    let alg = o.alg.unwrap_or(Alg::Blake3);
    let limit = if sys::is_tty(sys::STDOUT) { 0 } else { FLUSH };
    let mut out = Vec::new();
    let mut code = 0;
    for window in files.chunks(WINDOW) {
        let ready = digest_many(window, |s| match s {
            Source::Stdin => None,
            Source::File(p) => Some((p, alg)),
        });
        for (s, ready) in window.iter().zip(ready) {
            // A file named `-` is shown so that `-c` does not read standard input instead.
            let label: &[u8] = match s {
                Source::Stdin => b"-",
                Source::File(p) if p == b"-" => b"./-",
                Source::File(p) => p,
            };
            let ready = ready.or_else(|| match s {
                Source::File(p) => digest_if_regular(p, alg),
                Source::Stdin => None,
            });
            let got = match (ready, s) {
                (Some(r), _) => r,
                (None, s) => {
                    // This may block, so show what is known first.
                    sys::write_all(sys::STDOUT, &out)?;
                    out.clear();
                    match s {
                        Source::Stdin => digest_fd(0, alg),
                        Source::File(p) => digest_path(p, alg),
                    }
                }
            };
            match got {
                Ok(d) => push_row(&mut out, o.tag.then_some(alg), label, &d),
                Err(e) => {
                    code = 2;
                    sys::write_all(sys::STDOUT, &out)?;
                    out.clear();
                    report(label, &sys::message(e));
                }
            }
            if out.len() >= limit {
                sys::write_all(sys::STDOUT, &out)?;
                out.clear();
            }
        }
    }
    sys::write_all(sys::STDOUT, &out)?;
    Ok(code)
}

#[cfg(test)]
mod args_tests;
