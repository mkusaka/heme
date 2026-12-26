//! The helpers that several of Blood's test files share.

pub(super) use super::host::*;
pub(super) use crate::cli::{Fault, Options, Want, When};
pub(super) use crate::pattern::{Kind, Pattern};
pub(super) use crate::walk::{Diag, Outcome, Search, SearchRoot};
use heme_walk::FdPlan;
pub(super) use heme_walk::{EntryKind, FileKind, Glob, MAX_DEPTH, join_path_bytes};
use std::cell::RefCell;
use std::ffi::OsStr;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

/// Words of a command line, or lines of its output, as bytes.
macro_rules! words {
    ($($word:expr),* $(,)?) => {
        vec![$(AsRef::<[u8]>::as_ref(&$word).to_vec()),*]
    };
}
pub(super) use words;

pub(super) type Words = Vec<Vec<u8>>;

thread_local! {
    static DIRS: RefCell<Vec<TempTree>> = RefCell::default();
}

/// A temporary directory that is removed even when a test took its permissions away.
struct TempTree(tempfile::TempDir);

impl Drop for TempTree {
    fn drop(&mut self) {
        let _ = std::process::Command::new("chmod")
            .args(["-R", "u+rwX"])
            .arg(self.0.path())
            .stderr(std::process::Stdio::null())
            .status();
    }
}

/// An empty directory without links in its path. It lives as long as the test.
pub(super) fn fresh(name: &str) -> String {
    // Digits only: tests look for short names such as "up" in printed paths, and random letters
    // would sometimes contain them.
    static COUNT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let count = COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let time = std::time::UNIX_EPOCH.elapsed().unwrap().as_nanos();
    let dir = tempfile::Builder::new()
        .prefix(&format!("{name}-{}-{count}-{time}", std::process::id()))
        .rand_bytes(0)
        .tempdir_in("/tmp")
        .unwrap();
    let path = std::fs::canonicalize(dir.path()).unwrap();
    DIRS.with_borrow_mut(|dirs| dirs.push(TempTree(dir)));
    path.into_os_string().into_string().unwrap()
}

pub(super) fn tmp_root() -> String {
    "/tmp".into()
}

pub(super) fn join(dir: impl AsRef<str>, name: impl AsRef<str>) -> String {
    format!("{}/{}", dir.as_ref(), name.as_ref())
}

fn to_path(path: &[u8]) -> &Path {
    Path::new(OsStr::from_bytes(path))
}

/// The file calls of Blood's tests.
pub(super) mod fs {
    use super::to_path;

    pub(crate) fn write(path: impl AsRef<[u8]>, data: impl AsRef<[u8]>) {
        std::fs::write(to_path(path.as_ref()), data).unwrap();
    }

    pub(crate) fn make_dir_all(path: impl AsRef<[u8]>) {
        std::fs::create_dir_all(to_path(path.as_ref())).unwrap();
    }

    pub(crate) fn create_dir(path: impl AsRef<[u8]>) {
        std::fs::create_dir(to_path(path.as_ref())).unwrap();
    }

    pub(crate) fn remove_tree(path: impl AsRef<[u8]>) {
        std::fs::remove_dir_all(to_path(path.as_ref())).unwrap();
    }

    pub(crate) fn remove(path: impl AsRef<[u8]>) {
        std::fs::remove_file(to_path(path.as_ref())).unwrap();
    }

    pub(crate) fn resolve(path: impl AsRef<[u8]>) -> String {
        let path = std::fs::canonicalize(to_path(path.as_ref())).unwrap();
        path.into_os_string().into_string().unwrap()
    }

    pub(crate) fn is_readable(path: impl AsRef<[u8]>) -> bool {
        std::fs::read(to_path(path.as_ref())).is_ok()
    }
}

/// A tree with a nested `.gitignore` (`*.rs` with `!main.rs`), a negated log rule, an `.ignore`
/// that adds one, an exclude file, a hidden directory and an ignored `build/`.
pub(super) fn fixture(root: &str) {
    for dir in ["src/nested", "build", ".hid", ".git/info"] {
        fs::make_dir_all(join(root, dir));
    }
    fs::write(join(root, ".gitignore"), "*.log\n!keep.log\nbuild/\n");
    fs::write(join(root, ".ignore"), "secret.txt\n");
    fs::write(join(root, ".git/info/exclude"), "scratch.txt\n");
    fs::write(join(root, "src/.gitignore"), "*.rs\n!main.rs\n");
    for leaf in [
        "keep.log",
        "a.log",
        "README.md",
        "scratch.txt",
        "secret.txt",
        "build/x.rs",
        ".hid/h.txt",
        "src/main.rs",
        "src/nested/deep.rs",
        "src/nested/a.log",
        "src/nested/keep.log",
    ] {
        fs::write(join(root, leaf), "x");
    }
}

/// Runs the command line `words` with its output on the tapes, and returns the exit code.
pub(super) fn exec_words(words: Words) -> u8 {
    captured(|| crate::run(&words))
}

/// One command line on fresh tapes: its exit code, stdout and stderr.
pub(super) fn cli_test_capture(words: Words) -> (u8, Vec<u8>, Vec<u8>) {
    clear_stdout();
    clear_stderr();
    let code = exec_words(words);
    (code, stdout_bytes(), stderr_bytes())
}

pub(super) fn probe_run(words: Words) -> (u8, String, String) {
    clear_stdout();
    clear_stderr();
    let code = exec_words(words);
    (code, stdout_text(), stderr_text())
}

/// `words` must run, print exactly `want` and say nothing on stderr.
#[track_caller]
pub(super) fn probe_expect(words: Words, want: impl AsRef<str>) {
    let (code, out, err) = probe_run(words);
    assert_eq!((code, &err[..], &out[..]), (0, "", want.as_ref()));
}

/// The settings of a command line that must be accepted.
#[track_caller]
pub(super) fn parse(words: Words) -> Options {
    match crate::cli::parse(&words) {
        Ok(opts) => opts,
        Err(fault) => panic!("refused: {fault:?}"),
    }
}

/// Whether the command line is refused.
pub(super) fn complains(words: Words) -> bool {
    match crate::cli::parse(&words) {
        Ok(_) | Err(Fault::Help | Fault::Version) => false,
        Err(Fault::Usage | Fault::NotText | Fault::Message(_)) => true,
    }
}

/// The message that refuses the command line.
#[track_caller]
pub(super) fn message(words: Words) -> String {
    match crate::cli::parse(&words) {
        Err(Fault::Message(text)) => text,
        other => panic!("no message: {:?}", other.err()),
    }
}

/// Compiles as the search itself does: `text` with `kind`, folded, and on the path or the name.
pub(super) fn pattern(text: impl AsRef<[u8]>, kind: Kind, fold: bool, on_path: bool) -> Pattern {
    Pattern::new(text.as_ref(), kind, fold, on_path).unwrap()
}

/// Runs one engine and keeps its records: the serial one, or the parallel one with `plan`.
fn search_capture(opts: &Options, plan: Option<FdPlan>) -> Outcome {
    search_capture_with(opts, plan, |_| {})
}

/// [`search_capture`] after `adjust` has changed the settings of the search.
pub(super) fn search_capture_with(
    opts: &Options,
    plan: Option<FdPlan>,
    adjust: impl FnOnce(&mut Search<'_>),
) -> Outcome {
    let pat = crate::compile(opts).unwrap_or_else(|quit| panic!("{}", quit.1));
    let style = crate::output_style(opts, &pat).unwrap_or_else(|quit| panic!("{}", quit.1));
    let cwd = crate::paths::cwd().unwrap();
    let mut search = Search::new(opts, &pat, &style, cwd, vec![]);
    search.capture = true;
    adjust(&mut search);
    let root = |path: &Vec<u8>| SearchRoot {
        path: path.clone(),
        dir: crate::sys::open_root(path).ok(),
    };
    let roots = opts.roots.iter().map(root).collect();
    match plan {
        None => crate::serial::run(&search, roots).unwrap(),
        Some(plan) => crate::par_walk::run(&search, roots, plan).unwrap(),
    }
}

pub(super) fn serial_search_capture(opts: &Options) -> Outcome {
    search_capture(opts, None)
}

pub(super) fn par_search_capture(opts: &Options) -> Outcome {
    let plan = crate::par_walk::resolve_plan(opts.threads);
    search_capture(opts, Some(plan))
}

fn with_operands(mut args: Words, pattern: &str, root: &str) -> Words {
    args.extend(words![pattern, root]);
    args
}

/// The records of `captured` without `root`, in their order.
fn below(captured: &[u8], root: &str) -> Words {
    let lines = captured.split(|&b| b == b'\n').filter(|l| !l.is_empty());
    lines.map(|line| line[root.len() + 1..].to_vec()).collect()
}

/// Sorted paths relative to the search root, from the serial engine.
pub(super) fn search(args: Words, pattern: impl AsRef<str>, root: impl AsRef<str>) -> Words {
    let opts = parse(with_operands(args, pattern.as_ref(), root.as_ref()));
    let mut out = below(&serial_search_capture(&opts).captured, root.as_ref());
    out.sort();
    out
}

/// [`search`] with `--changed-*` resolved against the clock.
pub(super) fn filter_test_search(args: Words, pattern: &str, root: impl AsRef<str>) -> Words {
    let mut opts = parse(with_operands(args, pattern, root.as_ref()));
    assert_eq!(crate::resolve_changed(&mut opts, crate::wall_clock()), None);
    let mut out = below(&serial_search_capture(&opts).captured, root.as_ref());
    out.sort();
    out
}

pub(super) fn filter_test_par_search(args: Words, pattern: &str, root: impl AsRef<str>) -> Words {
    let mut opts = parse(with_operands(args, pattern, root.as_ref()));
    assert_eq!(crate::resolve_changed(&mut opts, crate::wall_clock()), None);
    let mut out = below(&par_search_capture(&opts).captured, root.as_ref());
    out.sort();
    out
}

/// One parallel run: its records in the order they came, the workers, and the rules of
/// directories that were never given back.
pub(super) fn walk_test_par_run(
    args: Words,
    pattern: impl AsRef<str>,
    root: impl AsRef<str>,
    workers: u64,
) -> (Words, usize, usize) {
    let mut opts = parse(with_operands(args, pattern.as_ref(), root.as_ref()));
    opts.threads = workers;
    let res = par_search_capture(&opts);
    (
        below(&res.captured, root.as_ref()),
        res.workers,
        res.dig_live,
    )
}

pub(super) fn par_capture(
    args: Words,
    pattern: impl AsRef<str>,
    root: impl AsRef<str>,
    workers: u64,
) -> Words {
    walk_test_par_run(args, pattern, root, workers).0
}

pub(super) fn par_capture_sorted(
    args: Words,
    pattern: impl AsRef<str>,
    root: impl AsRef<str>,
    workers: u64,
) -> Words {
    walk_test_sorted(par_capture(args, pattern, root, workers))
}

pub(super) fn walk_test_sorted(mut lines: Words) -> Words {
    lines.sort();
    lines
}

/// The NUL-separated records of a serial search.
pub(super) fn search_raw_entries(args: Words) -> Words {
    let mut opts = parse(args);
    opts.print0 = true;
    let captured = serial_search_capture(&opts).captured;
    let records = captured.split(|&b| b == 0).filter(|r| !r.is_empty());
    records.map(<[u8]>::to_vec).collect()
}

fn shown(lines: &[Vec<u8>]) -> Vec<String> {
    let text = |line: &Vec<u8>| String::from_utf8_lossy(line).into_owned();
    lines.iter().map(text).collect()
}

pub(super) fn same(got: impl AsRef<[Vec<u8>]>, want: impl AsRef<[Vec<u8>]>) -> bool {
    got.as_ref() == want.as_ref()
}

#[track_caller]
pub(super) fn assert_same(got: impl AsRef<[Vec<u8>]>, want: impl AsRef<[Vec<u8>]>) {
    if got.as_ref() != want.as_ref() {
        assert_eq!(shown(got.as_ref()), shown(want.as_ref()));
        panic!("the lines differ in bytes that are not UTF-8");
    }
}

pub(super) fn has(lines: impl AsRef<[Vec<u8>]>, line: impl AsRef<[u8]>) -> bool {
    lines.as_ref().iter().any(|l| l == line.as_ref())
}

pub(super) fn holds_bytes(bytes: impl AsRef<[u8]>, needle: impl AsRef<[u8]>) -> bool {
    memchr::memmem::find(bytes.as_ref(), needle.as_ref()).is_some()
}

pub(super) fn count_byte_in(bytes: impl AsRef<[u8]>, needle: u8) -> usize {
    memchr::memchr_iter(needle, bytes.as_ref()).count()
}

pub(super) fn line_count_in(bytes: impl AsRef<[u8]>) -> usize {
    count_byte_in(bytes, b'\n')
}

pub(super) fn walk_test_lines(text: impl AsRef<str>) -> usize {
    text.as_ref().split('\n').filter(|l| !l.is_empty()).count()
}

/// The lines that are not empty, sorted.
pub(super) fn probe_lines_sorted(text: impl AsRef<str>) -> Words {
    let lines = text.as_ref().split('\n').filter(|l| !l.is_empty());
    walk_test_sorted(lines.map(|l| l.as_bytes().to_vec()).collect())
}

/// Runs a program and tells whether it succeeded.
pub(super) fn trk_run_proc(words: Words) -> bool {
    std::process::Command::new(OsStr::from_bytes(&words[0]))
        .args(words[1..].iter().map(|w| OsStr::from_bytes(w)))
        .status()
        .is_ok_and(|status| status.success())
}

pub(super) fn run_chmod_bfd(mode: &str, path: impl AsRef<str>) -> bool {
    let mode = u32::from_str_radix(mode, 8).unwrap();
    std::fs::set_permissions(path.as_ref(), std::fs::Permissions::from_mode(mode)).is_ok()
}

pub(super) fn mk_symlink_bfd(target: impl AsRef<str>, link: impl AsRef<str>) -> bool {
    std::os::unix::fs::symlink(target.as_ref(), link.as_ref()).is_ok()
}

/// `dir/prefix`, the byte `bad` and `suffix`.
pub(super) fn mk_raw_path(dir: &str, prefix: &str, bad: u8, suffix: &str) -> Vec<u8> {
    [join(dir, prefix).as_bytes(), &[bad], suffix.as_bytes()].concat()
}

/// Whether the file could be written. APFS refuses names that are not UTF-8.
pub(super) fn raw_write_file(path: impl AsRef<[u8]>, body: impl AsRef<[u8]>) -> bool {
    std::fs::write(to_path(path.as_ref()), body).is_ok()
}

pub(super) fn raw_mkdir(path: impl AsRef<[u8]>) -> bool {
    std::fs::create_dir(to_path(path.as_ref())).is_ok()
}

pub(super) fn file_name(path: &str) -> String {
    let name = Path::new(path).file_name().unwrap().to_os_string();
    String::from_utf8(name.into_vec()).unwrap()
}
