//! `apps/bfd/exec.blood`.
use crate::*;

/// A parsed `-x`/`-X` command: the words to run and whether every result goes to one child.
#[derive(Clone, Debug)]
pub(crate) struct Exec {
pub(crate) batch: bool,
pub(crate) words: Vec<Word>,
}

/// Reads one UTF-8 command word into literal runs and placeholders.
pub(crate) fn parse_word(text: &str) -> Word {
parse_word_bytes(text.as_bytes())
}

impl Exec {
/// Parses raw OS command words after `-x`/`-X` without UTF-8 loss. `None` is a command `fd`
/// refuses: no executable at all, a placeholder in `-X`'s executable position, or more than one
/// `-X` word carrying placeholders.
pub fn parse_raw(words: &Vec<Bytes>, batch: bool) -> Option<Exec> {
if words.is_empty() {
return None;
}
let mut out: Vec<Word> = Vec::new();
let mut token_words: u64 = 0;
let mut first_has_tokens: bool = false;
for i in 0..words.len() as u64 {
let w: Word = parse_word_bytes(&words[i as usize]);
let has: bool = matches!(w, Word::Tokens(_));
if has {
token_words += 1;
if i == 0 {
first_has_tokens = true;
}
}
out.push(w);
}
if batch && (first_has_tokens || token_words > 1) {
return None;
}
Some(Exec { batch, words: out })
}
}

impl Exec {
/// Parses UTF-8 command words after `-x`/`-X`.
pub fn parse(words: &Vec<Str>, batch: bool) -> Option<Exec> {
let mut raw: Vec<Bytes> = Vec::with_capacity(words.len());
for w in words.iter() {
raw.push(bytes_of(w.as_bytes()));
}
Exec::parse_raw(&raw, batch)
}
}

/// `s`'s bytes as an owned buffer, so a rendered word never borrows a result.
pub(crate) fn bytes_of(s: &[u8]) -> Bytes {
let mut b: Bytes = Bytes::with_capacity(s.len());
rt::push_bytes(&mut b, s);
b
}

/// The separator byte of `flavor`.
#[inline]
pub(crate) fn sep_of(flavor: PathFlavor) -> u8 {
match flavor {
PathFlavor::Posix => b'/',
PathFlavor::Windows => b'\\',
}
}

/// The last path separator in `p`, if any, under the host's path flavor.
pub(crate) fn last_sep_of(p: &[u8]) -> Option<u64> {
let flavor: PathFlavor = rt::path::host_flavor();
let mut at: Option<u64> = None;
for i in 0..p.len() as u64 {
if rt::path::is_sep_in(flavor, p[i as usize]) {
at = Some(i);
}
}
at
}

/// `p`'s final component (`fd`'s `{/}`): the whole path when it holds no separator.
#[inline]
pub(crate) fn base_slice_bytes(p: &[u8]) -> &[u8] {
match last_sep_of(p) {
Some(i) => &p[(i + 1) as usize..p.len()],
None => p,
}
}

/// `p`'s parent (`fd`'s `{//}`): `.` for a bare name, the root for its child (`/`, or `C:\` on
/// Windows), and the path up to its last separator otherwise.
#[inline]
pub(crate) fn dir_slice_bytes(p: &[u8]) -> &[u8] {
match last_sep_of(p) {
None => &b"."[..],
Some(0) => &p[..1],
Some(i) => if matches!(rt::path::host_flavor(), PathFlavor::Windows) && i == 2 && p[1] == b':' {
&p[..3]
} else {
&p[..i as usize]
},
}
}

/// A leaf without its extension, by Rust's/`fd`'s rule: the last `.` after the first byte starts
/// the extension, so `.hidden` keeps its name and `a.tar.gz` loses only `.gz`.
#[inline]
pub(crate) fn stem_leaf_slice(leaf: &[u8]) -> &[u8] {
let mut i: u64 = leaf.len() as u64;
while i > 1 {
i -= 1;
if leaf[i as usize] == b'.' {
return &leaf[..i as usize];
}
}
leaf
}

/// `p` with a leading `./` (or `.\` on Windows) dropped, as `fd` prints it. `.` alone is the
/// current-directory component, which `fd`'s own `strip_prefix(".")` turns into the empty path.
#[inline]
pub(crate) fn strip_dot_slash_slice(p: &[u8]) -> &[u8] {
let flavor: PathFlavor = rt::path::host_flavor();
if p.len() >= 2 && p[0] == b'.' && rt::path::is_sep_in(flavor, p[1]) {
return &p[2..p.len()];
}
if p.len() == 1 && p[0] == b'.' {
return b"";
}
p
}

/// Appends `p` without its extension (`fd`'s `{.}`) into `out`, built as `fd` builds it: the parent and
/// the stem rejoined, then a leading `./` (or `.\` on Windows) dropped. A stem of `.` is the
/// current-directory component, which normalizes away, so `..dots` gives `""` and `dir/..dots` gives
/// `dir`. With `sep_on`, each separator is written as `sep_repl`.
pub(crate) fn push_no_ext_bytes(p: &[u8], sep_on: bool, sep_repl: &[u8], out: &mut Bytes) {
let dir = dir_slice_bytes(p);
let stem = stem_leaf_slice(base_slice_bytes(p));
if stem.len() == 1 && stem[0] == b'.' {
push_mapped(out, strip_dot_slash_slice(dir), sep_on, sep_repl);
return;
}
if dir.len() == 1 && dir[0] == b'.' {
push_mapped(out, stem, sep_on, sep_repl);
return;
}
let flavor: PathFlavor = rt::path::host_flavor();
let d_trim = strip_dot_slash_slice(dir);
if !d_trim.is_empty() {
push_mapped(out, d_trim, sep_on, sep_repl);
}
if !dir.is_empty() && !rt::path::is_sep_in(flavor, dir[dir.len() - 1]) {
if sep_on {
rt::push_bytes(out, sep_repl);
} else {
let sep: u8 = match last_sep_of(p) {
Some(i) => p[i as usize],
None => sep_of(flavor),
};
rt::push_byte(out, sep);
}
}
push_mapped(out, stem, sep_on, sep_repl);
}

/// `path` as an owned buffer, rewriting path separators when `sep` is `.Some` (`.Some("")` strips).
pub(crate) fn mapped_path(path: &[u8], sep: &Option<Str>) -> Bytes {
let mut out: Bytes = Bytes::with_capacity(path.len());
match sep {
Some(s) => push_mapped(&mut out, path, true, s.as_bytes()),
None => rt::push_bytes(&mut out, path),
}
out
}

/// `tokens` rendered for `path`: literals copied and placeholders expanded into the path's own
/// bytes, so no decode ever stands between the walk and the child. When `sep` is `.Some`, path
/// separators inside expanded placeholders are rewritten to it (`.Some("")` strips them).
pub(crate) fn render(tokens: &[FmtTok], path: &[u8], sep: &Option<Str>) -> Bytes {
let mut out: Bytes = Bytes::with_capacity(path.len() + 8);
match sep {
Some(s) => expand_fmt_tokens(tokens, path, false, true, s.as_bytes(), &mut out),
None => expand_fmt_tokens(tokens, path, false, false, b"", &mut out),
}
out
}

/// Splits the captured walk (NUL-separated display paths) into results, each keeping its own
/// bytes: a name that is not UTF-8 reaches the child exactly as the walk found it.
pub(crate) fn split_nul_raw(blob: &[u8]) -> Vec<Bytes> {
let mut out: Vec<Bytes> = Vec::new();
let mut start: u64 = 0;
let mut i: u64 = 0;
while i < blob.len() as u64 {
if blob[i as usize] == 0 {
if i > start {
out.push(bytes_of(&blob[start as usize..i as usize]));
}
i += 1;
start = i;
} else {
i += 1;
}
}
if blob.len() as u64 > start {
out.push(bytes_of(&blob[start as usize..blob.len()]));
}
out
}

/// This result's argv for `-x`: every word rendered, with the path appended when no word holds a
/// placeholder.
pub(crate) fn argv_one(words: &[Word], path: &[u8], sep: &Option<Str>) -> Vec<Bytes> {
let mut argv: Vec<Bytes> = Vec::new();
let mut has: bool = false;
for w in words.iter() {
match w {
Word::Plain(t) => argv.push(bytes_of(t)),
Word::Tokens(ts) => {
argv.push(render(ts, path, sep));
has = true;
},
}
}
if !has {
argv.push(mapped_path(path, sep));
}
argv
}

/// How many waves of children one [[Exec.run]] window holds: enough that the pool never starves
/// between windows, few enough that a whole tree's captured output is never held at once.
pub(crate) const EXEC_WINDOW_WAVES: u64 = 8;

/// Descriptors reserved beside the 2 captured read-pipe ends per active child in
/// `std.sys.run_bytes_batch`: 3 stdio, 1 poller, 2 transient stdout/stderr write ends during
/// spawn, plus 1 `/dev/null` stdin fd and 2 error-pipe ends on the Linux `fork`+`chdir` fallback.
pub(crate) const EXEC_FD_RESERVE: u64 = 9;

/// The most argv bytes one `-X` child may carry. Windows builds the whole command line into
/// `CreateProcessW`'s 32,767-character buffer, so the batch stays far under it; POSIX hosts allow
/// much more (`ARG_MAX` is 256 KiB on macOS and 2 MiB on Linux), and this conservative budget keeps
/// every child well clear of `E2BIG`.
pub(crate) const BATCH_BYTES_WINDOWS: u64 = 24_000;

pub(crate) const BATCH_BYTES_POSIX: u64 = 128_000;

/// The most results one `-X` child carries, however short their paths are.
pub(crate) const BATCH_MAX_ARGS: u64 = 4_096;

pub fn batch_byte_budget() -> u64 {
{
BATCH_BYTES_POSIX
}
}

/// The argv bytes every batch pays for the command itself: each word, a placeholder word's literal
/// text, and one NUL per word.
pub(crate) fn batch_fixed_bytes(words: &[Word]) -> u64 {
let mut n: u64 = 0;
for w in words.iter() {
match w {
Word::Plain(t) => { n += t.len() as u64 + 1; },
Word::Tokens(ts) => {
for i in 0..ts.len() as u64 {
match &ts[i as usize] {
FmtTok::Text(t) => { n += t.len() as u64; },
_ => {},
}
}
n += 1;
},
}
}
n
}

/// The argv bytes `path` adds to a batch: its own word when the command holds no placeholder, or
/// its rendered placeholder word, plus the NUL that separates it. `-X` admits one placeholder
/// word, so a result renders at most once.
pub(crate) fn batch_result_bytes(words: &[Word], path: &[u8], sep: &Option<Str>) -> u64 {
let mut i: u64 = 0;
while i < words.len() as u64 {
match &words[i as usize] {
Word::Plain(_) => {},
Word::Tokens(ts) => return render(ts, path, sep).len() as u64 + 1,
}
i += 1;
}
if matches!(sep, None) {
return path.len() as u64 + 1;
}
mapped_path(path, sep).len() as u64 + 1
}

/// The first result after the batch that starts at `start`: results join it while its argv stays
/// inside `budget` bytes and `max_args` results. One result always joins its own batch, however
/// long its name, because a single path cannot be split.
pub(crate) fn batch_end_with(words: &[Word], paths: &[Bytes], start: u64, budget: u64, max_args: u64, sep: &Option<Str>) -> u64 {
let mut bytes: u64 = batch_fixed_bytes(words);
let mut end: u64 = start;
while end < paths.len() as u64 && end - start < max_args {
let cost: u64 = batch_result_bytes(words, &paths[end as usize], sep);
if end > start && bytes + cost > budget {
break;
}
bytes += cost;
end += 1;
}
end
}

/// [[batch_end_with]] at this host's byte budget and `--batch-size` (0 keeps bfd's own cap).
pub(crate) fn batch_end(words: &[Word], paths: &[Bytes], start: u64, max_args: u64, sep: &Option<Str>) -> u64 {
batch_end_with(words, paths, start, batch_byte_budget(), max_args, sep)
}

/// The argv for one batch: the one placeholder word rendered once per result in place, and every
/// path appended when the command holds no placeholder.
pub(crate) fn argv_batch(words: &[Word], paths: &[Bytes], first: u64, last: u64, sep: &Option<Str>) -> Vec<Bytes> {
let mut argv: Vec<Bytes> = Vec::new();
let mut any_token: bool = false;
for w in words.iter() {
match w {
Word::Plain(t) => argv.push(bytes_of(t)),
Word::Tokens(ts) => {
any_token = true;
for i in first..last {
argv.push(render(ts, &paths[i as usize], sep));
}
},
}
}
if !any_token {
for i in first..last {
argv.push(mapped_path(&paths[i as usize], sep));
}
}
argv
}

/// `argv` as a `RawCommand`: `argv[0]` is the program, the rest its arguments, and `cwd` the
/// directory it runs in (empty keeps the caller's own), which is what `-C` hands a child.
pub(crate) fn command_of(argv: Vec<Bytes>, cwd: &str) -> RawCommand {
let mut cmd: RawCommand = rt::RawCommand::new(argv);
if !cwd.is_empty() {
rt::RawCommand::in_dir(&mut cmd, &rt::owned(&cwd));
}
cmd
}

/// Outcome of forwarding one finished child's output to stdout.
#[derive(Clone, Copy, Debug)]
pub(crate) enum ForwardOut {
Ok,
Epipe,
Err,
}

/// Writes one finished child's output whole, its stdout before its stderr: the window's children
/// are forwarded one after another, so two records never interleave inside a line. `Epipe` once
/// stdout is a closed pipe (the reader's choice to stop the search); `Err` after reporting any
/// other stdout write failure to stderr. Stderr write failures are ignored.
pub(crate) fn forward_out(out: &BytesOutput) -> ForwardOut {
if !out.stdout.is_empty() {
let res: ForwardOut = match 'try_14: {
Ok(if match rt::sys::stdio::write_out_or_broken_pipe(&out.stdout) { Ok(v) => v, Err(e) => break 'try_14 Err(e) } {
ForwardOut::Ok
} else {
ForwardOut::Epipe
})
} { Ok(v) => v, Err(IoError { kind, .. }) => {
if matches!(kind, IoKind::BrokenPipe) {
ForwardOut::Epipe
} else {
rt::sys::stdio::eprintln("hfd: could not forward a command's output");
ForwardOut::Err
}
}, };
if !matches!(res, ForwardOut::Ok) {
return res;
}
}
if !out.stderr.is_empty() {
match rt::sys::stdio::write_err_bytes(&out.stderr) { Ok(()) => {}, Err(IoError { .. }) => return ForwardOut::Ok, };
}
ForwardOut::Ok
}

/// The one line a run prints when a child could not start: the program and why, in words.
#[inline]
pub(crate) fn report_unrunnable(err: &IoError) {
let why: Str = rt::IoKind::message(err.kind);
if !err.path.is_empty() {
rt::sys::stdio::eprintln(&rt::text(&[&"hfd: could not run '", &err.path, &"': ", &why]));
} else {
rt::sys::stdio::eprintln(&rt::text(&[&"hfd: could not run a command: ", &why]));
}
}

/// Splits `blob` into captured paths and resolves the working directory, worker width (`0` uses
/// the host CPU count, clamped to `1..=walk.MAX_WORKERS` and the `RLIMIT_NOFILE` budget via
/// [[walk.compute_fd_plan_reserved]]), and saturating wave-window size. Returns `None` when empty.
pub(crate) fn exec_setup(blob: &[u8], threads: u64, cwd: &Option<Str>) -> Option<(Str, Vec<Bytes>, u64, u64)> {
let paths: Vec<Bytes> = split_nul_raw(blob);
if paths.is_empty() {
return None;
}
let run_in: Str = match cwd {
Some(d) => rt::owned(&d),
None => Str::new(),
};
let width: u64 = heme_walk::compute_fd_plan_reserved(threads, EXEC_FD_RESERVE).workers;
let window: u64 = width.saturating_mul(EXEC_WINDOW_WAVES);
Some((run_in, paths, width, window))
}

impl Exec {
pub fn run(&self, blob: &[u8], threads: u64, cwd: &Option<Str>, batch_size: u64, path_separator: &Option<Str>) -> u8 {
let (run_in, paths, width, window) = match exec_setup(blob, threads, cwd) {
Some(s) => s,
None => return 0,
};
let view = &paths[..];
let max_args: u64 = if batch_size > 0 {
batch_size
} else {
BATCH_MAX_ARGS
};
let mut failed: bool = false;
let mut start: u64 = 0;
while start < view.len() as u64 {
let mut chunk: Vec<RawCommand> = Vec::new();
if self.batch {
// `fd` batches too: one child cannot carry a command line the OS refuses, so the walk's
// whole result set runs as many children as its argv budget needs, in order.
while start < view.len() as u64 && (chunk.len() as u64) < window {
let last: u64 = batch_end(&self.words, view, start, max_args, path_separator);
let argv: Vec<Bytes> = argv_batch(&self.words, view, start, last, path_separator);
chunk.push(command_of(argv, &run_in));
start = last;
}
} else {
let rem: u64 = view.len() as u64 - start;
let take: u64 = if window < rem {
window
} else {
rem
};
buf_reserve(&mut chunk, take);
for i in start..(start + take) {
let argv: Vec<Bytes> = argv_one(&self.words, &view[i as usize], path_separator);
chunk.push(command_of(argv, &run_in));
}
start += take;
}
let outs: Vec<BytesOutput> = match rt::sys::run_bytes_batch(&chunk, width) { Ok(v) => v, Err(IoError { kind, path }) => {
report_unrunnable(&IoError { kind, path });
return 1;
}, };
let done: u64 = outs.len() as u64;
for k in 0..done {
match &outs[k as usize].spawn {
Some(err) => {
report_unrunnable(&err.clone());
failed = true;
},
None => {
match forward_out(&outs[k as usize].clone()) {
ForwardOut::Ok => {},
ForwardOut::Epipe => return 0,
ForwardOut::Err => return 1,
}
match outs[k as usize].status {
Exit::Code(code) => if code != 0 {
failed = true;
},
_ => { failed = true; },
}
},
}
}
}
if failed {
1
} else {
0
}
}
}

impl Exec {
/// Every `-x` command in the order they were written, once per result: for one result the
/// commands run one after another and their output prints together before the next result's, the
/// order `fd 10.5.2` documents for stacked `--exec`. A single command (and every `-X` batch set,
/// where each command receives the whole result set) takes [[Exec.run]] unchanged, so the ordinary
/// run keeps the same windowing and forwarding.
pub fn run_many(specs: &[Exec], blob: &[u8], threads: u64, cwd: &Option<Str>, batch_size: u64, path_separator: &Option<Str>) -> u8 {
if specs.is_empty() {
return 0;
}
if specs.len() == 1 {
return Exec::run(&specs[0], blob, threads, cwd, batch_size, path_separator);
}
let mut all_one: bool = true;
for i in 0..specs.len() as u64 {
if specs[i as usize].batch {
all_one = false;
}
}
// `fd` refuses `-x` beside `-X`, so the parser never builds a mixed set; if one ever
// reaches here, each set still runs whole rather than dropping a command.
if !all_one {
let mut code: u8 = 0;
for i in 0..specs.len() as u64 {
let rc: u8 = Exec::run(&specs[i as usize], blob, threads, cwd, batch_size, path_separator);
if rc != 0 {
code = rc;
}
}
return code;
}
let (run_in, paths, width, window) = match exec_setup(blob, threads, cwd) {
Some(s) => s,
None => return 0,
};
let view = &paths[..];
let total: u64 = view.len() as u64;
let per: u64 = specs.len() as u64;
let max_n: u64 = u64::MAX / per;
let step: u64 = if window < max_n {
window
} else {
max_n
};
let mut failed: bool = false;
let mut start: u64 = 0;
while start < total {
let rem: u64 = total - start;
let n: u64 = if step < rem {
step
} else {
rem
};
let last: u64 = start + n;
// One stage per written command: cmd_0 runs for every live result, then cmd_1 for every
// result cmd_0 did not fail, and so on. Commands of one result therefore never race each
// other, while different results still run across the whole worker pool.
let mut alive: Vec<bool> = vec![true; n as usize];
let mut collected: Vec<Option<BytesOutput>> = Vec::with_capacity((n * per) as usize);
for _i in 0..(n * per) {
collected.push(None);
}
for k in 0..per {
let mut cmds: Vec<RawCommand> = Vec::with_capacity(n as usize);
let mut rows: Vec<u64> = Vec::with_capacity(n as usize);
for r in 0..n {
if !alive[r as usize] {
continue;
}
let argv: Vec<Bytes> = argv_one(&specs[k as usize].words, &view[(start + r) as usize], path_separator);
cmds.push(command_of(argv, &run_in));
rows.push(r);
}
if cmds.is_empty() {
break;
}
let outs: Vec<BytesOutput> = match rt::sys::run_bytes_batch(&cmds, width) { Ok(v) => v, Err(IoError { kind, path }) => {
report_unrunnable(&IoError { kind, path });
return 1;
}, };
let done: u64 = outs.len() as u64;
for j in 0..done {
let r: u64 = rows[j as usize];
collected[(r * per + k) as usize] = Some(outs[j as usize].clone());
// A result whose command cannot start, or exits non-zero, runs no later command;
// the failure still prints this command's own output in the result-major pass.
match outs[j as usize].spawn {
Some(_) => { alive[r as usize] = false; },
None => match outs[j as usize].status {
Exit::Code(code) => if code != 0 {
alive[r as usize] = false;
},
_ => { alive[r as usize] = false; },
},
}
}
}
// Forward result-major now that every stage ran: all of one result's buffered output
// prints together, in command-line order, before the next result's, as fd documents.
for r in 0..n {
for k in 0..per {
if let Some(out) = &collected[(r * per + k) as usize] {
match &out.spawn {
Some(err) => {
report_unrunnable(&err.clone());
failed = true;
},
None => {
match forward_out(&out.clone()) {
ForwardOut::Ok => {},
ForwardOut::Epipe => return 0,
ForwardOut::Err => return 1,
}
match out.status {
Exit::Code(code) => if code != 0 {
failed = true;
},
_ => { failed = true; },
}
},
}
}
}
}
start = last;
}
if failed {
1
} else {
0
}
}
}
