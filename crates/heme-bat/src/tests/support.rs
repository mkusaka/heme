//! Stand-ins for the effect layers and helpers that Blood's tests share.
use crate::app::{self, Host};
use crate::buf::Buf;
use crate::cli::{self, Action, Config};
use crate::render::{self, Selection, render_bytes};
use crate::sink::{Output, Sink, SinkErr};
use crate::theme::*;
use crate::types::*;
use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::OsString;
use std::io::{self, Write};
use std::path::PathBuf;
use std::rc::Rc;

/// Variables a test sets, instead of the process environment.
#[derive(Clone, Default)]
pub struct TestEnv(Rc<RefCell<HashMap<String, String>>>);

impl TestEnv {
    pub fn set(&self, name: &str, value: &str) {
        self.0.borrow_mut().insert(name.into(), value.into());
    }

    pub fn unset(&self, name: &str) {
        self.0.borrow_mut().remove(name);
    }

    pub fn get(&self, name: &str) -> Option<String> {
        self.0.borrow().get(name).cloned()
    }

    pub fn lookup(&self) -> Box<cli::Env> {
        let env = self.clone();
        Box::new(move |name| env.get(name))
    }
}

/// A stream that keeps what is written to it.
#[derive(Clone, Default)]
pub struct Capture(pub Rc<RefCell<Vec<u8>>>);

impl Capture {
    pub fn bytes(&self) -> Vec<u8> {
        self.0.borrow().clone()
    }

    pub fn text(&self) -> String {
        String::from_utf8(self.bytes()).unwrap()
    }
}

impl Write for Capture {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        self.0.borrow_mut().extend_from_slice(b);
        Ok(b.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// A stream whose reader is gone.
pub struct BrokenPipe;

impl Write for BrokenPipe {
    fn write(&mut self, _: &[u8]) -> io::Result<usize> {
        Err(io::ErrorKind::BrokenPipe.into())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

pub fn os_words<S: AsRef<str>>(words: &[S]) -> Vec<OsString> {
    words.iter().map(|w| w.as_ref().into()).collect()
}

/// One run with captured streams: its exit code, output and errors.
pub fn exec_words<S: AsRef<str>>(env: &TestEnv, tty: bool, words: &[S]) -> (u8, Capture, String) {
    let (out, err) = (Capture::default(), Capture::default());
    let mut host = Host {
        env: env.lookup(),
        out: Box::new(out.clone()),
        err: Box::new(err.clone()),
        stdout_tty: tty,
    };
    let code = app::exec(&os_words(words), &mut host);
    (code, out, err.text())
}

pub fn exec_to(env: &TestEnv, out: Box<dyn Write>, words: &[&str]) -> u8 {
    let mut host = Host {
        env: env.lookup(),
        out,
        err: Box::new(io::sink()),
        stdout_tty: false,
    };
    app::exec(&os_words(words), &mut host)
}

pub fn bt_run_file(env: &TestEnv, tty: bool, flags: &[&str], path: String) -> String {
    let mut words: Vec<String> = flags.iter().map(|s| s.to_string()).collect();
    words.push(path);
    let (code, out, err) = exec_words(env, tty, &words);
    assert_eq!(code, 0, "{err}");
    out.text()
}

pub fn bt_action(env: &TestEnv, words: &[&str]) -> Action {
    cli::parse(&os_words(words), &*env.lookup()).unwrap()
}

#[track_caller]
pub fn bt_parse_cfg(env: &TestEnv, words: &[&str]) -> Config {
    match bt_action(env, words) {
        Action::Run(cfg) => *cfg,
        _ => panic!("expected a run action"),
    }
}

pub fn bt_rejects(env: &TestEnv, words: &[&str]) -> bool {
    cli::parse(&os_words(words), &*env.lookup()).is_err()
}

pub fn is_action(action: Action, name: &str) -> bool {
    name == match action {
        Action::Run(_) => "Run",
        Action::Help(_) => "Help",
        Action::Version => "Version",
        Action::ListLanguages => "ListLanguages",
        Action::ListThemes => "ListThemes",
    }
}

pub fn bt_opt_eq(v: &Option<String>, want: &str) -> bool {
    v.as_deref() == Some(want)
}

pub fn bt_is_none_str(v: &Option<String>) -> bool {
    v.is_none()
}

pub fn bt_opt_u64_eq(v: Option<usize>, want: usize) -> bool {
    v == Some(want)
}

/// The renderer's parameters with everything owned, so a test can change any of them.
#[derive(Clone, Copy)]
pub struct Opts {
    pub lang: Lang,
    pub color_enabled: bool,
    pub color_depth: ColorDepth,
    pub deco_enabled: bool,
    pub style: StyleFlags,
    pub palette: Theme,
    pub term_width: usize,
    pub show_all: bool,
    pub show_all_notation: ShowAllNotation,
    pub tabs: usize,
    pub wrap: WrapMode,
    pub squeeze_blank: bool,
    pub squeeze_limit: usize,
    pub strip_ansi: When,
    pub diff_only: bool,
    pub diff_context: usize,
    pub is_tty: bool,
    pub file_index: usize,
    pub file_size: Option<u64>,
}

impl Opts {
    pub fn with<'a>(&'a self, sgr: &'a ThemeSgr) -> RenderOpts<'a> {
        RenderOpts {
            lang: self.lang,
            color_enabled: self.color_enabled,
            color_depth: self.color_depth,
            deco_enabled: self.deco_enabled,
            style: self.style,
            theme: &self.palette,
            sgr,
            term_width: self.term_width,
            show_all: self.show_all,
            show_all_notation: self.show_all_notation,
            tabs: self.tabs,
            wrap: self.wrap,
            squeeze_blank: self.squeeze_blank,
            squeeze_limit: self.squeeze_limit,
            strip_ansi: self.strip_ansi,
            diff_only: self.diff_only,
            diff_context: self.diff_context,
            is_tty: self.is_tty,
            file_index: self.file_index,
            file_size: self.file_size,
        }
    }

    /// The escapes of these parameters.
    pub fn sgr(&self) -> ThemeSgr {
        if self.color_enabled {
            bake_theme_sgr(&self.palette, self.color_depth)
        } else {
            ThemeSgr::none()
        }
    }
}

pub fn bt_opts(style: StyleFlags, color: bool, deco: bool, width: usize) -> Opts {
    Opts {
        lang: Lang::Plaintext,
        color_enabled: color,
        color_depth: ColorDepth::Ansi256,
        deco_enabled: deco,
        style,
        palette: THEMES[0],
        term_width: width,
        show_all: false,
        show_all_notation: ShowAllNotation::Unicode,
        tabs: 4,
        wrap: WrapMode::Never,
        squeeze_blank: false,
        squeeze_limit: 1,
        strip_ansi: When::Never,
        diff_only: false,
        diff_context: 0,
        is_tty: false,
        file_index: 0,
        file_size: None,
    }
}

/// Render into `sink` with fresh buffers.
pub fn render_to(
    sink: &mut dyn Output,
    data: &[u8],
    name: &str,
    o: &RenderOpts,
    selection: &Selection,
) -> Result<bool, SinkErr> {
    let mut scratch = Box::new([0; render::SCRATCH_CAP]);
    render_bytes(
        data,
        name,
        o,
        selection,
        &mut Buf::new(8192),
        &mut scratch,
        &mut Vec::new(),
        sink,
    )
}

/// Render with chosen escapes and capture every flush.
pub fn bt_render_with(
    data: &[u8],
    name: &str,
    o: Opts,
    sgr: &ThemeSgr,
    ranges: &[LineRange],
    highlight: &[LineRange],
    changes: &[ChangeKind],
) -> Vec<u8> {
    let mut out = Capture::default();
    let selection = Selection {
        ranges,
        highlight,
        changes,
    };
    let mut sink = Sink::stdout(&mut out);
    render_to(&mut sink, data, name, &o.with(sgr), &selection).unwrap();
    assert!(sink.close());
    out.bytes()
}

pub fn bt_render_full(
    data: impl AsRef<[u8]>,
    name: &str,
    o: Opts,
    ranges: &[LineRange],
    hl: &[LineRange],
    changes: &[ChangeKind],
) -> String {
    let out = bt_render_with(data.as_ref(), name, o, &o.sgr(), ranges, hl, changes);
    String::from_utf8(out).unwrap()
}

pub fn bt_render_data(data: impl AsRef<[u8]>, name: &str, o: Opts) -> String {
    bt_render_full(data, name, o, &[], &[], &[])
}

/// Render a text file called `t.txt`.
pub fn bt_render_str(data: impl AsRef<str>, o: Opts) -> String {
    bt_render_data(data.as_ref(), "t.txt", o)
}

/// Every output row that opens an SGR closes it before its newline.
pub fn bt_sgr_lines_reset(text: impl AsRef<str>) -> bool {
    let mut rows = text.as_ref().split('\n');
    rows.all(|l| !l.contains("\x1b[") || l.ends_with("\x1b[0m"))
}

pub fn strip_ansi_into(line: impl AsRef<[u8]>, out: &mut Vec<u8>) {
    let mut pending = crate::ansi::Pending::None;
    crate::ansi::strip_into(line.as_ref(), &mut pending, crate::ansi::Strip::All, out);
}

pub fn bt_strip_str(s: impl AsRef<str>) -> String {
    let mut out = Vec::new();
    strip_ansi_into(s.as_ref(), &mut out);
    String::from_utf8(out).unwrap()
}

pub fn tempdir() -> tempfile::TempDir {
    tempfile::tempdir().unwrap()
}

pub fn path_in(dir: &tempfile::TempDir, name: &str) -> PathBuf {
    dir.path().join(name)
}

pub fn path_of(path: &std::path::Path) -> String {
    path.to_str().unwrap().into()
}

pub fn write_file(path: &std::path::Path, text: impl AsRef<[u8]>) {
    std::fs::write(path, text).unwrap();
}

/// Counts allocations per thread, for the tests that Blood runs under a zero-allocation budget.
struct Counting;

thread_local! {
    static ALLOCATIONS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Allocations and reallocations made by this thread so far.
pub fn allocations() -> usize {
    ALLOCATIONS.get()
}

// SAFETY: every call is forwarded unchanged to the system allocator; the counter is a
// const-initialized thread local, so it never allocates itself.
unsafe impl std::alloc::GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: std::alloc::Layout) -> *mut u8 {
        ALLOCATIONS.set(ALLOCATIONS.get() + 1);
        // SAFETY: the caller upholds the contract of `alloc`.
        unsafe { std::alloc::System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: std::alloc::Layout) {
        // SAFETY: `ptr` came from `System` through this allocator.
        unsafe { std::alloc::System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: std::alloc::Layout, size: usize) -> *mut u8 {
        ALLOCATIONS.set(ALLOCATIONS.get() + 1);
        // SAFETY: `ptr` came from `System` through this allocator.
        unsafe { std::alloc::System.realloc(ptr, layout, size) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;
