//! `hwc`: newline, word, character, byte and maximum line length counts.
#![cfg_attr(not(test), no_main)]

mod count;
mod input;
mod simd;
mod sys;
mod width_table;

use count::{Counts, Encoding, Wants};
use heme_cli::{ROOT, Spec, UsageKind};
use input::{Job, Size};
use std::ffi::{c_char, c_int};

const HELP: &str = "\
usage: hwc [OPTION]... [FILE]...
Print newline, word, character, byte and maximum line length counts.
  -l, --lines            count newlines
  -w, --words            count whitespace-separated words
  -c, --bytes            count bytes
  -m, --chars            count UTF-8 characters
  -L, --max-line-length  longest display line
  -h, --help             show this help
  -V, --version          show the version
With no FILE, or when FILE is `-` before `--`, read standard input.
Pass `-- -` to read a literal file named `-`. The default is -l -w -c.
Exits 0 on success, 1 on an invalid flag or an I/O error.
";

/// Rows are collected up to this size when there are several inputs.
const OUT_BUFFER: usize = 64 * 1024;

#[cfg_attr(not(test), unsafe(no_mangle))]
extern "C" fn main(argc: c_int, argv: *const *const c_char) -> c_int {
    // SAFETY: these are the arguments the C runtime passed to `main`.
    let args = unsafe { sys::init(argc, argv) };
    match run(&args) {
        // A reader that went away is not an error.
        Ok(code) => code,
        Err(libc::EPIPE) => 0,
        Err(e) => {
            sys::warn(format!("hwc: <stdout>: {}\n", sys::message(e)).as_bytes());
            1
        }
    }
}

fn spec() -> Spec {
    let mut s = Spec::new("hwc", "").version(concat!("hwc ", env!("CARGO_PKG_VERSION")));
    s.flag(ROOT, "lines", "l", "");
    s.flag(ROOT, "words", "w", "");
    s.flag(ROOT, "bytes", "c", "");
    s.flag(ROOT, "chars", "m", "");
    s.flag(ROOT, "max_line_length", "L", "");
    s
}

struct Input<'a> {
    path: &'a [u8],
    stdin: bool,
}

struct Options<'a> {
    wants: Wants,
    inputs: Vec<Input<'a>>,
}

enum Fault {
    Help,
    /// The version or a completion script.
    Print(String),
    Usage,
}

/// The matcher only sees the options, so that a path can be any bytes.
fn parse_args(args: &[Vec<u8>]) -> Result<Options<'_>, Fault> {
    let spec = spec();
    let (mut words, mut inputs) = (Vec::new(), Vec::new());
    let (mut skip, mut literal) = (0, false);
    for w in args {
        let path = &w[..];
        if literal {
            inputs.push(Input { path, stdin: false });
        } else if skip > 0 {
            skip -= 1;
            words.push(std::str::from_utf8(w).map_err(|_| Fault::Usage)?);
        } else if path == b"--" {
            literal = true;
        } else if path.len() > 1 && path[0] == b'-' {
            skip = spec.next_value_words(w);
            words.push(std::str::from_utf8(w).map_err(|_| Fault::Usage)?);
        } else {
            let stdin = path == b"-";
            inputs.push(Input { path, stdin });
        }
    }
    let m = spec.matches(&words).map_err(|u| match u.kind {
        UsageKind::Help(_) => Fault::Help,
        UsageKind::Version | UsageKind::Completion(_) => Fault::Print(u.message),
        UsageKind::Error(_) => Fault::Usage,
    })?;
    let wants = if m.hits.is_empty() {
        Wants::STANDARD
    } else {
        Wants {
            lines: m.has(ROOT, "lines"),
            words: m.has(ROOT, "words"),
            chars: m.has(ROOT, "chars"),
            bytes: m.has(ROOT, "bytes"),
            max_line: m.has(ROOT, "max_line_length"),
        }
    };
    Ok(Options { wants, inputs })
}

/// The exit code, or the errno of a failed write to standard output.
fn run(args: &[Vec<u8>]) -> Result<c_int, i32> {
    let print = |s: &str| sys::write_all(sys::STDOUT, s.as_bytes()).map(|()| 0);
    let mut o = match parse_args(args) {
        Ok(o) => o,
        Err(Fault::Help) => return print(HELP),
        Err(Fault::Print(text)) => return print(&text),
        Err(Fault::Usage) => {
            sys::warn(b"hwc: bad command line; try `hwc --help`\n");
            return Ok(1);
        }
    };
    if o.inputs.is_empty() {
        o.inputs.push(Input {
            path: b"",
            stdin: true,
        });
    }
    let wants = o.wants;
    count_all(
        &o.inputs,
        &Job {
            wants,
            enc: encoding(),
        },
    )
}

/// UTF-8 only when the locale names that codeset; `en_US` alone is the single-byte locale.
fn encoding() -> Encoding {
    use std::os::unix::ffi::OsStrExt;
    let name = ["LC_ALL", "LC_CTYPE", "LANG"]
        .iter()
        .find_map(|v| std::env::var_os(v).filter(|s| !s.is_empty()))
        .unwrap_or_default();
    locale_encoding(name.as_bytes())
}

fn locale_encoding(name: &[u8]) -> Encoding {
    let base = name.split(|b| *b == b'@').next().unwrap_or(b"");
    let codeset = memchr::memchr(b'.', base).map_or(&b""[..], |i| &base[i + 1..]);
    if codeset.eq_ignore_ascii_case(b"UTF-8") || codeset.eq_ignore_ascii_case(b"UTF8") {
        Encoding::Utf8
    } else {
        Encoding::Single
    }
}

fn columns(w: &Wants, c: &Counts) -> impl Iterator<Item = u64> {
    [
        (w.lines, c.lines),
        (w.words, c.words),
        (w.chars, c.chars),
        (w.bytes, c.bytes),
        (w.max_line, c.max_line),
    ]
    .into_iter()
    .filter_map(|(on, n)| on.then_some(n))
}

/// Enough digits for the total size of the regular inputs, and at least seven columns when an
/// input is a pipe or a device.
fn number_width(sizes: &[Size]) -> usize {
    let known = || sizes.iter().filter(|s| s.known);
    let total = known()
        .filter(|s| s.regular)
        .fold(0u64, |t, s| t.saturating_add(s.len));
    let min = if known().any(|s| !s.regular) { 7 } else { 1 };
    total.to_string().len().max(min)
}

/// A name with a newline is quoted the way a shell reads it back, so each row stays one line.
fn push_name(out: &mut Vec<u8>, name: &[u8]) {
    if !name.contains(&b'\n') {
        out.extend_from_slice(name);
        return;
    }
    out.push(b'\'');
    let mut quoted = true;
    let mut i = 0;
    while i < name.len() {
        match name[i] {
            b'\n' => {
                if quoted {
                    out.push(b'\'');
                    quoted = false;
                }
                out.extend_from_slice(b"$'");
                while name.get(i) == Some(&b'\n') {
                    out.extend_from_slice(b"\\n");
                    i += 1;
                }
                out.push(b'\'');
                continue;
            }
            b'\'' => {
                if quoted {
                    out.push(b'\'');
                }
                out.extend_from_slice(b"\\''");
                quoted = true;
            }
            b => {
                if !quoted {
                    out.push(b'\'');
                    quoted = true;
                }
                out.push(b);
            }
        }
        i += 1;
    }
    if quoted {
        out.push(b'\'');
    }
}

fn push_row(out: &mut Vec<u8>, w: &Wants, c: &Counts, width: usize, name: &[u8]) {
    for (i, n) in columns(w, c).enumerate() {
        let gap = if i > 0 { " " } else { "" };
        out.extend_from_slice(format!("{gap}{n:width$}").as_bytes());
    }
    if !name.is_empty() {
        out.push(b' ');
        push_name(out, name);
    }
    out.push(b'\n');
}

fn count_all(inputs: &[Input], job: &Job) -> Result<c_int, i32> {
    let wants = &job.wants;
    // GNU wc does not stat a lone input printed as a single column.
    let width = if inputs.len() == 1 && columns(wants, &Counts::new(job.enc)).count() == 1 {
        1
    } else {
        let sizes: Vec<Size> = inputs
            .iter()
            .map(|&Input { path, stdin }| {
                if stdin {
                    input::stat_fd(0)
                } else {
                    input::stat_path(path)
                }
            })
            .collect();
        number_width(&sizes)
    };
    let flush = |out: &mut Vec<u8>| {
        let r = sys::write_all(sys::STDOUT, out);
        out.clear();
        r
    };
    let (mut out, mut buf) = (Vec::new(), Vec::new());
    let mut total = Counts::new(job.enc);
    let mut code = 0;
    for (i, &Input { path, stdin }) in inputs.iter().enumerate() {
        let got = if stdin {
            // Standard input may block, so show what is known first.
            flush(&mut out)?;
            input::count_stdin(job, &mut buf)
        } else {
            input::count_path(path, job, &mut buf)
        };
        let row = match got {
            Ok(c) => Some(c),
            Err(e) => {
                code = 1;
                flush(&mut out)?;
                let shown = if stdin { b"<stdin>" } else { path };
                sys::warn(&[b"hwc: ", shown, b": ", sys::message(e).as_bytes(), b"\n"].concat());
                // An input that opened but cannot be read still gets a row.
                (stdin || e == libc::EISDIR).then(|| Counts::new(job.enc))
            }
        };
        if let Some(c) = row {
            total.add(&c);
            push_row(&mut out, wants, &c, width, path);
            if i == 0 || out.len() >= OUT_BUFFER {
                flush(&mut out)?;
            }
        }
    }
    if inputs.len() > 1 {
        push_row(&mut out, wants, &total, width, b"total");
    }
    flush(&mut out)?;
    Ok(code)
}

#[cfg(test)]
mod bwc_tests;
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locale_needs_an_explicit_utf8_codeset() {
        for yes in ["C.UTF-8", "en_US.utf8", "ja_JP.UTF-8@x"] {
            assert_eq!(locale_encoding(yes.as_bytes()), Encoding::Utf8, "{yes}");
        }
        for no in ["", "C", "POSIX", "en_US", "en_US.ISO-8859-1", "x@a.UTF-8"] {
            assert_eq!(locale_encoding(no.as_bytes()), Encoding::Single, "{no}");
        }
    }
}
