//! A recursive searcher with ripgrep's contract. Plain patterns keep the literal SIMD path; regex
//! patterns compile once through `heme-regex`'s DFA.
use crate::*;

/// Whether POSIX `st_mode` identifies a readable stream (`S_IFIFO`, `S_IFREG`, or `S_IFSOCK`).
/// Character devices such as `/dev/null` and terminals return `false` so `bgrep pat </dev/null` searches `.`.
pub fn mode_is_stdin_source(mode: u16) -> bool {
    let kind = mode & 0xF000;
    kind == 0x1000 || kind == 0x8000 || kind == 0xC000
}

/// Whether fd 0 should be read implicitly when no path is given on the command line.
pub fn stdin_is_readable() -> bool {
    if sys::Stdio::is_tty(0) {
        return false;
    }
    let mut st = sys::zero_stat();
    let ok = (|| -> Result<bool, os::Errno> { Ok(os::Libc::fstat(0, &mut st)? == 0) })()
        .unwrap_or(false);
    ok && mode_is_stdin_source(sys::stat_mode(st))
}

/// Stats a CLI root following symlinks and Linux procfs magic links (e.g. `/dev/fd/63` from `<(...)`).
pub fn stat_root_mode(root: &[u8]) -> Result<u16, os::Errno> {
    stat_root_mode_bytes(root)
}

pub fn is_single_file_root(opts: &Options) -> bool {
    if opts.implicit_root || opts.roots.len() != 1 {
        return false;
    }
    let root = &opts.roots[0][..];
    if root == b"-" {
        return true;
    }
    (|| -> Result<bool, os::Errno> { Ok((stat_root_mode(root)? & 0xF000) != 0x4000) })()
        .unwrap_or(false)
}

/// ripgrep's memory-map choice for this run, settled once so every named file shares it. macOS
/// (`target_os` `1`) never maps (grep-searcher's `MmapChoice::open`); elsewhere `--mmap` and
/// `--no-mmap` decide, and by default ripgrep maps only when it is given at most 10 paths and
/// every one is a regular file (`HiArgs`), so stdin, a directory or an 11th path turns it off.
pub fn mmap_for_run(opts: &Options, target_os: u8) -> MmapMode {
    if target_os == 1 {
        return MmapMode::Never;
    }
    match opts.mmap {
        MmapMode::Always => MmapMode::Always,
        MmapMode::Never => MmapMode::Never,
        MmapMode::Auto => {
            let all_files = !opts.implicit_root
                && opts.roots.len() <= 10
                && ('scan: {
                    for ri in 0..opts.roots.len() {
                        let regular = (|| -> Result<bool, os::Errno> {
                            Ok((stat_root_mode(&opts.roots[ri][..])? & 0xF000) == 0x8000)
                        })()
                        .unwrap_or(false);
                        if !regular {
                            break 'scan false;
                        }
                    }
                    true
                });
            if all_files {
                MmapMode::Always
            } else {
                MmapMode::Never
            }
        }
    }
}

/// Whether `TERM` disables `--color=auto` on `target_os`: `TERM=dumb` always disables color,
/// while an unset `TERM` disables color on Unix but stays enabled on Windows (`2u8`), where
/// Windows Terminal and PowerShell leave `TERM` unset by default.
pub fn term_disables_color(term: Option<&str>, target_os: u8) -> bool {
    match term {
        Some(t) => t == "dumb",
        None => target_os != 2,
    }
}

/// Whether a match is coloured under `--color=auto`, matching `rg --color=auto`: a pipe never
/// colors (even with `CLICOLOR_FORCE`), while a TTY colors only when `NO_COLOR` is unset,
/// `CLICOLOR` is not `0`, and `TERM` is not `dumb` (with unset `TERM` allowed on Windows).
pub fn color_on(opts: &Options) -> bool {
    match opts.color {
        sys::ColorMode::Never => false,
        sys::ColorMode::Always => {
            let _ = sys::enable_vt_if_console(1);
            true
        }
        sys::ColorMode::Auto => {
            let no_color = sys::Env::var("NO_COLOR").is_some();
            let clicolor_off = match sys::Env::var("CLICOLOR") {
                Some(v) => v == "0",
                None => false,
            };
            let term_off = term_disables_color(sys::Env::var("TERM").as_deref(), os::target_os());
            if !no_color && !clicolor_off && !term_off && sys::Stdio::is_tty(1) {
                // Only touch the real Win32 console when stdout is one: `enable_vt_if_console`
                // probes the actual handle, so piped and fake-`Stdio` tests stay deterministic.
                sys::enable_vt_if_console(1)
            } else {
                false
            }
        }
    }
}

/// Resolves stdout buffering: `--line-buffered` or an interactive TTY flushes immediately.
pub fn sink_mode_for(opts: &Options) -> SinkMode {
    match opts.buffer {
        BufferMode::Line => SinkMode::LineFlush,
        BufferMode::Block => SinkMode::Flush,
        BufferMode::Auto => {
            if sys::Stdio::is_tty(1) {
                SinkMode::LineFlush
            } else {
                SinkMode::Flush
            }
        }
    }
}

/// Strips a leading `./` (or `.\\` on Windows) emitted by walking an implicit `.` root so output matches `rg`;
/// raw bytes in, raw bytes out, never a lossy decode.
pub fn display_path_bytes_for(path: &[u8], strip_dot: bool, target_os: u8) -> Vec<u8> {
    if strip_dot
        && path.len() >= 2
        && path[0] == b'.'
        && (path[1] == b'/' || (target_os == 2 && path[1] == b'\\'))
    {
        path_bytes(&path[2..])
    } else {
        path_bytes(path)
    }
}

pub fn display_path_bytes(path: &[u8], strip_dot: bool) -> Vec<u8> {
    display_path_bytes_for(path, strip_dot, os::target_os())
}

/// Translates `bgrep`'s flags into `walk.Options`, flipping `--glob` entries into `excludes`.
pub fn walk_opts(
    roots: &[String],
    opts: &Options,
    gitignore: walker::GitIgnorePolicy,
) -> walker::Options {
    let mut wo = walker::Options::new(roots);
    wo.hidden = opts.hidden;
    wo.no_ignore = opts.no_ignore;
    wo.gitignore = gitignore;
    wo.max_depth = opts.max_depth.unwrap_or(0);
    wo.enter_git = true;
    // A metadata sort orders files by a time only `stat` knows, so the walk itself stays unsorted.
    wo.sorted = opts.is_sorted() && !opts.stop_on_match() && !opts.sorts_by_time();
    // Each ignore source's switch travels with the walk: the walkers consult `ignore` when they
    // load a directory's .ignore/.gitignore/.git/info/exclude rules.
    wo.ignore = ignore_opts(opts);
    if !opts.no_ignore && !opts.no_ignore_vcs && !opts.no_ignore_global {
        wo.global_ignore = walker::resolve_global_ignore_env();
    }
    wo.excludes = walk_excludes(&opts.globs);
    wo
}

pub fn copy_glob(g: &walker::Glob, negated: bool) -> walker::Glob {
    walker::Glob {
        pattern: g.pattern.clone(),
        negated,
        dir_only: g.dir_only,
        anchored: g.anchored,
        case_insensitive: g.case_insensitive,
        brace_pattern: Vec::new(),
        brace_variants: Vec::new(),
    }
}

pub fn walk_excludes(globs: &[walker::Glob]) -> Vec<walker::Glob> {
    let mut out = Vec::with_capacity(globs.len());
    for g in globs {
        if g.pattern.is_empty() {
            continue;
        }
        out.push(copy_glob(g, !g.negated));
    }
    out
}

/// A deep copy of a glob list: `Glob` owns its pattern text, so `Options` copies are explicit.
pub fn clone_globs(globs: &[walker::Glob]) -> Vec<walker::Glob> {
    let mut out = Vec::with_capacity(globs.len());
    for g in globs {
        out.push(copy_glob(g, g.negated));
    }
    out
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Totals {
    pub searches: usize,
    pub matched_files: usize,
    pub bytes: usize,
    pub lines: usize,
    pub matches: usize,
    pub bytes_printed: usize,
    pub elapsed_ns: usize,
}

impl Totals {
    pub fn add(&mut self, other: Totals) {
        self.searches += other.searches;
        self.matched_files += other.matched_files;
        self.bytes += other.bytes;
        self.lines += other.lines;
        self.matches += other.matches;
        self.bytes_printed += other.bytes_printed;
        self.elapsed_ns += other.elapsed_ns;
    }
}

/// Reads newline-separated patterns from `-f`/`--file` sources (`-` reads stdin once).
pub fn load_pattern_files(opts: &mut Options) -> Result<bool, Fault> {
    let mut used_stdin = false;
    let mut raw = Vec::with_capacity(4096);
    let use_raw = opts.raw_pattern_files.len() == opts.pattern_files.len();
    let count: usize = if use_raw {
        opts.raw_pattern_files.len()
    } else {
        opts.pattern_files.len()
    };
    for idx in 0..count {
        let pf_os = if use_raw {
            opts.raw_pattern_files[idx].clone()
        } else {
            path::OsPath::from_str(&opts.pattern_files[idx])
        };
        let pf_shown = pf_os.display_safe();
        raw.clear();
        if pf_os.is_dash() {
            used_stdin = true;
            let fd0 = os::stdin_fd();
            let ok = match (|| -> Result<bool, os::Errno> {
                loop {
                    if os::read_from_fd(&mut raw, &fd0, 4096)? == 0 {
                        break;
                    }
                }
                Ok(true)
            })() {
                Ok(v) => v,
                Err(os::Errno { code }) => {
                    return Err(Fault::Usage {
                        msg: fmt_errno_msg("<stdin>".as_bytes(), code),
                    });
                }
            };
            let _ = ok;
        } else {
            let fd = match os::open_bytes(pf_os.view_of(), os::O_RDONLY, 0) {
                Ok(v) => v,
                Err(os::Errno { code }) => {
                    return Err(Fault::Usage {
                        msg: fmt_errno_msg(pf_shown.as_bytes(), code),
                    });
                }
            };

            let ok = match (|| -> Result<bool, os::Errno> {
                loop {
                    if os::read_from_fd(&mut raw, &fd, 4096)? == 0 {
                        break;
                    }
                }
                Ok(true)
            })() {
                Ok(v) => v,
                Err(os::Errno { code }) => {
                    return Err(Fault::Usage {
                        msg: fmt_errno_msg(pf_shown.as_bytes(), code),
                    });
                }
            };
            let _ = ok;
        }
        let v = &raw[..];
        let shown = if pf_os.is_dash() {
            "<stdin>".to_string()
        } else {
            pf_shown
        };
        let mut lo: usize = 0;
        while lo < v.len() {
            let nl = find_byte(v, lo, v.len(), NL);
            let mut hi = nl;
            if hi > lo && v[hi - 1] == 13 {
                hi -= 1;
            }
            let pat = match text::from_utf8_slice(&v[lo..hi]) {
                Ok(v) => v,
                Err(Malformed { .. }) => {
                    return Err(Fault::Usage {
                        msg: format!("hgrep: {shown}: found invalid UTF-8 in pattern"),
                    });
                }
            };
            opts.patterns.push(pat);
            if nl >= v.len() {
                break;
            }
            lo = nl + 1;
        }
    }
    if !opts.patterns.is_empty() {
        opts.query = opts.patterns[0].clone();
    }
    opts.ignore_case = resolve_case(opts.case_mode, &opts.patterns[..], opts.fixed, opts.engine);
    Ok(used_stdin)
}

/// The output buffer's size: a typical `write(2)` and small enough to stay in cache.
pub const OUT_CHUNK: usize = io::STDOUT_BUFFER_BYTES;

/// Sends what the output buffer holds and empties it.
pub fn flush(out: &mut Vec<u8>) -> Result<(), os::Errno> {
    if !out.is_empty() {
        os::write_raw_all(1, &out[..])?;
        out.clear();
    }
    Ok(())
}

/// Writes `data` through `sink`, bypassing the copy when `data` is already at least `OUT_CHUNK`.
pub fn write_bytes(sink: &mut Vec<u8>, data: &[u8]) -> Result<(), os::Errno> {
    if data.len() >= OUT_CHUNK {
        flush(sink)?;
        os::write_raw_all(1, data)?;
    } else if !data.is_empty() {
        sink.extend_from_slice(data);
        if sink.len() >= OUT_CHUNK {
            flush(sink)?;
        }
    }
    Ok(())
}

pub fn record_hit(totals: &mut Totals, h: FileHit) -> bool {
    totals.searches += 1;
    totals.bytes += h.searched;
    totals.lines += h.matched_lines;
    totals.matches += h.matches;
    totals.bytes_printed += h.bytes_printed;
    totals.elapsed_ns += h.elapsed_ns;
    // `--files-without-match` inverts only what is printed: a file that held matches is still one
    // that "contained matches", exactly what `rg --files-without-match --stats` counts.
    if h.matched_lines > 0 {
        totals.matched_files += 1;
    }
    h.matched
}

/// Mutable search status (`had_error` produces exit code `2` unless `quiet && matched`, matching `rg`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct RunResult {
    pub matched: bool,
    pub had_error: bool,
    pub quiet: bool,
}

pub fn exit_code_for(res: RunResult) -> u8 {
    if res.quiet && res.matched {
        0
    } else if res.had_error {
        2
    } else if res.matched {
        0
    } else {
        1
    }
}

/// Counts one search unit's errno as an error and reports it like `rg`, unless it is `EPIPE`,
/// which stops the whole run at once.
pub fn note_unit_errno(
    shown: &str,
    opts: &Options,
    code: i32,
    status: &mut RunResult,
) -> Result<(), os::Errno> {
    if code == os::EPIPE {
        return Err(os::Errno { code });
    }
    status.had_error = true;
    if !opts.no_messages {
        sys::Stdio::eprintln(&fmt_errno_msg(shown.as_bytes(), code));
    }
    Ok(())
}

/// Records one search unit's hit; a unit that could not be searched matched nothing.
pub fn admit_unit(hit: Option<FileHit>, totals: &mut Totals) -> bool {
    match hit {
        None => false,
        Some(h) => record_hit(totals, h),
    }
}

pub fn search_one_seq(
    path: &[u8],
    opts: &Options,
    e: &Engine,
    color: bool,
    origin: PathOrigin,
    totals: &mut Totals,
    status: &mut RunResult,
    scratch: &mut Vec<u8>,
    sink: &mut Vec<u8>,
    ctx: &mut Ctx,
    sink_mode: SinkMode,
) -> Result<bool, SearchError> {
    let hit: Option<FileHit> = match (|| -> Result<Option<FileHit>, SearchError> {
        // `-z`: an explicit compressed file (or non-regular FIFO routed to `ZIP_ERR_NOT_REGULAR`)
        // goes through `search_compressed_path`; plain regular files take `search_file`.
        if opts.search_zip && zip_file_is_compressed(path) {
            Ok(Some(search_compressed_path(
                path,
                opts,
                e,
                color,
                file_shape(opts),
                sink,
                ctx,
                sink_mode,
            )?))
        } else {
            Ok(Some(search_file(
                path, opts, e, color, origin, scratch, sink, ctx, sink_mode,
            )?))
        }
    })() {
        Ok(v) => v,
        Err(SearchError::Errno(os::Errno { code })) => {
            note_unit_errno(&path_lossy(path), opts, code, status)?;
            None
        }
        Err(e) => return Err(e),
    };
    Ok(admit_unit(hit, totals))
}

pub fn run_stdin(
    opts: &Options,
    e: &Engine,
    color: bool,
    totals: &mut Totals,
    status: &mut RunResult,
    scratch: &mut Vec<u8>,
    sink: &mut Vec<u8>,
    ctx: &mut Ctx,
    sink_mode: SinkMode,
) -> Result<bool, SearchError> {
    let hit: Option<FileHit> = match (|| -> Result<Option<FileHit>, SearchError> {
        Ok(Some(search_stdin(
            opts, e, color, scratch, sink, ctx, sink_mode,
        )?))
    })() {
        Ok(v) => v,
        Err(SearchError::Errno(os::Errno { code })) => {
            note_unit_errno("<stdin>", opts, code, status)?;
            None
        }
        Err(e) => return Err(e),
    };
    Ok(admit_unit(hit, totals))
}

/// What a metadata-sorted run (`--sort modified|accessed|created`) found, for its exit code.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct TimeSortOutcome {
    pub matched: bool,
    pub had_error: bool,
}

/// One path awaiting a metadata order: the path it prints and opens, where it came from, and the
/// `(sec, nsec)` time it sorts by (split so neither part is ever multiplied and overflow-trapped).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SortEntry {
    pub path: Vec<u8>,
    pub origin: PathOrigin,
    pub when_sec: i64,
    pub when_nsec: i64,
}

/// `st_mtim`, `st_atim`, or `st_birthtim` of `st` as `(sec, nsec)`. A platform whose `stat`
/// carries no birth time (Linux) orders `created` by `st_ctim`, the closest stamp it does carry.
pub fn stat_time(st: sys::CStat, key: SortKey) -> (i64, i64) {
    let t = match key {
        SortKey::Accessed => sys::stat_atime(st),
        // Linux's `stat` has no creation time.
        SortKey::Created => sys::stat_birth(st).unwrap_or_else(|| sys::stat_ctime(st)),
        _ => sys::stat_mtime(st),
    };
    (t.sec, t.nsec)
}

/// Ascending `(sec, nsec)` order, then path, so equal times stay deterministic.
pub fn time_entry_cmp(a: &SortEntry, b: &SortEntry) -> Ordering {
    let by_sec = a.when_sec.cmp(&b.when_sec);
    let by_time = if matches!(by_sec, Ordering::Equal) {
        a.when_nsec.cmp(&b.when_nsec)
    } else {
        by_sec
    };
    if matches!(by_time, Ordering::Equal) {
        path_cmp(&a.path[..], &b.path[..])
    } else {
        by_time
    }
}

/// `stat(path)` following symlinks into `st`, by raw path bytes.
pub fn stat_of(path: &[u8], st: &mut sys::CStat) -> Result<bool, os::Errno> {
    *st = stat_at_bytes(path, 0)?;
    Ok(true)
}

/// Adds every file under `root` (a directory) to `entries`. The traversal is the live walker run
/// in `--files` mode (NUL-separated into a buffer), so `-L`, `-d`, `--ignore-file`,
/// `--no-ignore-parent`, globs, types and `--max-filesize` are exactly a search's filters — no
/// second walk to drift. Each path is then `stat`ed for its time; a failed `stat` is an error.
pub fn collect_time_entries(
    root: &[u8],
    opts: &Options,
    key: SortKey,
    entries: &mut Vec<SortEntry>,
    had_error: &mut bool,
) {
    let mut wopts = copy_options(opts);
    wopts.mode = Mode::Files;
    wopts.quiet = false;
    wopts.null_sep = true;
    wopts.path_separator = None;
    wopts.sort_mode = SortMode::None;
    wopts.limit = None;
    let engine = match Engine::new(&wopts) {
        Ok(v) => v,
        Err(heme_regex::Refused { .. }) => {
            return;
        }
    };
    let mut totals = Totals::default();
    let mut sink = Vec::new();
    let mut ctx = Ctx::new(0, 0);
    let prefix_mode = if opts.implicit_root {
        RootPrefix::StripDot
    } else {
        RootPrefix::Keep
    };
    // The walk behind a time sort takes the same `walk.Options` a search does, so `-g '!sub/'`, the
    // global ignore file, `-d`, hidden, types and `--max-filesize` filter the sorted run too.
    let wo = walk_opts(&[path_lossy(root)], opts, gitignore_policy(opts));
    let res = match par_search_dir(
        root,
        prefix_mode,
        wo.global_ignore.as_ref(),
        &wo.excludes[..],
        &wopts,
        &engine,
        false,
        1,
        SinkMode::Buffer,
        &mut totals,
        &mut sink,
        &mut ctx,
    ) {
        Ok(v) => v,
        Err(os::Errno { .. }) => {
            *had_error = true;
            return;
        }
    };
    if res.had_error {
        *had_error = true;
    }
    let data = &sink[..];
    let mut at: usize = 0;
    while at < data.len() {
        let end = find_byte(data, at, data.len(), 0);
        if end > at {
            let p = path_bytes(&data[at..end]);
            let mut st = sys::zero_stat();
            let here = match (|| -> Result<bool, os::Errno> {
                stat_of(&p[..], &mut st)?;
                Ok(true)
            })() {
                Ok(v) => v,
                Err(os::Errno { code }) => {
                    *had_error = true;
                    if !opts.no_messages {
                        sys::Stdio::eprintln(&fmt_errno_msg(&p[..], code));
                    }
                    false
                }
            };
            if here {
                let (sec, nsec) = stat_time(st, key);
                entries.push(SortEntry {
                    path: p,
                    origin: PathOrigin::Walked,
                    when_sec: sec,
                    when_nsec: nsec,
                });
            }
        }
        if end >= data.len() {
            break;
        }
        at = end + 1;
    }
}

/// The `--sort modified|accessed|created` order: every path is collected first (a file's time is
/// only known after `stat`), sorted by that time and then by path so equal times stay
/// deterministic, and searched in that order — the one-thread file order a time sort implies.
pub fn search_time_sorted(
    opts: &Options,
    e: &Engine,
    color: bool,
    totals: &mut Totals,
    sink: &mut Vec<u8>,
    ctx: &mut Ctx,
    sink_mode: SinkMode,
    status: &mut RunResult,
) -> Result<TimeSortOutcome, SearchError> {
    let key = opts.sort_mode.key();
    let mut entries: Vec<SortEntry> = Vec::new();
    let mut out = TimeSortOutcome::default();
    let mut scratch = Vec::new();
    let mut stdin_roots: usize = 0;
    for ri in 0..opts.roots.len() {
        let root = opts.roots[ri].clone();
        if &root[..] == b"-" {
            stdin_roots += 1;
            continue;
        }
        let mut st = sys::zero_stat();
        let here = match (|| -> Result<bool, os::Errno> {
            stat_of(&root[..], &mut st)?;
            Ok(true)
        })() {
            Ok(v) => v,
            Err(os::Errno { code }) => {
                out.had_error = true;
                if !opts.no_messages {
                    sys::Stdio::eprintln(&fmt_errno_msg(&root[..], code));
                }
                false
            }
        };
        if !here {
            continue;
        }
        if (sys::stat_mode(st) & 0xF000) == 0x4000 {
            collect_time_entries(&root[..], opts, key, &mut entries, &mut out.had_error);
        } else {
            let (sec, nsec) = stat_time(st, key);
            entries.push(SortEntry {
                path: display_path_bytes(&root[..], opts.implicit_root),
                origin: PathOrigin::Explicit,
                when_sec: sec,
                when_nsec: nsec,
            });
        }
    }
    entries.sort_by(time_entry_cmp);
    if opts.sort_mode.reverse() {
        entries.reverse();
    }
    if stdin_roots > 0
        && run_stdin(
            opts,
            e,
            color,
            totals,
            status,
            &mut scratch,
            sink,
            ctx,
            sink_mode,
        )?
    {
        out.matched = true;
    }
    for i in 0..entries.len() {
        if opts.stop_on_match() && out.matched {
            break;
        }
        let ent = &entries[i];
        if matches!(opts.mode, Mode::Files) {
            if !opts.quiet {
                push_path(sink, &ent.path[..], opts, color);
            }
            out.matched = true;
        } else if search_one_seq(
            &ent.path[..],
            opts,
            e,
            color,
            ent.origin,
            totals,
            status,
            &mut scratch,
            sink,
            ctx,
            sink_mode,
        )? {
            out.matched = true;
        }
        if should_flush(sink_mode, sink.len()) {
            flush(sink)?;
        }
    }
    if opts.implicit_root && !matches!(opts.mode, Mode::Files) && totals.searches == 0 {
        out.had_error = true;
        if !opts.no_messages {
            sys::Stdio::eprintln(
                "hgrep: No files were searched, which means hgrep probably applied a filter you didn't expect.\nTry running with --no-ignore or --hidden.",
            );
        }
    }
    if status.had_error {
        out.had_error = true;
    }
    Ok(out)
}

#[cfg(test)]
pub fn run_with_args(argv: &[String], raw_words: &[Vec<u8>]) -> Result<RunResult, Failure> {
    if !raw_words.is_empty() {
        return run_with_raw_args(raw_words);
    }
    run_with_raw_args(&roots_from_text(argv))
}

pub fn run_with_raw_args(raw_words: &[Vec<u8>]) -> Result<RunResult, Failure> {
    check_argv_utf8_cli(raw_words, os::target_os())?;
    let eff_argv = expand_config_argv_bytes(raw_words);
    let mut opts = parse_argv_bytes(&eff_argv[..])?;
    let used_stdin_patterns = if !opts.pattern_files.is_empty() {
        load_pattern_files(&mut opts)?
    } else {
        false
    };
    if !matches!(opts.mode, Mode::Files)
        && (budget_spent(opts.limit)
            || (opts.patterns.is_empty() && !opts.pattern_files.is_empty() && !opts.invert))
    {
        return Ok(RunResult {
            matched: false,
            had_error: false,
            quiet: opts.quiet,
        });
    }
    let run_start_ns: usize = if opts.json || opts.stats {
        perf::now_ns()
    } else {
        0
    };
    let e = Engine::new(&opts)?;
    normalize_multiline(&mut opts);
    let color = color_on(&opts);
    let sink_mode = sink_mode_for(&opts);
    let stdout_tty = sys::Stdio::is_tty(1);
    let workers = par_threads(opts.threads);
    let mut totals = Totals::default();
    let mut status = RunResult {
        quiet: opts.quiet,
        ..RunResult::default()
    };
    let mut scratch = Vec::new();
    let mut sink = Vec::new();
    let mut ctx = Ctx::new(opts.before, opts.after);
    let implicit_stdin = opts.implicit_root
        && !used_stdin_patterns
        && !matches!(opts.mode, Mode::Files)
        && stdin_is_readable();
    let sole_stdin = implicit_stdin
        || (opts.roots.len() == 1
            && &opts.roots[0][..] == b"-"
            && !matches!(opts.mode, Mode::Files));
    let env = OutputEnv {
        stdout_tty,
        single_file: sole_stdin || is_single_file_root(&opts),
        sole_stdin,
    };
    apply_output_defaults(&mut opts, env);
    opts.walk_mmap = os::linux() && !matches!(opts.mmap, MmapMode::Never);
    opts.mmap = mmap_for_run(&opts, os::target_os());
    let (frag_opt, frag_map) = if !sole_stdin {
        open_fragments(&opts, &e)
    } else {
        (None, ReadMap::empty())
    };

    opts.fragments = frag_opt;
    let frag_bytes = frag_map.view_of();
    if sole_stdin {
        if run_stdin(
            &opts,
            &e,
            color,
            &mut totals,
            &mut status,
            &mut scratch,
            &mut sink,
            &mut ctx,
            sink_mode,
        )? {
            status.matched = true;
        }
    } else if opts.sorts_by_time() {
        let tsort = search_time_sorted(
            &opts,
            &e,
            color,
            &mut totals,
            &mut sink,
            &mut ctx,
            sink_mode,
            &mut status,
        )?;
        if tsort.had_error {
            status.had_error = true;
        }
        if tsort.matched {
            status.matched = true;
        }
    } else if can_par_explicit_roots(&opts, color, workers, sink_mode) {
        let all_roots = &opts.roots[..];
        let w_opts = make_explicit_worker_opts(&opts);
        let mut run_lo: usize = 0;
        while run_lo < all_roots.len() {
            if &all_roots[run_lo][..] == b"-" {
                if run_stdin(
                    &opts,
                    &e,
                    color,
                    &mut totals,
                    &mut status,
                    &mut scratch,
                    &mut sink,
                    &mut ctx,
                    sink_mode,
                )? {
                    status.matched = true;
                }
                if should_flush(sink_mode, sink.len()) {
                    flush(&mut sink)?;
                }
                run_lo += 1;
                continue;
            }
            let mut run_hi = run_lo + 1;
            while run_hi < all_roots.len() && !(&all_roots[run_hi][..] == b"-") {
                run_hi += 1;
            }
            let slice = &all_roots[run_lo..run_hi];
            let (dir_idxs, serial_idxs) = par_search_explicit_roots(
                slice,
                &w_opts,
                &e,
                color,
                workers,
                sink_mode,
                &mut totals,
                &mut status,
                &mut sink,
            )?;
            drain_explicit_deferred(
                slice,
                &dir_idxs[..],
                &serial_idxs[..],
                &opts,
                &e,
                color,
                workers,
                sink_mode,
                &mut totals,
                &mut status,
                &mut scratch,
                &mut sink,
                &mut ctx,
            )?;
            run_lo = run_hi;
        }
    } else {
        let strip_dot = opts.implicit_root;
        let prefix_mode = if strip_dot {
            RootPrefix::StripDot
        } else {
            RootPrefix::Keep
        };
        let mut pending_dirs: Vec<Vec<u8>> = Vec::new();
        for ri in 0..opts.roots.len() {
            let root = opts.roots[ri].clone();
            if &root[..] == b"-" && !matches!(opts.mode, Mode::Files) {
                if !pending_dirs.is_empty() {
                    let dir_out = par_search_dirs_unsorted(
                        &pending_dirs[..],
                        prefix_mode,
                        &opts,
                        &e,
                        color,
                        workers,
                        sink_mode,
                        &mut totals,
                        &mut sink,
                        &mut ctx,
                    )?;
                    pending_dirs.clear();
                    if dir_out.had_error {
                        status.had_error = true;
                    }
                    if dir_out.matched {
                        status.matched = true;
                        if opts.stop_on_match() {
                            break;
                        }
                    }
                }
                if run_stdin(
                    &opts,
                    &e,
                    color,
                    &mut totals,
                    &mut status,
                    &mut scratch,
                    &mut sink,
                    &mut ctx,
                    sink_mode,
                )? {
                    status.matched = true;
                    if opts.stop_on_match() {
                        break;
                    }
                }
                if should_flush(sink_mode, sink.len()) {
                    flush(&mut sink)?;
                }
                continue;
            }
            let root_mode = match stat_root_mode(&root[..]) {
                Ok(v) => v,
                Err(os::Errno { code }) => {
                    status.had_error = true;
                    if !opts.no_messages {
                        sys::Stdio::eprintln(&fmt_errno_msg(&root[..], code));
                    }
                    continue;
                }
            };
            let root_kind = root_mode & 0xF000;
            if root_kind == 0x4000 {
                if !opts.is_sorted() && workers > 1 && opts.roots.len() > 1 {
                    pending_dirs.push(root.clone());
                } else {
                    let wo = walk_opts(&[path_lossy(&root[..])], &opts, gitignore_policy(&opts));
                    let dir_out = par_search_dir_cached(
                        &root[..],
                        prefix_mode,
                        wo.global_ignore.as_ref(),
                        &wo.excludes[..],
                        &opts,
                        &e,
                        color,
                        workers,
                        sink_mode,
                        frag_bytes,
                        &mut totals,
                        &mut sink,
                        &mut ctx,
                    )?;
                    if dir_out.had_error {
                        status.had_error = true;
                    }
                    if dir_out.matched {
                        status.matched = true;
                        if opts.stop_on_match() {
                            break;
                        }
                    }
                }
            } else {
                if !pending_dirs.is_empty() {
                    let dir_out = par_search_dirs_unsorted(
                        &pending_dirs[..],
                        prefix_mode,
                        &opts,
                        &e,
                        color,
                        workers,
                        sink_mode,
                        &mut totals,
                        &mut sink,
                        &mut ctx,
                    )?;
                    pending_dirs.clear();
                    if dir_out.had_error {
                        status.had_error = true;
                    }
                    if dir_out.matched {
                        status.matched = true;
                        if opts.stop_on_match() {
                            break;
                        }
                    }
                }
                if matches!(opts.mode, Mode::Files) {
                    // An explicit operand is printed whatever its kind: `rg --files /dev/null`
                    // answers `/dev/null` (a FIFO or device named on the command line is the
                    // caller's choice, not a filter to apply).
                    let shown = display_path_bytes(&root[..], strip_dot);
                    if !opts.quiet {
                        push_path(&mut sink, &shown[..], &opts, color);
                    }
                    status.matched = true;
                    if opts.stop_on_match() {
                        break;
                    }
                    if should_flush(sink_mode, sink.len()) {
                        flush(&mut sink)?;
                    }
                } else {
                    let shown = display_path_bytes(&root[..], strip_dot);
                    if search_one_seq(
                        &shown[..],
                        &opts,
                        &e,
                        color,
                        PathOrigin::Explicit,
                        &mut totals,
                        &mut status,
                        &mut scratch,
                        &mut sink,
                        &mut ctx,
                        sink_mode,
                    )? {
                        status.matched = true;
                        if opts.stop_on_match() {
                            break;
                        }
                    }
                    if should_flush(sink_mode, sink.len()) {
                        flush(&mut sink)?;
                    }
                }
            }
        }
        if !pending_dirs.is_empty() && !(opts.stop_on_match() && status.matched) {
            let dir_out = par_search_dirs_unsorted(
                &pending_dirs[..],
                prefix_mode,
                &opts,
                &e,
                color,
                workers,
                sink_mode,
                &mut totals,
                &mut sink,
                &mut ctx,
            )?;
            if dir_out.had_error {
                status.had_error = true;
            }
            if dir_out.matched {
                status.matched = true;
            }
        }
        if opts.implicit_root && !matches!(opts.mode, Mode::Files) && totals.searches == 0 {
            status.had_error = true;
            if !opts.no_messages {
                sys::Stdio::eprintln(
                    "hgrep: No files were searched, which means hgrep probably applied a filter you didn't expect.\nTry running with --no-ignore or --hidden.",
                );
            }
        }
    }
    push_run_summary(&mut sink, &opts, totals, elapsed_since(run_start_ns));
    flush(&mut sink)?;
    Ok(status)
}

/// Emits the trailing `--json` summary record or the human `--stats` block. `rg --files --stats`
/// lists files only (nothing was searched), so that pair prints no totals at all.
pub fn push_run_summary(sink: &mut Vec<u8>, opts: &Options, totals: Totals, total_ns: usize) {
    if opts.json {
        sink.extend_from_slice("{\"data\":{\"elapsed_total\":".as_bytes());
        push_json_duration(sink, total_ns, true);
        sink.extend_from_slice(",\"stats\":{\"bytes_printed\":".as_bytes());
        push_u64(sink, totals.bytes_printed);
        sink.extend_from_slice(",\"bytes_searched\":".as_bytes());
        push_u64(sink, totals.bytes);
        sink.extend_from_slice(",\"elapsed\":".as_bytes());
        push_json_duration(sink, totals.elapsed_ns, true);
        sink.extend_from_slice(",\"matched_lines\":".as_bytes());
        push_u64(sink, totals.lines);
        sink.extend_from_slice(",\"matches\":".as_bytes());
        push_u64(sink, totals.matches);
        sink.extend_from_slice(",\"searches\":".as_bytes());
        push_u64(sink, totals.searches);
        sink.extend_from_slice(",\"searches_with_match\":".as_bytes());
        push_u64(sink, totals.matched_files);
        sink.extend_from_slice("}},\"type\":\"summary\"}\n".as_bytes());
    } else if opts.stats && !matches!(opts.mode, Mode::Files) {
        push_human_stats(sink, totals, total_ns);
    }
}

/// `main`'s exit: a final status, or a broken stdout pipe whose `SIGPIPE` reraise and fallback
/// diagnostic happen after the guard is consumed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MainExit {
    Code { code: u8 },
    BrokenPipe,
}

pub fn write_info_line(text: &str) -> MainExit {
    let mut out = Vec::with_capacity(text.len() + 1);
    out.extend_from_slice(text.as_bytes());
    out.push(NL);
    match (|| -> Result<MainExit, os::Errno> {
        flush(&mut out)?;
        Ok(MainExit::Code { code: 0 })
    })() {
        Ok(v) => v,
        Err(os::Errno { code }) => {
            if code == os::EPIPE {
                MainExit::BrokenPipe
            } else {
                MainExit::Code {
                    code: errno_exit(code),
                }
            }
        }
    }
}

/// The status a failed syscall becomes. An I/O error is the documented `2` (the README says
/// "2 on usage, regex, or I/O error"); under inherited `SIG_IGN`, `EPIPE` lands here as well.
pub fn errno_exit(code: i32) -> u8 {
    sys::Stdio::eprintln(&format!("hgrep: {}", os::Errno { code }.message()));
    2
}

pub fn regex_error(from: usize, to: usize, why: &str) -> u8 {
    sys::Stdio::eprintln(&format!("hgrep: regex: {why} (bytes {from}..{to})"));
    2
}

pub fn start() -> u8 {
    {
        let guard: Option<sys::SigpipeGuard> =
            (|| -> Result<Option<sys::SigpipeGuard>, os::Errno> {
                Ok(Some(sys::ignore_sigpipe_scoped()?))
            })()
            .unwrap_or(None);
        let raw_args = os::args_bytes();
        let outcome = match (|| -> Result<MainExit, Failure> {
            Ok(MainExit::Code {
                code: exit_code_for(run_with_raw_args(&raw_args)?),
            })
        })() {
            Ok(v) => v,
            Err(Failure::Fault(Fault::Help)) => write_info_line(&help_text()),
            Err(Failure::Fault(Fault::Version)) => write_info_line(VERSION_TEXT),
            Err(Failure::Fault(Fault::TypeList)) => {
                let eff_argv = expand_config_argv_bytes(&raw_args[..]);
                write_info_line(&format_type_list_for_argv_bytes(&eff_argv[..]))
            }
            Err(Failure::Fault(Fault::Usage { msg })) => {
                sys::Stdio::eprintln(&msg);
                MainExit::Code { code: 2 }
            }
            Err(Failure::Refused(heme_regex::Refused { from, to, why })) => MainExit::Code {
                code: regex_error(from, to, &why),
            },
            Err(Failure::Io(sys::IoError { kind, path })) => {
                sys::Stdio::eprintln(&format!("hgrep: {path}: {kind}"));
                MainExit::Code { code: 2 }
            }
            Err(Failure::Malformed(Malformed { .. })) => {
                sys::Stdio::eprintln("hgrep: a .gitignore is not UTF-8");
                MainExit::Code { code: 2 }
            }
            Err(Failure::Errno(os::Errno { code })) => {
                if code == os::EPIPE {
                    MainExit::BrokenPipe
                } else {
                    MainExit::Code {
                        code: errno_exit(code),
                    }
                }
            }
            Err(Failure::NotFound(NotFound)) => {
                sys::Stdio::eprintln("hgrep: internal: an empty context window");
                MainExit::Code { code: 2 }
            }
        };
        if let Some(g) = guard {
            if matches!(outcome, MainExit::BrokenPipe) {
                g.reraise();
            } else {
                g.restore();
            }
        }
        match outcome {
            MainExit::BrokenPipe => errno_exit(os::EPIPE),
            MainExit::Code { code } => code,
        }
    }
}
