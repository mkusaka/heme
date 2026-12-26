//! `hdu`: disk usage as ranked lists, trees, `du` lines, JSON, or an interactive browser.
#![cfg_attr(not(test), no_main)]

mod cli;
mod fmt;
mod ncdu;
mod report;
mod scan;
mod sys;
mod tree;
mod tui;

use cli::{Opt, Parsed, Spec, Stop, flag, value};
use fmt::*;
use report::{Block, Filter, View};
use scan::{Lean, Opts, RootError, Scan};
use std::ffi::{CStr, OsStr, c_char, c_int};
use std::fs::File;
use std::io::{self, Write};
use std::os::fd::FromRawFd;
use std::os::unix::ffi::OsStrExt;
use std::time::{Instant, SystemTime};
use tree::{IdSet, Sort, Tree};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const HELP: &str = concat!(
    "hdu ",
    env!("CARGO_PKG_VERSION"),
    " — ",
    include_str!("help.txt")
);

const OPTS: &[Opt] = &[
    value(0, "top", "N"),
    flag(0, "json"),
    flag(0, "by-ext"),
    flag(0, "flat"),
    flag(0, "tree"),
    value(b'd', "max-depth", "N"),
    value(0, "min-bytes", "SIZE"),
    flag(b'a', "apparent"),
    flag(b'0', "print0"),
    flag(0, "paths-only"),
    value(b'j', "threads", "N"),
    Opt {
        short: b'E',
        long: "exclude",
        value: "GLOB",
        repeat: true,
    },
    flag(0, "exclude-caches"),
    flag(0, "exclude-kernfs"),
    flag(b'x', "one-file-system"),
    value(b'o', "export-json", "FILE"),
    value(b'f', "import-file", "FILE"),
    flag(b'r', "read-only"),
    flag(0, "no-tui"),
    flag(0, "si"),
    flag(b's', "summarize"),
    flag(b'c', "total"),
    flag(b'H', "dereference-args"),
    flag(b'L', "dereference"),
    flag(b'P', "no-dereference"),
    flag(b'S', "separate-dirs"),
    flag(0, "inodes"),
    flag(0, "time"),
    flag(b'l', "count-links"),
    flag(b'b', "block-bytes"),
    flag(b'k', "block-k"),
    flag(b'm', "block-m"),
    value(b'B', "block-size", "SIZE"),
    value(b't', "threshold", "SIZE"),
    flag(b'h', "human-readable"),
    value(0, "sort", "KEY"),
];

const SPEC: Spec = Spec {
    usage: "hdu [OPTIONS] [PATH]...",
    opts: OPTS,
};

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    /// The browser on a terminal, the ranked view elsewhere.
    Auto,
    Human,
    Json,
    Paths,
    Export,
    Du,
}

struct Plan {
    mode: Mode,
    view: View,
    scan: Opts,
    paths: Vec<Vec<u8>>,
    export: Option<Vec<u8>>,
    import: Option<Vec<u8>>,
    read_only: bool,
}

/// Why the run ends early.
enum Fail {
    Stop(Stop),
    /// Message without the tool name, and the exit code.
    Msg(String, u8),
    /// Writing to stdout failed.
    Stdout(io::Error),
}

impl From<Stop> for Fail {
    fn from(s: Stop) -> Fail {
        Fail::Stop(s)
    }
}

impl From<BadSize> for Fail {
    fn from(b: BadSize) -> Fail {
        usage(format!("invalid size '{}'", human(b.0.as_bytes())))
    }
}

fn usage(msg: impl Into<String>) -> Fail {
    Fail::Msg(msg.into(), 2)
}

fn path_error(path: &[u8], code: i32) -> Fail {
    let shown = if path.is_empty() {
        "''".into()
    } else {
        human(operand(path).as_bytes())
    };
    Fail::Msg(format!("{shown}: {}", sys::io_message(code)), 1)
}

fn code_of(e: &io::Error) -> i32 {
    e.raw_os_error().unwrap_or(libc::EIO)
}

fn mode_of(p: &Parsed, block: bool) -> Mode {
    let any = |names: &[&str]| names.iter().any(|n| p.has(n));
    if p.has("export-json") {
        Mode::Export
    } else if p.has("json") {
        Mode::Json
    } else if any(&["paths-only", "print0"]) {
        Mode::Paths
    } else if block || any(&["summarize", "total", "separate-dirs", "inodes", "time"]) {
        Mode::Du
    } else if p.operands.len() > 1
        || any(&[
            "top",
            "by-ext",
            "flat",
            "tree",
            "no-tui",
            "human-readable",
            "max-depth",
            "min-bytes",
            "threshold",
        ])
    {
        Mode::Human
    } else {
        Mode::Auto
    }
}

fn plan(args: &[Vec<u8>]) -> Result<Plan, Fail> {
    SPEC.check_utf8(args, &["export-json", "import-file"])
        .map_err(|(n, at, b)| {
            usage(format!(
                "argument {n} is not valid UTF-8 (byte {at}: 0x{b:02x})"
            ))
        })?;
    let p = SPEC.parse(args)?;
    let top = SPEC.number(&p, "top")?;
    let depth = SPEC.number(&p, "max-depth")?;
    let threads = SPEC.number(&p, "threads")?;
    let text = |name: &str| p.get(name).map(|v| String::from_utf8_lossy(v).into_owned());
    let (b, k, m) = (p.has("block-bytes"), p.has("block-k"), p.has("block-m"));
    let block_size = text("block-size");
    if k && m {
        return Err(usage("-k and -m cannot be combined"));
    }
    if b && (k || m) {
        return Err(usage("-b cannot be combined with -k or -m"));
    }
    if block_size.is_some() && (b || k || m || p.has("human-readable")) {
        return Err(usage(
            "-B/--block-size cannot be combined with -k, -m, -b, or -h",
        ));
    }
    if let (true, Some(d)) = (p.has("summarize"), depth) {
        return Err(usage(format!(
            "summarizing (-s) conflicts with --max-depth={d}"
        )));
    }
    let si = p.has("si");
    let mut filter = Filter {
        apparent: p.has("apparent") || b,
        depth,
        ..Filter::default()
    };
    if let Some(v) = text("min-bytes") {
        filter.min = parse_size(&v, si)?;
    }
    if let Some(v) = text("threshold") {
        match parse_threshold(&v, si)? {
            Ok(min) => filter.min = filter.min.max(min),
            Err(max) => filter.max = Some(max),
        }
    }
    let sort = match text("sort").as_deref() {
        None | Some("size") => Sort::Size,
        Some("name") => Sort::Name,
        Some("count") => Sort::Count,
        Some(v) => {
            return Err(usage(format!(
                "invalid --sort value '{}'; expected size, name, or count",
                human(v.as_bytes())
            )));
        }
    };
    let block = match &block_size {
        Some(v) => Block::Bytes(parse_block(v).ok_or_else(|| {
            usage(format!(
                "invalid --block-size '{}'; expected a positive SIZE \
                 (e.g. 1, 512, 4096, 1K, 1KB, 1KiB, 1M)",
                human(v.as_bytes())
            ))
        })?),
        None if b => Block::Bytes(1),
        None if m => Block::Bytes(1 << 20),
        None if k => Block::Bytes(1024),
        None if p.has("human-readable") || si => Block::Human,
        None => Block::Bytes(1024),
    };
    let mode = mode_of(&p, b || k || m || block_size.is_some());
    let link_flags = ["dereference", "dereference-args", "no-dereference"];
    let links = p.hits.iter().rev().find(|h| link_flags.contains(&h.0));
    let links = links.map_or("", |h| h.0);
    let excludes = p.all("exclude");
    let scan = Opts {
        one_fs: p.has("one-file-system"),
        caches: p.has("exclude-caches"),
        kernfs: p.has("exclude-kernfs"),
        threads: threads.unwrap_or(0),
        excludes: excludes
            .map(|g| heme_walk::Glob::parse(&*String::from_utf8_lossy(g)))
            .collect(),
        count_links: p.has("count-links"),
        deref: links == "dereference",
        deref_args: links == "dereference-args",
        reserve: scan::CLI_RESERVE,
        ..Opts::default()
    };
    let view = View {
        top: top.map(|n| n as usize),
        filter,
        by_ext: p.has("by-ext"),
        flat: p.has("flat"),
        tree: p.has("tree"),
        nul: p.has("print0"),
        si,
        ms: 0,
        sort,
        summarize: p.has("summarize"),
        total: p.has("total"),
        block,
        separate: p.has("separate-dirs"),
        inodes: p.has("inodes"),
        time: p.has("time"),
        summary: false,
    };
    Ok(Plan {
        mode,
        view,
        scan,
        export: p.get("export-json").map(<[u8]>::to_vec),
        import: p.get("import-file").map(<[u8]>::to_vec),
        read_only: p.has("read-only"),
        paths: if p.operands.is_empty() {
            vec![b".".to_vec()]
        } else {
            p.operands
        },
    })
}

fn is_tty(fd: c_int) -> bool {
    // SAFETY: isatty only inspects the descriptor.
    unsafe { libc::isatty(fd) == 1 }
}

/// Standard input or output without a buffer. The standard library's own handles report success
/// when the descriptor is closed.
fn standard(fd: c_int) -> io::Result<File> {
    // SAFETY: the descriptor is duplicated, so the File owns its own copy.
    unsafe {
        match libc::dup(fd) {
            -1 => Err(io::Error::last_os_error()),
            fd => Ok(File::from_raw_fd(fd)),
        }
    }
}

fn warn(diags: &[(Vec<u8>, i32)]) {
    for (path, code) in diags {
        eprintln!(
            "hdu: cannot access '{}': {}",
            human(path),
            sys::strerror(*code)
        );
    }
}

/// Whether Blood would answer from its streaming summary, whose row rules differ slightly.
/// These views are bounded, so files that cannot be shown need no memory here either.
fn is_summary(p: &Plan) -> bool {
    let v = &p.view;
    let bound = match p.mode {
        Mode::Paths => v.top.is_some_and(|k| k <= 256),
        _ => v.top.unwrap_or(20) <= 256,
    };
    let full = p.scan.deref_args || v.tree || v.separate || v.inodes || v.time;
    bound && !full && p.mode != Mode::Export
}

fn load(path: &[u8]) -> Result<(Tree, u64), Fail> {
    let start = Instant::now();
    let (shown, data) = if path == b"-" {
        let stdin = standard(0).map_err(ncdu::ReadError::Io);
        (&b"<stdin>"[..], stdin.and_then(|f| ncdu::read(f, 0)))
    } else {
        let file =
            File::open(OsStr::from_bytes(path)).map_err(|e| path_error(path, code_of(&e)))?;
        let size = file.metadata().map_or(0, |m| m.len());
        (path, ncdu::read(file, size))
    };
    let parsed = data.and_then(|d| ncdu::import(&d).map_err(ncdu::ReadError::Bad));
    match parsed {
        Ok(t) => Ok((t, start.elapsed().as_millis() as u64)),
        Err(ncdu::ReadError::Io(e)) => Err(path_error(shown, code_of(&e))),
        Err(ncdu::ReadError::Bad(ncdu::Bad(msg, at))) => {
            Err(usage(format!("ncdu parse error at byte {at}: {msg}")))
        }
    }
}

fn scan_one(raw: &[u8], opts: &Opts, show_progress: bool) -> Scan {
    if show_progress {
        scan::with_heartbeat(|p| scan::scan(raw, opts, Some(p)))
    } else {
        scan::scan(raw, opts, None)
    }
}

/// Reads one byte while the terminal is still in line mode, because `script </dev/null` offers a
/// terminal whose input is already at its end. Returns (at end, byte typed ahead).
fn probe_stdin() -> (bool, Option<u8>) {
    let mut fd = libc::pollfd {
        fd: 0,
        events: libc::POLLIN,
        revents: 0,
    };
    // SAFETY: `fd` is one valid pollfd.
    if unsafe { libc::poll(&mut fd, 1, 15) } <= 0 {
        return (false, None);
    }
    let mut b = [0u8];
    // SAFETY: the read is bounded by the buffer's length.
    match unsafe { libc::read(0, b.as_mut_ptr().cast(), 1) } {
        -1 => (false, None),
        0 => (true, None),
        _ if matches!(b[0], 0 | 4) => (true, None),
        _ => (false, Some(b[0])),
    }
}

fn run_forest(mut p: Plan) -> Result<u8, Fail> {
    if p.mode == Mode::Export {
        return Err(usage("-o/--export-json accepts exactly one path"));
    }
    p.scan.track = !p.scan.count_links;
    let follow = p.scan.deref || p.scan.deref_args;
    let (mut files, mut dirs) = (IdSet::default(), IdSet::default());
    let mut trees: Vec<Tree> = vec![];
    let mut failed = false;
    for raw in &p.paths {
        if p.scan.track
            && let Some(s) = scan::root_identity(raw, follow)
            && s.ino != 0
        {
            let seen = if s.kind == sys::Kind::Dir {
                &dirs
            } else {
                &files
            };
            if seen.contains(&(s.dev, s.ino)) {
                continue;
            }
        }
        let Scan {
            mut tree, error, ..
        } = scan::scan(raw, &p.scan, None);
        if let Some(RootError::Missing(e) | RootError::Unreadable(e)) = error {
            warn(&[(raw.clone(), e)]);
            failed = true;
            if matches!(error, Some(RootError::Missing(_))) {
                continue;
            }
            tree.errors.clear();
        }
        if p.scan.track {
            tree.dedupe(&mut files, &mut dirs);
        }
        trees.push(tree);
    }
    for t in &trees {
        warn(&t.errors);
        failed |= t.count.errors > 0;
    }
    let mut out = vec![];
    let v = &p.view;
    match p.mode {
        Mode::Json => report::forest_json(&trees, v, &mut out),
        Mode::Paths => report::forest_paths(&trees, v, &mut out).map_err(Fail::Stdout)?,
        Mode::Du => report::du(&trees, v, &mut out),
        _ => {
            for (i, t) in trees.iter().enumerate() {
                if i > 0 {
                    out.push(b'\n');
                }
                report::human(t, v, &mut out).map_err(Fail::Stdout)?;
            }
        }
    }
    write_out(&out)?;
    Ok(failed as u8)
}

fn write_out(bytes: &[u8]) -> Result<(), Fail> {
    if bytes.is_empty() {
        return Ok(());
    }
    standard(1)
        .and_then(|mut f| f.write_all(bytes))
        .map_err(Fail::Stdout)
}

fn run(args: &[Vec<u8>]) -> Result<u8, Fail> {
    let mut p = plan(args)?;
    if p.paths.len() > 1 && p.import.is_none() {
        return run_forest(p);
    }
    let raw = p.paths[0].clone();
    let mut tui = p.mode == Mode::Auto && is_tty(0) && is_tty(1);
    let mut typed = None;
    if tui {
        let (end, byte) = probe_stdin();
        tui = !end;
        typed = byte;
    }
    if tui {
        let imported = match &p.import {
            Some(path) => Some(load(path)?.0),
            None => None,
        };
        let cfg = tui::Config {
            apparent: p.view.filter.apparent,
            si: p.view.si,
            read_only: p.read_only || imported.is_some(),
            imported: imported.is_some(),
        };
        return tui::run(imported, cfg, &raw, p.scan, typed)
            .map(|()| 0)
            .map_err(|e| path_error(&raw, e));
    }
    let tree;
    if let Some(path) = &p.import {
        (tree, p.view.ms) = load(path)?;
    } else {
        p.view.summary = is_summary(&p);
        if p.view.summary {
            p.scan.lean = Some(Lean {
                top: match p.mode {
                    // `du` lines list directories only.
                    Mode::Du => 0,
                    _ => p.view.top.unwrap_or(20),
                },
                filter: p.view.filter,
                by_size: p.view.sort == Sort::Size,
                by_ext: p.view.by_ext,
            });
        }
        let quiet = match p.mode {
            Mode::Json | Mode::Paths => true,
            Mode::Export => p.export.as_deref() == Some(b"-"),
            _ => false,
        };
        let s = scan_one(&raw, &p.scan, !quiet && is_tty(2));
        match s.error {
            Some(RootError::Missing(e) | RootError::Unreadable(e)) if p.mode == Mode::Json => {
                let mut out = vec![];
                report::json_error(operand(&raw).as_bytes(), &sys::io_message(e), &mut out);
                write_out(&out)?;
                return Ok(1);
            }
            Some(RootError::Missing(e)) => return Err(path_error(&raw, e)),
            _ => {}
        }
        warn(&s.tree.errors);
        p.view.ms = s.ms;
        tree = s.tree;
    }
    let v = &p.view;
    let failed = (tree.count.errors > 0) as u8;
    let mut out = vec![];
    match p.mode {
        Mode::Export => {
            let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH);
            let now = now.map_or(0, |d| d.as_secs());
            let path = p.export.as_deref().unwrap_or(b"-");
            if path == b"-" {
                let mut f = standard(1).map_err(Fail::Stdout)?;
                ncdu::export(&tree, now, &mut f).map_err(Fail::Stdout)?;
            } else {
                File::create(OsStr::from_bytes(path))
                    .and_then(|mut f| ncdu::export(&tree, now, &mut f))
                    .map_err(|e| path_error(path, code_of(&e)))?;
            }
        }
        Mode::Json => report::json(&tree, v, &mut out),
        Mode::Du => report::du(std::slice::from_ref(&tree), v, &mut out),
        Mode::Paths | Mode::Auto | Mode::Human => {
            let mut f = standard(1).map_err(Fail::Stdout)?;
            if p.mode == Mode::Paths {
                report::paths(&tree, v, &mut f)
            } else {
                report::human(&tree, v, &mut f)
            }
            .map_err(Fail::Stdout)?;
        }
    }
    write_out(&out)?;
    Ok(failed)
}

fn finish(r: Result<u8, Fail>, sigpipe: libc::sighandler_t) -> u8 {
    let fail = match r {
        Ok(code) => return code,
        Err(Fail::Stop(Stop::Help)) => write_out(HELP.as_bytes()).err(),
        Err(Fail::Stop(Stop::Version)) => write_out(format!("hdu {VERSION}\n").as_bytes()).err(),
        Err(f) => Some(f),
    };
    match fail {
        None => 0,
        Some(Fail::Stop(Stop::Error(e))) => {
            eprintln!("{e}");
            2
        }
        Some(Fail::Stop(_)) => 0,
        Some(Fail::Msg(m, code)) => {
            eprintln!("hdu: {m}");
            code
        }
        Some(Fail::Stdout(e)) => {
            if e.kind() == io::ErrorKind::BrokenPipe && sigpipe == libc::SIG_DFL {
                // Die the way a program that never handled SIGPIPE would.
                // SAFETY: both calls only affect this process's own signal state.
                unsafe {
                    libc::signal(libc::SIGPIPE, libc::SIG_DFL);
                    libc::raise(libc::SIGPIPE);
                }
            }
            eprintln!("hdu: stdout: {}", sys::io_message(code_of(&e)));
            1
        }
    }
}

#[cfg_attr(not(test), unsafe(no_mangle))]
extern "C" fn main(argc: c_int, argv: *const *const c_char) -> c_int {
    // Rust's own startup would ignore SIGPIPE before its inherited action could be read.
    // SAFETY: the C runtime passes `argc` valid strings, and signal only changes a disposition.
    let (args, sigpipe) = unsafe {
        let args: Vec<Vec<u8>> = (1..argc.max(1) as usize)
            .map(|i| CStr::from_ptr(*argv.add(i)).to_bytes().to_vec())
            .collect();
        (args, libc::signal(libc::SIGPIPE, libc::SIG_IGN))
    };
    let code = finish(run(&args), sigpipe);
    std::process::exit(code as i32)
}
