//! `apps/bdu/main.blood`.
use crate::*;

#[derive(Debug)]
pub enum Fault {
Help,
Version,
Usage,
UsageNamed(Str),
}

/// `main`'s exit: a final status, or a broken stdout pipe whose `SIGPIPE` reraise and diagnostic
/// happen after the guard is consumed.
#[derive(Clone, Copy, Debug)]
pub(crate) enum MainExit {
Code(u8),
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
rt::shown_piece!(OutputMode);
impl std::fmt::Display for OutputMode {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
OutputMode::Auto => f.write_str("OutputMode.Auto"),
OutputMode::Human => f.write_str("OutputMode.Human"),
OutputMode::Json => f.write_str("OutputMode.Json"),
OutputMode::Paths => f.write_str("OutputMode.Paths"),
OutputMode::ExportNcdu => f.write_str("OutputMode.ExportNcdu"),
OutputMode::Du => f.write_str("OutputMode.Du"),
}
}
}

#[derive(Debug)]
pub struct AppOpts {
pub path: Str,
pub raw_path: Bytes,
pub paths: Vec<Str>,
pub raw_paths: Vec<Bytes>,
pub mode: OutputMode,
pub export_file: Option<Str>,
pub import_file: Option<Str>,
pub raw_export_file: Option<OsPath>,
pub raw_import_file: Option<OsPath>,
pub read_only: bool,
pub no_tui: bool,
pub scan: ScanOpts,
pub report: ReportOpts,
}

#[derive(Debug)]
pub(crate) struct Cli {
pub(crate) top: Option<u64>,
pub(crate) json: bool,
pub(crate) by_ext: bool,
pub(crate) flat: bool,
pub(crate) tree: bool,
pub(crate) max_depth: Option<u64>,
pub(crate) min_bytes: Option<Str>,
pub(crate) apparent: bool,
pub(crate) print0: bool,
pub(crate) paths_only: bool,
pub(crate) threads: Option<u64>,
pub(crate) exclude: Vec<Str>,
pub(crate) exclude_caches: bool,
pub(crate) exclude_kernfs: bool,
pub(crate) one_file_system: bool,
pub(crate) export_json: Option<OsPath>,
pub(crate) import_file: Option<OsPath>,
pub(crate) read_only: bool,
pub(crate) no_tui: bool,
pub(crate) si: bool,
pub(crate) summarize: bool,
pub(crate) total: bool,
pub(crate) dereference_args: bool,
pub(crate) dereference: bool,
pub(crate) no_dereference: bool,
pub(crate) separate_dirs: bool,
pub(crate) inodes: bool,
pub(crate) time: bool,
pub(crate) count_links: bool,
pub(crate) block_bytes: bool,
pub(crate) block_k: bool,
pub(crate) block_m: bool,
pub(crate) block_size: Option<Str>,
pub(crate) threshold: Option<Str>,
// `du`'s `-h`: human-readable sizes, and by itself the ranked view instead of the TUI, so
// `bdu -sh dir` and `bdu -h dir` print straight to stdout. `--help` stays the help flag.
pub(crate) human: bool,
pub(crate) sort: Option<Str>,
pub(crate) paths: Vec<heme_cli::RawOperand>,
}

/// The release triple: the one place this build's `X.Y.Z` is stated. `--help` and `--version`
/// derive from it.
pub const VERSION_TRIPLE: &str = env!("CARGO_PKG_VERSION");

/// `--version`'s line, derived so [[VERSION_TRIPLE]] above is the only copy.
pub const VERSION: &str = concat!("hdu ", env!("CARGO_PKG_VERSION"));

/// One-line help header paired with the derived [[Cli]] spec.
pub const ABOUT: &str = concat!("hdu ", env!("CARGO_PKG_VERSION"), " — fast disk usage analyzer");

/// The complete CLI spec, shared by option pre-scans, parsing, and `--help`.
pub(crate) fn command_spec() -> heme_cli::Spec {
let mut spec: heme_cli::Spec = heme_cli::root(Str::lit("hdu"), Str::from(ABOUT));
<Cli as heme_cli::Command>::spec(&mut spec, heme_cli::ROOT_CMD);
heme_cli::with_version(spec, VERSION)
}

/// The single `--help` page, derived from [[Cli]] and [[ABOUT]].
pub fn usage_text() -> Str {
heme_cli::help(&command_spec(), heme_cli::ROOT_CMD, heme_cli::HelpLevel::Long)
}

/// The output mode a parsed command line names. An explicit view flag wins, and the filters the
/// interactive TUI cannot honor (`-d`, `--min-bytes`) force `Human` instead of silently launching
/// an unfiltered TUI. `Auto` survives only for a bare invocation; `should_use_tui` re-probes the
/// real stdio fds, so a parse that cannot see them passes `true` and lets that probe decide.
pub(crate) fn resolve_output_mode(c: &Cli, is_tty: bool, n_paths: u64) -> OutputMode {
if matches!(c.export_json, Some(_)) {
OutputMode::ExportNcdu
} else if c.json {
OutputMode::Json
} else if c.paths_only || c.print0 {
OutputMode::Paths
} else if c.summarize || c.total || c.block_bytes || c.block_k || c.block_m || matches!(c.block_size, Some(_)) || c.separate_dirs || c.inodes || c.time {
OutputMode::Du
} else if matches!(c.top, Some(_)) || c.by_ext || c.flat || c.tree || c.no_tui || c.human || matches!(c.max_depth, Some(_)) || matches!(c.min_bytes, Some(_)) || matches!(c.threshold, Some(_)) {
OutputMode::Human
} else if is_tty && n_paths <= 1 {
OutputMode::Auto
} else {
OutputMode::Human
}
}

/// The display order `--sort` names, or a refusal that quotes the exact value.
pub(crate) fn parse_sort(text: &str) -> Result<SortKey, Fault> {
if text == "size" {
Ok(SortKey::Size)
} else if text == "name" {
Ok(SortKey::Name)
} else if text == "count" {
Ok(SortKey::Count)
} else {
Err(Fault::UsageNamed(rt::text(&[&"hdu: invalid --sort value '", &human_sanitize_str(text), &"'; expected size, name, or count"])))
}
}

/// `-B SIZE`'s block unit, or the usage error that quotes the exact spec it refused. `SIZE` is
/// GNU `du`'s: an optional positive count (default `1`, so `-BK` is 1024 and keeps `K`) times an
/// optional unit.
pub(crate) fn parse_block_size_arg(spec: &str) -> Result<BlockUnit, Fault> {
if let Some(unit) = parse_block_unit(spec) {
return Ok(unit);
}
Err(Fault::UsageNamed(rt::text(&[&"hdu: invalid --block-size '", &human_sanitize_str(spec), &"'; expected a positive SIZE (e.g. 1, 512, 4096, 1K, 1KB, 1KiB, 1M)"])))
}

pub(crate) fn bdu_check_utf8_slice(arg_no: u64, base_off: u64, slice: &[u8]) -> Result<(), Fault> {
match rt::bytes::validate_utf8(slice) { Ok(()) => {}, Err(Malformed { at }) => {
let bad: u8 = if at < slice.len() as u64 {
slice[at as usize]
} else {
0
};
let err: heme_cli::Utf8Error = heme_cli::Utf8Error { index: arg_no, at: base_off + at, byte: bad };
return Err(Fault::UsageNamed(rt::text(&[&"hdu: ", &err.message()])));
}, };
Ok(())
}

/// Validates UTF-8 on every non-path option token/value in `raw_args` using original 1-based indices
/// before `normalize_short_eq_raw` splits `-X=value` pairs.
pub(crate) fn validate_raw_non_path_args(spec: &heme_cli::Spec, raw_args: &[Bytes]) -> Result<(), Fault> {
let mut i: u64 = 0;
let mut pending_text: bool = false;
let mut pending_path: bool = false;
while i < raw_args.len() as u64 {
let arg_no: u64 = i + 1;
let rb = &raw_args[i as usize];
i += 1;
if pending_path {
pending_path = false;
continue;
}
if pending_text {
bdu_check_utf8_slice(arg_no, 0, rb)?;
pending_text = false;
continue;
}
if rt::bytes::eq(rb, b"--") {
break;
}
if rb.len() > 2 && rb[0] == b'-' && rb[1] == b'-' {
let eq: u64 = rt::bytes::find_byte(rb, 2, rb.len() as u64, b'=');
bdu_check_utf8_slice(arg_no, 0, &rb[..eq as usize])?;
let prefix = &rb[..eq as usize];
let is_path_long: bool = rt::bytes::eq(prefix, b"--export-json") || rt::bytes::eq(prefix, b"--import-file");
if eq < rb.len() as u64 {
if !is_path_long {
bdu_check_utf8_slice(arg_no, eq + 1, &rb[(eq + 1) as usize..rb.len()])?;
}
} else if is_path_long {
pending_path = true;
} else if is_value_long(spec, prefix) {
pending_text = true;
}
continue;
}
if rb.len() > 1 && rb[0] == b'-' {
let mut k: u64 = 1;
while k < rb.len() as u64 {
let c: u8 = rb[k as usize];
if c >= 128 {
let w: u64 = if (c & 0xE0) == 0xC0 {
2
} else if (c & 0xF0) == 0xE0 {
3
} else if (c & 0xF8) == 0xF0 {
4
} else {
rb.len() as u64 - k
};
let end: u64 = if k + w <= rb.len() as u64 {
k + w
} else {
rb.len() as u64
};
bdu_check_utf8_slice(arg_no, k, &rb[k as usize..end as usize])?;
break;
}
if is_value_short(spec, c) {
let is_path_short: bool = c == b'o' || c == b'f';
if k + 1 < rb.len() as u64 {
if !is_path_short {
let start: u64 = if k == 1 && rb[2] == b'=' {
3
} else {
k + 1
};
bdu_check_utf8_slice(arg_no, start, &rb[start as usize..rb.len()])?;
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
pub(crate) fn normalize_short_eq_raw(spec: &heme_cli::Spec, raw_args: &[Bytes]) -> Vec<Bytes> {
let mut out: Vec<Bytes> = Vec::with_capacity(raw_args.len());
let mut after_dd: bool = false;
for i in 0..raw_args.len() as u64 {
let rb = &raw_args[i as usize];
if !after_dd {
if rt::bytes::eq(rb, b"--") {
after_dd = true;
} else if rb.len() >= 3 && rb[0] == b'-' && is_value_short(spec, rb[1]) && rb[2] == b'=' {
let mut head: Bytes = Bytes::with_capacity(2);
rt::push_bytes(&mut head, &rb[..2]);
let mut tail: Bytes = Bytes::with_capacity(rb.len() - 3);
rt::push_bytes(&mut tail, &rb[3..rb.len()]);
out.push(head);
out.push(tail);
continue;
}
}
out.push(rt::clone_vec(&raw_args[i as usize]));
}
out
}

pub fn parse_raw_args(raw_args: &[Bytes]) -> Result<AppOpts, rt::OneOf2<BadSize, Fault>> {
let spec: heme_cli::Spec = command_spec();
validate_raw_non_path_args(&spec, raw_args).map_err(rt::OneOf2::B)?;
let norm: Vec<Bytes> = normalize_short_eq_raw(&spec, raw_args);
let (deref, deref_args): (bool, bool) = resolve_deref_mode(&spec, &norm);
let c: Cli = match 'try_4: {
let m: heme_cli::Matches = match heme_cli::matches_bytes(spec, &norm) { Ok(v) => v, Err(e) => break 'try_4 Err(e) };
Ok(match <Cli as heme_cli::Command>::decode(&m, heme_cli::ROOT_CMD) { Ok(v) => v, Err(e) => break 'try_4 Err(e) })
} { Ok(v) => v, Err(heme_cli::Usage { kind, message, .. }) => return Err(rt::OneOf2::B(match kind {
heme_cli::UsageKind::Version => Fault::Version,
heme_cli::UsageKind::Help(_) => Fault::Help,
heme_cli::UsageKind::Completion(_) => Fault::Help,
heme_cli::UsageKind::Error(_) => Fault::UsageNamed(message),
})), };
if c.block_k && c.block_m {
return Err(rt::OneOf2::B(Fault::UsageNamed(Str::lit("hdu: -k and -m cannot be combined"))));
}
if c.block_bytes && (c.block_k || c.block_m) {
return Err(rt::OneOf2::B(Fault::UsageNamed(Str::lit("hdu: -b cannot be combined with -k or -m"))));
}
// `-B` names its own unit, so it never quietly overrides (or is overridden by) the fixed ones.
if matches!(c.block_size, Some(_)) && (c.block_k || c.block_m || c.block_bytes || c.human) {
return Err(rt::OneOf2::B(Fault::UsageNamed(Str::lit("hdu: -B/--block-size cannot be combined with -k, -m, -b, or -h"))));
}
if c.summarize && let Some(d) = c.max_depth {
return Err(rt::OneOf2::B(Fault::UsageNamed(rt::text(&[&"hdu: summarizing (-s) conflicts with --max-depth=", &d]))));
}
let mut paths: Vec<Str> = Vec::with_capacity(c.paths.len());
let mut raw_paths: Vec<Bytes> = Vec::with_capacity(c.paths.len());
for op in c.paths.iter() {
paths.push(op.path.display_safe());
let mut b: Bytes = Bytes::with_capacity(op.path.len() as usize);
rt::push_bytes(&mut b, op.path.view_of());
raw_paths.push(b);
}
if paths.is_empty() {
paths.push(Str::lit("."));
let mut dot: Bytes = Bytes::with_capacity(1);
rt::push_byte(&mut dot, b'.');
raw_paths.push(dot);
}
let path: Str = paths[0].clone();
let raw_path: Bytes = rt::clone_vec(&raw_paths[0]);
let min_bytes: u64 = match &c.min_bytes {
Some(v) => parse_size(v, c.si).map_err(rt::OneOf2::A)?,
None => 0,
};
let mut max_bytes: Option<u64> = None;
let mut eff_min: u64 = min_bytes;
if let Some(v) = &c.threshold {
// GNU du's --si only formats output; -t/--threshold always keeps K=1024 and KB=1000.
match parse_threshold(v, false).map_err(rt::OneOf2::A)? {
Threshold::Min(bytes) => {
if bytes > eff_min {
eff_min = bytes;
}
},
Threshold::Max(bytes) => {
max_bytes = Some(bytes);
},
}
}
let sort: SortKey = match &c.sort {
Some(v) => parse_sort(v).map_err(rt::OneOf2::B)?,
None => SortKey::Size,
};
// `-B` scales whatever size the row carries and leaves disk allocation on, so it is not `-b`:
// `-b` is apparent size at block size 1, while `-B1` is allocated bytes.
let block: BlockUnit = if let Some(spec) = &c.block_size {
parse_block_size_arg(spec).map_err(rt::OneOf2::B)?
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
for i in 0..c.exclude.len() as u64 {
excludes.push(heme_walk::Glob::parse(&c.exclude[i as usize]));
}
let scan: ScanOpts = ScanOpts { one_file_system: c.one_file_system, exclude_caches: c.exclude_caches, exclude_kernfs: c.exclude_kernfs, threads: c.threads.unwrap_or(0), excludes, count_links: c.count_links, deref, deref_args, force_dt_unknown: false, show_progress: false, kern_dev: None, track_inodes: false, stat_workers: 1 };
let report: ReportOpts = ReportOpts { top: c.top, max_depth: c.max_depth, min_bytes: eff_min, max_bytes, apparent: c.apparent || c.block_bytes, by_ext: c.by_ext, flat: c.flat, tree_view: c.tree, paths_only: c.paths_only || c.print0, nul_delim: c.print0, si: c.si, scan_ms: 0, sort, summarize: c.summarize, total: c.total, block, separate_dirs: c.separate_dirs, inodes: c.inodes, show_time: c.time, skip_hl_dups: false };
let mode: OutputMode = resolve_output_mode(&c, true, paths.len() as u64);
let export_file: Option<Str> = match &c.export_json {
Some(p) => Some(p.display_safe()),
None => None,
};
let import_file: Option<Str> = match &c.import_file {
Some(p) => Some(p.display_safe()),
None => None,
};
Ok(AppOpts { path, raw_path, paths, raw_paths, mode, export_file, import_file, raw_export_file: c.export_json, raw_import_file: c.import_file, read_only: c.read_only, no_tui: c.no_tui, scan, report })
}

pub(crate) fn parse_args(words: &Vec<Str>) -> Result<AppOpts, rt::OneOf2<BadSize, Fault>> {
let mut raw: Vec<Bytes> = Vec::with_capacity(words.len());
for w in words.iter() {
let mut b: Bytes = Bytes::with_capacity(w.len());
rt::push_bytes(&mut b, w.as_bytes());
raw.push(b);
}
parse_raw_args(&raw)
}

pub fn format_io_error(kind: IoKind, path: &str) -> Str {
rt::text(&[&"hdu: ", &(if path.is_empty() {
Str::lit("''")
} else {
human_sanitize_str(path)
}), &": ", &kind.message()])
}

pub fn write_stdout_bytes(raw: &[u8]) -> Result<bool, IoError> {
Ok('try_8: {
match rt::sys::stdio::write_out(raw) { Ok(v) => v, Err(e) => break 'try_8 Err(e) };
Ok(true)
}.map_err(|e| e.with_path("stdout"))?)
}

/// Whether `v` is a long option in `spec` that consumes the following argv word.
pub(crate) fn is_value_long(spec: &heme_cli::Spec, v: &[u8]) -> bool {
heme_cli::next_value_words_bytes(spec, v) > 0
}

/// Whether `b` is a short option in `spec` that consumes a value.
pub(crate) fn is_value_short(spec: &heme_cli::Spec, b: u8) -> bool {
let tok: [u8; 2] = [b'-', b];
heme_cli::next_value_words_bytes(spec, &tok) > 0
}

/// Resolves GNU `du`'s `-H` / `-L` / `-P` flags using last-wins order across `norm` before `--`,
/// skipping values consumed by value-taking options. Returns `(deref, deref_args)`.
pub(crate) fn resolve_deref_mode(spec: &heme_cli::Spec, norm: &[Bytes]) -> (bool, bool) {
let mut deref: bool = false;
let mut deref_args: bool = false;
let mut i: u64 = 0;
while i < norm.len() as u64 {
let rb = &norm[i as usize];
i += 1;
if rt::bytes::eq(rb, b"--") {
break;
}
if rb.len() > 2 && rb[0] == b'-' && rb[1] == b'-' {
let eq: u64 = rt::bytes::find_byte(rb, 2, rb.len() as u64, b'=');
let prefix = &rb[..eq as usize];
if eq == rb.len() as u64 && is_value_long(spec, prefix) {
if i < norm.len() as u64 {
i += 1;
}
} else if rt::bytes::eq(prefix, b"--dereference") {
deref = true;
deref_args = false;
} else if rt::bytes::eq(prefix, b"--dereference-args") {
deref = false;
deref_args = true;
} else if rt::bytes::eq(prefix, b"--no-dereference") {
deref = false;
deref_args = false;
}
continue;
}
if rb.len() > 1 && rb[0] == b'-' {
let mut k: u64 = 1;
while k < rb.len() as u64 {
let ch: u8 = rb[k as usize];
if is_value_short(spec, ch) {
if k + 1 == rb.len() as u64 && i < norm.len() as u64 {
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
pub(crate) fn ncdu_prefix_ok(data: &[u8]) -> Result<bool, NcduError> {
let i: u64 = rt::json::skip_ws(data, 0);
if i >= data.len() as u64 {
return Ok(false);
}
if data[i as usize] != b'[' {
return Err(NcduError { msg: Str::lit("expected an ncdu JSON export beginning with '['"), at: i });
}
Ok(true)
}

/// Reads `-f`'s source (`std.path.OsPath`): stdin or a file, streaming and stopped at `NCDU_MAX_IMPORT_BYTES`.
pub(crate) fn read_ncdu_source_os(path: &OsPath) -> Result<Bytes, rt::OneOf2<IoError, NcduError>> {
let mut buf: Bytes = Bytes::with_capacity(65536);
let mut checked: bool = false;
if path.is_dash() {
loop {
if buf.len() as u64 > NCDU_MAX_IMPORT_BYTES {
return Err(rt::OneOf2::B(NcduError { msg: Str::lit("input exceeds the 256 MiB ncdu import limit"), at: buf.len() as u64 }));
}
let got: u64 = rt::sys::stdio::read_in(&mut buf).map_err(|e| rt::OneOf2::A(e.with_path("stdin")))?;
if got == 0 {
break;
}
if !checked {
checked = ncdu_prefix_ok(&buf).map_err(rt::OneOf2::B)?;
}
}
return Ok(buf);
}
let shown: Str = path.display_safe();
let fd: Fd = rt::sys::fs::open_os(path, OpenHow::Read).map_err(|e| rt::OneOf2::A(e.with_path(&shown)))?;
let _fd_guard = Scoped::new(fd, rt::sys::close_quiet);
let size: u64 = rt::sys::fs::size(fd).map_err(|e| rt::OneOf2::A(e.with_path(&shown)))?;
if size > NCDU_MAX_IMPORT_BYTES {
return Err(rt::OneOf2::B(NcduError { msg: Str::lit("input exceeds the 256 MiB ncdu import limit"), at: size }));
}
loop {
if buf.len() as u64 > NCDU_MAX_IMPORT_BYTES {
return Err(rt::OneOf2::B(NcduError { msg: Str::lit("input exceeds the 256 MiB ncdu import limit"), at: buf.len() as u64 }));
}
let got: u64 = rt::sys::fs::read_some(fd, &mut buf).map_err(|e| rt::OneOf2::A(e.with_path(&shown)))?;
if got == 0 {
break;
}
if !checked {
checked = ncdu_prefix_ok(&buf).map_err(rt::OneOf2::B)?;
}
}
Ok(buf)
}

pub(crate) fn read_ncdu_source(path: &str) -> Result<Bytes, rt::OneOf2<IoError, NcduError>> {
read_ncdu_source_os(&rt::OsPath::from_str(path))
}

pub(crate) fn emit_scan_diags(diags: &Vec<ScanErrDiag>) {
for i in 0..diags.len() as u64 {
rt::sys::stdio::eprintln(&rt::text(&[&"hdu: cannot access '", &human_sanitize_str(&diags[i as usize].path), &"': ", &(Errno { code: diags[i as usize].code }).message()]));
}
}

/// The tree `-f FILE` names, with how many milliseconds the import took.
pub(crate) fn load_import(opts: &AppOpts) -> Result<(Tree, u64), rt::OneOf2<IoError, NcduError>> {
let src: OsPath = match &opts.raw_import_file {
Some(p) => p.clone(),
None => rt::OsPath::from_str(opts.import_file.as_deref().unwrap_or("-")),
};
let t0: u64 = now_ns();
let data: Bytes = read_ncdu_source_os(&src)?;
Ok((import_ncdu(&data).map_err(rt::OneOf2::B)?, (now_ns() - t0) / 1_000_000))
}

/// The scan root's tree and its still-active scanner; the caller checks `root_errno`, so a root
/// that cannot be opened is reported the same way whether or not progress is drawn.
pub(crate) fn open_root_scan(opts: &AppOpts, with_progress: bool) -> (Tree, Scanner) {
if with_progress {
scan_tree_bytes_with_progress(&opts.raw_path, opts.scan.clone_opts())
} else {
Scanner::start_bytes(&opts.raw_path, opts.scan.clone_opts())
}
}

pub(crate) fn write_info_out(s: &str) -> MainExit {
match 'try_14: {
let _ = match write_stdout_bytes(s.as_bytes()) { Ok(v) => v, Err(e) => break 'try_14 Err(e) };
Ok(MainExit::Code(0))
} { Ok(v) => v, Err(IoError { kind, .. }) => if matches!(kind, IoKind::BrokenPipe) {
MainExit::BrokenPipe
} else {
rt::sys::stdio::eprintln(&format_io_error(kind, "stdout"));
MainExit::Code(1)
}, }
}

pub(crate) fn stdout_err_or_epipe(e: IoError) -> Result<Option<u8>, IoError> {
let IoError { kind, path } = e;
if matches!(kind, IoKind::BrokenPipe) {
return Err(IoError { kind, path });
}
rt::sys::stdio::eprintln(&format_io_error(kind, "stdout"));
Ok(Some(1))
}

/// Writes a finished report, propagating `BrokenPipe` to `main` and reporting other write errors as `Some(1)`.
pub(crate) fn write_stdout_or_fail(raw: &[u8]) -> Result<Option<u8>, IoError> {
Ok(match 'try_15: {
let _ = match write_stdout_bytes(raw) { Ok(v) => v, Err(e) => break 'try_15 Err(e) };
Ok(None)
} { Ok(v) => v, Err(e) => stdout_err_or_epipe(e)?, })
}

/// Writes an unbounded listing as it is rendered, propagating `BrokenPipe` to `main`.
pub(crate) fn stream_listing(tree: &Tree, opts: ReportOpts, paths: bool) -> Result<Option<u8>, IoError> {
let mut ob: StdoutWriter = rt::StdoutWriter::new();
Ok(match 'try_16: {
if paths {
match render_paths_stream(tree, opts, &mut ob) { Ok(v) => v, Err(e) => break 'try_16 Err(e) };
} else {
match render_tree_stream(tree, opts, &mut ob) { Ok(v) => v, Err(e) => break 'try_16 Err(e) };
}
match ob.flush() { Ok(v) => v, Err(e) => break 'try_16 Err(e) };
Ok(None)
} { Ok(v) => v, Err(e) => stdout_err_or_epipe(e)?, })
}

pub fn should_show_progress(opts: &AppOpts, stderr_tty: bool) -> bool {
stderr_tty && !matches!(opts.mode, OutputMode::Json) && !matches!(opts.mode, OutputMode::Paths) && !(matches!(opts.mode, OutputMode::ExportNcdu) && opts.export_file.as_deref().unwrap_or("-") == "-")
}

pub fn should_use_tui(opts: &AppOpts) -> bool {
matches!(opts.mode, OutputMode::Auto) && rt::sys::stdio::is_tty(0) && rt::sys::stdio::is_tty(1)
}

/// On POSIX (`std.os.target_os() < 2`), probes real `fd 0` while still in cooked (`ICANON`) mode
/// before opening the alternate-screen TUI. When `script` wraps `bdu` with `</dev/null`,
/// `script` attaches a PTY to `fd 0` and `fd 1` (`isatty(0) && isatty(1)`) and immediately queues
/// `VEOF` (`Ctrl-D`). Detecting that zero-length canonical EOF (or `Ctrl-D` / `NUL`) falls back
/// cleanly to non-TUI output, while any genuine type-ahead byte is forwarded into `run_tui`.
/// On Windows, returns `(false, .None)` directly because `Stdio.is_tty` checks Win32 `GetConsoleMode`.
pub(crate) fn probe_stdin_tty_eof() -> (bool, Option<u8>) {
{
if rt::os::term_poll(0, rt::os::POLLIN, 15) <= 0 {
return (false, None);
}
let mut one: [u8; 1] = [0];
loop {
let got_res: Result<i64, i32> = match 'try_18: {
Ok(Ok(match rt::host::os::libc::read(0, &mut one) { Ok(v) => v, Err(e) => break 'try_18 Err(e) }))
} { Ok(v) => v, Err(Errno { code }) => Err(code), };
match got_res {
Err(code) => if code == libc::EINTR {
continue;
} else {
return (false, None);
},
Ok(got) => {
if got <= 0 {
return (true, None);
}
let b: u8 = one[0];
if b == 4 || b == 0 {
return (true, None);
}
return (false, Some(b));
},
}
}
}
}

pub(crate) fn needs_ext_du(opts: ReportOpts) -> bool {
opts.separate_dirs || opts.inodes || opts.show_time
}

pub fn can_use_streaming_summary(opts: &AppOpts, want_tui: bool) -> bool {
if want_tui || matches!(opts.import_file, Some(_)) || matches!(opts.mode, OutputMode::ExportNcdu) || opts.report.tree_view || opts.scan.deref_args || needs_ext_du(opts.report) {
return false;
}
let eff: Option<u64> = match opts.mode {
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
pub(crate) fn run_forest_opts(opts: &AppOpts) -> Result<u8, IoError> {
if matches!(opts.mode, OutputMode::ExportNcdu) {
rt::sys::stdio::eprintln("hdu: -o/--export-json accepts exactly one path");
return Ok(2);
}
let forest: Forest = if opts.raw_paths.len() == opts.paths.len() {
scan_forest(&opts.raw_paths, &opts.scan.clone_opts())?
} else {
let mut rawp: Vec<Bytes> = Vec::with_capacity(opts.paths.len());
for k in 0..opts.paths.len() as u64 {
let mut b: Bytes = Bytes::with_capacity(opts.paths[k as usize].len());
rt::push_bytes(&mut b, opts.paths[k as usize].as_bytes());
rawp.push(b);
}
scan_forest(&rawp, &opts.scan.clone_opts())?
};
let mut errs: u64 = 0;
for i in 0..forest.trees.len() as u64 {
emit_scan_diags(&forest.trees[i as usize].diag_errors);
errs += forest.trees[i as usize].error_count;
}
let mut out: Bytes = Bytes::with_capacity(8192);
match opts.mode {
OutputMode::Json => render_forest_json(&forest, opts.report, &mut out),
OutputMode::Paths => render_forest_paths(&forest, opts.report, &mut out),
OutputMode::Du => if needs_ext_du(opts.report) {
render_forest_du_ext(&forest, opts.report, &mut out);
} else {
render_forest_du(&forest, opts.report, &mut out);
},
OutputMode::Human | OutputMode::Auto | OutputMode::ExportNcdu => render_forest_human(&forest, opts.report, &mut out),
}
if let Some(code) = write_stdout_or_fail(&out)? {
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

pub fn run_with_raw_args(raw_args: &Vec<Bytes>) -> Result<u8, rt::OneOf4<BadSize, Fault, IoError, NcduError>> {
let mut opts: AppOpts = parse_raw_args(raw_args).map_err(|e| match e { rt::OneOf2::A(e) => rt::OneOf4::A(e), rt::OneOf2::B(e) => rt::OneOf4::B(e) })?;
if opts.paths.len() > 1 && matches!(opts.import_file, None) {
return Ok(run_forest_opts(&opts).map_err(rt::OneOf4::C)?);
}
let mut want_tui: bool = should_use_tui(&opts);
let mut init_byte: Option<u8> = None;
if want_tui {
let (at_eof, pre) = probe_stdin_tty_eof();
if at_eof {
want_tui = false;
} else {
init_byte = pre;
}
}
opts.scan.show_progress = !want_tui && should_show_progress(&opts, rt::sys::stdio::is_tty(2));
let streaming = can_use_streaming_summary(&opts, want_tui);
let tried_du_sum = streaming && matches!(opts.mode, OutputMode::Du) && (opts.report.summarize || opts.report.max_depth == Some(0)) && can_fast_du_summarize(&opts.scan);
if tried_du_sum {
let fopts: FastSumOpts = FastSumOpts { threads: opts.scan.threads, apparent: opts.report.apparent, count_links: opts.scan.count_links, one_file_system: opts.scan.one_file_system };
if let Some(res) = try_scan_du_summarize_linux(&opts.raw_path, fopts, &opts.scan.excludes) {
return Ok(emit_fast_du_sum(&res, opts.report).map_err(rt::OneOf4::C)?);
}
}
let mut out: Bytes = Bytes::with_capacity(8192);
if streaming {
let mut scan_rep: ReportOpts = opts.report;
if matches!(opts.mode, OutputMode::Du) {
scan_rep.top = Some(0);
} else if matches!(opts.mode, OutputMode::Json) || (!opts.report.flat && (matches!(opts.mode, OutputMode::Human) || matches!(opts.mode, OutputMode::Auto))) {
scan_rep.skip_hl_dups = true;
}
let fast_rep: Option<SummaryReport> = if !tried_du_sum && can_fast_du_summarize(&opts.scan) && matches!(scan_rep.sort, SortKey::Size) {
try_scan_summary_linux(&opts.raw_path, &opts.scan, scan_rep, matches!(opts.mode, OutputMode::Du))
} else {
None
};
let rep_res: Result<SummaryReport, i32> = match fast_rep {
Some(r) => Ok(r),
None => scan_summary_bytes(&opts.raw_path, opts.scan.clone_opts(), scan_rep),
};
let rep: SummaryReport = match rep_res {
Ok(r) => r,
Err(code) => {
let e: IoError = rt::sys::io_of(code, &opts.path);
// `--json` promises a JSON document on stdout: a root that cannot be opened still
// answers one that names the failure, and the non-zero exit says it failed.
if matches!(opts.mode, OutputMode::Json) {
render_json_root_error(&opts.path, &e.kind.message(), &mut out);
if let Some(code) = write_stdout_or_fail(&out).map_err(rt::OneOf4::C)? {
return Ok(code);
}
return Ok(1);
}
return Err(rt::OneOf4::C(e));
},
};
let json_root_err: bool = matches!(opts.mode, OutputMode::Json) && rep.root_open_errno != 0;
if !json_root_err {
emit_scan_diags(&rep.diag_errors);
}
opts.report.scan_ms = rep.scan_ms;
match opts.mode {
OutputMode::ExportNcdu => {},
OutputMode::Json => if json_root_err {
render_json_root_error(&opts.path, &rt::sys::io_of(rep.root_open_errno, &opts.path).kind.message(), &mut out);
} else {
render_json_summary(&rep, opts.report, &mut out);
},
OutputMode::Paths => render_paths_summary(&rep, opts.report, &mut out),
OutputMode::Human | OutputMode::Auto => render_human_summary(&rep, opts.report, &mut out),
OutputMode::Du => render_du_summary(&rep, opts.report, opts.report.total, &mut out),
}
if let Some(code) = write_stdout_or_fail(&out).map_err(rt::OneOf4::C)? {
return Ok(code);
}
return Ok(if rep.error_count > 0 {
1
} else {
0
});
}
let imported: bool = matches!(opts.import_file, Some(_));
if want_tui {
let mut st: BrowserState = BrowserState::new(BrowserOpts { apparent: opts.report.apparent, si: opts.report.si, read_only: opts.read_only || imported, imported });
let snapshot: Option<Tree> = if imported {
let (t, _ms) = load_import(&opts).map_err(|e| match e { rt::OneOf2::A(e) => rt::OneOf4::C(e), rt::OneOf2::B(e) => rt::OneOf4::D(e) })?;
Some(t)
} else {
None
};
return Ok(run_tui(snapshot, &mut st, &opts.path, &opts.raw_path, &opts.scan, init_byte).map_err(rt::OneOf4::C)?);
}
let (mut tree, mut sc, import_ms) = if imported {
let (t, ms) = load_import(&opts).map_err(|e| match e { rt::OneOf2::A(e) => rt::OneOf4::C(e), rt::OneOf2::B(e) => rt::OneOf4::D(e) })?;
(t, Scanner::idle(), ms)
} else {
let (t, s) = open_root_scan(&opts, opts.scan.show_progress);
if s.root_errno != 0 && !s.root_open_only {
let e: IoError = rt::sys::io_of(s.root_errno, &opts.path);
if matches!(opts.mode, OutputMode::Json) {
render_json_root_error(&opts.path, &e.kind.message(), &mut out);
if let Some(code) = write_stdout_or_fail(&out).map_err(rt::OneOf4::C)? {
return Ok(code);
}
return Ok(1);
}
return Err(rt::OneOf4::C(e));
}
(t, s, 0u64)
};
if sc.is_active() {
sc.scan_all(&mut tree);
}
tree.finalize_hardlinks();
let json_root_err: bool = matches!(opts.mode, OutputMode::Json) && sc.root_open_only;
if !json_root_err {
emit_scan_diags(&tree.diag_errors);
}
opts.report.scan_ms = if imported {
import_ms
} else {
sc.elapsed_ms
};
if matches!(opts.mode, OutputMode::ExportNcdu) {
let dst: OsPath = match &opts.raw_export_file {
Some(p) => p.clone(),
None => rt::OsPath::from_str(opts.export_file.as_deref().unwrap_or("-")),
};
export_ncdu_to_os(&tree, rt::time::wall_ns() / 1_000_000_000, &dst).map_err(rt::OneOf4::C)?;
return Ok(if tree.error_count > 0 {
1
} else {
0
});
}
// The two views with no bound on their row count are written as they are rendered, so a
// million leaves cost one line of buffer instead of the whole document.
let streamed: bool = matches!(opts.mode, OutputMode::Paths) || (matches!(opts.mode, OutputMode::Human) && opts.report.tree_view);
let io: Option<u8> = if streamed {
stream_listing(&tree, opts.report, matches!(opts.mode, OutputMode::Paths)).map_err(rt::OneOf4::C)?
} else {
match opts.mode {
OutputMode::ExportNcdu => {},
OutputMode::Json => if json_root_err {
render_json_root_error(&opts.path, &rt::sys::io_of(sc.root_errno, &opts.path).kind.message(), &mut out);
} else {
render_json(&tree, opts.report, &mut out);
},
OutputMode::Paths => {},
OutputMode::Human | OutputMode::Auto => render_human(&tree, opts.report, &mut out),
OutputMode::Du => if needs_ext_du(opts.report) {
let _ = render_du_tree_ext(&tree, opts.report, opts.report.total, &mut out);
} else {
render_du_tree(&tree, opts.report, opts.report.total, &mut out);
},
}
write_stdout_or_fail(&out).map_err(rt::OneOf4::C)?
};
if let Some(code) = io {
return Ok(code);
}
if tree.error_count > 0 {
Ok(1)
} else {
Ok(0)
}
}

pub(crate) fn emit_fast_du_sum(res: &FastSumResult, report: ReportOpts) -> Result<u8, IoError> {
if !res.diags.is_empty() {
emit_scan_diags(&res.diags);
}
let mut out: Bytes = Bytes::with_capacity(res.clean_raw.len() + 64);
if size_ok(res.total, report) {
push_du_size(&mut out, res.total, report.block, report.si);
rt::push_byte(&mut out, 9);
rt::push_bytes(&mut out, &res.clean_raw);
rt::push_byte(&mut out, 10);
}
if report.total {
push_du_size(&mut out, res.total, report.block, report.si);
rt::push_bytes(&mut out, "\ttotal\n".as_bytes());
}
if let Some(code) = write_stdout_or_fail(&out)? {
return Ok(code);
}
if res.errors > 0 {
Ok(1)
} else {
Ok(0)
}
}

pub fn main() -> u8 {
{
let guard: Option<SigpipeGuard> = rt::sys::ignore_sigpipe_scoped().ok();
let raw_args: Vec<Bytes> = rt::os::args_bytes();
let outcome: MainExit = match 'try_21: {
Ok(MainExit::Code(match run_with_raw_args(&raw_args) { Ok(v) => v, Err(e) => break 'try_21 Err(e) }))
} { Ok(v) => v, Err(rt::OneOf4::B(Fault::Help)) => write_info_out(&usage_text()), Err(rt::OneOf4::B(Fault::Version)) => write_info_out(&rt::text(&[&VERSION, &"\n"])), Err(rt::OneOf4::B(Fault::Usage)) => {
rt::sys::stdio::eprintln("hdu: invalid arguments; try `hdu --help`");
MainExit::Code(2)
}, Err(rt::OneOf4::B(Fault::UsageNamed(message))) => {
rt::sys::stdio::eprintln(message.trim_ascii());
MainExit::Code(2)
}, Err(rt::OneOf4::A(BadSize { text })) => {
rt::sys::stdio::eprintln(&rt::text(&[&"hdu: invalid size '", &human_sanitize_str(&text), &"'"]));
MainExit::Code(2)
}, Err(rt::OneOf4::D(NcduError { msg, at })) => {
rt::sys::stdio::eprintln(&rt::text(&[&"hdu: ncdu parse error at byte ", &at, &": ", &msg]));
MainExit::Code(2)
}, // A closed stdout pipe re-raises SIGPIPE when inherited as default (exit 141, silent);
// under SIG_IGN or for any other I/O error, prints diagnostics and exits 1 like GNU du.
Err(rt::OneOf4::C(IoError { kind, path })) => if matches!(kind, IoKind::BrokenPipe) {
MainExit::BrokenPipe
} else {
rt::sys::stdio::eprintln(&format_io_error(kind, &path));
MainExit::Code(1)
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
MainExit::BrokenPipe => {
rt::sys::stdio::eprintln(&format_io_error(IoKind::BrokenPipe, "stdout"));
1
},
MainExit::Code(code) => code,
}
}
}
