//! The entry point and the command line.
use crate::args::{Opt, Spec, flag, value};
use crate::*;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fault {
    Help,
    Version,
    UsageNamed { message: String },
}

/// `main`'s exit: a final status, or a broken stdout pipe whose `SIGPIPE` reraise and diagnostic
/// happen after the guard is consumed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MainExit {
    Code { code: u8 },
    BrokenPipe,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutputMode {
    Auto,
    Human,
    Json,
    Paths,
    ExportNcdu,
    Du,
}

#[derive(Clone, Debug)]
pub struct AppOpts {
    pub path: String,
    pub raw_path: Vec<u8>,
    pub paths: Vec<String>,
    pub raw_paths: Vec<Vec<u8>>,
    pub mode: OutputMode,
    pub export_file: Option<String>,
    pub import_file: Option<String>,
    pub raw_export_file: Option<OsPath>,
    pub raw_import_file: Option<OsPath>,
    pub read_only: bool,
    pub scan: ScanOpts,
    pub report: ReportOpts,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cli {
    pub top: Option<usize>,
    pub json: bool,
    pub by_ext: bool,
    pub flat: bool,
    pub tree: bool,
    pub max_depth: Option<usize>,
    pub min_bytes: Option<String>,
    pub apparent: bool,
    pub print0: bool,
    pub paths_only: bool,
    pub threads: Option<usize>,
    pub exclude: Vec<String>,
    pub exclude_caches: bool,
    pub exclude_kernfs: bool,
    pub one_file_system: bool,
    pub export_json: Option<OsPath>,
    pub import_file: Option<OsPath>,
    pub read_only: bool,
    pub no_tui: bool,
    pub si: bool,
    pub summarize: bool,
    pub total: bool,
    pub separate_dirs: bool,
    pub inodes: bool,
    pub time: bool,
    pub count_links: bool,
    pub block_bytes: bool,
    pub block_k: bool,
    pub block_m: bool,
    pub block_size: Option<String>,
    pub threshold: Option<String>,
    // `du`'s `-h`: human-readable sizes, and by itself the ranked view instead of the TUI, so
    // `bdu -sh dir` and `bdu -h dir` print straight to stdout. `--help` stays the help flag.
    pub human: bool,
    pub sort: Option<String>,
    pub paths: Vec<Vec<u8>>,
}

/// `X.Y.Z` of this build.
pub const VERSION_TRIPLE: &str = env!("CARGO_PKG_VERSION");

/// `--version`'s line.
pub const VERSION: &str = concat!("hdu ", env!("CARGO_PKG_VERSION"));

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

/// The complete CLI spec, shared by option pre-scans and parsing.
pub const SPEC: Spec = Spec {
    usage: "hdu [OPTIONS] [PATH]...",
    opts: OPTS,
};

impl Cli {
    fn decode(p: args::Parsed) -> Result<Cli, args::Stop> {
        let text = |name: &str| p.get(name).map(from_utf8_lossy);
        let file = |name: &str| p.get(name).map(OsPath::from_bytes);
        Ok(Cli {
            top: SPEC.number(&p, "top")?,
            json: p.has("json"),
            by_ext: p.has("by-ext"),
            flat: p.has("flat"),
            tree: p.has("tree"),
            max_depth: SPEC.number(&p, "max-depth")?,
            min_bytes: text("min-bytes"),
            apparent: p.has("apparent"),
            print0: p.has("print0"),
            paths_only: p.has("paths-only"),
            threads: SPEC.number(&p, "threads")?,
            exclude: p.all("exclude").map(from_utf8_lossy).collect(),
            exclude_caches: p.has("exclude-caches"),
            exclude_kernfs: p.has("exclude-kernfs"),
            one_file_system: p.has("one-file-system"),
            export_json: file("export-json"),
            import_file: file("import-file"),
            read_only: p.has("read-only"),
            no_tui: p.has("no-tui"),
            si: p.has("si"),
            summarize: p.has("summarize"),
            total: p.has("total"),
            separate_dirs: p.has("separate-dirs"),
            inodes: p.has("inodes"),
            time: p.has("time"),
            count_links: p.has("count-links"),
            block_bytes: p.has("block-bytes"),
            block_k: p.has("block-k"),
            block_m: p.has("block-m"),
            block_size: text("block-size"),
            threshold: text("threshold"),
            human: p.has("human-readable"),
            sort: text("sort"),
            paths: p.operands,
        })
    }
}

/// The single `--help` page.
pub fn usage_text() -> &'static str {
    HELP
}

/// The output mode a parsed command line names. An explicit view flag wins, and the filters the
/// interactive TUI cannot honor (`-d`, `--min-bytes`) force `Human` instead of silently launching
/// an unfiltered TUI. `Auto` survives only for a bare invocation; `should_use_tui` re-probes the
/// real stdio fds, so a parse that cannot see them passes `true` and lets that probe decide.
pub fn resolve_output_mode(c: &Cli, is_tty: bool, n_paths: usize) -> OutputMode {
    if c.export_json.is_some() {
        OutputMode::ExportNcdu
    } else if c.json {
        OutputMode::Json
    } else if c.paths_only || c.print0 {
        OutputMode::Paths
    } else if c.summarize
        || c.total
        || c.block_bytes
        || c.block_k
        || c.block_m
        || c.block_size.is_some()
        || c.separate_dirs
        || c.inodes
        || c.time
    {
        OutputMode::Du
    } else if c.top.is_some()
        || c.by_ext
        || c.flat
        || c.tree
        || c.no_tui
        || c.human
        || c.max_depth.is_some()
        || c.min_bytes.is_some()
        || c.threshold.is_some()
    {
        OutputMode::Human
    } else if is_tty && n_paths <= 1 {
        OutputMode::Auto
    } else {
        OutputMode::Human
    }
}

/// The display order `--sort` names, or a refusal that quotes the exact value.
pub fn parse_sort(text: &str) -> Result<SortKey, Fault> {
    if text == "size" {
        Ok(SortKey::Size)
    } else if text == "name" {
        Ok(SortKey::Name)
    } else if text == "count" {
        Ok(SortKey::Count)
    } else {
        Err(Fault::UsageNamed {
            message: format!(
                "hdu: invalid --sort value '{}'; expected size, name, or count",
                human_sanitize_str(text)
            ),
        })
    }
}

/// `-B SIZE`'s multiplier, or the usage error that quotes the exact spec it refused. `SIZE` is
/// GNU `du`'s: an optional positive count (default `1`, so `-BK` is 1024) times an optional unit.
pub fn block_size_multiplier(spec: &str) -> Result<usize, Fault> {
    if let Some(size) = parse_block_size(spec) {
        return Ok(size);
    }
    Err(Fault::UsageNamed {
        message: format!(
            "hdu: invalid --block-size '{}'; expected a positive SIZE (e.g. 1, 512, 4096, 1K, 1KB, 1KiB, 1M)",
            human_sanitize_str(spec)
        ),
    })
}

pub fn bdu_check_utf8_slice(arg_no: usize, base_off: usize, slice: &[u8]) -> Result<(), Fault> {
    match validate_utf8(slice) {
        Ok(v) => v,
        Err(Malformed { at }) => {
            let bad: u8 = if at < slice.len() { slice[at] } else { 0 };
            return Err(Fault::UsageNamed {
                message: format!(
                    "hdu: argument {arg_no} is not valid UTF-8 (byte {}: 0x{bad:02x})",
                    base_off + at
                ),
            });
        }
    };
    Ok(())
}

/// Validates UTF-8 on every non-path option token/value in `raw_args` using original 1-based indices
/// before `normalize_short_eq_raw` splits `-X=value` pairs.
pub fn validate_raw_non_path_args(spec: &Spec, raw_args: &[Vec<u8>]) -> Result<(), Fault> {
    let mut i: usize = 0;
    let mut pending_text = false;
    let mut pending_path = false;
    while i < raw_args.len() {
        let arg_no = i + 1;
        let rb = &raw_args[i][..];
        i += 1;
        if os::target_os() == 2 {
            bdu_check_utf8_slice(arg_no, 0, rb)?;
        }
        if pending_path {
            pending_path = false;
            continue;
        }
        if pending_text {
            bdu_check_utf8_slice(arg_no, 0, rb)?;
            pending_text = false;
            continue;
        }
        if rb == b"--" {
            break;
        }
        if rb.len() > 2 && rb[0] == b'-' && rb[1] == b'-' {
            let eq = find_byte(rb, 2, rb.len(), b'=');
            bdu_check_utf8_slice(arg_no, 0, &rb[..eq])?;
            let prefix = &rb[..eq];
            let is_path_long = prefix == b"--export-json" || prefix == b"--import-file";
            if eq < rb.len() {
                if !is_path_long {
                    bdu_check_utf8_slice(arg_no, eq + 1, &rb[eq + 1..])?;
                }
            } else if is_path_long {
                pending_path = true;
            } else if is_value_long(spec, prefix) {
                pending_text = true;
            }
            continue;
        }
        if rb.len() > 1 && rb[0] == b'-' {
            let mut k: usize = 1;
            while k < rb.len() {
                let c = rb[k];
                if c >= 128 {
                    let w: usize = if (c & 0xE0) == 0xC0 {
                        2
                    } else if (c & 0xF0) == 0xE0 {
                        3
                    } else if (c & 0xF8) == 0xF0 {
                        4
                    } else {
                        rb.len() - k
                    };
                    let end: usize = if k + w <= rb.len() { k + w } else { rb.len() };
                    bdu_check_utf8_slice(arg_no, k, &rb[k..end])?;
                    break;
                }
                if is_value_short(spec, c) {
                    let is_path_short = c == b'o' || c == b'f';
                    if k + 1 < rb.len() {
                        if !is_path_short {
                            let start: usize = if k == 1 && rb[2] == b'=' { 3 } else { k + 1 };
                            bdu_check_utf8_slice(arg_no, start, &rb[start..])?;
                        }
                    } else if is_path_short {
                        pending_path = true;
                    } else {
                        pending_text = true;
                    }
                    break;
                }
                k += 1;
            }
        }
    }
    Ok(())
}

/// Splits `-X=value` for value-taking short options (e.g. `-E==z` -> `-E`, `=z`, `-o=FILE` -> `-o`, `FILE`)
/// in raw byte space before `--`.
pub fn normalize_short_eq_raw(spec: &Spec, raw_args: &[Vec<u8>]) -> Vec<Vec<u8>> {
    let mut out = Vec::with_capacity(raw_args.len());
    let mut after_dd = false;
    for i in 0..raw_args.len() {
        let rb = &raw_args[i][..];
        if !after_dd {
            if rb == b"--" {
                after_dd = true;
            } else if rb.len() >= 3 && rb[0] == b'-' && is_value_short(spec, rb[1]) && rb[2] == b'='
            {
                let mut head = Vec::with_capacity(2);
                head.extend_from_slice(&rb[..2]);
                let mut tail = Vec::with_capacity(rb.len() - 3);
                tail.extend_from_slice(&rb[3..]);
                out.push(head);
                out.push(tail);
                continue;
            }
        }
        out.push(raw_args[i].clone());
    }
    out
}

pub fn parse_raw_args(raw_args: &[Vec<u8>]) -> Result<AppOpts, Failure> {
    let spec = &SPEC;
    validate_raw_non_path_args(spec, raw_args)?;
    let norm = normalize_short_eq_raw(spec, raw_args);
    let (deref, deref_args) = resolve_deref_mode(spec, &norm);
    let c = match spec.parse(&norm).and_then(Cli::decode) {
        Ok(c) => c,
        Err(args::Stop::Version) => return Err(Fault::Version.into()),
        Err(args::Stop::Help) => return Err(Fault::Help.into()),
        Err(args::Stop::Error(message)) => return Err(Fault::UsageNamed { message }.into()),
    };
    if c.block_k && c.block_m {
        return Err(Fault::UsageNamed {
            message: "hdu: -k and -m cannot be combined".to_string(),
        }
        .into());
    }
    if c.block_bytes && (c.block_k || c.block_m) {
        return Err(Fault::UsageNamed {
            message: "hdu: -b cannot be combined with -k or -m".to_string(),
        }
        .into());
    }
    // `-B` names its own unit, so it never quietly overrides (or is overridden by) the fixed ones.
    if c.block_size.is_some() && (c.block_k || c.block_m || c.block_bytes || c.human) {
        return Err(Fault::UsageNamed {
            message: "hdu: -B/--block-size cannot be combined with -k, -m, -b, or -h".to_string(),
        }
        .into());
    }
    if c.summarize
        && let Some(d) = c.max_depth
    {
        return Err(Fault::UsageNamed {
            message: format!("hdu: summarizing (-s) conflicts with --max-depth={d}"),
        }
        .into());
    }
    let raw_paths = if c.paths.is_empty() {
        vec![b".".to_vec()]
    } else {
        c.paths.clone()
    };
    let paths: Vec<String> = raw_paths
        .iter()
        .map(|p| OsPath::from_bytes(p).display_safe())
        .collect();
    let path = paths[0].clone();
    let raw_path = raw_paths[0].clone();
    let min_bytes: usize = match &c.min_bytes {
        Some(v) => parse_size(v, c.si)?,
        None => 0,
    };
    let mut max_bytes: Option<usize> = None;
    let mut eff_min = min_bytes;
    if let Some(v) = &c.threshold {
        match parse_threshold(v, c.si)? {
            Threshold::Min { bytes } => {
                if bytes > eff_min {
                    eff_min = bytes;
                }
            }
            Threshold::Max { bytes } => {
                max_bytes = Some(bytes);
            }
        }
    }
    let sort = match &c.sort {
        Some(v) => parse_sort(v)?,
        None => SortKey::Size,
    };
    // `-B` scales whatever size the row carries and leaves disk allocation on, so it is not `-b`:
    // `-b` is apparent size at block size 1, while `-B1` is allocated bytes.
    let block = if let Some(spec) = &c.block_size {
        let size = block_size_multiplier(spec)?;
        BlockUnit::Blocks { size }
    } else if c.block_bytes {
        BlockUnit::Bytes
    } else if c.block_m {
        BlockUnit::MiB
    } else if c.block_k {
        BlockUnit::KiB
    } else if c.human || c.si {
        BlockUnit::Human
    } else {
        BlockUnit::KiB
    };
    let mut excludes: Vec<heme_walk::Glob> = Vec::new();
    for i in 0..c.exclude.len() {
        excludes.push(heme_walk::Glob::parse(&c.exclude[i]));
    }
    let scan = ScanOpts {
        one_file_system: c.one_file_system,
        exclude_caches: c.exclude_caches,
        exclude_kernfs: c.exclude_kernfs,
        threads: c.threads.unwrap_or(0),
        excludes,
        count_links: c.count_links,
        deref,
        deref_args,
        force_dt_unknown: false,
        show_progress: false,
        kern_dev: None,
        track_inodes: false,
        stat_workers: 1,
    };
    let report = ReportOpts {
        top: c.top,
        max_depth: c.max_depth,
        min_bytes: eff_min,
        max_bytes,
        apparent: c.apparent || c.block_bytes,
        by_ext: c.by_ext,
        flat: c.flat,
        tree_view: c.tree,
        paths_only: c.paths_only || c.print0,
        nul_delim: c.print0,
        si: c.si,
        scan_ms: 0,
        sort,
        summarize: c.summarize,
        total: c.total,
        block,
        separate_dirs: c.separate_dirs,
        inodes: c.inodes,
        show_time: c.time,
        skip_hl_dups: false,
    };
    let mode = resolve_output_mode(&c, true, paths.len());
    let export_file: Option<String> = c.export_json.as_ref().map(|p| p.display_safe());
    let import_file: Option<String> = c.import_file.as_ref().map(|p| p.display_safe());
    Ok(AppOpts {
        path,
        raw_path,
        paths,
        raw_paths,
        mode,
        export_file,
        import_file,
        raw_export_file: c.export_json,
        raw_import_file: c.import_file,
        read_only: c.read_only,
        scan,
        report,
    })
}

pub fn format_io_error(kind: sys::IoKind, path: &str) -> String {
    format!(
        "hdu: {}: {}",
        if path.is_empty() {
            "''".to_string()
        } else {
            human_sanitize_str(path)
        },
        kind.message()
    )
}

pub fn write_stdout_bytes(raw: &[u8]) -> Result<(), sys::IoError> {
    sys::Stdio::write_out(raw).map_err(|e| e.with_path("stdout"))
}

/// Whether `v` is a long option in `spec` that consumes the following argv word.
pub fn is_value_long(spec: &Spec, v: &[u8]) -> bool {
    spec.next_value_words(v) > 0
}

/// Whether `b` is a short option in `spec` that consumes a value.
pub fn is_value_short(spec: &Spec, b: u8) -> bool {
    let tok: [u8; 2] = [b'-', b];
    spec.next_value_words(&tok) > 0
}

/// Resolves GNU `du`'s `-H` / `-L` / `-P` flags using last-wins order across `norm` before `--`,
/// skipping values consumed by value-taking options. Returns `(deref, deref_args)`.
pub fn resolve_deref_mode(spec: &Spec, norm: &[Vec<u8>]) -> (bool, bool) {
    let mut deref = false;
    let mut deref_args = false;
    let mut i: usize = 0;
    while i < norm.len() {
        let rb = &norm[i][..];
        i += 1;
        if rb == b"--" {
            break;
        }
        if rb.len() > 2 && rb[0] == b'-' && rb[1] == b'-' {
            let eq = find_byte(rb, 2, rb.len(), b'=');
            let prefix = &rb[..eq];
            if eq == rb.len() && is_value_long(spec, prefix) {
                if i < norm.len() {
                    i += 1;
                }
            } else if prefix == b"--dereference" {
                deref = true;
                deref_args = false;
            } else if prefix == b"--dereference-args" {
                deref = false;
                deref_args = true;
            } else if prefix == b"--no-dereference" {
                deref = false;
                deref_args = false;
            }
            continue;
        }
        if rb.len() > 1 && rb[0] == b'-' {
            let mut k: usize = 1;
            while k < rb.len() {
                let ch = rb[k];
                if is_value_short(spec, ch) {
                    if k + 1 == rb.len() && i < norm.len() {
                        i += 1;
                    }
                    break;
                }
                if ch == b'L' {
                    deref = true;
                    deref_args = false;
                } else if ch == b'H' {
                    deref = false;
                    deref_args = true;
                } else if ch == b'P' {
                    deref = false;
                    deref_args = false;
                }
                k += 1;
            }
        }
    }
    (deref, deref_args)
}

/// Whether the bytes read so far begin an ncdu export: `true` once a non-whitespace byte is
/// seen (and it is `[`), `false` while the input is still all whitespace, and `Bad` the moment a
/// byte that cannot start one appears — `0x00` from `/dev/zero` is refused at byte 0, before a
/// megabyte of it is ever buffered.
pub fn ncdu_prefix_ok(data: &[u8]) -> Result<bool, NcduError> {
    let i = json::skip_ws(data, 0);
    if i >= data.len() {
        return Ok(false);
    }
    if data[i] != b'[' {
        return Err(NcduError {
            msg: "expected an ncdu JSON export beginning with '['".to_string(),
            at: i,
        });
    }
    Ok(true)
}

/// Reads `-f`'s source: stdin or a file, streaming and stopped at `NCDU_MAX_IMPORT_BYTES`.
pub fn read_ncdu_source_os(path: &OsPath) -> Result<Vec<u8>, Failure> {
    let too_big = |at| NcduError {
        msg: "input exceeds the 256 MiB ncdu import limit".to_string(),
        at,
    };
    let shown = path.display_safe();
    let named = |e: sys::IoError| e.with_path(&shown);
    let file = if path.is_dash() {
        None
    } else {
        let fd = sys::Fs::open(path, sys::OpenHow::Read)?;
        let size = sys::Fs::size(&fd).map_err(named)?;
        if size > NCDU_MAX_IMPORT_BYTES {
            return Err(too_big(size).into());
        }
        Some(fd)
    };
    let mut buf = Vec::with_capacity(65536);
    let mut checked = false;
    loop {
        if buf.len() > NCDU_MAX_IMPORT_BYTES {
            return Err(too_big(buf.len()).into());
        }
        let got = match &file {
            Some(fd) => sys::Fs::read_some(fd, &mut buf).map_err(named)?,
            None => sys::Stdio::read_in(&mut buf)?,
        };
        if got == 0 {
            return Ok(buf);
        }
        if !checked {
            checked = ncdu_prefix_ok(&buf)?;
        }
    }
}

pub fn emit_scan_diags(diags: &[ScanErrDiag]) {
    for i in 0..diags.len() {
        sys::Stdio::eprintln(&format!(
            "hdu: cannot access '{}': {}",
            human_sanitize_str(&diags[i].path),
            os::Errno {
                code: diags[i].code
            }
            .message()
        ));
    }
}

/// The tree `-f FILE` names, with how many milliseconds the import took.
pub fn load_import(opts: &AppOpts) -> Result<(Tree, usize), Failure> {
    let src = match &opts.raw_import_file {
        Some(p) => p.clone(),
        None => opts.import_file.as_deref().unwrap_or("-").into(),
    };
    let t0 = now_ns();
    let data = read_ncdu_source_os(&src)?;
    Ok((import_ncdu(&data[..])?, (now_ns() - t0) / 1_000_000))
}

/// The scan root's tree and its still-active scanner; the caller checks `root_errno`, so a root
/// that cannot be opened is reported the same way whether or not progress is drawn.
pub fn open_root_scan(opts: &AppOpts, with_progress: bool) -> (Tree, Scanner) {
    if with_progress {
        scan_tree_bytes_with_progress(&opts.raw_path[..], opts.scan.clone_opts())
    } else {
        Scanner::start_bytes(&opts.raw_path[..], opts.scan.clone_opts())
    }
}

pub fn write_info_out(s: &str) -> MainExit {
    match write_stdout_bytes(s.as_bytes()) {
        Ok(()) => MainExit::Code { code: 0 },
        Err(e) if e.kind == sys::IoKind::BrokenPipe => MainExit::BrokenPipe,
        Err(e) => {
            sys::Stdio::eprintln(&format_io_error(e.kind, "stdout"));
            MainExit::Code { code: 1 }
        }
    }
}

pub fn stdout_err_or_epipe(e: sys::IoError) -> Result<Option<u8>, sys::IoError> {
    if e.kind == sys::IoKind::BrokenPipe {
        return Err(e);
    }
    sys::Stdio::eprintln(&format_io_error(e.kind, "stdout"));
    Ok(Some(1))
}

/// Writes a finished report, propagating `BrokenPipe` to `main` and reporting other write errors as `Some(1)`.
pub fn write_stdout_or_fail(raw: &[u8]) -> Result<Option<u8>, sys::IoError> {
    match write_stdout_bytes(raw) {
        Ok(()) => Ok(None),
        Err(e) => stdout_err_or_epipe(e),
    }
}

/// Writes an unbounded listing as it is rendered, propagating `BrokenPipe` to `main`.
pub fn stream_listing(
    tree: &Tree,
    opts: ReportOpts,
    paths: bool,
) -> Result<Option<u8>, sys::IoError> {
    let mut ob = StdoutWriter::new();
    let rendered = if paths {
        render_paths_stream(tree, opts, &mut ob)
    } else {
        render_tree_stream(tree, opts, &mut ob)
    };
    match rendered.and_then(|()| ob.flush()) {
        Ok(()) => Ok(None),
        Err(e) => stdout_err_or_epipe(e),
    }
}

pub fn should_show_progress(opts: &AppOpts, stderr_tty: bool) -> bool {
    stderr_tty
        && !matches!(opts.mode, OutputMode::Json)
        && !matches!(opts.mode, OutputMode::Paths)
        && !(matches!(opts.mode, OutputMode::ExportNcdu)
            && opts.export_file.as_deref().unwrap_or("-") == "-")
}

pub fn should_use_tui(opts: &AppOpts) -> bool {
    matches!(opts.mode, OutputMode::Auto) && sys::Stdio::is_tty(0) && sys::Stdio::is_tty(1)
}

/// Probes real `fd 0` while still in cooked (`ICANON`) mode
/// before opening the alternate-screen TUI. When `script` wraps `bdu` with `</dev/null`,
/// `script` attaches a PTY to `fd 0` and `fd 1` (`isatty(0) && isatty(1)`) and immediately queues
/// `VEOF` (`Ctrl-D`). Detecting that zero-length canonical EOF (or `Ctrl-D` / `NUL`) falls back
/// cleanly to non-TUI output, while any genuine type-ahead byte is forwarded into `run_tui`.
pub fn probe_stdin_tty_eof() -> (bool, Option<u8>) {
    if os::term_poll(0, os::POLLIN, 15) <= 0 {
        return (false, None);
    }
    let mut one = [0];
    match os::Libc::read(0, &mut one) {
        Err(_) => (false, None),
        Ok(got) if got <= 0 => (true, None),
        Ok(_) if matches!(one[0], 0 | 4) => (true, None),
        Ok(_) => (false, Some(one[0])),
    }
}

pub fn needs_ext_du(opts: ReportOpts) -> bool {
    opts.separate_dirs || opts.inodes || opts.show_time
}

pub fn can_use_streaming_summary(opts: &AppOpts, want_tui: bool) -> bool {
    if want_tui
        || opts.import_file.is_some()
        || matches!(opts.mode, OutputMode::ExportNcdu)
        || opts.report.tree_view
        || opts.scan.deref_args
        || needs_ext_du(opts.report)
    {
        return false;
    }
    let eff: Option<usize> = match opts.mode {
        OutputMode::Paths => opts.report.top,
        _ => Some(opts.report.top.unwrap_or(20)),
    };
    match eff {
        Some(k) => k <= TOP_K_FAST_CAP,
        None => false,
    }
}

/// Multi-operand run: each root is a full Tree (shared hardlink set), then the active view is
/// rendered over the whole forest. `-o` has no single root to export, so it is refused by name.
pub fn run_forest_opts(opts: &AppOpts) -> Result<u8, sys::IoError> {
    if matches!(opts.mode, OutputMode::ExportNcdu) {
        sys::Stdio::eprintln("hdu: -o/--export-json accepts exactly one path");
        return Ok(2);
    }
    let forest = if opts.raw_paths.len() == opts.paths.len() {
        scan_forest(&opts.raw_paths, &opts.scan.clone_opts())?
    } else {
        let mut rawp = Vec::with_capacity(opts.paths.len());
        for k in 0..opts.paths.len() {
            let mut b = Vec::with_capacity(opts.paths[k].len());
            b.extend_from_slice(opts.paths[k].as_bytes());
            rawp.push(b);
        }
        scan_forest(&rawp, &opts.scan.clone_opts())?
    };
    let mut errs: usize = 0;
    for i in 0..forest.trees.len() {
        emit_scan_diags(&forest.trees[i].diag_errors);
        errs += forest.trees[i].error_count;
    }
    let mut out = Vec::with_capacity(8192);
    match opts.mode {
        OutputMode::Json => {
            render_forest_json(&forest, opts.report, &mut out);
        }
        OutputMode::Paths => {
            render_forest_paths(&forest, opts.report, &mut out);
        }
        OutputMode::Du => {
            if needs_ext_du(opts.report) {
                render_forest_du_ext(&forest, opts.report, &mut out);
            } else {
                render_forest_du(&forest, opts.report, &mut out);
            }
        }
        OutputMode::Human | OutputMode::Auto | OutputMode::ExportNcdu => {
            render_forest_human(&forest, opts.report, &mut out);
        }
    }
    if let Some(code) = write_stdout_or_fail(&out[..])? {
        return Ok(code);
    }
    // A root that never opened was reported as it was reached; the run still fails, so a script
    // that asked for several paths sees a non-zero exit even though the others printed.
    if errs > 0 || forest.failed > 0 {
        Ok(1)
    } else {
        Ok(0)
    }
}

pub fn run_with_raw_args(raw_args: &[Vec<u8>]) -> Result<u8, Failure> {
    let mut opts = parse_raw_args(raw_args)?;
    if opts.paths.len() > 1 && opts.import_file.is_none() {
        return Ok(run_forest_opts(&opts)?);
    }
    let mut want_tui = should_use_tui(&opts);
    let mut init_byte: Option<u8> = None;
    if want_tui {
        let (at_eof, pre) = probe_stdin_tty_eof();
        if at_eof {
            want_tui = false;
        } else {
            init_byte = pre;
        }
    }
    opts.scan.show_progress = !want_tui && should_show_progress(&opts, sys::Stdio::is_tty(2));
    let streaming = can_use_streaming_summary(&opts, want_tui);
    let tried_du_sum = streaming
        && matches!(opts.mode, OutputMode::Du)
        && (opts.report.summarize || opts.report.max_depth == Some(0))
        && can_fast_du_summarize(&opts.scan);
    if tried_du_sum {
        let fopts = FastSumOpts {
            threads: opts.scan.threads,
            apparent: opts.report.apparent,
            count_links: opts.scan.count_links,
            one_file_system: opts.scan.one_file_system,
        };
        if let Some(res) =
            try_scan_du_summarize_linux(&opts.raw_path[..], fopts, &opts.scan.excludes[..])
        {
            return Ok(emit_fast_du_sum(&res, opts.report)?);
        }
    }
    let mut out = Vec::with_capacity(8192);
    if streaming {
        let mut scan_rep = opts.report;
        if matches!(opts.mode, OutputMode::Du) {
            scan_rep.top = Some(0);
        } else if matches!(opts.mode, OutputMode::Json)
            || (!opts.report.flat
                && (matches!(opts.mode, OutputMode::Human)
                    || matches!(opts.mode, OutputMode::Auto)))
        {
            scan_rep.skip_hl_dups = true;
        }
        let fast_rep: Option<SummaryReport> = if !tried_du_sum
            && can_fast_du_summarize(&opts.scan)
            && matches!(scan_rep.sort, SortKey::Size)
        {
            try_scan_summary_linux(
                &opts.raw_path[..],
                &opts.scan,
                scan_rep,
                matches!(opts.mode, OutputMode::Du),
            )
        } else {
            None
        };
        let rep_res = match fast_rep {
            Some(r) => Ok(r),
            None => scan_summary_bytes(&opts.raw_path[..], opts.scan.clone_opts(), scan_rep),
        };
        let rep = match rep_res {
            Ok(r) => r,
            Err(code) => {
                let e = sys::io_of(code, &opts.path);
                // `--json` promises a JSON document on stdout: a root that cannot be opened still
                // answers one that names the failure, and the non-zero exit says it failed.
                if matches!(opts.mode, OutputMode::Json) {
                    render_json_root_error(&opts.path, &e.kind.message(), &mut out);
                    if let Some(code) = write_stdout_or_fail(&out[..])? {
                        return Ok(code);
                    }
                    return Ok(1);
                }
                return Err(e.into());
            }
        };
        let json_root_err = matches!(opts.mode, OutputMode::Json) && rep.root_open_errno != 0;
        if !json_root_err {
            emit_scan_diags(&rep.diag_errors);
        }
        opts.report.scan_ms = rep.scan_ms;
        match opts.mode {
            OutputMode::ExportNcdu => {}
            OutputMode::Json => {
                if json_root_err {
                    render_json_root_error(
                        &opts.path,
                        &sys::io_of(rep.root_open_errno, &opts.path).kind.message(),
                        &mut out,
                    );
                } else {
                    render_json_summary(&rep, opts.report, &mut out);
                }
            }
            OutputMode::Paths => {
                render_paths_summary(&rep, opts.report, &mut out);
            }
            OutputMode::Human | OutputMode::Auto => {
                render_human_summary(&rep, opts.report, &mut out);
            }
            OutputMode::Du => {
                render_du_summary(&rep, opts.report, opts.report.total, &mut out);
            }
        }
        if let Some(code) = write_stdout_or_fail(&out[..])? {
            return Ok(code);
        }
        return Ok(if rep.error_count > 0 { 1 } else { 0 });
    }
    let imported = opts.import_file.is_some();
    if want_tui {
        let mut st = BrowserState::new(BrowserOpts {
            apparent: opts.report.apparent,
            si: opts.report.si,
            read_only: opts.read_only || imported,
            imported,
        });
        let snapshot: Option<Tree> = if imported {
            let (t, _ms) = load_import(&opts)?;
            Some(t)
        } else {
            None
        };
        return Ok(run_tui(
            snapshot,
            &mut st,
            &opts.path,
            &opts.raw_path,
            &opts.scan,
            init_byte,
        )?);
    }
    let (mut tree, mut sc, import_ms) = if imported {
        let (t, ms) = load_import(&opts)?;
        (t, Scanner::idle(), ms)
    } else {
        let (t, s) = open_root_scan(&opts, opts.scan.show_progress);
        if s.root_errno != 0 && !s.root_open_only {
            let e = sys::io_of(s.root_errno, &opts.path);
            if matches!(opts.mode, OutputMode::Json) {
                render_json_root_error(&opts.path, &e.kind.message(), &mut out);
                if let Some(code) = write_stdout_or_fail(&out[..])? {
                    return Ok(code);
                }
                return Ok(1);
            }
            return Err(e.into());
        }
        (t, s, 0)
    };
    if sc.is_active() {
        sc.scan_all(&mut tree);
    }
    tree.finalize_hardlinks();
    let json_root_err = matches!(opts.mode, OutputMode::Json) && sc.root_open_only;
    if !json_root_err {
        emit_scan_diags(&tree.diag_errors);
    }
    opts.report.scan_ms = if imported { import_ms } else { sc.elapsed_ms };
    if matches!(opts.mode, OutputMode::ExportNcdu) {
        let dst = match &opts.raw_export_file {
            Some(p) => p.clone(),
            None => opts.export_file.as_deref().unwrap_or("-").into(),
        };
        export_ncdu_to_os(&tree, wall_secs(), &dst)?;
        return Ok(if tree.error_count > 0 { 1 } else { 0 });
    }
    // The two views with no bound on their row count are written as they are rendered, so a
    // million leaves cost one line of buffer instead of the whole document.
    let streamed = matches!(opts.mode, OutputMode::Paths)
        || (matches!(opts.mode, OutputMode::Human) && opts.report.tree_view);
    let io: Option<u8> = if streamed {
        stream_listing(&tree, opts.report, matches!(opts.mode, OutputMode::Paths))?
    } else {
        match opts.mode {
            OutputMode::ExportNcdu => {}
            OutputMode::Json => {
                if json_root_err {
                    render_json_root_error(
                        &opts.path,
                        &sys::io_of(sc.root_errno, &opts.path).kind.message(),
                        &mut out,
                    );
                } else {
                    render_json(&tree, opts.report, &mut out);
                }
            }
            OutputMode::Paths => {}
            OutputMode::Human | OutputMode::Auto => {
                render_human(&tree, opts.report, &mut out);
            }
            OutputMode::Du => {
                if needs_ext_du(opts.report) {
                    let _ = render_du_tree_ext(&tree, opts.report, opts.report.total, &mut out);
                } else {
                    render_du_tree(&tree, opts.report, opts.report.total, &mut out);
                }
            }
        }
        write_stdout_or_fail(&out[..])?
    };
    if let Some(code) = io {
        return Ok(code);
    }
    if tree.error_count > 0 { Ok(1) } else { Ok(0) }
}

pub fn emit_fast_du_sum(res: &FastSumResult, report: ReportOpts) -> Result<u8, sys::IoError> {
    if !res.diags.is_empty() {
        emit_scan_diags(&res.diags);
    }
    let mut out = Vec::with_capacity(res.clean_raw.len() + 64);
    if size_ok(res.total, report) {
        push_du_size(&mut out, res.total, report.block, report.si);
        out.push(9);
        out.extend_from_slice(&res.clean_raw[..]);
        out.push(10);
    }
    if report.total {
        push_du_size(&mut out, res.total, report.block, report.si);
        out.extend_from_slice(b"\ttotal\n");
    }
    if let Some(code) = write_stdout_or_fail(&out[..])? {
        return Ok(code);
    }
    if res.errors > 0 { Ok(1) } else { Ok(0) }
}

/// Seconds since 1970.
fn wall_secs() -> i64 {
    let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    since.map_or(0, |d| d.as_secs() as i64)
}

/// Runs the program and returns its exit status.
pub fn main_with(raw_args: &[Vec<u8>], sigpipe: sys::SigpipeGuard) -> u8 {
    let usage = |text: &str| {
        sys::Stdio::eprintln(text);
        MainExit::Code { code: 2 }
    };
    let outcome = match run_with_raw_args(raw_args) {
        Ok(code) => MainExit::Code { code },
        Err(Failure::Fault(Fault::Help)) => write_info_out(usage_text()),
        Err(Failure::Fault(Fault::Version)) => write_info_out(&format!("{VERSION}\n")),
        Err(Failure::Fault(Fault::UsageNamed { message })) => usage(message.trim()),
        Err(Failure::BadSize(BadSize { text })) => usage(&format!(
            "hdu: invalid size '{}'",
            human_sanitize_str(&text)
        )),
        Err(Failure::Ncdu(NcduError { msg, at })) => {
            usage(&format!("hdu: ncdu parse error at byte {at}: {msg}"))
        }
        // A closed stdout pipe re-raises SIGPIPE when inherited as default (exit 141, silent);
        // under SIG_IGN or for any other I/O error, prints diagnostics and exits 1 like GNU du.
        Err(Failure::Io(sys::IoError { kind, path })) => {
            if kind == sys::IoKind::BrokenPipe {
                MainExit::BrokenPipe
            } else {
                sys::Stdio::eprintln(&format_io_error(kind, &path));
                MainExit::Code { code: 1 }
            }
        }
    };
    match outcome {
        MainExit::BrokenPipe => {
            sigpipe.reraise();
            sys::Stdio::eprintln(&format_io_error(sys::IoKind::BrokenPipe, "stdout"));
            1
        }
        MainExit::Code { code } => code,
    }
}
