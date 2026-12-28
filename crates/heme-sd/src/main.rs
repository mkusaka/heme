//! `apps/blood-sd/main.blood`.
use crate::*;

/// The release triple: the one place this build's `X.Y.Z` is stated; `--version` derives from it.
pub const VERSION_TRIPLE: &str = env!("CARGO_PKG_VERSION");

/// `--version`'s line and the name `cli.parse_versioned` is told, derived so the number above is
/// the only copy.
pub const VERSION: &str = concat!("hsd ", env!("CARGO_PKG_VERSION"));

pub const STREAM_CHUNK: u64 = 262144;

pub const HELP: &str = "usage: hsd [OPTIONS] FIND REPLACE [FILES...]\n\nFind and replace text across stdin or files (atomic in-place rename).\nWith no FILE, or when FILE is - before --, read stdin (use -- - for a literal -).\n\nOptions:\n  -F, --fixed-strings         Treat FIND and REPLACE as literal strings (no escape or $ expansion)\n  -p, --preview               Print unified diff preview to stdout without modifying files\n  -n, --max-replacements N    Cap replacements per file (0 = unlimited)\n  -f, --flags FLAGS           Match flags: c (case-sensitive), e (disable multi-line), i (ignore-case), m (multi-line, default), s (dot matches newline), w (whole-word)\n      --stdin                 Read from standard input and write to standard output\n      --json                  Print JSON summary {files_scanned, files_changed, replacements, preview?}\n      --completions SHELL     Print shell completion script (bash, zsh, or fish) and exit 0\n  -h, --help                  Show this help and exit 0\n  -V, --version               Show version and exit 0\n\nReplacement syntax (regex mode):\n  \\n, \\r, \\t, \\\\              Newline, carriage return, tab, backslash\n  \\b, \\f, \\', \\\"              Backspace, form feed, single quote, double quote\n  \\xHH, \\uHHHH, \\NN, \\NNN     Hex, Unicode, or octal (UTF-8 output)\n  Invalid escapes keep all backslashes literal.\n  $$                          Literal $\n  $0, ${0}                    Entire matched text\n  $1, ${1}                    Numbered capture group (1-based)\n  $name, ${name}              Named capture group ((?P<name>...) or (?<name>...))\n\nExit codes: 0 success (including EPIPE), 2 usage / regex / capture / I/O error.\n";

#[derive(Debug)]
pub(crate) struct RawCli {
pub fixed_strings: bool,
pub preview: bool,
pub max_replacements: u64,
pub flags: Vec<Str>,
pub stdin: bool,
pub json: bool,
pub find: Str,
pub repl: Str,
pub files: Vec<heme_cli::RawOperand>,
}

/// One target operand: `-` before `--` reads stdin, while `-- -` names a literal file `-`.
#[derive(Debug)]
pub enum Target {
Stdin,
File(Str),
}

#[derive(Debug)]
pub struct Options {
pub fixed: bool,
pub preview: bool,
pub max_repl: u64,
pub flags: Flags,
pub json: bool,
pub find: Str,
pub repl: Str,
pub files: Vec<Target>,
pub raw_files: Vec<Option<OsPath>>,
}

#[derive(Clone, Copy, Debug)]
pub struct RunStats {
pub scanned: u64,
pub changed: u64,
pub replacements: u64,
pub had_error: bool,
pub broken_pipe: bool,
}

pub fn parse_raw(raw_args: &[Bytes]) -> Result<Options, SdError> {
let raw: RawCli = match heme_cli::parse_versioned_bytes::<RawCli>("hsd", VERSION, raw_args) { Ok(v) => v, Err(heme_cli::Usage { kind, message, .. }) => return Err(match kind {
heme_cli::UsageKind::Version => SdError::Version,
heme_cli::UsageKind::Help(_) => SdError::Help,
heme_cli::UsageKind::Completion(_) => SdError::Completion(message),
heme_cli::UsageKind::Error(_) => SdError::Usage(message),
}), };
let RawCli { fixed_strings, preview, max_replacements, flags: raw_flags, stdin, json, find, repl, files: raw_ops } = raw;
let flags: Flags = parse_flags(&raw_flags)?;
let mut raw_targets: Vec<Target> = Vec::with_capacity(raw_ops.len());
let mut raw_paths: Vec<Option<OsPath>> = Vec::with_capacity(raw_ops.len());
for op in raw_ops.iter() {
if op.is_stdin() {
raw_targets.push(Target::Stdin);
raw_paths.push(None);
} else {
raw_targets.push(Target::File(op.path.display_safe()));
raw_paths.push(Some(op.path.clone()));
}
}
if stdin && !raw_targets.is_empty() && !(raw_targets.len() == 1 && matches!(raw_targets[0], Target::Stdin)) {
return Err(SdError::Usage(Str::lit("--stdin cannot be combined with file paths")));
}
let use_stdin: bool = stdin || raw_targets.is_empty();
let files: Vec<Target> = if use_stdin {
vec![Target::Stdin]
} else {
raw_targets
};
let raw_files: Vec<Option<OsPath>> = if use_stdin {
vec![None]
} else {
raw_paths
};
Ok(Options { fixed: fixed_strings, preview, max_repl: max_replacements, flags, json, find, repl, files, raw_files })
}

pub(crate) fn emit_out(data: &[u8], st: &mut RunStats) {
match 'try_2: {
if !(match rt::sys::stdio::write_out_or_broken_pipe(data) { Ok(v) => v, Err(e) => break 'try_2 Err(e) }) {
st.broken_pipe = true;
}
Ok(())
} { Ok(()) => {}, Err(IoError { kind, path }) => {
rt::sys::stdio::eprintln(&rt::text(&[&"hsd: stdout: ", &path, &" ", &kind]));
st.had_error = true;
}, }
}

pub(crate) fn report_error(e: &SdError) -> u8 {
let mut st = RunStats { scanned: 0, changed: 0, replacements: 0, had_error: false, broken_pipe: false };
match e {
SdError::Help => {
emit_out(HELP.as_bytes(), &mut st);
if st.had_error {
2
} else {
0
}
},
SdError::Version => {
emit_out(rt::text(&[&VERSION, &"\n"]).as_bytes(), &mut st);
if st.had_error {
2
} else {
0
}
},
SdError::Completion(script) => {
emit_out(script.as_bytes(), &mut st);
if st.had_error {
2
} else {
0
}
},
SdError::Usage(detail) => {
rt::sys::stdio::eprintln(&rt::text(&[&"hsd: ", &detail, &" (try `hsd --help`)"]));
2
},
SdError::BadFlag(flag) => {
rt::sys::stdio::eprintln(&rt::text(&[&"hsd: unknown flag '", &flag, &"' (supported: c, e, i, m, s, w)"]));
2
},
SdError::BadRegex { from, to, why } => {
rt::sys::stdio::eprintln(&rt::text(&[&"hsd: invalid regex: ", &why, &" (bytes ", &from, &"..", &to, &")"]));
2
},
SdError::BadTemplate(detail) => {
rt::sys::stdio::eprintln(&rt::text(&[&"hsd: invalid replacement: ", &detail]));
2
},
}
}

pub(crate) fn ensure_read_spare(into: &mut Bytes) {
let len: u64 = into.len() as u64;
if into.capacity() as u64 - len < rt::sys::READ_SPARE {
let grow: u64 = if len > STREAM_CHUNK {
len
} else {
STREAM_CHUNK
};
bytes_reserve(into, grow);
}
}

pub(crate) fn stream_rem(max_repl: u64, total_count: u64) -> u64 {
if max_repl == 0 || total_count >= max_repl {
0
} else {
max_repl - total_count
}
}

/// Shared 256 KiB chunk-streaming loop driving stdin and large (`> 256 KiB`) regular files for
/// non-preview streamable engines (preview and non-line-safe engines read the whole input).
/// Read-buffer memory stays bounded by `STREAM_CHUNK` plus match overlap for fixed strings, or by
/// `STREAM_CHUNK` plus the longest newline-free line on line-safe engines (an incomplete line
/// grows `in_buf` via `ensure_read_spare` until `\n` or EOF); matching files also buffer rewritten
/// output inside `emit_chunk` (`file_out`) before write-on-success. `emit_chunk(data, count,
/// consumed)` borrows the processed slice directly before `consumed` bytes are dropped, returning
/// `false` to stop early (e.g. on `EPIPE`).
#[derive(Clone, Copy, Debug)]
pub(crate) struct StreamPos {
pub prev_word: bool,
pub pending_eof: bool,
pub at_eof: bool,
}

#[inline]
pub(crate) fn stream_apply<E>(engine: &Engine, max_repl: u64, re_scratch: &mut ReplaceScratch, spos: &mut StreamPos, mut read_next: impl FnMut(&mut Bytes) -> Result<u64, E>, mut emit_chunk: impl FnMut(&[u8], u64, u64) -> Result<bool, E>) -> Result<u64, E> {
// +2048 B skews `out_buf` away from `in_buf + 0x40010` to avoid 4 KiB-aliasing stalls on `memcpy`.
let mut in_buf: Bytes = Bytes::with_capacity((STREAM_CHUNK + 2048) as usize);
let mut out_buf: Bytes = Bytes::new();
let mut hits_buf: Vec<u64> = Vec::new();
let mut pike_work: Option<heme_regex::PikeWork> = match engine {
Engine::RegexCap { pike, .. } => Some(pike.work()),
Engine::PivotAscii { pike, .. } => Some(pike.work()),
_ => None,
};
let mut total_count: u64 = 0;
let mut prev_word: bool = spos.prev_word;
let mut done_limit: bool = false;
let mut no_nl_to: u64 = 0;
let mut pending_eof: bool = spos.pending_eof;
let mut eof: bool = false;
loop {
if !eof && !done_limit {
ensure_read_spare(&mut in_buf);
let got: u64 = read_next(&mut in_buf)?;
if got == 0 {
eof = true;
}
}
let n: u64 = in_buf.len() as u64;
let mut do_emit: bool = false;
let mut use_out: bool = false;
let mut emit_end: u64 = 0;
let mut step_count: u64 = 0;
let mut consumed: u64 = 0;
let mut stop_after: bool = false;
if n == 0 {
if !eof {
continue;
}
if pending_eof && !done_limit {
let rem: u64 = stream_rem(max_repl, total_count);
let r: StreamRes = step_stream_chunk(engine, &mut in_buf, true, 0, rem, &mut prev_word, &mut hits_buf, &mut pike_work, re_scratch, &mut out_buf);
if r.count > 0 || r.used_out {
do_emit = true;
use_out = r.used_out;
emit_end = if r.used_out && r.out_len <= out_buf.len() as u64 {
r.out_len
} else if r.used_out {
out_buf.len() as u64
} else {
0
};
step_count = r.count;
}
}
stop_after = true;
} else if done_limit {
do_emit = true;
emit_end = n;
consumed = n;
stop_after = eof;
} else {
let rem: u64 = stream_rem(max_repl, total_count);
let r: StreamRes = step_stream_chunk(engine, &mut in_buf, eof, no_nl_to, rem, &mut prev_word, &mut hits_buf, &mut pike_work, re_scratch, &mut out_buf);
consumed = if r.consumed <= n {
r.consumed
} else {
n
};
if !eof && consumed == 0 {
no_nl_to = n;
continue;
}
no_nl_to = 0;
do_emit = true;
use_out = r.used_out;
emit_end = if r.used_out {
if r.out_len <= out_buf.len() as u64 {
r.out_len
} else {
out_buf.len() as u64
}
} else {
consumed
};
step_count = r.count;
pending_eof = if eof {
false
} else {
r.set_pending_eof
};
stop_after = eof && (consumed == n || consumed == 0);
}
let mut keep_going: bool = true;
if do_emit {
total_count = total_count + step_count;
*spos = StreamPos { prev_word, pending_eof, at_eof: stop_after };
let out_slice = if use_out {
&(&out_buf)[..emit_end as usize]
} else {
&(&in_buf)[..emit_end as usize]
};
keep_going = emit_chunk(out_slice, step_count, consumed)?;
if max_repl > 0 && total_count >= max_repl {
done_limit = true;
}
if consumed == n {
in_buf.clear();
} else if consumed > 0 {
in_buf.drain(..consumed as usize);
}
}
if !keep_going || stop_after || (done_limit && in_buf.is_empty()) {
*spos = StreamPos { prev_word, pending_eof, at_eof: stop_after };
break;
}
}
Ok(total_count)
}

pub(crate) fn stream_stdin_apply(engine: &Engine, o: &Options, re_scratch: &mut ReplaceScratch, st: &mut RunStats) {
let total_opt: Option<u64> = match 'try_4: {
let mut spos: StreamPos = StreamPos { pending_eof: engine_can_match_empty(engine), prev_word: false, at_eof: false };
let total: u64 = match stream_apply(engine, o.max_repl, re_scratch, &mut spos, |into: &mut Bytes| rt::sys::stdio::read_in(into), |data, _count, _consumed| {
if !o.json {
emit_out(data, st);
}
Ok(!st.broken_pipe && !st.had_error)
}) { Ok(v) => v, Err(e) => break 'try_4 Err(e) };
if !spos.at_eof && o.max_repl > 0 && total >= o.max_repl && !st.broken_pipe && !st.had_error {
let mut dbuf: Bytes = Bytes::with_capacity(1048576);
while (match rt::sys::stdio::read_in(&mut dbuf) { Ok(v) => v, Err(e) => break 'try_4 Err(e) }) > 0 {
if !o.json {
emit_out(&dbuf, st);
}
if st.broken_pipe || st.had_error {
break;
}
dbuf.clear();
}
}
Ok(Some(total))
} { Ok(v) => v, Err(IoError { kind, .. }) => {
rt::sys::stdio::eprintln(&rt::text(&[&"hsd: <stdin>: ", &kind]));
None
}, };
let total_count: u64 = match total_opt {
Some(value) => value,
None => {
st.had_error = true;
return;
},
};
st.scanned = st.scanned + 1;
st.replacements = st.replacements + total_count;
if total_count > 0 {
st.changed = st.changed + 1;
}
}

pub(crate) fn copy_range_to_atomic(fd: Fd, from: u64, upto: u64, af: &AtomicFile, path: &str, exact: bool) -> Result<(), IoError> {
if upto <= from {
return Ok(());
}
let mut buf: Bytes = Bytes::with_capacity(STREAM_CHUNK as usize);
let mut off: u64 = from;
while off < upto {
buf.clear();
let got: u64 = rt::sys::fs::read_at(fd, off, if upto - off > STREAM_CHUNK {
STREAM_CHUNK
} else {
upto - off
}, &mut buf)?;
if got == 0 {
if exact {
return Err(IoError { kind: IoKind::Other(libc::EIO), path: rt::owned(&path) });
}
break;
}
rt::AtomicFile::write_all(af, &buf)?;
off = off + got;
}
Ok(())
}

pub(crate) fn commit_staged_file(af: AtomicFile, os_path: &OsPath, orig_mode: u16) -> Result<(), IoError> {
if orig_mode == 0 {
rt::AtomicFile::commit_durable(af, SyncMode::Stable)?;
return Ok(());
}
let (tmp, fd) = rt::AtomicFile::into_parts(af);
let prep_err: Option<IoError> = match 'try_7: {
match rt::sys::set_file_mode(fd, (orig_mode & 511) as u32) { Ok(v) => v, Err(e) => break 'try_7 Err(e) };
match rt::sys::fs::sync(fd, SyncMode::Stable) { Ok(v) => v, Err(e) => break 'try_7 Err(e) };
Ok(None)
} { Ok(v) => v, Err(e) => Some(e.clone()), };
if let Some(e) = &prep_err {
rt::sys::close_quiet(fd);
rt::sys::fs::remove_os(&tmp).unwrap_or_else(|_| ());
return Err(e.clone());
}
if let Err(e) = 'try_8: {
match rt::sys::fs::close(fd) { Ok(v) => v, Err(e) => break 'try_8 Err(e) };
match rt::sys::fs::rename_os(&tmp, os_path) { Ok(v) => v, Err(e) => break 'try_8 Err(e) }
Ok(())
} {
rt::sys::fs::remove_os(&tmp).unwrap_or_else(|_| ());
return Err(e);
}
if let Some(dir) = os_path.parent_in(rt::path::host_flavor()) {
rt::sys::fs::sync_dir_os(&rt::OsPath::from_bytes(dir))?;
};
Ok(())
}

/// Streams a large (`> 256 KiB`) regular file: zero-hit files skip rewriting; matching files
/// stream directly into a sibling `std.sys.AtomicFile` (O(1) RAM, mode-preserving, durable).
pub(crate) fn stream_file_apply(os_path: &OsPath, path: &str, orig_st: Stat, engine: &Engine, o: &Options, re_scratch: &mut ReplaceScratch, st: &mut RunStats) {
let mut clean_bytes: u64 = 0;
let mut resume_at: u64 = 0;
let mut scanned_ok: bool = false;
let mut counted: u64 = 0;
let mut first_chunk: Bytes = Bytes::new();
let mut spos: StreamPos = StreamPos { pending_eof: engine_can_match_empty(engine), prev_word: false, at_eof: false };
let res: Option<u64> = match 'try_9: {
let fd = match rt::sys::fs::open_os(os_path, OpenHow::Read) { Ok(v) => v, Err(e) => break 'try_9 Err(e) };
let _fd_guard = Scoped::new(fd, rt::sys::close_quiet);
let first_cnt: u64 = match stream_apply(engine, o.max_repl, re_scratch, &mut spos, |into: &mut Bytes| rt::sys::fs::read_some(fd, into), |data, count, consumed| if count > 0 {
rt::push_bytes(&mut first_chunk, data);
resume_at = clean_bytes + consumed;
Ok(false)
} else {
clean_bytes = clean_bytes + consumed;
Ok(true)
}) { Ok(v) => v, Err(e) => break 'try_9 Err(e) };
Ok(if first_cnt == 0 {
scanned_ok = true;
counted = 0;
Some(0)
} else {
let af_res: Result<AtomicFile, IoError> = match 'try_10: {
Ok(Ok(match rt::AtomicFile::create_os(os_path, 384) { Ok(v) => v, Err(e) => break 'try_10 Err(e) }))
} { Ok(v) => v, Err(e) => Err(e.clone()), };
let af: AtomicFile = match af_res {
Ok(v) => v,
Err(e) => {
let mut tot: u64 = first_cnt;
let drained: Result<u64, IoError> = match 'drain: {
if !spos.at_eof && (o.max_repl == 0 || tot < o.max_repl) {
let rem: u64 = if o.max_repl > 0 {
o.max_repl - tot
} else {
0
};
let mut roff: u64 = resume_at;
tot = tot + match stream_apply(engine, rem, re_scratch, &mut spos, |into: &mut Bytes| {
let sp: u64 = into.capacity() as u64 - into.len() as u64;
let got: u64 = rt::sys::fs::read_at(fd, roff, if sp > STREAM_CHUNK {
STREAM_CHUNK
} else {
sp
}, into)?;
roff = roff + got;
Ok(got)
}, |_data, _c, _consumed| Ok(true)) { Ok(v) => v, Err(e) => break 'drain Err(e) };
}
Ok(Ok(tot))
} { Ok(v) => v, Err(de) => Err(de), };
if let Ok(done_tot) = &drained {
scanned_ok = true;
counted = *done_tot;
}
break 'try_9 Err(e);
},
};
let mut total: u64 = first_cnt;
let werr: Option<IoError> = match 'try_12: {
match copy_range_to_atomic(fd, 0, clean_bytes, &af, path, true) { Ok(v) => v, Err(e) => break 'try_12 Err(e) };
match rt::AtomicFile::write_all(&af, &first_chunk) { Ok(v) => v, Err(e) => break 'try_12 Err(e) };
if !spos.at_eof {
if o.max_repl > 0 && first_cnt >= o.max_repl {
match copy_range_to_atomic(fd, resume_at, u64::MAX, &af, path, false) { Ok(v) => v, Err(e) => break 'try_12 Err(e) };
} else {
let rem: u64 = if o.max_repl > 0 {
o.max_repl - first_cnt
} else {
0
};
let mut roff: u64 = resume_at;
let _ = match stream_apply(engine, rem, re_scratch, &mut spos, |into: &mut Bytes| {
let sp: u64 = into.capacity() as u64 - into.len() as u64;
let got: u64 = rt::sys::fs::read_at(fd, roff, if sp > STREAM_CHUNK {
STREAM_CHUNK
} else {
sp
}, into)?;
roff = roff + got;
Ok(got)
}, |data, c, _consumed| {
total = total + c;
rt::AtomicFile::write_all(&af, data)?;
Ok(true)
}) { Ok(v) => v, Err(e) => break 'try_12 Err(e) };
if !spos.at_eof && o.max_repl > 0 && total >= o.max_repl {
match copy_range_to_atomic(fd, roff, u64::MAX, &af, path, false) { Ok(v) => v, Err(e) => break 'try_12 Err(e) };
}
}
}
Ok(None)
} { Ok(v) => v, Err(e) => Some(e.clone()), };
if let Some(e) = &werr {
if spos.at_eof || (o.max_repl > 0 && total >= o.max_repl) {
scanned_ok = true;
counted = total;
}
rt::AtomicFile::abort(af);
break 'try_9 Err(e.clone());
}
scanned_ok = true;
counted = total;
let commit_mode: u16 = if matches!(rt::sys::fs::native_fd(fd), Some(_)) {
let st_res: Result<Stat, IoError> = match 'try_13: {
let cur: Stat = match rt::sys::fs::stat_os(os_path) { Ok(v) => v, Err(e) => break 'try_13 Err(e) };
if !matches!(cur.kind, FileKind::File) || cur.dev != orig_st.dev || cur.inode != orig_st.inode || cur.inode_hi != orig_st.inode_hi {
break 'try_13 Err(IoError { kind: IoKind::Other(libc::EEXIST), path: rt::owned(&path) });
}
Ok(Ok(cur))
} { Ok(v) => v, Err(e) => Err(e.clone()), };
match &st_res {
Ok(cur) => cur.mode,
Err(e) => {
rt::AtomicFile::abort(af);
break 'try_9 Err(e.clone());
},
}
} else {
0
};
match commit_staged_file(af, os_path, commit_mode) { Ok(v) => v, Err(e) => break 'try_9 Err(e) };
Some(total)
})
} { Ok(v) => v, Err(error) => {
let wrapped = error.with_path(path);
rt::sys::stdio::eprintln(&rt::text(&[&"hsd: ", &wrapped.path, &": ", &wrapped.kind]));
None
}, };
if scanned_ok {
st.scanned = st.scanned + 1;
st.replacements = st.replacements + counted;
}
match res {
Some(total) => {
if total > 0 {
st.changed = st.changed + 1;
}
},
None => {
st.had_error = true;
},
}
}

/// Returns an error reason when `kind` cannot be opened safely (refuses directories always, and
/// refuses special files and symlinks on in-place writes while allowing read-only `-p` preview).
pub fn unsafe_file_reason(kind: FileKind, preview: bool) -> Option<Str> {
match kind {
FileKind::File => None,
FileKind::Dir => Some(Str::lit("is_dir")),
FileKind::Other => if preview {
None
} else {
Some(Str::lit("not a regular file"))
},
FileKind::Symlink => if preview {
None
} else {
Some(Str::lit("refusing to replace symlink"))
},
}
}

pub(crate) fn stat_checked_file(os_path: &OsPath, path: &str, preview: bool) -> Option<Stat> {
match 'try_14: {
let st: Stat = match rt::sys::fs::stat_os(os_path) { Ok(v) => v, Err(e) => break 'try_14 Err(e) };
if let Some(why) = unsafe_file_reason(st.kind, preview) {
rt::sys::stdio::eprintln(&rt::text(&[&"hsd: ", &path, &": ", &why]));
return None;
}
if matches!(st.kind, FileKind::Symlink) {
let tst: Stat = match rt::sys::fs::stat_follow_os(os_path) { Ok(v) => v, Err(e) => break 'try_14 Err(e) };
if let Some(why) = unsafe_file_reason(tst.kind, true) {
rt::sys::stdio::eprintln(&rt::text(&[&"hsd: ", &path, &": ", &why]));
return None;
}
}
Ok(Some(st))
} { Ok(v) => v, Err(error) => {
let wrapped = error.with_path(path);
rt::sys::stdio::eprintln(&rt::text(&[&"hsd: ", &wrapped.path, &": ", &wrapped.kind]));
None
}, }
}

pub(crate) fn read_source(os_path: &OsPath, path: &str, is_stdin: bool, into: &mut Bytes) -> bool {
into.clear();
match 'try_15: {
if is_stdin {
*into = match rt::sys::stdio::read_all_bytes(u64::MAX) { Ok(v) => v, Err(e) => break 'try_15 Err(e) };
} else {
match rt::sys::fs::read_into_os(os_path, into) { Ok(v) => v, Err(e) => break 'try_15 Err(e) };
}
Ok(true)
} { Ok(v) => v, Err(error) => {
let wrapped = error.with_path(if is_stdin {
"<stdin>"
} else {
path
});
rt::sys::stdio::eprintln(&rt::text(&[&"hsd: ", &wrapped.path, &": ", &wrapped.kind]));
false
}, }
}

pub(crate) fn write_file_bytes(os_path: &OsPath, path: &str, bytes: Bytes, st: &mut RunStats) {
let payload: Vec<u8> = bytes;
if let Err(error) = 'try_16: {
match rt::sys::fs::write_os(os_path, &payload) { Ok(v) => v, Err(e) => break 'try_16 Err(e) };
st.changed = st.changed + 1;
Ok(())
} {
let wrapped = error.with_path(path);
rt::sys::stdio::eprintln(&rt::text(&[&"hsd: ", &wrapped.path, &": ", &wrapped.kind]));
st.had_error = true;
}
}

pub(crate) fn process_target(engine: &Engine, o: &Options, target: &Target, os_path: &OsPath, input: &mut Bytes, prev: &mut Bytes, re_scratch: &mut ReplaceScratch, st: &mut RunStats) {
let is_stdin: bool = matches!(target, Target::Stdin);
let path: &str = match target {
Target::Stdin => "-",
Target::File(p) => p,
};
if is_stdin && !o.preview && can_stream_engine(engine) {
stream_stdin_apply(engine, o, re_scratch, st);
return;
}
if !is_stdin {
let fst = match stat_checked_file(os_path, path, o.preview) {
Some(value) => value,
None => {
st.had_error = true;
return;
},
};
if !o.preview && matches!(fst.kind, FileKind::File) && fst.len > STREAM_CHUNK && can_stream_engine(engine) {
stream_file_apply(os_path, path, fst, engine, o, re_scratch, st);
return;
}
}
if !read_source(os_path, path, is_stdin, input) {
st.had_error = true;
return;
}
st.scanned = st.scanned + 1;
if !o.preview && !is_stdin {
if let Some(count) = try_patch_in_place(engine, input, o.max_repl) {
st.replacements = st.replacements + count;
if count > 0 {
let owned: Bytes = std::mem::take(input);
*input = Bytes::new();
write_file_bytes(os_path, path, owned, st);
}
return;
}
}
let raw = &*input;
let ReplaceOut { bytes, spans, caps, count } = replace_bytes_scratch(engine, raw, o.max_repl, if o.preview {
WorkMode::Preview
} else {
WorkMode::Apply
}, re_scratch);
st.replacements = st.replacements + count;
if o.preview {
if count == 0 {
return;
}
st.changed = st.changed + 1;
let label: &str = if is_stdin {
"<stdin>"
} else {
path
};
if o.json {
append_preview(prev, label, raw, &spans, &caps, engine);
} else {
prev.clear();
append_preview(prev, label, raw, &spans, &caps, engine);
emit_out(prev, st);
}
} else if is_stdin {
if count > 0 {
st.changed = st.changed + 1;
}
if !o.json {
emit_out(if count > 0 {
&bytes[..]
} else {
raw
}, st);
}
} else if count > 0 {
write_file_bytes(os_path, path, bytes, st);
}
}

pub(crate) fn run_options(o: &Options) -> Result<u8, SdError> {
let engine: Engine = compile_engine(&o.find, &o.repl, o.fixed, o.flags)?;
let mut input: Bytes = Bytes::new();
let mut prev: Bytes = Bytes::new();
let mut re_scratch: ReplaceScratch = ReplaceScratch::for_engine(&engine);
let mut st = RunStats { scanned: 0, changed: 0, replacements: 0, had_error: false, broken_pipe: false };
for idx in 0..o.files.len() as u64 {
if st.broken_pipe {
break;
}
let tgt = &o.files[idx as usize];
if idx < o.raw_files.len() as u64 && let Some(rp) = &o.raw_files[idx as usize] {
process_target(&engine, o, tgt, rp, &mut input, &mut prev, &mut re_scratch, &mut st);
} else {
let p: &str = match tgt {
Target::Stdin => "-",
Target::File(s) => s,
};
let os_path = rt::OsPath::from_str(p);
process_target(&engine, o, tgt, &os_path, &mut input, &mut prev, &mut re_scratch, &mut st);
}
}
drop(input);
drop(re_scratch);
if !st.broken_pipe && o.json {
let j: Bytes = format_json(st.scanned, st.changed, st.replacements, o.preview, &prev);
emit_out(&j, &mut st);
}
if st.had_error {
Ok(2)
} else {
Ok(0)
}
}

pub(crate) fn run_raw(raw_args: &[Bytes]) -> u8 {
match 'try_18: {
let o: Options = match parse_raw(raw_args) { Ok(v) => v, Err(e) => break 'try_18 Err(e) };
Ok(match run_options(&o) { Ok(v) => v, Err(e) => break 'try_18 Err(e) })
} { Ok(v) => v, Err(error) => report_error(&error), }
}

pub fn main() -> u8 {
{
rt::sys::process::ignore_sigpipe();
let raw_args: Vec<Bytes> = rt::os::args_bytes();
run_raw(&raw_args)
}
}
