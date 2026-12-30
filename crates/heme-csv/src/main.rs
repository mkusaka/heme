//! `apps/bcsv/main.blood`.
use crate::*;

/// The tool's release identity, stated once: `--version` and the usage text both read these two
/// constants instead of repeating the name or number.
pub const TOOL: &str = "hcsv";

pub const VERSION_TRIPLE: &str = env!("CARGO_PKG_VERSION");

pub(crate) const ABOUT: &str = concat!("hcsv ", env!("CARGO_PKG_VERSION"), " - RFC 4180 CSV/TSV count, select, filter and rewrite");

pub(crate) const AFTER_HELP: &str = "Read stdin with - or omit FILE. Use -- before a literal --value or FILE.
COL is a 1-based index or one decoded header name; quote select items containing , \" or newline.
CSV output keeps the input dialect. to-tsv uses tab and double quote.
exit: 0 ok or closed pipe, 2 usage, parse or I/O error";

/// `bcsv`: CLI parsing, high-water-mark buffered stdout encoding, 64 KiB streaming chunk I/O over
/// `pkg/csv`'s `StreamReader`, dispatch, and actionable 1-line error reporting. CSV/TSV sinks and
/// transforms live in `ops.blood`; all parsing rules live in `pkg/csv`.
#[derive(Clone, Debug)]
pub enum Fault {
Usage(Str),
}

#[derive(Clone, Copy, Debug)]
pub enum BadUtf8 {
Invalid { line: u64, at: u64 },
}

pub(crate) const IN_CHUNK: u64 = 65536;

pub(crate) const MAX_JOBS: u64 = 32;

pub(crate) const OUT_FLUSH: u64 = 65536;

pub(crate) const OUT_CAP: u64 = 73728;

pub(crate) const SWAR_LO: u64 = 0x0101_0101_0101_0101;

pub(crate) const SWAR_HI: u64 = 0x8080_8080_8080_8080;

/// A `bcsv` verb, parsed from argv once. Arity, the input-file slot, the sink layout and dispatch
/// all read this instead of re-comparing the command word.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cmd {
Count,
Index,
Stats,
Headers,
Select,
Filter,
Slice,
ToTsv,
ToJson,
Dump,
}

pub(crate) const ALL_CMDS: [Cmd; 10] = [Cmd::Count, Cmd::Index, Cmd::Stats, Cmd::Headers, Cmd::Select, Cmd::Filter, Cmd::Slice, Cmd::ToTsv, Cmd::ToJson, Cmd::Dump];

/// Compare the first operand in byte space, before we know which later operands
/// are paths. A malformed verb still gets the ordinary argv-number diagnostic.
pub fn parse_cmd(s: &[u8]) -> Option<Cmd> {
for &cmd in ALL_CMDS.iter() {
if rt::bytes::eq(s, cmd.name().as_bytes()) {
return Some(cmd);
}
}
None
}

impl Cmd {
/// The command word the user typed for `c`.
pub fn name(self) -> Str {
match self {
Cmd::Count => Str::lit("count"),
Cmd::Index => Str::lit("index"),
Cmd::Stats => Str::lit("stats"),
Cmd::Headers => Str::lit("headers"),
Cmd::Select => Str::lit("select"),
Cmd::Filter => Str::lit("filter"),
Cmd::Slice => Str::lit("slice"),
Cmd::ToTsv => Str::lit("to-tsv"),
Cmd::ToJson => Str::lit("to-json"),
Cmd::Dump => Str::lit("dump"),
}
}
}

impl Cmd {
/// How many operands follow the verb word: `select` and `stats` take COL, `filter` COL OP VAL.
pub fn arity(self) -> u64 {
match self {
Cmd::Select | Cmd::Stats => 1,
Cmd::Filter => 3,
_ => 0,
}
}
}

impl Cmd {
/// Zero-based positional index of FILE, including the verb at index zero.
pub fn file_slot(self) -> u64 {
1 + self.arity()
}
}

impl Cmd {
pub(crate) fn synopsis(self) -> Str {
match self {
Cmd::Index => rt::text(&[&self.name(), &" [-o PATH] [--stride N] FILE"]),
Cmd::Stats => rt::text(&[&self.name(), &" COL"]),
Cmd::Select => rt::text(&[&self.name(), &" COLS"]),
Cmd::Filter => rt::text(&[&self.name(), &" COL OP VAL"]),
Cmd::Slice => rt::text(&[&self.name(), &" [--start N] [--len M]"]),
Cmd::Count | Cmd::Headers | Cmd::ToTsv | Cmd::ToJson | Cmd::Dump => self.name(),
}
}
}

impl Cmd {
pub(crate) fn summary(self) -> Str {
match self {
Cmd::Count => Str::lit("data rows and first-row columns, separated by a tab"),
Cmd::Index => Str::lit("build a row-offset sidecar index (default FILE.idx)"),
Cmd::Stats => Str::lit("count, sum, min, max, mean and population stddev of finite numbers"),
Cmd::Headers => Str::lit("numbered decoded header names (\\t, \\n, \\r and \\\\ escaped)"),
Cmd::Select => Str::lit("1-based indices or names (1,3 or a,\"b,c\"; double \" inside quotes)"),
Cmd::Filter => Str::lit("OP is ==, !=, contains, >, <, >=, or <="),
Cmd::Slice => Str::lit("zero-based data window; keeps the header"),
Cmd::ToTsv => Str::lit("rewrite as tab-separated"),
Cmd::ToJson => Str::lit("one JSON object a row, keyed by the header"),
Cmd::Dump => Str::lit("canonical JSON arrays, for checking a parser"),
}
}
}

/// What a parsed command line asks `bcsv` to do: run a verb, print help, or print the version.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
Run(Cmd),
Help,
Version,
}

/// Where tabular input comes from: omitted (refused on a TTY), explicit `-` (allowed on a TTY),
/// or a file path preserved as raw OS bytes.
#[derive(Debug)]
pub enum Input {
ImplicitStdin,
ExplicitStdin,
File(OsPath),
}

impl Input {
pub fn is_stdin(&self) -> bool {
!matches!(self, Input::File(..))
}
}

#[derive(Debug)]
pub struct Opts {
pub action: Action,
pub args: Vec<Str>,
pub filter_op: Option<FilterOp>,
pub input: Input,
pub delim: u8,
pub quote: u8,
pub comment: Option<u8>,
pub max_field_bytes: u64,
pub jobs: u64,
pub headers: bool,
pub strict: bool,
pub bom: bool,
pub start: Option<u64>,
pub len: Option<u64>,
pub index_out: Option<OsPath>,
pub index_stride: Option<u64>,
}

pub(crate) fn opts_for(action: Action) -> Opts {
Opts { action, args: Vec::new(), input: Input::ImplicitStdin, delim: b',', quote: b'"', comment: None, max_field_bytes: heme_csv_lib::Options::rfc4180().max_field_bytes, headers: true, strict: false, bom: true, filter_op: None, jobs: 1, start: None, len: None, index_out: None, index_stride: None }
}

pub fn usage() -> Str {
heme_cli::help(&help_spec(), heme_cli::ROOT_CMD, heme_cli::HelpLevel::Long)
}

pub(crate) fn dialect_byte(s: &str, name: &str) -> Result<u8, Fault> {
if s == "\\t" || s == "tab" {
return Ok(b'\t');
}
if s.len() != 1 || s.as_bytes()[0] == b'\n' || s.as_bytes()[0] == b'\r' {
return Err(Fault::Usage(rt::text(&[&name, &" must be one byte other than CR or LF (or \\t / tab), got '", &s, &"'"])));
}
Ok(s.as_bytes()[0])
}

/// The option grammar, shared by parsing, pre-scan arity lookup, and `--help`. Operands live in
/// `PreparedRaw.pos_ops`, decoded from argv once by `prepare_raw`, so the parser never re-reads a
/// positional and no placeholder is needed.
#[derive(Debug, Default)]
pub(crate) struct Cli {
pub delimiter: Option<Str>,
pub tsv: bool,
pub quote: Option<Str>,
pub comment: Option<Str>,
pub max_field_bytes: Option<u64>,
pub jobs: Option<u64>,
pub start: Option<u64>,
pub len: Option<u64>,
/// An `OsPath` keeps `-o` / `--output=` bytes lossless on POSIX and fails closed on Windows.
pub output: Option<OsPath>,
pub stride: Option<u64>,
pub no_headers: bool,
pub strict: bool,
pub bom: bool,
pub keep_bom: bool,
pub version: bool,
}

pub(crate) fn parse_spec() -> heme_cli::Spec {
heme_cli::describe::<Cli>(TOOL)
}

pub(crate) fn help_spec() -> heme_cli::Spec {
let mut spec: heme_cli::Spec = heme_cli::root(Str::from(TOOL), Str::from(ABOUT));
<Cli as heme_cli::Command>::spec(&mut spec, heme_cli::ROOT_CMD);
for &cmd in ALL_CMDS.iter() {
let _ = heme_cli::sub(&mut spec, heme_cli::ROOT_CMD, cmd.synopsis(), cmd.summary());
}
heme_cli::with_wrap(heme_cli::with_after_help(heme_cli::with_usage_lines(spec, vec![rt::text(&[&TOOL, &" [OPTIONS] COMMAND [ARGS] [FILE]"])]), AFTER_HELP), 0)
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum PendingVal {
Text,
Path,
NonNegStart,
NonNegLen,
NonNegStride,
}

pub(crate) fn check_nonneg(flag: &str, w: &str) -> Result<(), Fault> {
if w.starts_with("-") {
return Err(Fault::Usage(rt::text(&[&"invalid value '", &w, &"' for '", &flag, &"': must be a non-negative integer"])));
};
Ok(())
}

pub(crate) fn pending_kind(spec: &heme_cli::Spec, w: &str) -> PendingVal {
let opt: Option<heme_cli::ArgId> = if w.starts_with("--") {
spec.find_option(heme_cli::ROOT_CMD, w)
} else {
// `cli.next_value_words_bytes` returned > 0, so the final short unit consumes the value.
let mut last_start: u64 = 1;
let mut j: u64 = 1;
while j < w.len() as u64 {
last_start = j;
j += rt::text::decode_char(w, j).len;
}
let spelling: Str = rt::text(&[&"-", &&w[last_start as usize..w.len()]]);
spec.find_option(heme_cli::ROOT_CMD, &spelling)
};
let Some(a) = opt else {
return PendingVal::Text;
};
let field = spec.field(a);
if field == "output" {
PendingVal::Path
} else if field == "start" {
PendingVal::NonNegStart
} else if field == "len" {
PendingVal::NonNegLen
} else if field == "stride" {
PendingVal::NonNegStride
} else {
PendingVal::Text
}
}

pub(crate) fn check_inline_nonneg(spec: &heme_cli::Spec, w: &str) -> Result<(), Fault> {
if !w.starts_with("--") {
return Ok(());
}
let eq: u64 = match rt::text::find(w, "=") { Ok(v) => v, Err(_) => return Ok(()) };
let name = &w[2..eq as usize];
let Some(a) = spec.find_option(heme_cli::ROOT_CMD, &w[..eq as usize]) else {
return Ok(());
};
let field = spec.field(a);
if field == "start" || field == "len" || field == "stride" {
check_nonneg(&rt::text(&[&"--", &name]), &w[(eq + 1) as usize..w.len()])?;
};
Ok(())
}

/// Whether `rb` carries a standalone inline `output` `OsPath` value (`--output=<raw>` or
/// `-o<raw>`, excluding bundled clusters like `-ho<raw>` or `-Vo<raw>`), queried from `spec`
/// so raw OS bytes stay unvalidated on POSIX.
pub(crate) fn is_raw_inline_output(spec: &heme_cli::Spec, rb: &[u8]) -> bool {
if rb.len() >= 3 && rb[0] == b'-' && rb[1] == b'-' {
let eq = rt::bytes::find_byte(rb, 2, rb.len() as u64, b'=');
if eq >= rb.len() as u64 {
return false;
}
let spelling = match bytes_to_str(&rb[..eq as usize]) { Ok(v) => v, Err(_) => return false };
return matches!(spec.find_option(heme_cli::ROOT_CMD, &spelling), Some(a) if spec.field(a) == "output");
}
if rb.len() <= 2 || rb[0] != b'-' {
return false;
}
let unit = match bytes_to_str(&rb[1..2]) { Ok(v) => v, Err(_) => return false };
let spelling: Str = rt::text(&[&"-", &unit]);
matches!(spec.find_option(heme_cli::ROOT_CMD, &spelling), Some(a) if spec.field(a) == "output")
}

/// What one byte-space pass over argv yields: the option words `cli.matches_bytes` reads, every
/// operand with its raw OS bytes and argv number, and whether `-h` was written.
#[derive(Debug)]
pub(crate) struct PreparedRaw {
/// Option words and their values only. Operands are this scan's alone, so the option parser
/// never re-tokenizes a command word, a predicate or a path.
pub opt_words: Vec<Bytes>,
pub cmd: Option<Cmd>,
pub pos_ops: Vec<heme_cli::RawOperand>,
pub pos_arg_nos: Vec<u64>,
pub help: bool,
}

/// Strict UTF-8 on every operand except the input file, whose raw OS bytes stay lossless on POSIX
/// (Windows paths must be UTF-8). Runs before the option parser, so an ill-formed operand reports
/// its own argv number instead of a placeholder token's.
pub(crate) fn bcsv_validate_pos_utf8(cmd: Option<Cmd>, pos: &[heme_cli::RawOperand], pos_arg_nos: &[u64]) -> Result<(), Fault> {
if pos.is_empty() {
return Ok(());
}
let cmd_no: u64 = if !pos_arg_nos.is_empty() {
pos_arg_nos[0]
} else {
1
};
if matches!(cmd, None) {
bcsv_check_utf8(cmd_no, pos[0].path.view_of())?;
}
let file_slot: u64 = match cmd {
Some(c) => c.file_slot(),
None => 0,
};
let keeps_raw: bool = true;
for k in 1u64..pos.len() as u64 {
let is_raw_file: bool = k == file_slot;
if !is_raw_file {
let ano: u64 = if k < pos_arg_nos.len() as u64 {
pos_arg_nos[k as usize]
} else {
k + 1
};
bcsv_check_utf8(ano, pos[k as usize].path.view_of())?;
}
}
Ok(())
}

pub(crate) fn bcsv_utf8_fault(arg_no: u64, slice: &[u8], at: u64) -> Fault {
let bad: u8 = if at < slice.len() as u64 {
slice[at as usize]
} else {
0
};
let err: heme_cli::Utf8Error = heme_cli::Utf8Error { index: arg_no, at, byte: bad };
Fault::Usage(err.message())
}

pub(crate) fn bcsv_check_utf8(arg_no: u64, slice: &[u8]) -> Result<(), Fault> {
match rt::bytes::validate_utf8(slice) { Ok(()) => {}, Err(Malformed { at }) => return Err(bcsv_utf8_fault(arg_no, slice, at)), };
Ok(())
}

pub(crate) fn bcsv_require_utf8(arg_no: u64, slice: &[u8]) -> Result<Str, Fault> {
Ok(match bytes_to_str(slice) { Ok(v) => v, Err(Malformed { at }) => return Err(bcsv_utf8_fault(arg_no, slice, at)), })
}

pub(crate) fn bcsv_raw_of_words(words: &[Str]) -> Vec<Bytes> {
let mut out: Vec<Bytes> = Vec::with_capacity(words.len());
for w in words.iter() {
let tmp = w.as_bytes().to_vec();
out.push(tmp);
}
out
}

/// Preserve negative numbers and the historical -h/-d literals in the value slot.
/// Other flag-like values require -- so a misspelled option cannot become a predicate.
pub(crate) fn is_filter_literal(w: &str) -> bool {
if w == "-h" || w == "-d" {
return true;
}
if w.len() < 2 || w.as_bytes()[0] != b'-' {
return false;
}
let b = w.as_bytes()[1];
(b >= b'0' && b <= b'9') || b == b'.'
}

/// Pre-scans `raw` once in byte space, querying `cli.next_value_words_bytes` for option arity:
/// validates non-negative `--start`/`--len`/`--stride` values and strict UTF-8 on every option
/// word/value, while keeping every operand here with its raw OS bytes. `--output` values stay
/// unvalidated because the option parser reads them as `OsPath`.
pub(crate) fn prepare_raw(spec: &heme_cli::Spec, raw: &[Bytes]) -> Result<PreparedRaw, Fault> {
let mut opt_words: Vec<Bytes> = Vec::with_capacity(raw.len());
let mut pos_ops: Vec<heme_cli::RawOperand> = Vec::new();
let mut pos_arg_nos: Vec<u64> = Vec::new();
let mut pending_left: u64 = 0;
let mut pending: PendingVal = PendingVal::Text;
let mut literal: bool = false;
let mut cmd: Option<Cmd> = None;
let mut help = false;
for idx in 0..raw.len() as u64 {
let arg_no: u64 = idx + 1;
let rb = &raw[idx as usize];
if pending_left > 0 {
if !matches!(pending, PendingVal::Path) {
let w: Str = bcsv_require_utf8(arg_no, rb)?;
match pending {
PendingVal::NonNegStart => check_nonneg("--start", &w)?,
PendingVal::NonNegLen => check_nonneg("--len", &w)?,
PendingVal::NonNegStride => check_nonneg("--stride", &w)?,
PendingVal::Text | PendingVal::Path => {},
}
}
opt_words.push(rt::clone_vec(&raw[idx as usize]));
pending_left -= 1;
} else if literal || rb.len() <= 1 || rb[0] != b'-' {
if pos_ops.is_empty() {
cmd = parse_cmd(rb);
}
pos_ops.push(heme_cli::RawOperand { path: rt::OsPath::from_bytes(rb), after_double_dash: literal });
pos_arg_nos.push(arg_no);
} else if rt::bytes::eq(rb, b"--") {
literal = true;
} else if is_raw_inline_output(spec, rb) {
// A path isn't text: forward inline `OsPath` bytes untouched; empty is refused on decode.
opt_words.push(rt::clone_vec(&raw[idx as usize]));
} else {
let w: Str = bcsv_require_utf8(arg_no, rb)?;
if matches!(cmd, Some(Cmd::Filter)) && pos_ops.len() == 3 && is_filter_literal(&w) {
// A predicate is data, not a flag: `filter col '<' -7`, or the -h/-d literals.
pos_ops.push(heme_cli::RawOperand { path: rt::OsPath::from_str(&w), after_double_dash: false });
pos_arg_nos.push(arg_no);
} else if w == "--help" || w == "--help-all" || w == "-h" {
help = true;
} else {
let need = heme_cli::next_value_words_bytes(spec, rb);
if need > 0 {
pending_left = need;
pending = pending_kind(spec, &w);
} else {
check_inline_nonneg(spec, &w)?;
}
opt_words.push(rt::clone_vec(&raw[idx as usize]));
}
}
}
Ok(PreparedRaw { cmd, opt_words, pos_ops, pos_arg_nos, help })
}

pub(crate) fn has_flag_arg(raw: &[Bytes]) -> bool {
for i in 0..raw.len() as u64 {
let rb = &raw[i as usize];
if rb.len() > 1 && rb[0] == b'-' {
return true;
}
}
false
}

pub(crate) fn prepare_raw_plain(raw: &[Bytes]) -> Result<PreparedRaw, Fault> {
let mut pos_ops: Vec<heme_cli::RawOperand> = Vec::with_capacity(raw.len());
let mut pos_arg_nos: Vec<u64> = Vec::with_capacity(raw.len());
let mut cmd: Option<Cmd> = None;
let is_win = false;
for idx in 0..raw.len() as u64 {
let arg_no: u64 = idx + 1;
let rb = &raw[idx as usize];
if idx == 0 {
cmd = parse_cmd(rb);
}
pos_ops.push(heme_cli::RawOperand { path: rt::OsPath::from_bytes(rb), after_double_dash: false });
pos_arg_nos.push(arg_no);
}
Ok(PreparedRaw { cmd, opt_words: Vec::new(), pos_ops, pos_arg_nos, help: false })
}

pub fn parse_raw(raw: &[Bytes]) -> Result<Opts, Fault> {
if raw.len() == 1 && (rt::bytes::eq(&raw[0], b"--version") || rt::bytes::eq(&raw[0], b"-V")) {
return Ok(opts_for(Action::Version));
}
let prep: PreparedRaw = if !has_flag_arg(raw) {
prepare_raw_plain(raw)?
} else {
let spec: heme_cli::Spec = parse_spec();
prepare_raw(&spec, raw)?
};
// Operands are validated before the option parser reads a word, so an ill-formed operand
// keeps its own argv number on every path, including `--help`.
bcsv_validate_pos_utf8(prep.cmd, &prep.pos_ops, &prep.pos_arg_nos)?;
let c: Cli = if prep.opt_words.is_empty() {
Default::default()
} else {
let m: heme_cli::Matches = match heme_cli::matches_bytes(parse_spec(), &prep.opt_words) { Ok(v) => v, Err(heme_cli::Usage { message, code, .. }) => {
if code == 0 {
return Ok(opts_for(Action::Help));
}
return Err(Fault::Usage(message.clone()));
}, };
match <Cli as heme_cli::Command>::decode(&m, heme_cli::ROOT_CMD) { Ok(v) => v, Err(heme_cli::Usage { message, .. }) => return Err(Fault::Usage(message)), }
};
let mut o = opts_for(Action::Help);
if let Some(q) = &c.quote {
o.quote = dialect_byte(q, "quote")?;
}
if c.tsv && matches!(c.delimiter, Some(_)) {
return Err(Fault::Usage(Str::lit("choose either --delimiter or --tsv")));
}
if c.tsv {
o.delim = b'\t';
}
if let Some(d) = &c.delimiter {
o.delim = dialect_byte(d, "delimiter")?;
}
if o.delim == o.quote {
return Err(Fault::Usage(Str::lit("delimiter and quote must differ")));
}
if let Some(text) = &c.comment {
let marker = dialect_byte(text, "comment")?;
if marker == o.quote || marker == o.delim {
return Err(Fault::Usage(Str::lit("comment must differ from quote and delimiter")));
}
o.comment = Some(marker);
}
if let Some(n) = c.jobs {
if n == 0 || n > MAX_JOBS {
return Err(Fault::Usage(rt::text(&[&"--jobs must be in 1..", &MAX_JOBS])));
}
o.jobs = n;
}
if let Some(n) = c.max_field_bytes {
o.max_field_bytes = n;
}
o.headers = !c.no_headers;
o.strict = c.strict;
if c.bom && c.keep_bom {
return Err(Fault::Usage(Str::lit("choose either --bom or --keep-bom")));
}
o.bom = !c.keep_bom;
o.start = c.start;
o.len = c.len;
if let Some(n) = c.stride {
if n == 0 || n > INDEX_MAX_STRIDE {
return Err(Fault::Usage(rt::text(&[&"--stride must be in 1..", &INDEX_MAX_STRIDE])));
}
o.index_stride = Some(n);
}
let want_version = c.version;
// Last, because binding the decoded path leaves the rest of `c` unread.
if let Some(out_path) = &c.output {
let op: OsPath = out_path.clone();
if op.len() == 0 {
return Err(Fault::Usage(Str::lit("invalid empty --output path")));
}
o.index_out = Some(op);
}
if prep.help {
return Ok(opts_for(Action::Help));
}
if want_version {
if raw.len() != 1 {
return Err(Fault::Usage(Str::lit("use --version on its own")));
}
return Ok(opts_for(Action::Version));
}
if prep.pos_ops.is_empty() {
return Err(Fault::Usage(Str::lit("missing command (try 'hcsv --help')")));
}
let Some(cmd) = prep.cmd else {
let word = bcsv_require_utf8(prep.pos_arg_nos[0], prep.pos_ops[0].path.view_of())?;
return Err(Fault::Usage(rt::text(&[&"unknown command '", &word, &"' (try 'hcsv --help')"])));
};
o.action = Action::Run(cmd);
if matches!(cmd, Cmd::Headers) && !o.headers {
return Err(Fault::Usage(Str::lit("'headers' cannot be used with --no-headers")));
}
let arity: u64 = cmd.arity();
let min_pos = cmd.file_slot();
if (prep.pos_ops.len() as u64) < min_pos {
let need: &str = if matches!(cmd, Cmd::Stats) {
"'stats' requires COL (e.g. hcsv stats amount [FILE])"
} else if matches!(cmd, Cmd::Select) {
"'select' requires a column list (e.g. hcsv select 1,3 [FILE])"
} else {
"'filter' requires COL OP VAL (e.g. hcsv filter col '==' val [FILE])"
};
return Err(Fault::Usage(rt::owned(&need)));
}
if prep.pos_ops.len() as u64 > min_pos + 1 {
let extra_no: u64 = if min_pos + 1 < prep.pos_arg_nos.len() as u64 {
prep.pos_arg_nos[(min_pos + 1) as usize]
} else {
min_pos + 2
};
let extra: Str = bcsv_require_utf8(extra_no, prep.pos_ops[(min_pos + 1) as usize].path.view_of())?;
return Err(Fault::Usage(rt::text(&[&"unexpected argument '", &extra, &"' for '", &cmd.name(), &"'"])));
}
if (o.start.is_some() || o.len.is_some()) && !matches!(cmd, Cmd::Slice) {
return Err(Fault::Usage(Str::lit("'--start' and '--len' only apply to 'slice'")));
}
if (o.index_out.is_some() || o.index_stride.is_some()) && !matches!(cmd, Cmd::Index) {
return Err(Fault::Usage(Str::lit("'--output' and '--stride' only apply to 'index'")));
}
let mut cmd_args: Vec<Str> = Vec::with_capacity(arity as usize);
for k in 1u64..min_pos {
let ano: u64 = if k < prep.pos_arg_nos.len() as u64 {
prep.pos_arg_nos[k as usize]
} else {
k + 1
};
cmd_args.push(bcsv_require_utf8(ano, prep.pos_ops[k as usize].path.view_of())?);
}
if matches!(cmd, Cmd::Filter) {
o.filter_op = Some(parse_filter_op(&cmd_args[1])?);
}
o.args = cmd_args;
o.input = if prep.pos_ops.len() as u64 == min_pos {
Input::ImplicitStdin
} else {
let file_op: heme_cli::RawOperand = prep.pos_ops[min_pos as usize].clone();
if file_op.is_stdin() {
Input::ExplicitStdin
} else {
Input::File(file_op.path)
}
};
if matches!(cmd, Cmd::Index) && o.input.is_stdin() {
return Err(Fault::Usage(Str::lit("'index' requires a regular input file (cannot index stdin)")));
}
let splittable: bool = matches!(cmd, Cmd::Count) || matches!(cmd, Cmd::Stats) || matches!(cmd, Cmd::Index);
if o.jobs > 1 && (o.input.is_stdin() || !splittable || matches!(o.comment, Some(_))) {
return Err(Fault::Usage(Str::lit("parallel jobs require count, stats or index on a file without --comment")));
}
Ok(o)
}

pub(crate) fn parse_words(words: &Vec<Str>) -> Result<Opts, Fault> {
let raw: Vec<Bytes> = bcsv_raw_of_words(words);
parse_raw(&raw)
}

pub fn opts_of(o: &Opts) -> heme_csv_lib::Options {
heme_csv_lib::Options { delimiter: o.delim, quote: o.quote, strict_quotes: o.strict, max_field_bytes: o.max_field_bytes, max_fields_per_row: 65_536, track_lines: true }
}

pub fn bom_start(o: &Opts, data: &[u8]) -> u64 {
if o.bom {
heme_csv_lib::bom_len(data)
} else {
0
}
}

/// High-water-mark output buffer flushed past 64 KiB. `b` stays initialized at its peak length
/// across flushes so steady-state writes overwrite in place with zero per-chunk `memset` zero-fills.
#[derive(Debug)]
pub struct Out {
pub b: Bytes,
pub len: u64,
pub comment: Option<u8>,
}

impl Out {
pub fn empty() -> Out {
Out { b: Bytes::new(), len: 0, comment: None }
}
}

impl Out {
pub fn new() -> Out {
Out { b: Bytes::new(), len: 0, comment: None }
}
}

pub fn record_out(comment: Option<u8>) -> Out {
let mut out = Out::new();
out.comment = comment;
out
}

impl Out {
#[inline]
pub fn view(&self) -> &[u8] {
&self.b[..self.len as usize]
}
}

impl Out {
#[inline(always)]
pub fn ensure(&mut self, extra: u64) {
let cap: u64 = self.b.len() as u64;
if extra > cap || self.len > cap.wrapping_sub(extra) {
{ let cur = self.len; self.grow(cur, extra) };
}
}
}

impl Out {
#[cold]
pub(crate) fn grow(&mut self, cur: u64, extra: u64) {
let need: u64 = cur + extra;
let dbl: u64 = self.b.len() as u64 * 2;
let mut cap: u64 = if dbl > need {
dbl
} else {
need + 512
};
if cap < 512 {
cap = 512;
}
self.b.resize(cap as usize, 0);
}
}

impl Out {
#[inline(always)]
pub fn push_byte(&mut self, x: u8) {
let d: u64 = self.len;
self.ensure(1);
let dst = &mut self.b[d as usize..d.wrapping_add(1) as usize];
dst[0] = x;
self.len = d.wrapping_add(1);
}
}

impl Out {
#[inline(always)]
pub fn push_u16_le(&mut self, x: u16) {
let d: u64 = self.len;
self.ensure(2);
let dst = &mut self.b[d as usize..d.wrapping_add(2) as usize];
store_u16_le(dst, 0, x);
self.len = d.wrapping_add(2);
}
}

impl Out {
pub fn push_u64(&mut self, x: u64) {
self.ensure(20);
let n: u64 = {
let dst = &mut self.b[self.len as usize..(self.len + 20) as usize];
rt::text::write_decimal(dst, 0, x)
};
self.len += n;
}
}

/// Copy `1 <= n <= 32` bytes from `src[from..from + n]` into `dst[at..at + n]` via overlapping
/// unaligned loads/stores on plain slices (no `buf<u8>` copy-on-write check).
#[inline(always)]
pub(crate) fn copy_short_at(dst: &mut [u8], at: u64, src: &[u8], from: u64, n: u64) {
if n >= 8 {
if n <= 16 {
let a = load_u64_le(src, from);
let b = load_u64_le(src, from.wrapping_add(n).wrapping_sub(8));
store_u64_le(dst, at, a);
store_u64_le(dst, at.wrapping_add(n).wrapping_sub(8), b);
} else {
let a = U8x16::load(src, from as usize);
let b = U8x16::load(src, from.wrapping_add(n).wrapping_sub(16) as usize);
a.store(dst, at as usize);
b.store(dst, at.wrapping_add(n).wrapping_sub(16) as usize);
}
} else if n >= 4 {
let a = load_u32_le(src, from);
let b = load_u32_le(src, from.wrapping_add(n).wrapping_sub(4));
store_u32_le(dst, at, a);
store_u32_le(dst, at.wrapping_add(n).wrapping_sub(4), b);
} else {
let mid = n >> 1u64;
let last = n.wrapping_sub(1);
let b0 = src[from as usize];
let b1 = src[from.wrapping_add(mid) as usize];
let b2 = src[from.wrapping_add(last) as usize];
dst[at as usize] = b0;
dst[at.wrapping_add(mid) as usize] = b1;
dst[at.wrapping_add(last) as usize] = b2;
}
}

/// Out-of-line bulk copy into a non-overlapping mutable slice (used for `len > 32`; traps if
/// `len > 0` and either range overflows or falls outside its slice).
#[cold]
pub(crate) fn copy_into_slow(dst: &mut [u8], at: u64, src: &[u8], from: u64, len: u64) -> u64 {
if len > 0 {
let _ = rt::copy_into(&mut dst[at as usize..(at + len) as usize], &src[from as usize..(from + len) as usize]);
}
at + len
}

/// Copy `src[from..from + len]` into `dst[at..at + len]` (caller verified bounds).
#[inline(always)]
pub(crate) fn copy_into(dst: &mut [u8], at: u64, src: &[u8], from: u64, len: u64) -> u64 {
if len == 0 {
return at;
}
if len <= 32 {
copy_short_at(dst, at, src, from, len);
at.wrapping_add(len)
} else {
copy_into_slow(dst, at, src, from, len)
}
}

pub(crate) fn out_append_slow(o: &mut Out, src: &[u8], from: u64, len: u64) {
let d: u64 = o.len;
o.ensure(len);
copy_bytes(&mut o.b, d, src, from, len);
o.len = d.wrapping_add(len);
}

impl Out {
#[inline(always)]
pub fn append(&mut self, src: &[u8], from: u64, len: u64) {
if len == 0 {
return;
}
if len <= 32 {
let d: u64 = self.len;
self.ensure(len);
let dst = &mut self.b[d as usize..d.wrapping_add(len) as usize];
copy_short_at(dst, 0, src, from, len);
self.len = d.wrapping_add(len);
} else {
out_append_slow(self, src, from, len);
}
}
}

impl Out {
#[inline]
pub fn push_str(&mut self, s: &str) {
self.append(s.as_bytes(), 0, s.len() as u64);
}
}

impl Out {
pub fn flush(&mut self) -> Result<(), IoError> {
if self.len > 0 {
rt::sys::stdio::write_out(&self.b[..self.len as usize])?;
self.len = 0;
};
Ok(())
}
}

impl Out {
#[inline]
pub fn check(&mut self) -> Result<(), IoError> {
if self.len >= OUT_FLUSH {
self.flush()?;
};
Ok(())
}
}

/// Encode pre-validated UTF-8 `slice` as an RFC 8259 JSON string into high-water-mark `out`.
#[inline]
pub(crate) fn out_push_json_valid(out: &mut Out, slice: &[u8]) {
out.ensure(slice.len() as u64 + 2);
let save: u64 = out.len;
let mut at: u64 = save;
{
let dst = &mut out.b[..];
rt::json::put_str_bytes(dst, &mut at, slice);
}
if at <= out.b.len() as u64 {
out.len = at;
return;
}
out.ensure(at - save);
let mut at2: u64 = save;
{
let dst = &mut out.b[..];
rt::json::put_str_bytes(dst, &mut at2, slice);
}
out.len = at2;
}

/// Encode `bytes[start..end)` as an RFC 8259 JSON string into high-water-mark `out` via
/// `std.bytes.validate_utf8` and `std.json.put_str_bytes`, leaving `out` untouched on `Malformed`.
pub fn out_push_json_range(out: &mut Out, bytes: &[u8], start: u64, end: u64) -> Result<(), Malformed> {
assert!(start <= end && end <= bytes.len() as u64);
let slice = &bytes[start as usize..end as usize];
rt::bytes::validate_utf8(slice)?;
out_push_json_valid(out, slice);
Ok(())
}

/// Count record line breaks (`\r\n`, bare `\r`, `\n`) in `bytes[start..stop)` to turn a record's
/// 1-based starting line into the exact 1-based line number of an invalid UTF-8 byte.
pub(crate) fn count_line_breaks(bytes: &[u8], start: u64, stop: u64) -> u64 {
assert!(start <= stop && stop <= bytes.len() as u64);
let mut lines: u64 = 0;
let mut i: u64 = start;
while i < stop {
let b: u8 = bytes[i as usize];
if b == 10 {
lines += 1;
i += 1;
} else if b == 13 {
lines += 1;
i += if i + 1 < stop && bytes[(i + 1) as usize] == 10 {
2
} else {
1
};
} else {
i += 1;
}
}
lines
}

/// Repeat a needle for an unused lane. Inlining folds the duplicate masks and
/// comparisons away for the one- and two-byte cases, including the scalar tail.
#[inline]
pub fn has_any(data: &[u8], a: u8, b: u8, c: u8) -> bool {
if data.len() >= 32 {
if a == b && b == c {
return rt::bytes::find_byte(data, 0, data.len() as u64, a) < data.len() as u64;
}
return rt::bytes::find_byte3(data, 0, data.len() as u64, a, b, c) < data.len() as u64;
}
let pa = (a as u64).wrapping_mul(SWAR_LO);
let pb = (b as u64).wrapping_mul(SWAR_LO);
let pc = (c as u64).wrapping_mul(SWAR_LO);
let mut i: u64 = 0;
while (data.len() as u64).wrapping_sub(i) >= 8 {
let word = load_u64_le(data, i);
let hits = zero_lanes(word ^ pa) | zero_lanes(word ^ pb) | zero_lanes(word ^ pc);
if (hits & SWAR_HI) != 0 {
return true;
}
i = i.wrapping_add(8);
}
while i < data.len() as u64 {
let x = data[i as usize];
if x == a || x == b || x == c {
return true;
}
i = i.wrapping_add(1);
}
false
}

#[inline]
pub(crate) fn zero_lanes(x: u64) -> u64 {
x.wrapping_sub(SWAR_LO) & (!x)
}

#[cold]
pub(crate) fn wrap_quoted_raw_slow(out: &mut Out, data: &[u8], start: u64, n: u64, qch: u8) {
let base: u64 = out.len;
out.ensure(n.wrapping_add(2));
let dst = &mut out.b[base as usize..base.wrapping_add(n).wrapping_add(2) as usize];
dst[0] = qch;
let _ = copy_into_slow(dst, 1, data, start, n);
dst[n.wrapping_add(1) as usize] = qch;
out.len = base.wrapping_add(n).wrapping_add(2);
}

#[inline(always)]
pub(crate) fn wrap_quoted_raw(out: &mut Out, data: &[u8], start: u64, end: u64, qch: u8) {
let n: u64 = end.wrapping_sub(start);
if n <= 32 {
let base: u64 = out.len;
out.ensure(n.wrapping_add(2));
let dst = &mut out.b[base as usize..base.wrapping_add(n).wrapping_add(2) as usize];
dst[0] = qch;
if n > 0 {
copy_short_at(dst, 1, data, start, n);
}
dst[n.wrapping_add(1) as usize] = qch;
out.len = base.wrapping_add(n).wrapping_add(2);
} else {
wrap_quoted_raw_slow(out, data, start, n, qch);
}
}

/// Whether `data` in output column `col` would start a comment line unless quoted.
#[inline]
pub(crate) fn needs_comment_guard(comment: Option<u8>, col: u64, data: &[u8]) -> bool {
col == 0 && matches!(comment, Some(marker) if !data.is_empty() && data[0] == marker)
}

/// Whether an unquoted `.Plain` field needs quoting under `out_opts` (requires `in_opts.quote == out_opts.quote`).
#[inline]
pub(crate) fn plain_needs_quotes(data: &[u8], in_opts: heme_csv_lib::Options, out_opts: heme_csv_lib::Options) -> bool {
let d = out_opts.delimiter;
let q = out_opts.quote;
if d == in_opts.delimiter {
!in_opts.strict_quotes && has_any(data, q, q, q)
} else if in_opts.strict_quotes {
has_any(data, d, d, d)
} else {
has_any(data, d, q, q)
}
}

/// Emit `data[start..end]` whose inner quotes are already doubled (or absent), wrapping it in `q`
/// when `quoted` is set or when column 0 begins with `out.comment`.
#[inline]
pub(crate) fn write_verbatim_field(out: &mut Out, col: u64, data: &[u8], start: u64, end: u64, quoted: bool, q: u8) {
assert!(start <= end && end <= data.len() as u64);
if quoted || needs_comment_guard(out.comment, col, &data[start as usize..end as usize]) {
wrap_quoted_raw(out, data, start, end, q);
} else {
out.append(data, start, end - start);
}
}

/// Wrap `data` in `q`, doubling every embedded `q`.
pub(crate) fn write_quoted(out: &mut Out, data: &[u8], q: u8) {
out.ensure(data.len() as u64 + 2);
out.push_byte(q);
let mut at: u64 = 0;
while at < data.len() as u64 {
let stop = rt::bytes::find_byte(data, at, data.len() as u64, q);
out.append(data, at, stop - at);
if stop == data.len() as u64 {
break;
}
out.push_byte(q);
out.push_byte(q);
at = stop + 1;
}
out.push_byte(q);
}

/// Only the first output field can turn a record into a comment. Its source
/// column and the current buffer length say nothing about its output position.
pub(crate) fn write_field_for(out: &mut Out, col: u64, data: &[u8], quoting: heme_csv_lib::Quoting, in_opts: heme_csv_lib::Options, out_opts: heme_csv_lib::Options) {
let q = out_opts.quote;
let d = out_opts.delimiter;
let protect = needs_comment_guard(out.comment, col, data);
// TsvSink requests decoded bytes when the input quote differs.
if in_opts.quote != q {
if protect || heme_csv_lib::needs_quotes(data, out_opts) {
write_quoted(out, data, q);
} else {
out.append(data, 0, data.len() as u64);
}
return;
}
match quoting {
heme_csv_lib::Quoting::Escaped => wrap_quoted_raw(out, data, 0, data.len() as u64, q),
heme_csv_lib::Quoting::Quoted => write_verbatim_field(out, col, data, 0, data.len() as u64, has_any(data, d, b'\n', b'\r'), q),
heme_csv_lib::Quoting::Plain => {
if protect || plain_needs_quotes(data, in_opts, out_opts) {
write_quoted(out, data, q);
} else {
out.append(data, 0, data.len() as u64);
}
},
}
}

/// Append a parsed `FieldSpan` knowing its input options.
#[inline]
pub(crate) fn write_span_for(out: &mut Out, col: u64, data: &[u8], sp: heme_csv_lib::FieldSpan, in_opts: heme_csv_lib::Options, out_opts: heme_csv_lib::Options) {
assert!(sp.start <= sp.end && sp.end <= data.len() as u64);
write_field_for(out, col, &data[sp.start as usize..sp.end as usize], sp.quoting, in_opts, out_opts);
}

/// Append every field of `spans` and `\n`. A single empty field emits `""` distinct from blank.
pub(crate) fn write_row_for(out: &mut Out, data: &[u8], spans: &Vec<heme_csv_lib::FieldSpan>, in_opts: heme_csv_lib::Options, out_opts: heme_csv_lib::Options) {
let n: u64 = spans.len() as u64;
if n == 0 {
out.push_byte(10);
return;
}
if n == 1 && spans[0].start == spans[0].end {
emit_empty_quoted_row(out, out_opts.quote);
return;
}
let mut i: u64 = 0;
while i < n {
if i > 0 {
out.push_byte(out_opts.delimiter);
}
write_span_for(out, i, data, spans[i as usize], in_opts, out_opts);
i += 1;
}
out.push_byte(10);
}

/// Whether `write_selected` keeps an original unquoted byte-0 UTF-8 BOM raw (for `--keep-bom`).
#[derive(Clone, Copy, Debug)]
pub(crate) enum LeadingBom {
Quote,
KeepRaw,
}

/// Emit the first selected row, quoting output column 0 when it starts with a UTF-8 BOM unless
/// `bom` is `.KeepRaw` and the field is the original unquoted byte-0 column 0.
pub(crate) fn write_selected(out: &mut Out, data: &[u8], spans: &Vec<heme_csv_lib::FieldSpan>, cols: &Vec<u64>, opts: heme_csv_lib::Options, bom: LeadingBom) -> Result<(), IoError> {
let n: u64 = cols.len() as u64;
let sn: u64 = spans.len() as u64;
if n == 1 {
let c: u64 = cols[0];
if c >= sn || spans[c as usize].start == spans[c as usize].end {
emit_empty_quoted_row(out, opts.quote);
out.check()?;
return Ok(());
}
}
let mut est: u64 = n * 3 + 2;
for j in 0u64..n {
let c: u64 = cols[j as usize];
if c < sn {
est += spans[c as usize].end - spans[c as usize].start;
}
}
out.ensure(est);
let mut i: u64 = 0;
while i < n {
if i > 0 {
out.push_byte(opts.delimiter);
}
let c: u64 = cols[i as usize];
if c < sn {
let sp = spans[c as usize];
let field = &data[sp.start as usize..sp.end as usize];
let raw_bom = matches!(bom, LeadingBom::KeepRaw) && c == 0 && sp.start == 0 && matches!(sp.quoting, heme_csv_lib::Quoting::Plain);
if i == 0 && !raw_bom && heme_csv_lib::bom_len(field) > 0 {
if matches!(sp.quoting, heme_csv_lib::Quoting::Plain) {
write_quoted(out, field, opts.quote);
} else {
wrap_quoted_raw(out, data, sp.start, sp.end, opts.quote);
}
} else {
write_span_for(out, i, data, sp, opts, opts);
}
}
i += 1;
}
out.push_byte(10);
out.check()
}

pub(crate) fn is_stdout_epipe(kind: IoKind, path: &str) -> bool {
(path.is_empty() || path == "<stdout>") && matches!(kind, IoKind::BrokenPipe)
}

/// Read into the carry buffer, cutting at a likely record boundary so the
/// reader stays empty across chunks; only files attempt positional reads.
#[inline]
pub(crate) fn run_stream(o: Opts, path: &str, mut read: impl FnMut(&mut Bytes) -> Result<u64, IoError>, mut reduce: impl FnMut(&mut StreamState) -> bool) -> Result<u8, rt::OneOf5<BadUtf8, heme_csv_lib::Error, Fault, IoError, Malformed>> {
let mut st = stream_new(o).map_err(rt::OneOf5::C)?;
let early = matches!(st.sink, ActiveSink::AwaitHeader(Cmd::Headers));
let mut may_split = st.o.jobs > 1;
let mut chunk = Bytes::with_capacity(IN_CHUNK as usize);
let mut hit_eof = false;
loop {
while (chunk.len() as u64) < IN_CHUNK {
let n = match read(&mut chunk) {
Ok(count) => count,
Err(e) => return Err(rt::OneOf5::D(e.with_path(path))),
};
if n == 0 {
hit_eof = true;
break;
}
if early {
break;
}
}
if !chunk.is_empty() {
let end = if hit_eof || early {
chunk.len() as u64
} else {
heme_csv_lib::chunk_cut(&chunk)
};
if stream_feed(&mut st, &chunk[..end as usize])? {
break;
}
if may_split && !hit_eof && !matches!(st.sink, ActiveSink::AwaitHeader(_)) {
if reduce(&mut st) {
break;
}
may_split = false;
}
chunk.drain(..end as usize);
}
if hit_eof {
stream_eof(&mut st)?;
break;
}
}
stream_finish(&mut st).map_err(rt::OneOf5::D)?;
Ok(0)
}

pub fn run_stdin(o: Opts) -> Result<u8, rt::OneOf5<BadUtf8, heme_csv_lib::Error, Fault, IoError, Malformed>> {
if matches!(o.input, Input::ImplicitStdin) && rt::sys::stdio::is_tty(0) {
return Err(rt::OneOf5::C(Fault::Usage(Str::lit("no input file (pass FILE, pipe stdin, or pass '-' to read from a terminal)"))));
}
run_stream(o, "<stdin>", |chunk: &mut Bytes| rt::sys::stdio::read_in(chunk), |_st: &mut StreamState| false)
}

pub(crate) fn run_file(o: Opts, input_os: &OsPath) -> Result<u8, rt::OneOf5<BadUtf8, heme_csv_lib::Error, Fault, IoError, Malformed>> {
let input_path: Str = input_os.display_safe();
let fd: Fd = rt::sys::fs::open_os(input_os, OpenHow::Read).map_err(|e| rt::OneOf5::D(e.with_path(&input_path)))?;
let end_19__ = 'defer_19: {
if matches!(o.action, Action::Run(Cmd::Count)) && (match try_indexed_count(fd, &o) { Ok(v) => v, Err(e) => break 'defer_19 Err(rt::OneOf5::D(e)) }) {
break 'defer_19 Ok(0);
}
if matches!(o.action, Action::Run(Cmd::Slice)) && (match try_indexed_slice(fd, &o) { Ok(v) => v, Err(e) => break 'defer_19 Err(e) }) {
break 'defer_19 Ok(0);
}
run_stream(o, &input_path, |chunk: &mut Bytes| rt::sys::fs::read_some(fd, chunk), |st: &mut StreamState| file_jobs::reduce(fd, st))
};
let _ = rt::sys::fs::close(fd);
end_19__
}

pub(crate) fn run_opts(o: Opts) -> Result<u8, rt::OneOf5<BadUtf8, heme_csv_lib::Error, Fault, IoError, Malformed>> {
match o.action {
Action::Help => {
rt::sys::stdio::write_out(usage().as_bytes()).map_err(rt::OneOf5::D)?;
Ok(0)
},
Action::Version => {
rt::sys::stdio::write_out(rt::text(&[&TOOL, &" ", &VERSION_TRIPLE, &"\n"]).as_bytes()).map_err(rt::OneOf5::D)?;
Ok(0)
},
Action::Run(Cmd::Index) => match &o.input {
Input::File(path) => {
let input_os = path.clone();
Ok(run_index_file(o, &input_os).map_err(|e| match e { rt::OneOf3::A(e) => rt::OneOf5::B(e), rt::OneOf3::B(e) => rt::OneOf5::C(e), rt::OneOf3::C(e) => rt::OneOf5::D(e) })?)
},
Input::ImplicitStdin | Input::ExplicitStdin => Err(rt::OneOf5::C(Fault::Usage(Str::lit("'index' requires a regular input file (cannot index stdin)")))),
},
Action::Run(_) => match &o.input {
Input::File(path) => {
let input_os = path.clone();
run_file(o, &input_os)
},
Input::ImplicitStdin | Input::ExplicitStdin => run_stdin(o),
},
}
}

pub fn run_raw(raw: &[Bytes]) -> Result<u8, rt::OneOf5<BadUtf8, heme_csv_lib::Error, Fault, IoError, Malformed>> {
let o = parse_raw(raw).map_err(rt::OneOf5::C)?;
run_opts(o)
}

pub fn exec_raw(raw: &[Bytes]) -> u8 {
match run_raw(raw) { Ok(v) => v, Err(rt::OneOf5::C(Fault::Usage(msg))) => {
rt::sys::stdio::eprintln(&rt::text(&[&"hcsv: ", &msg]));
2
}, Err(rt::OneOf5::A(BadUtf8::Invalid { line, at })) => {
rt::sys::stdio::eprintln(&rt::text(&[&"hcsv: field is not valid UTF-8 at line ", &line, &", field byte ", &(at + 1)]));
2
}, Err(rt::OneOf5::D(IoError { kind, path })) => {
if is_stdout_epipe(kind, &path) {
return 0;
}
let tagged: IoError = (IoError { kind, path }).with_path("<stdout>");
rt::sys::stdio::eprintln(&rt::text(&[&"hcsv: ", &tagged.path, &": ", &tagged.kind]));
2
}, Err(rt::OneOf5::E(Malformed { at })) => {
rt::sys::stdio::eprintln(&rt::text(&[&"hcsv: field is not valid UTF-8 (byte ", &at, &")"]));
2
}, Err(rt::OneOf5::B(heme_csv_lib::Error::UnclosedQuote { line, offset })) => {
rt::sys::stdio::eprintln(&rt::text(&[&"hcsv: unclosed quote at line ", &line, &", byte ", &offset]));
2
}, Err(rt::OneOf5::B(heme_csv_lib::Error::BareQuote { line, offset })) => {
rt::sys::stdio::eprintln(&rt::text(&[&"hcsv: quote inside an unquoted field at line ", &line, &", byte ", &offset]));
2
}, Err(rt::OneOf5::B(heme_csv_lib::Error::TrailingAfterQuote { line, offset })) => {
rt::sys::stdio::eprintln(&rt::text(&[&"hcsv: text after a closing quote at line ", &line, &", byte ", &offset]));
2
}, Err(rt::OneOf5::B(heme_csv_lib::Error::FieldTooLarge { line, offset })) => {
rt::sys::stdio::eprintln(&rt::text(&[&"hcsv: field over its cap at line ", &line, &", byte ", &offset]));
2
}, Err(rt::OneOf5::B(heme_csv_lib::Error::TooManyFields { line, offset })) => {
rt::sys::stdio::eprintln(&rt::text(&[&"hcsv: too many fields in a row at line ", &line, &", byte ", &offset]));
2
}, }
}

pub(crate) fn exec_words(words: &Vec<Str>) -> u8 {
let raw: Vec<Bytes> = bcsv_raw_of_words(words);
exec_raw(&raw)
}

pub fn main() -> u8 {
{
let _layer_20 = SystemJobs::provide();

rt::sys::process::ignore_sigpipe();
let raw: Vec<Bytes> = rt::os::args_bytes();
exec_raw(&raw)
}
}
