//! The helpers of `test_support_tests.blood` and of the other test files, on top of the port.
use heme_jq::ast::Program;
use heme_jq::cli::{self, Bad, Cli};
use heme_jq::eval::{Exc, Run};
use heme_jq::fast::plan::{ArrayPlan, Direct, FastPlan};
use heme_jq::fast::scan::{Dup, Span, skip_ws};
use heme_jq::fast::stream::Scratch;
use heme_jq::fast::{Hit, Step};
use heme_jq::input::{Feed, Source, Stop};
pub use heme_jq::json::Mode;
use heme_jq::json::{self, Decline, Keys};
pub use heme_jq::ops::Op;
use heme_jq::parse::{Libs, compile};
use heme_jq::stack::{DEFAULT_STACK_BYTES, WANTED_STACK_BYTES, call_depth_cap};
use heme_jq::stream::{Cursor, Output, Session};
pub use heme_jq::value::Value;
pub use heme_jq::write::{Format, Style};
use std::ffi::OsString;
use std::io::Write;
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};

/// What went wrong, as Blood classifies it. `Usage` also means that nothing did.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Usage,
    Compile,
    Runtime,
    Parse,
    Io,
    Output,
    Halt,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Fault {
    pub kind: Kind,
    pub msg: String,
    pub path: String,
}

impl Fault {
    fn new(kind: Kind, msg: impl Into<String>) -> Fault {
        Fault {
            kind,
            msg: msg.into(),
            path: String::new(),
        }
    }
    pub fn code(&self) -> i32 {
        match self.kind {
            Kind::Usage | Kind::Io | Kind::Output => 2,
            Kind::Compile => 3,
            Kind::Runtime | Kind::Parse => 5,
            Kind::Halt => self.msg.parse().map_or(0, |n: i64| n.clamp(0, 255) as i32),
        }
    }
}

impl From<Exc> for Fault {
    fn from(e: Exc) -> Fault {
        match e {
            Exc::Err(v) => Fault::new(Kind::Runtime, v.text().to_string()),
            Exc::Halt(n) => Fault::new(Kind::Halt, n.to_string()),
            Exc::Output(m) => Fault::new(Kind::Output, m),
            Exc::Passing(..) | Exc::Cut(_) => panic!("an internal signal escaped"),
        }
    }
}

impl From<Stop> for Fault {
    fn from(s: Stop) -> Fault {
        match s {
            Stop::Parse(m) => Fault::new(Kind::Parse, m),
            Stop::Io(e) => Fault::new(Kind::Io, e.to_string()),
            Stop::Exc(e) => e.into(),
        }
    }
}

impl From<std::io::Error> for Fault {
    fn from(e: std::io::Error) -> Fault {
        Fault::new(Kind::Io, e.to_string())
    }
}

/// Runs a test on a stack as large as the program's own.
/// The call cap of an 8 MiB stack, which the original tests run with.
fn cap() -> usize {
    call_depth_cap(DEFAULT_STACK_BYTES)
}

pub fn big(f: impl FnOnce() -> Result<(), Fault> + Send + 'static) {
    static UTC: std::sync::Once = std::sync::Once::new();
    // SAFETY: `Once` runs this before any test body of this process starts another thread.
    UTC.call_once(|| unsafe { std::env::set_var("TZ", "UTC") });
    let t = std::thread::Builder::new().stack_size(1 << 30).spawn(f);
    match t.unwrap().join() {
        Ok(r) => r.unwrap(),
        Err(e) => std::panic::resume_unwind(e),
    }
}

pub fn fmt(compact: bool, sorted: bool) -> Format {
    Format {
        compact,
        sorted,
        indent: 2,
        ..Format::default()
    }
}

pub fn repeat(s: &str, n: usize) -> String {
    s.repeat(n)
}

fn libs() -> Libs {
    Libs {
        dirs: vec![],
        origin: ".".into(),
        home: ".".into(),
    }
}

pub fn parse_query(filter: &str) -> Result<&'static Program, Fault> {
    parse_with(filter, vec![])
}

pub fn parse_with(filter: &str, vars: Vec<(String, Value)>) -> Result<&'static Program, Fault> {
    let mut all = vec![("ARGS".into(), Value::Null)];
    all.extend(vars);
    match compile(filter, all, &libs()) {
        Ok(p) => Ok(Box::leak(Box::new(p))),
        Err(f) => Err(Fault {
            kind: Kind::Compile,
            msg: f.msg,
            path: f.rest,
        }),
    }
}

pub fn new_run(p: &'static Program) -> Run {
    Run::new(
        p,
        libs(),
        Feed::new(vec![], false, false, Mode::Values, false),
        cap(),
    )
}

/// Decodes one document.
pub fn decode_strict_str(input: &str) -> Result<Value, Fault> {
    json::single(input.as_bytes(), &mut Keys::new()).map_err(|m| Fault::new(Kind::Parse, m))
}

pub fn eval(p: &'static Program, input: Value) -> Result<Vec<Value>, Fault> {
    Ok(new_run(p).collect(p.root, &None, input)?)
}

pub fn text_of(v: &Value, f: &Format) -> String {
    let mut out = vec![];
    heme_jq::write::result(&mut out, v, f).unwrap();
    out.pop();
    String::from_utf8(out).unwrap()
}

pub fn to_json_text(v: &Value) -> String {
    text_of(v, &fmt(true, false))
}

fn lines(rows: &[Value], compact: bool) -> String {
    let all: Vec<_> = rows
        .iter()
        .map(|v| text_of(v, &fmt(compact, false)))
        .collect();
    all.join("\n")
}

/// Every output of the filter, one after another with newlines between them.
pub fn run_filter(
    filter: impl AsRef<str>,
    input: impl AsRef<str>,
    compact: bool,
) -> Result<String, Fault> {
    let p = parse_query(filter.as_ref())?;
    Ok(lines(
        &eval(p, decode_strict_str(input.as_ref())?)?,
        compact,
    ))
}

pub fn refuses(filter: impl AsRef<str>, input: &str) -> bool {
    run_filter(filter, input, true).is_err()
}

pub fn fault_kind(filter: impl AsRef<str>, input: &str) -> Kind {
    run_filter(filter, input, true).map_or_else(|f| f.kind, |_| Kind::Usage)
}

/// The stack that the program asks for first.
pub fn ensure_stack() -> usize {
    WANTED_STACK_BYTES
}

/// `run_filter` with the call cap of a stack of `bytes`.
pub fn run_filter_deep(
    filter: &str,
    input: &str,
    compact: bool,
    bytes: usize,
) -> Result<String, Fault> {
    let p = parse_query(filter)?;
    let feed = Feed::new(vec![], false, false, Mode::Values, false);
    let run = Run::new(p, libs(), feed, call_depth_cap(bytes));
    Ok(lines(
        &run.collect(p.root, &None, decode_strict_str(input)?)?,
        compact,
    ))
}

pub fn fault_kind_deep(filter: &str, input: &str, bytes: usize) -> Kind {
    run_filter_deep(filter, input, true, bytes).map_or_else(|f| f.kind, |_| Kind::Usage)
}

pub fn r2_run(filter: &str, input: &str) -> Result<String, Fault> {
    run_filter(filter, input, true)
}

pub fn r2_fault(filter: impl AsRef<str>, input: &str) -> Fault {
    let ok = |_| Fault::new(Kind::Usage, "");
    run_filter(filter, input, true).map_or_else(|f| f, ok)
}

pub fn r2_msg(filter: impl AsRef<str>, input: &str) -> String {
    r2_fault(filter, input).msg
}

/// The exit status that `halt` and `halt_error` ask for.
pub fn halt_status(filter: &str, input: &str) -> i32 {
    run_filter(filter, input, true).map_or_else(|f| f.code(), |_| 0)
}

/// What a filter writes to stderr itself. The port writes there directly, so this runs the
/// program and drops its own report.
pub fn r2_diag(filter: impl AsRef<str>, input: &str) -> Result<String, Fault> {
    let (_, _, err) = cli_text(input, ["-c", filter.as_ref()])?;
    Ok(match err.find("jq: error (at ") {
        Some(i) => err[..i].into(),
        None => err,
    })
}

/// Evaluates a filter as a stream that stops after `stop` outputs.
pub fn run_stream(
    filter: impl AsRef<str>,
    input: &str,
    stop: Option<usize>,
) -> Result<String, Fault> {
    let p = parse_query(filter.as_ref())?;
    let run = new_run(p);
    let v = decode_strict_str(input)?;
    let mut rows = vec![];
    if stop != Some(0) {
        run.until_cut(|cut| {
            run.each(p.root, &None, v, &mut |v| {
                rows.push(v);
                if stop == Some(rows.len()) {
                    Err(Exc::Cut(cut))
                } else {
                    Ok(())
                }
            })
        })?;
    }
    Ok(lines(&rows, true))
}

/// A session whose output stays in its buffer: a flush fails.
pub fn make_ctx(p: &'static Program, f: Format, slurp: bool) -> Session {
    let out = Output {
        file: Err(std::io::Error::from_raw_os_error(libc::EBADF)),
        buf: vec![],
        fmt: f,
        unbuffered: false,
        produced: false,
        truthy: false,
    };
    Session::new(new_run(p), out, slurp)
}

pub fn make_test_ctx(filter: &str) -> Result<Session, Fault> {
    Ok(make_ctx(parse_query(filter)?, fmt(true, false), false))
}

pub fn output(ctx: &Session) -> String {
    String::from_utf8(ctx.out.buf.clone()).unwrap()
}

pub fn feed(ctx: &mut Session, cur: &mut Cursor, d: &[u8], eof: bool) -> Result<(), Fault> {
    cur.b.push(d);
    if cur.bom_ready(eof)? {
        ctx.pump(cur, 0, eof)?;
    }
    Ok(())
}

/// Runs one whole document: from its text when a scan can answer it, and otherwise as a value.
pub fn document(ctx: &mut Session, d: &[u8]) -> Result<(), Fault> {
    let at = skip_ws(d, 0);
    let del = d.contains(&127);
    if !del && at < d.len() && ctx.direct_at(d, at, true)?.is_some() {
        return Ok(());
    }
    let v = json::single(d, &mut Keys::new()).map_err(|m| Fault::new(Kind::Parse, m))?;
    Ok(ctx.evaluate(v)?)
}

pub fn run_doc_bytes(
    filter: &str,
    d: impl AsRef<[u8]>,
    f: Format,
    style: Style,
) -> Result<String, Fault> {
    let mut ctx = make_ctx(parse_query(filter)?, Format { style, ..f }, false);
    document(&mut ctx, d.as_ref())?;
    Ok(output(&ctx))
}

pub fn run_doc_with(
    filter: &str,
    d: impl AsRef<str>,
    f: Format,
    style: Style,
) -> Result<String, Fault> {
    run_doc_bytes(filter, d.as_ref().as_bytes(), f, style)
}

/// The bytes one document wrote before its fault.
pub fn r2_doc_prefix(filter: &str, d: &str) -> Result<(String, Kind), Fault> {
    let mut ctx = make_test_ctx(filter)?;
    let kind = document(&mut ctx, d.as_bytes()).map_or_else(|f| f.kind, |()| Kind::Usage);
    Ok((output(&ctx), kind))
}

/// Ends a slurp run without reporting its fault.
pub fn slurped(ctx: &mut Session) -> Result<(), Fault> {
    Ok(ctx.fold_result()?)
}

pub fn run_slurp_chunked(filter: &str, d: impl AsRef<[u8]>, chunk: usize) -> Result<String, Fault> {
    let d = d.as_ref();
    let mut ctx = make_ctx(parse_query(filter)?, fmt(true, false), true);
    let mut cur = Cursor::new();
    for c in d.chunks(chunk) {
        feed(&mut ctx, &mut cur, c, false)?;
    }
    feed(&mut ctx, &mut cur, b"", true)?;
    slurped(&mut ctx)?;
    Ok(output(&ctx))
}

pub fn run_slurp_stream(filter: impl AsRef<str>, input: &str) -> Result<String, Fault> {
    let mut ctx = make_ctx(parse_query(filter.as_ref())?, fmt(true, false), true);
    feed(&mut ctx, &mut Cursor::new(), input.as_bytes(), true)?;
    slurped(&mut ctx)?;
    Ok(output(&ctx))
}

pub fn r2_slurp_prefix(filter: &str, input: &str) -> Result<(String, Kind), Fault> {
    let mut ctx = make_ctx(parse_query(filter)?, fmt(true, false), true);
    feed(&mut ctx, &mut Cursor::new(), input.as_bytes(), true)?;
    let kind = slurped(&mut ctx).map_or_else(|f| f.kind, |()| Kind::Usage);
    Ok((output(&ctx), kind))
}

pub fn slurp_fault(filter: &str, input: &str) -> Fault {
    let ok = |_| Fault::new(Kind::Usage, "");
    run_slurp_stream(filter, input).map_or_else(|f| f, ok)
}

pub fn slurp_fault_kind(filter: &str, input: &str) -> Kind {
    slurp_fault(filter, input).kind
}

pub fn slurp_files_fault(filter: &str, paths: &[&std::path::Path]) -> Fault {
    let run = || -> Result<(), Fault> {
        let mut ctx = make_ctx(parse_query(filter)?, fmt(true, false), true);
        for p in paths {
            ctx.read_json(&mut Source::File(p.into()).open()?)?;
        }
        slurped(&mut ctx)
    };
    run().map_or_else(|f| f, |()| Fault::new(Kind::Usage, ""))
}

/// `input` and its relatives over text that has already been read.
pub fn pull_results(
    filter: &str,
    input: impl AsRef<[u8]>,
    mode: Mode,
    seq: bool,
) -> Result<String, Fault> {
    let p = parse_query(filter)?;
    let file = tempfile::NamedTempFile::new()?;
    std::fs::write(&file, input)?;
    let feed = Feed::new(
        vec![Source::File(file.path().into())],
        false,
        false,
        mode,
        seq,
    );
    let run = Run::new(p, libs(), feed, cap());
    let rows = run.collect(p.root, &None, Value::Null)?;
    Ok(to_json_text(&Value::arr(rows)))
}

/// Runs the program in an empty directory with an empty environment.
pub fn cli_bytes_in(
    dir: &std::path::Path,
    chunks: &[&[u8]],
    words: &[&str],
) -> (i32, Vec<u8>, Vec<u8>) {
    let mut p = Command::new(env!("CARGO_BIN_EXE_hjq"))
        .arg0("bjq")
        .args(words)
        .env_clear()
        .env("TZ", "UTC")
        .env("HOME", dir)
        .current_dir(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = p.stdin.take().unwrap();
    let chunks: Vec<Vec<u8>> = chunks.iter().map(|c| c.to_vec()).collect();
    let writer = std::thread::spawn(move || {
        let many = chunks.len() > 1;
        for c in chunks {
            // The program may stop reading early.
            if stdin.write_all(&c).is_err() {
                return;
            }
            if many {
                std::thread::sleep(std::time::Duration::from_millis(15));
            }
        }
    });
    let out = p.wait_with_output().unwrap();
    writer.join().unwrap();
    (out.status.code().unwrap_or(-1), out.stdout, out.stderr)
}

pub fn cli_text_in<'a>(
    dir: &std::path::Path,
    stdin: impl AsRef<[u8]>,
    words: impl AsRef<[&'a str]>,
) -> Result<(i32, String, String), Fault> {
    let (code, out, err) = cli_bytes_in(dir, &[stdin.as_ref()], words.as_ref());
    let text = |b| String::from_utf8(b).unwrap();
    Ok((code, text(out), text(err)))
}

pub fn cli_text<'a>(
    stdin: impl AsRef<[u8]>,
    words: impl AsRef<[&'a str]>,
) -> Result<(i32, String, String), Fault> {
    cli_text_in(tempfile::tempdir()?.path(), stdin, words)
}

/// Runs the program with stdin arriving in pieces.
pub fn cli_chunked_stdin<'a>(
    chunks: impl AsRef<[Vec<u8>]>,
    words: impl AsRef<[&'a str]>,
) -> Result<(i32, String, String), Fault> {
    let chunks: Vec<&[u8]> = chunks.as_ref().iter().map(Vec::as_slice).collect();
    let (code, out, err) = cli_bytes_in(tempfile::tempdir()?.path(), &chunks, words.as_ref());
    let text = |b| String::from_utf8(b).unwrap();
    Ok((code, text(out), text(err)))
}

/// Which outcome a table asserts for one filter.
pub fn expect_eval(filter: &str, input: &str, want: &str) -> Result<(), Fault> {
    let got = run_filter(filter, input, true);
    assert_eq!(got.as_deref(), Ok(want), "{filter} on {input}");
    Ok(())
}

pub fn check_eval(
    cases: impl IntoIterator<Item = (&'static str, &'static str, &'static str)>,
) -> Result<(), Fault> {
    cases
        .into_iter()
        .try_for_each(|(f, i, w)| expect_eval(f, i, w))
}

pub fn check_null(
    cases: impl IntoIterator<Item = (&'static str, &'static str)>,
) -> Result<(), Fault> {
    cases
        .into_iter()
        .try_for_each(|(f, w)| expect_eval(f, "null", w))
}

/// Runs the plan for one object, or answers `None` when there is none or it falls back.
pub fn run_fast_plan(
    filter: &str,
    d: &[u8],
    f: Format,
    style: Style,
    out: &mut Vec<u8>,
) -> Result<Hit, Fault> {
    let p = parse_query(filter)?;
    let f = Format { style, ..f };
    let Some(plan) = FastPlan::new(p, p.root, &f) else {
        return Ok(None);
    };
    let at = skip_ws(d, 0);
    if d.get(at) != Some(&b'{') {
        return Ok(None);
    }
    let mut slots = vec![Span::default(); plan.slots];
    let hit = plan.run(out, &mut slots, &mut Dup::default(), d, at, &f, false);
    Ok(hit.filter(|h| skip_ws(d, end_of(h)) == d.len()))
}

pub fn end_of(h: &Step) -> usize {
    match h {
        Step::Emitted { end, .. } | Step::Skipped { end } => *end,
    }
}

pub fn fast_accepts(filter: &str, d: impl AsRef<[u8]>) -> Result<bool, Fault> {
    Ok(run_fast_plan(
        filter,
        d.as_ref(),
        fmt(true, false),
        Style::Json,
        &mut vec![],
    )?
    .is_some())
}

pub fn fast_arr_accepts(filter: &str, d: impl AsRef<[u8]>) -> Result<bool, Fault> {
    let p = parse_query(filter)?;
    let f = fmt(true, false);
    let Some(plan) = ArrayPlan::new(p, p.root, &f) else {
        return Ok(false);
    };
    let mut slots = vec![Span::default(); plan.elem.as_ref().map_or(0, |e| e.slots)];
    let mut dup = Dup::default();
    let mut s = Scratch {
        slots: &mut slots,
        dup: &mut dup,
    };
    Ok(plan.run(&mut vec![], &mut s, d.as_ref(), 0, &f).is_some())
}

/// What the strict reader makes of the start of some text.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Scanned {
    Value(usize),
    NeedMore,
    Invalid,
}

pub fn scan_value(d: &[u8], at: usize, complete: bool) -> Scanned {
    match json::parse_doc(&d[at..], complete, &mut Keys::new()) {
        Ok((_, n)) => Scanned::Value(n),
        Err(Decline::More) => Scanned::NeedMore,
        Err(Decline::Loose) => Scanned::Invalid,
    }
}

pub fn std_json_accepts(d: &[u8]) -> bool {
    matches!(json::parse_doc(d, true, &mut Keys::new()), Ok((_, n)) if skip_ws(d, n) == d.len())
}

/// Blood's `str.concat`.
pub trait Concat {
    fn concat(&self, more: impl AsRef<str>) -> String;
}

impl Concat for str {
    fn concat(&self, more: impl AsRef<str>) -> String {
        self.to_string() + more.as_ref()
    }
}

/// Flag combinations: `BundledNc` passes one word (`-nc`) and `SplitNc` two (`-n`, `-c`).
#[derive(Clone, Copy)]
pub enum Flags {
    Plain,
    Compact,
    Null,
    BundledNc,
    SplitNc,
}

#[derive(Clone, Copy)]
pub enum Err {
    Any,
    Empty,
    Contains(&'static str),
    NonEmpty,
}

pub struct CliCase {
    pub stdin: &'static str,
    pub flags: Flags,
    pub filter: &'static str,
    pub rc: i32,
    pub out: &'static str,
    pub err: Err,
}

pub fn check_cli(cases: impl IntoIterator<Item = CliCase>) -> Result<(), Fault> {
    for row in cases {
        let mut words = match row.flags {
            Flags::Plain => vec![],
            Flags::Compact => vec!["-c"],
            Flags::Null => vec!["-n"],
            Flags::BundledNc => vec!["-nc"],
            Flags::SplitNc => vec!["-n", "-c"],
        };
        words.push(row.filter);
        let (rc, out, err) = cli_text(row.stdin, words)?;
        let err_ok = match row.err {
            Err::Any => true,
            Err::Empty => err.is_empty(),
            Err::Contains(pat) => err.contains(pat),
            Err::NonEmpty => !err.is_empty(),
        };
        let ok = rc == row.rc && out == row.out && err_ok;
        assert!(
            ok,
            "{} on {}: rc={rc} out={out} err={err}",
            row.filter, row.stdin
        );
    }
    Ok(())
}

pub fn check_faults<'a>(
    cases: impl IntoIterator<Item = (&'a str, &'a str)>,
    matches: impl Fn(Kind) -> bool,
) {
    for (filter, input) in cases {
        assert!(
            matches(fault_kind(filter, input)),
            "unexpected fault for {filter} on {input}"
        );
    }
}

pub fn check_refuses<'a>(cases: impl IntoIterator<Item = (&'a str, &'a str)>) {
    for (filter, input) in cases {
        assert!(
            refuses(filter, input),
            "expected fault for {filter} on {input}"
        );
    }
}

pub fn wrap_query(open: &str, mid: &str, close: &str, depth: usize) -> String {
    open.repeat(depth) + mid + &close.repeat(depth)
}

pub fn eval_with_var(filter: &str, name: &str, val: &str, want: &str) -> Result<(), Fault> {
    let p = parse_with(filter, vec![(name.into(), Value::from(val))])?;
    let out = eval(p, Value::Null)?;
    assert!(out.len() == 1 && to_json_text(&out[0]) == want, "{filter}");
    Ok(())
}

fn os(words: &[&str]) -> Vec<OsString> {
    words.iter().map(OsString::from).collect()
}

pub fn parse_raw_args(words: &[OsString]) -> Result<Cli, Fault> {
    cli::parse(words).map_err(|e| {
        let (Bad::File(m) | Bad::Usage(m)) = e;
        Fault::new(Kind::Usage, m)
    })
}

/// Decodes a command line without running it.
pub fn parse_args_from<'a>(words: impl AsRef<[&'a str]>) -> Result<Cli, Fault> {
    parse_raw_args(&os(words.as_ref()))
}

/// Where a run's stdout goes.
#[derive(Clone, Copy, PartialEq)]
pub enum Sink {
    Null,
    BrokenPipe,
    /// Every write fails for want of space.
    Full,
}

/// The exit code of a run whose output does not go to a reader.
pub fn exec_words(words: &[&str], sink: Sink) -> i32 {
    let mut c = Command::new(env!("CARGO_BIN_EXE_hjq"));
    c.args(words).stdin(Stdio::null()).stderr(Stdio::null());
    let mut full = tempfile::tempfile().unwrap();
    match sink {
        Sink::Null => c.stdout(Stdio::null()),
        Sink::BrokenPipe => {
            let (r, w) = std::io::pipe().unwrap();
            drop(r);
            c.stdout(w)
        }
        Sink::Full => {
            full.write_all(b"x").unwrap();
            c.stdout(full)
        }
    };
    // SAFETY: `signal` and `setrlimit` are async-signal-safe, and nothing else runs in the child.
    unsafe {
        c.pre_exec(move || {
            // A write to a closed pipe then answers EPIPE, and one past the limit EFBIG.
            libc::signal(libc::SIGPIPE, libc::SIG_IGN);
            libc::signal(libc::SIGXFSZ, libc::SIG_IGN);
            if sink == Sink::Full {
                let none = libc::rlimit {
                    rlim_cur: 0,
                    rlim_max: 0,
                };
                libc::setrlimit(libc::RLIMIT_FSIZE, &none);
            }
            Ok(())
        });
    }
    c.status().unwrap().code().unwrap_or(-1)
}

/// Whether a filter over an array is answered by scanning.
pub fn takes_array_plan(filter: &str) -> Result<bool, Fault> {
    Ok(matches!(make_test_ctx(filter)?.direct, Direct::Array(_)))
}

pub fn direct_of(filter: &str, unbuffered: bool) -> Result<Direct, Fault> {
    Ok(Direct::new(
        parse_query(filter)?,
        &fmt(true, false),
        false,
        unbuffered,
    ))
}

/// Counts what each thread allocates.
struct Counting;

thread_local! {
    static HEAP: std::cell::Cell<(usize, usize)> = const { std::cell::Cell::new((0, 0)) };
}

fn count(bytes: usize) {
    HEAP.set((HEAP.get().0 + bytes, HEAP.get().1 + 1));
}

// SAFETY: every call goes to the system allocator unchanged.
unsafe impl std::alloc::GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: std::alloc::Layout) -> *mut u8 {
        count(l.size());
        // SAFETY: the caller upholds the contract.
        unsafe { std::alloc::System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: std::alloc::Layout) {
        // SAFETY: the caller upholds the contract.
        unsafe { std::alloc::System.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: std::alloc::Layout, n: usize) -> *mut u8 {
        count(n.saturating_sub(l.size()));
        // SAFETY: the caller upholds the contract.
        unsafe { std::alloc::System.realloc(p, l, n) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// The bytes that this thread has allocated so far.
pub fn heap_bytes() -> usize {
    HEAP.get().0
}

pub fn heap_allocs() -> usize {
    HEAP.get().1
}
