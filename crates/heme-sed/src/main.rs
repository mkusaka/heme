//! `apps/bsed/main.blood`.
use crate::*;

/// The one release fact: `--version` reads it.
pub const VERSION_TRIPLE: &str = env!("CARGO_PKG_VERSION");

/// The `--version` line, derived from [[VERSION_TRIPLE]].
pub const VERSION: &str = concat!("hsed ", env!("CARGO_PKG_VERSION"));

pub const HELP_TEXT: &str = "usage: hsed [OPTION]... [SCRIPT] [FILE]...\nInterpret a script of editing commands for each FILE.\n\n  -n, --quiet, --silent           suppress automatic printing of pattern space\n  -e SCRIPT, --expression=SCRIPT  add SCRIPT to the program\n  -f FILE, --file=FILE            add the script read from FILE to the program\n  -E, -r, --regexp-extended       use extended regular expressions\n  -i[SUFFIX], --in-place[=SUFFIX]  edit files in place, backing up with SUFFIX\n  -s, --separate                  treat each FILE as a separate stream\n  -z, --null-data                 separate lines with NUL bytes\n  -u, --unbuffered                flush output after every line\n  -l N, --line-length=N           wrap the l command at N characters (default 70)\n      --posix                     disable GNU extensions\n      --help                      show this help and exit\n      --version                   show the version and exit\n\nIf no -e or -f is given, the first operand is the script. With no FILE, or\nwhen FILE is -, read standard input.\n";

/// Copies a byte view into a fresh `Bytes` owner.
pub(crate) fn bytes_own(v: &[u8]) -> Bytes {
let mut out: Bytes = Bytes::with_capacity(v.len());
rt::push_bytes(&mut out, v);
out
}

/// Decodes a raw argument or option value as UTF-8 text.
pub(crate) fn bytes_to_str(v: &[u8]) -> Result<Str, SedError> {
Ok(match rt::bytes_to_str(v) { Ok(v) => v, Err(Malformed { .. }) => return Err(make_error("invalid UTF-8 byte sequence in argument")), })
}

/// Parses a whole unsigned decimal option value as a `u64` (`-l N` / `--line-length=N`),
/// rejecting empty strings, signs, whitespace, trailing junk, and `u64` overflow with exit code 2.
pub(crate) fn parse_count(v: &[u8]) -> Result<u64, SedError> {
if v.is_empty() {
return Err(make_error("invalid line-length argument: ''"));
}
let mut n: u64 = 0;
for i in 0..v.len() as u64 {
let b: u8 = v[i as usize];
if b < b'0' || b > b'9' {
let shown: Str = rt::text::from_utf8_lossy(v);
return Err(make_error(&rt::text(&[&"invalid line-length argument: '", &shown, &"'"])));
}
let d: u64 = (b - b'0') as u64;
if n > (u64::MAX - d) / 10 {
let shown: Str = rt::text::from_utf8_lossy(v);
return Err(make_error(&rt::text(&[&"line-length argument out of range: '", &shown, &"'"])));
}
n = n * 10 + d;
}
Ok(n)
}

/// The index after a `--long` option that takes its value from the following argument.
pub(crate) fn require_next_long(len: u64, i: u64, opt: &str) -> Result<u64, SedError> {
if i + 1 >= len {
return Err(make_error(&rt::text(&[&"option '", &opt, &"' requires an argument"])));
}
Ok(i + 2)
}

/// The index after a `-x` short option that takes its value from the following argument.
pub(crate) fn require_next_short(len: u64, i: u64, flag: u8) -> Result<u64, SedError> {
if i + 1 >= len {
let ch: Str = par_byte_str(flag);
return Err(make_error(&rt::text(&[&"option requires an argument -- '", &ch, &"'"])));
}
Ok(i + 2)
}

/// Parses one `--long` option at `i` into `cfg`, returning the next argument index.
pub(crate) fn parse_long_option(raw_args: &Vec<Bytes>, cfg: &mut CliConfig, i: u64) -> Result<u64, SedError> {
let v = &raw_args[i as usize];
let mut next: u64 = i + 1;
if rt::bytes::eq(v, b"--quiet") || rt::bytes::eq(v, b"--silent") {
cfg.quiet = true;
} else if rt::bytes::eq(v, b"--regexp-extended") {
cfg.dialect = RegexDialect::Ere;
} else if rt::bytes::eq(v, b"--separate") {
cfg.mode = RunMode::Separate;
} else if rt::bytes::eq(v, b"--null-data") {
cfg.sep = LineSep::Nul;
} else if rt::bytes::eq(v, b"--unbuffered") {
cfg.buffering = Buffering::Unbuffered;
} else if rt::bytes::eq(v, b"--posix") {
cfg.posix = true;
} else if rt::bytes::eq(v, b"--in-place") {
cfg.mode = RunMode::Separate;
cfg.in_place = Some(Str::new());
} else if v.starts_with(b"--in-place=") {
cfg.mode = RunMode::Separate;
cfg.in_place = Some(bytes_to_str(&v[11..v.len()])?);
} else if rt::bytes::eq(v, b"--expression") {
next = require_next_long(raw_args.len() as u64, i, "--expression")?;
cfg.scripts.push(ScriptSource::Expr(rt::clone_vec(&raw_args[(i + 1) as usize])));
} else if v.starts_with(b"--expression=") {
cfg.scripts.push(ScriptSource::Expr(bytes_own(&v[13..v.len()])));
} else if rt::bytes::eq(v, b"--file") {
next = require_next_long(raw_args.len() as u64, i, "--file")?;
cfg.scripts.push(ScriptSource::File(bytes_to_str(&raw_args[(i + 1) as usize])?));
} else if v.starts_with(b"--file=") {
cfg.scripts.push(ScriptSource::File(bytes_to_str(&v[7..v.len()])?));
} else if rt::bytes::eq(v, b"--line-length") {
next = require_next_long(raw_args.len() as u64, i, "--line-length")?;
cfg.line_wrap = parse_count(&raw_args[(i + 1) as usize])?;
} else if v.starts_with(b"--line-length=") {
cfg.line_wrap = parse_count(&v[14..v.len()])?;
} else {
let shown: Str = rt::text::from_utf8_lossy(v);
return Err(make_error(&rt::text(&[&"unrecognized option '", &shown, &"'"])));
}
Ok(next)
}

/// Parses one bundled `-abc` option argument at `i` into `cfg`, returning the next argument index.
/// `-e`, `-f`, `-i` and `-l` take the rest of the bundle as their value, or the next argument.
pub(crate) fn parse_short_bundle(raw_args: &Vec<Bytes>, cfg: &mut CliConfig, i: u64) -> Result<u64, SedError> {
let v = &raw_args[i as usize];
let mut next: u64 = i + 1;
let mut j: u64 = 1;
loop {
if j >= v.len() as u64 {
break;
}
let flag: u8 = v[j as usize];
if flag == b'n' {
cfg.quiet = true;
j += 1;
} else if flag == b'E' || flag == b'r' {
cfg.dialect = RegexDialect::Ere;
j += 1;
} else if flag == b's' {
cfg.mode = RunMode::Separate;
j += 1;
} else if flag == b'z' {
cfg.sep = LineSep::Nul;
j += 1;
} else if flag == b'u' {
cfg.buffering = Buffering::Unbuffered;
j += 1;
} else if flag == b'e' {
if j + 1 < v.len() as u64 {
cfg.scripts.push(ScriptSource::Expr(bytes_own(&v[(j + 1) as usize..v.len()])));
} else {
next = require_next_short(raw_args.len() as u64, i, b'e')?;
cfg.scripts.push(ScriptSource::Expr(rt::clone_vec(&raw_args[(i + 1) as usize])));
}
break;
} else if flag == b'f' {
if j + 1 < v.len() as u64 {
cfg.scripts.push(ScriptSource::File(bytes_to_str(&v[(j + 1) as usize..v.len()])?));
} else {
next = require_next_short(raw_args.len() as u64, i, b'f')?;
cfg.scripts.push(ScriptSource::File(bytes_to_str(&raw_args[(i + 1) as usize])?));
}
break;
} else if flag == b'i' {
cfg.mode = RunMode::Separate;
if j + 1 < v.len() as u64 {
cfg.in_place = Some(bytes_to_str(&v[(j + 1) as usize..v.len()])?);
} else {
cfg.in_place = Some(Str::new());
}
break;
} else if flag == b'l' {
if j + 1 < v.len() as u64 {
cfg.line_wrap = parse_count(&v[(j + 1) as usize..v.len()])?;
} else {
next = require_next_short(raw_args.len() as u64, i, b'l')?;
cfg.line_wrap = parse_count(&raw_args[(i + 1) as usize])?;
}
break;
} else {
let ch: Str = par_byte_str(flag);
return Err(make_error(&rt::text(&[&"invalid option -- '", &ch, &"'"])));
}
}
Ok(next)
}

/// Parses raw OS arguments with getopt's rules: `--` ends the options, a lone `-` is an operand,
/// bundles chain (`-ne 's/a/b/'`), and `-i` never takes a separate argument as its suffix.
/// `POSIXLY_CORRECT` in the environment forces `--posix` alongside an explicit `--posix`.
pub(crate) fn parse_cli_raw(raw_args: &Vec<Bytes>, env_posix: bool) -> Result<CliOutcome, SedError> {
let mut cfg: CliConfig = CliConfig { quiet: false, dialect: RegexDialect::Bre, in_place: None, mode: RunMode::Combined, sep: LineSep::Newline, buffering: Buffering::Buffered, posix: false, line_wrap: 70, scripts: Vec::new(), files: Vec::new() };
let mut operands: Vec<Bytes> = Vec::new();
let mut end_opts: bool = false;
let mut i: u64 = 0;
while i < raw_args.len() as u64 {
let v = &raw_args[i as usize];
if end_opts || v.is_empty() || rt::bytes::eq(v, b"-") {
operands.push(rt::clone_vec(&raw_args[i as usize]));
if env_posix {
end_opts = true;
}
i += 1;
} else if rt::bytes::eq(v, b"--") {
end_opts = true;
i += 1;
} else if rt::bytes::eq(v, b"--help") {
return Ok(CliOutcome { kind: CliOutcomeKind::Help, cfg });
} else if rt::bytes::eq(v, b"--version") {
return Ok(CliOutcome { kind: CliOutcomeKind::Version, cfg });
} else if v[0] != b'-' {
operands.push(rt::clone_vec(&raw_args[i as usize]));
if env_posix {
end_opts = true;
}
i += 1;
} else if v[1] == b'-' {
i = parse_long_option(raw_args, &mut cfg, i)?;
} else {
i = parse_short_bundle(raw_args, &mut cfg, i)?;
}
}
if cfg.scripts.is_empty() {
if operands.is_empty() {
return Err(make_error("no script specified"));
}
cfg.scripts.push(ScriptSource::Expr(rt::clone_vec(&operands[0])));
for k in 1..operands.len() as u64 {
cfg.files.push(bytes_to_str(&operands[k as usize])?);
}
} else {
for k in 0..operands.len() as u64 {
cfg.files.push(bytes_to_str(&operands[k as usize])?);
}
}
if matches!(cfg.in_place, Some(_)) {
if cfg.files.is_empty() {
return Err(make_error("no input files"));
}
for k in 0..cfg.files.len() as u64 {
if cfg.files[k as usize] == "-" {
return Err(make_error("cannot use -i with standard input"));
}
}
}
if env_posix {
cfg.posix = true;
}
Ok(CliOutcome { kind: CliOutcomeKind::Run, cfg })
}

/// The script text of one `-f` source, read whole from a file via `std.sys.Fs` or stdin for `-`.
pub(crate) fn read_script_source(path: &str) -> Result<Bytes, SedError> {
if path == "-" {
return Ok(match rt::sys::stdio::read_all_bytes(u64::MAX) { Ok(v) => v, Err(IoError { kind, .. }) => return Err(make_error_code(&rt::text(&[&"couldn't read standard input: ", &kind.message()]), 4)), });
}
let mut data: Bytes = Bytes::new();
match rt::sys::fs::read_into(path, &mut data) { Ok(()) => {}, Err(IoError { kind, .. }) => return Err(make_error_code(&rt::text(&[&"couldn't open file ", &path, &": ", &kind.message()]), 4)), };
Ok(data)
}

/// Joined `-e`/`-f` script bytes and the sorted newline boundaries ending non-final sources.
#[derive(Debug)]
pub(crate) struct LoadedScript {
pub(crate) bytes: Bytes,
pub(crate) breaks: Vec<SourceBreak>,
}

/// Joins every `-e` and `-f` source in command-line order into one script. Between sources, each
/// expression gets a synthetic trailing newline (an empty `-e ''` still occupies a line, so a
/// following `#n` stays on line 2), and a non-empty file gets a synthetic newline only when it
/// does not already end with a physical one. Both boundary kinds are recorded in `breaks`.
pub(crate) fn load_script_bytes(sources: &Vec<ScriptSource>) -> Result<LoadedScript, SedError> {
let mut out: Bytes = Bytes::new();
let mut breaks: Vec<SourceBreak> = Vec::new();
let total: u64 = sources.len() as u64;
for idx in 0..total {
let more: bool = idx + 1 < total;
match &sources[idx as usize] {
ScriptSource::Expr(text) => {
rt::push_bytes(&mut out, text);
if more {
breaks.push(SourceBreak { pos: out.len() as u64, kind: BreakKind::Synthetic });
rt::push_byte(&mut out, b'\n');
}
},
ScriptSource::File(path) => {
let data: Bytes = read_script_source(path)?;
if !data.is_empty() {
rt::push_bytes(&mut out, &data);
if more {
if data[data.len() - 1] == b'\n' {
breaks.push(SourceBreak { pos: out.len() as u64 - 1, kind: BreakKind::Physical });
} else {
breaks.push(SourceBreak { pos: out.len() as u64, kind: BreakKind::Synthetic });
rt::push_byte(&mut out, b'\n');
}
}
}
},
}
}
Ok(LoadedScript { bytes: out, breaks })
}

/// Runs the parsed program over `files` on one output writer: the fast whole-buffer plan when it
/// applies, the instruction VM otherwise (using the caller's shared `w` table when provided).
pub(crate) fn run_single_stream_with(prog: &Program, cfg: &CliConfig, files: &[Str], out: &mut OutWriter, wfiles: &mut WriteFileTable, shared: &mut VmSharedState) -> Result<StreamResult, SedError> {
match run_fast_plan(prog, cfg, files, out)? {
Some(res) => {
let _ = out.flush()?;
Ok(res)
},
None => {
let res: StreamResult = run_vm_with(prog, cfg, files, out, wfiles, shared)?;
let _ = out.flush()?;
Ok(res)
},
}
}

/// Runs the parsed program over `files` on one output writer with its own `w` file table.
pub(crate) fn run_single_stream(prog: &Program, cfg: &CliConfig, files: &[Str], out: &mut OutWriter) -> Result<StreamResult, SedError> {
match run_fast_plan(prog, cfg, files, out)? {
Some(res) => {
let _ = out.flush()?;
Ok(res)
},
None => {
let res: StreamResult = run_vm(prog, cfg, files, out)?;
let _ = out.flush()?;
Ok(res)
},
}
}

/// Runs one `-i` file into `out` (the writer owning `target`'s temporary descriptor) and settles
/// the edit. The temporary replaces the original only when every write, temp-file `sync`, `close`,
/// and shared `w` flush succeeded; any failure before rename drops the temporary and leaves the
/// original untouched, while a post-rename directory sync failure in `commit` leaves the published
/// file in place.
pub(crate) fn edit_in_place_target(prog: &Program, cfg: &CliConfig, file: &str, target: &InPlaceTarget, mut out: OutWriter, wfiles: &mut WriteFileTable, shared: &mut VmSharedState) -> Result<StreamResult, SedError> {
let one: [Str; 1] = [rt::owned(&file)];
let run_res: Result<StreamResult, SedError> = match 'try_8: {
Ok(Ok(match run_single_stream_with(prog, cfg, &one, &mut out, wfiles, shared) { Ok(v) => v, Err(e) => break 'try_8 Err(e) }))
} { Ok(v) => v, Err(e) => Err(e.clone()), };
match &run_res {
Err(err) => {
out.close_quiet();
target.abort();
Err(err.clone())
},
Ok(res) => {
if res.had_io_error {
out.close_quiet();
target.abort();
return Ok(*res);
}
let close_err: Option<SedError> = match 'try_9: {
match out.close() { Ok(v) => v, Err(e) => break 'try_9 Err(e) };
Ok(None)
} { Ok(v) => v, Err(e) => Some(e.clone()), };
if let Some(err) = &close_err {
target.abort();
return Err(err.clone());
}
let wflush_err: Option<SedError> = match 'try_10: {
match wfiles.flush_all() { Ok(v) => v, Err(e) => break 'try_10 Err(e) };
Ok(None)
} { Ok(v) => v, Err(e) => Some(e), };
if let Some(err) = &wflush_err {
target.abort();
return Err(err.clone());
}
target.commit()?;
Ok(*res)
},
}
}

/// Edits each input file in place through its own writer over a temporary target, sharing one
/// [[WriteFileTable]] and [[VmSharedState]] across all input files (matching GNU sed 4.9),
/// committing each file on success (including explicit `q`/`Q` exits), stopping before later files
/// on `q`/`Q`, and aborting on any fatal I/O or execution error.
pub(crate) fn run_in_place(prog: &Program, cfg: &CliConfig, suffix: &str) -> Result<u8, SedError> {
let mut wfiles: WriteFileTable = WriteFileTable::open_all(&prog.write_files, cfg.buffering)?;
let mut shared: VmSharedState = vm_shared_new(prog);
let run_res: Result<u8, SedError> = match 'try_11: {
let mut status: u8 = 0;
for i in 0..cfg.files.len() as u64 {
let file = &cfg.files[i as usize];
if file == "-" {
break 'try_11 Err(make_error("cannot use -i with standard input"));
}
let opened: Option<InPlaceOpen> = match 'try_13: {
Ok(Some(match InPlaceTarget::begin(file, suffix, cfg.buffering) { Ok(v) => v, Err(e) => break 'try_13 Err(e) }))
} { Ok(v) => v, Err(SedError { msg, code }) => {
if code == 4 {
break 'try_11 Err(make_error_code(&rt::text(&[&"couldn't edit ", &file, &": ", &msg]), code));
}
rt::sys::stdio::eprintln(&rt::text(&[&"hsed: can't read ", &file, &": ", &msg]));
if status == 0 {
status = code;
}
None
}, };
match opened {
None => {},
Some(open) => {
let InPlaceOpen { target, out } = open;
let res: StreamResult = match edit_in_place_target(prog, cfg, file, &target, out, &mut wfiles, &mut shared) { Ok(v) => v, Err(e) => break 'try_11 Err(e) };
if res.had_io_error {
let err_code: u8 = if res.code != 0 {
res.code
} else {
2
};
if status == 0 {
status = err_code;
}
} else if res.code != 0 && status == 0 {
status = res.code;
}
if res.quit {
break;
}
},
}
}
Ok(Ok(status))
} { Ok(v) => v, Err(e) => Err(e), };
match &run_res {
Err(err) => {
let _closed: bool = match 'try_14: {
match wfiles.flush_and_close() { Ok(v) => v, Err(e) => break 'try_14 Err(e) };
Ok(true)
} { Ok(v) => v, Err(SedError { .. }) => false, };
Err(err.clone())
},
Ok(status) => {
wfiles.flush_and_close()?;
Ok(*status)
},
}
}

/// Loads, joins, and parses `-e`/`-f` `sources` under `cfg`.
pub(crate) fn parse_script_sources(sources: &Vec<ScriptSource>, cfg: &CliConfig) -> Result<Program, SedError> {
let LoadedScript { bytes, breaks } = load_script_bytes(sources)?;
parse_program(&bytes, breaks, cfg)
}

/// Loads and parses the script, then runs it in place or as one stdout stream.
pub(crate) fn run_cli(cfg: &CliConfig) -> Result<u8, SedError> {
let prog: Program = parse_script_sources(&cfg.scripts, cfg)?;
if let Some(suffix) = &cfg.in_place {
return run_in_place(&prog, cfg, suffix);
}
let mut out: OutWriter = OutWriter::stdout(cfg.buffering);
let res: Result<StreamResult, SedError> = match 'try_15: {
Ok(Ok(match run_single_stream(&prog, cfg, &cfg.files, &mut out) { Ok(v) => v, Err(e) => break 'try_15 Err(e) }))
} { Ok(v) => v, Err(e) => Err(e), };
out.close_quiet();
match &res {
Ok(sr) => Ok(sr.code),
Err(err) => Err(err.clone()),
}
}

/// Writes `text` to stdout, treating a closed pipe as a clean exit.
pub(crate) fn write_line(text: &str) -> u8 {
match 'try_16: {
match rt::sys::stdio::write_out(text.as_bytes()) { Ok(v) => v, Err(e) => break 'try_16 Err(e) };
Ok(0)
} { Ok(v) => v, Err(IoError { kind, .. }) => if matches!(kind, IoKind::BrokenPipe) {
0
} else {
rt::sys::stdio::eprintln(&rt::text(&[&"hsed: write error: ", &kind.message()]));
4
}, }
}

/// Real host layer for [[SedHost]]: byte-exact standard error through `std.sys.Stdio` and POSIX
/// `fchmod` on real OS descriptors (`std.sys.Fs.native_fd`).
pub struct SystemSedHost;
impl SystemSedHost {
pub fn provide() -> rt::service::Provided {
SED_HOST.provide_fixed(&(&Self as &dyn SedHost))
}
}
impl SedHost for SystemSedHost {
fn write_err(&self, bytes: &[u8]) -> Result<(), IoError> {
if bytes.is_empty() {
return Ok(());
}
rt::sys::stdio::write_err_bytes(bytes)
}
fn chmod_temp(&self, fd: Fd, mode: u32) {
{
if matches!(rt::sys::fs::native_fd(fd), Some(_)) {
let _chmod_ok: bool = match 'try_17: {
match rt::os::fchmod(fd.raw, mode) { Ok(v) => v, Err(e) => break 'try_17 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };
}
}
}
}

pub fn exec_raw_words_hosted(raw_args: &Vec<Bytes>) -> u8 {
let env_posix: bool = matches!(rt::sys::env::var("POSIXLY_CORRECT"), Some(_));
let outcome: CliOutcome = match parse_cli_raw(raw_args, env_posix) { Ok(v) => v, Err(SedError { msg, code }) => {
rt::sys::stdio::eprintln(&rt::text(&[&"hsed: ", &msg]));
return code;
}, };
match outcome.kind {
CliOutcomeKind::Help => write_line(HELP_TEXT),
CliOutcomeKind::Version => {
let text: Str = rt::text(&[&VERSION, &"\n"]);
write_line(&text)
},
CliOutcomeKind::Run => match run_cli(&outcome.cfg) { Ok(v) => v, Err(SedError { msg, code }) => {
rt::sys::stdio::eprintln(&rt::text(&[&"hsed: ", &msg]));
code
}, },
}
}

pub(crate) fn exec_raw_words(raw_args: &Vec<Bytes>) -> u8 {
{
let _layer_18 = SystemSedHost::provide();

exec_raw_words_hosted(raw_args)
}
}

pub fn main() -> u8 {
{
rt::sys::process::ignore_sigpipe();
let raw_args: Vec<Bytes> = rt::os::args_bytes();
exec_raw_words(&raw_args)
}
}
