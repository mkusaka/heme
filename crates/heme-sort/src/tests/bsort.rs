//! `apps/bsort/bsort_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_cli_path_fidelity::*;
#[allow(unused_imports)]
use crate::tests_version_sort::*;

// Types, enums and zero-allocation budgets
#[derive(Clone, Copy, Debug)]
pub(crate) enum CmpKind {
Byte,
Fold,
Num,
Gen,
Human,
Version,
Month,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum RowOrder {
Asc,
Desc,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum LineEnd {
Final,
Bare,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum CheckExpect {
Sorted,
Disorder,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum NumPath {
Exact,
Fast,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum CheckAlphabet {
Ascii,
Raw,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum ModeCheck {
Any,
Private600,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum InPlaceOp {
Spill,
Merge,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum NulHint {
Clean,
MayNul,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum ExtOp {
MergeQueue,
MergeFiles,
SortExternal,
}

pub(crate) fn budget_filtered_hash(s: &[u8], flags: KeyFlags, seed: u64) -> u64 {
let _budget = AllocBudget::new(0);
cmp_filtered_hash(s, flags, seed)
}

pub(crate) fn budget_version_filtered(a: &[u8], b: &[u8], flags: KeyFlags) -> Ordering {
let _budget = AllocBudget::new(0);
cmp_version_filtered(a, b, flags)
}

/// Guards the `.Version` arm of `rdx_pack` when reusing a caller-allocated scratch buffer.
pub(crate) fn budget_rdx_version(s: &[u8], flags: KeyFlags, scratch: &mut Bytes) -> u64 {
let _budget = AllocBudget::new(0);
rdx_pack(s, flags, 0, 0, scratch)
}

/// Guards the `.Random` arm of `rdx_pack` with an isolated zero-capacity scratch buffer.
pub(crate) fn budget_rdx_random(s: &[u8], flags: KeyFlags, seed: u64) -> u64 {
let _budget = AllocBudget::new(0);
let mut scratch = Bytes::new();
rdx_pack(s, flags, seed, 0, &mut scratch)
}

pub(crate) fn budget_rdx_text(s: &[u8], flags: KeyFlags, skip: u64) -> u64 {
let _budget = AllocBudget::new(0);
rdx_text(s, flags, skip)
}

// Shared fixture and assertion helpers
pub(crate) fn parse_args(words: &Vec<Str>) -> Result<Options, SortFault> {
cli_parse_args("hsort", words, 7, CliContext { physical: CLI_PHYS_BYTES, max_batch: 1018 })
}

pub(crate) fn parse_msg_ctx(words: &Vec<Str>, limits: CliContext) -> Str {
match 'try_1: {
let _ = match cli_parse_args("hsort", words, 7, limits) { Ok(v) => v, Err(e) => break 'try_1 Err(e) };
Ok(Str::lit("<ok>"))
} { Ok(v) => v, Err(SortFault::Usage(msg) | SortFault::OptionError(msg) | SortFault::Io(msg) | SortFault::Choice { msg, .. }) => msg, Err(SortFault::Interrupted(..)) => Str::lit("<interrupted>"), Err(SortFault::BrokenPipe) => Str::lit("<broken pipe>"), }
}

pub(crate) fn parse_msg(words: &Vec<Str>) -> Str {
parse_msg_ctx(words, CliContext { physical: CLI_PHYS_BYTES, max_batch: 1018 })
}

pub(crate) fn parse_key(def: &str) -> Result<KeySpec, SortFault> {
cli_parse_key(def)
}

pub(crate) fn eq_bytes(got: &[u8], want: &str) -> bool {
let owned = want.as_bytes().to_vec();
got == &owned
}

pub(crate) fn cap_text(v: &Vec<u8>) -> Str {
bytes_to_str(v).unwrap_or_else(|_| Str::lit("<non-utf8>"))
}

pub(crate) fn os_path(s: &str) -> OsPath {
rt::OsPath::from_str(s)
}

pub(crate) fn opt_path_eq(o: &Option<OsPath>, want: &str) -> bool {
matches!(o, Some(p) if *p == os_path(want))
}

pub(crate) fn line_rec(key: u64, off: u32, len: u32) -> LineRec {
LineRec { key, off, len }
}

pub(crate) fn run_head(key: u64, slot: u64) -> RunHead {
RunHead { key, slot }
}

pub(crate) fn stdin_reader(raw: Bytes, lo: u64, hi: u64, next: u64) -> RunReader {
RunReader { src: ExtIn::Stdin, bytes: raw, lo, hi, next, eof: true }
}

pub(crate) fn push_stdin_bytes(data: &[u8], lo: u64, hi: u64, next: u64, rs: &mut Vec<RunReader>) {
let mut b = Bytes::with_capacity(data.len());
rt::push_bytes(&mut b, data);
rs.push(stdin_reader(b, lo, hi, next));
}

pub(crate) fn bytes_from_str(s: &str) -> Bytes {
let mut b = Bytes::with_capacity(s.len());
rt::push_bytes(&mut b, s.as_bytes());
b
}

/// Parses UTF-8 `words` into `Options` for tests, wrapping `cli_parse_raw_args`.
pub(crate) fn cli_parse_args(prog: &str, words: &Vec<Str>, seed: u64, limits: CliContext) -> Result<Options, SortFault> {
let raw = cli_raw_of_words(words);
cli_parse_raw_args(prog, &raw, seed, limits)
}

pub(crate) fn cli_raw_of_words(words: &[Str]) -> Vec<Bytes> {
let mut out = Vec::with_capacity(words.len());
for w in words.iter() {
out.push(bytes_from_str(w));
}
out
}

/// Count and index one delimiter-aligned slice.
pub(crate) fn rdx_index(data: &[u8], lo: u64, hi: u64, delim: u8, plan: Primary) -> Stripe {
rdx_index_counted(data, lo, hi, delim, plan, rdx_count(&data[lo as usize..hi as usize], delim))
}

/// Returns `data`'s records in reverse order, appending `delim` if the final record is
/// unterminated.
pub(crate) fn eng_gather_rev(data: &[u8], delim: u8) -> Bytes {
if data.is_empty() {
return Bytes::new();
}
let need = data.len() as u64 + 1;
let mut out = vec![0; need as usize];
let written = {
let dst = &mut out[..need as usize];
eng_gather_rev_into(data, 0, data.len() as u64, delim, dst)
};
out.truncate(written as usize);
out
}

/// Runs `bsort` on UTF-8 `words` for tests without re-raising a caught signal against the
/// host process.
pub(crate) fn exec_words(words: &Vec<Str>) -> u8 {
let (code, _) = exec_with_prog_status(CLI_PROG, words);
code
}

/// Runs `bsort` on UTF-8 `words` for tests and returns its status with any caught signal.
pub(crate) fn exec_with_prog_status(prog: &str, words: &Vec<Str>) -> (u8, Option<i32>) {
let raw = cli_raw_of_words(words);
exec_raw_with_prog_status(prog, &raw)
}

pub(crate) fn set_str(s: &str, b: &mut Bytes) {
b.clear();
rt::push_bytes(b, s.as_bytes());
}

pub(crate) fn wrap_stripe(rows: Vec<LineRec>, ends: Vec<u64>, min: u64, max: u64, nul: NulHint) -> Vec<Stripe> {
let mut out: Vec<Stripe> = Vec::new();
out.push(Stripe { rows, ends, min, max, has_nul: matches!(nul, NulHint::MayNul), all_le8: false });
out
}

pub(crate) fn cmp_pair(kind: CmpKind, a: &str, b: &str) -> Ordering {
let x = a.as_bytes().to_vec();
let y = b.as_bytes().to_vec();
let xv = &x[..];
let yv = &y[..];
match kind {
CmpKind::Byte => cmp_bytes_fast(xv, yv),
CmpKind::Fold => cmp_bytes_fold_fast(xv, yv),
CmpKind::Num => cmp_numeric(xv, yv),
CmpKind::Gen => cmp_general_numeric(xv, yv),
CmpKind::Human => cmp_human_numeric(xv, yv, false),
CmpKind::Version => cmp_version(xv, yv),
CmpKind::Month => cmp_month(xv, yv),
}
}

pub(crate) fn num_key_of(s: &str, path: NumPath) -> u64 {
let b = s.as_bytes().to_vec();
match path {
NumPath::Exact => rdx_number(&b),
NumPath::Fast => rdx_number_fast(&b),
}
}

pub(crate) fn radix_raw(data: &[u8], opts: &Options) -> Vec<u8> {
let delim = types_delim(opts);
let stripes: Vec<Stripe> = match rdx_sort(data, opts, 1, EXT_PAR_SPILL_MIN) {
SortedRun::Input => {
let mut out = Bytes::with_capacity(data.len() + 1);
rt::push_bytes(&mut out, data);
if !data.is_empty() && data[data.len() - 1] != delim {
rt::push_byte(&mut out, delim);
}
return out;
},
SortedRun::Reversed(..) => {
return eng_gather_rev(data, delim);
},
SortedRun::Indexed(stripes) => stripes,
};
let mut out = Bytes::with_capacity(data.len() + 1);
for st in stripes.iter() {
for &row in st.rows.iter() {
rt::push_bytes(&mut out, rdx_line(data, row));
rt::push_byte(&mut out, delim);
}
}
out
}

pub(crate) fn assert_radix_str(text: &str, words: &Vec<Str>, want: &str) -> Result<(), SortFault> {
let opts = parse_args(words)?;
let raw = text.as_bytes().to_vec();
let got = radix_raw(&raw, &opts);
assert!(eq_bytes(&got, want));
Ok(())
}

/// Reference stable insertion sort driven by `cmp_lines_full` (and `cmp_lines_keys_only`
/// when `opts.unique` is set), used as a differential oracle against `rdx_sort`.
pub(crate) fn cmp_sort_raw(data: &[u8], opts: &Options) -> Vec<u8> {
let delim = types_delim(opts);
let mut recs: Vec<LineRec> = Vec::new();
let mut start: u64 = 0;
while start < data.len() as u64 {
let hit = rt::bytes::find_byte(data, start, data.len() as u64, delim);
recs.push(line_rec(0, start as u32, (hit - start) as u32));
start = if hit < data.len() as u64 {
hit + 1
} else {
data.len() as u64
};
}
for i in 1..recs.len() as u64 {
let cur = recs[i as usize];
let mut j = i;
while j > 0 && matches!(cmp_lines_full(data, recs[(j - 1) as usize], cur, opts), Ordering::Greater) {
recs[j as usize] = recs[(j - 1) as usize];
j -= 1;
}
recs[j as usize] = cur;
}
let mut out = Bytes::with_capacity(data.len() + 1);
let mut have_prev = false;
let mut prev_rec = rdx_blank();
for &rec in recs.iter() {
if opts.unique && have_prev && matches!(cmp_lines_keys_only(data, prev_rec, rec, opts), Ordering::Equal) {
continue;
}
rt::push_bytes(&mut out, rdx_line(data, rec));
rt::push_byte(&mut out, delim);
prev_rec = rec;
have_prev = true;
}
out
}

pub(crate) fn assert_radix_eq_cmp(data: &[u8], opts: &Options) {
let got = radix_raw(data, opts);
let want = cmp_sort_raw(data, opts);
assert!(&got == &want);
}

/// Independent oracle for GNU `-d`/`-i`/`-f` byte filtering and folding. Calls no bsort helpers.
pub(crate) fn scalar_normalize_byte(c: u8, flags: KeyFlags) -> Option<u8> {
let is_dict = c == b' ' || c == b'\t' || c == b'\n' || rt::text::is_ascii_alnum(c);
let keep = if flags.dictionary {
is_dict
} else if flags.ignore_nonprinting {
c >= b' ' && c <= b'~'
} else {
true
};
if !keep {
return None;
}
Some(if flags.ignore_case {
c.to_ascii_uppercase()
} else {
c
})
}

/// Independent oracle for ASCII case-folded byte comparison. Calls no bsort helpers.
pub(crate) fn scalar_fold_cmp(a: &[u8], b: &[u8]) -> Ordering {
for i in 0..(a.len() as u64).min(b.len() as u64) {
let ca = a[i as usize].to_ascii_uppercase();
let cb = b[i as usize].to_ascii_uppercase();
if ca != cb {
return ca.cmp(&cb);
}
}
(a.len() as u64).cmp(&(b.len() as u64))
}

/// Record scan returning `(line_no, lo, hi)` for the first disorder under `opts`.
/// Delegates record comparison to `cmp_slices_full`, which defines `bsort`'s ordering contract.
pub(crate) fn scalar_first_disorder(data: &[u8], opts: &Options) -> Option<(u64, u64, u64)> {
let delim = types_delim(opts);
let mut start: u64 = 0;
let mut line_no: u64 = 0;
let mut has_prev = false;
let mut prev_lo: u64 = 0;
let mut prev_hi: u64 = 0;
while start < data.len() as u64 {
let hit = rt::bytes::find_byte(data, start, data.len() as u64, delim);
line_no += 1;
if has_prev {
let ord = cmp_slices_full(&data[prev_lo as usize..prev_hi as usize], &data[start as usize..hit as usize], opts);
if matches!(ord, Ordering::Greater) || (opts.unique && matches!(ord, Ordering::Equal)) {
return Some((line_no, start, hit));
}
}
has_prev = true;
prev_lo = start;
prev_hi = hit;
start = if hit < data.len() as u64 {
hit + 1
} else {
data.len() as u64
};
}
None
}

pub(crate) fn capture_in_tasks(words: &Vec<Str>, input: &str) -> (u8, Str, Str) {
{
let _layer_11 = rt::sys::signals::Test::provide();
let _layer_12 = FallbackDarwinHostMem::provide();
let _layer_13 = rt::sys::stdio::Capture::provide();

rt::sys::stdio::Capture::feed_text(input);
let code = exec_words(words);
(code, cap_text(&rt::sys::stdio::Capture::stdout_bytes()), cap_text(&rt::sys::stdio::Capture::stderr_bytes()))
}
}

pub(crate) fn capture_words(words: &Vec<Str>, input: &str) -> (u8, Str, Str) {
{
let _layer_14 = rt::tasks::deterministic();

capture_in_tasks(words, input)
}
}

pub(crate) fn assert_ok_status(code: u8, err: &str) {
assert_eq!(code, 0);
assert_eq!(AsRef::<str>::as_ref(&err), "");
}

pub(crate) fn assert_cap_ok(words: &Vec<Str>, input: &str, want: &str) {
let (code, out, err) = capture_words(words, input);
assert_ok_status(code, &err);
assert_eq!(&*out, AsRef::<str>::as_ref(&want));
}

pub(crate) fn assert_cap_ok_width(w: u64, words: &Vec<Str>, input: &str, want: &str) {
let (code, out, err) = {
let _layer_15 = FixedWidthTasks::provide(w);

capture_in_tasks(words, input)
};
assert_ok_status(code, &err);
assert_eq!(&*out, AsRef::<str>::as_ref(&want));
}

pub(crate) fn assert_cap_err(words: &Vec<Str>, input: &str, want_code: u8, want_err: &str) {
let (code, out, err) = capture_words(words, input);
assert_eq!(code, want_code);
assert_eq!(&*out, "");
assert_eq!(&*err, AsRef::<str>::as_ref(&want_err));
}

pub(crate) fn capture_check(data: &[u8], opts: &Options) -> (u8, Str) {
{
let _layer_16 = rt::sys::stdio::Capture::provide();

let code = eng_check_data(data, "-", opts);
(code, cap_text(&rt::sys::stdio::Capture::stderr_bytes()))
}
}

pub(crate) fn capture_ext(op: ExtOp, opts: &Options) -> Result<(Vec<u8>, u64), SortFault> {
{
let _layer_18 = rt::sys::signals::Test::provide();
let _layer_19 = FallbackDarwinHostMem::provide();
let _layer_20 = rt::sys::stdio::Capture::provide();

let watch: Option<SignalWatcher> = None;
let mut watch_scope = Scoped::new(watch, sig_close_quiet);
let watch = &mut *watch_scope;
let mut sink = io_sink_stdout();
let mut n_temps: u64 = 0;
{
let mut sink_scope__ = Scoped::new(sink, io_sink_close_quiet);
{
let sink = &mut *sink_scope__;
match op {
ExtOp::MergeQueue => {
let mut temps = ext_temp_set(opts);
let end_17__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_17: {
rt::Flow::Value({
match ext_merge_queue(rt::clone_vec(&opts.files), opts, &mut temps, sink, watch) { Ok(v) => v, Err(e) => break 'defer_17 rt::Flow::Return(Err(e)) };
n_temps = temps.names.len() as u64;
})
};
ext_remove_files(&temps);
match end_17__ {
rt::Flow::Value(()) => {},
rt::Flow::Return(v) => return v,
}
},
ExtOp::MergeFiles => ext_merge_files(opts, sink, watch)?,
ExtOp::SortExternal => ext_sort_external(opts, None, sink, watch)?,
}
}
sink = sink_scope__.release();
}
io_sink_finish(sink)?;
Ok((rt::sys::stdio::Capture::stdout_bytes(), n_temps))
}
}

pub(crate) fn write_raw(path: &str, data: &[u8]) -> Result<(), IoError> {
let fd = rt::sys::fs::open(path, OpenHow::Truncate)?;
let end_21__ = {
rt::sys::fs::write_all(fd, data)
};
let _ = rt::sys::fs::close(fd);
end_21__
}

pub(crate) fn make_tmp_sub(td: &TempDir, name: &str) -> Result<Str, IoError> {
let dir = td.join(name)?;
rt::sys::fs::create_dir(&dir)?;
Ok(dir)
}

pub(crate) fn help_delim(b: u8) -> bool {
b == b' ' || b == b'\n' || b == b',' || b == b'='
}

pub(crate) fn help_has_token(tok: &str) -> bool {
let n = CLI_HELP_TEXT.len() as u64;
let m = tok.len() as u64;
let mut at: u64 = 0;
while at + m <= n {
let Some(hit) = rt::text::find_sub_in(CLI_HELP_TEXT, at, n, tok) else {
return false;
};
let lb = if hit == 0 {
b' '
} else {
CLI_HELP_TEXT.as_bytes()[(hit - 1) as usize]
};
let rb = if hit + m == n {
b' '
} else {
CLI_HELP_TEXT.as_bytes()[(hit + m) as usize]
};
if help_delim(lb) && help_delim(rb) {
return true;
}
at = hit + 1;
}
false
}

pub(crate) fn run_tool(prog: &str, args: &[Str]) -> bool {
let mut cmd = rt::sys::command(prog);
for arg in args.iter() {
rt::sys::arg(&mut cmd, arg);
}
match 'try_24: {
Ok(matches!((match rt::sys::process::run_status(&cmd) { Ok(v) => v, Err(e) => break 'try_24 Err(e) }).status, Exit::Code(0)))
} { Ok(v) => v, Err(IoError { .. }) => false, }
}

pub(crate) fn make_spill_text(count: u64) -> (Str, Str) {
let mut uns = Str::with_capacity((count * 24) as usize);
let mut srt = Str::with_capacity((count * 24) as usize);
for i in 0..count {
rt::text::push_u64(&mut uns, 100_000 + count - 1 - i);
uns.push_str(" payload-line-data\n");
rt::text::push_u64(&mut srt, 100_000 + i);
srt.push_str(" payload-line-data\n");
}
(uns, srt)
}

pub(crate) fn make_u64_lines(lo: u64, hi: u64, order: RowOrder, width: u64, end: LineEnd) -> Bytes {
let n = hi - lo;
let mut buf = Bytes::with_capacity((n * 8) as usize);
for i in 0..n {
let v = match order {
RowOrder::Asc => lo + i,
RowOrder::Desc => hi - 1 - i,
};
if width > 0 {
push_padded_u64(v, width, &mut buf);
} else {
rt::bytes::bytes_::push_u64(&mut buf, v);
}
if matches!(end, LineEnd::Final) || i + 1 < n {
rt::push_byte(&mut buf, b'\n');
}
}
buf
}

pub(crate) fn push_padded_u64(v: u64, width: u64, out: &mut Bytes) {
let digits = rt::text::decimal_len(v);
if digits < width {
out.resize((out.len() as u64 + (width - digits)) as usize, b'0');
}
rt::bytes::bytes_::push_u64(out, v);
}

pub(crate) fn make_key_rows(n: u64, prefix: &str, digits: u64, suffix: &str, order: RowOrder, end: LineEnd) -> Bytes {
let mut buf = Bytes::with_capacity((n * (prefix.len() as u64 + digits + suffix.len() as u64 + 1)) as usize);
for i in 0..n {
rt::push_bytes(&mut buf, prefix.as_bytes());
push_padded_u64(match order {
RowOrder::Asc => i,
RowOrder::Desc => n - 1 - i,
}, digits, &mut buf);
rt::push_bytes(&mut buf, suffix.as_bytes());
if matches!(end, LineEnd::Final) || i + 1 < n {
rt::push_byte(&mut buf, b'\n');
}
}
buf
}

pub(crate) fn push_rep_line(ch: u8, count: u64, buf: &mut Bytes) {
buf.resize((buf.len() as u64 + count) as usize, ch);
rt::push_byte(buf, b'\n');
}

pub(crate) fn make_par_span(head_ch: u8, tail_row: &str) -> Bytes {
let mut buf = Bytes::with_capacity(640_100);
push_rep_line(head_ch, 600_000, &mut buf);
for _ in 0u64..1_000 {
rt::push_bytes(&mut buf, tail_row.as_bytes());
}
buf
}

pub(crate) fn assert_flags_eq(got: KeyFlags, want: KeyFlags) {
assert!(got.mode == want.mode);
assert!(got.reverse == want.reverse);
assert!(got.ignore_case == want.ignore_case);
assert!(got.ignore_blanks_start == want.ignore_blanks_start);
assert!(got.ignore_blanks_end == want.ignore_blanks_end);
assert!(got.dictionary == want.dictionary);
assert!(got.ignore_nonprinting == want.ignore_nonprinting);
assert!(got.has_local_opts == want.has_local_opts);
}

pub(crate) fn assert_gen_eq(a: General, b: General) {
assert_eq!(a.hi, b.hi);
assert_eq!(a.lo, b.lo);
}

pub(crate) fn assert_four_cuts(cuts: &[u64]) -> u64 {
assert_eq!(cuts[1] % 40, 0);
assert!(cuts[1] > 0);
assert!(cuts[2] > cuts[1]);
assert!(cuts[3] > cuts[2]);
cuts[1] / 40
}

pub(crate) fn assert_span_vals(sp: Span, lo: u64, hi: u64) {
assert_eq!(sp.lo, lo);
assert_eq!(sp.hi, hi);
}

pub(crate) fn assert_span_eq(a: Span, b: Span) {
assert_span_vals(a, b.lo, b.hi);
}

pub(crate) fn assert_opt_span(got: Option<Span>, lo: u64, hi: u64) {
match got {
Some(sp) => assert_span_vals(sp, lo, hi),
None => assert!(false, "{}", "expected Some(Span)"),
}
}

pub(crate) fn assert_repack_const(st: RepackStats, got_key: u64, want_key: u64, min_len: u64, max_len: u64) {
assert_eq!(got_key, want_key);
assert_eq!(st.min_k, want_key);
assert_eq!(st.max_k, want_key);
assert_eq!(st.min_len, min_len);
assert_eq!(st.max_len, max_len);
assert!(st.sorted_k);
}

pub(crate) fn assert_empty_stripe(st: &Stripe) {
assert_eq!(st.rows.len() as u64, 0);
assert_eq!(st.ends.len() as u64, 0);
assert_eq!(st.min, u64::MAX);
assert_eq!(st.max, 0);
assert!(st.has_nul);
}

pub(crate) fn assert_sorted_recs(rows: &[LineRec]) {
for i in 1..rows.len() as u64 {
assert!(rows[(i - 1) as usize].key <= rows[i as usize].key);
if rows[(i - 1) as usize].key == rows[i as usize].key {
assert!(rows[(i - 1) as usize].off < rows[i as usize].off);
}
}
}

pub(crate) fn assert_recs_eq(got: &[LineRec], want: &[LineRec]) {
assert_eq!(got.len() as u64, want.len() as u64);
for i in 0..got.len() as u64 {
assert_eq!(got[i as usize].key, want[i as usize].key);
assert_eq!(got[i as usize].off, want[i as usize].off);
assert_eq!(got[i as usize].len, want[i as usize].len);
}
}

pub(crate) fn assert_offs_eq(rows: &[LineRec], want: &[u32]) {
assert_eq!(rows.len() as u64, want.len() as u64);
for i in 0..rows.len() as u64 {
assert_eq!(rows[i as usize].off, want[i as usize]);
}
}

pub(crate) fn expect_indexed(run: SortedRun) -> Vec<Stripe> {
match run {
SortedRun::Indexed(stripes) => stripes,
SortedRun::Input | SortedRun::Reversed(..) => {
assert!(false, "{}", "expected Indexed run");
Vec::new()
},
}
}

pub(crate) fn assert_reversed_workers(run: &SortedRun, want: u64) {
match run {
SortedRun::Reversed(workers) => { assert_eq!(*workers, want); },
SortedRun::Input | SortedRun::Indexed(..) => assert!(false, "{}", "expected Reversed run"),
}
}

pub(crate) fn assert_indexed_count(run: Option<SortedRun>, want: u64) {
match run {
Some(SortedRun::Indexed(stripes)) => {
let mut tot: u64 = 0;
for st in stripes.iter() {
tot += st.rows.len() as u64;
}
assert_eq!(tot, want);
},
Some(SortedRun::Input) | Some(SortedRun::Reversed(..)) | None => assert!(false, "{}", "expected Some(Indexed) run"),
}
}

pub(crate) fn assert_key_span(data: &[u8], line_len: u64, def: &str, sep: Option<u8>, lo: u64, hi: u64, want: &str) -> Result<(), SortFault> {
let sp = key_extract(data, 0, line_len, parse_key(def)?, sep);
assert_span_vals(sp, lo, hi);
assert!(eq_bytes(&data[sp.lo as usize..sp.hi as usize], want));
Ok(())
}

pub(crate) fn assert_balance_clamp(workers: u64, mask: u64) {
let mut rc: Vec<LineRec> = Vec::with_capacity(65_537);
for i in 0u64..65_537 {
rc.push(line_rec(0x0100_0000_0000_0000 + ((i & mask) << 40), i as u32, 1));
}
let oc = rdx_transpose_balance(wrap_stripe(rc, vec![0, 65_537], 0, u64::MAX, NulHint::MayNul), workers);
assert!(oc.len() >= 2);
assert!((oc.len() as u64) <= ENG_MAX_WORKERS);
let mut tot: u64 = 0;
for st in oc.iter() {
let rn = st.rows.len() as u64;
assert!(st.ends.len() >= 2);
assert_eq!(st.ends[0], 0);
assert_eq!(st.ends[st.ends.len() - 1], rn);
tot += rn;
}
assert_eq!(tot, 65_537);
}

pub(crate) fn assert_in_place_run(op: InPlaceOp, out_path: &str, in_path: &str, want_ino: u64, tmpdir: &str, check_path: &str, mode_chk: ModeCheck, sorted: &str) -> Result<(), rt::OneOf2<IoError, Malformed>> {
let args: Vec<Str> = match op {
InPlaceOp::Spill => vec![Str::lit("-S"), Str::lit("64K"), Str::lit("-T"), rt::owned(&tmpdir), Str::lit("-o"), rt::owned(&out_path), rt::owned(&in_path)],
InPlaceOp::Merge => vec![Str::lit("-m"), Str::lit("-T"), rt::owned(&tmpdir), Str::lit("-o"), rt::owned(&out_path), rt::owned(&in_path)],
};
assert_cap_ok(&args, "", "");
let st = rt::sys::fs::stat(check_path).map_err(rt::OneOf2::A)?;
assert_eq!(st.inode, want_ino);
if matches!(mode_chk, ModeCheck::Private600) {
assert_eq!((st.mode & 511), 384);
}
assert_eq!(&*rt::sys::fs::read_text(check_path)?, AsRef::<str>::as_ref(&sorted));
assert_eq!(rt::sys::fs::list(tmpdir).map_err(rt::OneOf2::A)?.len() as u64, 0);
Ok(())
}

pub(crate) fn assert_par_ok(args: &Vec<Str>, out_path: &str, want: &[u8]) -> Result<(), IoError> {
let pw = rt::tasks::width().max(4);
let (code, _, err) = {
let _layer_35 = FixedWidthTasks::provide(pw);

capture_in_tasks(args, "")
};
assert_ok_status(code, &err);
let got = rt::sys::fs::read(out_path)?;
assert!(&got == want);
Ok(())
}

pub(crate) fn assert_par_sort_eq(f_in: &str, f_out: &str, data: &[u8], want: &[u8]) -> Result<(), IoError> {
write_raw(f_in, data)?;
rt::sys::write_text(f_out, "sentinel\n")?;
assert_par_ok(&vec![Str::lit("--parallel=4"), Str::lit("-o"), rt::owned(&f_out), rt::owned(&f_in)], f_out, want)
}

pub(crate) fn assert_par_check_pair(path: &str, flags: &[Str], expect: CheckExpect, want_tag: &str) {
let mut w1: Vec<Str> = vec![Str::lit("--parallel=1"), Str::lit("-c")];
let mut w4: Vec<Str> = vec![Str::lit("--parallel=4"), Str::lit("-c")];
for fl in flags.iter() {
w1.push(rt::owned(&fl));
w4.push(rt::owned(&fl));
}
w1.push(rt::owned(&path));
w4.push(rt::owned(&path));
let (c1, _, e1) = capture_in_tasks(&w1, "");
let pw = rt::tasks::width().max(4);
let (c4, _, e4) = {
let _layer_37 = FixedWidthTasks::provide(pw);

capture_in_tasks(&w4, "")
};
match expect {
CheckExpect::Sorted => {
assert_ok_status(c1, &e1);
assert_ok_status(c4, &e4);
},
CheckExpect::Disorder => {
assert_eq!(c1, 1);
assert_eq!(c4, 1);
assert_eq!(&*e1, &*e4);
assert!(e4.contains(want_tag));
},
}
}

pub(crate) fn assert_mutated_check(path: &str, base: &[u8], i1: u64, i2: u64, val: u8, num_fl: &[Str], plain_exp: CheckExpect, num_exp: CheckExpect, tag: &str) -> Result<(), IoError> {
let mut copy = base.to_vec();
copy[i1 as usize] = val;
copy[i2 as usize] = val;
write_raw(path, &copy)?;
let empty_fl: [Str; 0] = [];
assert_par_check_pair(path, &empty_fl, plain_exp, tag);
assert_par_check_pair(path, num_fl, num_exp, tag);
Ok(())
}

// Data-driven contract tables
pub(crate) const SHORT_MODE_CASES: [(&str, SortMode); 6] = [("-nr", SortMode::Numeric), ("-g", SortMode::GeneralNumeric), ("-h", SortMode::HumanNumeric), ("-M", SortMode::Month), ("-V", SortMode::Version), ("-R", SortMode::Random)];

pub(crate) const SORT_WORD_CASES: [(&str, SortMode); 6] = [("--sort=numeric", SortMode::Numeric), ("--sort=general-numeric", SortMode::GeneralNumeric), ("--sort=human-numeric", SortMode::HumanNumeric), ("--sort=month", SortMode::Month), ("--sort=version", SortMode::Version), ("--sort=random", SortMode::Random)];

pub(crate) const CHECK_MODE_CASES: [(&str, CheckMode); 6] = [("-c", CheckMode::Diagnose), ("-C", CheckMode::Quiet), ("--check", CheckMode::Diagnose), ("--check=quiet", CheckMode::Quiet), ("--check=silent", CheckMode::Quiet), ("--check=diagnose-first", CheckMode::Diagnose)];

pub(crate) const BUF_SIZE_CASES: [(&str, u64); 5] = [("1K", 1024), ("2M", 2_097_152), ("1G", 1_073_741_824), ("3", 3072), ("7b", 7)];

pub(crate) const BUF_SIZE_ERRS: [(&str, &str); 3] = [("1X", "invalid suffix in -S argument '1X'"), ("", "invalid -S argument ''"), ("12KB", "invalid suffix in -S argument '12KB'")];

pub(crate) const MAX_BATCH_CASES: [(u64, u64); 8] = [(0, 0), (6, 0), (7, 1), (8, 2), (10, 4), (21, 15), (22, 16), (1024, 1018)];

pub(crate) const PARSE_ERRS_1: [(&str, &str); 23] = [("--sort=bogus", "invalid argument 'bogus' for '--sort'"), ("--check=bogus", "invalid argument 'bogus' for '--check'"), ("--parallel=0", "number in parallel must be nonzero"), ("--parallel=x", "invalid --parallel argument 'x'"), ("--batch-size=1", "invalid --batch-size argument '1'\nhsort: minimum --batch-size argument is '2'"), ("--batch-size=x", "invalid --batch-size argument 'x'"), ("--ver", "option '--ver' is ambiguous; possibilities: '--version-sort' '--version'"), ("--i", "option '--i' is ambiguous; possibilities: '--ignore-leading-blanks' '--ignore-case' '--ignore-nonprinting'"), ("-k0", "field number is zero: invalid field specification '0'"), ("-k1.0", "character offset is zero: invalid field specification '1.0'"), ("-k1x", "stray character in field spec: invalid field specification '1x'"), ("-k1,", "invalid number after ',': invalid count at start of ''"), ("-k1.", "invalid number after '.': invalid count at start of ''"), ("-k1,0", "field number is zero: invalid field specification '1,0'"), ("-k1,2ng", "options '-gn' are incompatible"), ("-k1,2Mg", "options '-gM' are incompatible"), ("-cC", "options '-cC' are incompatible"), ("-Y", "invalid option -- 'Y'"), ("--nope", "unrecognized option '--nope'"), ("--help=x", "option '--help' doesn't allow an argument"), ("-k", "option requires an argument -- 'k'"), ("-S", "option requires an argument -- 'S'"), ("--output", "option '--output' requires an argument")];

pub(crate) const PARSE_ERRS_2: [(&str, &str, &str); 7] = [("-t", "", "empty tab"), ("-t", "ab", "multi-character tab 'ab'"), ("-t,", "-t;", "incompatible tabs"), ("-n", "-g", "options '-gn' are incompatible"), ("-M", "-V", "options '-MV' are incompatible"), ("-R", "-n", "options '-nR' are incompatible"), ("-M", "-d", "options '-dM' are incompatible")];

pub(crate) const PARSE_ERRS_3: [(&str, &str, &str, &str); 4] = [("-c", "a", "b", "extra operand 'b' not allowed with -c"), ("-C", "a", "b", "extra operand 'b' not allowed with -C"), ("-C", "-o", "f", "options '-Co' are incompatible"), ("-c", "-o", "f", "options '-co' are incompatible")];

pub(crate) const CMP_ORDER_CASES: [(CmpKind, &str, &str, Ordering); 82] = [(CmpKind::Byte, "abc", "abd", Ordering::Less), (CmpKind::Byte, "ab", "abc", Ordering::Less), (CmpKind::Byte, "abc", "abc", Ordering::Equal), (CmpKind::Byte, "b", "a", Ordering::Greater), (CmpKind::Byte, "aaaaaaaa", "aaaaaaab", Ordering::Less), (CmpKind::Fold, "a", "A", Ordering::Equal), (CmpKind::Fold, "aB", "Ab", Ordering::Equal), (CmpKind::Fold, "abc", "ABD", Ordering::Less), (CmpKind::Num, "9", "10", Ordering::Less), (CmpKind::Num, "10", "9", Ordering::Greater), (CmpKind::Num, "1.5", "1.6", Ordering::Less), (CmpKind::Num, "1.50", "1.5", Ordering::Equal), (CmpKind::Num, "100", "99", Ordering::Greater), (CmpKind::Num, "0", "-0", Ordering::Equal), (CmpKind::Num, "-0.0", "0.000", Ordering::Equal), (CmpKind::Num, "abc", "0", Ordering::Equal), (CmpKind::Num, "+5", "0", Ordering::Equal), (CmpKind::Num, "-", ".", Ordering::Equal), (CmpKind::Num, "abc", "1", Ordering::Less), (CmpKind::Num, "-2", "-1", Ordering::Less), (CmpKind::Num, "-1", "0", Ordering::Less), (CmpKind::Num, "-2.5", "-2.4", Ordering::Less), (CmpKind::Num, "-1", "1", Ordering::Less), (CmpKind::Gen, "abc", "nan", Ordering::Less), (CmpKind::Gen, "nan", "-inf", Ordering::Less), (CmpKind::Gen, "-inf", "-1", Ordering::Less), (CmpKind::Gen, "-1", "0", Ordering::Less), (CmpKind::Gen, "0", "1", Ordering::Less), (CmpKind::Gen, "1", "inf", Ordering::Less), (CmpKind::Gen, "Infinity", "inf", Ordering::Equal), (CmpKind::Gen, "0x10", "16", Ordering::Equal), (CmpKind::Gen, "0x1p4", "16", Ordering::Equal), (CmpKind::Gen, "0x10", "0x11", Ordering::Less), (CmpKind::Gen, "1e3", "1000", Ordering::Equal), (CmpKind::Gen, "1e3", "1001", Ordering::Less), (CmpKind::Gen, "0x", "0", Ordering::Equal), (CmpKind::Gen, "-0", "0", Ordering::Equal), (CmpKind::Gen, "NAN", "nan", Ordering::Equal), (CmpKind::Gen, "9007199254740993", "9007199254740992", Ordering::Greater), (CmpKind::Gen, "18446744073709551616", "18446744073709551617", Ordering::Equal), (CmpKind::Gen, "1.000000000000000000054", "1", Ordering::Equal), (CmpKind::Gen, "1.000000000000000000055", "1", Ordering::Greater), (CmpKind::Gen, "1e500", "2e400", Ordering::Greater), (CmpKind::Gen, "1e-4000", "0", Ordering::Greater), (CmpKind::Gen, "0x1p-16445", "0", Ordering::Greater), (CmpKind::Gen, "0x1p-16446", "-0", Ordering::Equal), (CmpKind::Gen, "0x1.0000000000000001p-16446", "0", Ordering::Equal), (CmpKind::Gen, "0x1.00000000000000001p-16446", "0", Ordering::Greater), (CmpKind::Gen, "0x1p16384", "inf", Ordering::Equal), (CmpKind::Gen, "-nan", "NaN", Ordering::Less), (CmpKind::Gen, "nan(23)", "+NAN", Ordering::Equal), (CmpKind::Human, "0", "1K", Ordering::Less), (CmpKind::Human, "999", "1K", Ordering::Less), (CmpKind::Human, "1K", "1M", Ordering::Less), (CmpKind::Human, "1M", "1G", Ordering::Less), (CmpKind::Human, "-1K", "-999", Ordering::Less), (CmpKind::Human, "-1M", "-1K", Ordering::Less), (CmpKind::Human, "1K", "1.5K", Ordering::Less), (CmpKind::Human, "2k", "2K", Ordering::Equal), (CmpKind::Human, "2K", "10K", Ordering::Less), (CmpKind::Human, "1.5M", "1M", Ordering::Greater), (CmpKind::Version, ".", "..", Ordering::Less), (CmpKind::Version, "..", "a", Ordering::Less), (CmpKind::Version, ".a", "a", Ordering::Less), (CmpKind::Version, ".", ".", Ordering::Equal), (CmpKind::Version, "a", ".", Ordering::Greater), (CmpKind::Version, "a~", "a", Ordering::Less), (CmpKind::Version, "a~~", "a~", Ordering::Less), (CmpKind::Version, "a~", "a0", Ordering::Less), (CmpKind::Version, "1.9", "1.10", Ordering::Less), (CmpKind::Version, "file-1.2", "file-1.10", Ordering::Less), (CmpKind::Version, "a1", "a01", Ordering::Equal), (CmpKind::Version, "x2y", "x10y", Ordering::Less), (CmpKind::Version, "a.tar", "a.tar.gz", Ordering::Less), (CmpKind::Version, "a", "a.tar", Ordering::Less), (CmpKind::Version, "a.tar.gz", "b.tar.gz", Ordering::Less), (CmpKind::Version, "app-1.0", "app-1.0.1", Ordering::Less), (CmpKind::Month, "JAN", "FEB", Ordering::Less), (CmpKind::Month, "DEC", "JAN", Ordering::Greater), (CmpKind::Month, "zzz", "JAN", Ordering::Less), (CmpKind::Month, "dec", "nov", Ordering::Greater), (CmpKind::Month, "January", "JAN", Ordering::Equal)];

pub(crate) const UNIT_LUT_PINS: [(u8, u8, u8); 15] = [(b'k', 1, 1), (b'K', 1, 1), (b'm', 0, 2), (b'M', 2, 2), (b'G', 3, 3), (b'T', 4, 4), (b'P', 5, 5), (b'E', 6, 6), (b'Z', 7, 7), (b'Y', 8, 8), (b'R', 9, 9), (b'Q', 10, 10), (0, 0, 0), (0xff, 0, 0), (b'x', 0, 0)];

pub(crate) const VER_CODE_PINS: [(u8, u8); 5] = [(b'0', 0), (b'9', 0), (b'~', 5), (b'.', 174), (0xff, 255)];

pub(crate) const NUM_EXACT_CASES: [&str; 12] = ["0", "-0", "0.0", "-0.0000", "0.000000", "1", "01", "1.0000", "-1.0000", "42", "99999999999999", "-99999999999999"];

pub(crate) const NUM_ORDERED_CASES: [&str; 14] = ["-100000000000000", "-99999999999999.99991", "-99999999999999.9999", "-1.0001", "-1.00001", "-1.0000", "-0.00001", "0", "0.00001", "1.0000", "1.00001", "1.0001", "99999999999999.9999", "100000000000000"];

pub(crate) const NUM_FAST_CASES: [&str; 25] = ["", "-", "0", "-0", "7", "-42", "00000000", "99999999", "-99999999", "12345678", "123456789", "-1234567890", "99999999999999", "-9999999999999", "123456789012345", "1234567/", "1234567:", "1234567.", "1234567 ", "1234567a", "/1234567", "1234:678", " 12345678", "+12345678", "12345678.5"];

pub(crate) const GEN_DEC_CASES: [&str; 12] = ["0", "0.0000000000000000000", "9999999999999999999", "18446744073709551615", "18446744073709551616", "1.18973149535723176502e4932", "3.36210314311209350626e-4932", "1e5000", "1e-5000", "0.5", "2.71828182845904523536", "3.14159265358979323846e-100"];

pub(crate) const HUMAN_KEY_INPUTS: [&str; 22] = ["-999999999999999999Q", "-10E", "-2.5G", "-1.50001G", "-1.5G", "-1024M", "-10K", "-1k", "-0.0001", "-0.0", "0", "0.0000", "abc", "", "-", "  +5", "0.00001", "1023", "1k", "1K", "1.5M", "999999999999999999Q"];

pub(crate) const MONTH_TOP3_CASES: [(u64, u64); 16] = [(0x4a_41_4e, 1), (0x6a_61_6e, 1), (0x46_45_42, 2), (0x4d_41_52, 3), (0x41_50_52, 4), (0x4d_41_59, 5), (0x4a_55_4e, 6), (0x4a_55_4c, 7), (0x41_55_47, 8), (0x53_45_50, 9), (0x4f_43_54, 10), (0x4e_4f_56, 11), (0x44_45_43, 12), (0xca_41_4e, 0), (0x2a_41_4e, 0), (0, 0)];

pub(crate) const VERSION_0_CASES: [&str; 13] = ["", ".", "..", "...", ".a", ".tar.gz", "a.tar.gz", "pkg-001.2.3~rc1.tar.gz", "pkg-1.0.0.whl", "pkg-123456789012345678901234567890123456789012345678901234567890", "a0", "a0~", "v1.2.3.alpha.4"];

pub(crate) const VERSION_ANCHOR_CASES: [&str; 12] = ["pkg00-12.34.567.tar.gz", "pkg00-12.34.567.tar", "pkg00-12.34.567", "pkg00-00.2~rc1.deb", "pkg00-001.2", "a.tar.gz", "a.tar-1.2", "a.tar.1", "a.tar..gz", ".hidden-1.2", "pkg00-1", "a"];

pub(crate) const COPY_REV_LENS: [u64; 17] = [0, 1, 2, 3, 4, 7, 8, 15, 16, 31, 32, 33, 63, 64, 65, 96, 130];

pub(crate) const FOLD_EDGE_LENS: [u64; 12] = [0, 1, 2, 7, 8, 15, 16, 17, 31, 32, 33, 40];

pub(crate) const TILE_END_CASES: [(u64, u64, u64); 8] = [(3, 100, 3), (99, 100, 3), (0, 0, 0), (0, 10, 0), (0, 11, 1), (0, 31, 1), (0, 32, 2), (0, 96, 3)];

pub(crate) const RADIX_1FLAG_CASES: [(&str, &str, &str); 8] = [("-r", "b\na\nc\n", "c\nb\na\n"), ("-f", "B\na\nA\nb\n", "A\na\nB\nb\n"), ("-n", "10\n9\n100\n-2\n", "-2\n9\n10\n100\n"), ("-n", "5abc\n5\n4\n", "4\n5\n5abc\n"), ("-n", "1000000000000000000000000000000\n999999999999999999999999999999\n", "999999999999999999999999999999\n1000000000000000000000000000000\n"), ("-k1,1", "b 2\nb 1\na 9\n", "a 9\nb 1\nb 2\n"), ("-k1,1r", "b 1\na 2\nc 3\n", "c 3\nb 1\na 2\n"), ("-k1,1", "b 1\na 1\nb 0\n", "a 1\nb 0\nb 1\n")];

pub(crate) const EXEC_1FLAG_CASES: [(&str, &str, &str); 10] = [("--version", "", concat!("hsort ", env!("CARGO_PKG_VERSION"), "\n")), ("-c", "a\nb\nc\n", ""), ("-u", "b\na\na\n", "a\nb\n"), ("-z", "b\0a\0c\0", "a\0b\0c\0"), ("-k1,1", "b 1\na 1\nb 0\n", "a 1\nb 0\nb 1\n"), ("--sort=num", "11\n2", "2\n11\n"), ("-V", "1.10\na.tar.gz\n1.9\n..\na~\n.\na.tar\na\n", ".\n..\n1.9\n1.10\na~\na\na.tar\na.tar.gz\n"), ("-nu", "20.00009b\n20.00001x\n20.00001y\n-1.00001\n-1.00009", "-1.00009\n-1.00001\n20.00001x\n20.00009b\n"), ("-gu", "9007199254740993\n9007199254740992\n1e500\n2e400\n1e-500\n0\n", "0\n1e-500\n9007199254740992\n9007199254740993\n2e400\n1e500\n"), ("-Vu", "a0\na\na01\na1\na0~\na~\na.x\na.tar.gz\n..\n.\n..a\n", ".\n..\n..a\na~\na0~\na0\na.tar.gz\na.x\na01\n")];

pub(crate) const SEP_XOR_CASES: [(&str, u8, u8, u64); 5] = [(";:x\na;;:y\n", b'\n', b':', 0x3b00_0000_0000_0000), ("! x\n", b'\n', b' ', 0x2100_0000_0000_0000), ("}|x\n", b'\n', b'|', 0x7d00_0000_0000_0000), ("\u{8}\tx\n", b'\n', b'\t', 0x0800_0000_0000_0000), ("\u{b}\nx\0", 0, b'\n', 0x0b00_0000_0000_0000)];

pub(crate) const ALL_MODES: [SortMode; 7] = [SortMode::Byte, SortMode::Numeric, SortMode::GeneralNumeric, SortMode::HumanNumeric, SortMode::Month, SortMode::Version, SortMode::Random];

pub(crate) const SEED_MONTHS: [&str; 14] = ["JAN", "feb", "Mar", "APR", "may", "JUN", "jul", "AUG", "sep", "OCT", "nov", "DEC", "January", "zzz"];

pub(crate) const SEED_UNITS: [&str; 10] = ["", "k", "K", "m", "M", "G", "T", "P", "E", "Q"];

pub(crate) const SEED_GEN_TOKENS: [&str; 14] = ["0", "-0", "abc", "nan", "-nan", "NAN", "inf", "-inf", "Infinity", "0x10", "0x1p4", "0x", "1e3", "1.5e-2"];

pub(crate) const SEED_VER_SUFFIXES: [&str; 6] = ["", ".tar", ".tar.gz", "~rc1", "~", ".1"];

// CLI parsing and option contracts
#[test]
fn default_options_and_short_or_long_flags_set_global_ordering_modes_and_blanks() {
rt::testing::check(|| {
let o = parse_args(&Vec::new())?;
assert_eq!(&*o.prog_name, "hsort");
assert!(matches!(o.global.mode, SortMode::Byte));
assert!(!o.global.reverse);
assert!(!o.global.ignore_case);
assert!(!o.global.ignore_blanks_start);
assert!(!o.global.ignore_blanks_end);
assert!(!o.global.dictionary);
assert!(!o.global.ignore_nonprinting);
assert!(!o.global.has_local_opts);
assert_eq!(o.keys.len() as u64, 0);
assert_eq!(o.files.len() as u64, 0);
assert_eq!(o.buffer_size, 0);
assert_eq!(o.parallel, 0);
assert_eq!(o.batch_size, 16);
assert_eq!(o.temp_dirs.len() as u64, 0);
assert!(matches!(o.check, CheckMode::None));
assert!(matches!(o.output_path, None));
assert!(!o.merge);
assert!(!o.unique);
assert!(!o.stable);
assert!(!o.zero_terminated);
assert_flags_eq(parse_args(&vec![Str::lit("-nr")])?.global, KeyFlags { mode: SortMode::Numeric, reverse: true, ignore_case: false, ignore_blanks_start: false, ignore_blanks_end: false, dictionary: false, ignore_nonprinting: false, has_local_opts: false });
for (flag, mode) in SHORT_MODE_CASES.iter() {
assert!(parse_args(&vec![rt::owned(&flag)])?.global.mode == *mode);
}
for (flag, mode) in SORT_WORD_CASES.iter() {
assert!(parse_args(&vec![rt::owned(&flag)])?.global.mode == *mode);
}
for (flag, mode) in CHECK_MODE_CASES.iter() {
assert!(parse_args(&vec![rt::owned(&flag)])?.check == *mode);
}
assert_flags_eq(parse_args(&vec![Str::lit("-b")])?.global, KeyFlags { ignore_blanks_start: true, ignore_blanks_end: true, mode: SortMode::Byte, reverse: false, ignore_case: false, dictionary: false, ignore_nonprinting: false, has_local_opts: false });
assert_flags_eq(parse_args(&vec![Str::lit("-k1,2b")])?.keys[0].flags, KeyFlags { ignore_blanks_end: true, has_local_opts: true, mode: SortMode::Byte, reverse: false, ignore_case: false, ignore_blanks_start: false, dictionary: false, ignore_nonprinting: false });
assert_flags_eq(parse_args(&vec![Str::lit("-k2b,3")])?.keys[0].flags, KeyFlags { ignore_blanks_start: true, has_local_opts: true, mode: SortMode::Byte, reverse: false, ignore_case: false, ignore_blanks_end: false, dictionary: false, ignore_nonprinting: false });
Ok(())
});
}

#[test]
fn key_specifications_parse_bounds_offsets_modifiers_inheritance_and_leading_plus() {
rt::testing::check(|| {
assert_flags_eq(parse_args(&vec![Str::lit("-n"), Str::lit("-k2r")])?.keys[0].flags, KeyFlags { reverse: true, has_local_opts: true, mode: SortMode::Byte, ignore_case: false, ignore_blanks_start: false, ignore_blanks_end: false, dictionary: false, ignore_nonprinting: false });
assert_flags_eq(parse_args(&vec![Str::lit("-f"), Str::lit("-k1,2b")])?.keys[0].flags, KeyFlags { ignore_blanks_end: true, has_local_opts: true, mode: SortMode::Byte, reverse: false, ignore_case: false, ignore_blanks_start: false, dictionary: false, ignore_nonprinting: false });
assert_flags_eq(parse_args(&vec![Str::lit("-n"), Str::lit("-k2")])?.keys[0].flags, KeyFlags { mode: SortMode::Numeric, reverse: false, ignore_case: false, ignore_blanks_start: false, ignore_blanks_end: false, dictionary: false, ignore_nonprinting: false, has_local_opts: false });
let mixed = parse_args(&vec![Str::lit("-f"), Str::lit("-k1"), Str::lit("-k2n"), Str::lit("-k3,4d")])?;
assert_flags_eq(mixed.keys[0].flags, KeyFlags { ignore_case: true, mode: SortMode::Byte, reverse: false, ignore_blanks_start: false, ignore_blanks_end: false, dictionary: false, ignore_nonprinting: false, has_local_opts: false });
assert_flags_eq(mixed.keys[1].flags, KeyFlags { mode: SortMode::Numeric, has_local_opts: true, reverse: false, ignore_case: false, ignore_blanks_start: false, ignore_blanks_end: false, dictionary: false, ignore_nonprinting: false });
assert_flags_eq(mixed.keys[2].flags, KeyFlags { dictionary: true, has_local_opts: true, mode: SortMode::Byte, reverse: false, ignore_case: false, ignore_blanks_start: false, ignore_blanks_end: false, ignore_nonprinting: false });
let k = parse_args(&vec![Str::lit("-k2.3,4.5n")])?.keys[0];
assert_eq!(k.start_field, 2);
assert_eq!(k.start_char, 3);
assert_eq!(k.end_field, 4);
assert_eq!(k.end_char, 5);
assert_flags_eq(k.flags, KeyFlags { mode: SortMode::Numeric, has_local_opts: true, reverse: false, ignore_case: false, ignore_blanks_start: false, ignore_blanks_end: false, dictionary: false, ignore_nonprinting: false });
for (spec, mode) in [(Str::lit("-k1,2M"), SortMode::Month), (Str::lit("-k3V"), SortMode::Version), (Str::lit("-k1g"), SortMode::GeneralNumeric), (Str::lit("-k1h"), SortMode::HumanNumeric)].iter() {
assert!(parse_args(&vec![rt::owned(&spec)])?.keys[0].flags.mode == *mode);
}
assert_flags_eq(parse_args(&vec![Str::lit("-k1dfi")])?.keys[0].flags, KeyFlags { dictionary: true, ignore_case: true, ignore_nonprinting: true, has_local_opts: true, mode: SortMode::Byte, reverse: false, ignore_blanks_start: false, ignore_blanks_end: false });
let plus = parse_args(&vec![Str::lit("-k"), Str::lit(" +2.+1b, +3.0"), Str::lit("--parallel=+2"), Str::lit("-S"), Str::lit("M")])?;
let pk = plus.keys[0];
assert_eq!(pk.start_field, 2);
assert_eq!(pk.start_char, 1);
assert_eq!(pk.end_field, 3);
assert_eq!(pk.end_char, 0);
assert_flags_eq(pk.flags, KeyFlags { ignore_blanks_start: true, has_local_opts: true, mode: SortMode::Byte, reverse: false, ignore_case: false, ignore_blanks_end: false, dictionary: false, ignore_nonprinting: false });
assert_eq!(plus.parallel, 2);
assert_eq!(plus.buffer_size, 1_048_576);
assert!(parse_msg(&vec![Str::lit("-k1.+0")]).starts_with("character offset is zero"));
assert!(parse_msg(&vec![Str::lit("-k1 ,1")]).starts_with("stray character"));
assert_eq!(&*parse_msg(&vec![Str::lit("-k999999999999999999999999")]), "<ok>");
Ok(())
});
}

#[test]
fn field_separator_output_path_double_dash_and_lone_dash_preserve_operand_semantics() {
rt::testing::check(|| {
assert!(parse_args(&vec![Str::lit("-t,")])?.sep == Some(b','));
assert!(parse_args(&vec![Str::lit("-t"), Str::lit("\\0")])?.sep == Some(0));
assert!(parse_args(&vec![Str::lit("--field-separator=:")])?.sep == Some(b':'));
assert!(matches!(parse_args(&Vec::new())?.sep, None));
assert!(parse_args(&vec![Str::lit("-t,"), Str::lit("-t,")])?.sep == Some(b','));
let dd = parse_args(&vec![Str::lit("--"), Str::lit("-n"), Str::lit("--help"), Str::lit("-"), Str::lit("-file")])?;
assert_eq!(dd.files.len() as u64, 4);
let dd_wants: [(u64, &[u8]); 3] = [(0, &b"-n"[..]), (1, &b"--help"[..]), (3, &b"-file"[..])];
for &(i, want) in dd_wants.iter() {
assert!(dd.files[i as usize].eq_bytes(want));
}
assert!(dd.files[2].is_dash());
assert!(!dd.files[3].is_dash());
assert!(matches!(dd.global.mode, SortMode::Byte));
assert!(matches!(dd.action, CliAction::Run));
let dash = parse_args(&vec![Str::lit("-")])?;
assert_eq!(dash.files.len() as u64, 1);
assert!(dash.files[0].is_dash());
let lit = parse_args(&vec![Str::lit("./-"), Str::lit("--"), Str::lit("./-")])?;
assert_eq!(lit.files.len() as u64, 2);
for f in lit.files.iter() {
assert!(f.eq_bytes(b"./-"));
assert!(!f.is_dash());
}
assert!(opt_path_eq(&parse_args(&vec![Str::lit("-o"), Str::lit("out.txt")])?.output_path, "out.txt"));
assert!(opt_path_eq(&parse_args(&vec![Str::lit("--output=long.txt")])?.output_path, "long.txt"));
assert_eq!(&*parse_msg(&vec![Str::lit("-o"), Str::lit("a"), Str::lit("-o"), Str::lit("a")]), "<ok>");
assert_eq!(&*parse_msg(&vec![Str::lit("-o"), Str::lit("a"), Str::lit("-o"), Str::lit("b")]), "multiple output files specified");
Ok(())
});
}

#[test]
fn buffer_size_suffixes_percent_denominator_parallel_and_batch_size_validate_bounds() {
rt::testing::check(|| {
for (arg, want) in BUF_SIZE_CASES.iter() {
assert_eq!(parse_args(&vec![Str::lit("-S"), rt::owned(&arg)])?.buffer_size, *want);
}
assert_eq!(parse_args(&vec![Str::lit("-S"), Str::lit("1K"), Str::lit("-S"), Str::lit("2K")])?.buffer_size, 2048);
assert_eq!(parse_args(&vec![Str::lit("-S"), Str::lit("1%")])?.buffer_size, CLI_PHYS_BYTES / 100);
assert_eq!(parse_args(&vec![Str::lit("-S"), Str::lit("25%")])?.buffer_size, CLI_PHYS_BYTES / 4);
for (arg, want) in BUF_SIZE_ERRS.iter() {
assert_eq!(&*parse_msg(&vec![Str::lit("-S"), rt::owned(&arg)]), AsRef::<str>::as_ref(&want));
}
assert_eq!(parse_args(&vec![Str::lit("-S18446744073709551615b")])?.buffer_size, u64::MAX);
assert!(parse_msg(&vec![Str::lit("-S18446744073709551616b")]).starts_with("invalid suffix"));
assert_eq!(parse_args(&vec![Str::lit("--parallel=4")])?.parallel, 4);
assert_eq!(parse_args(&vec![Str::lit("--parallel"), Str::lit("3")])?.parallel, 3);
assert_eq!(parse_args(&vec![Str::lit("--batch-size=8")])?.batch_size, 8);
Ok(())
});
}

#[test]
fn default_merge_batch_size_caps_at_descriptor_limit_and_fails_below_two() {
rt::testing::check(|| {
for &(rlim, want) in MAX_BATCH_CASES.iter() {
assert_eq!(cli_max_batch(rlim), want);
}
assert_eq!((CliContext { physical: CLI_PHYS_BYTES, max_batch: 1018 }).max_batch, 1018);
assert_eq!(cli_parse_args("hsort", &Vec::new(), 7, CliContext { physical: CLI_PHYS_BYTES, max_batch: 1018 })?.batch_size, 16);
for &(cap, want) in [(16u64, 16u64), (10, 10), (2, 2)].iter() {
assert_eq!(cli_parse_args("hsort", &Vec::new(), 7, CliContext { max_batch: cap, physical: CLI_PHYS_BYTES })?.batch_size, want);
}
let exp_caps: [(Str, u64, u64); 3] = [(Str::lit("--batch-size=4"), 10, 4), (Str::lit("--batch-size=10"), 10, 10), (Str::lit("--batch-size=32"), 1018, 32)];
for (flag, cap, want) in exp_caps.iter() {
assert_eq!(cli_parse_args("hsort", &vec![rt::owned(&flag)], 7, CliContext { max_batch: *cap, physical: CLI_PHYS_BYTES })?.batch_size, *want);
}
let cap_errs: [(Option<Str>, u64, Str); 5] = [(Some(Str::lit("--batch-size=11")), 10, Str::lit("--batch-size argument '11' too large\nhsort: maximum --batch-size argument with current rlimit is 10")), (None, 1, Str::lit("--batch-size argument '2' too large\nhsort: maximum --batch-size argument with current rlimit is 1")), (None, 0, Str::lit("--batch-size argument '2' too large\nhsort: maximum --batch-size argument with current rlimit is 0")), (Some(Str::lit("--batch-size=2")), 1, Str::lit("--batch-size argument '2' too large\nhsort: maximum --batch-size argument with current rlimit is 1")), (Some(Str::lit("--batch-size=1")), 1, Str::lit("invalid --batch-size argument '1'\nhsort: minimum --batch-size argument is '2'"))];
for (flag_opt, cap, want) in cap_errs.iter() {
let argv: Vec<Str> = match flag_opt {
Some(f) => vec![rt::owned(&f)],
None => Vec::new(),
};
assert_eq!(&*parse_msg_ctx(&argv, CliContext { max_batch: *cap, physical: CLI_PHYS_BYTES }), AsRef::<str>::as_ref(&want));
}
assert!(matches!(cli_parse_args("hsort", &vec![Str::lit("--help")], 7, CliContext { max_batch: 0, physical: CLI_PHYS_BYTES })?.action, CliAction::Help));
assert!(matches!(cli_parse_args("hsort", &vec![Str::lit("--version")], 7, CliContext { max_batch: 0, physical: CLI_PHYS_BYTES })?.action, CliAction::Version));
{
let _layer_52 = rt::tasks::deterministic();
let _layer_53 = rt::sys::SystemFs::provide();
let _layer_54 = rt::sys::SystemEnv::provide();

let td = rt::TempDir::with_prefix("bsort-lowfd")?;
let end_50__ = 'defer_50: {
let tmpdir = match make_tmp_sub(&td, "tmp") { Ok(v) => v, Err(e) => break 'defer_50 Err(e.into()) };
let mut args: Vec<Str> = vec![Str::lit("-m"), Str::lit("-n"), Str::lit("-T"), tmpdir.clone()];
let mut want = Str::with_capacity(64);
for i in 1u64..11 {
let path = match td.join(&rt::text(&[&"f", &i])) { Ok(v) => v, Err(e) => break 'defer_50 Err(e.into()) };
match rt::sys::write_text(&path, &rt::text(&[&i, &"\n"])) { Ok(v) => v, Err(e) => break 'defer_50 Err(e.into()) };
args.push(path);
want.push_str(&rt::text(&[&i, &"\n"]));
}
let low_opts = match cli_parse_args("hsort", &args, 7, CliContext { max_batch: cli_max_batch(8), physical: CLI_PHYS_BYTES }) { Ok(v) => v, Err(e) => break 'defer_50 Err(e.into()) };
assert_eq!(low_opts.batch_size, 2);
let (got, n_temps) = match capture_ext(ExtOp::MergeQueue, &low_opts) { Ok(v) => v, Err(e) => break 'defer_50 Err(e.into()) };
assert!(n_temps > 0);
assert!(eq_bytes(&got, &want));
assert_eq!((match rt::sys::fs::list(&tmpdir) { Ok(v) => v, Err(e) => break 'defer_50 Err(e.into()) }).len() as u64, 0);
Ok(())
};
td.close_quiet();
end_50__
}
});
}

#[test]
fn option_tables_keyflags_parity_prefix_resolution_and_invalid_flags_match_gnu_diagnostics() {
rt::testing::check(|| {
assert!(matches!(parse_args(&vec![Str::lit("--num")])?.global.mode, SortMode::Numeric));
assert!(parse_args(&vec![Str::lit("--ignore-l")])?.global.ignore_blanks_start);
assert!(parse_args(&vec![Str::lit("--uniq")])?.unique);
for (a, want) in PARSE_ERRS_1.iter() {
assert_eq!(&*parse_msg(&vec![rt::owned(&a)]), AsRef::<str>::as_ref(&want));
}
for (a, b, want) in PARSE_ERRS_2.iter() {
assert_eq!(&*parse_msg(&vec![rt::owned(&a), rt::owned(&b)]), AsRef::<str>::as_ref(&want));
}
for (a, b, c, want) in PARSE_ERRS_3.iter() {
assert_eq!(&*parse_msg(&vec![rt::owned(&a), rt::owned(&b), rt::owned(&c)]), AsRef::<str>::as_ref(&want));
}
assert!(!help_has_token("--ver"));
assert!(!help_has_token("--sort-"));
for i in 0..CLI_OPTIONS.len() as u64 {
let name = CLI_OPTIONS[i as usize].name;
let opt = CLI_OPTIONS[i as usize].opt;
let word = rt::text(&[&"--", &name]);
if matches!(opt, CliOpt::Reserved) {
assert!((match 'try_59: {
let _ = match cli_long_of(name, &word) { Ok(v) => v, Err(e) => break 'try_59 Err(e) };
Ok(false)
} { Ok(v) => v, Err(SortFault::OptionError(..)) => true, Err(fault) => return Err(fault.into()), }));
assert!(!CLI_HELP_TEXT.contains(&*word));
} else {
assert_eq!(cli_long_of(name, &word)?, i);
assert!(cli_opt_takes_value(opt) == CLI_OPTIONS[i as usize].takes_value);
assert!(help_has_token(&word));
let short = CLI_OPTIONS[i as usize].short;
if short != 0 {
assert!(cli_opt_of_short(short) == Some(opt));
assert!(short < 128);
let sch = rt::text::from_scalar(short as u32);
assert!(help_has_token(&rt::text(&[&"-", &sch])));
}
if let Some(m) = CLI_OPTIONS[i as usize].mode {
assert!(parse_args(&vec![word])?.global.mode == m);
}
}
}
for &c in CLI_KEY_MODS.iter() {
let ch = rt::text::from_scalar(c as u32);
let gf = parse_args(&vec![rt::text(&[&"-", &ch])])?.global;
let is_b = c == b'b';
assert!(!gf.has_local_opts);
assert!(gf.ignore_blanks_start == is_b);
assert!(gf.ignore_blanks_end == is_b);
assert_flags_eq(parse_args(&vec![rt::text(&[&"-k1", &ch])])?.keys[0].flags, KeyFlags { ignore_blanks_start: is_b, ignore_blanks_end: false, has_local_opts: true, ..gf });
assert_flags_eq(parse_args(&vec![rt::text(&[&"-k1,1", &ch])])?.keys[0].flags, KeyFlags { ignore_blanks_start: false, ignore_blanks_end: is_b, has_local_opts: true, ..gf });
if is_b {
assert_flags_eq(parse_args(&vec![Str::lit("-k1b,1b")])?.keys[0].flags, KeyFlags { ignore_blanks_start: true, ignore_blanks_end: true, has_local_opts: true, mode: SortMode::Byte, reverse: false, ignore_case: false, dictionary: false, ignore_nonprinting: false });
}
}
for &flag in ["-RV", "-VR"].iter() {
assert!(matches!(parse_args(&vec![rt::owned(&flag)])?.global.mode, SortMode::Random));
}
assert!(matches!(parse_args(&vec![Str::lit("--sort=version"), Str::lit("-R")])?.global.mode, SortMode::Random));
assert!(matches!(parse_args(&vec![Str::lit("-V"), Str::lit("--sort=random")])?.global.mode, SortMode::Random));
for &flag in ["-k1RV", "-k1VR", "-k1V,1R"].iter() {
assert!(matches!(parse_args(&vec![rt::owned(&flag)])?.keys[0].flags.mode, SortMode::Random));
}
assert!(parse_args(&vec![Str::lit("--sort=numeric")])?.global.mode == parse_args(&vec![Str::lit("-k1n")])?.keys[0].flags.mode);
Ok(())
});
}

// Key extraction, ASCII classifiers, and text filters
#[test]
fn key_extraction_spans_blank_and_separator_fields_offsets_stops_and_out_of_range_bounds() {
rt::testing::check(|| {
let k1 = parse_key("1")?;
assert_span_vals(key_extract(b"alpha\nbeta\n", 0, 5, k1, None), 0, 5);
assert_span_vals(key_extract(b"alpha\nbeta\n", 6, 4, k1, None), 6, 10);
let bv = *b"aa bb cc\n";
for (def, lo, hi, want) in [(Str::lit("2"), 2u64, 8u64, Str::lit(" bb cc")), (Str::lit("1,1"), 0, 2, Str::lit("aa")), (Str::lit("2,2"), 2, 5, Str::lit(" bb")), (Str::lit("2,1"), 2, 2, Str::new())].iter() {
assert_key_span(&bv, 8, def, None, *lo, *hi, want)?;
}
assert_key_span(b"aa   bb cc\n", 10, "2b", None, 5, 10, "bb cc")?;
assert_key_span(b"alpha beta\n", 10, "2.2,2.3", None, 6, 8, "be")?;
assert_key_span(b"aa\n", 2, "9", None, 2, 2, "")?;
let sv = *b"aa:bb:cc\n";
assert_key_span(&sv, 8, "2", Some(b':'), 3, 8, "bb:cc")?;
assert_key_span(&sv, 8, "2,2", Some(b':'), 3, 5, "bb")?;
for &(f, lo, hi) in [(2u64, 3u64, 5u64), (1, 0, 2), (9, 8, 8)].iter() {
assert_span_vals(key_extract_sep_field(&sv, 0, 8, f, b':'), lo, hi);
}
assert_key_span(b"aa bb cc dd", 11, "2,4", None, 2, 11, " bb cc dd")?;
assert_key_span(b"aa bb cc dd", 11, "2.2,1", None, 3, 3, "")?;
let fsv = *b"aa:bb:cc:dd";
for (def, lo, hi, want) in [(Str::lit("2,4"), 3u64, 11u64, Str::lit("bb:cc:dd")), (Str::lit("2.2,2"), 4, 5, Str::lit("b")), (Str::lit("4,2"), 9, 9, Str::new())].iter() {
assert_key_span(&fsv, 11, def, Some(b':'), *lo, *hi, want)?;
}
assert_span_eq(key_extract(&fsv, 0, 11, parse_key("2,2")?, Some(b':')), key_extract_sep_field(&fsv, 0, 11, 2, b':'));
assert!(rdx_plan(&parse_args(&vec![Str::lit("-t:"), Str::lit("-k2,2n")])?, 0).sep_field);
for &spec in ["-k2.2,2n", "-k2,3n", "-k2b,2n"].iter() {
assert!(!rdx_plan(&parse_args(&vec![Str::lit("-t:"), rt::owned(&spec)])?, 0).sep_field);
}
Ok(())
});
}

#[test]
fn key_mask_decoders_and_field_extractors_match_slow_paths_across_short_lines_and_guards() {
rt::testing::check(|| {
assert!(matches!(key_sep_mask_decode(u64::MAX, 5, 1, 0), None));
assert_opt_span(key_sep_mask_decode(10, 0, 2, 0xffff), 10, 10);
assert!(matches!(key_sep_mask_decode(0, 40, 5, 0xffff), None));
let dv = *b"  ab\t  cd   ef!,,,,zzzzzzzzzzzzzzzzzzzzzzzzzzzzzz";
for line_len in 0u64..16 {
for f in 1u64..6 {
assert_span_eq(key_extract_blank_field(&dv, 0, line_len, f, false), key_extract_blank_slow(&dv, 0, line_len, f, false));
assert_span_eq(key_extract_blank_field(&dv, 0, line_len, f, true), key_extract_blank_slow(&dv, 0, line_len, f, true));
}
}
let cv = *b"a,bb,ccc,dddd,eeeee,,,,,,,,,,,,,,,,,,,,,,,,,,,,,,";
for line_len in 0u64..20 {
for f in 1u64..6 {
assert_span_eq(key_extract_sep_field(&cv, 0, line_len, f, b','), key_extract_sep_slow(&cv, 0, line_len, f, b','));
}
}
let oob_b = key_extract_blank_field(&dv, u64::MAX, 10, 1, false);
let oob_s = key_extract_sep_slow(&cv, 1000, 5, 2, b',');
assert_eq!(oob_b.lo, oob_b.hi);
assert_eq!(oob_s.lo, oob_s.hi);
let ks = KeySpec { start_field: 2, start_char: 0, end_field: 2, end_char: 0, flags: KeyFlags { mode: SortMode::Byte, reverse: false, ignore_case: false, ignore_blanks_start: false, ignore_blanks_end: false, dictionary: false, ignore_nonprinting: false, has_local_opts: false } };
assert!(key_simple_blank_field(ks, None));
assert!(!key_simple_blank_field(ks, Some(b',')));
let mv = *b"  abc\t\tdef  ghi\tjkl                                        ";
let mn = mv.len() as u64;
assert_span_vals(key_blank_from_mask(&mv, mn + 5, 1, 1, false, 0), mn + 5, mn + 5);
assert_span_vals(key_blank_from_mask(&mv, 2, mn, 1, true, 0), 2, 2);
assert_span_vals(key_blank_from_mask(&mv, 0, 0, 1, true, 0x1_0000_0000), 0, 0);
let gf = key_blank_from_mask(b"a bc", 0, 4, 2, true, 0x1_ffff_ffff);
assert!(gf.lo <= gf.hi);
assert!(gf.hi <= 4);
let vec32 = U8x32::load(&mv, 0);
let tagged = (vec32.eq(U8x32::splat(b' ')) | vec32.eq(U8x32::splat(b'\t')) | vec32.eq(U8x32::splat(b'\n'))).bitmask() as u64 | 0x1_0000_0000;
for f in 0u64..6 {
assert_span_eq(key_blank_from_mask(&mv, 0, 19, f, false, tagged), key_extract_blank_slow(&mv, 0, 19, f, false));
assert_span_eq(key_blank_from_mask(&mv, 0, 19, f, true, tagged), key_extract_blank_slow(&mv, 0, 19, f, true));
assert_span_eq(key_blank_from_mask(&mv, 0, 40, f, true, tagged), key_extract_blank_slow(&mv, 0, 40, f, true));
}
for &(lo, ln, f, sb, m) in [(u64::MAX, 1u64, 1u64, false, 0u32), (0, 10, 5, false, 0), (0, 40, 1, false, 0), (0, 40, 1, true, 0xffff_ffff)].iter() {
assert!(matches!(key_blank_mask_decode(lo, ln, f, sb, m), None));
}
// Includes "  ab\tcd " (len 8): blanks at bits 0, 1, 4, 7 -> 0x93.
let bm_ok: [(u64, u64, u64, bool, u32, u64, u64); 9] = [(4, 0, 1, false, 0, 4, 4), (2, 5, 1, true, 0x1f, 7, 7), (2, 5, 1, false, 0x1f, 2, 7), (10, 8, 1, false, 0x93, 10, 14), (10, 8, 1, true, 0x93, 12, 14), (10, 8, 2, false, 0x93, 14, 17), (10, 8, 2, true, 0x93, 15, 17), (10, 8, 3, false, 0x93, 17, 18), (10, 8, 3, true, 0x93, 18, 18)];
for &(lo, ln, f, sb, m, wlo, whi) in bm_ok.iter() {
assert_opt_span(key_blank_mask_decode(lo, ln, f, sb, m), wlo, whi);
}
Ok(())
});
}

#[test]
fn ascii_classifiers_filter_luts_and_rdx_fold_u64_match_references_across_all_256_bytes_and_unit_luts_match_pinned_bytes() {
rt::testing::check(|| {
for i in 0u64..256 {
let b = i as u8;
let up_u8 = b.to_ascii_uppercase();
let is_p = b >= b' ' && b <= b'~';
assert!(key_is_space(b) == (b == b' ' || b == b'\t' || b == b'\n' || b == 0x0b || b == 0x0c || b == b'\r'));
assert!(key_is_digit(b) == b.is_ascii_digit());
assert!(key_is_alpha(b) == b.is_ascii_alphabetic());
assert!(key_is_alnum(b) == rt::text::is_ascii_alnum(b));
assert_eq!(key_to_upper(b), up_u8);
assert_eq!(KEY_LUT_DICT[i as usize], if key_is_dict(b) {
b
} else {
0
});
assert_eq!(KEY_LUT_DICT_FOLD[i as usize], if key_is_dict(b) {
up_u8
} else {
0
});
assert_eq!(KEY_LUT_PRINT[i as usize], if is_p {
b
} else {
0
});
assert_eq!(KEY_LUT_PRINT_FOLD[i as usize], if is_p {
up_u8
} else {
0
});
assert_eq!(rdx_fold_u64(i * 0x0101_0101_0101_0101), up_u8 as u64 * 0x0101_0101_0101_0101);
}
assert_eq!(key_build_filter_lut(99)[0], 0);
assert_eq!(rdx_fold_u64(0x6061_7a7b_7f80_faff), 0x6041_5a7b_7f80_faff);
for &w in [0x2020_2020_2020_2020u64, 0x7e7e_7e7e_7e7e_7e7e, 0x4142_4344_4546_4748].iter() {
assert!(key_is_all_print_u64(w));
}
for lane in 0u64..8 {
let sh = lane * 8;
let base: u64 = 0x4141_4141_4141_4141 ^ (0x41u64 << sh);
for &bad in [0x00u64, 0x1f, 0x7f, 0x80, 0xff].iter() {
assert!(!key_is_all_print_u64(base | (bad << sh)));
}
}
let lut = cmp_build_unit_lut(false);
let flt = cmp_build_unit_lut(true);
for &(ch, we, wf) in UNIT_LUT_PINS.iter() {
assert_eq!(lut[ch as u64 as usize], we);
assert_eq!(flt[ch as u64 as usize], wf);
}
Ok(())
});
}

#[test]
fn text_filters_and_fold_match_across_comparison_transform_hash_and_radix_paths() {
rt::testing::check(|| {
let f_np = KeyFlags { ignore_nonprinting: true, mode: SortMode::Byte, reverse: false, ignore_case: false, ignore_blanks_start: false, ignore_blanks_end: false, dictionary: false, has_local_opts: false };
let dfi = KeyFlags { dictionary: true, ignore_nonprinting: true, ignore_case: true, mode: SortMode::Byte, reverse: false, ignore_blanks_start: false, ignore_blanks_end: false, has_local_opts: false };
let text_cases: [(&[u8], &[u8], KeyFlags, Ordering); 6] = [(&b"a-b.c!"[..], &b"abc"[..], KeyFlags { dictionary: true, mode: SortMode::Byte, reverse: false, ignore_case: false, ignore_blanks_start: false, ignore_blanks_end: false, ignore_nonprinting: false, has_local_opts: false }, Ordering::Equal), (&b"a-b.c!"[..], &b"abd"[..], KeyFlags { dictionary: true, mode: SortMode::Byte, reverse: false, ignore_case: false, ignore_blanks_start: false, ignore_blanks_end: false, ignore_nonprinting: false, has_local_opts: false }, Ordering::Less), (&b"aBc"[..], &b"AbC"[..], KeyFlags { ignore_case: true, mode: SortMode::Byte, reverse: false, ignore_blanks_start: false, ignore_blanks_end: false, dictionary: false, ignore_nonprinting: false, has_local_opts: false }, Ordering::Equal), (&b"aBc"[..], &b"ABD"[..], KeyFlags { ignore_case: true, mode: SortMode::Byte, reverse: false, ignore_blanks_start: false, ignore_blanks_end: false, dictionary: false, ignore_nonprinting: false, has_local_opts: false }, Ordering::Less), (&b"a\x01b\x7f"[..], &b"ab"[..], f_np, Ordering::Equal), (&b"A\x01b\x7fc"[..], &b"abc"[..], dfi, Ordering::Equal)];
for &(a, b, f, want) in text_cases.iter() {
assert!(key_cmp_text(a, b, f) == want);
}
let bools: [bool; 2] = [false, true];
let mut scratch = Bytes::with_capacity(64);
let sv = *b"\x00\t\n\x1f !09AmZ[az{~\x7f\x80\xff-prefix!Tail_99~";
let empty: [u8; 0] = [];
for &dict in bools.iter() {
for &nonprint in bools.iter() {
for &fold in bools.iter() {
let flags = KeyFlags { dictionary: dict, ignore_nonprinting: nonprint, ignore_case: fold, mode: SortMode::Byte, reverse: false, ignore_blanks_start: false, ignore_blanks_end: false, has_local_opts: false };
for raw in 0u64..256 {
let one: [u8; 1] = [raw as u8];
let mut buf: [u8; 4] = [0u8; 4];
let gv = cmp_transform_bytes(&one, flags);
let gi = cmp_transform_into(&one, flags, &mut scratch);
let gs = cmp_filter_into(&one, flags, &mut buf);
let gh = cmp_filtered_hash(&one, flags, 42);
let gr = budget_rdx_text(&one, flags, 0);
match scalar_normalize_byte(one[0], flags) {
Some(wb) => {
let wa: [u8; 1] = [wb];
assert!(key_normalize_byte(one[0], flags) == Some(wb));
assert_eq!(gv.len() as u64, 1);
assert_eq!(gi, 1);
assert_eq!(scratch.len() as u64, 1);
assert_eq!(gs, 1);
assert_eq!(gv[0], wb);
assert_eq!((&scratch)[0], wb);
assert_eq!(buf[0], wb);
assert_eq!(gr, (wb as u64) << 56);
assert_eq!(gh, rt::hash::wyhash(&wa, 42));
assert!(matches!(key_cmp_text(&one, &empty, flags), Ordering::Greater));
},
None => {
assert!(matches!(key_normalize_byte(one[0], flags), None));
assert_eq!(gv.len() as u64, 0);
assert_eq!(gi, 0);
assert_eq!(scratch.len() as u64, 0);
assert_eq!(gs, 0);
assert_eq!(gh, rt::hash::wyhash(&empty, 42));
assert_eq!(gr, 0);
assert!(matches!(key_cmp_text(&one, &empty, flags), Ordering::Equal));
},
}
}
let tv_own = cmp_transform_bytes(&sv, flags);
let tv = &tv_own[..];
let _ = cmp_transform_into(&sv, flags, &mut scratch);
assert!(&scratch == tv);
for &skip in [0u64, 8, 16, 24, 64].iter() {
assert_eq!(budget_rdx_text(&sv, flags, skip), if skip < tv.len() as u64 {
rdx_bytes(&tv[skip as usize..tv.len()])
} else {
0
});
}
let mut tiny: [u8; 3] = [0u8; 3];
if tv.len() > 3 {
assert_eq!(cmp_filter_into(&sv, flags, &mut tiny), 4);
}
}
}
}
// GNU precedence: -d overrides -i, so TAB and LF are kept under -dfi.
let dfi_pins: [(u8, Option<u8>); 11] = [(b'\t', Some(b'\t')), (b'\n', Some(b'\n')), (0x00, None), (0x1f, None), (b' ', Some(b' ')), (b'a', Some(b'A')), (b'z', Some(b'Z')), (b'~', None), (0x7f, None), (0x80, None), (0xff, None)];
for &(c, want) in dfi_pins.iter() {
assert!(key_normalize_byte(c, dfi) == want);
}
assert!(matches!(key_normalize_byte(b'\t', f_np), None));
assert!(matches!(key_normalize_byte(b'\n', f_np), None));
assert!(key_normalize_byte(b'~', f_np) == Some(b'~'));
let nl_data = *b"  !b-Z0\x7f\n\ta_z9\x80\n\x00Alpha\xff\n\x1falpha~\nsamePREFIX-0001-b\nsamePREFIX_0001!A\n   \n\t!\nZebra~\nzebra\x00\n";
let z_data = *b"a\nb\x00a b\x00A\tB\x00ab\x00a!b\x00";
let mut opts = parse_args(&Vec::new())?;
{
let _layer_90 = rt::tasks::deterministic();

for &dict in bools.iter() {
for &nonprint in bools.iter() {
for &fold in bools.iter() {
for &blanks in bools.iter() {
opts.zero_terminated = false;
opts.global = KeyFlags { dictionary: dict, ignore_nonprinting: nonprint, ignore_case: fold, ignore_blanks_start: blanks, mode: SortMode::Byte, reverse: false, ignore_blanks_end: false, has_local_opts: false };
assert_radix_eq_cmp(&nl_data, &opts);
opts.global.reverse = true;
assert_radix_eq_cmp(&nl_data, &opts);
opts.global.reverse = false;
opts.zero_terminated = true;
assert_radix_eq_cmp(&z_data, &opts);
}
}
}
}
Ok(())
}
});
}

#[test]
fn filtered_short_random_and_version_keys_compare_and_pack_with_zero_heap_allocations_and_long_key_fallback_matches() {
rt::testing::check(|| {
let folded = KeyFlags { dictionary: true, ignore_case: true, mode: SortMode::Byte, reverse: false, ignore_blanks_start: false, ignore_blanks_end: false, ignore_nonprinting: false, has_local_opts: false };
let versioned = KeyFlags { mode: SortMode::Version, ..folded };
let raw = *b"Alpha-beta 01! Gamma.007.tar.gz lower UPPER\tZeta-omega_1234567890! @#$%^&*() []{}";
let other = *b"alpha-beta 01! GAMMA.008.tar.gz LOWER upper\tEta-omega_1234567890! @#$%^&*() []{}";
let rf = cmp_transform_bytes(&raw, folded);
let of = cmp_transform_bytes(&other, folded);
assert_eq!(budget_filtered_hash(&raw, folded, 99), rt::hash::wyhash(&rf, 99));
assert_eq!(budget_rdx_random(&raw, KeyFlags { mode: SortMode::Random, ..folded }, 99), rt::hash::wyhash(&rf, 99));
assert!(cmp_random_filtered(&raw, &other, folded, 99) == cmp_random(&rf, &of, 99));
let rp = cmp_transform_bytes(&raw, KeyFlags { ignore_nonprinting: true, ignore_case: true, mode: SortMode::Byte, reverse: false, ignore_blanks_start: false, ignore_blanks_end: false, dictionary: false, has_local_opts: false });
assert_eq!(budget_filtered_hash(&raw, KeyFlags { ignore_nonprinting: true, ignore_case: true, mode: SortMode::Byte, reverse: false, ignore_blanks_start: false, ignore_blanks_end: false, dictionary: false, has_local_opts: false }, 7), rt::hash::wyhash(&rp, 7));
let va = *b"File-1.2.tar.gz";
let vb = *b"file-1.10.TAR.GZ";
let vaf = cmp_transform_bytes(&va, folded);
let vbf = cmp_transform_bytes(&vb, folded);
assert!(budget_version_filtered(&va, &vb, versioned) == cmp_version(&vaf, &vbf));
let mut scratch = Bytes::with_capacity(256);
assert_eq!(budget_rdx_version(&va, versioned, &mut scratch), rdx_version(&vaf, 0));
assert_eq!(budget_rdx_version(&vb, versioned, &mut scratch), rdx_version(&vbf, 0));
let mut la = bytes_from_str(&rt::text::repeat("alpha-1.2.", 20));
let mut lb = bytes_from_str(&rt::text::repeat("ALPHA-1.2.", 20));
rt::push_byte(&mut la, b'a');
rt::push_byte(&mut lb, b'b');
let laf = cmp_transform_bytes(&la, folded);
let lbf = cmp_transform_bytes(&lb, folded);
assert!(laf.len() > 128);
assert!(lbf.len() > 128);
let lcmp = cmp_version_filtered(&la, &lb, versioned);
assert!(matches!(lcmp, Ordering::Less));
assert!(lcmp == cmp_version(&laf, &lbf));
Ok(())
});
}

// Comparators and 80-bit general numbers
#[test]
fn comparators_order_bytes_folds_numbers_general_floats_human_units_versions_and_months() {
rt::testing::check(|| {
for (kind, a, b, want) in CMP_ORDER_CASES.iter() {
assert!(cmp_pair(*kind, a, b) == *want);
}
let big = "12345678901234567890123456789012345678901234567890";
let bigger = "12345678901234567890123456789012345678901234567891";
let shorter = "9999999999999999999999999999999999999999999999999";
assert!(matches!(cmp_pair(CmpKind::Num, big, bigger), Ordering::Less));
assert!(matches!(cmp_pair(CmpKind::Num, bigger, big), Ordering::Greater));
assert!(matches!(cmp_pair(CmpKind::Num, shorter, big), Ordering::Less));
assert!(matches!(cmp_pair(CmpKind::Num, big, big), Ordering::Equal));
assert!(matches!(cmp_numeric(b"12345678901234567890123456789012345678901.0000000001", b"12345678901234567890123456789012345678901.0000000002"), Ordering::Less));
assert!(matches!(cmp_numeric(b"-12345678901234567890123456789012345678901.0000000001", b"12345678901234567890123456789012345678901.0000000001"), Ordering::Less));
// Standalone short (< 16 / < 32) and SIMD-boundary checks for plain and folded byte comparison.
let mut xbuf: Vec<u8> = Vec::with_capacity(48);
let mut ybuf: Vec<u8> = Vec::with_capacity(48);
for &ln in FOLD_EDGE_LENS.iter() {
xbuf.clear();
ybuf.clear();
for j in 0..ln {
xbuf.push((b'a' as u64 + (j % 26)) as u8);
ybuf.push((b'A' as u64 + (j % 26)) as u8);
}
assert!(matches!(cmp_bytes_fold_fast(&xbuf, &ybuf), Ordering::Equal));
assert!(matches!(cmp_bytes_fast(&xbuf, &xbuf), Ordering::Equal));
if ln > 0 {
xbuf[(ln - 1) as usize] = b'a';
ybuf[(ln - 1) as usize] = b'B';
assert!(matches!(cmp_bytes_fold_fast(&xbuf, &ybuf), Ordering::Less));
assert!(matches!(cmp_bytes_fold_fast(&ybuf, &xbuf), Ordering::Greater));
for j in 0..(ln - 1) {
ybuf[j as usize] = xbuf[j as usize];
}
ybuf[(ln - 1) as usize] = b'b';
assert!(matches!(cmp_bytes_fast(&xbuf, &ybuf), Ordering::Less));
assert!(matches!(cmp_bytes_fast(&ybuf, &xbuf), Ordering::Greater));
}
}
assert!(matches!(cmp_bytes_fold_fast(&[b'a', 0x7b, 0x80, 0xff], &[0x60, 0x7b, 0x80, 0xff]), Ordering::Less));
Ok(())
});
}

#[test]
fn random_comparison_is_seed_stable_antisymmetric_and_equal_on_identical_keys() {
rt::testing::check(|| {
assert!(matches!(cmp_random(b"alpha", b"alpha", 11), Ordering::Equal));
let ab = cmp_random(b"alpha", b"beta", 11);
assert!(ab == cmp_random(b"beta", b"alpha", 11).reverse());
assert!(ab == cmp_random(b"alpha", b"beta", 11));
assert!(!matches!(ab, Ordering::Equal));
Ok(())
});
}

#[test]
fn gen_eisel_lemire_and_gen_decimal_match_gen_decimal_slow_across_80_bit_boundaries() {
rt::testing::check(|| {
assert!(matches!(gen_eisel_lemire(false, 0, 0), None));
assert!(matches!(gen_eisel_lemire(true, 1, -326), None));
assert!(matches!(gen_eisel_lemire(false, 1, 326), None));
let empty: [u8; 0] = [];
assert_eq!(gen_decimal_slow(&empty, 0, false).hi, 0);
assert_eq!(gen_decimal_slow(b"1.5", 99, false).hi, 0);
for &(st, neg) in [(0u64, false), (1, false), (u64::MAX, true)].iter() {
let gd = gen_decimal(&empty, st, neg);
assert_gen_eq(gd, gen_decimal_slow(&empty, st, neg));
assert_eq!(gd.hi, 0);
}
for &st in [3u64, 4].iter() {
let gd = gen_decimal(b"123", st, false);
assert_gen_eq(gd, gen_decimal_slow(b"123", st, false));
assert_eq!(gd.hi, 0);
}
let gdp = gen_decimal(b"x42.5", 1, false);
assert_gen_eq(gdp, gen_decimal_slow(b"x42.5", 1, false));
assert!(gdp.hi != 0);
let mut b = Bytes::with_capacity(64);
let mut hits: u64 = 0;
for e in -325i64..326 {
if let Some(gf) = gen_eisel_lemire(false, 123_456_789_012_345, e) {
hits += 1;
set_str("123456789012345e", &mut b);
if e < 0 {
rt::push_byte(&mut b, b'-');
}
rt::bytes::bytes_::push_u64(&mut b, (if e < 0 {
0 - e
} else {
e
}) as u64);
assert_gen_eq(gf, gen_decimal_slow(&b, 0, false));
match gen_eisel_lemire(true, 123_456_789_012_345, e) {
Some(gn) => assert_gen_eq(gn, gen_decimal_slow(&b, 0, true)),
None => {
assert!(false, "{}", "expected matching negative Eisel-Lemire result");
break;
},
}
}
}
assert!(hits > 0);
for text in GEN_DEC_CASES.iter().copied() {
set_str(text, &mut b);
assert_gen_eq(cmp_general_key(&b), gen_decimal_slow(&b, 0, false));
}
Ok(())
});
}

// Radix key packing, indexing, and sorting kernels
#[test]
fn radix_sort_handles_whole_line_modes_numeric_values_multi_key_ties_and_blank_ignored_random() {
rt::testing::check(|| {
{
let _layer_101 = rt::tasks::deterministic();

assert_radix_str("b\na\nc\n", &Vec::new(), "a\nb\nc\n")?;
assert_radix_str("b\na\nb\na\nc\n", &Vec::new(), "a\na\nb\nb\nc\n")?;
for (flag, text, want) in RADIX_1FLAG_CASES.iter() {
assert_radix_str(text, &vec![rt::owned(&flag)], want)?;
}
assert_radix_str("B\na\nA\nb\n", &vec![Str::lit("-f"), Str::lit("-s")], "a\nA\nB\nb\n")?;
assert_radix_str("x:2:z\ny:1:z\nx:1:z\n", &vec![Str::lit("-t:"), Str::lit("-k2,2")], "x:1:z\ny:1:z\nx:2:z\n")?;
// First 8 bytes of field 1 tie (field 2 would put B first); fifth fractional digit sits past the packed word.
let text = rt::text::repeat("abcdefghB:9:z\nabcdefghA:1:y\nabcdefghA:2:x\nabcdefghA:02:w\n", RDX_LEAF + 1);
assert_radix_str(&text, &vec![Str::lit("-u"), Str::lit("-t:"), Str::lit("-k1,1"), Str::lit("-k2,2nr")], "abcdefghA:2:x\nabcdefghA:1:y\nabcdefghB:9:z\n")?;
let nums = rt::text::repeat("1.00002:0\n1.00001:9\n", RDX_LEAF + 1);
assert_radix_str(&nums, &vec![Str::lit("-u"), Str::lit("-t:"), Str::lit("-k1,1n"), Str::lit("-k2,2n")], "1.00001:9\n1.00002:0\n")?;
let ro = parse_args(&vec![Str::lit("-b"), Str::lit("-R")])?;
let out = radix_raw(b"  x\nb\nx\n\tx\n  b\n", &ro);
let ov = &out[..];
let mut prev_lo: u64 = 0;
let mut prev_hi = rt::bytes::find_byte(ov, 0, ov.len() as u64, b'\n');
let mut at = prev_hi + 1;
let mut count: u64 = 1;
while at < ov.len() as u64 {
let end = rt::bytes::find_byte(ov, at, ov.len() as u64, b'\n');
assert!(!matches!(cmp_slices_full(&ov[prev_lo as usize..prev_hi as usize], &ov[at as usize..end as usize], &ro), Ordering::Greater));
prev_lo = at;
prev_hi = end;
at = end + 1;
count += 1;
}
assert_eq!(count, 5);
Ok(())
}
});
}

#[test]
fn radix_byte_lut_numeric_and_swar_key_packers_enforce_guards_and_match_exact_parity() {
rt::testing::check(|| {
for s in NUM_EXACT_CASES.iter().copied() {
let k = num_key_of(s, NumPath::Exact);
assert_eq!((k & 1), 0);
assert_eq!(num_key_of(s, NumPath::Fast), k);
}
for (a, b) in [(Str::lit("0"), Str::lit("-0.000000")), (Str::lit("1"), Str::lit("01.000000")), (Str::lit("42"), Str::lit("42abc")), (Str::lit("42"), Str::lit("  42"))].iter() {
assert_eq!(num_key_of(a, NumPath::Exact), num_key_of(b, NumPath::Exact));
}
for i in 1..NUM_ORDERED_CASES.len() as u64 {
assert!(num_key_of(NUM_ORDERED_CASES[(i - 1) as usize], NumPath::Exact) < num_key_of(NUM_ORDERED_CASES[i as usize], NumPath::Exact));
}
for &s in ["0.00001", "-0.00001", "100000000000000"].iter() {
assert_eq!((num_key_of(s, NumPath::Exact) & 1), 1);
}
for &s in ["-", "", "12.34"].iter() {
assert_eq!(num_key_of(s, NumPath::Fast), num_key_of(s, NumPath::Exact));
}
let mut huge = Bytes::with_capacity(16_410);
huge.resize(huge.len() + 16_405, b'9');
let kh = rdx_number(&huge);
assert_eq!((kh & 1), 1);
assert_eq!(kh, u64::MAX);
let raw = *b"ab\x00defghijklmnop";
for lo in 0u64..18 {
for ln in 0u64..12 {
assert_eq!(rdx_bytes_in(&raw, lo, ln), rdx_bytes_tail(&raw, lo, ln));
}
}
assert_eq!(rdx_bytes_in(&raw, u64::MAX, 4), 0);
assert_eq!(rdx_bytes_tail(&raw, u64::MAX, u64::MAX), 0);
assert_eq!(rdx_bytes_in(&raw, 12, u64::MAX), rdx_bytes_tail(&raw, 12, 4));
let short_lut: [u8; 10] = [0u8; 10];
let sample = *b"!a B\x009";
assert_eq!(rdx_text_lut_0(&sample, &short_lut), 0);
assert_eq!(rdx_text_lut(&sample, 1, &short_lut), 0);
assert_eq!(rdx_text_lut(&sample, u64::MAX, &KEY_LUT_DICT), 0);
assert_eq!(rdx_text_lut(&sample, u64::MAX - 4, &KEY_LUT_DICT), 0);
assert_eq!(rdx_text_lut_0(&sample, &KEY_LUT_DICT_FOLD), 0x4120_4239_0000_0000);
assert_eq!(rdx_text_lut(&sample, 2, &KEY_LUT_DICT_FOLD), 0x4239_0000_0000_0000);
let mut buf = Bytes::with_capacity(64);
for s in NUM_FAST_CASES.iter().copied() {
set_str(s, &mut buf);
assert_eq!(rdx_number_fast(&buf), rdx_number(&buf));
}
assert_eq!(rdx_number_fast(b"123\xfa5678"), rdx_number(b"123\xfa5678"));
assert_eq!(rdx_number_fast(b"12\x0045678"), rdx_number(b"12\x0045678"));
let p8_cases: [(u64, u64, u64); 10] = [(0x3132_3334_3536_3738, 0, u64::MAX), (0x3132_3334_3536_3738, 9, u64::MAX), (0x3132_3334_3536_3738, u64::MAX, u64::MAX), (0xffff_ffff_ffff_ff30, 1, 0), (0xffff_ffff_ffff_ff39, 1, 9), (0x2f, 1, u64::MAX), (0x3a, 1, u64::MAX), (0x3837_3635_3433_3231, 8, 12_345_678), (0x3837_3635_3433_3231, 4, 1234), (0x3837_3635_3433_3231, 7, 1_234_567)];
for &(word, cnt, want) in p8_cases.iter() {
assert_eq!(rdx_parse_u64_1to8(word, cnt), want);
}
let d = *b"1234567,-987654321012,0,-0,42.5,42.50000,42.50001,-736880.245447,22973.7272,12abc,                ";
let dn = d.len() as u64;
for &(lo, hi) in [(5u64, 3u64), (0, dn + 1), (u64::MAX, u64::MAX), (0, 0)].iter() {
assert_eq!(rdx_number_fast_at(&d, lo, hi), RDX_SIGN);
}
assert_eq!(rdx_number_dec_at(&d, 5, 3, false, 0), RDX_SIGN);
assert_eq!(rdx_number_dec_at(&d, 0, dn + 1, true, 0), RDX_SIGN);
assert_eq!(rdx_number_dec_at(&d, 7, 8, true, 0), rdx_number(&d[7..8]));
assert_eq!(rdx_number_fast_at(b"-12", 0, 3), rdx_number(b"-12"));
assert_eq!(rdx_number_dec_at(b"-12", 0, 3, true, 0), RDX_SIGN);
let mut pos: u64 = 0;
let mut checked: u64 = 0;
while pos < dn {
let end = rt::bytes::find_byte(&d, pos, dn, b',');
let want = rdx_number(&d[pos as usize..end as usize]);
assert_eq!(rdx_number_fast_at(&d, pos, end), want);
assert_eq!(rdx_number_fast(&d[pos as usize..end as usize]), want);
checked += 1;
pos = end + 1;
}
assert!(checked >= 10);
Ok(())
});
}

#[test]
fn radix_human_month_and_version_key_packers_match_slow_paths_and_tie_ordering() {
rt::testing::check(|| {
let mut buf = Bytes::with_capacity(96);
for s in HUMAN_KEY_INPUTS.iter().copied() {
set_str(s, &mut buf);
let v = &buf[..];
assert_eq!(rdx_human_key(v, false), rdx_human_key_slow(v, false));
assert_eq!(rdx_human_key(v, true), rdx_human_key_slow(v, true));
}
let km1 = rdx_human_key(b"1.5M", false);
let km3 = rdx_human_key(b"1.50001M", false);
assert_eq!((km1 & 1), 0);
assert_eq!((km3 & 1), 1);
assert_eq!(rdx_human_key(b"1.5000M", false), km1);
assert_eq!(rdx_human_key(b"1.5m", true), rdx_human_key(b"1.5M", true));
assert!(km1 < km3);
assert!(rdx_human_key(b"1.5m", false) < km1);
for &(top3, want) in MONTH_TOP3_CASES.iter() {
assert_eq!(rdx_month_from_top3(top3), want);
}
let mut mbuf = Bytes::new();
for i in 0u64..10 {
rt::push_bytes(&mut mbuf, "Mar 10\njan 02\n  FEB 01\nDec 99\n".as_bytes());
if i == 0 {
rt::push_bytes(&mut mbuf, "Jan 01\n\nzzz\n".as_bytes());
}
}
let md = &mbuf[..];
let edge_hi = u32::MAX as u64 + 1;
for &(lo, hi) in [(10u64, 5u64), (0, md.len() as u64 + 1), (0, edge_hi)].iter() {
assert_eq!(rdx_index_month_tie(md, lo, hi, b'\n', 0, 0).rows.len() as u64, 0);
}
let mst = rdx_index_month_tie(md, 0, md.len() as u64, b'\n', 0, 64);
assert_eq!(mst.rows.len() as u64, 43);
assert!(!mst.has_nul);
let m_pairs: [(u64, u64); 7] = [(5, 0), (6, 0), (4, 1), (1, 1), (2, 2), (0, 3), (3, 12)];
let mut prev_m: u64 = 0;
for i in 0..m_pairs.len() as u64 {
let cur = mst.rows[m_pairs[i as usize].0 as usize].key;
assert_eq!((cur >> 60), m_pairs[i as usize].1);
if i > 0 {
assert!(prev_m < cur);
}
prev_m = cur;
}
let mt = *b"\tJan 0| Jan 0|JAN 0|JAn 0|JaN 0|Jan 0|jAN 0|jAn 0|jaN 0|jan 0|Jan 123456|Jan 123457|Jan|Feb 0|";
assert_eq!(rdx_pack_month_tie(&mt, u64::MAX, 12, 1, 0x4a61_6e20_0000_0000), ((1u64 << 60) | 0x0800_0000_0000_0000 | (3u64 << 56)));
assert_eq!(rdx_pack_month_tie(&mt, 0, 0, 0, 0), 0);
let mt_chain: [(u64, u64, u64); 11] = [(0, 6, 1), (7, 6, 1), (14, 5, 1), (20, 5, 1), (26, 5, 1), (32, 5, 1), (62, 10, 1), (73, 10, 1), (38, 5, 1), (56, 5, 1), (88, 5, 2)];
let mut prev_mt: u64 = 0;
let mut k_jan: u64 = 0;
for i in 0..mt_chain.len() as u64 {
let (off, ln, mon) = mt_chain[i as usize];
let cur = rdx_pack_month_tie(&mt, off, ln, mon, rdx_bytes_in(&mt, off, ln));
if i > 0 {
assert!(prev_mt < cur);
}
if off == 32 {
k_jan = cur;
}
prev_mt = cur;
}
assert!(rdx_pack_month_tie(&mt, 84, 3, 1, rdx_bytes_in(&mt, 84, 3)) < k_jan);
for &s in ["a.b.c", "a.b-1.c", "a.1.b", "..tar", ".a", "a..b", "pkg-1.2.3.tar.gz", ""].iter() {
set_str(s, &mut buf);
let (k0, m0) = rdx_version_ext(&buf, 0);
assert_eq!(k0, rdx_version(&buf, 0));
if s == "a.b.c" || s == "..tar" || s == "" {
assert!(!m0);
}
}
let hi_v = *b"abcdefg\xff";
assert!(rdx_version_ext(&hi_v, 0).1);
let (k8, m8) = rdx_version_ext(&hi_v, 8);
assert_eq!((k8 >> 56), 0xff);
assert!(!m8);
let vlut = rdx_build_ver_code();
for &(ch, want) in VER_CODE_PINS.iter() {
assert_eq!(vlut[ch as u64 as usize], want);
}
for s in VERSION_0_CASES.iter().copied() {
set_str(s, &mut buf);
assert_eq!(rdx_version_0(&buf), rdx_version_ext(&buf, 0).0);
}
let hi_b = *b"abcdefg\xff\x80z";
assert_eq!(rdx_version_0(&hi_b), rdx_version_ext(&hi_b, 0).0);
let (ov_k, ov_m) = rdx_version_ext(&hi_b, u64::MAX);
assert_eq!(ov_k, 0x0606_0606_0606_0606);
assert!(!ov_m);
for s in VERSION_ANCHOR_CASES.iter().copied() {
set_str(s, &mut buf);
let sv = &buf[..];
for skip in 0u64..20 {
let (ai, ap) = rdx_version_anchor(sv, skip);
assert!(ai <= sv.len() as u64);
assert!(ap <= skip);
if !sv.is_empty() && sv[0] == b'.' {
assert_eq!(ai, 0);
assert_eq!(ap, 0);
}
let want = rdx_version_ext(sv, skip);
let got = rdx_version_ext_from(sv, skip, ai, ap);
assert_eq!(got.0, want.0);
assert!(got.1 == want.1);
}
let w8 = rdx_version_ext(sv, 8).0;
for &(ai, ap) in [(0u64, 0u64), (sv.len() as u64 + 5, 0), (1, 99)].iter() {
assert_eq!(rdx_version_ext_from(sv, 8, ai, ap).0, w8);
}
let _ = rdx_version_ext_from(sv, u64::MAX, 1, 0);
}
let ev = *b"abcdefgh01234567abcdefgh01234567";
for ln in 0u64..17 {
assert!(rdx_eq_anchor(&ev, 0, 16, ln));
}
for &(a, b, ln) in [(0u64, 1u64, 1u64), (0, 1, 4), (0, 1, 7), (0, 1, 8), (0, 0, 99), (99, 0, 1), (10, 0, u64::MAX)].iter() {
assert!(!rdx_eq_anchor(&ev, a, b, ln));
}
Ok(())
});
}

#[test]
fn radix_indexers_enforce_bounds_guards_clamp_hints_track_nuls_and_match_lut_parity() {
rt::testing::check(|| {
assert_empty_stripe(&rdx_empty());
assert_eq!(rdx_empty_stripes(0).len() as u64, 0);
let four = rdx_empty_stripes(4);
assert_eq!(four.len() as u64, 4);
for st in four.iter() {
assert_empty_stripe(st);
}
{
let _layer_129 = rt::tasks::deterministic();

let mut nbuf = Bytes::new();
rt::push_bytes(&mut nbuf, b"1234567\x00,b\n1234567,a\n12345678\x00,b\n12345678,a\n");
for _ in 0u64..6 {
rt::push_bytes(&mut nbuf, "grp0001,clean_padding_line_012345\n".as_bytes());
}
rt::push_bytes(&mut nbuf, b"a\x00\na\n");
let nd = &nbuf[..];
let cp = rdx_primary(&parse_args(&vec![Str::lit("-t,"), Str::lit("-k1,1")])?);
assert!(rdx_index(nd, 0, nd.len() as u64, b'\n', cp).has_nul);
let clean = *b"grp0001,clean_padding_line_012345\ngrp0002,other\n";
assert!(!rdx_index(&clean, 0, clean.len() as u64, b'\n', cp).has_nul);
assert!(!rdx_index(nd, 0, nd.len() as u64, 0, rdx_primary(&parse_args(&vec![Str::lit("-z")])?)).has_nul);
}
let hd = *b"  b 2\n  a 1\n";
let hn = hd.len() as u64;
let small_lut: [u8; 8] = [0u8; 8];
let z_lut: [u8; 256] = [0u8; 256];
let edge_hi = u32::MAX as u64 + 1;
let over_lo: u64 = 1u64 << 32;
assert_eq!(rdx_index_fold(&hd, 3, 3, b'\n', 0, u64::MAX).rows.len() as u64, 0);
assert_eq!(rdx_index_lut(&hd, 0, 10, b'\n', 0, 4, &small_lut).rows.len() as u64, 0);
for &(lo, hi, h, want) in [(0u64, hn, u64::MAX, 2u64), (10, 5, 4, 0), (over_lo, over_lo + 2, 4, 0), (0, edge_hi, 4, 0)].iter() {
let s_bl = rdx_index_blank_lead(&hd, lo, hi, b'\n', 0, false, h);
let s_f = rdx_index_fold(&hd, lo, hi, b'\n', 0, h);
let s_v = rdx_index_version(&hd, lo, hi, b'\n', 0, h);
let s_n = rdx_index_num(&hd, lo, hi, b'\n', 0, h);
let s_l = rdx_index_lut(&hd, lo, hi, b'\n', 0, h, if want == 0 {
&z_lut[..]
} else {
&KEY_LUT_DICT[..]
});
let s_bb = rdx_index_blank_byte(&hd, lo, hi, b'\n', 2, false, 0, h);
if want == 0 {
assert_empty_stripe(&s_bl);
assert_empty_stripe(&s_f);
assert_empty_stripe(&s_v);
assert_empty_stripe(&s_n);
assert_empty_stripe(&s_l);
assert_empty_stripe(&s_bb);
} else {
assert_eq!(s_bl.rows.len() as u64, want);
assert_eq!(s_f.rows.len() as u64, want);
assert_eq!(s_v.rows.len() as u64, want);
assert_eq!(s_n.rows.len() as u64, want);
assert_eq!(s_l.rows.len() as u64, want);
assert_eq!(s_bb.rows.len() as u64, want);
}
}
let mut tb = Bytes::with_capacity(80);
for total_len in 70u64..76 {
tb.clear();
while tb.len() as u64 + 4 <= total_len {
rt::push_bytes(&mut tb, "a,b\n".as_bytes());
}
while (tb.len() as u64) < total_len {
rt::push_byte(&mut tb, b'x');
}
let tv = &tb[..];
let sp0 = rdx_index_plain(tv, 0, tv.len() as u64, b'\n', 0, 0);
assert_eq!(sp0.rows.len() as u64, rdx_index_sep_byte(tv, 0, tv.len() as u64, b'\n', 2, b',', 0, 0).rows.len() as u64);
assert!(sp0.rows.len() >= 17);
for &r in sp0.rows.iter() {
assert_eq!(r.key, rdx_bytes_in(tv, r.off as u64, r.len as u64));
}
}
let stage: [LineRec; 3] = [line_rec(1, 0, 1), line_rec(2, 2, 1), line_rec(3, 4, 1)];
let mut rows: Vec<LineRec> = Vec::new();
let f0 = rdx_index_flush(&mut rows, &stage, 0, 0, 0);
assert_eq!(f0, 0);
let f1 = rdx_index_flush(&mut rows, &stage, 99, 0, 100);
assert_eq!(f1, 0);
let f2 = rdx_index_flush(&mut rows, &stage, 2, 0, u64::MAX);
assert_eq!(f2, 2);
assert_eq!(rows.len() as u64, 2);
assert_eq!(rows[0].key, 1);
assert_eq!(rows[1].key, 2);
let f3 = rdx_index_flush(&mut rows, &stage, 1, 99, 1000);
assert_eq!(f3, 3);
assert_eq!(rows.len() as u64, 3);
rdx_push_batch_slow(&mut rows, &stage, 999);
assert_eq!(rows[2].key, 1);
assert_eq!(rows.len() as u64, 6);
let d = *b"hello,12,z\nabcdefghij,99,a\n";
let dn = d.len() as u64;
for &(lo, hi, h, want) in [(5u64, 2u64, 4u64, 0u64), (0, dn + 1, 4, 0), (0, edge_hi, 4, 0), (0, dn, u64::MAX, 2), (0, dn, 0, 2)].iter() {
assert_eq!(rdx_index_plain(&d, lo, hi, b'\n', 0, h).rows.len() as u64, want);
assert_eq!(rdx_index_sep_byte(&d, lo, hi, b'\n', 1, b',', 0, h).rows.len() as u64, want);
assert_eq!(rdx_index_sep_num(&d, lo, hi, b'\n', 2, b',', 0, h).rows.len() as u64, want);
assert_eq!(rdx_index_print(&d, lo, hi, b'\n', 0, want == 2, h).rows.len() as u64, want);
assert_eq!(rdx_index_general(&d, lo, hi, b'\n', 0, h).rows.len() as u64, want);
assert_eq!(rdx_index_human(&d, lo, hi, b'\n', 0, want == 2, h).rows.len() as u64, want);
assert_eq!(rdx_index_month(&d, lo, hi, b'\n', 0, h).rows.len() as u64, want);
}
let mut big = Bytes::with_capacity(300);
let mut zbig = Bytes::with_capacity(300);
for _ in 0u64..150 {
rt::push_bytes(&mut big, "a\n".as_bytes());
rt::push_bytes(&mut zbig, b"a\x00");
}
assert_eq!(rdx_index_plain(&big, 0, big.len() as u64, b'\n', 0, 0).rows.len() as u64, 150);
assert!(!rdx_index_plain(&big, 0, big.len() as u64, b'\n', 0, 150).has_nul);
let zs = rdx_index_plain(&zbig, 0, zbig.len() as u64, 0, 0, 150);
assert_eq!(zs.rows.len() as u64, 150);
assert!(!zs.has_nul);
let dd = *b"a!@#b$%^c\n........................................Alpha99\n  \tZebra-123\nplain8bytes\n!@#$%^&*()\n\ntail-short\n";
let ddn = dd.len() as u64;
for &(lo, hi) in [(9u64, 2u64), (0, ddn + 1), (0, edge_hi)].iter() {
assert_eq!(rdx_index_dict(&dd, lo, hi, b'\n', 0, hi == ddn + 1, 0).rows.len() as u64, 0);
}
let da = rdx_index_dict(&dd, 0, ddn, b'\n', 0, false, 16);
let db = rdx_index_lut(&dd, 0, ddn, b'\n', 0, 16, &KEY_LUT_DICT);
assert_eq!(da.min, db.min);
assert_eq!(da.max, db.max);
assert_recs_eq(&da.rows, &db.rows);
let daf = rdx_index_dict(&dd, 0, ddn, b'\n', u64::MAX, true, 16);
let dbf = rdx_index_lut(&dd, 0, ddn, b'\n', u64::MAX, 16, &KEY_LUT_DICT_FOLD);
assert_eq!(daf.min, dbf.min);
assert_eq!(daf.max, dbf.max);
assert_recs_eq(&daf.rows, &dbf.rows);
let pad = "padding_line_for_simd_window_12345678901234567890123456789012345678901234567890\n";
let mut sb = bytes_from_str(",empty_first\nabc,rest\n1234567,8\n12345678,9\n1234567890,z\n\nshort_no_sep\nabcd\nx,y\n");
rt::push_bytes(&mut sb, pad.as_bytes());
let s1_st = rdx_index_sep_byte(&sb, 0, sb.len() as u64, b'\n', 1, b',', 0, 16);
assert_eq!(s1_st.rows.len() as u64, 10);
assert!(!s1_st.has_nul);
for &(idx, want) in [(0u64, 0u64), (1, 0x6162_6300_0000_0000), (2, 0x3132_3334_3536_3700), (3, 0x3132_3334_3536_3738), (4, 0x3132_3334_3536_3738), (5, 0), (7, 0x6162_6364_0000_0000)].iter() {
assert_eq!(s1_st.rows[idx as usize].key, want);
}
// (sep ^ 1) bytes immediately before sep must not trigger false Mycroft borrows.
let mut cb = bytes_from_str("-,a\na-,b\na--,b\na!,c\na,d\na------,z\na-------,z\n");
rt::push_bytes(&mut cb, pad.as_bytes());
let cs = rdx_index_sep_byte(&cb, 0, cb.len() as u64, b'\n', 1, b',', 0, 16);
let c_pins: [u64; 7] = [0x2d00_0000_0000_0000, 0x612d_0000_0000_0000, 0x612d_2d00_0000_0000, 0x6121_0000_0000_0000, 0x6100_0000_0000_0000, 0x612d_2d2d_2d2d_2d00, 0x612d_2d2d_2d2d_2d2d];
for i in 0..c_pins.len() as u64 {
assert_eq!(cs.rows[i as usize].key, c_pins[i as usize]);
}
let mut xb = Bytes::with_capacity(128);
for (body, delim, sep, want0) in SEP_XOR_CASES.iter() {
set_str(body, &mut xb);
rt::push_bytes(&mut xb, pad.as_bytes());
if *delim == 0 {
rt::push_byte(&mut xb, 0);
}
let xs = rdx_index_sep_byte(&xb, 0, xb.len() as u64, *delim, 1, *sep, 0, 8);
assert_eq!(xs.rows[0].key, *want0);
if *sep == b':' {
assert_eq!(xs.rows[1].key, 0x613b_3b00_0000_0000);
}
}
let z70 = vec![0; 70_000];
assert_eq!(rdx_estimate_lines(b"", b'\n'), 0);
assert_eq!(rdx_estimate_lines(b"a\nb\nc", b'\n'), 3);
assert_eq!(rdx_estimate_lines(&z70, b'\n'), 256);
let prev_sm: u64 = (1u64 << 62) | (1u64 << 63);
let cur_sm: u64 = 1u64 << 2;
for &(f, lo, hi) in [(1u64, 61u64, 62u64), (2, 63, 63), (3, 64, 66), (4, 67, 68)].iter() {
assert_opt_span(rdx_sep_field_mask(64, 61, 68, f, prev_sm, cur_sm, true), lo, hi);
}
assert_opt_span(rdx_sep_field_mask(64, 64, 64, 2, 0, 0, false), 64, 64);
for &(hi, f, has_p) in [(68u64, 0u64, true), (68, 5, true), (125, 1, true), (68, 2, false)].iter() {
assert!(matches!(rdx_sep_field_mask(64, 61, hi, f, prev_sm, cur_sm, has_p), None));
}
Ok(())
});
}

#[test]
fn radix_small_bucket_sorting_distribution_and_level_kernels_preserve_stability_and_guards_in_place_partitioning_yields_an() {
rt::testing::check(|| {
let src: [LineRec; 4] = [line_rec(2, 0, 1), line_rec(1, 1, 1), line_rec(2, 2, 1), line_rec(1, 3, 1)];
let (r0, r1, r2, r3) = (src[0], src[1], src[2], src[3]);
let mut dst: [LineRec; 4] = [rdx_blank(); 4];
rdx_sort3_into(r0, r1, r2, &mut dst, 0);
assert_offs_eq(&dst[..3], &[1, 0, 2]);
for &at in [2u64, u64::MAX].iter() {
rdx_sort3_into(r0, r1, r2, &mut dst, at);
}
rdx_sort4_into(r0, r1, r2, r3, &mut dst, 0);
assert_offs_eq(&dst, &[1, 3, 0, 2]);
for &at in [1u64, u64::MAX].iter() {
rdx_sort4_into(r0, r1, r2, r3, &mut dst, at);
}
let mut out: [LineRec; 4] = [rdx_blank(); 4];
let mut tiny: [LineRec; 2] = [rdx_blank(); 2];
rdx_insertion_copy(&src, &mut tiny);
rdx_insertion_copy(&src, &mut out);
assert_offs_eq(&out, &[1, 3, 0, 2]);
let mut pa: [LineRec; 18] = [rdx_blank(); 18];
let mut pb: [LineRec; 18] = [rdx_blank(); 18];
for n in 0u64..19 {
for i in 0..n {
pa[i as usize] = line_rec(((i * 7) + 3) % 5, i as u32, 1);
pb[i as usize] = rdx_blank();
}
rdx_insertion_copy(&pa[..n as usize], &mut pb[..n as usize]);
rdx_insertion(&mut pa[..n as usize]);
assert_recs_eq(&pa[..n as usize], &pb[..n as usize]);
assert_sorted_recs(&pa[..n as usize]);
}
let mut small_dst: [LineRec; 2] = [rdx_blank(); 2];
rdx_insertion_copy(&[line_rec(3, 0, 1), r1, r2], &mut small_dst);
assert_eq!(small_dst[0].key, 0);
assert_eq!(small_dst[1].key, 0);
let mut e32: [u32; 257] = [0u32; 257];
let mut e64: [u64; 257] = [0u64; 257];
let mut d32: [LineRec; 4] = [rdx_blank(); 4];
let mut d64: [LineRec; 4] = [rdx_blank(); 4];
rdx_distribute_u32(&src, &mut d32, &mut e32, 1, 0);
rdx_distribute(&src, &mut d64, &mut e64, 1, 0);
assert_recs_eq(&d32, &d64);
let mut dst5: [LineRec; 5] = [rdx_blank(); 5];
let mut dirty: [u32; 257] = [0xffff_fff0; 257];
dirty[0] = 777;
rdx_distribute_u32(&[r0, line_rec(0, 1, 1), r2, line_rec(1, 3, 1), line_rec(0, 4, 1)], &mut dst5, &mut dirty, 0, 0);
assert_sorted_recs(&dst5);
assert_offs_eq(&dst5, &[1, 4, 3, 0, 2]);
for &(idx, want) in [(0u64, 0u32), (1, 2), (2, 3), (3, 5)].iter() {
assert_eq!(dirty[idx as usize], want);
}
for &v in (&dirty[4..257]).iter() {
assert_eq!(v, 5);
}
let mut dst3: [LineRec; 3] = [rdx_blank(); 3];
dirty[0] = 999;
rdx_distribute_u32(&[line_rec(255, 10, 1), line_rec(1, 11, 1), line_rec(255, 12, 1)], &mut dst3, &mut dirty, 0, 0);
assert_sorted_recs(&dst3);
assert_offs_eq(&dst3, &[11, 10, 12]);
for &(idx, want) in [(0u64, 0u32), (1, 0), (2, 1), (255, 1), (256, 3)].iter() {
assert_eq!(dirty[idx as usize], want);
}
let empty_r: [LineRec; 0] = [];
let mut empty_d: [LineRec; 0] = [];
let mut dirty2: [u32; 257] = [0xffff_fff0; 257];
dirty2[0] = 777;
rdx_distribute_u32(&empty_r, &mut empty_d, &mut dirty2, 0, 0);
for &v in dirty2.iter() {
assert_eq!(v, 0);
}
let mut fa: [LineRec; 4] = [rdx_blank(); 4];
let mut fb: [LineRec; 4] = [r0, r1, r2, r3];
rdx_finish_child(&mut fa, &mut fb, 0, 0, true);
rdx_finish_child(&mut fa, &mut fb, 0, 4, true);
assert_offs_eq(&fa, &[1, 3, 0, 2]);
let mut fa2: [LineRec; 4] = [r0, r1, r2, r3];
let mut fb2: [LineRec; 4] = [rdx_blank(); 4];
rdx_level_minmax_u64(&mut fa2, &mut fb2, 3, 1, false, 1, 2);
rdx_level_minmax_u64(&mut fa2, &mut fb2, 0, 4, false, 1, 2);
assert_offs_eq(&fa2, &[1, 3, 0, 2]);
let mut ma: [LineRec; 2] = [line_rec(5, 0, 0), line_rec(2, 1, 0)];
let mut mb: [LineRec; 2] = [rdx_blank(); 2];
rdx_msd_minmax(&mut ma, &mut mb, 2, 5);
assert_eq!(ma[0].key, 2);
assert_eq!(ma[1].key, 5);
rdx_level_minmax(&mut ma, &mut mb, 0, 2, true, 2, 5);
assert_eq!(mb[0].key, 2);
assert_eq!(mb[1].key, 5);
let mut ma_i: [LineRec; 2] = [line_rec(9, 0, 0), line_rec(1, 1, 0)];
rdx_msd_minmax(&mut ma_i, &mut mb, 9, 1);
assert_eq!(ma_i[0].key, 1);
assert_eq!(ma_i[1].key, 9);
let mut ma_i2: [LineRec; 2] = [line_rec(7, 0, 0), line_rec(3, 1, 0)];
rdx_level_minmax_u64(&mut ma_i2, &mut mb, 0, 2, true, 7, 3);
assert_eq!(mb[0].key, 3);
assert_eq!(mb[1].key, 7);
let mut l16a: [LineRec; 128] = [rdx_blank(); 128];
let mut l16b: [LineRec; 128] = [rdx_blank(); 128];
for &(lo, hi, to_b) in [(50u64, 50u64, false), (60, 50, true), (0, 101, false)].iter() {
rdx_level_16(&mut l16a[..100], &mut l16b[..100], lo, hi, to_b);
}
for &to_b in [true, false].iter() {
for i in 0u64..100 {
l16a[i as usize] = line_rec((((99 - i) * 13) % 17) << 20, i as u32, 1);
l16b[i as usize] = rdx_blank();
}
rdx_level_16(&mut l16a[..100], &mut l16b[..100], 0, 100, to_b);
if to_b {
assert_sorted_recs(&l16b[..100]);
} else {
assert_sorted_recs(&l16a[..100]);
}
for i in 0u64..128 {
l16a[i as usize] = line_rec(((((127 - i) * 37) % 29) << 56) | (i & 3), i as u32, 1);
l16b[i as usize] = rdx_blank();
}
rdx_level_16(&mut l16a, &mut l16b, 0, 128, to_b);
if to_b {
assert_sorted_recs(&l16b);
} else {
assert_sorted_recs(&l16a);
}
}
for i in 0u64..40 {
l16a[i as usize] = line_rec(42, i as u32, 1);
l16b[i as usize] = rdx_blank();
}
rdx_level_16(&mut l16a[..40], &mut l16b[..40], 0, 40, true);
for i in 0u64..40 {
assert_eq!(l16b[i as usize].key, 42);
assert_eq!(l16b[i as usize].off, i as u32);
}
let mut a1: [LineRec; 2] = [line_rec(99, 7, 1), rdx_blank()];
let mut b1: [LineRec; 2] = [rdx_blank(); 2];
rdx_level_16(&mut a1, &mut b1, 0, 1, true);
rdx_level_16(&mut a1, &mut b1, 0, 1, false);
assert_eq!(b1[0].key, 99);
assert_eq!(b1[0].off, 7);
assert_eq!(a1[0].key, 99);
let mut base_v: Vec<LineRec> = Vec::with_capacity(512);
// SAFETY: `LineRec` has only numbers and `bool`s, and all of them are zero.
let mut scratch_v = unsafe { rt::zeroed(rdx_blank(), 512) };
let mut xs: u64 = 0x1234_5678_9abc_def0;
let mut mn = u64::MAX;
let mut mx: u64 = 0;
for i in 0u64..512 {
xs ^= xs << 13;
xs ^= xs >> 7;
xs ^= xs << 17;
let kk = 0x1000_0000_0000_0000 + (((xs >> 40) & 0xff) << 16) + (i & 3);
base_v.push(line_rec(kk, i as u32, 1));
if kk < mn {
mn = kk;
}
if kk > mx {
mx = kk;
}
}
let mut c64 = rt::clone_vec(&base_v);
let mut c2k = rt::clone_vec(&base_v);
let mut cw = rt::clone_vec(&base_v);
let mut cwb = rt::clone_vec(&base_v);
let mut c64b = rt::clone_vec(&base_v);
let mut tb_v = base_v;
// SAFETY: `LineRec` has only numbers and `bool`s, and all of them are zero.
let mut out_v = unsafe { rt::zeroed(rdx_blank(), 512) };
rdx_level_64(&mut c64, &mut scratch_v, 0, 512, false, mn, mx);
rdx_level_2048(&mut c2k, &mut scratch_v, 0, 512, false, mn, mx);
rdx_level_wide(&mut cw, &mut scratch_v, 0, 512, false, mn, mx);
rdx_level_wide(&mut cwb, &mut scratch_v, 0, 512, false, mx, mn);
rdx_level_64(&mut c64b, &mut scratch_v, 0, 512, false, mn, mn + 16);
rdx_level_2048(&mut tb_v, &mut out_v, 0, 512, true, mn, mx);
let want_v = &c64[..];
assert_sorted_recs(want_v);
for &got_v in [&c2k[..], &cw[..], &cwb[..], &c64b[..], &out_v[..]].iter() {
assert_recs_eq(got_v, want_v);
}
let mut small_ends: [u64; 10] = [0u64; 10];
let mut rows_one: Vec<LineRec> = vec![line_rec(5, 0, 1)];
assert!(!rdx_inplace_part_u32(&mut rows_one, &mut small_ends, 0, 0));
let mut ends: [u64; 257] = [77u64; 257];
let mut empty_v: Vec<LineRec> = Vec::new();
assert!(rdx_inplace_part_u32(&mut empty_v, &mut ends, 0, 0));
assert_eq!(ends[0], 0);
assert_eq!(ends[256], 0);
let mut p_rows: Vec<LineRec> = Vec::with_capacity(262_144);
let mut orig_keys: Vec<u64> = Vec::with_capacity(262_144);
let mut seen = Bytes::with_capacity(262_144);
for &(pn, base_k, shift_arg) in [(1024u64, 1000u64, 72u64), (262_144, 0, 40)].iter() {
p_rows.clear();
orig_keys.clear();
seen.clear();
seen.resize(pn as usize, 0);
let mut st: u64 = 0xcafe_babe_dead_beef;
for i in 0..pn {
st ^= st << 13;
st ^= st >> 7;
st ^= st << 17;
let k = if pn == 1024 {
base_k + (((i * 97 + 31) & 255) << 8) + (i & 255)
} else {
st >> 16
};
p_rows.push(line_rec(k, i as u32, (i & 7) as u32));
orig_keys.push(k);
}
assert!(rdx_inplace_part_u32(&mut p_rows, &mut ends, base_k, shift_arg));
assert_eq!(ends[0], 0);
assert_eq!(ends[256], pn);
let p_view = &p_rows[..];
let mut off_sum: u64 = 0;
let mut visited: u64 = 0;
for b in 0u64..256 {
let lo = ends[b as usize];
let hi = ends[(b + 1) as usize];
assert!(lo <= hi);
assert!(hi <= pn);
for &r in (&p_view[lo as usize..hi as usize]).iter() {
let off = r.off as u64;
assert!(off < pn);
assert_eq!(seen[off as usize], 0);
seen[off as usize] = 1;
assert_eq!(r.key, orig_keys[off as usize]);
assert_eq!(r.len, (r.off & 7));
assert_eq!((((r.key - base_k) >> (shift_arg & 63)) & 255), b);
off_sum += off;
visited += 1;
}
}
assert_eq!(visited, pn);
assert_eq!(off_sum, pn * (pn - 1) / 2);
}
Ok(())
});
}

#[test]
fn radix_multi_key_refinement_stripe_checks_ordered_field_probes_rdx_refine_plain_and_rdx_single_preserve_order_and_guards() {
rt::testing::check(|| {
{
let _layer_168 = rt::tasks::deterministic();

let mut buf = Bytes::new();
for i in 0u64..300 {
let ri = 299 - i;
rt::push_bytes(&mut buf, (if ri % 2 == 1 {
"grp0000,-"
} else {
"grp0000,"
}).as_bytes());
rt::bytes::bytes_::push_u64(&mut buf, ri % 5);
rt::push_byte(&mut buf, b',');
rt::bytes::bytes_::push_u64(&mut buf, 1000 + ri);
rt::push_bytes(&mut buf, ",padding_for_32byte_simd_window\n".as_bytes());
}
let data = &buf[..];
let opts = parse_args(&vec![Str::lit("-r"), Str::lit("-t,"), Str::lit("-k1,1"), Str::lit("-k2,2n")])?;
let rows = &expect_indexed(rdx_sort(data, &opts, 1, EXT_PAR_SPILL_MIN))[0].rows;
assert_eq!(rows.len() as u64, 300);
for i in 1..rows.len() as u64 {
assert!(!matches!(cmp_lines_full(data, rows[(i - 1) as usize], rows[i as usize], &opts), Ordering::Greater));
}
let srows = &expect_indexed(rdx_sort(data, &parse_args(&vec![Str::lit("-s"), Str::lit("-t,"), Str::lit("-k1,1")])?, 1, EXT_PAR_SPILL_MIN))[0].rows;
assert_eq!(srows.len() as u64, 300);
for i in 1..srows.len() as u64 {
assert!(srows[(i - 1) as usize].off < srows[i as usize].off);
}
let mut lbuf = Bytes::new();
for i in 0u64..40 {
lbuf.resize(lbuf.len() + 110, b'k');
rt::push_byte(&mut lbuf, (b'z' as u64 - (i % 26)) as u8);
rt::push_byte(&mut lbuf, b'\n');
}
let ldata = &lbuf[..];
let lrows = &expect_indexed(rdx_sort(ldata, &parse_args(&Vec::new())?, 1, EXT_PAR_SPILL_MIN))[0].rows;
assert_eq!(lrows.len() as u64, 40);
for i in 1..lrows.len() as u64 {
assert!(!matches!(cmp_bytes_fast(rdx_line(ldata, lrows[(i - 1) as usize]), rdx_line(ldata, lrows[i as usize])), Ordering::Greater));
}
}
let mut sd = Bytes::new();
for &tl in ["1\n", "2\n", "3a\n", "3b\n"].iter() {
sd.resize(sd.len() + 71, b'a');
rt::push_bytes(&mut sd, tl.as_bytes());
}
let stop = rt::Atomic::new(u64::MAX);
let ok = rdx_stripe_check_plain(&sd, 0, sd.len() as u64, b'\n', false, false, &stop, 0, true);
let bad = rdx_stripe_check_plain(&sd, 0, sd.len() as u64, b'\n', true, false, &stop, 0, true);
let _ = stop.into_inner();
assert!(!ok.bad);
assert!(bad.bad);
assert_eq!(ok.lines, 4);
assert_eq!(bad.bad_line, 2);
let kd = *b"row_0001,grp_0000,zzzzzzzzzzzzzz\nrow_0002,grp_0000,aaaaaaaaaaaaaa\nrow_0002,grp_0000,bbbbbbbbbbbbbb\n";
let kr: [LineRec; 2] = [line_rec(0, 0, 32), line_rec(0, 33, 32)];
let kr_rev: [LineRec; 2] = [kr[1], kr[0]];
for &(mode, wf, wr) in [(0u8, 1u8, 0u8), (2, 0, 1), (1, 1, 0)].iter() {
assert_eq!(rdx_ordered_sep_last_fast(&kd, &kr, 2, b',', 8, mode), wf);
assert_eq!(rdx_ordered_sep_last_fast(&kd, &kr_rev, 2, b',', 8, mode), wr);
}
let small8: [u8; 8] = [0u8; 8];
assert_eq!(rdx_ordered_sep_last_fast(&small8, &kr, 2, b',', 8, 0), 2);
for &(f, mode) in [(0u64, 0u8), (5, 0), (2, 99)].iter() {
assert_eq!(rdx_ordered_sep_last_fast(&kd, &kr, f, b',', 8, mode), 2);
}
let kopts = parse_args(&vec![Str::lit("-t,"), Str::lit("-k2,2")])?;
let kplan = rdx_primary(&kopts);
assert!(rdx_ordered_sep_byte(&kd, &kr, kplan, &kopts, 8, b','));
assert!(!rdx_ordered_sep_byte(&kd, &kr_rev, kplan, &kopts, 8, b','));
assert!(rdx_ordered_sep_byte(&kd, &kr, Primary { index: u64::MAX, ..kplan }, &kopts, 8, b','));
let bopts = parse_args(&vec![Str::lit("-k2,2")])?;
let bplan = rdx_primary(&bopts);
let bd = *b"  a1   sameKEY1 1   padding_padding_padding\n  a2   sameKEY1 2   padding_padding_padding\n";
let br: [LineRec; 2] = [line_rec(0, 0, 43), line_rec(0, 44, 43)];
assert!(rdx_ordered_blank_byte(&bd, &br, bplan, &bopts, 8));
assert!(!rdx_ordered_blank_byte(&bd, &[br[1], br[0]], bplan, &bopts, 8));
assert!(rdx_ordered_blank_byte(&bd, &br, Primary { index: u64::MAX, ..bplan }, &bopts, 8));
let mut pbuf = Bytes::new();
let mut prows: Vec<LineRec> = Vec::with_capacity(41);
for _ in 0u64..40 {
prows.push(line_rec(0, pbuf.len() as u64 as u32, 100));
push_rep_line(b'x', 100, &mut pbuf);
}
let small_off = pbuf.len() as u64 as u32;
pbuf.resize(pbuf.len() + 99, b'x');
rt::push_bytes(&mut pbuf, "a\n".as_bytes());
prows.push(line_rec(0, small_off, 100));
// SAFETY: `LineRec` has only numbers and `bool`s, and all of them are zero.
let mut ptmp = unsafe { rt::zeroed(rdx_blank(), 41) };
let pcfg = PlainRefineCfg { reverse: false, no_nul: true, check_eq: true };
rdx_refine_plain(&pbuf, &mut prows, &mut ptmp, 0, pcfg);
assert_eq!(prows[0].off, small_off);
for i in 1u64..40 {
assert!(prows[i as usize].off < prows[(i + 1) as usize].off);
}
let sv3 = *b"c\na\nb\n";
let mut sp_st = rdx_empty();
for &off in [0u64, 2, 4].iter() {
sp_st.rows.push(line_rec(rdx_bytes_in(&sv3, off, 1), off as u32, 1));
}
let plain_o = parse_args(&Vec::new())?;
let plain_p = rdx_primary(&plain_o);
let s3 = expect_indexed(rdx_single(&sv3, plain_p, &plain_o, sp_st));
assert_offs_eq(&s3[0].rows, &[2, 4, 0]);
Ok(())
});
}

#[test]
fn radix_repack_plain_equality_prefix_jump_and_tie_flush_kernels_handle_boundaries_and_guards() {
rt::testing::check(|| {
let mut rr: [LineRec; 3] = [line_rec(0xdead_beef, 0, 5), line_rec(0xdead_beef, 6, 3), line_rec(0xdead_beef, 99, 5)];
let rr_bl = rdx_repack_blank_lead(b"  abc\nDEF\n", &mut rr, 0, 0, true);
assert!(!rr_bl.sorted_k);
assert_eq!(rr[0].key, 0x4142_4300_0000_0000);
assert_eq!(rr[1].key, 0x4445_4600_0000_0000);
assert_eq!(rr[2].key, 0);
for i in 0u64..3 {
rr[i as usize].key = 0xdead_beef;
}
let rr_f = rdx_repack_fold(b"  abc\nDEF\n", &mut rr, 0, 0);
assert!(!rr_f.sorted_k);
assert_eq!(rr[0].key, 0x2020_4142_4300_0000);
assert_eq!(rr[1].key, 0x4445_4600_0000_0000);
assert_eq!(rr[2].key, 0);
let mut src_b = Bytes::with_capacity(200);
for i in 0u64..200 {
rt::push_byte(&mut src_b, (b' ' as u64 + (i % 97)) as u8);
}
let src_v = &src_b[..];
let mut empty_r: [LineRec; 0] = [];
let rp_empty = rdx_repack_plain_word(src_v, &mut empty_r, 0, 0);
assert!(rp_empty.sorted_k);
let mut bad_row: [LineRec; 1] = [line_rec(0x5555_5555, 9999, 10)];
assert_eq!(rdx_repack_plain_one(src_v, 9999, 10, 0), 0);
assert_eq!(rdx_repack_plain_one(src_v, 0, 10, u64::MAX), 0);
let rp_pw = rdx_repack_plain_word(src_v, &mut bad_row, u64::MAX, 0);
assert_repack_const(rp_pw, bad_row[0].key, 0, 10, 10);
let rp_sn = rdx_repack_sep_num(src_v, &mut bad_row, 2, b',', 0);
assert_repack_const(rp_sn, bad_row[0].key, RDX_SIGN, 0, 0);
let rp_sb = rdx_repack_sep_byte(src_v, &mut bad_row, 2, b',', 0, 0);
assert_repack_const(rp_sb, bad_row[0].key, 0, u64::MAX, 0);
bad_row[0].key = 0x5555_5555;
let rp_bb = rdx_repack_blank_byte(src_v, &mut bad_row, 2, true, 0, 0);
assert_repack_const(rp_bb, bad_row[0].key, 0, u64::MAX, 0);
let mut eqb = bytes_from_str(&rt::text::repeat("01234567abcdefghijklmnopqrstuvwxyz0123456789ABCD", 10));
rt::push_bytes(&mut eqb, "01234567abcdefghijklmnopqrstuvwxyz0123456789ABCE".as_bytes());
let eqd = &eqb[..];
let mut eq_rows: [LineRec; 10] = [rdx_blank(); 10];
for i in 0u64..10 {
eq_rows[i as usize] = line_rec(0, (i * 48) as u32, 48);
}
for &skip in [8u64, 24, 36, 48].iter() {
assert!(rdx_plain_all_eq(eqd, &eq_rows, skip));
}
eq_rows[9] = line_rec(0, 480, 48);
for &skip in [8u64, 24, 36].iter() {
assert!(!rdx_plain_all_eq(eqd, &eq_rows, skip));
}
assert!(!rdx_plain_all_eq(eqd, &[line_rec(0, 9999, 10), line_rec(0, 0, 10)], 0));
assert!(!rdx_plain_all_eq(eqd, &[line_rec(0, 0, 48), line_rec(0, 48, 48), line_rec(0, 9999, 48), line_rec(0, 96, 48)], 8));
assert!(rdx_plain_all_eq(eqd, &empty_r, 8));
let vd = *b"pkg-1.2.10\npkg-1.2.2\npkg-1.2.100\npkg-1.2.3\npkg-1.2.1\n";
let mut empty_v: Vec<LineRec> = Vec::new();
assert!(!rdx_repack_version_raw(&vd, &mut empty_v, 8, 0).1);
let mut bad_v: [LineRec; 1] = [line_rec(0, 9999, 10)];
assert!(!rdx_repack_version_raw(&vd, &mut bad_v, 8, 0).1);
let mut vrows: Vec<LineRec> = vec![line_rec(0, 0, 10), line_rec(0, 11, 9), line_rec(0, 21, 11), line_rec(0, 33, 9), line_rec(0, 43, 9)];
let (v_st, _) = rdx_repack_version_raw(&vd, &mut vrows, 8, 0);
assert!(!v_st.sorted_k);
for &vr in vrows.iter() {
assert_eq!(vr.key, rdx_version_ext(&vd[vr.off as u64 as usize..(vr.off as u64 + vr.len as u64) as usize], 8).0);
}
let kopts = parse_args(&vec![Str::lit("-t,"), Str::lit("-k2,2")])?;
let kplan = rdx_primary(&kopts);
let pcfg = PlainRefineCfg { reverse: false, no_nul: true, check_eq: true };
let plain_o = parse_args(&Vec::new())?;
let plain_p = rdx_primary(&plain_o);
let mut fbuf = Bytes::new();
let mut short_tmp: [LineRec; 1] = [rdx_blank()];
let mut vtmp = rt::clone_vec(&vrows);
rdx_ties_flush_field(&vd, &mut vrows, &mut short_tmp, kplan, &kopts, 8, 0, b',', &[0], &[99], 1, &mut fbuf);
rdx_ties_flush_plain(&vd, &mut vrows, &mut short_tmp, 8, pcfg, &[0], &[99], 1);
for &(sk, cnt) in [(u64::MAX, 1u64), (8, 5)].iter() {
rdx_ties_flush_field(&vd, &mut vrows, &mut vtmp, kplan, &kopts, sk, 0, b',', &[0], &[99], cnt, &mut fbuf);
}
for &(sk, cnt) in [(u64::MAX - 2, 1u64), (8, 5)].iter() {
rdx_ties_flush_plain(&vd, &mut vrows, &mut vtmp, sk, pcfg, &[0], &[99], cnt);
}
let pd = *b"prefix__z\nprefix__a\nprefix__c\nprefix__b\n";
let mut tprows: [LineRec; 4] = [line_rec(0, 0, 9), line_rec(0, 10, 9), line_rec(0, 20, 9), line_rec(0, 30, 9)];
let mut tptmp: [LineRec; 4] = [rdx_blank(); 4];
rdx_ties_flush_plain(&pd, &mut tprows, &mut tptmp, 8, pcfg, &[0, 2], &[2, 4], 2);
assert_offs_eq(&tprows, &[10, 0, 30, 20]);
let fd = *b"a,12345678z\nb,12345678a\n                    ";
let mut frows: [LineRec; 2] = [line_rec(0, 0, 11), line_rec(0, 12, 11)];
let mut ftmp: [LineRec; 2] = [rdx_blank(); 2];
rdx_ties_flush_field(&fd, &mut frows, &mut ftmp, kplan, &kopts, 8, 0, b',', &[0], &[2], 1, &mut fbuf);
assert_offs_eq(&frows, &[12, 0]);
// Overflow guards: lo + 1 >= hi wrap and skip near u64.MAX in rdx_ties_flush_field and rdx_ties_flush_plain.
rdx_ties_flush_field(&fd, &mut frows, &mut ftmp, kplan, &kopts, 8, 0, b',', &[u64::MAX], &[2], 1, &mut fbuf);
rdx_ties_flush_plain(&pd, &mut tprows, &mut tptmp, 8, pcfg, &[u64::MAX], &[2], 1);
assert_offs_eq(&frows, &[12, 0]);
assert_offs_eq(&tprows[..2], &[10, 0]);
let cfg_nul = PlainRefineCfg { reverse: false, no_nul: false, check_eq: true };
for &hs in [u64::MAX - 8, u64::MAX - 15, u64::MAX - 16].iter() {
rdx_ties_flush_plain(&pd, &mut tprows, &mut tptmp, hs, cfg_nul, &[0], &[2], 1);
}
rdx_ties_flush_field(&fd, &mut frows, &mut ftmp, kplan, &kopts, u64::MAX - 8, 0, b',', &[0], &[2], 1, &mut fbuf);
assert!(matches!(rdx_cmp_plain_from(&pd, tprows[0], tprows[1], u64::MAX - 8, false), Ordering::Equal));
assert!(matches!(rdx_cmp_plain_from(&pd, tprows[0], tprows[1], u64::MAX - 1, false), Ordering::Equal));
assert!(matches!(rdx_cmp_plain_from(&pd, line_rec(0, 0, 2), tprows[0], u64::MAX - 8, false), Ordering::Less));
let mut r1_v: [LineRec; 1] = [line_rec(1, 0, 3)];
let mut r2_v: [LineRec; 2] = [line_rec(1, 0, 3); 2];
let mut t2_v: [LineRec; 2] = [rdx_blank(); 2];
rdx_ties_batched(b"aaa\naaa\n", &mut r1_v, &mut short_tmp, plain_p, &plain_o, 8, 1, 2, 0, 0, &mut fbuf);
for &g in [0u64, 2].iter() {
rdx_ties_batched(b"aaa\naaa\n", &mut r2_v, &mut t2_v, plain_p, &plain_o, 8, g, 2, 0, 0, &mut fbuf);
}
rdx_ties_batched(b"aaa\naaa\n", &mut r2_v, &mut short_tmp, plain_p, &plain_o, 8, 1, 2, 0, 0, &mut fbuf);
assert_eq!(r2_v[0].key, 1);
assert_eq!(r2_v[1].key, 1);
let mut jbuf = Bytes::new();
let mut jbuf24 = Bytes::new();
for i in 0u64..4100 {
let ch = (b'a' as u64 + (i % 26)) as u8;
if i == 2048 {
rt::push_bytes(&mut jbuf, "aaaaaaaa_DIFF_00_xyz\n".as_bytes());
} else {
rt::push_bytes(&mut jbuf, "aaaaaaaabbbbbbbb_00".as_bytes());
rt::push_byte(&mut jbuf, ch);
rt::push_byte(&mut jbuf, b'\n');
}
rt::push_bytes(&mut jbuf24, "aaaaaaaabbbbbbbbcccccccc".as_bytes());
rt::push_byte(&mut jbuf24, ch);
rt::push_byte(&mut jbuf24, b'\n');
}
let mut jst = rdx_index(&jbuf, 0, jbuf.len() as u64, b'\n', plain_p);
assert_eq!(rdx_repack_plain_jump(&jbuf, &mut jst.rows, 8, 0).0, 8);
let jst2 = rdx_index(&jbuf, 0, jbuf.len() as u64, b'\n', plain_p);
let jrun = expect_indexed(rdx_single(&jbuf, plain_p, &plain_o, jst2));
assert_eq!(jrun.len() as u64, 1);
assert_eq!(jrun[0].rows.len() as u64, 4100);
let first_r = jrun[0].rows[0];
assert_eq!(first_r.len, 20);
assert!(&jbuf[first_r.off as u64 as usize..(first_r.off as u64 + 14) as usize] == b"aaaaaaaa_DIFF_");
let mut jst24 = rdx_index(&jbuf24, 0, jbuf24.len() as u64, b'\n', plain_p);
let (j24, mn24, mx24) = rdx_repack_plain_jump(&jbuf24, &mut jst24.rows, 8, 0);
assert_eq!(j24, 32);
assert!(mn24 < mx24);
Ok(())
});
}

#[test]
fn radix_heavy_bucket_selection_and_transpose_balance_split_heavy_buckets_clamp_workers_and_finish_updates_unique_ends() {
rt::testing::check(|| {
let e0: [u64; 0] = [];
assert_eq!(rdx_heavy_bucket(&e0, 10, 3).1, 0);
assert_eq!(rdx_heavy_bucket(&[0], 10, 3).1, 0);
assert_eq!(rdx_heavy_bucket(&[1, 10], 10, 3).1, 0);
assert_eq!(rdx_heavy_bucket(&[0, 8, 4], 10, 3).1, 0);
assert_eq!(rdx_heavy_bucket(&[0, 20], 10, 3).1, 0);
assert_eq!(rdx_heavy_bucket(&[0, 2, 9, 10], 10, 7).1, 0);
let (hb0_lo, hb0_hi) = rdx_heavy_bucket(&[0, 70_000], 80_000, 65_536);
assert_eq!(hb0_lo, 0);
assert_eq!(hb0_hi, 0);
let (hb1_lo, hb1_hi) = rdx_heavy_bucket(&[0, 2, 9, 10], 10, 5);
assert_eq!(hb1_lo, 2);
assert_eq!(hb1_hi, 9);
{
let _layer_193 = rt::tasks::deterministic();

let s_empty: Vec<Stripe> = Vec::new();
assert_eq!(rdx_transpose_balance(s_empty, 0).len() as u64, 0);
assert_eq!(rdx_transpose_balance(wrap_stripe(Vec::new(), Vec::new(), u64::MAX, 0, NulHint::MayNul), 1).len() as u64, 1);
let mut rows: Vec<LineRec> = Vec::with_capacity(70_200);
let mut exp_sum: u64 = 0;
for i in 0u64..100 {
rows.push(line_rec(0x0010_0000_0000_0000 + i, i as u32, 1));
exp_sum += i;
}
for i in 0u64..70_000 {
rows.push(line_rec(0x0100_0000_0000_0000 + (((i * 73) % 251) << 40), (100 + i) as u32, 1));
exp_sum += 100 + i;
}
for i in 0u64..100 {
rows.push(line_rec(0x0200_0000_0000_0000 + i, (70_100 + i) as u32, 1));
exp_sum += 70_100 + i;
}
let out = rdx_transpose_balance(wrap_stripe(rows, vec![0, 100, 70_100, 70_200], 0, u64::MAX, NulHint::Clean), 4);
assert!(out.len() >= 3);
let last_si = out.len() as u64 - 1;
assert_eq!(out[0].rows.len() as u64, 100);
assert_eq!(out[last_si as usize].rows.len() as u64, 100);
let mut got_rows: u64 = 0;
let mut got_sum: u64 = 0;
let mut have_heavy = false;
let mut prev_hk: u64 = 0;
let mut prev_hoff: u64 = 0;
for si in 0..out.len() as u64 {
let rn = out[si as usize].rows.len() as u64;
let en = out[si as usize].ends.len() as u64;
assert!(en >= 2);
assert_eq!(out[si as usize].ends[0], 0);
assert_eq!(out[si as usize].ends[(en - 1) as usize], rn);
for ei in 1..en {
assert!(out[si as usize].ends[ei as usize] >= out[si as usize].ends[(ei - 1) as usize]);
}
for ri in 0..rn {
let roff = out[si as usize].rows[ri as usize].off as u64;
if si == 0 {
assert_eq!(roff, ri);
} else if si == last_si {
assert_eq!(roff, 70_100 + ri);
} else {
let rk = out[si as usize].rows[ri as usize].key;
assert!(roff >= 100);
assert!(roff < 70_100);
if have_heavy {
assert!(rk >= prev_hk);
if rk == prev_hk {
assert!(roff > prev_hoff);
}
}
prev_hk = rk;
prev_hoff = roff;
have_heavy = true;
}
got_sum += roff;
}
got_rows += rn;
}
assert_eq!(got_rows, 70_200);
assert_eq!(got_sum, exp_sum);
assert!(have_heavy);
assert_balance_clamp(u64::MAX, 255);
assert_balance_clamp(366, 63);
let mut r_unc: Vec<LineRec> = Vec::with_capacity(80_000);
for i in 0u64..80_000 {
r_unc.push(line_rec(i, i as u32, 1));
}
let out_unc = rdx_transpose_balance(wrap_stripe(r_unc, vec![0, 70_000], 0, 79_999, NulHint::MayNul), 4);
assert_eq!(out_unc.len() as u64, 1);
assert_eq!(out_unc[0].rows.len() as u64, 80_000);
assert_eq!(out_unc[0].ends.len() as u64, 2);
}
let ud = *b"aa\naa\nbb\nbb\n";
let uopts = parse_args(&vec![Str::lit("-u")])?;
let uplan = rdx_primary(&uopts);
let mut ust = rdx_index(&ud, 0, ud.len() as u64, b'\n', uplan);
ust.ends = vec![0, 2, 4];
rdx_finish(&ud, uplan, &uopts, 8, &mut ust);
assert_eq!(ust.rows.len() as u64, 2);
assert_eq!(ust.ends.len() as u64, 2);
assert_eq!(ust.ends[0], 0);
assert_eq!(ust.ends[1], 2);
let popts = parse_args(&Vec::new())?;
let pplan = rdx_primary(&popts);
let mut pst = rdx_index(&ud, 0, ud.len() as u64, b'\n', pplan);
pst.ends = vec![0, 2, 4];
rdx_finish(&ud, pplan, &popts, 8, &mut pst);
assert_eq!(pst.rows.len() as u64, 4);
assert_eq!(pst.ends.len() as u64, 3);
assert_eq!(pst.ends[2], 4);
Ok(())
});
}

#[test]
fn rdx_sort_bounded_respects_skip_count_guards_skewed_sample_windows_and_explicit_s() {
rt::testing::check(|| {
let o_def = parse_args(&Vec::new())?;
let o_num = parse_args(&vec![Str::lit("-n")])?;
let o_buf = parse_args(&vec![Str::lit("-n"), Str::lit("-S"), Str::lit("64M")])?;
let cap_lim = EXT_BASE_CHUNK / 33;
assert!(rdx_can_skip_count(cap_lim, &o_def, cap_lim, EXT_BASE_CHUNK));
assert!(rdx_can_skip_count(cap_lim, &o_def, u64::MAX, EXT_BASE_CHUNK));
assert!(!rdx_can_skip_count(cap_lim + 1, &o_def, u64::MAX, EXT_BASE_CHUNK));
assert!(!rdx_can_skip_count(100_000, &o_def, 99_999, EXT_BASE_CHUNK));
assert!(!rdx_can_skip_count(268_435_456, &o_num, 8_388_608, EXT_BASE_CHUNK));
for &sz in [33_554_432u64, 1_048_576, 1_024].iter() {
assert!(!rdx_can_skip_count(sz, &o_buf, u64::MAX, EXT_BASE_CHUNK));
}
for &shrunk in [EXT_PAR_SPILL_MIN, 16_777_216u64].iter() {
let low_lim = shrunk / 33;
assert!(rdx_can_skip_count(low_lim, &o_def, u64::MAX, shrunk));
assert!(!rdx_can_skip_count(low_lim + 1, &o_def, u64::MAX, shrunk));
}
let unprobed_lim = ext_limits(&o_def, EXT_BASE_CHUNK);
assert_eq!(ext_sort_work_cap(unprobed_lim, false), EXT_PAR_SPILL_MIN);
assert_eq!(ext_sort_work_cap(unprobed_lim, true), EXT_BASE_CHUNK);
assert!(!rdx_can_skip_count(300_000, &o_def, u64::MAX, ext_sort_work_cap(unprobed_lim, false)));
let dn: u64 = 300_000;
let span = dn - 4096;
let step = span / 3;
let mut skew = Bytes::with_capacity(dn as usize);
let mut dense = Bytes::with_capacity(dn as usize);
for i in 0..dn {
rt::push_byte(&mut skew, if i >= 4096 && i < step {
if i == 4096 {
b'b'
} else if i == 4098 {
b'a'
} else {
b'\n'
}
} else {
b'a'
});
let in_win = i < 4096 || (i >= step && i < step + 4096) || (i >= step * 2 && i < step * 2 + 4096) || i >= span;
rt::push_byte(&mut dense, if in_win {
if i == 0 {
b'b'
} else if i == 2 {
b'a'
} else {
b'\n'
}
} else {
b'a'
});
}
let sv = &skew[..];
let dv = &dense[..];
let actual = rdx_count(sv, b'\n');
let d_actual = rdx_count(dv, b'\n');
assert!(actual > 90_000);
assert_eq!(rdx_estimate_lines(sv, b'\n'), 256);
assert_eq!(d_actual, 16_382);
assert_eq!(rdx_estimate_lines(dv, b'\n'), dn);
assert_eq!(rdx_index(dv, 0, dn, b'\n', rdx_primary(&o_buf)).rows.len() as u64, d_actual);
// Run on the native pool: the 300 KB rdx_sort_bounded loop exceeds the 64 MiB VM byte cap.
{
for &w in [1u64, 4].iter() {
assert!(matches!(rdx_sort_bounded(sv, &o_def, w, actual - 1, EXT_BASE_CHUNK), None));
assert!(matches!(rdx_sort_bounded(sv, &o_num, w, 10_000, EXT_BASE_CHUNK), None));
assert!(matches!(rdx_sort_bounded(sv, &o_def, w, actual, EXT_BASE_CHUNK), Some(_)));
assert_indexed_count(rdx_sort_bounded(sv, &o_num, w, dn, EXT_BASE_CHUNK), actual);
assert_indexed_count(rdx_sort_bounded(dv, &o_buf, w, u64::MAX, EXT_BASE_CHUNK), d_actual);
}
// Under a shrunk 8 MiB cap (300 KB > 8 MiB / 33), dense sample windows must exact-count
// instead of reserving `dn` (300,000) LineRec slots.
let mut low_stripes = expect_indexed(rdx_sort(dv, &o_def, 1, EXT_PAR_SPILL_MIN));
let low_s = low_stripes.pop().ok_or(NotFound {})?;
assert!(low_s.rows.len() as u64 == d_actual && low_s.rows.capacity() < 65_536);
let mut hi_stripes = expect_indexed(rdx_sort(dv, &o_def, 1, EXT_BASE_CHUNK));
let hi_s = hi_stripes.pop().ok_or(NotFound {})?;
assert!(hi_s.rows.len() as u64 == d_actual && hi_s.rows.capacity() as u64 >= dn);
Ok(())
}
});
}

#[test]
fn engine_gather_copy_tile_end_and_prefix8_kernels_handle_boundary_lengths_and_enforce_guards() {
rt::testing::check(|| {
let empty_u8: [u8; 0] = [];
let empty_r: [LineRec; 0] = [];
let mut small_dst: [u8; 8] = [0u8; 8];
let (gi0, gp0) = eng_gather_fast(&empty_u8, &empty_r, &mut small_dst, 0, 0);
assert_eq!(gi0, 0);
assert_eq!(gp0, 0);
let (gi1, gp1) = eng_gather_fast(&empty_u8, &empty_r, &mut small_dst, u64::MAX, u64::MAX);
assert_eq!(gi1, u64::MAX);
assert_eq!(gp1, u64::MAX);
let (gr0, gr1, gr2, gr3) = eng_gather_rev_fast(&empty_u8, 0, 0, 0, b'\n', &mut small_dst, 0);
assert_eq!(gr0, 0);
assert_eq!(gr1, 0);
assert_eq!(gr2, 0);
assert_eq!(gr3, 0);
let mut src_b = Bytes::with_capacity(200);
for i in 0u64..200 {
rt::push_byte(&mut src_b, (b' ' as u64 + (i % 97)) as u8);
}
let src_v = &src_b[..];
let mut dst_b: [u8; 200] = [0u8; 200];
eng_copy_bytes_slow(&mut dst_b, 0, src_v, 0, 0);
eng_copy_bytes_slow(&mut dst_b, 195, src_v, 0, 10);
for &ln in [1u64, 5, 17, 63, 100, 180].iter() {
eng_copy_bytes_slow(&mut dst_b, 0, src_v, 7, ln);
assert!(&dst_b[..ln as usize] == &src_v[7..(7 + ln) as usize]);
}
let mut rsrc = Bytes::new();
for &ln in COPY_REV_LENS.iter() {
for j in 0..ln {
rt::push_byte(&mut rsrc, (b'a' as u64 + ((ln + j) % 26)) as u8);
}
rt::push_byte(&mut rsrc, b'\n');
}
rt::push_bytes(&mut rsrc, "tail_no_nl".as_bytes());
let rdata = &rsrc[..];
let got_buf = eng_gather_rev(rdata, b'\n');
let got = &got_buf[..];
assert_eq!(got.len() as u64, rdata.len() as u64 + 1);
assert!(&got[..11] == b"tail_no_nl\n");
let back_buf = eng_gather_rev(got, b'\n');
let back = &back_buf[..];
assert_eq!(back.len() as u64, rdata.len() as u64 + 1);
assert_eq!(back[rdata.len()], b'\n');
assert!(&back[..rdata.len()] == rdata);
assert_eq!(eng_tile_end(&empty_r, 0, 100), 0);
let trows: [LineRec; 3] = [line_rec(0, 0, 10), line_rec(0, 11, 20), line_rec(0, 32, 63)];
for &(start, cap, want) in TILE_END_CASES.iter() {
assert_eq!(eng_tile_end(&trows, start, cap), want);
}
let mut gsrc = Bytes::new();
let mut grecs: Vec<LineRec> = Vec::new();
for ln in 64u64..128 {
grecs.push(line_rec(0, gsrc.len() as u64 as u32, ln as u32));
for j in 0..ln {
rt::push_byte(&mut gsrc, (b'!' as u64 + ((ln * 7 + j) % 90)) as u8);
}
rt::push_byte(&mut gsrc, b'\n');
}
let expect_len = gsrc.len() as u64;
gsrc.resize(gsrc.len() + 128, 0);
let mut gdst = vec![0; (expect_len + 128) as usize];
let (gg_i, gg_p) = eng_gather_fast(&gsrc, &grecs, &mut gdst[..(expect_len + 128) as usize], 0, 0);
assert_eq!(gg_i, 64);
assert_eq!(gg_p, expect_len);
assert!(&gsrc[..expect_len as usize] == &gdst[..expect_len as usize]);
let mut fsrc = Bytes::new();
for i in 0u64..200 {
rt::push_byte(&mut fsrc, (b'a' as u64 + (i % 26)) as u8);
}
rt::push_bytes(&mut fsrc, "\nshort_tail".as_bytes());
let fsd = &fsrc[..];
let frows: [LineRec; 2] = [line_rec(0, 0, 200), line_rec(0, 201, 10)];
let mut fdst = vec![0; 512];
let (gf_i, gf_p) = eng_gather_fast(fsd, &frows, &mut fdst[..100], 0, 0);
assert_eq!(gf_i, 0);
assert_eq!(gf_p, 0);
for &(st, cap, wi, wp) in [(5u64, 256u64, 5u64, 0u64), (0, 0, 0, 0), (0, 500, 0, 0), (0, 256, 2, 212)].iter() {
let (gi, gp) = eng_gather_fill_1t(fsd, &frows, st, b'\n', cap, &mut fdst[..512]);
assert_eq!(gi, wi);
assert_eq!(gp, wp);
}
assert_eq!(fdst[200], b'\n');
assert_eq!(fdst[211], b'\n');
assert!(&fdst[..200] == &fsd[..200]);
let mut p8b = Bytes::new();
let mut p8rows: Vec<LineRec> = Vec::new();
for &s in ["", "a", "1234567", "abcdefgh"].iter() {
let off = p8b.len() as u64 as u32;
rt::push_bytes(&mut p8b, s.as_bytes());
rt::push_byte(&mut p8b, b'\n');
p8rows.push(line_rec(rdx_bytes_in(&p8b, off as u64, s.len() as u64), off, s.len() as u64 as u32));
}
assert!(rdx_all_le8(&p8rows));
let mut p8dst = Bytes::with_capacity(256);
p8dst.resize(256, 0xaa);
let (p8_i, p8_p) = eng_gather_prefix8(&p8rows, 0, b'\n', 0, 64, &mut p8dst[..256]);
assert_eq!(p8_i, 4);
assert_eq!(p8_p, p8b.len() as u64);
assert!(&p8dst[..p8b.len()] == &p8b);
let mut p8rev: Vec<LineRec> = Vec::new();
for &r in p8rows.iter() {
p8rev.push(line_rec(r.key ^ u64::MAX, r.off, r.len));
}
p8dst.clear();
p8dst.resize(256, 0xaa);
let (p8r_i, p8r_p) = eng_gather_prefix8(&p8rev, 0, b'\n', u64::MAX, 64, &mut p8dst[..256]);
assert_eq!(p8r_i, 4);
assert_eq!(p8r_p, p8b.len() as u64);
assert!(&p8dst[..p8b.len()] == &p8b);
p8rows.push(line_rec(0, 0, 9));
assert!(!rdx_all_le8(&p8rows));
Ok(())
});
}

// End-to-end CLI execution, I/O, and parallel fast paths
#[test]
fn exec_sorts_stdin_prints_help_and_version_checks_order_and_handles_u_s_z_n_v_and_r() {
rt::testing::check(|| {
{
let _layer_211 = rt::sys::SystemFs::provide();
let _layer_212 = rt::sys::SystemEnv::provide();
let _layer_213 = rt::sys::SystemProcess::provide();

assert_cap_ok(&Vec::new(), "b\na\nc\n", "a\nb\nc\n");
for (flag, inp, want) in EXEC_1FLAG_CASES.iter() {
assert_cap_ok(&vec![rt::owned(&flag)], inp, want);
}
let (hc, ho, he) = capture_words(&vec![Str::lit("--help")], "");
assert_ok_status(hc, &he);
assert!(ho.starts_with("hsort - sort lines of text files\n\nUsage: hsort"));
assert!(ho.contains("-k, --key=KEYDEF"));
assert_cap_ok(&vec![Str::lit("-c"), Str::lit("-n")], "9\n10\n100\n", "");
for (fl, inp, we) in [(Str::lit("-c"), Str::lit("b\na\nc\n"), Str::lit("hsort: -:2: disorder: a\n")), (Str::lit("-C"), Str::lit("b\na\nc\n"), Str::new()), (Str::lit("--check=q"), Str::lit("z\na"), Str::new())].iter() {
assert_cap_err(&vec![rt::owned(&fl)], inp, 1, we);
}
assert_cap_ok(&vec![Str::lit("-k1,1"), Str::lit("-u")], "a 2\na 1\n", "a 2\n");
assert_cap_ok(&vec![Str::lit("-k1,1"), Str::lit("-s")], "b 1\na 1\nb 0\n", "a 1\nb 1\nb 0\n");
assert_cap_ok(&vec![Str::lit("-n")], "12345678901234567890123456789012345678901234567891\n12345678901234567890123456789012345678901234567890\n9999999999999999999999999999999999999999999999999\n", "9999999999999999999999999999999999999999999999999\n12345678901234567890123456789012345678901234567890\n12345678901234567890123456789012345678901234567891\n");
let (rc, ro, re) = capture_words(&vec![Str::lit("-b"), Str::lit("-R"), Str::lit("-u")], "  a\na\n\ta\nb\n");
assert_ok_status(rc, &re);
assert!((ro == "  a\nb\n" || ro == "b\n  a\n"));
let (invc, _, why) = capture_words(&vec![Str::lit("--sort=unknown")], "");
assert_eq!(invc, 1);
assert!(why.contains("Valid arguments are:"));
assert_eq!(capture_words(&vec![Str::lit("--c")], "").0, 2);
assert_cap_ok(&vec![Str::lit("-r"), Str::lit("-t:"), Str::lit("-k1,1n")], "10:X\n02:a\n2:b\n1:z\n", "1:z\n2:b\n02:a\n10:X\n");
assert_cap_ok(&vec![Str::lit("-ru"), Str::lit("-t:"), Str::lit("-k1,1n")], "10:X\n02:a\n2:b\n1:z\n", "1:z\n02:a\n10:X\n");
assert_cap_ok(&vec![Str::lit("-r"), Str::lit("-t:"), Str::lit("-k1,1n"), Str::lit("-k2.1f,2.1")], "2:Z\n10:A\n2:a\n2:B\n", "2:a\n2:B\n2:Z\n10:A\n");
Ok(())
}
});
}

#[test]
fn exec_handles_broken_pipes_usage_faults_missing_inputs_late_open_errors_and_host_ram_probes() {
rt::testing::check(|| {
{
let _layer_216 = rt::tasks::deterministic();
let _layer_217 = rt::sys::SystemFs::provide();
let _layer_218 = rt::sys::SystemEnv::provide();
let _layer_219 = rt::sys::SystemProcess::provide();
let _layer_220 = rt::sys::signals::Test::provide();
let _layer_221 = FallbackDarwinHostMem::provide();

let td = rt::TempDir::with_prefix("bsort-faults")?;
let end_214__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_214: {
rt::Flow::Value({
let f = match td.join("in.txt") { Ok(v) => v, Err(e) => break 'defer_214 rt::Flow::Return(Err(e.into())) };
match rt::sys::write_text(&f, "b\na\n") { Ok(v) => v, Err(e) => break 'defer_214 rt::Flow::Return(Err(e.into())) };
{
let _layer_215 = rt::sys::stdio::BrokenPipe::provide();

let (code, caught) = exec_with_prog_status("hsort", &vec![f]);
assert!(caught == Some(rt::sys::SIGPIPE));
assert_eq!(code, 0);
assert_eq!(exec_words(&vec![Str::lit("--version")]), 0);
assert_eq!(exec_words(&vec![Str::lit("--help")]), 0);
}
assert_cap_err(&vec![Str::lit("-k0")], "", 2, "hsort: field number is zero: invalid field specification '0'\n");
assert_cap_err(&vec![Str::lit("-n"), Str::lit("-g")], "", 2, "hsort: options '-gn' are incompatible\n");
assert_cap_err(&vec![Str::lit("--nope")], "", 2, "hsort: unrecognized option '--nope'\nTry 'hsort --help' for more information.\n");
assert_cap_err(&vec![Str::lit("-c"), Str::lit("one"), Str::lit("two")], "", 2, "hsort: extra operand 'two' not allowed with -c\n");
let missing = match td.join("nope.txt") { Ok(v) => v, Err(e) => break 'defer_214 rt::Flow::Return(Err(e.into())) };
assert_cap_err(&vec![missing.clone()], "", 2, &rt::text(&[&"hsort: cannot read: ", &missing, &": No such file or directory\n"]));
let out_p = match td.join("out") { Ok(v) => v, Err(e) => break 'defer_214 rt::Flow::Return(Err(e.into())) };
match rt::sys::write_text(&out_p, "original\n") { Ok(v) => v, Err(e) => break 'defer_214 rt::Flow::Return(Err(e.into())) };
assert_eq!(capture_words(&vec![Str::lit("-S1K"), Str::lit("-o"), out_p.clone(), Str::lit("-"), missing], "a\nb\n").0, 2);
let after = match rt::sys::fs::read(&out_p) { Ok(v) => v, Err(e) => break 'defer_214 rt::Flow::Return(Err(e.into())) };
assert!(eq_bytes(&after, "original\n"));
})
};
td.close_quiet();
match end_214__ {
rt::Flow::Value(()) => {},
rt::Flow::Return(v) => return v,
}
}
{
let _layer_223 = rt::sys::SystemFs::provide();

{
let _layer_222 = SystemDarwinHostMem::provide();

let no_pct = cli_raw_of_words(&[Str::lit("-S"), Str::lit("64M")]);
let with_pct = cli_raw_of_words(&[Str::lit("-S"), Str::lit("50%")]);
assert_eq!(main_physical_bytes_raw(&no_pct), CLI_PHYS_BYTES);
assert!(main_physical_bytes_raw(&with_pct) >= 1_048_576);
Ok(())
}
}
});
}

#[test]
fn file_sinks_lazy_empty_input_o_preallocate_overlap_detection_and_output_paths_handle_in_place_writes_safely() {
rt::testing::check(|| {
{
let _layer_225 = rt::tasks::deterministic();
let _layer_226 = rt::sys::SystemFs::provide();
let _layer_227 = rt::sys::SystemEnv::provide();
let _layer_228 = rt::sys::SystemProcess::provide();
let _layer_229 = rt::sys::stdio::Capture::provide();

let td = rt::TempDir::with_prefix("bsort-io")?;
let end_224__ = 'defer_224: {
let empty_out = match td.join("empty.out") { Ok(v) => v, Err(e) => break 'defer_224 Err(e.into()) };
assert_cap_ok(&vec![Str::lit("-o"), empty_out.clone()], "", "");
assert_eq!((match rt::sys::fs::read(&empty_out) { Ok(v) => v, Err(e) => break 'defer_224 Err(e.into()) }).len() as u64, 0);
let f = match td.join("out.txt") { Ok(v) => v, Err(e) => break 'defer_224 Err(e.into()) };
match rt::sys::write_text(&f, "b\na\n") { Ok(v) => v, Err(e) => break 'defer_224 Err(e.into()) };
assert_cap_ok(&vec![Str::lit("-o"), f.clone(), f.clone()], "", "");
assert_eq!(&*(match rt::sys::fs::read_text(&f) { Ok(v) => v, Err(e) => break 'defer_224 Err(e.into()) }), "a\nb\n");
let src = match td.join("src.txt") { Ok(v) => v, Err(e) => break 'defer_224 Err(e.into()) };
let dst = match td.join("dst.txt") { Ok(v) => v, Err(e) => break 'defer_224 Err(e.into()) };
match rt::sys::write_text(&src, "c\na\nb\n") { Ok(v) => v, Err(e) => break 'defer_224 Err(e.into()) };
assert_cap_ok(&vec![Str::lit("-o"), dst.clone(), src.clone()], "", "");
assert_eq!(&*(match rt::sys::fs::read_text(&dst) { Ok(v) => v, Err(e) => break 'defer_224 Err(e.into()) }), "a\nb\nc\n");
assert_eq!(&*(match rt::sys::fs::read_text(&src) { Ok(v) => v, Err(e) => break 'defer_224 Err(e.into()) }), "c\na\nb\n");
let p = match td.join("early.txt") { Ok(v) => v, Err(e) => break 'defer_224 Err(e.into()) };
{
let mut f_sink = match io_sink_file_os(&os_path(&p)) { Ok(v) => v, Err(e) => break 'defer_224 Err(e.into()) };
{
let mut f_sink_scope__ = Scoped::new(f_sink, io_sink_close_quiet);
{
let f_sink = &mut *f_sink_scope__;
match io_sink_write(f_sink, b"kept\n") { Ok(v) => v, Err(e) => break 'defer_224 Err(e.into()) };
}
f_sink = f_sink_scope__.release();
}
match io_sink_finish(f_sink) { Ok(v) => v, Err(e) => break 'defer_224 Err(e.into()) };
}
assert_eq!(&*(match rt::sys::fs::read_text(&p) { Ok(v) => v, Err(e) => break 'defer_224 Err(e.into()) }), "kept\n");
match rt::sys::fs::remove(&p) { Ok(v) => v, Err(e) => break 'defer_224 Err(e.into()) };
let out_sink = io_sink_stdout();
match io_sink_finish(out_sink) { Ok(v) => v, Err(e) => break 'defer_224 Err(e.into()) };
assert_eq!(rt::sys::stdio::Capture::stdout_bytes().len() as u64, 0);
let mut pre_sink = io_sink_stdout();
{
let mut pre_sink_scope__ = Scoped::new(pre_sink, io_sink_close_quiet);
{
let pre_sink = &mut *pre_sink_scope__;
match io_sink_preallocate(pre_sink, 4_000_000) { Ok(v) => v, Err(e) => break 'defer_224 Err(e.into()) };
}
pre_sink = pre_sink_scope__.release();
}
io_sink_close_quiet(pre_sink);
let g = match td.join("early2.txt") { Ok(v) => v, Err(e) => break 'defer_224 Err(e.into()) };
{
let g_sink = match io_sink_file_os(&os_path(&g)) { Ok(v) => v, Err(e) => break 'defer_224 Err(e.into()) };
let mut g_sink_scope = Scoped::new(g_sink, io_sink_close_quiet);
let g_sink = &mut *g_sink_scope;
match io_sink_write(g_sink, b"drop\n") { Ok(v) => v, Err(e) => break 'defer_224 Err(e.into()) };
}
match rt::sys::fs::remove(&g) { Ok(v) => v, Err(e) => break 'defer_224 Err(e.into()) };
let same = match td.join("same.txt") { Ok(v) => v, Err(e) => break 'defer_224 Err(e.into()) };
let other = match td.join("other.txt") { Ok(v) => v, Err(e) => break 'defer_224 Err(e.into()) };
match rt::sys::write_text(&same, "b\na\n") { Ok(v) => v, Err(e) => break 'defer_224 Err(e.into()) };
match rt::sys::write_text(&other, "c\nd\n") { Ok(v) => v, Err(e) => break 'defer_224 Err(e.into()) };
let empty_paths: Vec<OsPath> = Vec::new();
let ts0 = Timestamp { ns: 0 };
let zero_dir = Stat { kind: FileKind::Dir, len: 0, modified: ts0, inode: 0, dev: 1, inode_hi: 0, mode: 0, changed: Timestamp { ns: 0 }, nlink: 0 };
let zero_file = Stat { kind: FileKind::File, len: 0, modified: ts0, inode: 0, dev: 1, inode_hi: 0, mode: 0, changed: Timestamp { ns: 0 }, nlink: 0 };
let id42 = Stat { kind: FileKind::File, len: 0, modified: ts0, inode: 42, dev: 1, inode_hi: 0, mode: 0, changed: Timestamp { ns: 0 }, nlink: 0 };
assert!(!io_stats_may_alias(zero_dir, zero_dir));
assert!(io_stats_may_alias(zero_file, zero_file));
assert!(io_stats_may_alias(id42, id42));
assert!(!io_stats_may_alias(id42, Stat { dev: 2, ..id42 }));
assert!(!io_stats_may_alias(Stat { inode_hi: 1, ..id42 }, Stat { inode_hi: 2, ..id42 }));
assert!(io_stats_may_alias(Stat { inode_hi: 7, ..zero_file }, Stat { inode_hi: 7, ..zero_file }));
assert!(io_output_overlaps_inputs_os(&os_path(&same), &vec![os_path(&same)]));
assert!(!io_output_overlaps_inputs_os(&os_path(&same), &vec![os_path(&other)]));
assert!(!io_output_overlaps_inputs_os(&os_path(&same), &empty_paths));
Ok(())
};
td.close_quiet();
end_224__
}
});
}

#[test]
fn streaming_o_over_input_preserves_inode_mode_hardlinks_symlinks_and_works_in_read_only_parent() {
rt::testing::check(|| {
{
let _layer_232 = rt::tasks::deterministic();
let _layer_233 = rt::sys::SystemFs::provide();
let _layer_234 = rt::sys::SystemEnv::provide();
let _layer_235 = rt::sys::SystemProcess::provide();

let td = rt::TempDir::with_prefix("bsort-inode")?;
let end_230__ = 'defer_230: {
let tmpdir = match make_tmp_sub(&td, "tmp") { Ok(v) => v, Err(e) => break 'defer_230 Err(e.into()) };
let (unsorted, sorted) = make_spill_text(6_000);
let f = match td.join("data.txt") { Ok(v) => v, Err(e) => break 'defer_230 Err(e.into()) };
let hl = match td.join("data.hl") { Ok(v) => v, Err(e) => break 'defer_230 Err(e.into()) };
match rt::sys::write_text(&f, &unsorted) { Ok(v) => v, Err(e) => break 'defer_230 Err(e.into()) };
assert!(run_tool("chmod", &[Str::lit("600"), f.clone()]));
match rt::os::link(&f, &hl) { Ok(v) => v, Err(e) => break 'defer_230 Err(e.into()) };
let st_before = match rt::sys::fs::stat(&f) { Ok(v) => v, Err(e) => break 'defer_230 Err(e.into()) };
assert_eq!((st_before.mode & 511), 384);
match assert_in_place_run(InPlaceOp::Spill, &f, &f, st_before.inode, &tmpdir, &f, ModeCheck::Private600, &sorted) { Ok(v) => v, Err(e) => break 'defer_230 Err(e.into()) };
assert_eq!((match rt::sys::fs::stat(&hl) { Ok(v) => v, Err(e) => break 'defer_230 Err(e.into()) }).inode, st_before.inode);
assert_eq!(&*(match rt::sys::fs::read_text(&hl) { Ok(v) => v, Err(e) => break 'defer_230 Err(e.into()) }), &*sorted);
match assert_in_place_run(InPlaceOp::Merge, &hl, &f, st_before.inode, &tmpdir, &f, ModeCheck::Private600, &sorted) { Ok(v) => v, Err(e) => break 'defer_230 Err(e.into()) };
assert_eq!((match rt::sys::fs::stat(&hl) { Ok(v) => v, Err(e) => break 'defer_230 Err(e.into()) }).inode, st_before.inode);
let tgt = match td.join("sym_tgt.txt") { Ok(v) => v, Err(e) => break 'defer_230 Err(e.into()) };
let sl = match td.join("sym_link") { Ok(v) => v, Err(e) => break 'defer_230 Err(e.into()) };
match rt::sys::write_text(&tgt, &unsorted) { Ok(v) => v, Err(e) => break 'defer_230 Err(e.into()) };
assert!(run_tool("ln", &[Str::lit("-s"), tgt.clone(), sl.clone()]));
let tgt_ino = (match rt::sys::fs::stat(&tgt) { Ok(v) => v, Err(e) => break 'defer_230 Err(e.into()) }).inode;
let tgt_hl = match td.join("sym_tgt.hl") { Ok(v) => v, Err(e) => break 'defer_230 Err(e.into()) };
match rt::os::link(&tgt, &tgt_hl) { Ok(v) => v, Err(e) => break 'defer_230 Err(e.into()) };
assert!(io_output_overlaps_inputs_os(&os_path(&sl), &vec![os_path(&tgt_hl)]));
match assert_in_place_run(InPlaceOp::Spill, &sl, &sl, tgt_ino, &tmpdir, &tgt, ModeCheck::Any, &sorted) { Ok(v) => v, Err(e) => break 'defer_230 Err(e.into()) };
assert!(matches!((match rt::sys::fs::stat(&sl) { Ok(v) => v, Err(e) => break 'defer_230 Err(e.into()) }).kind, FileKind::Symlink));
match assert_in_place_run(InPlaceOp::Merge, &sl, &sl, tgt_ino, &tmpdir, &tgt, ModeCheck::Any, &sorted) { Ok(v) => v, Err(e) => break 'defer_230 Err(e.into()) };
assert!(matches!((match rt::sys::fs::stat(&sl) { Ok(v) => v, Err(e) => break 'defer_230 Err(e.into()) }).kind, FileKind::Symlink));
let rodir = match td.join("rodir") { Ok(v) => v, Err(e) => break 'defer_230 Err(e.into()) };
match rt::sys::fs::create_dir(&rodir) { Ok(v) => v, Err(e) => break 'defer_230 Err(e.into()) };
let end_231__ = 'defer_231: {
let rof = rt::path::join(&rodir, "item.txt");
match rt::sys::write_text(&rof, &unsorted) { Ok(v) => v, Err(e) => break 'defer_231 Err(e.into()) };
let rof_ino = (match rt::sys::fs::stat(&rof) { Ok(v) => v, Err(e) => break 'defer_231 Err(e.into()) }).inode;
assert!(run_tool("chmod", &[Str::lit("555"), rodir.clone()]));
match assert_in_place_run(InPlaceOp::Spill, &rof, &rof, rof_ino, &tmpdir, &rof, ModeCheck::Any, &sorted) { Ok(v) => v, Err(e) => break 'defer_231 Err(e.into()) };
match assert_in_place_run(InPlaceOp::Merge, &rof, &rof, rof_ino, &tmpdir, &rof, ModeCheck::Any, &sorted) { Ok(v) => v, Err(e) => break 'defer_231 Err(e.into()) };
Ok(())
};
let _ = run_tool("chmod", &[Str::lit("755"), rodir.clone()]);
end_231__
};
td.close_quiet();
end_230__
}
});
}

#[test]
fn merge_and_external_sort_spill_match_sorted_output_and_leave_temp_directories_clean() {
rt::testing::check(|| {
{
let _layer_237 = rt::tasks::deterministic();
let _layer_238 = rt::sys::SystemFs::provide();
let _layer_239 = rt::sys::SystemEnv::provide();
let _layer_240 = rt::sys::SystemProcess::provide();

let td = rt::TempDir::with_prefix("bsort-ext")?;
let end_236__ = 'defer_236: {
let ma = match td.join("ma.txt") { Ok(v) => v, Err(e) => break 'defer_236 Err(e.into()) };
let mb = match td.join("mb.txt") { Ok(v) => v, Err(e) => break 'defer_236 Err(e.into()) };
match rt::sys::write_text(&ma, "a\nc\n") { Ok(v) => v, Err(e) => break 'defer_236 Err(e.into()) };
match rt::sys::write_text(&mb, "b\nd\n") { Ok(v) => v, Err(e) => break 'defer_236 Err(e.into()) };
assert_cap_ok(&vec![Str::lit("-m"), ma, mb], "", "a\nb\nc\nd\n");
let tmp1 = match make_tmp_sub(&td, "tmp1") { Ok(v) => v, Err(e) => break 'defer_236 Err(e.into()) };
let asc200 = match rt::bytes_into_str(make_u64_lines(1, 201, RowOrder::Asc, 0, LineEnd::Final)) { Ok(v) => v, Err(e) => break 'defer_236 Err(e.into()) };
assert_cap_ok(&vec![Str::lit("-n"), Str::lit("-S"), Str::lit("1K"), Str::lit("-T"), tmp1.clone()], &asc200, &asc200);
assert_eq!((match rt::sys::fs::list(&tmp1) { Ok(v) => v, Err(e) => break 'defer_236 Err(e.into()) }).len() as u64, 0);
let rev100 = match rt::bytes_into_str(make_u64_lines(1, 101, RowOrder::Desc, 0, LineEnd::Final)) { Ok(v) => v, Err(e) => break 'defer_236 Err(e.into()) };
let want100 = match rt::bytes_into_str(make_u64_lines(1, 101, RowOrder::Asc, 0, LineEnd::Final)) { Ok(v) => v, Err(e) => break 'defer_236 Err(e.into()) };
assert_cap_ok(&vec![Str::lit("-n"), Str::lit("-S"), Str::lit("1K"), Str::lit("-T"), tmp1.clone()], &rev100, &want100);
assert_eq!((match rt::sys::fs::list(&tmp1) { Ok(v) => v, Err(e) => break 'defer_236 Err(e.into()) }).len() as u64, 0);
let mf_dir = match make_tmp_sub(&td, "mfiles") { Ok(v) => v, Err(e) => break 'defer_236 Err(e.into()) };
let fa = rt::path::join(&mf_dir, "a.txt");
let fb = rt::path::join(&mf_dir, "b.txt");
let first = make_u64_lines(1, 151, RowOrder::Asc, 0, LineEnd::Final);
let second = make_u64_lines(151, 301, RowOrder::Asc, 0, LineEnd::Bare);
let want300 = match rt::bytes_into_str(make_u64_lines(1, 301, RowOrder::Asc, 0, LineEnd::Final)) { Ok(v) => v, Err(e) => break 'defer_236 Err(e.into()) };
match write_raw(&fa, &first) { Ok(v) => v, Err(e) => break 'defer_236 Err(e.into()) };
match write_raw(&fb, &second) { Ok(v) => v, Err(e) => break 'defer_236 Err(e.into()) };
assert_cap_ok(&vec![Str::lit("-n"), Str::lit("-S"), Str::lit("1K"), Str::lit("-T"), mf_dir.clone(), fa, fb], "", &want300);
assert_eq!((match rt::sys::fs::list(&mf_dir) { Ok(v) => v, Err(e) => break 'defer_236 Err(e.into()) }).len() as u64, 2);
Ok(())
};
td.close_quiet();
end_236__
}
});
}

#[test]
fn tournament_deduplication_keeps_first_occurrence_and_repeated_stdin_reads_once() {
rt::testing::check(|| {
{
let _layer_245 = rt::tasks::deterministic();
let _layer_246 = rt::sys::SystemFs::provide();
let _layer_247 = rt::sys::SystemEnv::provide();
let _layer_248 = rt::sys::SystemProcess::provide();

let td = rt::TempDir::with_prefix("bsort-dedup")?;
let end_241__ = 'defer_241: {
let mut inp40 = Bytes::with_capacity(800_000);
for i in 0u64..40_000 {
rt::push_bytes(&mut inp40, "common-prefix-".as_bytes());
rt::bytes::bytes_::push_u64(&mut inp40, 9 - (i % 10));
rt::push_byte(&mut inp40, b':');
rt::bytes::bytes_::push_u64(&mut inp40, i);
rt::push_byte(&mut inp40, b'\n');
}
let mut want40 = Bytes::with_capacity(256);
for i in 0u64..10 {
rt::push_bytes(&mut want40, "common-prefix-".as_bytes());
rt::bytes::bytes_::push_u64(&mut want40, i);
rt::push_byte(&mut want40, b':');
rt::bytes::bytes_::push_u64(&mut want40, 9 - i);
rt::push_byte(&mut want40, b'\n');
}
let inp40_s = match rt::bytes_into_str(inp40) { Ok(v) => v, Err(e) => break 'defer_241 Err(e.into()) };
let want40_s = match rt::bytes_into_str(want40) { Ok(v) => v, Err(e) => break 'defer_241 Err(e.into()) };
{
let _layer_244 = rt::tasks::deterministic();

assert_cap_ok_width(4, &vec![Str::lit("--parallel=4"), Str::lit("-u"), Str::lit("-t:"), Str::lit("-k1,1")], &inp40_s, &want40_s);
}
assert_cap_ok(&vec![Str::lit("-S8K"), Str::lit("--batch-size=3"), Str::lit("-u"), Str::lit("-t:"), Str::lit("-k1,1")], &inp40_s, &want40_s);
let sin = make_u64_lines(1, 10_001, RowOrder::Asc, 6, LineEnd::Final);
let sin_s = match bytes_to_str(&sin) { Ok(v) => v, Err(e) => break 'defer_241 Err(e.into()) };
assert_cap_ok(&vec![Str::lit("-m"), Str::lit("-"), Str::lit("-")], &sin_s, &sin_s);
let extra = match td.join("extra.txt") { Ok(v) => v, Err(e) => break 'defer_241 Err(e.into()) };
match rt::sys::write_text(&extra, "000000\n999999\n") { Ok(v) => v, Err(e) => break 'defer_241 Err(e.into()) };
let mut swant = bytes_from_str("000000\n");
rt::push_bytes(&mut swant, &sin);
rt::push_bytes(&mut swant, "999999\n".as_bytes());
let swant_s = match rt::bytes_into_str(swant) { Ok(v) => v, Err(e) => break 'defer_241 Err(e.into()) };
assert_cap_ok(&vec![Str::lit("-m"), Str::lit("-"), extra.clone(), Str::lit("-")], &sin_s, &swant_s);
assert_cap_ok(&vec![Str::lit("-m"), Str::lit("--batch-size=2"), Str::lit("-"), extra, Str::lit("-")], &sin_s, &swant_s);
Ok(())
};
td.close_quiet();
end_241__
}
});
}

#[test]
fn signal_watcher_exit_codes_interruption_propagation_deferred_temp_removal_and_target_preservation() {
rt::testing::check(|| {
for &(sig, code) in [(Signal::Int, rt::os::SIGINT), (Signal::Term, rt::os::SIGTERM), (Signal::Hup, rt::os::SIGHUP)].iter() {
assert_eq!(main_signal_exit(sig), (128 + code) as u8);
}
{
let _layer_257 = rt::tasks::deterministic();
let _layer_258 = rt::sys::SystemFs::provide();
let _layer_259 = rt::sys::SystemEnv::provide();
let _layer_260 = rt::sys::SystemProcess::provide();
let _layer_261 = rt::sys::signals::Test::provide();
let _layer_262 = rt::sys::stdio::Capture::provide();

let td = rt::TempDir::with_prefix("bsort-sig")?;
let end_250__ = 'defer_250: {
let tmpdir = match make_tmp_sub(&td, "tmp") { Ok(v) => v, Err(e) => break 'defer_250 Err(e.into()) };
let watch = main_open_signals();
let mut watch_scope = Scoped::new(watch, sig_close_quiet);
let watch = &mut *watch_scope;
let opts = match parse_args(&vec![Str::lit("-S"), Str::lit("64K"), Str::lit("-T"), tmpdir.clone(), Str::lit("--batch-size"), Str::lit("2")]) { Ok(v) => v, Err(e) => break 'defer_250 Err(e.into()) };
let mut temps = ext_temp_set(&opts);
{
let end_251__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_251: {
rt::Flow::Value({
match ext_write_run(b"b\na\n", &opts, 1, EXT_PAR_SPILL_MIN, &mut temps, watch) { Ok(v) => v, Err(e) => break 'defer_251 rt::Flow::Return(Err(e.into())) };
match ext_write_run(b"d\nc\n", &opts, 1, EXT_PAR_SPILL_MIN, &mut temps, watch) { Ok(v) => v, Err(e) => break 'defer_251 rt::Flow::Return(Err(e.into())) };
match ext_write_run(b"f\ne\n", &opts, 1, EXT_PAR_SPILL_MIN, &mut temps, watch) { Ok(v) => v, Err(e) => break 'defer_251 rt::Flow::Return(Err(e.into())) };
assert_eq!((match rt::sys::fs::list(&tmpdir) { Ok(v) => v, Err(e) => break 'defer_251 rt::Flow::Return(Err(e.into())) }).len() as u64, 3);
rt::sys::signals::Test::inject(Signal::Term);
let sink = io_sink_stdout();
let mut sink_scope = Scoped::new(sink, io_sink_close_quiet);
let sink = &mut *sink_scope;
assert!((match 'try_252: {
let queued = rt::clone_vec(&temps.names);
match ext_merge_queue(queued, &opts, &mut temps, sink, watch) { Ok(v) => v, Err(e) => break 'try_252 Err(e) };
Ok(false)
} { Ok(v) => v, Err(SortFault::Interrupted(sig)) => sig == Signal::Term, Err(fault) => break 'defer_251 rt::Flow::Return(Err(fault.into())), }));
})
};
ext_remove_files(&temps);
match end_251__ {
rt::Flow::Value(()) => {},
rt::Flow::Return(v) => break 'defer_250 v,
}
}
assert_eq!((match rt::sys::fs::list(&tmpdir) { Ok(v) => v, Err(e) => break 'defer_250 Err(e.into()) }).len() as u64, 0);
let in_f = match td.join("in.txt") { Ok(v) => v, Err(e) => break 'defer_250 Err(e.into()) };
match rt::sys::write_text(&in_f, "c\nb\na\n") { Ok(v) => v, Err(e) => break 'defer_250 Err(e.into()) };
let ext_opts = match parse_args(&vec![Str::lit("-S"), Str::lit("64K"), Str::lit("-T"), tmpdir.clone(), in_f]) { Ok(v) => v, Err(e) => break 'defer_250 Err(e.into()) };
rt::sys::signals::Test::inject(Signal::Hup);
let sink2 = io_sink_stdout();
let mut sink2_scope = Scoped::new(sink2, io_sink_close_quiet);
let sink2 = &mut *sink2_scope;
assert!((match 'try_253: {
{
let _layer_254 = FallbackDarwinHostMem::provide();

match ext_sort_external(&ext_opts, None, sink2, watch) { Ok(v) => v, Err(e) => break 'try_253 Err(e) }
}
Ok(false)
} { Ok(v) => v, Err(SortFault::Interrupted(sig)) => sig == Signal::Hup, Err(fault) => break 'defer_250 Err(fault.clone().into()), }));
assert_eq!((match rt::sys::fs::list(&tmpdir) { Ok(v) => v, Err(e) => break 'defer_250 Err(e.into()) }).len() as u64, 0);
let staged = match td.join("staged.tmp") { Ok(v) => v, Err(e) => break 'defer_250 Err(e.into()) };
let target = match td.join("target.txt") { Ok(v) => v, Err(e) => break 'defer_250 Err(e.into()) };
match rt::sys::write_text(&staged, "a\nb\n") { Ok(v) => v, Err(e) => break 'defer_250 Err(e.into()) };
match rt::sys::write_text(&target, "orig\n") { Ok(v) => v, Err(e) => break 'defer_250 Err(e.into()) };
let orig_id = (match rt::sys::fs::stat(&target) { Ok(v) => v, Err(e) => break 'defer_250 Err(e.into()) }).file_id();
assert!(matches!(orig_id, Some(_)));
rt::sys::signals::Test::inject(Signal::Int);
assert!((match {
let end_256__: rt::Flow<_, std::convert::Infallible, _, std::convert::Infallible> = 'defer_256: {
rt::Flow::Value({
match main_copy_in_place_os(&os_path(&staged), &os_path(&target), watch) { Ok(v) => v, Err(e) => break 'defer_256 rt::Flow::Fail(e) };
Ok(false)
})
};
let _ = rt::sys::fs::remove(&staged);
match end_256__ {
rt::Flow::Value(v) => v,
rt::Flow::Fail(e) => Err(e),
}
} { Ok(v) => v, Err(SortFault::Interrupted(sig)) => sig == Signal::Int, Err(fault) => break 'defer_250 Err(fault.into()), }));
assert!(!(match rt::sys::fs::exists(&staged) { Ok(v) => v, Err(e) => break 'defer_250 Err(e.into()) }));
assert!((match rt::sys::fs::stat(&target) { Ok(v) => v, Err(e) => break 'defer_250 Err(e.into()) }).file_id() == orig_id);
assert_eq!(&*(match rt::sys::fs::read_text(&target) { Ok(v) => v, Err(e) => break 'defer_250 Err(e.into()) }), "orig\n");
Ok(())
};
td.close_quiet();
end_250__
}
});
}

#[test]
fn external_merge_plain_loser_tree_and_reader_guards_handle_dead_heads_0xff_and_invalid_bounds() {
rt::testing::check(|| {
{
let _layer_269 = rt::sys::SystemFs::provide();
let _layer_270 = rt::sys::stdio::Capture::provide();
let _layer_271 = rt::sys::signals::Test::provide();

let dead = ext_head_dead();
let ff_live = run_head(u64::MAX, 0);
let empty_rs: Vec<RunReader> = Vec::new();
let mut empty_rs_scope = Scoped::new(empty_rs, ext_close_readers);
let empty_rs = &mut *empty_rs_scope;
for &rev in [false, true].iter() {
assert!(ext_plain_loses(dead, ff_live, empty_rs, rev));
assert!(!ext_plain_loses(ff_live, dead, empty_rs, rev));
}
assert!(ext_plain_loses(dead, dead, empty_rs, false));
assert!(ext_plain_loses(run_head(7, 5), run_head(7, 2), empty_rs, false));
assert!(!ext_plain_loses(run_head(7, 2), run_head(7, 5), empty_rs, false));
let rs: Vec<RunReader> = Vec::new();
let mut rs_scope = Scoped::new(rs, ext_close_readers);
let rs = &mut *rs_scope;
push_stdin_bytes(b"", 0, 0, 0, rs);
push_stdin_bytes(b"\x00", 0, 1, 1, rs);
for &(a, b, rev, want) in [(0u64, 1u64, false, false), (1, 0, false, true), (0, 1, true, true), (0, 0, false, false)].iter() {
assert!(ext_plain_loses(run_head(0, a), run_head(0, b), rs, rev) == want);
}
let bad_rs: Vec<RunReader> = Vec::new();
let mut bad_rs_scope = Scoped::new(bad_rs, ext_close_readers);
let bad_rs = &mut *bad_rs_scope;
for (s, lo, hi) in [(Str::lit("ab\n"), 5u64, 2u64), (Str::lit("cd\n"), 0, 99), (Str::lit("ef\n"), 0, 2), (Str::lit("gh\n"), 0, 99)].iter() {
bad_rs.push(stdin_reader(bytes_from_str(s), *lo, *hi, 0));
}
for &(a, b, rev, want) in [(0u64, 1u64, false, false), (1, 0, true, true), (2, 0, false, true), (2, 1, true, true), (2, 3, false, false)].iter() {
assert!(ext_plain_loses(run_head(1, a), run_head(1, b), bad_rs, rev) == want);
}
let oob_rs: Vec<RunReader> = Vec::new();
let mut oob_rs_scope = Scoped::new(oob_rs, ext_close_readers);
let oob_rs = &mut *oob_rs_scope;
oob_rs.push(stdin_reader(bytes_from_str("hi\n"), 0, 0, 999));
let watch: Option<SignalWatcher> = None;
let mut watch_scope = Scoped::new(watch, sig_close_quiet);
let watch = &mut *watch_scope;
assert_eq!(ext_advance_plain_slow(&mut oob_rs[0], 0, b'\n', 0, 64, watch)?.slot, EXT_DEAD);
let rs2: Vec<RunReader> = Vec::new();
let mut rs2_scope = Scoped::new(rs2, ext_close_readers);
let rs2 = &mut *rs2_scope;
push_stdin_bytes(b"\n\xff\xff\xff\xff\xff\xff\xff\xff\n", 0, 0, 0, rs2);
push_stdin_bytes(b"mid\n\xff\xff\xff\xff\xff\xff\xff\xff\n", 0, 0, 0, rs2);
let mut sink = io_sink_stdout();
{
let mut sink_scope__ = Scoped::new(sink, io_sink_close_quiet);
{
let sink = &mut *sink_scope__;
let empty_heads: [RunHead; 0] = [];
let rs_heads: [RunHead; 2] = [dead, dead];
let opts = parse_args(&Vec::new())?;
for &k in [0u64, 2].iter() {
ext_merge_plain_loop(rs, &empty_heads, k, &opts, 64, sink, watch)?;
}
for &k in [1u64, 65, 3].iter() {
ext_merge_plain_loop(rs, &rs_heads, k, &opts, 64, sink, watch)?;
}
ext_merge_plain_loop(rs, &[run_head(0, 99), dead], 2, &opts, 64, sink, watch)?;
let rs_bad: Vec<RunReader> = Vec::new();
let mut rs_bad_scope = Scoped::new(rs_bad, ext_close_readers);
let rs_bad = &mut *rs_bad_scope;
rs_bad.push(stdin_reader(Bytes::new(), 2, 1, 0));
rs_bad.push(stdin_reader(Bytes::new(), 0, 9, 0));
ext_merge_plain_loop(rs_bad, &[run_head(0, 0), run_head(0, 1)], 2, &opts, 64, sink, watch)?;
let h0 = ext_advance_plain_slow(&mut rs2[0], 0, b'\n', 0, 64, watch)?;
let h1 = ext_advance_plain_slow(&mut rs2[1], 1, b'\n', 0, 64, watch)?;
ext_merge_plain_loop(rs2, &[h0, h1], 2, &parse_args(&vec![Str::lit("-u")])?, 64, sink, watch)?;
}
sink = sink_scope__.release();
}
io_sink_finish(sink)?;
let got = rt::sys::stdio::Capture::stdout_bytes();
assert_eq!(got.len() as u64, 14);
assert!(&got == b"\nmid\n\xff\xff\xff\xff\xff\xff\xff\xff\n");
Ok(())
}
});
}

#[test]
fn mapped_passthrough_handles_sparse_and_oversized_z_records_and_declines_before_touching_output() {
rt::testing::check(|| {
{
let _layer_275 = rt::sys::SystemFs::provide();
let _layer_276 = rt::sys::SystemEnv::provide();
let _layer_277 = rt::sys::SystemStdio::provide();
let _layer_278 = rt::sys::SystemProcess::provide();
let _layer_279 = rt::sys::signals::Live::provide();
let _layer_280 = FallbackDarwinHostMem::provide();

let td = rt::TempDir::with_prefix("bsort-map")?;
let end_272__ = 'defer_272: {
let input = match td.join("input") { Ok(v) => v, Err(e) => break 'defer_272 Err(e.into()) };
let output = match td.join("output") { Ok(v) => v, Err(e) => break 'defer_272 Err(e.into()) };
let opts = match parse_args(&vec![Str::lit("-z"), Str::lit("-o"), output.clone(), input.clone()]) { Ok(v) => v, Err(e) => break 'defer_272 Err(e.into()) };
let limits = RunLimits { work: 1024, per_line: 32, delim: 0 };
let payload = rt::text::repeat("middle\n", 300);
match rt::sys::write_text(&input, &rt::text(&[&"z\0", &payload, &"\0a"])) { Ok(v) => v, Err(e) => break 'defer_272 Err(e.into()) };
assert!((match main_mapped(&opts, limits) { Ok(v) => v, Err(e) => break 'defer_272 Err(e.into()) }));
let got = match rt::sys::fs::read(&output) { Ok(v) => v, Err(e) => break 'defer_272 Err(e.into()) };
assert!(eq_bytes(&got, &rt::text(&[&"a\0", &payload, &"\0z\0"])));
match rt::sys::write_text(&input, &rt::text::repeat("x\0", RDX_PAR_MIN + 1)) { Ok(v) => v, Err(e) => break 'defer_272 Err(e.into()) };
assert!(!(match main_mapped(&opts, limits) { Ok(v) => v, Err(e) => break 'defer_272 Err(e.into()) }));
let after = match rt::sys::fs::read(&output) { Ok(v) => v, Err(e) => break 'defer_272 Err(e.into()) };
assert!(&got == &after);
let mut body = Bytes::with_capacity((MAIN_MMAP_MIN + 64) as usize);
while (body.len() as u64) < MAIN_MMAP_MIN + 16 {
rt::push_bytes(&mut body, "line-inside-nul-record\n0123456789abcdef\n".as_bytes());
}
let body_len = body.len() as u64;
let f_in = match td.join("rec.bin") { Ok(v) => v, Err(e) => break 'defer_272 Err(e.into()) };
let f_out = match td.join("out.bin") { Ok(v) => v, Err(e) => break 'defer_272 Err(e.into()) };
match write_raw(&f_in, &body) { Ok(v) => v, Err(e) => break 'defer_272 Err(e.into()) };
assert_eq!(exec_words(&vec![Str::lit("-z"), Str::lit("-S1K"), Str::lit("-o"), f_out.clone(), f_in.clone()]), 0);
let got1 = match rt::sys::fs::read(&f_out) { Ok(v) => v, Err(e) => break 'defer_272 Err(e.into()) };
assert_eq!(got1.len() as u64, body_len + 1);
assert_eq!(got1[body_len as usize], 0);
assert_eq!(rt::bytes::count_byte(&got1, 0), 1);
assert!(&(&got1)[..body_len as usize] == &body);
let f_out2 = match td.join("out2.bin") { Ok(v) => v, Err(e) => break 'defer_272 Err(e.into()) };
rt::push_byte(&mut body, 0);
match write_raw(&f_in, &body) { Ok(v) => v, Err(e) => break 'defer_272 Err(e.into()) };
assert_eq!(exec_words(&vec![Str::lit("-z"), Str::lit("-S1K"), Str::lit("-o"), f_out2.clone(), f_in.clone()]), 0);
let got2 = match rt::sys::fs::read(&f_out2) { Ok(v) => v, Err(e) => break 'defer_272 Err(e.into()) };
assert_eq!(got2.len() as u64, body_len + 1);
assert!(&got2 == &body);
rt::push_byte(&mut body, b'a');
match write_raw(&f_in, &body) { Ok(v) => v, Err(e) => break 'defer_272 Err(e.into()) };
match rt::sys::write_text(&f_out, "untouched\n") { Ok(v) => v, Err(e) => break 'defer_272 Err(e.into()) };
let opts_two = match cli_parse_args("hsort", &vec![Str::lit("-z"), Str::lit("-S1K"), Str::lit("-o"), f_out.clone(), f_in.clone()], 0, CliContext { physical: CLI_PHYS_BYTES, max_batch: 1018 }) { Ok(v) => v, Err(e) => break 'defer_272 Err(e.into()) };
assert!(!(match main_mapped(&opts_two, ext_limits(&opts_two, EXT_MAX_CHUNK)) { Ok(v) => v, Err(e) => break 'defer_272 Err(e.into()) }));
let untouched = match rt::sys::fs::read(&f_out) { Ok(v) => v, Err(e) => break 'defer_272 Err(e.into()) };
assert!(eq_bytes(&untouched, "untouched\n"));
// Explicit -S keeps the 32 B/line two-plane charge across worker counts, and tiny -S
// keeps work >= per_line + 1 (no u64 underflow in main_mapped).
let lim_cases: Vec<(Str, Str, u64, u64)> = vec![(Str::lit("--batch-size=2"), Str::lit("--parallel=1"), 32, 62), (Str::lit("--batch-size=4"), Str::lit("--parallel=8"), 32, 126), (Str::lit("--batch-size=8"), Str::lit("--parallel=8"), 32, 254), (Str::lit("--batch-size=8"), Str::lit("--parallel=32"), 32, 254)];
for (batch_flag, par_flag, want_per_line, want_work) in lim_cases.iter() {
let lo = match cli_parse_args("hsort", &vec![Str::lit("-S"), Str::lit("1b"), rt::owned(&batch_flag), rt::owned(&par_flag)], 0, CliContext { physical: CLI_PHYS_BYTES, max_batch: 1018 }) { Ok(v) => v, Err(e) => break 'defer_272 Err(e.into()) };
let got_lim = ext_limits(&lo, EXT_MAX_CHUNK);
assert!(got_lim.per_line == *want_per_line && got_lim.work == *want_work);
}
let mut opts_floor = match cli_parse_args("hsort", &vec![Str::lit("-S"), Str::lit("1b"), Str::lit("--parallel=8")], 0, CliContext { physical: CLI_PHYS_BYTES, max_batch: 1018 }) { Ok(v) => v, Err(e) => break 'defer_272 Err(e.into()) };
opts_floor.batch_size = 1;
assert_eq!(ext_limits(&opts_floor, EXT_MAX_CHUNK).work, 33);
assert_eq!(ext_limits(&opts_floor, 0).work, 33);
let mut opts_huge = match cli_parse_args("hsort", &vec![Str::lit("-S"), Str::lit("1b"), Str::lit("--parallel=8")], 0, CliContext { physical: CLI_PHYS_BYTES, max_batch: 1018 }) { Ok(v) => v, Err(e) => break 'defer_272 Err(e.into()) };
opts_huge.batch_size = u64::MAX;
assert_eq!(ext_limits(&opts_huge, EXT_MAX_CHUNK).work, EXT_MAX_CHUNK);
assert!(EXT_MAX_CHUNK < u32::MAX as u64);
let opts_4g = match cli_parse_args("hsort", &vec![Str::lit("-S"), Str::lit("4G"), Str::lit("--parallel=8")], 0, CliContext { physical: CLI_PHYS_BYTES, max_batch: 1018 }) { Ok(v) => v, Err(e) => break 'defer_272 Err(e.into()) };
let lim_4g = ext_limits(&opts_4g, EXT_MAX_CHUNK);
assert!(lim_4g.per_line == 32 && lim_4g.work > EXT_BASE_CHUNK && lim_4g.work <= EXT_MAX_CHUNK);
assert!(ext_limits(&opts_4g, 1_073_741_824).work <= 1_073_741_824);
assert_eq!(ext_read_window(&opts_4g, 16), EXT_WINDOW_MERGE);
assert_eq!(ext_read_window(&opts_4g, u64::MAX), rt::sys::READ_SPARE);
let opts_tiny = match cli_parse_args("hsort", &vec![Str::lit("-z"), Str::lit("-S"), Str::lit("1b"), Str::lit("--batch-size=4"), Str::lit("--parallel=8"), Str::lit("-o"), f_out.clone(), f_in.clone()], 0, CliContext { physical: CLI_PHYS_BYTES, max_batch: 1018 }) { Ok(v) => v, Err(e) => break 'defer_272 Err(e.into()) };
assert!(!(match main_mapped(&opts_tiny, ext_limits(&opts_tiny, EXT_MAX_CHUNK)) { Ok(v) => v, Err(e) => break 'defer_272 Err(e.into()) }));
assert!(!(match main_mapped(&opts_tiny, RunLimits { work: 30, per_line: 128, delim: 0 }) { Ok(v) => v, Err(e) => break 'defer_272 Err(e.into()) }));
assert!(eq_bytes(&match rt::sys::fs::read(&f_out) { Ok(v) => v, Err(e) => break 'defer_272 Err(e.into()) }, "untouched\n"));
assert_eq!(exec_words(&vec![Str::lit("-z"), Str::lit("-S"), Str::lit("1b"), Str::lit("--batch-size=4"), Str::lit("--parallel=8"), Str::lit("-T"), td.path(), Str::lit("-o"), f_out.clone(), f_in.clone()]), 0);
let got_tiny = match rt::sys::fs::read(&f_out) { Ok(v) => v, Err(e) => break 'defer_272 Err(e.into()) };
assert!(got_tiny.len() as u64 == body_len + 3 && got_tiny[0] == b'a' && got_tiny[1] == 0);
assert!(&(&got_tiny)[2..(body_len + 2) as usize] == &(&body)[..body_len as usize] && got_tiny[(body_len + 2) as usize] == 0);
match rt::sys::write_text(&f_out, "untouched\n") { Ok(v) => v, Err(e) => break 'defer_272 Err(e.into()) };
assert_eq!(exec_words(&vec![Str::lit("-z"), Str::lit("-S1K"), Str::lit("-T"), td.path(), Str::lit("-o"), f_out.clone(), f_in]), 0);
let got3 = match rt::sys::fs::read(&f_out) { Ok(v) => v, Err(e) => break 'defer_272 Err(e.into()) };
assert_eq!(got3.len() as u64, body_len + 3);
assert_eq!(got3[0], b'a');
assert_eq!(got3[1], 0);
assert!(&(&got3)[2..(body_len + 2) as usize] == &(&body)[..body_len as usize]);
assert_eq!(got3[(body_len + 2) as usize], 0);
Ok(())
};
td.close_quiet();
end_272__
}
});
}

#[test]
fn presorted_and_reversed_fast_paths_cover_1t_parallel_boundary_inversions_and_4_mib_reverse_emit() {
rt::testing::check(|| {
{
let _layer_286 = rt::sys::SystemFs::provide();
let _layer_287 = rt::sys::SystemEnv::provide();
let _layer_288 = rt::sys::SystemProcess::provide();

let td = rt::TempDir::with_prefix("bsort-fast")?;
let end_281__ = 'defer_281: {
let fs = match td.join("rows") { Ok(v) => v, Err(e) => break 'defer_281 Err(e.into()) };
let mut left = rt::text::repeat("000000000\n", 16_384);
let right = rt::text::repeat("zzzzzzzzz\n", 16_383);
let mut want_s = left.clone();
want_s.push_str("aaaaaaaa1\naaaaaaaa2\n");
want_s.push_str(&right);
left.push_str("aaaaaaaa2\naaaaaaaa1\n");
left.push_str(&right);
match rt::sys::write_text(&fs, &left) { Ok(v) => v, Err(e) => break 'defer_281 Err(e.into()) };
assert_cap_ok_width(2, &vec![Str::lit("--parallel=2"), fs.clone()], "", &want_s);
match rt::sys::write_text(&fs, &want_s) { Ok(v) => v, Err(e) => break 'defer_281 Err(e.into()) };
assert_cap_ok_width(2, &vec![Str::lit("--parallel=2"), fs.clone()], "", &want_s);
assert_cap_ok_width(2, &vec![Str::lit("--parallel=2"), Str::lit("-u"), fs], "", "000000000\naaaaaaaa1\naaaaaaaa2\nzzzzzzzzz\n");
let asc = "00000001\n00000002\n00000003\n00000004";
let desc = "00000004\n00000003\n00000002\n00000001";
let o_plain = match parse_args(&Vec::new()) { Ok(v) => v, Err(e) => break 'defer_281 Err(e.into()) };
let o_rev = match parse_args(&vec![Str::lit("-r")]) { Ok(v) => v, Err(e) => break 'defer_281 Err(e.into()) };
let o_uniq = match parse_args(&vec![Str::lit("-u")]) { Ok(v) => v, Err(e) => break 'defer_281 Err(e.into()) };
let ba_b = *b"00000001\n00000002\n00000003\n00000004";
let bd_b = *b"00000004\n00000003\n00000002\n00000001";
assert!(matches!(rdx_sort(&ba_b, &o_plain, 1, EXT_PAR_SPILL_MIN), SortedRun::Input));
assert!(matches!(rdx_sort(&ba_b, &o_uniq, 1, EXT_PAR_SPILL_MIN), SortedRun::Input));
assert!(matches!(rdx_sort(&bd_b, &o_plain, 1, EXT_PAR_SPILL_MIN), SortedRun::Reversed(..)));
assert!(matches!(rdx_sort(&bd_b, &o_uniq, 1, EXT_PAR_SPILL_MIN), SortedRun::Reversed(..)));
assert!(matches!(rdx_sort(&ba_b, &o_rev, 1, EXT_PAR_SPILL_MIN), SortedRun::Reversed(..)));
assert!(matches!(rdx_sort(&bd_b, &o_rev, 1, EXT_PAR_SPILL_MIN), SortedRun::Input));
assert!(!matches!(rdx_sort(b"a\na\nb\n", &o_uniq, 1, EXT_PAR_SPILL_MIN), SortedRun::Input));
assert!(!matches!(rdx_sort(b"b\na\na\n", &o_uniq, 1, EXT_PAR_SPILL_MIN), SortedRun::Reversed(..)));
match assert_radix_str(asc, &Vec::new(), &rt::text(&[&asc, &"\n"])) { Ok(v) => v, Err(e) => break 'defer_281 Err(e.into()) };
match assert_radix_str(desc, &Vec::new(), &rt::text(&[&asc, &"\n"])) { Ok(v) => v, Err(e) => break 'defer_281 Err(e.into()) };
match assert_radix_str(asc, &vec![Str::lit("-r")], &rt::text(&[&desc, &"\n"])) { Ok(v) => v, Err(e) => break 'defer_281 Err(e.into()) };
match assert_radix_str(desc, &vec![Str::lit("-r")], &rt::text(&[&desc, &"\n"])) { Ok(v) => v, Err(e) => break 'defer_281 Err(e.into()) };
let suf5 = "_0123456789abcdef0123456789abcde";
let big_asc = make_key_rows(30_000, "k_", 5, suf5, RowOrder::Asc, LineEnd::Bare);
let big_desc = make_key_rows(30_000, "k_", 5, suf5, RowOrder::Desc, LineEnd::Final);
let want_big_asc = make_key_rows(30_000, "k_", 5, suf5, RowOrder::Asc, LineEnd::Final);
assert!(big_asc.len() as u64 >= MAIN_MMAP_MIN);
assert!(matches!(rdx_sort(&big_asc, &o_plain, 4, EXT_PAR_SPILL_MIN), SortedRun::Input));
assert_reversed_workers(&rdx_sort(&big_desc, &o_plain, 1, EXT_PAR_SPILL_MIN), 1);
assert_reversed_workers(&rdx_sort(&big_desc, &o_plain, 4, EXT_PAR_SPILL_MIN), 4);
let f_asc = match td.join("asc") { Ok(v) => v, Err(e) => break 'defer_281 Err(e.into()) };
let f_out = match td.join("out") { Ok(v) => v, Err(e) => break 'defer_281 Err(e.into()) };
let f_in = match td.join("in") { Ok(v) => v, Err(e) => break 'defer_281 Err(e.into()) };
match write_raw(&f_asc, &big_asc) { Ok(v) => v, Err(e) => break 'defer_281 Err(e.into()) };
match assert_par_sort_eq(&f_in, &f_out, &big_desc, &want_big_asc) { Ok(v) => v, Err(e) => break 'defer_281 Err(e.into()) };
match assert_par_ok(&vec![Str::lit("--parallel=1"), Str::lit("-r"), Str::lit("-o"), f_out.clone(), f_asc.clone()], &f_out, &big_desc) { Ok(v) => v, Err(e) => break 'defer_281 Err(e.into()) };
assert!(matches!(rdx_sort_bounded(&big_asc, &(match parse_args(&vec![Str::lit("-S"), Str::lit("64K")]) { Ok(v) => v, Err(e) => break 'defer_281 Err(e.into()) }), 4, 100, EXT_PAR_SPILL_MIN), None));
assert!(matches!(rdx_sort(b"only-one-line", &(match parse_args(&vec![Str::lit("-n")]) { Ok(v) => v, Err(e) => break 'defer_281 Err(e.into()) }), 4, EXT_PAR_SPILL_MIN), SortedRun::Input));
assert_cap_ok(&vec![Str::lit("--parallel=1"), Str::lit("-z")], "b\0a", "a\0b\0");
let orig_id = (match rt::sys::fs::stat(&f_asc) { Ok(v) => v, Err(e) => break 'defer_281 Err(e.into()) }).file_id();
assert!(matches!(orig_id, Some(_)));
{
let link = match td.join("asc.link") { Ok(v) => v, Err(e) => break 'defer_281 Err(e.into()) };
assert!(run_tool("ln", &[Str::lit("-s"), f_asc.clone(), link.clone()]));
match assert_par_ok(&vec![Str::lit("--parallel=4"), Str::lit("-o"), link, f_asc.clone()], &f_asc, &want_big_asc) { Ok(v) => v, Err(e) => break 'defer_281 Err(e.into()) };
assert!((match rt::sys::fs::stat(&f_asc) { Ok(v) => v, Err(e) => break 'defer_281 Err(e.into()) }).file_id() == orig_id);
}
match assert_par_ok(&vec![Str::lit("--parallel=4"), Str::lit("-o"), f_asc.clone(), f_asc.clone()], &f_asc, &want_big_asc) { Ok(v) => v, Err(e) => break 'defer_281 Err(e.into()) };
assert!((match rt::sys::fs::stat(&f_asc) { Ok(v) => v, Err(e) => break 'defer_281 Err(e.into()) }).file_id() == orig_id);
let cuts = rdx_split(&want_big_asc, b'\n', 4, 39);
let cut_row = assert_four_cuts(&cuts);
let lo = (cut_row - 1) * 40;
let ro = cut_row * 40;
let mut asc_inv = (&want_big_asc).to_vec();
let mut desc_inv = (&big_desc).to_vec();
let mut asc_dup = (&want_big_asc).to_vec();
let mut desc_dup = big_desc;
for k in 0u64..40 {
let ta = asc_inv[(lo + k) as usize];
asc_inv[(lo + k) as usize] = asc_inv[(ro + k) as usize];
asc_inv[(ro + k) as usize] = ta;
let tb = desc_inv[(lo + k) as usize];
desc_inv[(lo + k) as usize] = desc_inv[(ro + k) as usize];
desc_inv[(ro + k) as usize] = tb;
asc_dup[(ro + k) as usize] = asc_dup[(lo + k) as usize];
desc_dup[(ro + k) as usize] = desc_dup[(lo + k) as usize];
}
for &d in [&asc_inv[..], &desc_inv[..]].iter() {
assert!(matches!(rdx_sort(d, &o_plain, 4, EXT_PAR_SPILL_MIN), SortedRun::Indexed(..)));
}
assert!(matches!(rdx_sort(&asc_dup, &o_plain, 4, EXT_PAR_SPILL_MIN), SortedRun::Input));
assert!(matches!(rdx_sort(&desc_dup, &o_plain, 4, EXT_PAR_SPILL_MIN), SortedRun::Reversed(..)));
for &d in [&asc_dup[..], &desc_dup[..]].iter() {
assert!(matches!(rdx_sort(d, &o_uniq, 4, EXT_PAR_SPILL_MIN), SortedRun::Indexed(..)));
}
match assert_par_sort_eq(&f_in, &f_out, &asc_inv, &want_big_asc) { Ok(v) => v, Err(e) => break 'defer_281 Err(e.into()) };
let mut want_dup = Bytes::with_capacity(want_big_asc.len() - 40);
rt::push_bytes(&mut want_dup, &want_big_asc[..ro as usize]);
rt::push_bytes(&mut want_dup, &want_big_asc[(ro + 40) as usize..]);
match write_raw(&f_in, &asc_dup) { Ok(v) => v, Err(e) => break 'defer_281 Err(e.into()) };
match assert_par_ok(&vec![Str::lit("--parallel=4"), Str::lit("-u"), Str::lit("-o"), f_out.clone(), f_in.clone()], &f_out, &want_dup) { Ok(v) => v, Err(e) => break 'defer_281 Err(e.into()) };
let mut span_ok = make_par_span(b'm', "z_0123456789abcdef0123456789abcdef01234\n");
let scuts = rdx_split(&span_ok, b'\n', 4, 600_000);
assert_eq!(scuts[0], 0);
assert_eq!(scuts[1], 600_001);
assert_eq!(scuts[2], 600_001);
assert_eq!(scuts[3], 600_001);
assert!(matches!(rdx_sort(&span_ok, &o_plain, 4, EXT_PAR_SPILL_MIN), SortedRun::Input));
span_ok[600_001] = b'a';
assert!(matches!(rdx_sort(&span_ok, &o_plain, 4, EXT_PAR_SPILL_MIN), SortedRun::Indexed(..)));
let mut span_rev = make_par_span(b'm', "a_0123456789abcdef0123456789abcdef01234\n");
assert!(matches!(rdx_sort(&span_rev, &o_plain, 4, EXT_PAR_SPILL_MIN), SortedRun::Reversed(..)));
span_rev[600_001] = b'z';
assert!(matches!(rdx_sort(&span_rev, &o_plain, 4, EXT_PAR_SPILL_MIN), SortedRun::Indexed(..)));
let suf6 = "_0123456789abcdef0123456789abcd";
let want4m = make_key_rows(120_000, "r_", 6, suf6, RowOrder::Asc, LineEnd::Final);
let mut desc4m = make_key_rows(120_000, "r_", 6, suf6, RowOrder::Desc, LineEnd::Bare);
assert_eq!(desc4m.len() as u64, 4_799_999);
assert_reversed_workers(&rdx_sort(&desc4m, &o_plain, 4, EXT_PAR_SPILL_MIN), 4);
match assert_par_sort_eq(&f_in, &f_out, &desc4m, &want4m) { Ok(v) => v, Err(e) => break 'defer_281 Err(e.into()) };
rt::push_byte(&mut desc4m, b'\n');
match assert_par_sort_eq(&f_in, &f_out, &desc4m, &want4m) { Ok(v) => v, Err(e) => break 'defer_281 Err(e.into()) };
let mut mix_in = Bytes::with_capacity(4_800_000);
push_rep_line(b'd', 1_200_000, &mut mix_in);
let mid_desc = make_key_rows(30_000, "c_", 5, suf5, RowOrder::Desc, LineEnd::Final);
rt::push_bytes(&mut mix_in, &mid_desc);
push_rep_line(b'b', 1_200_000, &mut mix_in);
mix_in.resize(mix_in.len() + 1_000_000, b'a');
assert!(mix_in.len() > 4_194_304);
assert!(matches!(rdx_sort(&mix_in, &o_plain, 4, EXT_PAR_SPILL_MIN), SortedRun::Reversed(..)));
let mut mix_want = Bytes::with_capacity(4_800_000);
push_rep_line(b'a', 1_000_000, &mut mix_want);
push_rep_line(b'b', 1_200_000, &mut mix_want);
let mid_asc = make_key_rows(30_000, "c_", 5, suf5, RowOrder::Asc, LineEnd::Final);
rt::push_bytes(&mut mix_want, &mid_asc);
push_rep_line(b'd', 1_200_000, &mut mix_want);
match assert_par_sort_eq(&f_in, &f_out, &mix_in, &mix_want) { Ok(v) => v, Err(e) => break 'defer_281 Err(e.into()) };
rt::push_byte(&mut mix_in, b'\n');
match assert_par_sort_eq(&f_in, &f_out, &mix_in, &mix_want) { Ok(v) => v, Err(e) => break 'defer_281 Err(e.into()) };
let mut huge_in = Bytes::with_capacity(4_400_010);
let mut huge_want = Bytes::with_capacity(4_400_010);
let pairs: [(u8, u8); 4] = [(b'd', b'a'), (b'c', b'b'), (b'b', b'c'), (b'a', b'd')];
for i in 0..pairs.len() as u64 {
huge_in.resize(huge_in.len() + 1_100_000, pairs[i as usize].0);
if i < 3 {
rt::push_byte(&mut huge_in, b'\n');
}
push_rep_line(pairs[i as usize].1, 1_100_000, &mut huge_want);
}
assert!(matches!(rdx_sort(&huge_in, &o_plain, 4, EXT_PAR_SPILL_MIN), SortedRun::Reversed(..)));
match assert_par_sort_eq(&f_in, &f_out, &huge_in, &huge_want) { Ok(v) => v, Err(e) => break 'defer_281 Err(e.into()) };
Ok(())
};
td.close_quiet();
end_281__
}
});
}

#[test]
fn parallel_check_reports_earliest_disorder_line_across_stripes_and_parallel_search_finds_earliest_delimiter() {
rt::testing::check(|| {
{
let _layer_291 = rt::sys::SystemFs::provide();
let _layer_292 = rt::sys::SystemEnv::provide();
let _layer_293 = rt::sys::SystemProcess::provide();

let td = rt::TempDir::with_prefix("bsort-parchk")?;
let end_289__ = 'defer_289: {
let buf = make_key_rows(27_000, "k_", 5, "_0123456789abcdef0123456789abcde", RowOrder::Asc, LineEnd::Final);
assert_eq!(buf.len() as u64, 1_080_000);
assert!(buf.len() as u64 / (ENG_CHECK_PAR_MIN / 2) >= 4);
let cuts = rdx_split(&buf, b'\n', 4, 39);
let cut_row = assert_four_cuts(&cuts);
let f_ok = match td.join("ok") { Ok(v) => v, Err(e) => break 'defer_289 Err(e.into()) };
match write_raw(&f_ok, &buf) { Ok(v) => v, Err(e) => break 'defer_289 Err(e.into()) };
let empty_fl: [Str; 0] = [];
let num_fl: [Str; 2] = [Str::lit("-t_"), Str::lit("-k2,2n")];
assert_par_check_pair(&f_ok, &empty_fl, CheckExpect::Sorted, "");
assert_par_check_pair(&f_ok, &num_fl, CheckExpect::Sorted, "");
let bv = &buf[..];
let later_row = cut_row + 10;
assert!((later_row + 2) * 40 <= cuts[2]);
let want_tag = rt::text(&[&":", &(cut_row + 1), &":"]);
for &pos in [5000u64 * 40 + 6, 18_000 * 40 + 6, (cut_row - 1) * 40 + 2, later_row * 40 + 2].iter() {
assert!(bv[pos as usize] != b'9');
}
assert_eq!(bv[(cut_row * 40 + 2) as usize], b'0');
assert_eq!(bv[(later_row * 40 + 2) as usize], b'0');
match assert_mutated_check(&(match td.join("bad") { Ok(v) => v, Err(e) => break 'defer_289 Err(e.into()) }), bv, 5000 * 40 + 6, 18_000 * 40 + 6, b'9', &num_fl, CheckExpect::Disorder, CheckExpect::Disorder, ":5002:") { Ok(v) => v, Err(e) => break 'defer_289 Err(e.into()) };
match assert_mutated_check(&(match td.join("bnd") { Ok(v) => v, Err(e) => break 'defer_289 Err(e.into()) }), bv, (cut_row - 1) * 40 + 2, later_row * 40 + 2, b'9', &num_fl, CheckExpect::Disorder, CheckExpect::Disorder, &want_tag) { Ok(v) => v, Err(e) => break 'defer_289 Err(e.into()) };
match assert_mutated_check(&(match td.join("num") { Ok(v) => v, Err(e) => break 'defer_289 Err(e.into()) }), bv, cut_row * 40 + 2, later_row * 40 + 2, b' ', &num_fl, CheckExpect::Disorder, CheckExpect::Sorted, &want_tag) { Ok(v) => v, Err(e) => break 'defer_289 Err(e.into()) };
let mut sbuf: Vec<u8> = vec![b'x'; 5_000_000];
assert_eq!(rdx_find_byte_par(&sbuf, 0, 4), 5_000_000);
sbuf[4_999_999] = 0;
assert_eq!(rdx_find_byte_par(&sbuf, 0, 4), 4_999_999);
sbuf[2_000_000] = 0;
sbuf[4_500_000] = 0;
assert_eq!(rdx_find_byte_par(&sbuf, 0, 4), 2_000_000);
sbuf[123] = 0;
assert_eq!(rdx_find_byte_par(&sbuf, 0, 4), 123);
Ok(())
};
td.close_quiet();
end_289__
}
});
}

// Seeded generator helpers
pub(crate) fn pick_valid_flags(t: &mut Tape) -> KeyFlags {
let mode = ALL_MODES[t.pick(ALL_MODES.len() as u64) as usize];
let allow = matches!(mode, SortMode::Byte | SortMode::Version | SortMode::Random);
KeyFlags { mode, reverse: t.bool(), ignore_case: t.bool(), ignore_blanks_start: t.bool(), dictionary: allow && t.pick(3) == 0, ignore_nonprinting: allow && t.pick(3) == 0, ignore_blanks_end: false, has_local_opts: false }
}

pub(crate) fn push_rand_line(mode: SortMode, delim: u8, alpha: CheckAlphabet, t: &mut Tape, out: &mut Bytes) {
if t.pick(4) == 0 {
for _ in 0..(1 + t.pick(3)) {
rt::push_byte(out, if t.bool() {
b' '
} else {
b'\t'
});
}
}
match mode {
SortMode::Byte | SortMode::Random => {
if t.pick(3) == 0 {
rt::push_bytes(out, "shared_pfx_".as_bytes());
}
let tier = t.pick(4);
let ln = if tier == 0 {
t.pick(8)
} else if tier == 1 {
8 + t.pick(8)
} else if tier == 2 {
16 + t.pick(16)
} else {
32 + t.pick(16)
};
let pool: [u8; 16] = [b'a', b'b', b'c', b'A', b'B', b'0', b'1', b' ', b'\t', b'-', b'!', b'~', b'.', b':', b',', b'_'];
for _ in 0..ln {
let raw_b = if matches!(alpha, CheckAlphabet::Raw) && t.pick(5) == 0 {
t.pick(256) as u8
} else {
pool[t.pick(pool.len() as u64) as usize]
};
rt::push_byte(out, if raw_b == delim {
b'x'
} else {
raw_b
});
}
if delim == b'\n' && t.pick(6) == 0 {
rt::push_byte(out, b'\r');
}
},
SortMode::Numeric | SortMode::HumanNumeric => {
if t.pick(8) == 0 {
rt::push_bytes(out, (if t.bool() {
"abc"
} else {
"-"
}).as_bytes());
} else {
if t.bool() {
rt::push_byte(out, b'-');
}
if t.pick(4) == 0 {
rt::push_byte(out, b'0');
}
rt::bytes::bytes_::push_u64(out, t.pick(10_000));
if t.pick(3) == 0 {
rt::push_byte(out, b'.');
for _ in 0..(1 + t.pick(6)) {
rt::push_byte(out, (b'0' as u64 + t.pick(10)) as u8);
}
}
if matches!(mode, SortMode::HumanNumeric) {
rt::push_bytes(out, SEED_UNITS[t.pick(SEED_UNITS.len() as u64) as usize].as_bytes());
}
if t.pick(5) == 0 {
rt::push_byte(out, (b'a' as u64 + t.pick(4)) as u8);
}
}
},
SortMode::GeneralNumeric => {
if t.pick(2) == 0 {
rt::push_bytes(out, SEED_GEN_TOKENS[t.pick(SEED_GEN_TOKENS.len() as u64) as usize].as_bytes());
} else {
if t.bool() {
rt::push_byte(out, b'-');
}
rt::bytes::bytes_::push_u64(out, t.pick(1000));
if t.bool() {
rt::push_byte(out, b'.');
rt::bytes::bytes_::push_u64(out, t.pick(100));
}
if t.bool() {
rt::push_bytes(out, (if t.bool() {
"e-"
} else {
"e"
}).as_bytes());
rt::bytes::bytes_::push_u64(out, t.pick(20));
}
}
},
SortMode::Month => {
rt::push_bytes(out, SEED_MONTHS[t.pick(SEED_MONTHS.len() as u64) as usize].as_bytes());
if t.pick(3) == 0 {
rt::push_byte(out, b' ');
rt::bytes::bytes_::push_u64(out, t.pick(50));
}
},
SortMode::Version => {
if t.pick(6) == 0 {
rt::push_byte(out, b'.');
}
let stems: [Str; 6] = [Str::new(), Str::lit("."), Str::lit("a"), Str::lit("pkg"), Str::lit("file-"), Str::lit("v")];
rt::push_bytes(out, stems[t.pick(stems.len() as u64) as usize].as_bytes());
for p in 0..t.pick(4) {
if p > 0 {
rt::push_byte(out, b'.');
}
if t.pick(3) == 0 {
rt::push_byte(out, b'0');
}
rt::bytes::bytes_::push_u64(out, t.pick(25));
}
rt::push_bytes(out, SEED_VER_SUFFIXES[t.pick(SEED_VER_SUFFIXES.len() as u64) as usize].as_bytes());
},
}
}

pub(crate) fn push_rand_doc(mode: SortMode, delim: u8, alpha: CheckAlphabet, count: u64, end: LineEnd, t: &mut Tape, dup: &mut Bytes, out: &mut Bytes) {
for i in 0..count {
if i > 0 && t.pick(5) == 0 {
let first_end = { let to = out.len() as u64; rt::bytes::find_byte(out, 0, to, delim) };
dup.clear();
rt::push_bytes(dup, &out[..first_end as usize]);
rt::push_bytes(out, dup);
} else if t.pick(12) != 0 {
push_rand_line(mode, delim, alpha, t, out);
}
if matches!(end, LineEnd::Final) || i + 1 < count {
rt::push_byte(out, delim);
}
}
}

// Seeded differential and invariant models
#[test]
fn seeded_radix_sort_matches_comparison_sort_across_modes_modifiers_and_delimiters() {
fn run(seed: u64) -> TestResult {
let mut t = Tape::fresh(seed);
let mut doc = Bytes::with_capacity(1024);
let mut dup = Bytes::with_capacity(128);
let mut opts = parse_args(&Vec::new())?;
{
let _layer_300 = rt::tasks::deterministic();

for _ in 0u64..48 {
opts.global = pick_valid_flags(&mut t);
opts.unique = t.pick(3) == 0;
opts.stable = t.pick(3) == 0;
opts.zero_terminated = t.pick(4) == 0;
opts.random_seed = 1 + t.pick(1_000_000);
doc.clear();
let count = t.pick(41);
let end: LineEnd = if t.bool() {
LineEnd::Final
} else {
LineEnd::Bare
};
push_rand_doc(opts.global.mode, types_delim(&opts), CheckAlphabet::Raw, count, end, &mut t, &mut dup, &mut doc);
assert_radix_eq_cmp(&doc, &opts);
}
Ok(())
}
}
rt::testing::check(|| (0..8).try_for_each(run));
}

#[test]
fn seeded_multi_key_radix_sort_matches_comparison_sort_across_separators_offsets_and_stability() {
fn run(seed: u64) -> TestResult {
let mut t = Tape::fresh(seed);
let mut doc = Bytes::with_capacity(1024);
let mut opts = parse_args(&Vec::new())?;
let sep_pool: [u8; 4] = [0, b':', b',', b'\t'];
let toks: [Str; 12] = [Str::lit("a"), Str::lit("A"), Str::lit("b"), Str::lit("02"), Str::lit("2"), Str::lit("10"), Str::lit("-1"), Str::lit("abcdefgh1"), Str::lit("abcdefgh2"), Str::lit("  x"), Str::lit("JAN"), Str::new()];
{
let _layer_306 = rt::tasks::deterministic();

for _ in 0u64..48 {
let sep_ch = sep_pool[t.pick(sep_pool.len() as u64) as usize];
opts.sep = if sep_ch == 0 {
None
} else {
Some(sep_ch)
};
opts.global = KeyFlags { reverse: t.bool(), ignore_blanks_start: t.pick(3) == 0, mode: SortMode::Byte, ignore_case: false, ignore_blanks_end: false, dictionary: false, ignore_nonprinting: false, has_local_opts: false };
opts.unique = t.pick(3) == 0;
opts.stable = t.pick(3) == 0;
opts.random_seed = 1 + t.pick(100_000);
opts.keys.clear();
for _ in 0..(1 + t.pick(3)) {
let ef = if t.pick(3) == 0 {
0
} else {
1 + t.pick(5)
};
let mut kf = pick_valid_flags(&mut t);
kf.ignore_blanks_end = t.pick(4) == 0;
kf.has_local_opts = true;
opts.keys.push(KeySpec { start_field: 1 + t.pick(5), start_char: if t.pick(3) == 0 {
1 + t.pick(4)
} else {
0
}, end_field: ef, end_char: if ef > 0 && t.pick(3) == 0 {
1 + t.pick(4)
} else {
0
}, flags: kf });
}
doc.clear();
let count = t.pick(37);
for i in 0..count {
for f in 0..(1 + t.pick(5)) {
if f > 0 {
match opts.sep {
Some(s) => rt::push_byte(&mut doc, s),
None => { for _ in 0..(1 + t.pick(2)) {
rt::push_byte(&mut doc, if t.bool() {
b' '
} else {
b'\t'
});
} },
}
}
rt::push_bytes(&mut doc, toks[t.pick(toks.len() as u64) as usize].as_bytes());
}
if t.bool() || i + 1 < count {
rt::push_byte(&mut doc, b'\n');
}
}
let dv = &doc[..];
assert_radix_eq_cmp(dv, &opts);
let hit = rt::bytes::find_byte(dv, 0, dv.len() as u64, b'\n');
let probe = 1 + t.pick(5);
match opts.sep {
Some(s) => assert_span_eq(key_extract_sep_field(dv, 0, hit, probe, s), key_extract_sep_slow(dv, 0, hit, probe, s)),
None => {
let sb = t.bool();
assert_span_eq(key_extract_blank_field(dv, 0, hit, probe, sb), key_extract_blank_slow(dv, 0, hit, probe, sb));
},
}
}
Ok(())
}
}
rt::testing::check(|| (0..8).try_for_each(run));
}

#[test]
fn seeded_comparators_satisfy_preorder_axioms_and_check_agrees_with_the_first_disorder_oracle() {
fn run(seed: u64) -> TestResult {
let mut t = Tape::fresh(seed);
let mut ba = Bytes::with_capacity(64);
let mut bb = Bytes::with_capacity(64);
let mut bc = Bytes::with_capacity(64);
let mut doc = Bytes::with_capacity(1024);
let mut dup = Bytes::with_capacity(128);
let mut opts = parse_args(&Vec::new())?;
let mut disorders: u64 = 0;
{
let _layer_308 = rt::tasks::deterministic();

for _ in 0u64..48 {
opts.global = pick_valid_flags(&mut t);
opts.random_seed = 1 + t.pick(1_000_000);
let mode = opts.global.mode;
ba.clear();
bb.clear();
bc.clear();
push_rand_line(mode, b'\n', CheckAlphabet::Raw, &mut t, &mut ba);
push_rand_line(mode, b'\n', CheckAlphabet::Raw, &mut t, &mut bb);
push_rand_line(mode, b'\n', CheckAlphabet::Raw, &mut t, &mut bc);
let av = &ba[..];
let bv = &bb[..];
let cv = &bc[..];
assert!(matches!(cmp_slices_keys_only(av, av, &opts), Ordering::Equal));
let ab = cmp_slices_keys_only(av, bv, &opts);
assert!(ab == cmp_slices_keys_only(bv, av, &opts).reverse());
let b_c = cmp_slices_keys_only(bv, cv, &opts);
if !matches!(ab, Ordering::Greater) && !matches!(b_c, Ordering::Greater) {
assert!(!matches!(cmp_slices_keys_only(av, cv, &opts), Ordering::Greater));
}
assert!(cmp_bytes_fold_fast(av, bv) == scalar_fold_cmp(av, bv));
let zmode = t.pick(5) == 0;
opts.zero_terminated = zmode;
opts.unique = t.bool();
opts.check = if zmode || t.bool() {
CheckMode::Quiet
} else {
CheckMode::Diagnose
};
let count = if t.pick(5) == 0 {
t.pick(2)
} else {
2 + t.pick(25)
};
let end: LineEnd = if t.bool() {
LineEnd::Final
} else {
LineEnd::Bare
};
doc.clear();
push_rand_doc(mode, types_delim(&opts), CheckAlphabet::Ascii, count, end, &mut t, &mut dup, &mut doc);
let dv = &doc[..];
let (code, err) = capture_check(dv, &opts);
match scalar_first_disorder(dv, &opts) {
None => assert_ok_status(code, &err),
Some((line_no, lo, hi)) => {
disorders += 1;
assert_eq!(code, 1);
if matches!(opts.check, CheckMode::Quiet) {
assert_eq!(&*err, "");
} else {
let bad_s = rt::bytes::bytes_::to_str_range(&doc, lo, hi)?;
assert_eq!(&*err, &*rt::text(&[&"hsort: -:", &line_no, &": disorder: ", &bad_s, &"\n"]));
}
},
}
let sorted = radix_raw(dv, &opts);
let (sc, se) = capture_check(&sorted, &opts);
assert_ok_status(sc, &se);
}
}
assert!(disorders > 0);
Ok(())
}
rt::testing::check(|| (0..8).try_for_each(run));
}

#[test]
fn seeded_k_way_merge_matches_sorting_the_concatenation_across_flags_and_delimiters() {
fn run(seed: u64) -> TestResult {
let mut t = Tape::fresh(seed);
let modes: [SortMode; 4] = [SortMode::Byte, SortMode::Numeric, SortMode::Month, SortMode::Version];
{
let _layer_313 = rt::tasks::deterministic();
let _layer_314 = rt::sys::SystemFs::provide();
let _layer_315 = rt::sys::SystemEnv::provide();

let td = rt::TempDir::with_prefix("bsort-smerge")?;
let end_309__ = 'defer_309: {
let tmpdir = match make_tmp_sub(&td, "tmp") { Ok(v) => v, Err(e) => break 'defer_309 Err(e.into()) };
let mut paths: Vec<Str> = Vec::with_capacity(6);
for i in 0u64..6 {
paths.push(match td.join(&rt::text(&[&"c", &i])) { Ok(v) => v, Err(e) => break 'defer_309 Err(e.into()) });
}
let mut chunk = Bytes::with_capacity(512);
let mut combined = Bytes::with_capacity(2048);
let mut dup = Bytes::with_capacity(128);
let mut opts = match parse_args(&vec![Str::lit("-T"), tmpdir.clone()]) { Ok(v) => v, Err(e) => break 'defer_309 Err(e.into()) };
opts.merge = true;
for _ in 0u64..32 {
opts.global = KeyFlags { mode: modes[t.pick(modes.len() as u64) as usize], reverse: t.bool(), ignore_case: false, ignore_blanks_start: false, ignore_blanks_end: false, dictionary: false, ignore_nonprinting: false, has_local_opts: false };
opts.unique = t.bool();
opts.stable = t.bool();
opts.zero_terminated = t.pick(4) == 0;
opts.batch_size = 2 + t.pick(5);
let delim = types_delim(&opts);
combined.clear();
opts.files.clear();
for i in 0..(1 + t.pick(6)) {
chunk.clear();
let rows_n = t.pick(12);
push_rand_doc(opts.global.mode, delim, CheckAlphabet::Raw, rows_n, LineEnd::Final, &mut t, &mut dup, &mut chunk);
rt::push_bytes(&mut combined, &chunk);
let sorted_c = radix_raw(&chunk, &opts);
let sv = &sorted_c[..];
// Drop trailing delimiter only when the final line is non-empty so record count is unchanged.
let write_len = if sv.len() >= 2 && sv[sv.len() - 2] != delim && t.pick(4) == 0 {
sv.len() as u64 - 1
} else {
sv.len() as u64
};
match write_raw(&paths[i as usize], &sv[..write_len as usize]) { Ok(v) => v, Err(e) => break 'defer_309 Err(e.into()) };
opts.files.push(os_path(&paths[i as usize]));
}
let merged = &(match capture_ext(ExtOp::MergeFiles, &opts) { Ok(v) => v, Err(e) => break 'defer_309 Err(e.into()) }).0;
let want = radix_raw(&combined, &opts);
assert!(merged == &want);
assert_eq!((match rt::sys::fs::list(&tmpdir) { Ok(v) => v, Err(e) => break 'defer_309 Err(e.into()) }).len() as u64, 0);
}
Ok(())
};
td.close_quiet();
end_309__
}
}
rt::testing::check(|| (0..8).try_for_each(run));
}

#[test]
fn seeded_external_spill_matches_in_memory_radix_sort_across_z_crlf_and_unterminated_tails() {
fn run(seed: u64) -> TestResult {
let mut t = Tape::fresh(seed);
let modes: [SortMode; 4] = [SortMode::Byte, SortMode::Numeric, SortMode::Version, SortMode::Random];
let bufs: [u64; 3] = [256, 512, 1024];
{
let _layer_318 = rt::tasks::deterministic();
let _layer_319 = rt::sys::SystemFs::provide();
let _layer_320 = rt::sys::SystemEnv::provide();

let td = rt::TempDir::with_prefix("bsort-sspill")?;
let end_316__ = 'defer_316: {
let tmpdir = match make_tmp_sub(&td, "tmp") { Ok(v) => v, Err(e) => break 'defer_316 Err(e.into()) };
let in_p = match td.join("in") { Ok(v) => v, Err(e) => break 'defer_316 Err(e.into()) };
let mut doc = Bytes::with_capacity(2048);
let mut dup = Bytes::with_capacity(128);
let mut opts = match parse_args(&vec![Str::lit("-T"), tmpdir.clone()]) { Ok(v) => v, Err(e) => break 'defer_316 Err(e.into()) };
opts.files = vec![os_path(&in_p)];
for _ in 0u64..32 {
opts.global = KeyFlags { mode: modes[t.pick(modes.len() as u64) as usize], reverse: t.bool(), ignore_case: false, ignore_blanks_start: false, ignore_blanks_end: false, dictionary: false, ignore_nonprinting: false, has_local_opts: false };
opts.unique = t.bool();
opts.stable = t.bool();
opts.zero_terminated = t.pick(3) == 0;
opts.buffer_size = bufs[t.pick(bufs.len() as u64) as usize];
opts.batch_size = 2 + t.pick(4);
opts.random_seed = 1 + t.pick(1_000_000);
let count = if t.pick(8) == 0 {
t.pick(3)
} else {
10 + t.pick(45)
};
let end: LineEnd = if t.bool() {
LineEnd::Final
} else {
LineEnd::Bare
};
doc.clear();
push_rand_doc(opts.global.mode, types_delim(&opts), CheckAlphabet::Raw, count, end, &mut t, &mut dup, &mut doc);
match write_raw(&in_p, &doc) { Ok(v) => v, Err(e) => break 'defer_316 Err(e.into()) };
let spilled = &(match capture_ext(ExtOp::SortExternal, &opts) { Ok(v) => v, Err(e) => break 'defer_316 Err(e.into()) }).0;
let want = radix_raw(&doc, &opts);
assert!(spilled == &want);
assert_eq!((match rt::sys::fs::list(&tmpdir) { Ok(v) => v, Err(e) => break 'defer_316 Err(e.into()) }).len() as u64, 0);
}
Ok(())
};
td.close_quiet();
end_316__
}
}
rt::testing::check(|| (0..8).try_for_each(run));
}

#[test]
fn seeded_filtered_hash_version_and_radix_key_packers_stay_zero_allocation_and_match_references() {
fn run(seed: u64) -> TestResult {
let mut t = Tape::fresh(seed);
let mut scratch = Bytes::with_capacity(256);
let mut a_buf = Bytes::with_capacity(128);
let mut b_buf = Bytes::with_capacity(128);
let mut norm_a = Bytes::with_capacity(128);
let mut norm_b = Bytes::with_capacity(128);
let skips: [u64; 5] = [0, 4, 8, 16, 32];
for _ in 0u64..48 {
let flags = KeyFlags { dictionary: t.bool(), ignore_nonprinting: t.bool(), ignore_case: t.bool(), mode: SortMode::Byte, reverse: false, ignore_blanks_start: false, ignore_blanks_end: false, has_local_opts: false };
let ver_flags = KeyFlags { mode: SortMode::Version, ..flags };
let rand_flags = KeyFlags { mode: SortMode::Random, ..flags };
let seed_k = 1 + t.pick(1_000_000);
a_buf.clear();
b_buf.clear();
if t.pick(2) == 0 {
for _ in 0..t.pick(121) {
rt::push_byte(&mut a_buf, t.pick(256) as u8);
}
for _ in 0..t.pick(121) {
rt::push_byte(&mut b_buf, t.pick(256) as u8);
}
} else {
let mode = ALL_MODES[t.pick(ALL_MODES.len() as u64) as usize];
push_rand_line(mode, b'\n', CheckAlphabet::Raw, &mut t, &mut a_buf);
push_rand_line(mode, b'\n', CheckAlphabet::Raw, &mut t, &mut b_buf);
}
let av = &a_buf[..];
let bv = &b_buf[..];
assert!(av.len() <= 128);
assert!(bv.len() <= 128);
norm_a.clear();
norm_b.clear();
for &c in av.iter() {
if let Some(fc) = scalar_normalize_byte(c, flags) {
rt::push_byte(&mut norm_a, fc);
}
}
for &c in bv.iter() {
if let Some(fc) = scalar_normalize_byte(c, flags) {
rt::push_byte(&mut norm_b, fc);
}
}
let nav = &norm_a[..];
let nbv = &norm_b[..];
let want_h = rt::hash::wyhash(nav, seed_k);
assert_eq!(budget_filtered_hash(av, flags, seed_k), want_h);
assert_eq!(budget_rdx_random(av, rand_flags, seed_k), want_h);
assert!(budget_version_filtered(av, bv, ver_flags) == cmp_version(nav, nbv));
assert_eq!(budget_rdx_version(av, ver_flags, &mut scratch), rdx_version(nav, 0));
for &skip in skips.iter() {
assert_eq!(budget_rdx_text(av, flags, skip), if skip < nav.len() as u64 {
rdx_bytes(&nav[skip as usize..nav.len()])
} else {
0
});
}
let want_num = rdx_number(av);
assert_eq!(rdx_number_fast(av), want_num);
assert_eq!(rdx_number_fast_at(av, 0, av.len() as u64), want_num);
assert_eq!(rdx_version_0(av), rdx_version_ext(av, 0).0);
assert_eq!(rdx_human_key(av, flags.ignore_case), rdx_human_key_slow(av, flags.ignore_case));
}
Ok(())
}
rt::testing::check(|| (0..8).try_for_each(run));
}

pub trait WidthCounter: Send + Sync {
fn reset(&self) {
rt::service::undefined("WidthCounter.reset")
}
fn bump(&self) {
rt::service::undefined("WidthCounter.bump")
}
fn count(&self) -> u64 {
rt::service::undefined("WidthCounter.count")
}
}
pub static WIDTH_COUNTER: rt::service::Service<dyn WidthCounter> = rt::service::Service::new();
pub mod width_counter {
use super::*;
pub fn reset() {
match WIDTH_COUNTER.active() {
Some(layer) => layer.reset(),
None => WIDTH_COUNTER.required("WidthCounter").reset(),
}
}
pub fn bump() {
match WIDTH_COUNTER.active() {
Some(layer) => layer.bump(),
None => WIDTH_COUNTER.required("WidthCounter").bump(),
}
}
pub fn count() -> u64 {
match WIDTH_COUNTER.active() {
Some(layer) => layer.count(),
None => WIDTH_COUNTER.required("WidthCounter").count(),
}
}
}

pub(crate) fn release_width_counter(calls: Atomic<u64>) {
let _ = rt::Atomic::into_inner(calls);
}

pub struct WidthCounterMemory {
calls: Atomic<u64>,
}
impl WidthCounterMemory {
pub fn provide() -> rt::service::Provided {
let calls = rt::Atomic::<u64>::new(0);
let layer = std::sync::Arc::new(Self { calls });
WIDTH_COUNTER.provide(layer)
}
}
impl WidthCounter for WidthCounterMemory {
fn reset(&self) {
self.calls.store(0, rt::sync::Ordering::Release);
}
fn bump(&self) {
let _ = self.calls.fetch_add(1, rt::sync::Ordering::AcqRel);
}
fn count(&self) -> u64 {
self.calls.load(rt::sync::Ordering::Acquire)
}
}

/// Counts how often the layer around it is asked for its width, which `Tasks.Deterministic` answers with 1.
pub struct CountWidthTasks;
impl CountWidthTasks {
    pub fn provide() -> rt::service::Provided {
        rt::tasks::provide(std::sync::Arc::new(Self))
    }
}
impl rt::tasks::Tasks for CountWidthTasks {
    fn width(&self) -> u64 {
        width_counter::bump();
        1
    }
}

pub(crate) fn run_counting_width(words: &Vec<Str>, input: &str) -> (Str, u64) {
width_counter::reset();
let (code, out, err) = capture_in_tasks(words, input);
assert_ok_status(code, &err);
(out, width_counter::count())
}

#[test]
fn small_files_empty_inputs_and_short_stdin_defer_tasks_width_until_the_parallel_threshold() {
rt::testing::check(|| {
{
let _layer_328 = rt::tasks::deterministic();
let _layer_329 = rt::sys::SystemFs::provide();
let _layer_330 = rt::sys::SystemEnv::provide();
let _layer_331 = rt::sys::SystemProcess::provide();
let _layer_332 = WidthCounterMemory::provide();

{
let _layer_327 = CountWidthTasks::provide();

let td = rt::TempDir::with_prefix("bsort-lazy-pool")?;
let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
let td = &mut *td_scope;
let empty_p = td.join("empty.txt")?;
let small_p = td.join("small.txt")?;
let below_p = td.join("below.txt")?;
let edge_p = td.join("edge.txt")?;
let limit = RDX_PAR_LANE_BYTES * 2;
let mut below = rt::text::repeat("a", limit - 2);
below.push_str("\n");
let edge = rt::text::repeat("a", limit - 1);
rt::sys::write_text(&empty_p, "")?;
rt::sys::write_text(&small_p, "b\na\n")?;
rt::sys::write_text(&below_p, &below)?;
rt::sys::write_text(&edge_p, &edge)?;
let (o0, w0) = run_counting_width(&vec![empty_p], "");
assert_eq!(&*o0, "");
assert_eq!(w0, 0);
let (o1, w1) = run_counting_width(&vec![small_p.clone()], "");
assert_eq!(&*o1, "a\nb\n");
assert_eq!(w1, 0);
let (o2, w2) = run_counting_width(&Vec::new(), "");
assert_eq!(&*o2, "");
assert_eq!(w2, 0);
let (o3, w3) = run_counting_width(&Vec::new(), "b\na\n");
assert_eq!(&*o3, "a\nb\n");
assert_eq!(w3, 0);
// 262,143 B terminated stays under 256 KiB; unterminated normalizes to 256 KiB.
let (o4, w4) = run_counting_width(&vec![below_p], "");
assert_eq!(o4.len() as u64, limit - 1);
assert_eq!(w4, 0);
let (o5, w5) = run_counting_width(&vec![edge_p], "");
assert_eq!(o5.len() as u64, limit);
assert!(w5 >= 1);
let (o6, w6) = run_counting_width(&Vec::new(), &below);
assert_eq!(o6.len() as u64, limit - 1);
assert_eq!(w6, 0);
let (o7, w7) = run_counting_width(&Vec::new(), &edge);
assert_eq!(o7.len() as u64, limit);
assert!(w7 >= 1);
// Explicit -S no longer depends on worker count for per_line, so small inputs stay lazy.
let (o8, w8) = run_counting_width(&vec![Str::lit("-S"), Str::lit("64K"), small_p.clone()], "");
assert_eq!(&*o8, "a\nb\n");
assert_eq!(w8, 0);
let (o9, w9) = run_counting_width(&vec![Str::lit("-S"), Str::lit("64K"), Str::lit("--parallel=1"), small_p], "");
assert_eq!(&*o9, "a\nb\n");
assert_eq!(w9, 0);
Ok(())
}
}
});
}

pub struct FixedWidthTasks {
w: u64,
}
impl FixedWidthTasks {
pub fn provide(w: u64) -> rt::service::Provided {
let layer = std::sync::Arc::new(Self { w });
rt::tasks::provide(layer)
}
}
impl rt::tasks::Tasks for FixedWidthTasks {
fn width(&self) -> u64 {
self.w
}
}

#[test]
fn worker_caps_follow_tasks_width_default_ram_stays_capped_at_512_mib_and_regular_stdin_stays_buffered() {
rt::testing::check(|| {
let o_auto = parse_args(&Vec::new())?;
let o_p1 = parse_args(&vec![Str::lit("--parallel=1")])?;
let o_p48 = parse_args(&vec![Str::lit("--parallel=48")])?;
let o_p99 = parse_args(&vec![Str::lit("--parallel=99")])?;
{
let _layer_338 = rt::tasks::deterministic();

for &(tw, want_auto, want_48, want_99) in [(0u64, 1u64, 1u64, 1u64), (16, 16, 16, 16), (64, 64, 48, 64), (128, 64, 48, 64)].iter() {
{
let _layer_336 = FixedWidthTasks::provide(tw);

assert_eq!(eng_effective_workers(&o_auto), want_auto);
assert_eq!(eng_effective_workers(&o_p1), 1);
assert_eq!(eng_effective_workers(&o_p48), want_48);
assert_eq!(eng_effective_workers(&o_p99), want_99);
}
}
{
let _layer_337 = FixedWidthTasks::provide(64);

assert_eq!(eng_sort_workers(&o_auto, RDX_PAR_LANE_BYTES * 3), 3);
}
}
let sample = "MemTotal:       8388608 kB\nMemFree:        1024 kB\nMemAvailable:   4194304 kB\n";
assert!(main_meminfo_bytes(sample, "MemTotal:") == Some(8_388_608 * 1024));
assert!(main_meminfo_bytes(sample, "MemAvailable:") == Some(4_194_304 * 1024));
assert!(matches!(main_meminfo_bytes(sample, "Missing:"), None));
assert!(main_meminfo_bytes("MemAvailable: 0 kB\n", "MemAvailable:") == Some(0));
assert!(matches!(main_meminfo_bytes("MemAvailable: 99999999999999999999999 kB\n", "MemAvailable:"), None));
for &(cap, want) in [(0u64, 0u64), (EXT_PAR_SPILL_MIN, EXT_PAR_SPILL_MIN), (EXT_BASE_CHUNK, EXT_BASE_CHUNK), (1_207_959_552, 1_073_741_824), (2_415_919_104, EXT_MAX_BUF_CHUNK), (EXT_MAX_CHUNK, EXT_MAX_BUF_CHUNK)].iter() {
assert_eq!(ext_buf_chunk_cap(cap), want);
}
let o_4g = parse_args(&vec![Str::lit("-S"), Str::lit("4G")])?;
let pct_raw = cli_raw_of_words(&[Str::lit("-S"), Str::lit("50%")]);
{
let _layer_344 = rt::sys::MemFs::provide();
let _layer_345 = rt::sys::env::Test::provide();
let _layer_346 = rt::sys::SystemProcess::provide();
let _layer_347 = FallbackDarwinHostMem::provide();

assert!(matches!(darwin_host_mem::memsize(), None));
if cfg!(target_os = "linux") {
rt::sys::fs::create_dir("/proc")?;
// Large host MemAvailable must not lift the automatic default past 512 MiB (no cgroup probe yet).
// Strictly interior (unclamped) scaling: 1/2 MemAvailable, 1/4 MemTotal-only, 3/4 explicit.
for (info, want_auto, want_4g) in [(Str::lit("MemTotal: 4194304 kB\nMemAvailable: 524288 kB\n"), 268_435_456u64, 402_653_184u64), (Str::lit("MemTotal: 1048576 kB\n"), 268_435_456u64, 805_306_368u64), (Str::lit("MemTotal: 8388608 kB\nMemAvailable: 2097152 kB\n"), EXT_BASE_CHUNK, 1_610_612_736u64)].iter() {
rt::sys::write_text("/proc/meminfo", info)?;
assert_eq!(main_probe_chunk_cap(&o_auto), *want_auto);
assert_eq!(main_probe_chunk_cap(&o_4g), *want_4g);
}
rt::sys::fs::write("/proc/meminfo", &b"MemTotal: 67108864 kB\nMemAvailable: 16777216 kB\n".to_vec())?;
assert_eq!(main_probe_chunk_cap(&o_auto), EXT_BASE_CHUNK);
assert_eq!(main_probe_chunk_cap(&o_4g), EXT_MAX_CHUNK);
// 300 KB of newlines (< 8 MiB raw, ~9.9 MB charged) stays in memory at 16 GiB, but
// probes and spills (hitting missing -T) once MemAvailable drops to 0 kB.
let nl = rt::text::repeat("\n", 300_000);
rt::sys::write_text("/nl.txt", &nl)?;
let (ok_c, _, _) = capture_words(&vec![Str::lit("-n"), Str::lit("--parallel=1"), Str::lit("-T"), Str::lit("/no-such-tmp"), Str::lit("/nl.txt")], "");
assert_eq!(ok_c, 0);
rt::sys::fs::write("/proc/meminfo", &b"MemTotal: 67108864 kB\nMemAvailable: 0 kB\n".to_vec())?;
assert_eq!(main_probe_chunk_cap(&o_auto), EXT_PAR_SPILL_MIN);
assert_eq!(main_probe_chunk_cap(&o_4g), EXT_PAR_SPILL_MIN);
let (sp_file, _, sp_ferr) = capture_words(&vec![Str::lit("-n"), Str::lit("--parallel=1"), Str::lit("-T"), Str::lit("/no-such-tmp"), Str::lit("/nl.txt")], "");
assert!(sp_file == MAIN_EXIT_FAULT && rt::text::contains(&sp_ferr, "cannot create temporary file"));
let (sp_in, _, sp_ierr) = capture_words(&vec![Str::lit("-n"), Str::lit("--parallel=1"), Str::lit("-T"), Str::lit("/no-such-tmp")], &nl);
assert!(sp_in == MAIN_EXIT_FAULT && rt::text::contains(&sp_ierr, "cannot create temporary file"));
rt::sys::fs::write("/proc/meminfo", &b"MemTotal: 0 kB\n".to_vec())?;
assert_eq!(main_probe_chunk_cap(&o_auto), EXT_BASE_CHUNK);
assert_eq!(main_probe_chunk_cap(&o_4g), EXT_MAX_CHUNK);
assert_eq!(main_physical_bytes_raw(&pct_raw), CLI_PHYS_BYTES);
} else if cfg!(target_os = "macos") {
assert_eq!(main_probe_chunk_cap(&o_auto), EXT_BASE_CHUNK);
assert_eq!(main_probe_chunk_cap(&o_4g), EXT_MAX_CHUNK);
assert_eq!(main_physical_bytes_raw(&pct_raw), CLI_PHYS_BYTES);
{
let _layer_341 = FixedDarwinHostMem::provide(Some(1_073_741_824));

assert_eq!(main_probe_chunk_cap(&o_auto), 268_435_456);
assert_eq!(main_probe_chunk_cap(&o_4g), 805_306_368);
}
{
let _layer_342 = FixedDarwinHostMem::provide(Some(0));

assert_eq!(main_probe_chunk_cap(&o_auto), EXT_BASE_CHUNK);
assert_eq!(main_probe_chunk_cap(&o_4g), EXT_MAX_CHUNK);
}
{
let _layer_343 = SystemDarwinHostMem::provide();

assert!(matches!(darwin_host_mem::memsize(), Some(b) if b > 0));
assert!(main_probe_chunk_cap(&o_auto) <= EXT_BASE_CHUNK);
}
}
}
// The regular-file stdin checks run in tests/cli.rs, outside the multithreaded test harness.
Ok(())
});
}

pub struct OverrideFileIdFs {
target_a: Str,
lo_a: u64,
hi_a: u64,
lo_b: u64,
hi_b: u64,
stdin_kind: FileKind,
}
impl OverrideFileIdFs {
pub fn provide(target_a: Str, lo_a: u64, hi_a: u64, lo_b: u64, hi_b: u64, stdin_kind: FileKind) -> rt::service::Provided {
let layer = std::sync::Arc::new(Self { target_a, lo_a, hi_a, lo_b, hi_b, stdin_kind });
rt::sys::FS.provide(layer)
}
}
impl rt::sys::Fs for OverrideFileIdFs {
fn read(&self, path: &str) -> Result<Vec<u8>, IoError> {
rt::sys::fs::read(path)
}
/// Appends the whole file at `path` to `into`, so a caller reading many files reuses one
/// buffer. A failure leaves the bytes and length of `into` as they were; its capacity may
/// have grown.
fn read_into(&self, path: &str, into: &mut Bytes) -> Result<(), IoError> {
rt::sys::fs::read_into(path, into)
}
fn read_text(&self, path: &str) -> Result<Str, rt::OneOf2<IoError, Malformed>> {
rt::sys::fs::read_text(path)
}
/// Replaces `path` with `bytes`. Under [[std.sys.SystemFs]], delegates to
/// [[std.os.save_atomic]]: writes a sibling temporary file, flushes file data to stable
/// storage (`fsync` or its platform equivalent), atomically renames it over `path`, and syncs
/// the parent directory. On POSIX, replacing an existing regular file preserves its `0777`
/// mode bits; creating a new file uses mode `0600` masked by `umask`.
///
/// [[std.sys.Fs.write_atomic]] also uses a sibling temporary file and atomic rename, but omits
/// `fsync`, so use it for fast atomic replacement when power-loss durability is not required.
/// [[std.sys.Fs.open]] (or [[std.sys.Fs.open_mode_os]]) with [[std.sys.Fs.write_all]] streams
/// directly without temporary files or `fsync`. Use [[std.sys.Fs.write_durable]] for explicit
/// [[std.os.SyncMode]] control.
fn write(&self, path: &str, bytes: &Vec<u8>) -> Result<(), IoError> {
rt::sys::fs::write(path, bytes)
}
/// What `dir` holds, without `.`, `..` or names that aren't UTF-8. [[std.sys.SystemFs]] sorts it
/// by name.
fn list(&self, dir: &str) -> Result<Vec<DirEntry>, IoError> {
rt::sys::fs::list(dir)
}
/// Lists `dir` as [[std.sys.Fs.list]] does, plus the raw bytes of any entry name that is not
/// valid UTF-8 (`invalid`). UTF-8-only virtual layers inherit empty `invalid` via `list`.
fn list_lossless(&self, dir: &str) -> Result<DirListing, IoError> {
rt::sys::fs::list_lossless(dir)
}
/// Metadata for `path` itself, the entry a symbolic link is rather than its target (`lstat`):
/// a link answers `kind = FileKind.Symlink`, so a caller tells the two apart. [[std.sys.Fs.lstat]]
/// spells the same guarantee for code where the `lstat` answer is the point.
fn stat(&self, path: &str) -> Result<Stat, IoError> {
rt::sys::fs::stat(path)
}
fn stat_fd(&self, fd: Fd) -> Result<Stat, IoError> {
let _ = fd;
Ok(Stat { kind: self.stdin_kind, len: 0, modified: Timestamp { ns: 0 }, inode: self.lo_b, inode_hi: self.hi_b, dev: 9, mode: 0, changed: Timestamp { ns: 0 }, nlink: 0 })
}
fn remove(&self, path: &str) -> Result<(), IoError> {
rt::sys::fs::remove(path)
}
fn rename(&self, from: &str, to: &str) -> Result<(), IoError> {
rt::sys::fs::rename(from, to)
}
/// Creates `path` atomically with permission bits `mode` (masked by umask; e.g. `0o700` = `448`
/// for private scratch directories). In-memory/simulated layers ignore POSIX mode bits.
fn create_dir_mode(&self, path: &str, mode: u32) -> Result<(), IoError> {
rt::sys::fs::create_dir_mode(path, mode)
}
fn read_link(&self, path: &str) -> Result<Str, IoError> {
rt::sys::fs::read_link(path)
}
/// Resolves `path` against the working directory, expanding symbolic links and folding `.`
/// and `..`. Missing trailing components stay folded after their resolved prefix; an empty
/// path or a missing component before `..` fails `NotFound`, a non-directory parent
/// (including before `..`) fails `NotDir`, and a symlink cycle fails `ELOOP`. If the path
/// or a link in its final component ends in a separator or a `.` component, resolving
/// an existing non-directory fails `NotDir`.
fn resolve(&self, path: &str) -> Result<Str, IoError> {
rt::sys::fs::resolve(path)
}
/// Whether anything stands at `path` (`lstat`, so a dangling symlink counts). A missing
/// entry, or a parent that is no directory, answers `false`; any other failure fails.
fn exists(&self, path: &str) -> Result<bool, IoError> {
rt::sys::fs::exists(path)
}
/// Makes the directory `path` and every missing one above it, like `mkdir -p`. A directory
/// or symlink already standing at a step is fine; anything else in the way fails `Exists`.
fn make_dir_all(&self, path: &str) -> Result<(), IoError> {
rt::sys::fs::make_dir_all(path)
}
/// Removes the file, link or whole directory tree at `path`, like `rm -r`, unlinking a
/// symlink and never following it. A `path` that is already gone is done, not a failure.
/// When removing an entry inside a directory fails, `IoError.path` names that entry.
fn remove_tree(&self, path: &str) -> Result<(), IoError> {
rt::sys::fs::remove_tree(path)
}
/// Opens `path` as `how` asks (permission bits `0644` when it creates the file). The
/// descriptor is close-on-exec, and `close` is the only way to give it back.
fn open(&self, path: &str, how: OpenHow) -> Result<Fd, IoError> {
rt::sys::fs::open(path, how)
}
/// Reads once from `fd` onto the end of `into` (`std.bytes.Bytes.read_from_fd`): how many
/// bytes landed, `0` at end of file.
fn read_some(&self, fd: Fd, into: &mut Bytes) -> Result<u64, IoError> {
rt::sys::fs::read_some(fd, into)
}
/// Writes all of `bytes` to `fd`.
fn write_all(&self, fd: Fd, bytes: &[u8]) -> Result<(), IoError> {
rt::sys::fs::write_all(fd, bytes)
}
/// Flushes `fd`'s written bytes as `how` asks (`std.os.sync_as`).
fn sync(&self, fd: Fd, how: SyncMode) -> Result<(), IoError> {
rt::sys::fs::sync(fd, how)
}
/// Takes the advisory lock `how` names on `fd`, or releases it (`Unlock`). A whole-file lock
/// request replaces the previous whole-file mode for the same open file description; repeating
/// a held mode does not stack another lock. Conversion between shared and exclusive need not be
/// atomic: on Linux and Windows the previous lock may be released before the new mode is
/// acquired, and if acquiring the new mode then fails, the previous lock is not restored. All
/// byte-range modes (`Range*`, including `RangeTestExclusive` and `RangeUnlock`) require
/// `len > 0` and `start + len <= std.sys.MAX_FILE_LEN`; `len == 0` or a range past
/// `std.sys.MAX_FILE_LEN` fails with `IoKind.Invalid` (`EINVAL`). On Windows, byte-range modes
/// overlapping the reserved sentinel byte `0x7FFF_FFFF_0000_0000` also fail with
/// `IoKind.Invalid` (`EINVAL`). To test a whole-file lock without waiting, open the file again
/// and lock that descriptor with `.ExclusiveNonBlocking`: `IoKind.WouldBlock` means someone
/// holds it.
fn lock(&self, fd: Fd, how: FlockMode) -> Result<(), IoError> {
rt::sys::fs::lock(fd, how)
}
/// The size in bytes of the file open as `fd` (`fstat`).
fn size(&self, fd: Fd) -> Result<u64, IoError> {
rt::sys::fs::size(fd)
}
/// Appends up to `len` bytes of the file open as `fd`, from file offset `at`, to `into`
/// (`pread`, so the descriptor's own offset is neither read nor moved): how many landed,
/// fewer than `len` only at end of file. A failure leaves `into` as it was.
fn read_at(&self, fd: Fd, at: u64, len: u64, into: &mut Bytes) -> Result<u64, IoError> {
rt::sys::fs::read_at(fd, at, len, into)
}
/// Writes all of `bytes` to the file open as `fd` starting at file offset `at` (`pwrite`, so
/// the descriptor's own offset is neither read nor moved), returning `bytes.len` once all bytes
/// have landed. Rejects `at > MAX_FILE_LEN`, `at + bytes.len > MAX_FILE_LEN`, `OpenHow.Append`
/// (`Invalid` / `EINVAL`), and read-only descriptors (`io_of(EBADF)`).
fn write_at(&self, fd: Fd, at: u64, bytes: &[u8]) -> Result<u64, IoError> {
rt::sys::fs::write_at(fd, at, bytes)
}
/// Cuts or extends the file open as `fd` to exactly `len` bytes (`ftruncate`); an
/// extension reads back as zeros.
fn truncate(&self, fd: Fd, len: u64) -> Result<(), IoError> {
rt::sys::fs::truncate(fd, len)
}
/// Returns `(pid, nonce)` to seed exclusive sibling temp filenames beside `leaf` in
/// [[std.sys.Fs.write_atomic]]: real `(getpid, temp_nonce)` on host filesystems and
/// deterministic `(0, 0)` on virtual or simulated filesystems.
fn temp_seed(&self, leaf: &str) -> (i32, u64) {
rt::sys::fs::temp_seed(leaf)
}
/// Copies the regular file at `from` to `to` under `opts`, answering the bytes copied.
/// Never follows symlinks at either end, rejects self-copy/hardlinks, and publishes atomically.
fn copy_file_with(&self, from: &str, to: &str, opts: CopyOptions) -> Result<u64, IoError> {
rt::sys::fs::copy_file_with(from, to, opts)
}
/// Opaque [[std.sys.NativeFileFd]] witness carrying a non-owning borrow of `fd` when it names
/// a real OS descriptor handled by [[std.sys.SystemFs]] (`Some`), or `None` for virtual,
/// in-memory or simulated layers whose descriptors are not kernel file descriptors.
fn native_fd(&self, fd: Fd) -> Option<NativeFileFd> {
rt::sys::fs::native_fd(fd)
}
/// Whether the caller may create, write, rename and remove entries directly beneath
/// this directory and its pinned subdirectories using native descriptor-relative calls.
/// A reopened directory must match the still-open `dir` by file identity. Forwarding
/// [[std.sys.Fs.native_fd]] alone leaves these mutations under layer control.
fn allow_native_child_mutations(&self, _dir: Fd) -> bool {
rt::sys::fs::allow_native_child_mutations(_dir)
}
/// Sealed token gating the file-watcher helpers (`std.sys.pal_watch_*`), which call the system
/// directly with paths and descriptor numbers of the caller's choosing. Defaults to `None` (and
/// `priv` prevents external calls and implicit `..` forwarding), so a layer that narrows
/// `std.sys.Fs` turns them off; only [[std.sys.SystemFs]] returns `Some`.
fn native_watch_token(&self) -> Option<NativeWatchToken> {
rt::sys::fs::native_watch_token()
}
fn close(&self, fd: Fd) -> Result<(), IoError> {
rt::sys::fs::close(fd)
}
/// Opens lossless `OsPath` `path` as `how` asks with explicit POSIX permission bits `mode`
/// when creating a new file (ignored on virtual/in-memory layers).
fn open_mode_os(&self, path: &OsPath, how: OpenHow, mode: u32) -> Result<Fd, IoError> {
rt::sys::fs::open_mode_os(path, how, mode)
}
/// Appends the whole file at lossless `OsPath` `path` to `into`.
fn read_into_os(&self, path: &OsPath, into: &mut Bytes) -> Result<(), IoError> {
rt::sys::fs::read_into_os(path, into)
}
/// Durably writes `bytes` to lossless `OsPath` `path` (`save_atomic`).
fn write_os(&self, path: &OsPath, bytes: &Vec<u8>) -> Result<(), IoError> {
rt::sys::fs::write_os(path, bytes)
}
/// Metadata for lossless `OsPath` `path` itself without following a final symbolic link (`lstat`).
fn stat_os(&self, path: &OsPath) -> Result<Stat, IoError> {
rt::sys::fs::stat_os(path)
}
fn stat_follow_os(&self, path: &OsPath) -> Result<Stat, IoError> {
let st = rt::sys::fs::stat_follow_os(path)?;
if !matches!(st.kind, FileKind::File) {
return Ok(st);
}
if path.view_of() == &self.target_a.as_bytes().to_vec() {
Ok(Stat { dev: 9, inode: self.lo_a, inode_hi: self.hi_a, ..st })
} else {
Ok(Stat { dev: 9, inode: self.lo_b, inode_hi: self.hi_b, ..st })
}
}
/// Whether anything stands at lossless `OsPath` `path` (`lstat`, so a dangling symlink counts).
fn exists_os(&self, path: &OsPath) -> Result<bool, IoError> {
rt::sys::fs::exists_os(path)
}
/// Removes the file, symlink, or empty directory at lossless `OsPath` `path`.
fn remove_os(&self, path: &OsPath) -> Result<(), IoError> {
rt::sys::fs::remove_os(path)
}
/// Atomically renames lossless `OsPath` `from` over `to`.
fn rename_os(&self, from: &OsPath, to: &OsPath) -> Result<(), IoError> {
rt::sys::fs::rename_os(from, to)
}
/// Hard-links lossless `OsPath` `from` to `to`, failing `Exists` if `to` already exists.
fn link_os(&self, from: &OsPath, to: &OsPath) -> Result<(), IoError> {
rt::sys::fs::link_os(from, to)
}
/// Creates a symbolic link at `link` pointing to `target` (`symlinkat(2)` on POSIX). Fails
/// `ENOSYS` on Windows, WASM, and virtual layers unless overridden (implemented by
/// [[std.sys.MemFs]] and [[std.sys.SimFs]]).
fn symlink(&self, _target: &str, link: &str) -> Result<(), IoError> {
rt::sys::fs::symlink(_target, link)
}
/// Creates directory at lossless `OsPath` `path` with permission bits `mode`.
fn create_dir_mode_os(&self, path: &OsPath, mode: u32) -> Result<(), IoError> {
rt::sys::fs::create_dir_mode_os(path, mode)
}
/// Flushes directory metadata at lossless `OsPath` `dir` (`""` means working directory `"."`).
fn sync_dir_os(&self, dir: &OsPath) -> Result<(), IoError> {
rt::sys::fs::sync_dir_os(dir)
}
/// Maps regular file at lossless `OsPath` `path` read-only as a linear `std.ReadMap`.
fn mmap_ro_os(&self, path: &OsPath) -> Result<ReadMap, IoError> {
rt::sys::fs::mmap_ro_os(path)
}
/// Maps the regular file already open as `fd` read-only over that descriptor, without
/// re-resolving any path (no TOCTOU): `SystemFs` maps it directly with one `fstat`, while
/// `MemFs`/`SimFs` answer an owned point-in-time snapshot of the open descriptor's bytes.
fn mmap_ro_fd(&self, fd: Fd) -> Result<ReadMap, IoError> {
rt::sys::fs::mmap_ro_fd(fd)
}
/// Maps the shared-memory regular file already open as `fd` read-only as an aliasing-safe
/// `std.SharedReadMap`: another process may write the pages concurrently, so reads go only
/// through bounds-checked atomic loads (`load_u32_le`, `load_u64_le`, `copy_out`).
fn mmap_shm_ro_fd(&self, fd: Fd) -> Result<SharedReadMap, IoError> {
rt::sys::fs::mmap_shm_ro_fd(fd)
}
/// Reads once from `fd` onto the end of `into`, appending at most `max_bytes` bytes even when
/// `into` holds more spare capacity. When `max_bytes == 0`, returns `0` immediately without
/// reserving capacity or issuing a read (pass `max_bytes > 0` to distinguish a zero cap from
/// EOF). On [[std.sys.SystemFs]], the single read requests
/// `min(max_bytes, max(spare, std.sys.READ_SPARE), std.os.IO_MAX)` bytes (never reserving an
/// unbounded `max_bytes` upfront and never consuming more than `max_bytes` from a non-seekable
/// stream), reusing existing spare capacity without allocating when it already covers the
/// request, retrying `EINTR`, and leaving `into`'s length and existing bytes unchanged on EOF
/// or error (capacity may have grown). [[std.sys.SimFs]] and [[std.sys.MemFs]] read at most
/// `min(max_bytes, std.sys.READ_SPARE)` bytes and advance the descriptor cursor by the exact
/// count returned. Layers that do not override this op fail `std.os.ENOTSUP` (even when
/// `max_bytes == 0`) rather than calling [[std.sys.Fs.read_some]] and truncating, which would
/// discard unread bytes from a non-seekable stream.
fn read_some_max(&self, _fd: Fd, _into: &mut Bytes, _max_bytes: u64) -> Result<u64, IoError> {
rt::sys::fs::read_some_max(_fd, _into, _max_bytes)
}
/// Atomically exchanges the directory entries at `from` and `to` without following a trailing
/// symbolic link on either path (`renameat2(RENAME_EXCHANGE)` on Linux,
/// `renameatx_np(RENAME_SWAP)` on macOS). Both paths must already exist on the same filesystem
/// and may differ in kind (for example a regular file and a directory, or a file and a
/// symbolic link). Exchanging an existing path with itself is a no-op; a missing path leaves
/// the other untouched and fails `NotFound`. Never simulates exchange with a non-atomic
/// multi-step rename: [[std.sys.SystemFs]] fails `std.os.ENOTSUP` on Windows, `std.os.ENOSYS`
/// on WASM, and propagates unsupported-filesystem errors unchanged. Layers that do not
/// override this op fail `std.os.ENOTSUP`.
fn exchange(&self, _from: &str, _to: &str) -> Result<(), IoError> {
rt::sys::fs::exchange(_from, _to)
}
/// Sets access and modification timestamps on `path`, following a trailing symbolic link
/// (`utimensat(AT_FDCWD, path, times, 0)` on POSIX; `SetFileInformationByHandle(FileBasicInfo)`
/// on Windows). Because [[std.sys.Stat]] exposes only `modified`, [[std.sys.MemFs]] and
/// [[std.sys.SimFs]] accept `atime` and store only `mtime`. Both virtual layers use a
/// deterministic counter updated only by `set_times*`, not wall-clock writes or truncates.
/// Fails `ENOSYS` on WASM and on layers that do not override this op.
fn set_times(&self, path: &str, _atime: FileTime, _mtime: FileTime) -> Result<(), IoError> {
rt::sys::fs::set_times(path, _atime, _mtime)
}
/// Sets access and modification timestamps on `path` without following a trailing symbolic link
/// (`utimensat(AT_FDCWD, path, times, AT_SYMLINK_NOFOLLOW)` on POSIX; `FILE_FLAG_OPEN_REPARSE_POINT`
/// on Windows), so dangling symbolic links succeed. Fails `ENOSYS` on WASM and on layers that
/// do not override this op.
fn set_times_nofollow(&self, path: &str, _atime: FileTime, _mtime: FileTime) -> Result<(), IoError> {
rt::sys::fs::set_times_nofollow(path, _atime, _mtime)
}
/// Sets access and modification timestamps on open descriptor `fd` (`futimens(2)` on POSIX;
/// `SetFileInformationByHandle(FileBasicInfo)` with a `ReOpenFile` fallback on Windows). Works
/// on read-only and directory descriptors on POSIX, Windows, [[std.sys.MemFs]], and
/// [[std.sys.SimFs]]. Fails `ENOSYS` on WASM and on layers that do not override this op.
fn set_times_fd(&self, _fd: Fd, _atime: FileTime, _mtime: FileTime) -> Result<(), IoError> {
rt::sys::fs::set_times_fd(_fd, _atime, _mtime)
}
}

#[test]
fn overlap_detection_compares_full_128_bit_fileid_and_stages_conservatively_on_missing_fileid() {
rt::testing::check(|| {
{
let _layer_362 = rt::sys::MemFs::provide();

let a = "/a.txt";
let b = "/b.txt";
let missing = "/new.txt";
rt::sys::fs::write(a, &b"2\n1\n".to_vec())?;
rt::sys::fs::write(b, &b"4\n3\n".to_vec())?;
let empty_paths: Vec<OsPath> = Vec::new();
// ReFS-style zero low word with matching non-zero inode_hi aliases (and matches stdin).
{
let _layer_358 = OverrideFileIdFs::provide(Str::from(a), 0, 7, 0, 7, FileKind::File);

assert!(io_output_overlaps_inputs_os(&os_path(a), &vec![os_path(b)]));
assert!(io_output_overlaps_inputs_os(&os_path(a), &empty_paths));
}
// Same low word with distinct inode_hi does not alias.
{
let _layer_359 = OverrideFileIdFs::provide(Str::from(a), 42, 1, 42, 2, FileKind::File);

assert!(!io_output_overlaps_inputs_os(&os_path(a), &vec![os_path(b)]));
assert!(!io_output_overlaps_inputs_os(&os_path(a), &vec![os_path("/./a.txt")]));
assert!(!io_output_overlaps_inputs_os(&os_path(a), &empty_paths));
}
// Missing FileId (0, 0) treats two existing regular files (or regular-file stdin) as
// overlapping, while leaving missing outputs and non-file stdin (pipe/tty) non-overlapping.
{
let _layer_360 = OverrideFileIdFs::provide(Str::from(a), 0, 0, 0, 0, FileKind::File);

assert!(io_output_overlaps_inputs_os(&os_path(a), &vec![os_path(b)]));
assert!(io_output_overlaps_inputs_os(&os_path(a), &vec![os_path("-")]));
assert!(!io_output_overlaps_inputs_os(&os_path(missing), &vec![os_path(b)]));
}
{
let _layer_361 = OverrideFileIdFs::provide(Str::from(a), 0, 0, 0, 0, FileKind::Other);

assert!(!io_output_overlaps_inputs_os(&os_path(a), &empty_paths));
Ok(())
}
}
});
}

pub struct FailStatFollowFs {
fail_a: Str,
fail_b: Str,
err_kind: IoKind,
stdin_res: Result<FileKind, IoKind>,
}
impl FailStatFollowFs {
pub fn provide(fail_a: Str, fail_b: Str, err_kind: IoKind, stdin_res: Result<FileKind, IoKind>) -> rt::service::Provided {
let layer = std::sync::Arc::new(Self { fail_a, fail_b, err_kind, stdin_res });
rt::sys::FS.provide(layer)
}
}
impl rt::sys::Fs for FailStatFollowFs {
fn read(&self, path: &str) -> Result<Vec<u8>, IoError> {
rt::sys::fs::read(path)
}
fn read_into(&self, path: &str, into: &mut Bytes) -> Result<(), IoError> {
rt::sys::fs::read_into(path, into)
}
fn read_text(&self, path: &str) -> Result<Str, rt::OneOf2<IoError, Malformed>> {
rt::sys::fs::read_text(path)
}
fn write(&self, path: &str, bytes: &Vec<u8>) -> Result<(), IoError> {
rt::sys::fs::write(path, bytes)
}
fn list(&self, dir: &str) -> Result<Vec<DirEntry>, IoError> {
rt::sys::fs::list(dir)
}
fn list_lossless(&self, dir: &str) -> Result<DirListing, IoError> {
rt::sys::fs::list_lossless(dir)
}
fn stat(&self, path: &str) -> Result<Stat, IoError> {
rt::sys::fs::stat(path)
}
fn stat_fd(&self, fd: Fd) -> Result<Stat, IoError> {
let _ = fd;
match self.stdin_res {
Ok(kind) => Ok(Stat { kind, len: 0, modified: Timestamp { ns: 0 }, inode: 77, inode_hi: 0, dev: 9, mode: 0, changed: Timestamp { ns: 0 }, nlink: 0 }),
Err(kind) => Err(rt::sys::io(kind, "")),
}
}
fn remove(&self, path: &str) -> Result<(), IoError> {
rt::sys::fs::remove(path)
}
fn rename(&self, from: &str, to: &str) -> Result<(), IoError> {
rt::sys::fs::rename(from, to)
}
fn create_dir_mode(&self, path: &str, mode: u32) -> Result<(), IoError> {
rt::sys::fs::create_dir_mode(path, mode)
}
fn read_link(&self, path: &str) -> Result<Str, IoError> {
rt::sys::fs::read_link(path)
}
fn resolve(&self, path: &str) -> Result<Str, IoError> {
rt::sys::fs::resolve(path)
}
fn exists(&self, path: &str) -> Result<bool, IoError> {
rt::sys::fs::exists(path)
}
fn make_dir_all(&self, path: &str) -> Result<(), IoError> {
rt::sys::fs::make_dir_all(path)
}
fn remove_tree(&self, path: &str) -> Result<(), IoError> {
rt::sys::fs::remove_tree(path)
}
fn open(&self, path: &str, how: OpenHow) -> Result<Fd, IoError> {
rt::sys::fs::open(path, how)
}
fn read_some(&self, fd: Fd, into: &mut Bytes) -> Result<u64, IoError> {
rt::sys::fs::read_some(fd, into)
}
fn write_all(&self, fd: Fd, bytes: &[u8]) -> Result<(), IoError> {
rt::sys::fs::write_all(fd, bytes)
}
fn sync(&self, fd: Fd, how: SyncMode) -> Result<(), IoError> {
rt::sys::fs::sync(fd, how)
}
fn lock(&self, fd: Fd, how: FlockMode) -> Result<(), IoError> {
rt::sys::fs::lock(fd, how)
}
fn size(&self, fd: Fd) -> Result<u64, IoError> {
rt::sys::fs::size(fd)
}
fn read_at(&self, fd: Fd, at: u64, len: u64, into: &mut Bytes) -> Result<u64, IoError> {
rt::sys::fs::read_at(fd, at, len, into)
}
fn write_at(&self, fd: Fd, at: u64, bytes: &[u8]) -> Result<u64, IoError> {
rt::sys::fs::write_at(fd, at, bytes)
}
fn truncate(&self, fd: Fd, len: u64) -> Result<(), IoError> {
rt::sys::fs::truncate(fd, len)
}
fn temp_seed(&self, leaf: &str) -> (i32, u64) {
rt::sys::fs::temp_seed(leaf)
}
fn copy_file_with(&self, from: &str, to: &str, opts: CopyOptions) -> Result<u64, IoError> {
rt::sys::fs::copy_file_with(from, to, opts)
}
fn native_fd(&self, fd: Fd) -> Option<NativeFileFd> {
rt::sys::fs::native_fd(fd)
}
fn allow_native_child_mutations(&self, _dir: Fd) -> bool {
rt::sys::fs::allow_native_child_mutations(_dir)
}
fn native_watch_token(&self) -> Option<NativeWatchToken> {
rt::sys::fs::native_watch_token()
}
fn close(&self, fd: Fd) -> Result<(), IoError> {
rt::sys::fs::close(fd)
}
fn open_mode_os(&self, path: &OsPath, how: OpenHow, mode: u32) -> Result<Fd, IoError> {
rt::sys::fs::open_mode_os(path, how, mode)
}
fn read_into_os(&self, path: &OsPath, into: &mut Bytes) -> Result<(), IoError> {
rt::sys::fs::read_into_os(path, into)
}
fn write_os(&self, path: &OsPath, bytes: &Vec<u8>) -> Result<(), IoError> {
rt::sys::fs::write_os(path, bytes)
}
fn stat_os(&self, path: &OsPath) -> Result<Stat, IoError> {
rt::sys::fs::stat_os(path)
}
fn stat_follow_os(&self, path: &OsPath) -> Result<Stat, IoError> {
let raw = path.view_of();
if (!self.fail_a.is_empty() && raw == &self.fail_a.as_bytes().to_vec()) || (!self.fail_b.is_empty() && raw == &self.fail_b.as_bytes().to_vec()) {
return Err(rt::sys::io(self.err_kind, &self.fail_a));
}
rt::sys::fs::stat_follow_os(path)
}
fn exists_os(&self, path: &OsPath) -> Result<bool, IoError> {
rt::sys::fs::exists_os(path)
}
fn remove_os(&self, path: &OsPath) -> Result<(), IoError> {
rt::sys::fs::remove_os(path)
}
fn rename_os(&self, from: &OsPath, to: &OsPath) -> Result<(), IoError> {
rt::sys::fs::rename_os(from, to)
}
fn link_os(&self, from: &OsPath, to: &OsPath) -> Result<(), IoError> {
rt::sys::fs::link_os(from, to)
}
fn symlink(&self, _target: &str, link: &str) -> Result<(), IoError> {
rt::sys::fs::symlink(_target, link)
}
fn create_dir_mode_os(&self, path: &OsPath, mode: u32) -> Result<(), IoError> {
rt::sys::fs::create_dir_mode_os(path, mode)
}
fn sync_dir_os(&self, dir: &OsPath) -> Result<(), IoError> {
rt::sys::fs::sync_dir_os(dir)
}
fn mmap_ro_os(&self, path: &OsPath) -> Result<ReadMap, IoError> {
rt::sys::fs::mmap_ro_os(path)
}
fn mmap_ro_fd(&self, fd: Fd) -> Result<ReadMap, IoError> {
rt::sys::fs::mmap_ro_fd(fd)
}
fn mmap_shm_ro_fd(&self, fd: Fd) -> Result<SharedReadMap, IoError> {
rt::sys::fs::mmap_shm_ro_fd(fd)
}
fn read_some_max(&self, _fd: Fd, _into: &mut Bytes, _max_bytes: u64) -> Result<u64, IoError> {
rt::sys::fs::read_some_max(_fd, _into, _max_bytes)
}
fn exchange(&self, _from: &str, _to: &str) -> Result<(), IoError> {
rt::sys::fs::exchange(_from, _to)
}
fn set_times(&self, path: &str, _atime: FileTime, _mtime: FileTime) -> Result<(), IoError> {
rt::sys::fs::set_times(path, _atime, _mtime)
}
fn set_times_nofollow(&self, path: &str, _atime: FileTime, _mtime: FileTime) -> Result<(), IoError> {
rt::sys::fs::set_times_nofollow(path, _atime, _mtime)
}
fn set_times_fd(&self, _fd: Fd, _atime: FileTime, _mtime: FileTime) -> Result<(), IoError> {
rt::sys::fs::set_times_fd(_fd, _atime, _mtime)
}
}

#[test]
fn overlap_detection_fails_closed_on_non_absence_stat_follow_os_and_stat_fd_errors() {
rt::testing::check(|| {
{
let _layer_370 = rt::sys::MemFs::provide();

let a = "/a.txt";
let b = "/b.txt";
let missing = "/new.txt";
rt::sys::fs::write(a, &b"2\n1\n".to_vec())?;
rt::sys::fs::write(b, &b"4\n3\n".to_vec())?;
let empty_paths: Vec<OsPath> = Vec::new();
let other_st = Stat { kind: FileKind::Other, len: 0, modified: Timestamp { ns: 0 }, inode: 12, inode_hi: 0, dev: 3, mode: 0, changed: Timestamp { ns: 0 }, nlink: 0 };
// Non-absence error on output, input, or both fails closed against regular files and Unknown.
for &kind in [IoKind::Denied, IoKind::Other(libc::EIO)].iter() {
{
let _layer_364 = FailStatFollowFs::provide(Str::from(a), Str::new(), kind, Ok(FileKind::File));

assert!(io_output_overlaps_inputs_os(&os_path(a), &vec![os_path(b)]));
assert!(io_output_overlaps_inputs_os(&os_path(b), &vec![os_path(a)]));
assert!(io_output_overlaps_inputs_os(&os_path(a), &empty_paths));
assert!(io_output_overlaps_inputs_os(&os_path(a), &vec![os_path("-")]));
assert!(!io_output_overlaps_inputs_os(&os_path(a), &vec![os_path(missing)]));
assert!(!io_output_overlaps_inputs_os(&os_path(missing), &vec![os_path(a)]));
}
{
let _layer_365 = FailStatFollowFs::provide(Str::from(a), Str::new(), kind, Ok(FileKind::Other));

assert!(!io_output_overlaps_inputs_os(&os_path(a), &empty_paths));
}
{
let _layer_366 = FailStatFollowFs::provide(Str::from(a), Str::from(b), kind, Ok(FileKind::Other));

assert!(io_output_overlaps_inputs_os(&os_path(a), &vec![os_path(b)]));
}
// A failing stat_fd(0) (collapsed to None by stdin_stat) fails closed against
// Present(.File) and Unknown outputs, while Present(.Other) and Absent stay false.
{
let _layer_367 = FailStatFollowFs::provide(Str::from(a), Str::new(), kind, Err(kind));

assert!(io_output_overlaps_inputs_os(&os_path(b), &empty_paths));
assert!(io_output_overlaps_inputs_os(&os_path(b), &vec![os_path("-")]));
assert!(io_output_overlaps_inputs_os(&os_path(a), &empty_paths));
assert!(io_output_overlaps_inputs_os(&os_path(a), &vec![os_path("-")]));
assert!(!io_stdin_matches(&StatProbe::Present(other_st)));
assert!(!io_output_overlaps_inputs_os(&os_path(missing), &empty_paths));
assert!(!io_output_overlaps_inputs_os(&os_path(missing), &vec![os_path("-")]));
}
}
// Confirmed absence (NotFound / NotDir) stays non-overlapping.
for &kind in [IoKind::NotFound, IoKind::NotDir].iter() {
{
let _layer_369 = FailStatFollowFs::provide(Str::from(a), Str::new(), kind, Ok(FileKind::File));

assert!(!io_output_overlaps_inputs_os(&os_path(a), &vec![os_path(b)]));
assert!(!io_output_overlaps_inputs_os(&os_path(a), &empty_paths));
}
}
Ok(())
}
});
}

pub struct FixedDarwinHostMem {
bytes: Option<u64>,
}
impl FixedDarwinHostMem {
pub fn provide(bytes: Option<u64>) -> rt::service::Provided {
let layer = std::sync::Arc::new(Self { bytes });
DARWIN_HOST_MEM.provide(layer)
}
}
impl DarwinHostMem for FixedDarwinHostMem {
fn memsize(&self) -> Option<u64> {
self.bytes
}
}
