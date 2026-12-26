//! A host that tests control, and small helpers that the ported tests share.
pub(super) use crate::cli;
pub use crate::cli::{COMMANDS, Command, Input, Opts};
pub(super) use crate::exec;
pub use crate::fault::{Fault, Res};
pub use crate::host::{Host, IndexJob};
pub(super) use crate::index;
pub use crate::index::{
    CHECKSUM, HEAD, MAX_BYTES, MAX_CHECKPOINTS, MAX_STRIDE, MIN_BYTES, Stamp, VERSION,
    check_checkpoints, checkpoints_for, checksum, encoded_bytes, fnv1a, source_stamp,
};
pub use crate::ops::columns::distinct_names;
pub use crate::ops::filter::{Number, Op, parse_int};
pub use crate::ops::json::{Text, classify, is_clean};
pub use crate::ops::moments::Moments;
pub use crate::ops::parallel::{FoundRows, reduce_file, reduce_stripe};
pub use crate::ops::sinks::in_window;
pub use crate::ops::stream::{Active, CHUNK, StreamState};
pub use crate::out::has_any;
pub use heme_csv::{self as csv, FieldSpan, Options, Quoting};
pub use std::path::Path;

use crate::index::{Index, Source, mtime};
use crate::ops::columns::Header;
use crate::ops::filter::Predicate;
use crate::ops::json::write_escaped;
use crate::ops::parallel;
use crate::ops::sinks::write_normalized;
use crate::out::{Out, write_field};
pub use std::ffi::OsString;
use std::fs::{File, FileTimes, Metadata, OpenOptions};
use std::io::{Error, ErrorKind, Result};
use std::ops::Range;
pub use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::fs::FileExt;
use std::path::PathBuf;
use std::time::{Duration, UNIX_EPOCH};

/// A command line.
macro_rules! words {
    ($($word:expr),* $(,)?) => { [$(std::ffi::OsString::from(&*$word)),*] };
}
pub(super) use words;

/// What standard output and input do.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Stdio {
    Null,
    Capture,
    /// Every write fails for lack of space.
    Full,
    BrokenPipe,
    BrokenPipeStdin,
}

/// Which parallel readers there are.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Jobs {
    /// None, and files have no trusted stamp.
    StreamOnly,
    System,
    TooLarge,
    Oversized,
}

pub struct Fake {
    stdio: Stdio,
    jobs: Jobs,
    pub input: Vec<u8>,
    pub out: Vec<u8>,
    pub err: String,
    tty: bool,
    /// Where relative input paths start.
    pub root: Option<PathBuf>,
    /// Bytes of files that must not be read by position.
    pub forbidden: Option<Range<usize>>,
}

impl Fake {
    pub fn new(stdio: Stdio, jobs: Jobs) -> Fake {
        Fake {
            stdio,
            jobs,
            input: vec![],
            out: vec![],
            err: String::new(),
            tty: false,
            root: None,
            forbidden: None,
        }
    }

    pub fn feed(&mut self, input: impl AsRef<[u8]>) {
        self.input.extend_from_slice(input.as_ref());
    }

    pub fn set_tty(&mut self, tty: bool) {
        self.tty = tty;
    }

    pub fn stdout_text(&self) -> Res<String> {
        text(&self.out)
    }

    pub fn stderr_text(&self) -> Res<String> {
        Ok(self.err.clone())
    }
}

impl Host for Fake {
    fn read_in(&mut self, buf: &mut [u8]) -> Result<usize> {
        if self.stdio == Stdio::BrokenPipeStdin {
            return Err(ErrorKind::BrokenPipe.into());
        }
        let n = buf.len().min(self.input.len());
        buf[..n].copy_from_slice(&self.input[..n]);
        self.input.drain(..n);
        Ok(n)
    }

    fn write_out(&mut self, bytes: &[u8]) -> Result<()> {
        match self.stdio {
            Stdio::Full => return Err(Error::from_raw_os_error(libc::ENOSPC)),
            Stdio::BrokenPipe => return Err(ErrorKind::BrokenPipe.into()),
            Stdio::Capture => self.out.extend_from_slice(bytes),
            Stdio::Null | Stdio::BrokenPipeStdin => {}
        }
        Ok(())
    }

    fn write_err(&mut self, text: &str) {
        self.err += text;
        self.err.push('\n');
    }

    fn is_tty(&self) -> bool {
        self.tty
    }

    fn open(&self, path: &Path) -> Result<File> {
        File::open(disk_path(self, path))
    }

    fn read_at(&self, file: &File, buf: &mut [u8], at: usize) -> Result<usize> {
        let read = at..at + buf.len();
        if let Some(f) = &self.forbidden
            && read.start < f.end
            && f.start < read.end
        {
            return Err(ErrorKind::PermissionDenied.into());
        }
        file.read_at(buf, at as u64)
    }

    fn reduce(&mut self, file: &File, path: &Path, st: &mut StreamState) -> bool {
        self.jobs == Jobs::System && reduce_file(file, path, st)
    }

    fn index_rows(&self, job: &IndexJob) -> FoundRows {
        match self.jobs {
            Jobs::StreamOnly => FoundRows::Fallback,
            Jobs::System => parallel::index_rows(job),
            Jobs::TooLarge => FoundRows::TooLarge,
            Jobs::Oversized => FoundRows::Done {
                rows: MAX_CHECKPOINTS + 1,
                offsets: vec![],
            },
        }
    }

    fn stamp(&self, file: &File) -> Option<Stamp> {
        source_stamp(file).filter(|_| self.jobs == Jobs::System)
    }
}

// Command lines.

pub const TOOL: &str = "hcsv";
pub const VERSION_TRIPLE: &str = env!("CARGO_PKG_VERSION");

/// What a command line asks for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Act {
    Run(Command),
    Help,
    Version,
}

pub struct Parsed {
    pub action: Act,
    opts: Option<Box<Opts>>,
}

impl std::ops::Deref for Parsed {
    type Target = Opts;

    fn deref(&self) -> &Opts {
        self.opts.as_ref().expect("a command")
    }
}

impl std::ops::DerefMut for Parsed {
    fn deref_mut(&mut self) -> &mut Opts {
        self.opts.as_mut().expect("a command")
    }
}

pub fn parse_raw(args: &[OsString]) -> Res<Parsed> {
    let (action, opts) = match cli::parse(args)? {
        cli::Action::Help => (Act::Help, None),
        cli::Action::Version => (Act::Version, None),
        cli::Action::Run(o) => (Act::Run(o.command), Some(o)),
    };
    Ok(Parsed { action, opts })
}

pub fn parse_words(args: &[OsString]) -> Res<Parsed> {
    parse_raw(args)
}

pub fn parse_ok(args: &[OsString]) -> Option<Parsed> {
    parse_raw(args).ok()
}

pub fn usage_err(args: &[OsString]) -> Option<String> {
    match parse_raw(args) {
        Err(Fault::Usage(msg)) => Some(msg),
        _ => None,
    }
}

pub fn words_message(args: &[OsString]) -> String {
    usage_err(args).unwrap_or_default()
}

pub fn cmd_message(args: &[OsString]) -> String {
    words_message(args)
}

pub fn cmd_refused(args: &[OsString]) -> bool {
    !words_message(args).is_empty()
}

/// The delimiter that `-d s` gives, or 0.
pub fn delim_or(s: &str) -> u8 {
    parse_ok(&words!["count", "-d", s]).map_or(0, |o| o.dialect.delimiter)
}

pub fn exec_words(host: &mut Fake, args: &[OsString]) -> u8 {
    exec(host, args)
}

pub fn display(input: &Input) -> String {
    match input {
        Input::Implicit | Input::Stdin => "-".into(),
        Input::File(path) => crate::fault::shown(path),
    }
}

pub fn is_stdin(input: &Input) -> bool {
    !matches!(input, Input::File(_))
}

pub fn raw_arg(text: &str, tail: &[u8]) -> OsString {
    OsString::from_vec([text.as_bytes(), tail].concat())
}

pub fn bad_utf8(arg: usize, at: usize, byte: u8) -> String {
    format!("argument {arg} is not valid UTF-8 (byte {at}: 0x{byte:02x})")
}

/// Checks that a message blames the bytes of argument `arg`.
pub fn assert_bad_utf8_named(text: String, arg: usize) {
    let start = format!("argument {arg} is not valid UTF-8 (byte ");
    assert!(text.contains(&start), "{text}");
}

// Running commands on text.

pub fn stream_new(o: Parsed) -> StreamState {
    StreamState::new(*o.opts.expect("a command"))
}

pub fn run_stream_chunked(args: &[OsString], input: impl AsRef<[u8]>, size: usize) -> Res<String> {
    let mut host = Fake::new(Stdio::Capture, Jobs::StreamOnly);
    let mut st = stream_new(parse_raw(args)?);
    let mut done = false;
    for chunk in input.as_ref().chunks(size) {
        done = st.feed(&mut host, chunk)?;
        if done {
            break;
        }
    }
    if !done {
        st.end(&mut host)?;
    }
    st.finish(&mut host)?;
    host.stdout_text()
}

/// Reads standard input to its end.
pub fn run_stdin(host: &mut Fake, o: Parsed) -> Res<u8> {
    crate::start(host, *o.opts.expect("a command")).map(|()| 0)
}

pub fn run_stream_text(args: &[OsString], input: impl AsRef<[u8]>) -> Res<String> {
    let size = input.as_ref().len().max(1);
    run_stream_chunked(args, input, size)
}

// Columns, fields and predicates.

/// The spans of comma-separated names without quotes.
pub fn spans_of(text: impl AsRef<[u8]>) -> Vec<FieldSpan> {
    let text = text.as_ref();
    let mut spans = vec![];
    let mut at = 0;
    while at < text.len() {
        let stops = |b: &u8| matches!(b, b',' | b'\n' | b'\r');
        let stop = text[at..].iter().position(stops).map(|p| at + p);
        spans.push(FieldSpan::plain(at, stop.unwrap_or(text.len())));
        let Some(stop) = stop else { break };
        at = stop + 1;
    }
    spans
}

pub fn resolve_cols(
    spec: &str,
    data: &[u8],
    spans: &[FieldSpan],
    width: Option<usize>,
    named: bool,
    o: Options,
) -> Res<Vec<usize>> {
    let width = width.expect("a header");
    Header {
        data,
        spans,
        opts: &o,
        width,
        named,
    }
    .columns(spec)
}

pub fn resolve_col(
    spec: &str,
    data: &[u8],
    spans: &[FieldSpan],
    width: Option<usize>,
    named: bool,
    o: Options,
) -> Res<usize> {
    let width = width.expect("a header");
    Header {
        data,
        spans,
        opts: &o,
        width,
        named,
    }
    .column(spec)
}

/// The columns, or a column 999 in place of an error.
pub fn cols_or(spec: &str, data: &[u8], spans: &[FieldSpan], o: Options) -> Vec<usize> {
    resolve_cols(spec, data, spans, Some(spans.len()), true, o).unwrap_or(vec![999])
}

pub fn row_matches(
    data: &[u8],
    spans: &[FieldSpan],
    col: usize,
    o: Options,
    op: &str,
    value: &str,
) -> bool {
    let Ok(op) = Op::parse(op) else {
        return false;
    };
    let mut p = Predicate::new(op, value, o.quote);
    match spans.get(col) {
        None => p.matches_empty,
        Some(s) if s.quoting == Quoting::Escaped => p.matches_escaped(s.slice(data), &o),
        Some(s) => p.matches(s.slice(data)),
    }
}

/// Where the data starts for a reader that was told `o`, and the header fields.
pub fn read_header(o: &Opts, data: &[u8], spans: &mut Vec<FieldSpan>) -> Res<csv::Cursor> {
    let bom = if o.bom { csv::bom_len(data) } else { 0 };
    let mut cur = csv::Cursor::new(bom, 1);
    if o.headers {
        cur.next_row(data, &o.dialect, spans)?;
    }
    Ok(cur)
}

pub fn json_of(bytes: &[u8]) -> Option<String> {
    if crate::fault::bad_utf8(bytes).is_some() {
        return None;
    }
    let mut out = Out::default();
    out.push(b'"');
    write_escaped(&mut out, bytes);
    out.push(b'"');
    String::from_utf8(out.view().to_vec()).ok()
}

pub fn fmt_field(
    col: usize,
    field: &str,
    quoting: Quoting,
    input: Options,
    output: Options,
    comment: Option<u8>,
) -> Res<String> {
    let mut out = Out::new(comment);
    write_field(&mut out, col, field.as_bytes(), quoting, &input, &output);
    text(out.view())
}

pub fn fmt_norm_row(raw: &str, o: Options, comment: Option<u8>) -> Res<String> {
    let mut out = Out::new(comment);
    write_normalized(&mut out, raw.as_bytes(), &o);
    text(out.view())
}

// Bytes and files.

pub fn text(bytes: impl AsRef<[u8]>) -> Res<String> {
    Ok(String::from_utf8(bytes.as_ref().to_vec()).expect("UTF-8"))
}

pub fn push_str(b: &mut Vec<u8>, s: impl AsRef<[u8]>) {
    b.extend_from_slice(s.as_ref());
}

pub fn push_num(b: &mut Vec<u8>, n: usize) {
    push_str(b, n.to_string());
}

pub fn word_at(b: &[u8], at: usize) -> u64 {
    u64::from_le_bytes(b[at..at + 8].try_into().expect("8 bytes"))
}

pub fn put_word(b: &mut [u8], at: usize, v: u64) {
    b[at..at + 8].copy_from_slice(&v.to_le_bytes());
}

fn io<T>(res: Result<T>) -> Res<T> {
    res.map_err(crate::fault::io("<test>"))
}

/// A directory of its own for one test.
pub struct Dir(tempfile::TempDir);

impl std::fmt::Display for Dir {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0.path().to_str().expect("UTF-8"))
    }
}

pub fn fresh_dir(tag: &str) -> Res<Dir> {
    let prefix = format!("hcsv_{tag}_");
    io(tempfile::Builder::new().prefix(&prefix).tempdir()).map(Dir)
}

/// `path` as `host` would open it.
pub fn disk_path(host: &Fake, path: impl AsRef<Path>) -> PathBuf {
    let path = path.as_ref();
    host.root
        .as_ref()
        .map_or(path.into(), |root| root.join(path))
}

pub fn write_file(path: impl AsRef<Path>, bytes: impl AsRef<[u8]>) -> Res<()> {
    io(std::fs::write(path, bytes))
}

pub fn read_file(path: impl AsRef<Path>) -> Res<Vec<u8>> {
    io(std::fs::read(path))
}

pub fn stat(path: impl AsRef<Path>) -> Res<Metadata> {
    io(std::fs::metadata(path))
}

pub fn open_file(path: impl AsRef<Path>) -> Res<File> {
    let path = path.as_ref();
    io(OpenOptions::new().read(true).write(true).open(path))
}

pub fn exists(path: impl AsRef<Path>) -> Res<bool> {
    io(path.as_ref().try_exists())
}

pub fn create_dir(path: impl AsRef<Path>) -> Res<()> {
    io(std::fs::create_dir(path))
}

pub fn list(dir: &Dir) -> Res<Vec<PathBuf>> {
    let entries = io(std::fs::read_dir(dir.0.path()))?;
    entries.map(|e| Ok(io(e)?.path())).collect()
}

pub fn write_at(file: &File, bytes: &[u8], at: usize) -> Res<usize> {
    io(file.write_at(bytes, at as u64))
}

/// Makes a file ten seconds newer than `ctime`.
pub fn set_mtime_after(path: impl AsRef<Path>, ctime: u64) -> Res<()> {
    let at = UNIX_EPOCH + Duration::from_secs(ctime / 1_000_000_000 + 10);
    io(open_file(path)?.set_times(FileTimes::new().set_modified(at)))
}

pub fn decode_checked(
    raw: &[u8],
    o: &Opts,
    meta: (usize, u64),
    stamp: Stamp,
    hash: u64,
) -> Option<Index> {
    let (size, mtime) = meta;
    index::decode(
        raw,
        o,
        &Source {
            size,
            mtime,
            stamp,
            hash,
        },
    )
}

/// The size and the time of the last write.
pub fn size_and_time(meta: &Metadata) -> (usize, u64) {
    (meta.len() as usize, mtime(meta))
}

pub fn load_index(file: &File, path: &str, o: &Opts, stamp: Stamp) -> Option<Index> {
    index::load(file, Path::new(path), o, stamp)
}

/// Creates two files whose names differ only in how an ill-formed byte is shown.
pub fn seed_sibling(raw: &OsString, bytes: &[u8], other: &str, sibling: &[u8]) -> Res<()> {
    assert_ne!(raw.as_bytes(), other.as_bytes());
    write_file(raw, bytes)?;
    write_file(other, sibling)
}
