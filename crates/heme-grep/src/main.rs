//! `apps/bgrep/main.blood`.
use crate::*;

/// Whether POSIX `st_mode` identifies a readable stream (`S_IFIFO`, `S_IFREG`, or `S_IFSOCK`).
/// Character devices such as `/dev/null` and terminals return `false` so `bgrep pat </dev/null` searches `.`.
pub fn mode_is_stdin_source(mode: u16) -> bool {
let kind: u16 = mode & 0xF000;
kind == 0x1000 || kind == 0x8000 || kind == 0xC000
}

/// Whether fd 0 should be read implicitly when no path is given on the command line.
pub fn stdin_is_readable() -> bool {
if rt::sys::stdio::is_tty(0) {
return false;
}
let mut st: CStat = rt::sys::zero_stat();
let ok: bool = {
match 'try_1: {
Ok((match rt::host::os::libc::fstat(0, &mut st) { Ok(v) => v, Err(e) => break 'try_1 Err(e) }) == 0)
} { Ok(v) => v, Err(Errno { .. }) => false, }
};
ok && mode_is_stdin_source(rt::sys::stat_mode(st))
}

/// Stats a CLI root following symlinks and Linux procfs magic links (e.g. `/dev/fd/63` from `<(...)`).
pub(crate) fn stat_root_mode(root: &[u8]) -> Result<u16, Errno> {
stat_root_mode_bytes(root)
}

pub(crate) fn is_single_file_root(opts: &Options) -> bool {
if opts.implicit_root || opts.roots.len() != 1 {
return false;
}
let root = &opts.roots[0];
if rt::bytes::eq(root, b"-") {
return true;
}
match 'try_2: {
Ok(((match stat_root_mode(root) { Ok(v) => v, Err(e) => break 'try_2 Err(e) }) & 0xF000) != 0x4000)
} { Ok(v) => v, Err(Errno { .. }) => false, }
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
let all_files: bool = !opts.implicit_root && opts.roots.len() <= 10 && 'find_3: { for ri in 0..opts.roots.len() as u64 {
let regular: bool = match 'try_5: {
Ok(((match stat_root_mode(&opts.roots[ri as usize]) { Ok(v) => v, Err(e) => break 'try_5 Err(e) }) & 0xF000) == 0x8000)
} { Ok(v) => v, Err(Errno { .. }) => false, };
if !regular {
break 'find_3 false;
}
}
true
 };
if all_files {
MmapMode::Always
} else {
MmapMode::Never
}
},
}
}

/// Whether `TERM` disables `--color=auto` on `target_os`: `TERM=dumb` always disables color,
/// while an unset `TERM` disables color on Unix but stays enabled on Windows (`2u8`), where
/// Windows Terminal and PowerShell leave `TERM` unset by default.
pub(crate) fn term_disables_color(term: &Option<Str>, target_os: u8) -> bool {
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
ColorMode::Never => false,
ColorMode::Always => {
let _ = rt::sys::enable_vt_if_console(1);
true
},
ColorMode::Auto => {
let no_color: bool = matches!(rt::sys::env::var("NO_COLOR"), Some(_));
let clicolor_off: bool = match rt::sys::env::var("CLICOLOR") {
Some(v) => v == "0",
None => false,
};
let term_off: bool = term_disables_color(&rt::sys::env::var("TERM"), target_os() as u8);
if !no_color && !clicolor_off && !term_off && rt::sys::stdio::is_tty(1) {
// Only touch the real Win32 console when stdout is one: `enable_vt_if_console`
// probes the actual handle, so piped and fake-`Stdio` tests stay deterministic.
rt::sys::enable_vt_if_console(1)
} else {
false
}
},
}
}

/// Resolves stdout buffering: `--line-buffered` or an interactive TTY flushes immediately.
pub fn sink_mode_for(opts: &Options) -> SinkMode {
match opts.buffer {
BufferMode::Line => SinkMode::LineFlush,
BufferMode::Block => SinkMode::Flush,
BufferMode::Auto => if rt::sys::stdio::is_tty(1) {
SinkMode::LineFlush
} else {
SinkMode::Flush
},
}
}

/// Strips a leading `./` (or `.\\` on Windows) emitted by walking an implicit `.` root so output matches `rg`;
/// raw bytes in, raw bytes out, never a lossy decode.
pub fn display_path_bytes_for(path: &[u8], strip_dot: bool, target_os: u8) -> Bytes {
if strip_dot && path.len() >= 2 && path[0] == b'.' && (path[1] == b'/' || (target_os == 2 && path[1] == b'\\')) {
path_bytes(&path[2..path.len()])
} else {
path_bytes(path)
}
}

pub fn display_path_bytes(path: &[u8], strip_dot: bool) -> Bytes {
display_path_bytes_for(path, strip_dot, target_os() as u8)
}

/// Translates `bgrep`'s flags into `walk.Options`, flipping `--glob` entries into `excludes`.
pub fn walk_opts(roots: &Vec<Str>, opts: &Options, gitignore: heme_walk::GitIgnorePolicy) -> heme_walk::Options {
let mut wo: heme_walk::Options = heme_walk::Options::new(roots);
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
wo.global_ignore = heme_walk::resolve_global_ignore_env();
}
wo.excludes = walk_excludes(&opts.globs);
wo
}

pub(crate) fn copy_glob(g: &heme_walk::Glob, negated: bool) -> heme_walk::Glob {
heme_walk::Glob { pattern: g.pattern.clone(), negated, dir_only: g.dir_only, anchored: g.anchored, case_insensitive: g.case_insensitive, brace_pattern: Str::new(), brace_variants: Vec::new() }
}

pub fn walk_excludes(globs: &Vec<heme_walk::Glob>) -> Vec<heme_walk::Glob> {
let mut out: Vec<heme_walk::Glob> = Vec::with_capacity(globs.len());
for g in globs.iter() {
if g.pattern.is_empty() {
continue;
}
out.push(copy_glob(g, !g.negated));
}
out
}

/// A deep copy of a glob list: `Glob` owns its pattern text, so `Options` copies are explicit.
pub(crate) fn clone_globs(globs: &Vec<heme_walk::Glob>) -> Vec<heme_walk::Glob> {
let mut out: Vec<heme_walk::Glob> = Vec::with_capacity(globs.len());
for g in globs.iter() {
out.push(copy_glob(g, g.negated));
}
out
}

#[derive(Clone, Copy, Debug)]
pub struct Totals {
pub searches: u64,
pub matched_files: u64,
pub bytes: u64,
pub lines: u64,
pub matches: u64,
pub bytes_printed: u64,
pub elapsed_ns: u64,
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
pub(crate) fn load_pattern_files(opts: &mut Options) -> Result<bool, Fault> {
let mut used_stdin: bool = false;
let mut raw: Bytes = Bytes::with_capacity(4096);
let use_raw: bool = opts.raw_pattern_files.len() == opts.pattern_files.len();
let count: u64 = if use_raw {
opts.raw_pattern_files.len() as u64
} else {
opts.pattern_files.len() as u64
};
for idx in 0..count {
let pf_os: OsPath = if use_raw {
opts.raw_pattern_files[idx as usize].clone()
} else {
rt::OsPath::from_str(&opts.pattern_files[idx as usize])
};
let pf_shown: Str = pf_os.display_safe();
raw.clear();
if pf_os.is_dash() {
used_stdin = true;
let fd0: Fd = rt::os::from_raw(0);
let end_9__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_9: {
rt::Flow::Value({
let ok: bool = match 'try_10: {
loop {
if (match rt::bytes::bytes_::read_from_fd(&mut raw, fd0, 4096) { Ok(v) => v, Err(e) => break 'try_10 Err(e) }) == 0 {
break;
}
}
Ok(true)
} { Ok(v) => v, Err(Errno { code }) => break 'defer_9 rt::Flow::Return(Err(Fault::Usage(fmt_errno_msg(b"<stdin>", code)))), };
let _ = ok;
})
};
{
let _raw: i32 = rt::os::into_raw(fd0);

}
match end_9__ {
rt::Flow::Value(()) => {},
rt::Flow::Return(v) => return v,
}
} else {
let fd: Fd = match rt::os::open_bytes(pf_os.view_of(), rt::os::O_RDONLY, 0) { Ok(v) => v, Err(Errno { code }) => return Err(Fault::Usage(fmt_errno_msg(pf_shown.as_bytes(), code))), };
let _fd_guard = Scoped::new(fd, rt::os::close_quiet);
let ok: bool = match 'try_12: {
loop {
if (match rt::bytes::bytes_::read_from_fd(&mut raw, fd, 4096) { Ok(v) => v, Err(e) => break 'try_12 Err(e) }) == 0 {
break;
}
}
Ok(true)
} { Ok(v) => v, Err(Errno { code }) => return Err(Fault::Usage(fmt_errno_msg(pf_shown.as_bytes(), code))), };
let _ = ok;
}
let v = &raw[..];
let shown: &str = if pf_os.is_dash() {
"<stdin>"
} else {
&pf_shown
};
let mut lo: u64 = 0;
while lo < v.len() as u64 {
let nl: u64 = rt::bytes::find_byte(v, lo, v.len() as u64, NL);
let mut hi: u64 = nl;
if hi > lo && v[(hi - 1) as usize] == 13 {
hi -= 1;
}
let pat: Str = match bytes_to_str(&v[lo as usize..hi as usize]) { Ok(v) => v, Err(Malformed { .. }) => return Err(Fault::Usage(rt::text(&[&"hgrep: ", &shown, &": found invalid UTF-8 in pattern"]))), };
opts.patterns.push(pat);
if nl >= v.len() as u64 {
break;
}
lo = nl + 1;
}
}
if !opts.patterns.is_empty() {
opts.query = opts.patterns[0].clone();
}
opts.ignore_case = resolve_case(opts.case_mode, &opts.patterns, opts.fixed, opts.engine);
Ok(used_stdin)
}

/// The output buffer's size: a typical `write(2)` and small enough to stay in cache.
pub const OUT_CHUNK: u64 = rt::io::STDOUT_BUFFER_BYTES;

/// Sends what the output buffer holds and empties it.
pub fn flush(out: &mut Bytes) -> Result<(), Errno> {
if !out.is_empty() {
rt::os::write_raw_all(1, out)?;
out.clear();
};
Ok(())
}

/// Writes `data` through `sink`, bypassing the copy when `data` is already at least `OUT_CHUNK`.
pub fn write_bytes(sink: &mut Bytes, data: &[u8]) -> Result<(), Errno> {
if data.len() as u64 >= OUT_CHUNK {
flush(sink)?;
rt::os::write_raw_all(1, data)?;
} else if !data.is_empty() {
rt::push_bytes(sink, data);
if sink.len() as u64 >= OUT_CHUNK {
flush(sink)?;
}
};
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
#[derive(Clone, Copy, Debug)]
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
pub(crate) fn note_unit_errno(shown: &str, opts: &Options, code: i32, status: &mut RunResult) -> Result<(), Errno> {
if code == libc::EPIPE {
return Err(Errno { code });
}
status.had_error = true;
if !opts.no_messages {
rt::sys::stdio::eprintln(&fmt_errno_msg(shown.as_bytes(), code));
};
Ok(())
}

/// Records one search unit's hit; a unit that could not be searched matched nothing.
pub(crate) fn admit_unit(hit: Option<FileHit>, totals: &mut Totals) -> bool {
match hit {
None => false,
Some(h) => record_hit(totals, h),
}
}

pub fn search_one_seq(path: &[u8], opts: &Options, e: &Engine, color: bool, origin: PathOrigin, totals: &mut Totals, status: &mut RunResult, scratch: &mut Bytes, sink: &mut Bytes, ctx: &mut Ctx, sink_mode: SinkMode) -> Result<bool, rt::OneOf2<Errno, NotFound>> {
let hit: Option<FileHit> = match 'try_15: {
// `-z`: an explicit compressed file (or non-regular FIFO routed to `ZIP_ERR_NOT_REGULAR`)
// goes through `search_compressed_path`; plain regular files take `search_file`.
Ok(if opts.search_zip && zip_file_is_compressed(path) {
Some(match search_compressed_path(path, opts, e, color, file_shape(opts), sink, ctx, sink_mode) { Ok(v) => v, Err(e) => break 'try_15 Err(e) })
} else {
Some(match search_file(path, opts, e, color, origin, scratch, sink, ctx, sink_mode) { Ok(v) => v, Err(e) => break 'try_15 Err(e) })
})
} { Ok(v) => v, Err(rt::OneOf2::A(Errno { code })) => {
note_unit_errno(&path_lossy(path), opts, code, status).map_err(rt::OneOf2::A)?;
None
}, Err(e) => return Err(e), };
Ok(admit_unit(hit, totals))
}

pub(crate) fn run_stdin(opts: &Options, e: &Engine, color: bool, totals: &mut Totals, status: &mut RunResult, scratch: &mut Bytes, sink: &mut Bytes, ctx: &mut Ctx, sink_mode: SinkMode) -> Result<bool, rt::OneOf2<Errno, NotFound>> {
let hit: Option<FileHit> = match 'try_16: {
Ok(Some(match search_stdin(opts, e, color, scratch, sink, ctx, sink_mode) { Ok(v) => v, Err(e) => break 'try_16 Err(e) }))
} { Ok(v) => v, Err(rt::OneOf2::A(Errno { code })) => {
note_unit_errno("<stdin>", opts, code, status).map_err(rt::OneOf2::A)?;
None
}, Err(e) => return Err(e), };
Ok(admit_unit(hit, totals))
}

/// What a metadata-sorted run (`--sort modified|accessed|created`) found, for its exit code.
#[derive(Clone, Copy, Debug)]
pub struct TimeSortOutcome {
pub matched: bool,
pub had_error: bool,
}

/// One path awaiting a metadata order: the path it prints and opens, where it came from, and the
/// `(sec, nsec)` time it sorts by (split so neither part is ever multiplied and overflow-trapped).
#[derive(Debug)]
pub struct SortEntry {
pub path: Bytes,
pub origin: PathOrigin,
pub when_sec: i64,
pub when_nsec: i64,
}

/// `st_mtim`, `st_atim`, or `st_birthtim` of `st` as `(sec, nsec)`. A platform whose `stat`
/// carries no birth time (Linux) orders `created` by `st_ctim`, the closest stamp it does carry.
pub fn stat_time(st: CStat, key: SortKey) -> (i64, i64) {
let n: StatLayout = rt::sys::stat_layout();
let at: u64 = match key {
SortKey::Accessed => n.atime_at,
SortKey::Created => {
// Darwin's `st_birthtimespec` starts at word `mtime_at + 4` (sec, then nsec at +5).
// Windows packs NTFS `ftCreationTime` into `ctime_at`; Linux falls back to `st_ctim`.
if cfg!(target_os = "macos") {
n.mtime_at + 4
} else {
n.ctime_at
}
},
_ => n.mtime_at,
};
(st.words[at as usize], st.words[(at + 1) as usize])
}

/// Ascending `(sec, nsec)` order, then path, so equal times stay deterministic.
pub fn time_entry_cmp(a: &SortEntry, b: &SortEntry) -> Ordering {
let by_sec: Ordering = a.when_sec.cmp(&b.when_sec);
let by_time: Ordering = if matches!(by_sec, Ordering::Equal) {
a.when_nsec.cmp(&b.when_nsec)
} else {
by_sec
};
if matches!(by_time, Ordering::Equal) {
path_cmp(&a.path, &b.path)
} else {
by_time
}
}

/// `stat(path)` following symlinks into `st`, by raw path bytes.
pub(crate) fn stat_of(path: &[u8], st: &mut CStat) -> Result<bool, Errno> {
*st = stat_at_bytes(path, 0)?;
Ok(true)
}

/// Adds every file under `root` (a directory) to `entries`. The traversal is the live walker run
/// in `--files` mode (NUL-separated into a buffer), so `-L`, `-d`, `--ignore-file`,
/// `--no-ignore-parent`, globs, types and `--max-filesize` are exactly a search's filters — no
/// second walk to drift. Each path is then `stat`ed for its time; a failed `stat` is an error.
pub fn collect_time_entries(root: &[u8], opts: &Options, key: SortKey, entries: &mut Vec<SortEntry>, had_error: &mut bool) {
let mut wopts: Options = copy_options(opts);
wopts.mode = Mode::Files;
wopts.quiet = false;
wopts.null_sep = true;
wopts.path_separator = None;
wopts.sort_mode = SortMode::None;
wopts.limit = None;
let engine: Engine = match Engine::new(&wopts) { Ok(v) => v, Err(heme_regex::Refused { .. }) => return, };
let mut totals: Totals = Totals { searches: 0, matched_files: 0, bytes: 0, lines: 0, matches: 0, bytes_printed: 0, elapsed_ns: 0 };
let mut sink: Bytes = Bytes::new();
let mut ctx: Ctx = Ctx::new(0, 0);
let prefix_mode: RootPrefix = if opts.implicit_root {
RootPrefix::StripDot
} else {
RootPrefix::Keep
};
// The walk behind a time sort takes the same `walk.Options` a search does, so `-g '!sub/'`, the
// global ignore file, `-d`, hidden, types and `--max-filesize` filter the sorted run too.
let wo: heme_walk::Options = walk_opts(&vec![path_lossy(root)], opts, gitignore_policy(opts));
let res: ParDirOutcome = match par_search_dir(root, prefix_mode, &wo.global_ignore, &wo.excludes, &wopts, &engine, false, 1, SinkMode::Buffer, &mut totals, &mut sink, &mut ctx) { Ok(v) => v, Err(Errno { .. }) => {
*had_error = true;
return;
}, };
if res.had_error {
*had_error = true;
}
let data = &sink[..];
let mut at: u64 = 0;
while at < data.len() as u64 {
let end: u64 = rt::bytes::find_byte(data, at, data.len() as u64, 0);
if end > at {
let p: Bytes = path_bytes(&data[at as usize..end as usize]);
let mut st: CStat = rt::sys::zero_stat();
let here: bool = match 'try_18: {
match stat_of(&p, &mut st) { Ok(v) => v, Err(e) => break 'try_18 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { code }) => {
*had_error = true;
if !opts.no_messages {
rt::sys::stdio::eprintln(&fmt_errno_msg(&p, code));
}
false
}, };
if here {
let (sec, nsec): (i64, i64) = stat_time(st, key);
entries.push(SortEntry { path: p, origin: PathOrigin::Walked, when_sec: sec, when_nsec: nsec });
}
}
if end >= data.len() as u64 {
break;
}
at = end + 1;
}
}

/// The `--sort modified|accessed|created` order: every path is collected first (a file's time is
/// only known after `stat`), sorted by that time and then by path so equal times stay
/// deterministic, and searched in that order — the one-thread file order a time sort implies.
pub fn search_time_sorted(opts: &Options, e: &Engine, color: bool, totals: &mut Totals, sink: &mut Bytes, ctx: &mut Ctx, sink_mode: SinkMode, status: &mut RunResult) -> Result<TimeSortOutcome, rt::OneOf2<Errno, NotFound>> {
let key: SortKey = opts.sort_mode.key();
let mut entries: Vec<SortEntry> = Vec::new();
let mut out: TimeSortOutcome = TimeSortOutcome { matched: false, had_error: false };
let mut scratch: Bytes = Bytes::new();
let mut stdin_roots: u64 = 0;
for ri in 0..opts.roots.len() as u64 {
let root: Bytes = rt::clone_vec(&opts.roots[ri as usize]);
if rt::bytes::eq(&root, b"-") {
stdin_roots += 1;
continue;
}
let mut st: CStat = rt::sys::zero_stat();
let here: bool = match 'try_20: {
match stat_of(&root, &mut st) { Ok(v) => v, Err(e) => break 'try_20 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { code }) => {
out.had_error = true;
if !opts.no_messages {
rt::sys::stdio::eprintln(&fmt_errno_msg(&root, code));
}
false
}, };
if !here {
continue;
}
if (rt::sys::stat_mode(st) & 0xF000) == 0x4000 {
collect_time_entries(&root, opts, key, &mut entries, &mut out.had_error);
} else {
let (sec, nsec): (i64, i64) = stat_time(st, key);
entries.push(SortEntry { path: display_path_bytes(&root, opts.implicit_root), origin: PathOrigin::Explicit, when_sec: sec, when_nsec: nsec });
}
}
rt::sure(rt::vec_::sort_by(&mut entries, |a: &SortEntry, b: &SortEntry| -> Result<_, std::convert::Infallible> { Ok(time_entry_cmp(a, b)) }));
if opts.sort_mode.reverse() {
entries.reverse();
}
if stdin_roots > 0 {
if run_stdin(opts, e, color, totals, status, &mut scratch, sink, ctx, sink_mode)? {
out.matched = true;
}
}
for i in 0..entries.len() as u64 {
if opts.stop_on_match() && out.matched {
break;
}
let ent = &entries[i as usize];
if matches!(opts.mode, Mode::Files) {
if !opts.quiet {
push_path(sink, &ent.path, opts, color);
}
out.matched = true;
} else if search_one_seq(&ent.path, opts, e, color, ent.origin, totals, status, &mut scratch, sink, ctx, sink_mode)? {
out.matched = true;
}
if should_flush(sink_mode, sink.len() as u64) {
flush(sink).map_err(rt::OneOf2::A)?;
}
}
if opts.implicit_root && !matches!(opts.mode, Mode::Files) && totals.searches == 0 {
out.had_error = true;
if !opts.no_messages {
rt::sys::stdio::eprintln("hgrep: No files were searched, which means hgrep probably applied a filter you didn't expect.
Try running with --no-ignore or --hidden.");
}
}
if status.had_error {
out.had_error = true;
}
Ok(out)
}

pub(crate) fn run_with_args(argv: &[Str], raw_words: &Vec<Bytes>) -> Result<RunResult, rt::OneOf6<Errno, Fault, IoError, Malformed, NotFound, heme_regex::Refused>> {
if !raw_words.is_empty() {
return run_with_raw_args(raw_words);
}
run_with_raw_args(&roots_from_text(argv))
}

pub(crate) fn run_with_raw_args(raw_words: &Vec<Bytes>) -> Result<RunResult, rt::OneOf6<Errno, Fault, IoError, Malformed, NotFound, heme_regex::Refused>> {
check_argv_utf8_cli(raw_words, target_os() as u8).map_err(rt::OneOf6::B)?;
let eff_argv: Vec<Bytes> = expand_config_argv_bytes(raw_words);
let mut opts: Options = parse_argv_bytes(&eff_argv).map_err(rt::OneOf6::B)?;
let used_stdin_patterns: bool = if !opts.pattern_files.is_empty() {
load_pattern_files(&mut opts).map_err(rt::OneOf6::B)?
} else {
false
};
if !matches!(opts.mode, Mode::Files) && (budget_spent(opts.limit) || (opts.patterns.is_empty() && !opts.pattern_files.is_empty() && !opts.invert)) {
return Ok(RunResult { matched: false, had_error: false, quiet: opts.quiet });
}
let run_start_ns: u64 = if opts.json || opts.stats {
now_ns()
} else {
0
};
let e: Engine = Engine::new(&opts).map_err(rt::OneOf6::F)?;
normalize_multiline(&mut opts);
let color: bool = color_on(&opts);
let sink_mode: SinkMode = sink_mode_for(&opts);
let stdout_tty: bool = rt::sys::stdio::is_tty(1);
let workers: u64 = par_threads(opts.threads);
let mut totals: Totals = Totals { searches: 0, matched_files: 0, bytes: 0, lines: 0, matches: 0, bytes_printed: 0, elapsed_ns: 0 };
let mut status: RunResult = RunResult { quiet: opts.quiet, matched: false, had_error: false };
let mut scratch: Bytes = Bytes::new();
let mut sink: Bytes = Bytes::new();
let mut ctx: Ctx = Ctx::new(opts.before, opts.after);
let implicit_stdin: bool = opts.implicit_root && !used_stdin_patterns && !matches!(opts.mode, Mode::Files) && stdin_is_readable();
let sole_stdin: bool = implicit_stdin || (opts.roots.len() == 1 && rt::bytes::eq(&opts.roots[0], b"-") && !matches!(opts.mode, Mode::Files));
{ let env = OutputEnv { stdout_tty, single_file: sole_stdin || is_single_file_root(&opts), sole_stdin }; apply_output_defaults(&mut opts, env) };
opts.walk_mmap = cfg!(target_os = "linux") && !matches!(opts.mmap, MmapMode::Never);
opts.mmap = mmap_for_run(&opts, target_os() as u8);
let (frag_opt, frag_map) = if !sole_stdin {
open_fragments(&opts, &e)
} else {
(None, rt::ReadMap::empty())
};
let end_22__ = 'defer_22: {
opts.fragments = frag_opt;
let frag_bytes = rt::ReadMap::view_of(&frag_map);
if sole_stdin {
if match run_stdin(&opts, &e, color, &mut totals, &mut status, &mut scratch, &mut sink, &mut ctx, sink_mode) { Ok(v) => v, Err(e) => break 'defer_22 Err(match e { rt::OneOf2::A(e) => rt::OneOf6::A(e), rt::OneOf2::B(e) => rt::OneOf6::E(e) }) } {
status.matched = true;
}
} else if opts.sorts_by_time() {
let tsort: TimeSortOutcome = match search_time_sorted(&opts, &e, color, &mut totals, &mut sink, &mut ctx, sink_mode, &mut status) { Ok(v) => v, Err(e) => break 'defer_22 Err(match e { rt::OneOf2::A(e) => rt::OneOf6::A(e), rt::OneOf2::B(e) => rt::OneOf6::E(e) }) };
if tsort.had_error {
status.had_error = true;
}
if tsort.matched {
status.matched = true;
}
} else if can_par_explicit_roots(&opts, color, workers, sink_mode) {
let all_roots = &opts.roots[..];
let w_opts: Options = make_explicit_worker_opts(&opts);
let mut run_lo: u64 = 0;
while run_lo < all_roots.len() as u64 {
if rt::bytes::eq(&all_roots[run_lo as usize], b"-") {
if match run_stdin(&opts, &e, color, &mut totals, &mut status, &mut scratch, &mut sink, &mut ctx, sink_mode) { Ok(v) => v, Err(e) => break 'defer_22 Err(match e { rt::OneOf2::A(e) => rt::OneOf6::A(e), rt::OneOf2::B(e) => rt::OneOf6::E(e) }) } {
status.matched = true;
}
if should_flush(sink_mode, sink.len() as u64) {
match flush(&mut sink) { Ok(v) => v, Err(e) => break 'defer_22 Err(rt::OneOf6::A(e)) };
}
run_lo += 1;
continue;
}
let mut run_hi: u64 = run_lo + 1;
while run_hi < all_roots.len() as u64 && !rt::bytes::eq(&all_roots[run_hi as usize], b"-") {
run_hi += 1;
}
let slice = &all_roots[run_lo as usize..run_hi as usize];
let (dir_idxs, serial_idxs) = match par_search_explicit_roots(slice, &w_opts, &e, color, workers, sink_mode, &mut totals, &mut status, &mut sink) { Ok(v) => v, Err(e) => break 'defer_22 Err(rt::OneOf6::A(e)) };
match drain_explicit_deferred(slice, &dir_idxs, &serial_idxs, &opts, &e, color, workers, sink_mode, &mut totals, &mut status, &mut scratch, &mut sink, &mut ctx) { Ok(v) => v, Err(e) => break 'defer_22 Err(match e { rt::OneOf2::A(e) => rt::OneOf6::A(e), rt::OneOf2::B(e) => rt::OneOf6::E(e) }) };
run_lo = run_hi;
}
} else {
let strip_dot: bool = opts.implicit_root;
let prefix_mode: RootPrefix = if strip_dot {
RootPrefix::StripDot
} else {
RootPrefix::Keep
};
let mut pending_dirs: Vec<Bytes> = Vec::new();
for ri in 0..opts.roots.len() as u64 {
let root: Bytes = rt::clone_vec(&opts.roots[ri as usize]);
if rt::bytes::eq(&root, b"-") && !matches!(opts.mode, Mode::Files) {
if !pending_dirs.is_empty() {
let dir_out: ParDirOutcome = match par_search_dirs_unsorted(&pending_dirs, prefix_mode, &opts, &e, color, workers, sink_mode, &mut totals, &mut sink, &mut ctx) { Ok(v) => v, Err(e) => break 'defer_22 Err(rt::OneOf6::A(e)) };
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
if match run_stdin(&opts, &e, color, &mut totals, &mut status, &mut scratch, &mut sink, &mut ctx, sink_mode) { Ok(v) => v, Err(e) => break 'defer_22 Err(match e { rt::OneOf2::A(e) => rt::OneOf6::A(e), rt::OneOf2::B(e) => rt::OneOf6::E(e) }) } {
status.matched = true;
if opts.stop_on_match() {
break;
}
}
if should_flush(sink_mode, sink.len() as u64) {
match flush(&mut sink) { Ok(v) => v, Err(e) => break 'defer_22 Err(rt::OneOf6::A(e)) };
}
continue;
}
let root_mode: u16 = match stat_root_mode(&root) { Ok(v) => v, Err(Errno { code }) => {
status.had_error = true;
if !opts.no_messages {
rt::sys::stdio::eprintln(&fmt_errno_msg(&root, code));
}
continue;
}, };
let root_kind: u16 = root_mode & 0xF000;
if root_kind == 0x4000 {
if !opts.is_sorted() && workers > 1 && opts.roots.len() > 1 {
pending_dirs.push(rt::clone_vec(&root));
} else {
let wo: heme_walk::Options = walk_opts(&vec![path_lossy(&root)], &opts, gitignore_policy(&opts));
let dir_out: ParDirOutcome = match par_search_dir_cached(&root, prefix_mode, &wo.global_ignore, &wo.excludes, &opts, &e, color, workers, sink_mode, frag_bytes, &mut totals, &mut sink, &mut ctx) { Ok(v) => v, Err(e) => break 'defer_22 Err(rt::OneOf6::A(e)) };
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
let dir_out: ParDirOutcome = match par_search_dirs_unsorted(&pending_dirs, prefix_mode, &opts, &e, color, workers, sink_mode, &mut totals, &mut sink, &mut ctx) { Ok(v) => v, Err(e) => break 'defer_22 Err(rt::OneOf6::A(e)) };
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
let shown: Bytes = display_path_bytes(&root, strip_dot);
if !opts.quiet {
push_path(&mut sink, &shown, &opts, color);
}
status.matched = true;
if opts.stop_on_match() {
break;
}
if should_flush(sink_mode, sink.len() as u64) {
match flush(&mut sink) { Ok(v) => v, Err(e) => break 'defer_22 Err(rt::OneOf6::A(e)) };
}
} else {
let shown: Bytes = display_path_bytes(&root, strip_dot);
if match search_one_seq(&shown, &opts, &e, color, PathOrigin::Explicit, &mut totals, &mut status, &mut scratch, &mut sink, &mut ctx, sink_mode) { Ok(v) => v, Err(e) => break 'defer_22 Err(match e { rt::OneOf2::A(e) => rt::OneOf6::A(e), rt::OneOf2::B(e) => rt::OneOf6::E(e) }) } {
status.matched = true;
if opts.stop_on_match() {
break;
}
}
if should_flush(sink_mode, sink.len() as u64) {
match flush(&mut sink) { Ok(v) => v, Err(e) => break 'defer_22 Err(rt::OneOf6::A(e)) };
}
}
}
}
if !pending_dirs.is_empty() && !(opts.stop_on_match() && status.matched) {
let dir_out: ParDirOutcome = match par_search_dirs_unsorted(&pending_dirs, prefix_mode, &opts, &e, color, workers, sink_mode, &mut totals, &mut sink, &mut ctx) { Ok(v) => v, Err(e) => break 'defer_22 Err(rt::OneOf6::A(e)) };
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
rt::sys::stdio::eprintln("hgrep: No files were searched, which means hgrep probably applied a filter you didn't expect.
Try running with --no-ignore or --hidden.");
}
}
}
push_run_summary(&mut sink, &opts, totals, elapsed_since(run_start_ns));
match flush(&mut sink) { Ok(v) => v, Err(e) => break 'defer_22 Err(rt::OneOf6::A(e)) };
Ok(status)
};
{
let _ = rt::ReadMap::close(frag_map);

}
end_22__
}

/// Emits the trailing `--json` summary record or the human `--stats` block. `rg --files --stats`
/// lists files only (nothing was searched), so that pair prints no totals at all.
pub fn push_run_summary(sink: &mut Bytes, opts: &Options, totals: Totals, total_ns: u64) {
if opts.json {
rt::push_bytes(sink, "{\"data\":{\"elapsed_total\":".as_bytes());
push_json_duration(sink, total_ns, true);
rt::push_bytes(sink, ",\"stats\":{\"bytes_printed\":".as_bytes());
rt::bytes::bytes_::push_u64(sink, totals.bytes_printed);
rt::push_bytes(sink, ",\"bytes_searched\":".as_bytes());
rt::bytes::bytes_::push_u64(sink, totals.bytes);
rt::push_bytes(sink, ",\"elapsed\":".as_bytes());
push_json_duration(sink, totals.elapsed_ns, true);
rt::push_bytes(sink, ",\"matched_lines\":".as_bytes());
rt::bytes::bytes_::push_u64(sink, totals.lines);
rt::push_bytes(sink, ",\"matches\":".as_bytes());
rt::bytes::bytes_::push_u64(sink, totals.matches);
rt::push_bytes(sink, ",\"searches\":".as_bytes());
rt::bytes::bytes_::push_u64(sink, totals.searches);
rt::push_bytes(sink, ",\"searches_with_match\":".as_bytes());
rt::bytes::bytes_::push_u64(sink, totals.matched_files);
rt::push_bytes(sink, "}},\"type\":\"summary\"}\n".as_bytes());
} else if opts.stats && !matches!(opts.mode, Mode::Files) {
push_human_stats(sink, totals, total_ns);
}
}

/// `main`'s exit: a final status, or a broken stdout pipe whose `SIGPIPE` reraise and fallback
/// diagnostic happen after the guard is consumed.
#[derive(Clone, Copy, Debug)]
pub(crate) enum MainExit {
Code(u8),
BrokenPipe,
}

pub(crate) fn write_info_line(text: &str) -> MainExit {
let mut out: Bytes = Bytes::with_capacity(text.len() + 1);
rt::push_bytes(&mut out, text.as_bytes());
rt::push_byte(&mut out, NL);
match 'try_26: {
match flush(&mut out) { Ok(v) => v, Err(e) => break 'try_26 Err(e) };
Ok(MainExit::Code(0))
} { Ok(v) => v, Err(Errno { code }) => if code == libc::EPIPE {
MainExit::BrokenPipe
} else {
MainExit::Code(errno_exit(code))
}, }
}

/// The status a failed syscall becomes. An I/O error is the documented `2` (the README says
/// "2 on usage, regex, or I/O error"); under inherited `SIG_IGN`, `EPIPE` lands here as well.
pub fn errno_exit(code: i32) -> u8 {
rt::sys::stdio::eprintln(&rt::text(&[&"hgrep: ", &(Errno { code }).message()]));
2
}

pub fn regex_error(from: u64, to: u64, why: &str) -> u8 {
rt::sys::stdio::eprintln(&rt::text(&[&"hgrep: regex: ", &why, &" (bytes ", &from, &"..", &to, &")"]));
2
}

pub fn main() -> u8 {
{
let guard: Option<SigpipeGuard> = rt::sys::ignore_sigpipe_scoped().ok();
let raw_args: Vec<Bytes> = rt::os::args_bytes();
let outcome: MainExit = match 'try_27: {
Ok(MainExit::Code(exit_code_for(match run_with_raw_args(&raw_args) { Ok(v) => v, Err(e) => break 'try_27 Err(e) })))
} { Ok(v) => v, Err(rt::OneOf6::B(Fault::Help)) => write_info_line(&help_text()), Err(rt::OneOf6::B(Fault::Version)) => write_info_line(VERSION_TEXT), Err(rt::OneOf6::B(Fault::TypeList)) => {
let eff_argv: Vec<Bytes> = expand_config_argv_bytes(&raw_args);
write_info_line(&format_type_list_for_argv_bytes(&eff_argv))
}, Err(rt::OneOf6::B(Fault::Usage(msg))) => {
rt::sys::stdio::eprintln(&msg);
MainExit::Code(2)
}, Err(rt::OneOf6::F(heme_regex::Refused { from, to, why })) => MainExit::Code(regex_error(from, to, &why)), Err(rt::OneOf6::C(IoError { kind, path })) => {
rt::sys::stdio::eprintln(&rt::text(&[&"hgrep: ", &path, &": ", &kind]));
MainExit::Code(2)
}, Err(rt::OneOf6::D(Malformed { .. })) => {
rt::sys::stdio::eprintln("hgrep: a .gitignore is not UTF-8");
MainExit::Code(2)
}, Err(rt::OneOf6::A(Errno { code })) => if code == libc::EPIPE {
MainExit::BrokenPipe
} else {
MainExit::Code(errno_exit(code))
}, Err(rt::OneOf6::E(NotFound {  })) => {
rt::sys::stdio::eprintln("hgrep: internal: an empty context window");
MainExit::Code(2)
}, };
match guard {
Some(g) => if matches!(outcome, MainExit::BrokenPipe) {
g.reraise();
} else {
g.restore();
},
None => {},
}
match outcome {
MainExit::BrokenPipe => errno_exit(libc::EPIPE),
MainExit::Code(code) => code,
}
}
}
