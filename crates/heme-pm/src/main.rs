//! `apps/bpm/main.blood`.
use crate::*;

pub const VERSION_TRIPLE: &str = env!("CARGO_PKG_VERSION");

pub const VERSION: &str = concat!("hpm ", env!("CARGO_PKG_VERSION"));

/// How far apart a snapshot's two readings are: CPU% is the rate between them.
pub const SAMPLE_GAP_NS: u64 = 200_000_000;

/// Minimum interactive refresh period in milliseconds; smaller positive values clamp here.
pub const MIN_INTERVAL_MS: u64 = 100;

/// Maximum interactive refresh period in milliseconds (24 hours).
pub const MAX_INTERVAL_MS: u64 = 86_400_000;

/// A process list that shows everything, sorts, filters and kills. Interactive on a terminal,
/// one snapshot otherwise.
#[derive(Debug)]
pub struct Cli {
pub sort: Str,
pub reverse: bool,
pub filter: Str,
pub tree: bool,
pub json: bool,
pub once: bool,
pub tui: bool,
pub interval: u64,
pub kernel: bool,
pub no_kernel: bool,
}

/// What a command line asks for, decoded.
#[derive(Debug)]
pub struct Plan {
pub view: ViewOpts,
pub out: Output,
pub interval_ms: u64,
/// What `--kernel` / `--no-kernel` asked for; `None` keeps `ViewOpts.kernel`'s default (`Hide`).
pub kernel: Option<KernelView>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Output {
Auto,
Plain,
Json,
Tui,
}
rt::shown_piece!(Output);
impl std::fmt::Display for Output {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
Output::Auto => f.write_str("Output.Auto"),
Output::Plain => f.write_str("Output.Plain"),
Output::Json => f.write_str("Output.Json"),
Output::Tui => f.write_str("Output.Tui"),
}
}
}

#[derive(Clone, Copy, Debug)]
pub enum Fault {
Usage,
}

/// The plan `c` asks for; a sort key that names nothing, or `--json` with `--tui`, is a usage
/// error.
pub fn plan_of(c: &Cli) -> Result<Plan, Fault> {
let sort: SortKey = match sort_key_named(&c.sort) { Some(v) => v, None => return Err(Fault::Usage) };
if c.json && c.tui {
return Err(Fault::Usage);
}
if c.once && c.tui {
return Err(Fault::Usage);
}
if c.kernel && c.no_kernel {
return Err(Fault::Usage);
}
if c.interval == 0 || c.interval > MAX_INTERVAL_MS {
return Err(Fault::Usage);
}
let out: Output = if c.json {
Output::Json
} else if c.tui {
Output::Tui
} else if c.once {
Output::Plain
} else {
Output::Auto
};
let interval: u64 = if c.interval < MIN_INTERVAL_MS {
MIN_INTERVAL_MS
} else {
c.interval
};
let kernel: Option<KernelView> = if c.kernel {
Some(KernelView::Show)
} else if c.no_kernel {
Some(KernelView::Hide)
} else {
None
};
let mut view: ViewOpts = ViewOpts { sort, reverse: c.reverse, filter: c.filter.clone(), layout: if c.tree {
Layout::Tree
} else {
Layout::Flat
}, kernel: KernelView::Hide, own: 0 };
if let Some(k) = kernel {
view.kernel = k;
}
Ok(Plan { view, out, interval_ms: interval, kernel })
}

/// Two readings `SAMPLE_GAP_NS` apart, as rows.
pub fn sample_rows() -> Result<(Reading, Vec<Row>, Map<u64, Str>), IoError> {
let users: Map<u64, Str> = procs::users();
let first: Reading = procs::read()?;
rt::sys::clock::sleep(rt::time::nanos(SAMPLE_GAP_NS));
let second: Reading = procs::read()?;
let rows: Vec<Row> = rows_of(&first, &second, &users);
Ok((second, rows, users))
}

pub fn write_stdout(bytes: &[u8]) -> u8 {
// A closed reader is a quiet success; any other failed write (a full disk) says why.
match 'try_1: {
let _ = match rt::sys::stdio::write_out_or_broken_pipe(bytes) { Ok(v) => v, Err(e) => break 'try_1 Err(e) };
Ok(0)
} { Ok(v) => v, Err(IoError { kind, .. }) => {
rt::sys::stdio::eprintln(&rt::text(&[&"hpm: <stdout>: ", &kind]));
1
}, }
}

/// One snapshot, plain or JSON, written to stdout.
pub fn run_snapshot(p: &Plan) -> u8 {
let (_r, rows, _u) = match sample_rows() { Ok(v) => v, Err(IoError { kind, path }) => {
rt::sys::stdio::eprintln(&rt::text(&[&"hpm: ", &visible(&path), &": ", &kind]));
return 1;
}, };
let lines: Vec<Line> = arrange(&rows, &p.view);
let mut out: Bytes = Bytes::with_capacity((64 * 1024) as usize);
if matches!(p.out, Output::Json) {
render_json(&rows, &lines, &mut out);
} else {
render_plain(&rows, &lines, &mut out);
}
write_stdout(&out)
}

pub fn exec_words(words: &Vec<Str>) -> u8 {
let c: Cli = match heme_cli::parse_versioned::<Cli>("hpm", VERSION, words) { Ok(v) => v, Err(u) => return match u.kind {
heme_cli::UsageKind::Version | heme_cli::UsageKind::Help(..) | heme_cli::UsageKind::Completion(..) => write_stdout(u.message.as_bytes()),
heme_cli::UsageKind::Error(..) => {
let code = u.code;
rt::sys::stdio::eprintln(&heme_cli::show(u));
code
},
}, };
let mut p: Plan = match plan_of(&c) { Ok(v) => v, Err(Fault::Usage) => {
rt::sys::stdio::eprintln(&rt::text(&[&"hpm: --sort takes cpu, mem, pid, name or start; --json and --once can't go with --tui; --kernel can't go with --no-kernel; --interval must be 1..=", &MAX_INTERVAL_MS, &" ms"]));
return 2;
}, };
let interactive: bool = match p.out {
Output::Tui => true,
Output::Auto => rt::sys::stdio::is_tty(1),
Output::Plain | Output::Json => false,
};
p.view.own = rt::os::current_pid();
if interactive {
run_tui(&p)
} else {
run_snapshot(&p)
}
}

pub fn main() -> u8 {
{
rt::sys::process::ignore_sigpipe();
let words: Vec<Str> = rt::os::args();
// `WindowsProcSys` calls `ntdll.dll` and System32 `advapi32.dll` through `@indirect` so
// Windows links only the default `kernel32` and CRT libraries; wiring an `@indirect`
// extern service requires an enclosing `std.Unsafe` at this local FFI root.
{
{
let _layer_2 = SystemProcs::provide();

exec_words(&words)
}
}
}
}
