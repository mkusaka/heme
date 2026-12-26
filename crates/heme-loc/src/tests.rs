//! Blood's own tests, one by one and under the same names.
//!
//! The standard streams of a test are in memory.
use crate::lang::{LANGS, Spec, detect};
use crate::report::Sort;
use crate::scan::{Buffer, Counts, READ_CHUNK, State, finish, scan_chunk, step};
use crate::walk::{FileRow, Results, Settings, shown};
use crate::{Fault, Options};
use serde_json::Value;
use std::cell::RefCell;
use std::ffi::c_int;
use std::path::Path;
use tempfile::TempDir;

mod cli;
pub mod faults;
mod langs;
mod rules;
mod stream;
mod walk;

#[derive(Default)]
struct Streams {
    stdout: Vec<u8>,
    stderr: Vec<u8>,
    /// What a write to standard output fails with.
    broken: Option<i32>,
}

thread_local! {
    static STREAMS: RefCell<Streams> = RefCell::default();
}

/// What a write to `fd` returns, or `None` when it is no standard stream.
pub fn write(fd: c_int, data: &[u8]) -> Option<Result<(), i32>> {
    STREAMS.with_borrow_mut(|s| {
        match (fd, s.broken) {
            (1, Some(errno)) => return Some(Err(errno)),
            (1, None) => s.stdout.extend_from_slice(data),
            (2, _) => s.stderr.extend_from_slice(data),
            _ => return None,
        }
        Some(Ok(()))
    })
}

fn words(args: &[&str]) -> Vec<Vec<u8>> {
    args.iter().map(|a| a.as_bytes().to_vec()).collect()
}

fn parse(args: &[&str]) -> Result<Options, Fault> {
    crate::parse_args(&words(args))
}

/// The message of an error in the arguments.
#[track_caller]
fn usage_error(args: &[&str]) -> String {
    match parse(args) {
        Err(Fault::Usage(message)) => message,
        Err(Fault::Info(text)) => panic!("no error: {text}"),
        Ok(_) => panic!("no error: {args:?}"),
    }
}

/// The text of `--help` and the like.
#[track_caller]
fn info(args: &[&str]) -> String {
    match parse(args) {
        Err(Fault::Info(text)) => text,
        Err(Fault::Usage(message)) => panic!("{message}"),
        Ok(_) => panic!("no text: {args:?}"),
    }
}

/// The exit code and both outputs of a run.
#[derive(Debug, PartialEq)]
struct Ran {
    code: c_int,
    stdout: String,
    stderr: String,
}

impl Ran {
    fn json(&self) -> Value {
        serde_json::from_str(&self.stdout).unwrap()
    }
    fn files(&self) -> u64 {
        number(&self.json()["total"], "files")
    }
    /// The paths of all files, language by language.
    fn paths(&self) -> Vec<String> {
        let doc = self.json();
        let langs = doc["languages"].as_array().unwrap();
        let files = langs.iter().flat_map(|l| l["reports"].as_array().unwrap());
        let path = |f: &Value| f["path"].as_str().unwrap().to_string();
        files.map(path).collect()
    }
}

fn number(v: &Value, key: &str) -> u64 {
    v[key].as_u64().unwrap()
}

/// Runs `f` and returns what it wrote, too.
fn captured(broken: Option<i32>, f: impl FnOnce() -> c_int) -> Ran {
    STREAMS.set(Streams {
        broken,
        ..Default::default()
    });
    let code = f();
    let s = STREAMS.take();
    let text = |b| String::from_utf8(b).unwrap();
    Ran {
        code,
        stdout: text(s.stdout),
        stderr: text(s.stderr),
    }
}

fn execute(args: &[&str]) -> Ran {
    captured(None, || crate::exec(&words(args)))
}

fn index(name: &str) -> usize {
    LANGS.iter().position(|l| l.name == name).unwrap()
}
fn spec(name: &str) -> Spec {
    LANGS[index(name)].spec
}
/// The rules for a file with this name.
#[track_caller]
fn spec_of(file: &str) -> Spec {
    LANGS[detect(file.as_bytes()).unwrap()].spec
}

fn count_bytes(d: impl AsRef<[u8]>, spec: Spec) -> Option<Counts> {
    crate::scan::count_bytes(d.as_ref(), spec)
}

#[track_caller]
fn count_str(file: &str, text: &str) -> Counts {
    let c = count_bytes(text, spec_of(file)).unwrap();
    assert_eq!(c.lines, c.code + c.comments + c.blanks);
    c
}

/// The lines, and how many of them are code, comments and blank.
fn lines_of(c: Option<Counts>) -> Option<[u64; 4]> {
    c.map(|c| [c.lines, c.code, c.comments, c.blanks])
}

fn scan(
    d: impl AsRef<[u8]>,
    spec: Spec,
    st: &mut State,
    counts: &mut Counts,
    partial: bool,
) -> Option<usize> {
    scan_chunk(d.as_ref(), spec, st, counts, partial)
}

/// The sizes of the pieces for [`chunked`].
const SIZES: [usize; 8] = [1, 2, 3, 4, 5, 7, 13, 31];

/// Counts a text that comes in pieces of `size` bytes.
fn chunked(d: impl AsRef<[u8]>, spec: Spec, size: usize) -> Option<Counts> {
    let d = d.as_ref();
    let mut c = Counts {
        files: 1,
        bytes: d.len() as u64,
        ..Default::default()
    };
    let mut at = d.len() - d.strip_prefix(b"\xef\xbb\xbf").unwrap_or(d).len();
    let mut st = State::new();
    let mut end = at;
    while end < d.len() {
        end = d.len().min(end + size);
        at += scan(&d[at..end], spec, &mut st, &mut c, end < d.len())?;
    }
    scan(&d[at..], spec, &mut st, &mut c, false)?;
    Some(c)
}

/// The rules of markup, but with `/*` for comments. No language has them.
fn markup_with_slashes() -> Spec {
    Spec {
        block: crate::lang::Block::SlashStar,
        ..spec("HTML")
    }
}

/// A directory, which goes away with the value.
struct Dir(TempDir);

impl Dir {
    fn new() -> Dir {
        Dir(tempfile::tempdir().unwrap())
    }
    fn path(&self) -> &Path {
        self.0.path()
    }
    fn at(&self, name: &str) -> String {
        self.path().join(name).to_str().unwrap().into()
    }
    fn root(&self) -> String {
        self.path().to_str().unwrap().into()
    }
    fn write(&self, name: &str, text: impl AsRef<[u8]>) -> String {
        let path = self.path().join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
        self.at(name)
    }
    fn make_dir(&self, name: &str) {
        std::fs::create_dir_all(self.path().join(name)).unwrap();
    }
    /// A link at `name` to `to`, which is also in the directory.
    fn link(&self, to: &str, name: &str) {
        std::os::unix::fs::symlink(self.path().join(to), self.path().join(name)).unwrap();
    }
    fn fifo(&self, name: &str) {
        let made = std::process::Command::new("mkfifo")
            .arg(self.path().join(name))
            .status();
        assert!(made.unwrap().success());
    }
}

fn settings(no_ignore: bool, files: bool) -> Settings {
    Settings {
        langs: [true; LANGS.len()],
        hidden: false,
        no_ignore,
        files,
        relative: files,
        excludes: Vec::new(),
        global: None,
    }
}
