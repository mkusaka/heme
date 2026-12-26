//! Blood's tests of the options and the snapshots, one for one.
use super::*;
use crate::view::blood::{order, row, sample, view};
use std::cell::Cell;

/// Counts allocations of each thread, for the functions that must not allocate.
struct Counting;

thread_local!(static COUNT: Cell<usize> = const { Cell::new(0) });

// SAFETY: every call goes to the system allocator unchanged.
unsafe impl std::alloc::GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: std::alloc::Layout) -> *mut u8 {
        let _ = COUNT.try_with(|c| c.set(c.get() + 1));
        // SAFETY: the caller keeps the contract of `alloc`.
        unsafe { std::alloc::System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: std::alloc::Layout) {
        // SAFETY: `p` came from `alloc` above with the same layout.
        unsafe { std::alloc::System.dealloc(p, l) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

pub fn allocations() -> usize {
    COUNT.get()
}

fn words(args: &[&str]) -> Result<Plan, Stop> {
    plan(&args.iter().map(|s| s.to_string()).collect::<Vec<_>>())
}

fn refused(args: &[&str]) -> bool {
    matches!(words(args), Err(Stop::Error(_)))
}

fn parsed(rows: &[Row], v: &View) -> (String, serde_json::Value) {
    let out = json(rows, &view::arrange(rows, v));
    let value = serde_json::from_str(&out).unwrap();
    (out, value)
}

#[test]
fn the_json_snapshot_parses_and_hands_back_the_exact_name_a_process_chose() {
    let evil = "x\x1b]0;pwn\x07\"q\"\\\u{202e}\n";
    let rows = [row(7, 1, evil, 1234, 4096, 99)];
    let (out, v) = parsed(&rows, &view(Sort::Cpu));
    assert!(out.bytes().all(|b| b >= 0x20 || b == b'\n'));
    assert_eq!(v[0]["name"], evil);
    assert!(v[0]["pid"].is_number() && v[0]["ruid"].is_number());
    assert_eq!(v[0]["args"][0], evil);
    assert!(out.contains("\"cpu_percent\":123.4"));
}

#[test]
fn an_empty_json_snapshot_is_an_empty_array() {
    assert_eq!(json(&[], &[]), "[]\n");
}

#[test]
fn the_plain_snapshot_escapes_names_and_keeps_the_whole_command() {
    let long = "a-very-long-argument-that-would-never-fit-a-terminal-row-anywhere-near-eighty-\
                cells-wide-at-all";
    let rows = [row(7, 1, "evil\x1b[31m", 0, 0, 0), row(8, 1, long, 0, 0, 0)];
    let text = plain(&rows, &view::arrange(&rows, &view(Sort::Pid)));
    assert!(text.starts_with("PID USER    CPU%  MEM%"), "{text}");
    assert!(text.contains("evil\\e[31m --flag\n"));
    assert!(text.contains(long));
    assert!(!text.contains('\x1b'));
}

#[test]
fn flags_decode_into_a_plan_and_bad_ones_are_refused() {
    let p = words(&[
        "--sort",
        "mem",
        "--reverse",
        "--tree",
        "--filter",
        "ssh",
        "--json",
    ]);
    let p = p.unwrap_or_else(|_| panic!("refused"));
    assert!(p.view.sort == Sort::Mem && p.view.reverse && p.view.tree);
    assert_eq!(p.view.filter, "ssh");
    assert_eq!(p.out, Output::Json);
    assert!(refused(&["--sort", "colour"]));
}

#[test]
fn view_defaults_and_plan_agree_on_hiding_kernel_threads() {
    let kernel = |args: &[&str]| words(args).map(|p| p.view).ok().unwrap();
    let (base, show, hide) = (kernel(&[]), kernel(&["--kernel"]), kernel(&["--no-kernel"]));
    assert!(!base.kernel && show.kernel && !hide.kernel);
    let mut rows = sample();
    rows[4].p.kernel = true;
    assert_eq!(order(&rows, &base), [32, 31, 20, 1]);
    assert_eq!(order(&rows, &show), [32, 31, 20, 40, 1]);
    assert_eq!(order(&rows, &hide), [32, 31, 20, 1]);
}

#[test]
fn refresh_interval_rejects_out_of_range_values() {
    let interval = |n: u64| words(&["--interval", &n.to_string()]).map(|p| p.interval);
    assert_eq!(interval(1), Ok(MIN_INTERVAL));
    assert_eq!(interval(50), Ok(MIN_INTERVAL));
    assert_eq!(interval(MIN_INTERVAL), Ok(MIN_INTERVAL));
    assert_eq!(interval(MAX_INTERVAL), Ok(MAX_INTERVAL));
    for bad in [0, MAX_INTERVAL + 1, u64::MAX] {
        let Err(Stop::Error(e)) = interval(bad) else {
            panic!("{bad} was accepted");
        };
        assert!(e.contains("--interval"), "{e}");
    }
}

#[test]
fn a_snapshot_run_reads_proc_and_prints_escaped_plain_text_and_valid_json() {
    let t = crate::sys::linux::blood::Tree::new();
    t.file("stat", "cpu0 1\nbtime 1000\n");
    t.file("meminfo", "MemTotal: 1024 kB\n");
    t.process(1, 0, "init", "/sbin/init");
    t.process(2, 1, "a) S 9 (\x1b[2J", "evil\x1b]0;t\x07");
    t.process(3, 2, "kworker/0:0", "");
    let kernel = "3 (kworker/0:0) I 2 0 0 0 -1 2097152 0 0 0 0 0 0 0 0 20 0 1 0 100 0 0 0\n";
    t.file("3/stat", kernel);
    let users = || Users::of(&[(0, "root")]);
    let run = |args: &[&str]| {
        let p = words(args).ok().unwrap();
        let r = t.read();
        snapshot(&p.view, p.out == Output::Json, &r, &r, users())
    };
    let text = run(&["--once", "--sort", "pid"]);
    assert!(text.starts_with("PID USER"));
    assert!(text.contains(" root "));
    assert!(text.contains("/sbin/init\n"));
    assert!(text.contains("evil\\e]0;t\\x07\n"));
    assert!(!text.contains('\x1b') && !text.contains("kworker"));
    assert!(run(&["--once", "--kernel"]).contains("[kworker/0:0]"));
    assert!(refused(&["--kernel", "--no-kernel"]));
    let out = run(&["--json", "--tree", "--kernel"]);
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v[1]["name"], "a) S 9 (\x1b[2J");
    assert!(v[1]["depth"].is_number());
    assert!(out.contains("\"kernel\":true"));
    assert!(refused(&["--sort", "nope"]));
}

#[test]
fn help_and_version_report_stdout_write_failures_and_ignore_broken_pipes() {
    struct Failing(i32);
    impl Write for Failing {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            Err(io::Error::from_raw_os_error(self.0))
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    for text in [HELP, VERSION] {
        let (code, message) = print_to(Ok(Failing(libc::ENOSPC)), text);
        assert_eq!(code, 1);
        assert!(message.unwrap().contains("hpm: <stdout>:"));
        assert_eq!(print_to(Ok(Failing(libc::EPIPE)), text), (0, None));
    }
}
