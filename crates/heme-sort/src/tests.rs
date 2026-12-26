//! Blood's tests of `bsort`, one for one and under the same names. See the
//! "Test map" in docs/tools/hsort.md for what could not be carried over.
mod cli;
mod compare;
mod exec;
mod path_fidelity;
mod radix;
mod seeded;
mod tables;

use crate::cli::{Action, Check, Fault, Flags, Mode, Options, Res, parse};
use crate::compare::{cmp_field, cmp_keys, cmp_records};
use crate::radix::{Rec, Sorted, sort};
use crate::stdio::{self, Capture};
use crate::{engine, execute};
use std::cmp::Ordering;
use std::ffi::OsString;
use std::os::unix::ffi::OsStringExt;
use std::path::{Path, PathBuf};

/// Memory size and descriptor limit that parsing assumes.
const PHYSICAL: u64 = 16 << 30;
const NOFILE: u64 = 1024;

#[derive(Clone, Copy)]
enum Kind {
    Byte,
    Fold,
    Num,
    Gen,
    Human,
    Version,
    Month,
}

#[derive(Clone, Copy, PartialEq)]
enum End {
    Final,
    Bare,
}

#[derive(Clone, Copy)]
enum Order {
    Asc,
    Desc,
}

fn words(args: &[&str]) -> Vec<OsString> {
    args.iter().map(Into::into).collect()
}

fn parse_with(args: &[&str], nofile: u64) -> Res<Action> {
    parse(&words(args), nofile, || PHYSICAL)
}

fn options(args: &[&str]) -> Options {
    match parse_with(args, NOFILE) {
        Ok(Action::Run(mut o)) => {
            o.seed = 7;
            *o
        }
        Ok(_) => panic!("{args:?} does not run"),
        Err(e) => panic!("{args:?}: {e:?}"),
    }
}

fn message(result: Res<Action>) -> String {
    match result {
        Ok(_) => "<ok>".into(),
        Err(Fault::Usage(m) | Fault::Option(m) | Fault::Io(m) | Fault::Choice { msg: m, .. }) => m,
        Err(Fault::Interrupted(_)) => "<interrupted>".into(),
        Err(Fault::BrokenPipe) => "<broken pipe>".into(),
    }
}

fn parse_message(args: &[&str]) -> String {
    message(parse_with(args, NOFILE))
}

fn rec(key: u64, off: usize, len: usize) -> Rec {
    Rec {
        key,
        off: off as u32,
        len: len as u32,
    }
}

fn flags(mode: Mode) -> Flags {
    Flags {
        mode,
        ..Flags::default()
    }
}

fn compare_as(kind: Kind, a: &[u8], b: &[u8]) -> Ordering {
    let mut f = flags(match kind {
        Kind::Byte | Kind::Fold => Mode::Byte,
        Kind::Num => Mode::Numeric,
        Kind::Gen => Mode::General,
        Kind::Human => Mode::Human,
        Kind::Version => Mode::Version,
        Kind::Month => Mode::Month,
    });
    f.fold = matches!(kind, Kind::Fold);
    cmp_field(a, b, f, 0)
}

fn sorted_with(data: &[u8], o: &Options, workers: usize) -> Sorted {
    sort(data, o, workers, usize::MAX).expect("no row limit")
}

/// The sorted bytes, from the index and not through the output code.
fn sorted_bytes(data: &[u8], o: &Options) -> Vec<u8> {
    let delim = o.delim();
    let stripes = match sorted_with(data, o, 1) {
        Sorted::Input => {
            let mut out = data.to_vec();
            if data.last().is_some_and(|b| *b != delim) {
                out.push(delim);
            }
            return out;
        }
        Sorted::Reversed { .. } => return reversed(data, delim),
        Sorted::Indexed(stripes) => stripes,
    };
    let mut out = Vec::with_capacity(data.len() + 1);
    for r in stripes.iter().flat_map(|s| &s.rows) {
        out.extend_from_slice(r.line(data));
        out.push(delim);
    }
    out
}

fn reversed(data: &[u8], delim: u8) -> Vec<u8> {
    if data.is_empty() {
        return vec![];
    }
    let mut out = vec![0; data.len() + 1 + engine::SLOP];
    let n = engine::gather_reversed(data, 0, data.len(), delim, &mut out);
    out.truncate(n);
    out
}

/// Reference: a stable insertion sort driven by the comparator.
fn reference_sort(data: &[u8], o: &Options) -> Vec<u8> {
    let delim = o.delim();
    let mut lines: Vec<&[u8]> = data.split(|b| *b == delim).collect();
    if lines.last().is_some_and(|l| l.is_empty()) {
        lines.pop();
    }
    for i in 1..lines.len() {
        let mut j = i;
        while j > 0 && cmp_records(lines[j - 1], lines[j], o).is_gt() {
            lines.swap(j - 1, j);
            j -= 1;
        }
    }
    let mut out = Vec::with_capacity(data.len() + 1);
    let mut prev: Option<&[u8]> = None;
    for line in lines {
        if o.unique && prev.is_some_and(|p| cmp_keys(p, line, o, 0).is_eq()) {
            continue;
        }
        out.extend_from_slice(line);
        out.push(delim);
        prev = Some(line);
    }
    out
}

#[track_caller]
fn assert_sorts_like_reference(data: &[u8], o: &Options) {
    let (got, want) = (sorted_bytes(data, o), reference_sort(data, o));
    assert_eq!(
        got.escape_ascii().to_string(),
        want.escape_ascii().to_string(),
        "{o:?}"
    );
}

/// Exit code, output and errors of a command line that reads `input`.
fn run(args: &[&str], input: &[u8]) -> (u8, Vec<u8>, String) {
    stdio::replace(Capture {
        input: input.to_vec(),
        ..Capture::default()
    });
    let (code, signal) = execute(&words(args));
    let streams = stdio::replace(Capture::default());
    assert_eq!(signal, None);
    (code, streams.out, String::from_utf8(streams.err).unwrap())
}

#[track_caller]
fn assert_runs(args: &[&str], input: &[u8], want: &[u8]) {
    let (code, out, err) = run(args, input);
    assert_eq!((code, err.as_str()), (0, ""), "{args:?}");
    assert!(
        out == want,
        "{args:?}: {}",
        out[..out.len().min(500)].escape_ascii()
    );
}

#[track_caller]
fn assert_fails(args: &[&str], input: &[u8], code: u8, err: &str) {
    assert_eq!(
        run(args, input),
        (code, vec![], err.to_string()),
        "{args:?}"
    );
}

fn entries(dir: &Path) -> usize {
    std::fs::read_dir(dir).unwrap().count()
}

/// The numbers `lo..hi`, padded to `width`.
fn number_lines(lo: usize, hi: usize, order: Order, width: usize, end: End) -> Vec<u8> {
    let lines: Vec<String> = (0..hi - lo)
        .map(|i| match order {
            Order::Asc => lo + i,
            Order::Desc => hi - 1 - i,
        })
        .map(|v| format!("{v:0width$}"))
        .collect();
    joined(&lines, end)
}

fn joined(lines: &[String], end: End) -> Vec<u8> {
    let mut out = lines.join("\n").into_bytes();
    if end == End::Final && !lines.is_empty() {
        out.push(b'\n');
    }
    out
}

fn key_rows(
    n: usize,
    prefix: &str,
    digits: usize,
    suffix: &str,
    order: Order,
    end: End,
) -> Vec<u8> {
    let lines: Vec<String> = (0..n)
        .map(|i| match order {
            Order::Asc => i,
            Order::Desc => n - 1 - i,
        })
        .map(|v| format!("{prefix}{v:0digits$}{suffix}"))
        .collect();
    joined(&lines, end)
}

fn push_repeated(out: &mut Vec<u8>, c: u8, n: usize) {
    out.resize(out.len() + n, c);
    out.push(b'\n');
}
