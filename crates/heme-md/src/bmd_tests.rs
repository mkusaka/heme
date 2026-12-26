//! Blood's `apps/bmd/bmd_tests.blood`, test by test, with its file system, standard streams and
//! fault probe.
use crate::app::{Failure, Job, Raw, chunk_end, exec, renderer};
use crate::cli::{self, Action, Args};
use crate::sys::{Fs, Kind, Stat, Stdio, SystemFs};
use heme_md::{Flavor, Options, to_ansi};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::io;
use std::os::unix::ffi::OsStringExt;
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// `std.sys.READ_SPARE`: the most one read returns.
const READ_SPARE: usize = 65_536;
const READ_CHUNK: usize = crate::app::READ_CHUNK;

fn os_error(code: i32) -> io::Error {
    io::Error::from_raw_os_error(code)
}

fn to_html_with(doc: &str, options: Options) -> String {
    heme_md::to_html(doc, options)
}

const DOCUMENT: Options = Options {
    flavor: Flavor::Document,
    unsafe_html: false,
    heading_ids: true,
};
const COMMON_MARK: Options = Options {
    flavor: Flavor::CommonMark,
    unsafe_html: false,
    heading_ids: false,
};

// ---- arguments ----

fn raw_arg(text: &str, tail: &[u8]) -> OsString {
    OsString::from_vec([text.as_bytes(), tail].concat())
}

fn encode_words(words: &[&str]) -> Vec<OsString> {
    words.iter().map(OsString::from).collect()
}

fn render_args(raw: Vec<OsString>) -> Args {
    match cli::parse(raw) {
        Ok(Action::Render(args)) => args,
        Ok(Action::Print(_)) => panic!("expected a render action"),
        Err(text) => panic!("{text}"),
    }
}

fn parse_words(words: &[&str]) -> Args {
    render_args(encode_words(words))
}

/// The diagnostic's kind. Heme's parser returns the finished text, so the kind is read off it.
#[derive(Debug, PartialEq)]
enum ParseError {
    UnexpectedArgument,
    UnknownFlag,
    InvalidValue { raw: String },
    MissingValue,
}

fn raw_error(raw: Vec<OsString>) -> ParseError {
    let text = cli::parse(raw).err().expect("an argument error");
    let line = text.lines().next().unwrap();
    if line.starts_with("error: a value is required for ") {
        ParseError::MissingValue
    } else if let Some(rest) = line.strip_prefix("error: invalid value '") {
        let end = rest.find("' for '--width <N>'").unwrap();
        ParseError::InvalidValue {
            raw: rest[..end].into(),
        }
    } else if line.starts_with("error: unexpected argument '") {
        if text.contains("\n  tip: ") {
            ParseError::UnknownFlag
        } else {
            ParseError::UnexpectedArgument
        }
    } else {
        panic!("{text}")
    }
}

fn parse_error(words: &[&str]) -> ParseError {
    raw_error(encode_words(words))
}

fn assert_invalid(words: &[&str]) {
    let e = parse_error(words);
    assert!(matches!(e, ParseError::InvalidValue { .. }), "{e:?}");
}

// ---- standard streams ----

#[derive(Default, PartialEq)]
enum Mode {
    #[default]
    Capture,
    /// Writes fail as if the reader had gone.
    BrokenPipe,
    /// Writes fail as if the disk were full.
    Full,
    /// Reads fail with EPIPE; writes vanish.
    StdinEpipe,
}

#[derive(Default)]
struct Capture {
    mode: Mode,
    stdin: Vec<u8>,
    at: usize,
    out: Vec<u8>,
    err: String,
}

impl Capture {
    fn failing(mode: Mode) -> Self {
        Capture {
            mode,
            ..Capture::default()
        }
    }

    fn feed(&mut self, bytes: impl AsRef<[u8]>) {
        self.stdin.extend_from_slice(bytes.as_ref());
    }

    fn stdin_left(&self) -> usize {
        self.stdin.len() - self.at
    }

    fn take_stdout(&mut self) -> String {
        String::from_utf8(std::mem::take(&mut self.out)).unwrap()
    }

    fn take_stderr(&mut self) -> String {
        std::mem::take(&mut self.err)
    }
}

impl Stdio for Capture {
    fn read_in(&mut self, into: &mut [u8]) -> io::Result<usize> {
        if self.mode == Mode::StdinEpipe {
            return Err(os_error(libc::EPIPE));
        }
        let n = into.len().min(self.stdin_left()).min(READ_SPARE);
        into[..n].copy_from_slice(&self.stdin[self.at..self.at + n]);
        self.at += n;
        Ok(n)
    }

    fn write_out(&mut self, bytes: &[u8]) -> io::Result<()> {
        match self.mode {
            Mode::Capture => self.out.extend_from_slice(bytes),
            Mode::BrokenPipe => return Err(os_error(libc::EPIPE)),
            Mode::Full => return Err(os_error(libc::ENOSPC)),
            Mode::StdinEpipe => {}
        }
        Ok(())
    }

    fn eprintln(&mut self, line: &str) {
        self.err.push_str(line);
        self.err.push('\n');
    }
}

// ---- file systems ----

type Bytes = Rc<RefCell<Vec<u8>>>;

enum Node {
    Dir,
    File(Bytes),
}

/// Counts calls and injects faults. A `fail_*_on` of `n` fails the `n`th call.
#[derive(Clone, Copy, Default)]
struct Probe {
    open_calls: u32,
    close_calls: u32,
    write_calls: u32,
    read_at_calls: u32,
    first_read_at_pos: Option<u64>,
    fail_open_on: u32,
    fail_write_on: u32,
    fail_read_at_on: u32,
    read_at_cap: usize,
    remove_calls: u32,
    spoof_stat: u8,
    corrupt_first_read_at: bool,
    eof_first_read_at: bool,
}

/// An in-memory file system.
struct MemFs {
    nodes: RefCell<BTreeMap<PathBuf, Node>>,
    probe: Rc<RefCell<Probe>>,
    tmp: PathBuf,
    /// Every path but the root is missing, and nothing can be created.
    read_only: bool,
}

struct MemFd {
    bytes: Option<Bytes>,
    at: RefCell<usize>,
    probe: Rc<RefCell<Probe>>,
}

impl Drop for MemFd {
    fn drop(&mut self) {
        self.probe.borrow_mut().close_calls += 1;
    }
}

impl MemFs {
    fn new(tmp: &str) -> Self {
        MemFs {
            nodes: RefCell::new(BTreeMap::from([("/".into(), Node::Dir)])),
            probe: Rc::default(),
            tmp: tmp.into(),
            read_only: false,
        }
    }

    /// `std.sys.Fs.Empty`.
    fn empty(tmp: &str) -> Self {
        MemFs {
            read_only: true,
            ..MemFs::new(tmp)
        }
    }

    fn reset(&self, probe: Probe) {
        *self.probe.borrow_mut() = probe;
    }

    fn snapshot(&self) -> Probe {
        *self.probe.borrow()
    }

    fn write(&self, path: &str, bytes: impl AsRef<[u8]>) {
        let bytes = Rc::new(RefCell::new(bytes.as_ref().to_vec()));
        self.insert(Path::new(path), Node::File(bytes)).unwrap();
    }

    fn read_text(&self, path: &str) -> String {
        match &self.nodes.borrow()[Path::new(path)] {
            Node::File(bytes) => String::from_utf8(bytes.borrow().clone()).unwrap(),
            Node::Dir => panic!("{path} is a directory"),
        }
    }

    fn list(&self, dir: &str) -> usize {
        let nodes = self.nodes.borrow();
        let inside = |p: &&PathBuf| p.parent() == Some(Path::new(dir));
        nodes.keys().filter(inside).count()
    }

    fn insert(&self, path: &Path, node: Node) -> io::Result<()> {
        let mut nodes = self.nodes.borrow_mut();
        if self.read_only {
            return Err(os_error(libc::EACCES));
        }
        match nodes.get(path.parent().unwrap()) {
            None => return Err(os_error(libc::ENOENT)),
            Some(Node::File(_)) => return Err(os_error(libc::ENOTDIR)),
            Some(Node::Dir) => {}
        }
        if nodes.contains_key(path) {
            return Err(os_error(libc::EEXIST));
        }
        nodes.insert(path.into(), node);
        Ok(())
    }

    fn on_open(&self) -> io::Result<()> {
        let mut probe = self.probe.borrow_mut();
        probe.open_calls += 1;
        if probe.open_calls == probe.fail_open_on {
            return Err(os_error(libc::EACCES));
        }
        Ok(())
    }

    fn fd(&self, bytes: Option<Bytes>) -> MemFd {
        MemFd {
            bytes,
            at: RefCell::new(0),
            probe: self.probe.clone(),
        }
    }

    fn remove(&self, path: &Path) -> io::Result<()> {
        self.probe.borrow_mut().remove_calls += 1;
        let gone = self.nodes.borrow_mut().remove(path);
        gone.map(drop).ok_or_else(|| os_error(libc::ENOENT))
    }
}

impl Fs for MemFs {
    type Fd = MemFd;

    fn open(&self, path: &Path) -> io::Result<MemFd> {
        self.on_open()?;
        match self.nodes.borrow().get(path) {
            None => Err(os_error(libc::ENOENT)),
            Some(Node::Dir) => Ok(self.fd(None)),
            Some(Node::File(bytes)) => Ok(self.fd(Some(bytes.clone()))),
        }
    }

    fn create_new(&self, path: &Path) -> io::Result<MemFd> {
        self.on_open()?;
        let bytes = Bytes::default();
        self.insert(path, Node::File(bytes.clone()))?;
        Ok(self.fd(Some(bytes)))
    }

    fn stat(&self, fd: &MemFd) -> io::Result<Stat> {
        let mut st = match &fd.bytes {
            None => Stat {
                kind: Kind::Dir,
                len: 0,
            },
            Some(bytes) => Stat {
                kind: Kind::File,
                len: bytes.borrow().len() as u64,
            },
        };
        match self.probe.borrow().spoof_stat {
            0 => {}
            1 => st.len = 7,
            _ => st.kind = Kind::Other,
        }
        Ok(st)
    }

    fn read(&self, fd: &MemFd, into: &mut [u8]) -> io::Result<usize> {
        let mut at = fd.at.borrow_mut();
        let bytes = fd.bytes.as_ref().unwrap().borrow();
        let n = into.len().min(bytes.len() - *at);
        into[..n].copy_from_slice(&bytes[*at..*at + n]);
        *at += n;
        Ok(n)
    }

    fn read_at(&self, fd: &MemFd, at: u64, into: &mut [u8]) -> io::Result<usize> {
        let mut probe = self.probe.borrow_mut();
        probe.read_at_calls += 1;
        probe.first_read_at_pos.get_or_insert(at);
        if probe.read_at_calls == probe.fail_read_at_on {
            return Err(os_error(libc::EIO));
        }
        let first = probe.read_at_calls == 1;
        if first && probe.eof_first_read_at {
            return Ok(0);
        }
        let take = match probe.read_at_cap {
            0 => into.len(),
            cap => cap.min(into.len()),
        };
        let bytes = fd.bytes.as_ref().unwrap().borrow();
        let rest = &bytes[bytes.len().min(at as usize)..];
        let n = take.min(rest.len());
        into[..n].copy_from_slice(&rest[..n]);
        if first && probe.corrupt_first_read_at && n > 0 {
            into[0] = 0xff;
        }
        Ok(n)
    }

    fn write_all(&self, fd: &MemFd, bytes: &[u8]) -> io::Result<()> {
        let mut probe = self.probe.borrow_mut();
        probe.write_calls += 1;
        if probe.write_calls == probe.fail_write_on {
            return Err(os_error(libc::ENOSPC));
        }
        let file = fd.bytes.as_ref().unwrap();
        file.borrow_mut().extend_from_slice(bytes);
        Ok(())
    }

    fn create_dir(&self, path: &Path) -> io::Result<()> {
        self.insert(path, Node::Dir)
    }

    fn remove_file(&self, path: &Path) -> io::Result<()> {
        self.remove(path)
    }

    fn remove_dir(&self, path: &Path) -> io::Result<()> {
        self.remove(path)
    }

    fn temp_dir(&self) -> PathBuf {
        self.tmp.clone()
    }

    fn temp_seed(&self) -> (u32, u64) {
        (0, 0)
    }
}

fn exec_words(words: &[&str], fs: &impl Fs, io: &mut Capture) -> u8 {
    exec(encode_words(words), fs, io)
}

// ---- tests ----

#[test]
fn bmd_defaults_to_ansi_at_width_80_reading_stdin() {
    let a = parse_words(&[]);
    assert!(!a.html);
    assert!(a.flavor == Flavor::Document);
    assert_eq!(a.width, 80);
    assert!(!a.unsafe_html);
    assert_eq!(a.file, None);
}

#[test]
fn the_last_output_and_dialect_flags_win_independently() {
    let a = parse_words(&[
        "--ansi",
        "--html",
        "--unsafe-html",
        "--width",
        "60",
        "doc.md",
    ]);
    assert!(a.html);
    assert!(a.unsafe_html);
    assert_eq!(a.width, 60);
    assert_eq!(a.file.as_deref(), Some(OsStr::new("doc.md")));
    let b = parse_words(&["--html", "--ansi", "--commonmark", "--gfm"]);
    assert!(!b.html);
    assert!(b.flavor == Flavor::Gfm);
    let c = parse_words(&["--gfm", "--commonmark"]);
    assert!(c.flavor == Flavor::CommonMark);
    assert!(c.html);
    assert!(!c.unsafe_html);
}

#[test]
fn a_bare_dash_reads_stdin_and_double_dash_makes_every_file_literal() {
    assert_eq!(parse_words(&["-"]).file, None);
    for name in ["-", "-notes.md", "-h", "-V", "--width=10"] {
        let a = parse_words(&["--", name]);
        assert_eq!(a.file.as_deref(), Some(OsStr::new(name)));
        assert_eq!(a.width, 80);
    }
    assert_eq!(
        parse_error(&["-", "other.md"]),
        ParseError::UnexpectedArgument
    );
    assert_eq!(
        parse_error(&["other.md", "-"]),
        ParseError::UnexpectedArgument
    );
    assert_eq!(parse_error(&["--bogus"]), ParseError::UnknownFlag);
}

#[test]
fn every_width_must_be_a_positive_decimal_and_the_last_wins() {
    assert_eq!(parse_words(&["--width", "10", "--width=20"]).width, 20);
    assert_eq!(parse_words(&["--width=20", "--width", "010"]).width, 10);
    let max = parse_words(&["--width", "18446744073709551615"]).width;
    assert_eq!(max, usize::MAX);
    assert_invalid(&["--width", "0"]);
    assert_invalid(&["--width", "0", "--width=20"]);
    assert_invalid(&["--width", "20", "--width=0"]);
    assert_invalid(&["--width", "-"]);
    assert_invalid(&["--width", "nope"]);
    assert_invalid(&["--width="]);
    assert_invalid(&["--width=12px"]);
    assert_invalid(&["--width=+10"]);
    assert_invalid(&["--width=18446744073709551616"]);
    assert_eq!(parse_error(&["--width"]), ParseError::MissingValue);
    assert_eq!(
        parse_error(&["--width=20", "--width"]),
        ParseError::MissingValue
    );
}

#[test]
fn help_version_and_completions_print_their_own_pages_before_width_validation() {
    let (fs, mut io) = (MemFs::empty("/tmp"), Capture::default());
    io.feed("unread");
    assert_eq!(exec_words(&["--help", "--width", "0"], &fs, &mut io), 0);
    let help = io.take_stdout();
    assert!(help.contains("--width"));
    assert!(help.contains("--commonmark"));
    assert!(help.contains("--unsafe-html"));
    assert_eq!(exec_words(&["--version", "--width", "0"], &fs, &mut io), 0);
    let version = concat!("hmd ", env!("CARGO_PKG_VERSION"), "\n");
    assert_eq!(io.take_stdout(), version);
    assert_eq!(exec_words(&["--completions", "bash"], &fs, &mut io), 0);
    let script = io.take_stdout();
    assert!(script.starts_with("# bash completion for hmd"));
    assert!(script.contains("--width"));
    assert_eq!(io.stdin_left(), 6);
    assert_eq!(
        parse_error(&["--version", "--width"]),
        ParseError::MissingValue
    );
}

#[test]
fn parse_raw_words_keeps_non_utf_8_paths_and_diagnoses_non_utf_8_widths() {
    let invalid = raw_arg("", &[0xff]);
    let e = raw_error(vec!["--width".into(), invalid, "--width=20".into()]);
    assert_eq!(
        e,
        ParseError::InvalidValue {
            raw: "\\xff".into()
        }
    );
    let e = raw_error(vec![raw_arg("--width=12", &[0xff])]);
    assert_eq!(
        e,
        ParseError::InvalidValue {
            raw: "12\\xff".into()
        }
    );
    let file = raw_arg("x", b"\xff.md");
    let a = render_args(vec!["--width".into(), "120".into(), file.clone()]);
    assert_eq!(a.width, 120);
    assert_eq!(a.file, Some(file));
    let dash = raw_arg("-", &[0xfe]);
    let literal = render_args(vec!["--".into(), dash.clone()]);
    assert_eq!(literal.file, Some(dash));

    let (fs, mut io) = (MemFs::empty("/tmp"), Capture::default());
    assert_eq!(exec(vec![raw_arg("--", &[0xff])], &fs, &mut io), 2);
    let msg = io.take_stderr();
    assert!(msg.contains("argument 1 is not valid UTF-8"));
    assert!(!msg.contains('\u{fffd}'));
    let words = vec!["--width".into(), raw_arg("", &[0xff])];
    assert_eq!(exec(words, &fs, &mut io), 2);
    let msg = io.take_stderr();
    assert!(msg.contains("--width"));
    assert!(msg.contains("\\xff"));
    assert!(!msg.contains('\u{fffd}'));
}

/// Like the original, only on Linux: APFS refuses names that are not UTF-8.
#[cfg(target_os = "linux")]
#[test]
fn non_utf_8_files_never_alias_a_replacement_character_sibling() {
    let td = tempfile::tempdir().unwrap();
    let dir = td.path().to_str().unwrap();
    let mut io = Capture::default();
    let file = raw_arg(&format!("{dir}/input-"), &[0xff]);
    let doc = "# Raw heading\n\nA paragraph that wraps well beyond twenty cells.\n";
    std::fs::write(&file, doc).unwrap();
    std::fs::write(format!("{dir}/input-\u{fffd}"), "decoy\n").unwrap();
    let words = vec![
        "--width=40".into(),
        "--width".into(),
        "20".into(),
        file.clone(),
    ];
    assert_eq!(exec(words, &SystemFs, &mut io), 0);
    assert_eq!(io.take_stdout(), to_ansi(doc, 20, Flavor::Document));
    std::fs::remove_file(&file).unwrap();
    assert_eq!(exec(vec!["--html".into(), file], &SystemFs, &mut io), 2);
    assert_eq!(io.take_stdout(), "");
    assert!(io.take_stderr().contains("input-\\xff"));
}

#[test]
fn exec_words_exits_0_on_valid_files_stdin_help_version_epipe_and_2_on_missing_file_bad_utf_8_or_disk_full()
 {
    let td = tempfile::tempdir().unwrap();
    let root = td.path().to_str().unwrap();
    let doc = format!("{root}/-note.md");
    std::fs::write(&doc, "# Hello\n").unwrap();
    let missing = format!("{root}/missing.md");
    for (words, code) in [
        (&["-h"][..], 0),
        (&["--help"], 0),
        (&["-V"], 0),
        (&["--version"], 0),
        (&["--html", "-"], 0),
        (&["--html", "--", &doc], 0),
        (&[&missing], 2),
        (&[""], 2),
        (&["--width", "0"], 2),
        (&["--bogus"], 2),
    ] {
        let got = exec_words(words, &SystemFs, &mut Capture::default());
        assert_eq!(got, code, "{words:?}");
    }
    let fs = MemFs::empty("/tmp");
    let mut io = Capture::default();
    io.feed([0xff]);
    assert_eq!(exec_words(&["-"], &fs, &mut io), 2);
    let mut io = Capture::failing(Mode::StdinEpipe);
    assert_eq!(exec_words(&["-"], &fs, &mut io), 2);
    let mut io = Capture::failing(Mode::BrokenPipe);
    assert_eq!(exec_words(&["-h"], &fs, &mut io), 0);
    assert_eq!(exec_words(&["-V"], &fs, &mut io), 0);
    assert_eq!(exec_words(&["--html", "-"], &fs, &mut io), 0);
    let mut io = Capture::failing(Mode::Full);
    assert_eq!(exec_words(&["-V"], &fs, &mut io), 2);
}

#[test]
fn chunk_end_delegates_to_utf8_safe_prefix_len_across_valid_and_invalid_tails() {
    assert_eq!(chunk_end(&[], 0), 0);
    assert_eq!(chunk_end(&[], 1), 0);
    assert_eq!(chunk_end(b"ab", 2), 2);
    // Complete 2-, 3-, and 4-byte scalars.
    assert_eq!(chunk_end(&[0xc3, 0xa9], 2), 2);
    assert_eq!(chunk_end(&[0xe2, 0x9c, 0x93], 3), 3);
    assert_eq!(chunk_end(&[0xf0, 0x9f, 0x8c, 0xbf], 4), 4);
    // Incomplete valid prefixes held back while bytes_read > 0, flushed at EOF.
    assert_eq!(chunk_end(&[b'a', 0xc3], 1), 1);
    assert_eq!(chunk_end(&[b'a', 0xc3], 0), 2);
    assert_eq!(chunk_end(&[0xe2, 0x9c], 2), 0);
    assert_eq!(chunk_end(&[0xe2, 0x9c], 0), 2);
    assert_eq!(chunk_end(&[b'x', 0xf0], 1), 1);
    assert_eq!(chunk_end(&[b'x', 0xf0, 0x9f], 1), 1);
    assert_eq!(chunk_end(&[b'x', 0xf0, 0x9f, 0x8c], 1), 1);
    assert_eq!(chunk_end(&[b'x', 0xf0, 0x9f, 0x8c], 0), 4);
    // Invalid leads, lone continuations, overlongs, surrogates, and > U+10FFFF release immediately.
    assert_eq!(chunk_end(&[0x80], 1), 1);
    assert_eq!(chunk_end(&[0xc0], 1), 1);
    assert_eq!(chunk_end(&[0xc1], 1), 1);
    assert_eq!(chunk_end(&[0xf5], 1), 1);
    assert_eq!(chunk_end(&[0xff], 1), 1);
    assert_eq!(chunk_end(&[0xe0, 0x9f], 2), 2);
    assert_eq!(chunk_end(&[0xed, 0xa0], 2), 2);
    assert_eq!(chunk_end(&[0xf4, 0x90], 2), 2);
}

fn render_chunked(doc: &str, words: &[&str]) -> Result<String, Failure> {
    let mut io = Capture::default();
    let mut job = Job {
        fs: &MemFs::empty("/tmp"),
        io: &mut io,
        renderer: renderer(&parse_words(words)),
        raw: Raw::new(),
        out: vec![],
    };
    for piece in doc.as_bytes().chunks(16) {
        job.raw
            .fill(|buf| {
                buf[..piece.len()].copy_from_slice(piece);
                Ok(piece.len())
            })
            .unwrap();
        let accepted = chunk_end(job.raw.view(), piece.len());
        job.accept_chunk(accepted)?;
    }
    let last = chunk_end(job.raw.view(), 0);
    job.accept_chunk(last)?;
    job.finish()?;
    Ok(io.take_stdout())
}

#[test]
fn stdout_receives_complete_blocks_before_a_later_malformed_stdin_chunk() {
    let (fs, mut io) = (MemFs::empty("/tmp"), Capture::default());
    let start = "# Ready\n\n";
    io.feed(start);
    io.feed("\n".repeat(READ_SPARE - start.len()));
    io.feed([0xff]);
    assert_eq!(exec_words(&["--html"], &fs, &mut io), 2);
    assert_eq!(io.take_stdout(), "<h1 id=\"ready\">Ready</h1>\n");
    assert!(io.take_stderr().contains("not UTF-8"));
}

#[test]
fn streamed_bytes_match_whole_document_md_rendering_across_tricky_block_boundaries() {
    let cases = [
        "# Title\n\nParagraph with **bold** and `code`.\n\n## Two\n\n- a\n- b\n\n- loose 1\n\n- loose 2\n\n> quote\n\n>\n\n# After empty quote\n\n| A | B |\n| --- | ---: |\n| 1 | 2 |\n\n```rust\n# not a heading\n\nlet x = 1\n```\n\n~~~\n\n# also not a heading\n~~~\n\n````\n```\n\n# inside 4-tick\n````\n\nSetext\n======\n\n---\n\n<b>raw</b> & caf\u{e9}\n",
        "123456789012345🌿 split scalar and unterminated tail",
        "# CRLF\r\n\r\nBody one.\r\n\r\n```\r\n# fenced\r\n\r\nline\r\n```\r\n\r\n# Tail\r\n",
        "# Lone CR\r\rParagraph\r\r# End\r",
        "- item\n  ```\n  indented unclosed\n\n```\n# inside top fence\n```\n\n# After\n",
        "```info`tick\nnot a fence\n\n# Real heading\n",
        "   \n\n# Only after blanks\n\n   \n",
        "1. first\n\n2. second\n\nParagraph after ordered list.\n",
        "# Dup\n\nParagraph one spanning past sixteen bytes.\n\n# Dup\n\n# Dup 1\n\n# Dup\n",
    ];
    let trusted = Options {
        unsafe_html: true,
        ..DOCUMENT
    };
    for doc in cases {
        let html = render_chunked(doc, &["--html"]).unwrap();
        assert_eq!(html, to_html_with(doc, DOCUMENT));
        let html = render_chunked(doc, &["--html", "--unsafe-html"]).unwrap();
        assert_eq!(html, to_html_with(doc, trusted));
        let ansi = render_chunked(doc, &["--width=40"]).unwrap();
        assert_eq!(ansi, to_ansi(doc, 40, Flavor::Document));
    }
}

#[test]
fn commonmark_escapes_raw_html_and_leaves_gfm_strikethrough_literal() {
    let (fs, mut io) = (MemFs::empty("/tmp"), Capture::default());
    io.feed("# One\n\n~~Hi~~\n\n<script>alert(1)</script>\n");
    assert_eq!(exec_words(&["--commonmark"], &fs, &mut io), 0);
    assert_eq!(
        io.take_stdout(),
        "<h1>One</h1>\n<p>~~Hi~~</p>\n<p>&lt;script&gt;alert(1)&lt;/script&gt;</p>\n"
    );
}

#[test]
fn file_rendering_and_directory_missing_and_bad_utf_8_errors_route_through_memfs() {
    let (fs, mut io) = (MemFs::new("/tmp"), Capture::default());
    fs.create_dir(Path::new("/docs")).unwrap();
    fs.write("/docs/hi.md", "# Caf\u{e9} 🌿\n");
    fs.write("/docs/bad.md", b"\xff\n");

    assert_eq!(exec_words(&["--html", "/docs/hi.md"], &fs, &mut io), 0);
    assert_eq!(io.take_stdout(), to_html_with("# Caf\u{e9} 🌿\n", DOCUMENT));

    io.take_stderr();
    assert_eq!(exec_words(&["/docs/missing.md"], &fs, &mut io), 2);
    let miss = io.take_stderr();
    assert!(miss.contains("hmd:") && miss.contains("/docs/missing.md"));

    assert_eq!(exec_words(&["/docs"], &fs, &mut io), 2);
    let is_dir = io.take_stderr();
    assert!(is_dir.contains("hmd:") && is_dir.contains("/docs"));

    assert_eq!(exec_words(&["/docs/bad.md"], &fs, &mut io), 2);
    assert!(io.take_stderr().contains("not UTF-8"));
}

#[test]
fn file_replay_resolves_late_definitions_across_a_split_utf_8_scalar() {
    let td = tempfile::tempdir().unwrap();
    let path = td.path().join("replay.md");
    let mut io = Capture::default();
    // Cross the deferral threshold before the split scalar, so the
    // bookmark starts at a nonzero byte offset with one byte held back.
    let rules = "---\n".repeat(2048);
    let prefix = format!("[a]\n\n{rules}");
    let padding = "x".repeat(READ_CHUNK - prefix.len() - 1);
    std::fs::write(&path, format!("{prefix}{padding}🌿\r\n\r\n[a]: /path\r\n")).unwrap();
    let words = vec!["--commonmark".into(), path.into()];
    assert_eq!(exec(words, &SystemFs, &mut io), 0);
    let html = "<hr />\n".repeat(2048);
    assert_eq!(
        io.take_stdout(),
        format!("<p><a href=\"/path\">a</a></p>\n{html}<p>{padding}🌿</p>\n")
    );
}

fn deferred_gfm_doc() -> String {
    let start = "# Ready\n\n| [early] | right |\n| --- | ---: |\n| ü | ✓ |\n\n";
    let rules = "---\n".repeat(20000);
    format!("{start}{rules}\n[early]: /last")
}

/// An in-memory file system whose scratch directory `/scratch` exists.
fn scratch_fs() -> MemFs {
    let fs = MemFs::new("/scratch");
    fs.create_dir(Path::new("/scratch")).unwrap();
    fs
}

#[test]
fn stdin_replay_includes_a_pending_table_and_the_final_unterminated_definition() {
    let (fs, mut io) = (scratch_fs(), Capture::default());
    let doc = deferred_gfm_doc();
    io.feed(&doc);
    assert_eq!(exec_words(&["--gfm", "-"], &fs, &mut io), 0);
    let rendered = io.take_stdout();
    assert!(rendered.contains("<th><a href=\"/last\">early</a></th>"));
    assert_eq!(rendered, to_html_with(&doc, Options::gfm()));
    assert_eq!(fs.list("/scratch"), 0);
}

#[test]
fn stdin_spool_creation_failure_exits_2_with_an_error_instead_of_swallowing_it() {
    let doc = deferred_gfm_doc();
    // A read-only file system rejects spool directory creation.
    let mut io = Capture::default();
    io.feed(&doc);
    let fs = MemFs::empty("/tmp");
    assert_eq!(exec_words(&["--gfm", "-"], &fs, &mut io), 2);
    let err = io.take_stderr();
    assert!(err.contains("hmd:") && err.contains("/tmp"));
    // Missing TMPDIR fails with ENOENT naming the temp path.
    let mut io = Capture::default();
    io.feed(&doc);
    let fs = MemFs::new("/no-such-tmp");
    assert_eq!(exec_words(&["--gfm", "-"], &fs, &mut io), 2);
    let err = io.take_stderr();
    assert!(err.contains("hmd:") && err.contains("/no-such-tmp"));
    // Regular file at TMPDIR fails with ENOTDIR naming the temp path.
    let mut io = Capture::default();
    io.feed(&doc);
    let fs = MemFs::new("/not-a-dir");
    fs.write("/not-a-dir", "x");
    assert_eq!(exec_words(&["--gfm", "-"], &fs, &mut io), 2);
    let err = io.take_stderr();
    assert!(err.contains("hmd:") && err.contains("/not-a-dir"));
}

#[test]
fn stdin_spool_retries_an_existing_collision_and_cleans_up_its_temp_directory() {
    let (fs, mut io) = (scratch_fs(), Capture::default());
    // The first name `Spool::open` tries for process 0 and seed 0.
    let taken = "/scratch/hmd-0-0";
    fs.write(taken, "sentinel");
    let doc = deferred_gfm_doc();
    io.feed(&doc);
    assert_eq!(exec_words(&["--gfm", "-"], &fs, &mut io), 0);
    assert_eq!(io.take_stdout(), to_html_with(&doc, Options::gfm()));
    assert_eq!(fs.list("/scratch"), 1);
    assert_eq!(fs.read_text(taken), "sentinel");

    // Place a 4-byte scalar across every READ_SPARE boundary so the handoff from the pipe to the
    // spool occurs with 1 byte held back in raw.
    let mut split_doc = String::from("[k]\n\n");
    for _ in 0..8 {
        while split_doc.len() % READ_SPARE + 8 < READ_SPARE {
            split_doc.push_str("---\n");
        }
        let pad = READ_SPARE - split_doc.len() % READ_SPARE - 1;
        split_doc.push_str(&"x".repeat(pad));
        split_doc.push_str("🌿\n\n");
    }
    split_doc.push_str("[k]: /split\n");
    io.feed(&split_doc);
    assert_eq!(exec_words(&["--commonmark", "-"], &fs, &mut io), 0);
    assert_eq!(io.take_stdout(), to_html_with(&split_doc, COMMON_MARK));
    assert_eq!(fs.list("/scratch"), 1);
}

#[test]
fn stdin_spool_opens_one_fd_replays_via_read_at_from_0_across_split_utf_8_and_cleans_up_on_faults()
{
    let fs = scratch_fs();
    let rules = "---\n".repeat(18000);
    let tail = "a🌿b\n\n".repeat(200);
    let doc = format!("[k]\n\n{rules}{tail}[k]: /ok\n");

    // Cap read_at to 1009 bytes so replay splits 4-byte scalars across chunks.
    let mut io = Capture::default();
    fs.reset(Probe {
        read_at_cap: 1009,
        ..Probe::default()
    });
    io.feed(&doc);
    assert_eq!(exec_words(&["--commonmark", "-"], &fs, &mut io), 0);
    let snap = fs.snapshot();
    assert_eq!(snap.open_calls, 1);
    assert_eq!(snap.close_calls, 1);
    assert!(snap.read_at_calls > 1);
    assert_eq!(snap.first_read_at_pos, Some(0));
    assert_eq!(io.take_stdout(), to_html_with(&doc, COMMON_MARK));
    assert_eq!(fs.list("/scratch"), 0);

    // Open failure removes the freshly created temp directory.
    let mut io = Capture::default();
    fs.reset(Probe {
        fail_open_on: 1,
        ..Probe::default()
    });
    io.feed(&doc);
    assert_eq!(exec_words(&["--commonmark", "-"], &fs, &mut io), 2);
    assert!(io.take_stderr().contains("/scratch"));
    assert_eq!(fs.list("/scratch"), 0);

    // Write failure propagates an error naming the spool file and removes it.
    let mut io = Capture::default();
    fs.reset(Probe {
        fail_write_on: 1,
        ..Probe::default()
    });
    io.feed(&doc);
    assert_eq!(exec_words(&["--commonmark", "-"], &fs, &mut io), 2);
    assert!(io.take_stderr().contains("spool"));
    assert_eq!(fs.list("/scratch"), 0);

    // Replay read_at failure propagates an error naming the spool file and removes it.
    let mut io = Capture::default();
    fs.reset(Probe {
        fail_read_at_on: 1,
        ..Probe::default()
    });
    io.feed(&doc);
    assert_eq!(exec_words(&["--commonmark", "-"], &fs, &mut io), 2);
    assert!(io.take_stderr().contains("spool"));
    assert_eq!(fs.list("/scratch"), 0);

    // Unexpected stat (non-zero size or non-regular kind) closes the fd without unlinking.
    for spoof_stat in [1, 2] {
        let (fs, mut io) = (scratch_fs(), Capture::default());
        fs.reset(Probe {
            spoof_stat,
            ..Probe::default()
        });
        io.feed(deferred_gfm_doc());
        assert_eq!(exec_words(&["--gfm", "-"], &fs, &mut io), 2);
        let snap = fs.snapshot();
        assert_eq!(snap.open_calls, 1);
        assert_eq!(snap.close_calls, 1);
        assert_eq!(snap.remove_calls, 0);
        assert!(io.take_stderr().contains("spool"));
    }
}

#[test]
fn private_spool_replay_skips_utf_8_re_validation_while_regular_file_replay_validates() {
    let fs = scratch_fs();
    let doc = deferred_gfm_doc();
    fs.write("/big.md", &doc);

    // Invalid UTF-8 arriving during the spool indexing pass is still rejected.
    let mut io = Capture::default();
    fs.reset(Probe::default());
    io.feed(&doc);
    io.feed([0xff]);
    assert_eq!(exec_words(&["--gfm", "-"], &fs, &mut io), 2);
    assert!(io.take_stderr().contains("not UTF-8"));
    assert_eq!(fs.list("/scratch"), 0);

    // Private spool replay skips UTF-8 re-validation.
    let mut io = Capture::default();
    fs.reset(Probe {
        corrupt_first_read_at: true,
        ..Probe::default()
    });
    io.feed(&doc);
    assert_eq!(exec_words(&["--gfm", "-"], &fs, &mut io), 0);
    assert_eq!(io.take_stderr(), "");
    assert!(fs.snapshot().read_at_calls >= 1);

    // Regular-file replay succeeds when unchanged and opens the file once.
    let mut io = Capture::default();
    fs.reset(Probe::default());
    assert_eq!(exec_words(&["--gfm", "/big.md"], &fs, &mut io), 0);
    let snap = fs.snapshot();
    assert_eq!(snap.open_calls, 1);
    assert_eq!(snap.close_calls, 1);
    assert!(snap.read_at_calls >= 1);
    assert!(snap.first_read_at_pos.is_some_and(|p| p > 0));
    assert_eq!(io.take_stdout(), to_html_with(&doc, Options::gfm()));

    // Regular-file replay validates UTF-8, rejecting mid-replay corruption.
    let mut io = Capture::default();
    fs.reset(Probe {
        corrupt_first_read_at: true,
        ..Probe::default()
    });
    assert_eq!(exec_words(&["--gfm", "/big.md"], &fs, &mut io), 2);
    let snap = fs.snapshot();
    assert_eq!(snap.open_calls, 1);
    assert_eq!(snap.close_calls, 1);
    assert_eq!(snap.read_at_calls, 1);
    assert!(snap.first_read_at_pos.is_some_and(|p| p > 0));
    assert!(io.take_stderr().contains("not UTF-8"));
}

#[test]
fn regular_file_replay_rejects_early_eof_on_a_truncated_file() {
    let (fs, mut io) = (scratch_fs(), Capture::default());
    fs.write("/big.md", deferred_gfm_doc());
    fs.reset(Probe {
        eof_first_read_at: true,
        ..Probe::default()
    });
    assert_eq!(exec_words(&["--gfm", "/big.md"], &fs, &mut io), 2);
    let snap = fs.snapshot();
    assert_eq!(snap.open_calls, 1);
    assert_eq!(snap.close_calls, 1);
    assert_eq!(snap.read_at_calls, 1);
    assert!(snap.first_read_at_pos.is_some_and(|p| p > 0));
    let err = io.take_stderr();
    assert!(
        err.contains("hmd:") && err.contains("/big.md") && err.contains("Unexpected end of file")
    );
}
