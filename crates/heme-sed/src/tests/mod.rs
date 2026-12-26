//! Blood's own tests, one Rust test for each, with the same inputs and assertions.
mod cli;
mod disk;
mod fast;
mod files;
mod in_place;
mod language;
mod posix;
mod seeded;
mod tables;
pub mod world;

use crate::err::Res;
use crate::fast::Plan;
use crate::io::{Output, Reader, WriteFiles};
use crate::script::{Options, Script};
use crate::translate::Dialect;
use crate::vm::{self, Mode, Shared};
use crate::{Command, Config, Source, fast as plans};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::path::Path;
use world::WriteFault;

/// Counts the allocations of each thread, for the tests with an allocation budget.
struct Counting;

thread_local! {
    static ALLOCATIONS: Cell<u64> = const { Cell::new(0) };
}

fn count_one() {
    // The counter is gone while a thread shuts down.
    let _ = ALLOCATIONS.try_with(|n| n.set(n.get() + 1));
}

// SAFETY: every call is passed on to the system allocator unchanged.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        count_one();
        // SAFETY: the caller upholds the contract of `alloc`.
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, p: *mut u8, layout: Layout) {
        // SAFETY: `p` came from `System` with this layout.
        unsafe { System.dealloc(p, layout) }
    }

    unsafe fn realloc(&self, p: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        count_one();
        // SAFETY: `p` came from `System` with this layout.
        unsafe { System.realloc(p, layout, size) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// Runs `f`, which must not allocate.
#[track_caller]
fn budget<T>(f: impl FnOnce() -> T) -> T {
    let before = ALLOCATIONS.get();
    let r = f();
    assert_eq!(ALLOCATIONS.get(), before, "allocated");
    r
}

/// The options that matter to a script; the counterpart of Blood's `CliConfig`.
#[derive(Clone, Copy)]
struct Cfg {
    quiet: bool,
    dialect: Dialect,
    sep: u8,
    posix: bool,
    separate: bool,
    files: usize,
}

fn cfg() -> Cfg {
    Cfg {
        quiet: false,
        dialect: Dialect::Bre,
        sep: b'\n',
        posix: false,
        separate: false,
        files: 0,
    }
}

#[derive(Clone, Copy)]
enum SedMode {
    Bre,
    Ere,
    QuietBre,
    PosixBre,
}

fn mode_cfg(mode: SedMode) -> Cfg {
    match mode {
        SedMode::Bre => cfg(),
        SedMode::Ere => Cfg {
            dialect: Dialect::Ere,
            ..cfg()
        },
        SedMode::QuietBre => Cfg {
            quiet: true,
            ..cfg()
        },
        SedMode::PosixBre => Cfg {
            posix: true,
            ..cfg()
        },
    }
}

fn full_config(sources: Vec<Source>, c: Cfg) -> Config {
    Config {
        quiet: c.quiet,
        dialect: c.dialect,
        in_place: None,
        separate: c.separate,
        null_data: c.sep == 0,
        unbuffered: false,
        posix: c.posix,
        line_wrap: 70,
        scripts: sources,
        files: vec![],
    }
}

fn parse_sources(sources: Vec<Source>, c: Cfg) -> Res<Script> {
    crate::load_script(&full_config(sources, c))
}

fn expr(text: &str) -> Source {
    Source::Text(text.into())
}

fn file(name: &str) -> Source {
    Source::File(name.into())
}

fn try_prog(script: &str, c: Cfg) -> Res<Script> {
    let opt = Options {
        dialect: c.dialect,
        posix: c.posix,
        null_data: c.sep == 0,
        line_wrap: 70,
    };
    crate::script::parse(script.as_bytes(), &[].into(), opt)
}

#[track_caller]
fn parse_prog(script: &str, c: Cfg) -> Script {
    try_prog(script, c).unwrap_or_else(|e| panic!("{script:?}: {}", e.msg))
}

fn mode_of(script: &Script, c: Cfg) -> Mode {
    Mode {
        sep: c.sep,
        separate: c.separate,
        posix: c.posix,
        quiet: c.quiet || script.quiet,
        unbuffered: false,
    }
}

#[track_caller]
fn plan_of(script: &str, c: Cfg) -> Option<Plan> {
    let s = parse_prog(script, c);
    plans::plan(&s, mode_of(&s, c), c.files)
}

fn is_fast_script(script: &str) -> bool {
    plan_of(script, cfg()).is_some()
}

/// Runs the VM over `input`, whatever plan the script has.
fn try_vm(mut s: Script, input: &[u8], c: Cfg) -> Res<(Vec<u8>, u8)> {
    world::with(|w| w.streams(input, &[]));
    let mode = mode_of(&s, c);
    let mut files = WriteFiles::open(&s.write_files, false)?;
    let mut shared = Shared::new(&s);
    let reader = Reader::new(&[], mode.sep, mode.separate, s.uses_last);
    let mut out = Output::stdout();
    let r = vm::run(&mut s, mode, reader, &mut out, &mut files, &mut shared)?;
    files.flush()?;
    Ok((world::with(|w| std::mem::take(&mut w.out)), r.code))
}

#[track_caller]
fn run_vm_raw(script: &str, input: impl AsRef<[u8]>, c: Cfg) -> Vec<u8> {
    let r = try_vm(parse_prog(script, c), input.as_ref(), c);
    r.unwrap_or_else(|e| panic!("{script:?}: {}", e.msg)).0
}

#[track_caller]
fn run_vm_str(script: &str, input: &str, c: Cfg) -> String {
    String::from_utf8_lossy(&run_vm_raw(script, input, c)).into()
}

/// The output of the script's plan, if it has one, and of the VM.
#[track_caller]
fn run_fast_pair(script: &str, input: &[u8], c: Cfg) -> (Vec<u8>, Vec<u8>, bool) {
    let vm_out = run_vm_raw(script, input, c);
    let mut s = parse_prog(script, c);
    let mode = mode_of(&s, c);
    let Some(plan) = plans::plan(&s, mode, c.files) else {
        return (vec![], vm_out, false);
    };
    world::with(|w| w.streams(input, &[]));
    let reader = Reader::new(&[], mode.sep, mode.separate, s.uses_last);
    let mut out = Output::stdout();
    plans::run(&mut s, &plan, mode, reader, &mut out).unwrap_or_else(|e| panic!("{}", e.msg));
    (world::with(|w| std::mem::take(&mut w.out)), vm_out, true)
}

#[track_caller]
fn run_sources_str(sources: Vec<Source>) -> String {
    let s = parse_sources(sources, cfg()).unwrap_or_else(|e| panic!("{}", e.msg));
    let (out, _) = try_vm(s, b"x\n", cfg()).unwrap();
    String::from_utf8(out).unwrap()
}

/// The message of a syntax error, or nothing. Any other error counts as `bad-code`.
fn message_of(r: Res<Script>) -> String {
    match r {
        Ok(_) => String::new(),
        Err(e) if e.code == 2 => e.msg,
        Err(_) => "bad-code".into(),
    }
}

fn parse_err_msg(script: &str, c: Cfg) -> String {
    message_of(try_prog(script, c))
}

fn sources_err_msg(sources: Vec<Source>, c: Cfg) -> String {
    message_of(parse_sources(sources, c))
}

// ---- Whole runs ----

/// Exit code, standard output and standard error.
type Ran<T> = (u8, T, T);

fn exec_bytes(words: &[&[u8]], stdin: &[u8], sizes: &[usize]) -> Ran<Vec<u8>> {
    world::with(|w| w.streams(stdin, sizes));
    let code = crate::start(words.iter().map(|w| w.to_vec()).collect());
    world::with(|w| (code, w.out.clone(), w.err.clone()))
}

fn bytes_of<'a>(words: &[&'a str]) -> Vec<&'a [u8]> {
    words.iter().map(|w| w.as_bytes()).collect()
}

fn text(r: Ran<Vec<u8>>) -> Ran<String> {
    let text = |b| String::from_utf8(b).unwrap();
    (r.0, text(r.1), text(r.2))
}

fn exec_in_fs(words: &[&str], stdin: &str) -> Ran<String> {
    text(exec_bytes(&bytes_of(words), stdin.as_bytes(), &[]))
}

fn exec_hermetic(words: &[&str], stdin: &str) -> Ran<String> {
    let _world = world::enter();
    exec_in_fs(words, stdin)
}

fn exec_code(words: &[&str]) -> u8 {
    exec_in_fs(words, "").0
}

fn parse_cli(words: &[&str], posix: bool) -> Res<Command> {
    crate::parse_args(words.iter().map(|w| w.as_bytes().to_vec()).collect(), posix)
}

fn write_text(name: impl AsRef<Path>, text: impl AsRef<[u8]>) {
    std::fs::write(world::path(name.as_ref()), text).unwrap();
}

fn read_text(name: impl AsRef<Path>) -> String {
    std::fs::read_to_string(world::path(name.as_ref())).unwrap()
}

fn exists(name: impl AsRef<Path>) -> bool {
    world::path(name.as_ref()).exists()
}

fn make_dir_all(name: &str) {
    std::fs::create_dir_all(world::path(name.as_ref())).unwrap();
}

fn has_temp_files(dir: &str) -> bool {
    let entries = std::fs::read_dir(world::path(dir.as_ref())).unwrap();
    entries
        .map(|e| e.unwrap().file_name())
        .any(|n| n.to_str().unwrap().contains(".heme-tmp-"))
}

/// A string that lives as long as the test process.
fn keep(text: String) -> &'static str {
    text.leak()
}

/// `n` lines with their number after some padding.
fn make_numbered(n: usize, descending: bool) -> &'static str {
    let line = |i| format!("{}-{i}\n", "x".repeat(64));
    keep(if descending {
        (0..n).rev().map(line).collect()
    } else {
        (0..n).map(line).collect()
    })
}

fn make_big_text() -> &'static str {
    keep(("a".repeat(63) + "\n").repeat(10_240))
}

fn nul_records(parts: &[&str]) -> Vec<u8> {
    parts
        .iter()
        .flat_map(|p| [p.as_bytes(), b"\0"].concat())
        .collect()
}

// ---- Assertions ----

#[track_caller]
fn assert_sed(script: &str, input: &str, want: &str, c: Cfg) {
    assert_eq!(run_vm_str(script, input, c), want, "{script:?}");
}

#[track_caller]
fn assert_sed_cases(cases: &[(&str, &str, &str)], c: Cfg) {
    for (script, input, want) in cases {
        assert_sed(script, input, want, c);
    }
}

#[track_caller]
fn assert_sed_mode_cases(cases: &[(SedMode, &str, &str, &str)]) {
    for &(mode, script, input, want) in cases {
        assert_sed(script, input, want, mode_cfg(mode));
    }
}

#[track_caller]
fn assert_sed_both_modes(cases: &[(&str, &str, &str)]) {
    assert_sed_cases(cases, cfg());
    assert_sed_cases(cases, mode_cfg(SedMode::PosixBre));
}

#[track_caller]
fn assert_sed_code(script: &str, input: &str, want: &str, code: u8, c: Cfg) {
    let (out, got) = try_vm(parse_prog(script, c), input.as_bytes(), c).unwrap();
    assert_eq!((&out[..], got), (want.as_bytes(), code), "{script:?}");
}

#[track_caller]
fn assert_sed_bytes(script: &str, input: impl AsRef<[u8]>, want: impl AsRef<[u8]>, c: Cfg) {
    let got = run_vm_raw(script, input, c);
    assert_eq!(
        got.escape_ascii().to_string(),
        want.as_ref().escape_ascii().to_string(),
        "{script:?}"
    );
}

#[track_caller]
fn assert_fast_matches_vm(script: &str, input: impl AsRef<[u8]>, c: Cfg) {
    let (fast, vm, handled) = run_fast_pair(script, input.as_ref(), c);
    assert!(handled, "{script:?} has no plan");
    assert_eq!(
        fast.escape_ascii().to_string(),
        vm.escape_ascii().to_string(),
        "{script:?}"
    );
}

#[track_caller]
fn assert_fast_eq(script: &str, input: impl AsRef<[u8]>, want: impl AsRef<[u8]>, c: Cfg) {
    assert_fast_matches_vm(script, input.as_ref(), c);
    assert_sed_bytes(script, input, want, c);
}

#[track_caller]
fn assert_parse_err(script: &str, c: Cfg) {
    let msg = parse_err_msg(script, c);
    assert!(!msg.is_empty() && msg != "bad-code", "{script:?}: {msg}");
}

#[track_caller]
fn assert_parse_err_exact(script: &str, c: Cfg, want: &str) {
    assert_eq!(parse_err_msg(script, c), want, "{script:?}");
}

#[track_caller]
fn assert_parse_ok(script: &str, c: Cfg) {
    assert_parse_err_exact(script, c, "");
}

#[track_caller]
fn assert_cli_err(words: &[&str]) {
    let Err(e) = parse_cli(words, false) else {
        panic!("{words:?} was accepted");
    };
    assert!(e.code == 2 && !e.msg.is_empty());
}

#[track_caller]
fn assert_exit2(words: &[&str], stdin: &str, needle: &str) {
    let (code, out, err) = exec_hermetic(words, stdin);
    assert_eq!((code, &out[..]), (2, ""), "{words:?}: {err}");
    assert!(
        err.starts_with("hsed: ") && err.contains(needle),
        "{words:?}: {err}"
    );
}

#[track_caller]
fn assert_exec_ok(words: &[&str], stdin: &str, want: &str) {
    let _world = world::enter();
    assert_exec_in_fs_ok(words, stdin, want);
}

#[track_caller]
fn assert_exec_in_fs_ok(words: &[&str], stdin: &str, want: &str) {
    let got = exec_in_fs(words, stdin);
    assert_eq!(got, (0, want.into(), String::new()), "{words:?}");
}

#[track_caller]
fn assert_exec_in_fs_err(words: &[&str], stdin: &str, code: u8, want: &str, needle: &str) {
    let (got, out, err) = exec_in_fs(words, stdin);
    assert_eq!((got, &out[..]), (code, want), "{words:?}: {err}");
    assert!(err.contains(needle), "{words:?}: {err}");
}

#[track_caller]
fn assert_exec_bytes_stderr(words: &[&str], stdin: &[u8], want: &[u8]) {
    let (code, out, err) = exec_bytes(&bytes_of(words), stdin, &[]);
    assert_eq!((code, &out[..], &err[..]), (0, &b""[..], want), "{words:?}");
}
