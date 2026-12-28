//! `apps/blood-sd/stream_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_class::*;
#[allow(unused_imports)]
use crate::tests_cli_path_fidelity::*;
#[allow(unused_imports)]
use crate::tests_literal::*;
#[allow(unused_imports)]
use crate::tests_pivot::*;
#[allow(unused_imports)]
use crate::tests_preview::*;
#[allow(unused_imports)]
use crate::tests_regex::*;
#[allow(unused_imports)]
use crate::tests_sd::*;

#[test]
fn stream_meta_guards_z_a_and_enables_safe_global_m_streaming() {
rt::testing::check(|| {
let e_m: Engine = compile_engine("(?m)^foo$", "BAR", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?;
assert!(can_stream_engine(&e_m));
let e_negm: Engine = compile_engine("(?m)^foo(?-m)bar$", "BAR", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?;
assert!(!can_stream_engine(&e_negm));
let e_z: Engine = compile_engine("foo\\z", "BAR", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?;
assert!(!can_stream_engine(&e_z));
let e_a: Engine = compile_engine("\\Afoo", "BAR", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?;
assert!(!can_stream_engine(&e_a));
let e_la: Engine = compile_engine("(?m)^foo(?!\\n)", "BAR", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?;
assert!(!can_stream_engine(&e_la));
Ok(())
});
}

#[test]
fn streaming_large_256_kib_in_place_file_replacement_preserves_prefix_miss_skips_rewrite_and_handles_m() {
rt::testing::check(|| {
{
let _layer_3 = rt::sys::SystemEnv::provide();
let _layer_4 = rt::sys::SystemFs::provide();

let dir: Str = make_scratch("stream_file")?;
let end_1__ = 'defer_1: {
let fp: Str = rt::text(&[&dir, &"/big.txt"]);
let mut data: Bytes = Bytes::with_capacity(320000);
for _i in 0u64..25000 {
rt::push_bytes(&mut data, "alpha beta \n".as_bytes());
}
rt::push_bytes(&mut data, "TAIL_KEY=42\n".as_bytes());
match write_raw(&fp, &data) { Ok(v) => v, Err(e) => break 'defer_1 Err(e.into()) };
let st0: Stat = match rt::sys::fs::stat(&fp) { Ok(v) => v, Err(e) => break 'defer_1 Err(e.into()) };
// Zero-hit streaming scan leaves inode untouched.
let (cm, om, em) = run_cap(&vec![Str::lit("--json"), Str::lit("-F"), Str::lit("NEVER_PRESENT"), Str::lit("X"), fp.clone()], b"");
assert!(cm == 0 && em == "" && om.contains("\"files_changed\":0"));
assert_eq!((match rt::sys::fs::stat(&fp) { Ok(v) => v, Err(e) => break 'defer_1 Err(e.into()) }).inode, st0.inode);
// Late hit past 256 KiB copies clean prefix verbatim via pread and replaces tail.
let (ch, oh, eh) = run_cap(&vec![Str::lit("--json"), Str::lit("(TAIL_KEY)=([0-9]+)"), Str::lit("$2:$1"), fp.clone()], b"");
assert!(ch == 0 && eh == "" && oh.contains("\"files_changed\":1") && oh.contains("\"replacements\":1"));
let after: Bytes = match read_raw(&fp) { Ok(v) => v, Err(e) => break 'defer_1 Err(e.into()) };
assert_eq!(after.len() as u64, data.len() as u64);
let tail = &bytes_str(&after)[after.len() - 12..after.len()];
assert_eq!(AsRef::<str>::as_ref(&tail), "42:TAIL_KEY\n");
// Multiline (?m)^ streaming replacement across >256 KiB matches at start of tail line.
let (c2, o2, e2) = run_cap(&vec![Str::lit("--json"), Str::lit("(?m)^42:"), Str::lit("99:"), fp.clone()], b"");
assert!(c2 == 0 && e2 == "" && o2.contains("\"replacements\":1"));
let after2: Bytes = match read_raw(&fp) { Ok(v) => v, Err(e) => break 'defer_1 Err(e.into()) };
assert!(&bytes_str(&after2)[after2.len() - 12..after2.len()] == "99:TAIL_KEY\n");
// Early -n cap mid-stream passes remaining >256 KiB tail through verbatim.
let (c3, o3, e3) = run_cap(&vec![Str::lit("--json"), Str::lit("-F"), Str::lit("-n"), Str::lit("2"), Str::lit("alpha"), Str::lit("ALPHA"), fp.clone()], b"");
assert!(c3 == 0 && e3 == "" && o3.contains("\"replacements\":2"));
let after3: Bytes = match read_raw(&fp) { Ok(v) => v, Err(e) => break 'defer_1 Err(e.into()) };
assert_eq!(after3.len() as u64, data.len() as u64);
assert!(&bytes_str(&after3)[..24] == "ALPHA beta \nALPHA beta \n");
assert!(&bytes_str(&after3)[24..36] == "alpha beta \n");
assert!(&bytes_str(&after3)[after3.len() - 12..after3.len()] == "99:TAIL_KEY\n");
Ok(())
};
let _ = rt::sys::fs::remove_tree(&dir);
end_1__
}
});
}

#[derive(Debug)]
pub(crate) struct ChunkStdioState {
pub(crate) stdin: Vec<u8>,
pub(crate) pos: u64,
pub(crate) max_read: u64,
pub(crate) stdout: Vec<u8>,
pub(crate) stderr: Vec<u8>,
pub(crate) read_calls: u64,
pub(crate) write_calls: u64,
pub(crate) fail_read_at: u64,
pub(crate) fail_write_at: u64,
pub(crate) write_epipe: bool,
}

pub trait ChunkStdioTape: Send + Sync {
fn reset(&self, data: &[u8], max_read: u64, fail_read_at: u64, fail_write_at: u64, write_epipe: bool) {
rt::service::undefined("ChunkStdioTape.reset")
}
fn stdout_bytes(&self) -> Vec<u8> {
rt::service::undefined("ChunkStdioTape.stdout_bytes")
}
fn stderr_bytes(&self) -> Vec<u8> {
rt::service::undefined("ChunkStdioTape.stderr_bytes")
}
fn read_calls(&self) -> u64 {
rt::service::undefined("ChunkStdioTape.read_calls")
}
fn read_in(&self, into: &mut Bytes) -> Result<u64, IoError> {
rt::service::undefined("ChunkStdioTape.read_in")
}
fn write_out(&self, bytes: &[u8]) -> Result<(), IoError> {
rt::service::undefined("ChunkStdioTape.write_out")
}
fn eprintln(&self, s: &str) {
rt::service::undefined("ChunkStdioTape.eprintln")
}
}
pub static CHUNK_STDIO_TAPE: rt::service::Service<dyn ChunkStdioTape> = rt::service::Service::new();
pub mod chunk_stdio_tape {
use super::*;
pub fn reset(data: &[u8], max_read: u64, fail_read_at: u64, fail_write_at: u64, write_epipe: bool) {
match CHUNK_STDIO_TAPE.active() {
Some(layer) => layer.reset(data, max_read, fail_read_at, fail_write_at, write_epipe),
None => CHUNK_STDIO_TAPE.required("ChunkStdioTape").reset(data, max_read, fail_read_at, fail_write_at, write_epipe),
}
}
pub fn stdout_bytes() -> Vec<u8> {
match CHUNK_STDIO_TAPE.active() {
Some(layer) => layer.stdout_bytes(),
None => CHUNK_STDIO_TAPE.required("ChunkStdioTape").stdout_bytes(),
}
}
pub fn stderr_bytes() -> Vec<u8> {
match CHUNK_STDIO_TAPE.active() {
Some(layer) => layer.stderr_bytes(),
None => CHUNK_STDIO_TAPE.required("ChunkStdioTape").stderr_bytes(),
}
}
pub fn read_calls() -> u64 {
match CHUNK_STDIO_TAPE.active() {
Some(layer) => layer.read_calls(),
None => CHUNK_STDIO_TAPE.required("ChunkStdioTape").read_calls(),
}
}
pub fn read_in(into: &mut Bytes) -> Result<u64, IoError> {
match CHUNK_STDIO_TAPE.active() {
Some(layer) => layer.read_in(into),
None => CHUNK_STDIO_TAPE.required("ChunkStdioTape").read_in(into),
}
}
pub fn write_out(bytes: &[u8]) -> Result<(), IoError> {
match CHUNK_STDIO_TAPE.active() {
Some(layer) => layer.write_out(bytes),
None => CHUNK_STDIO_TAPE.required("ChunkStdioTape").write_out(bytes),
}
}
pub fn eprintln(s: &str) {
match CHUNK_STDIO_TAPE.active() {
Some(layer) => layer.eprintln(s),
None => CHUNK_STDIO_TAPE.required("ChunkStdioTape").eprintln(s),
}
}
}

pub struct ChunkStdioTapeMem {
state: std::sync::Arc<rt::sync::Mutex<ChunkStdioState>>,
}
impl ChunkStdioTapeMem {
pub fn provide() -> rt::service::Provided {
let state = std::sync::Arc::new(rt::sync::Mutex::new(ChunkStdioState { stdin: Vec::new(), pos: 0, max_read: 4096, stdout: Vec::new(), stderr: Vec::new(), read_calls: 0, write_calls: 0, fail_read_at: 0, fail_write_at: 0, write_epipe: false }));
let layer = std::sync::Arc::new(Self { state });
CHUNK_STDIO_TAPE.provide(layer)
}
}
impl ChunkStdioTape for ChunkStdioTapeMem {
fn reset(&self, data: &[u8], max_read: u64, fail_read_at: u64, fail_write_at: u64, write_epipe: bool) {
(|st: &mut ChunkStdioState| -> ()  {
st.stdin.truncate(0);
st.stdin.extend_from_slice(data);
st.pos = 0;
st.max_read = max_read;
st.stdout.truncate(0);
st.stderr.truncate(0);
st.read_calls = 0;
st.write_calls = 0;
st.fail_read_at = fail_read_at;
st.fail_write_at = fail_write_at;
st.write_epipe = write_epipe;
})(&mut *self.state.lock());
}
fn stdout_bytes(&self) -> Vec<u8> {
let mut got: Vec<u8> = Vec::new();
(|st: &mut ChunkStdioState| -> ()  {
got = st.stdout[..st.stdout.len()].to_vec();
})(&mut *self.state.lock());
got
}
fn stderr_bytes(&self) -> Vec<u8> {
let mut got: Vec<u8> = Vec::new();
(|st: &mut ChunkStdioState| -> ()  {
got = st.stderr[..st.stderr.len()].to_vec();
})(&mut *self.state.lock());
got
}
fn read_calls(&self) -> u64 {
(|st: &mut ChunkStdioState| st.read_calls)(&mut *self.state.lock())
}
fn read_in(&self, into: &mut Bytes) -> Result<u64, IoError> {
let mut got: Vec<u8> = Vec::new();
let should_fail: bool = (|st: &mut ChunkStdioState| -> bool  {
st.read_calls = st.read_calls + 1;
if st.fail_read_at > 0 && st.read_calls >= st.fail_read_at {
return true;
}
let left: u64 = st.stdin.len() as u64 - st.pos;
let want: u64 = if left > st.max_read {
st.max_read
} else {
left
};
got = st.stdin[st.pos as usize..(st.pos + want) as usize].to_vec();
st.pos = st.pos + want;
false
})(&mut *self.state.lock());
if should_fail {
return Err(rt::sys::io_of(libc::EIO, "<stdin>"));
}
let n: u64 = got.len() as u64;
rt::push_bytes(into, &got);
Ok(n)
}
fn write_out(&self, bytes: &[u8]) -> Result<(), IoError> {
let err_mode: u8 = (|st: &mut ChunkStdioState| -> u8  {
st.write_calls = st.write_calls + 1;
if st.fail_write_at > 0 && st.write_calls >= st.fail_write_at {
return if st.write_epipe {
1
} else {
2
};
}
st.stdout.extend_from_slice(bytes);
0
})(&mut *self.state.lock());
if err_mode == 1 {
return Err(rt::sys::io_of(libc::EPIPE, "<stdout>"));
}
if err_mode == 2 {
return Err(rt::sys::io_of(libc::ENOSPC, "<stdout>"));
};
Ok(())
}
fn eprintln(&self, s: &str) {
(|st: &mut ChunkStdioState| -> ()  {
let line: Vec<u8> = s.as_bytes().to_vec();
st.stderr.extend_from_slice(&line);
st.stderr.push(10);
})(&mut *self.state.lock());
}
}

pub struct ChunkStdio;
impl ChunkStdio {
pub fn provide() -> rt::service::Provided {
rt::sys::STDIO.provide_fixed(&(&Self as &dyn rt::sys::Stdio))
}
}
impl rt::sys::Stdio for ChunkStdio {
fn read_in(&self, into: &mut Bytes) -> Result<u64, IoError> {
chunk_stdio_tape::read_in(into)
}
fn write_out(&self, bytes: &[u8]) -> Result<(), IoError> {
chunk_stdio_tape::write_out(bytes)
}
fn write_err_bytes(&self, _bytes: &[u8]) -> Result<(), IoError> {
Ok(())
}
fn eprintln(&self, s: &str) {
chunk_stdio_tape::eprintln(s);
}
fn is_tty(&self, _fd: i32) -> bool {
false
}
}

pub(crate) fn run_live_stdin(words: &Vec<Str>, data: &[u8], max_read: u64) -> (u8, Vec<u8>, Vec<u8>) {
chunk_stdio_tape::reset(data, max_read, 0, 0, false);
let code = run_words(words);
(code, chunk_stdio_tape::stdout_bytes(), chunk_stdio_tape::stderr_bytes())
}

#[test]
fn live_multi_chunk_stdin_streaming_matches_batch_replace_bytes_across_boundaries_engines_limits_invalid_utf_8_and_errors() {
rt::testing::check(|| {
{
let _layer_8 = rt::sys::SystemFs::provide();
let _layer_9 = ChunkStdioTapeMem::provide();
let _layer_10 = ChunkStdio::provide();

// Fixed same-length, shrinking, growing across tiny chunk sizes splitting matches.
let payload: Bytes = make_bytes("abcdef abcde abc ab a\nabc");
for &step in [1u64, 2u64, 3u64, 7u64, 64u64].iter() {
let (c1, o1, e1) = run_live_stdin(&vec![Str::lit("-F"), Str::lit("abc"), Str::lit("XYZ")], &payload, step);
assert!(c1 == 0 && e1.is_empty() && &o1 == b"XYZdef XYZde XYZ ab a\nXYZ");
let (c2, o2, _) = run_live_stdin(&vec![Str::lit("-F"), Str::lit("abc"), Str::lit("Q")], &payload, step);
assert!(c2 == 0 && &o2 == b"Qdef Qde Q ab a\nQ");
let (c3, o3, _) = run_live_stdin(&vec![Str::lit("-F"), Str::lit("abc"), Str::lit("12345")], &payload, step);
assert!(c3 == 0 && &o3 == b"12345def 12345de 12345 ab a\n12345");
}
// Whole-word fixed streaming with Unicode word boundaries and space replacement across boundaries.
let ww: Str = Str::lit("foo fooé éfoo —foo— foobar foo");
for &step in [2u64, 3u64, 5u64, 9u64].iter() {
let (cw, ow, _) = run_live_stdin(&vec![Str::lit("-F"), Str::lit("-f"), Str::lit("w"), Str::lit("foo"), Str::lit("   ")], ww.as_bytes(), step);
assert!(cw == 0 && &ow == "    fooé éfoo —   — foobar    ".as_bytes());
let (cw2, ow2, _) = run_live_stdin(&vec![Str::lit("-F"), Str::lit("-f"), Str::lit("w"), Str::lit("foo"), Str::lit("BAR")], ww.as_bytes(), step);
assert!(cw2 == 0 && &ow2 == "BAR fooé éfoo —BAR— foobar BAR".as_bytes());
}
// ClassRange, ClassAscii, PivotPair (swap_byte + general), and RegexCap (cap1_wrap) across tiny chunks.
let lines: Str = Str::lit("a=1 b=22\nno_match_line_without_digits\nc=333 tag:ok; end\n");
let (cr, or_, _) = run_live_stdin(&vec![Str::lit("[0-9]+"), Str::lit("N")], lines.as_bytes(), 4);
assert!(cr == 0 && &or_ == b"a=N b=N\nno_match_line_without_digits\nc=N tag:ok; end\n");
let (ca, oa, _) = run_live_stdin(&vec![Str::lit("[a-z0-9]+"), Str::lit("W")], b"ab1 CD\nef2", 3);
assert!(ca == 0 && &oa == b"W CD\nW");
let (cp1, op1, _) = run_live_stdin(&vec![Str::lit("([a-z]+)=([0-9]+)"), Str::lit("$1:$2")], lines.as_bytes(), 3);
assert!(cp1 == 0 && &op1 == b"a:1 b:22\nno_match_line_without_digits\nc:333 tag:ok; end\n");
let (cp2, op2, _) = run_live_stdin(&vec![Str::lit("([a-z]+)=([0-9]+)"), Str::lit("$2=$1")], lines.as_bytes(), 5);
assert!(cp2 == 0 && &op2 == b"1=a 22=b\nno_match_line_without_digits\n333=c tag:ok; end\n");
let (cc, oc, _) = run_live_stdin(&vec![Str::lit("tag:([a-z]+);"), Str::lit("[$1]")], lines.as_bytes(), 4);
assert!(cc == 0 && &oc == b"a=1 b=22\nno_match_line_without_digits\nc=333 [ok] end\n");
// Multiline (?m)^ and empty-matching pending_eof parity against batch replace_bytes.
let e_bol: Engine = compile_engine("(?m)^", ">", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?;
for &sample in ["", "a", "a\n", "a\nb", "a\nb\n"].iter() {
let want: ReplaceOut = replace_bytes(&e_bol, sample.as_bytes(), 0, WorkMode::Apply);
let (cb, ob, _) = run_live_stdin(&vec![Str::lit("(?m)^"), Str::lit(">")], sample.as_bytes(), 1);
assert!(cb == 0 && want.count > 0 && &ob == &want.bytes);
}
// Empty stdin for non-empty engines.
let (ce1, oe1, _) = run_live_stdin(&vec![Str::lit("-F"), Str::lit("abc"), Str::lit("XYZ")], b"", 4);
assert!(ce1 == 0 && oe1.is_empty());
let (ce2, oe2, _) = run_live_stdin(&vec![Str::lit("([a-z]+)=([0-9]+)"), Str::lit("$1:$2")], b"", 4);
assert!(ce2 == 0 && oe2.is_empty());
// -n max-replacements mid-stream passes remaining tail and later chunks through unchanged.
let (cl, ol, _) = run_live_stdin(&vec![Str::lit("-F"), Str::lit("-n"), Str::lit("2"), Str::lit("abc"), Str::lit("Z")], b"abc-abc-abc-abc-abc", 2);
assert!(cl == 0 && &ol == b"Z-Z-abc-abc-abc");
// --json suppresses payload and prints summary.
let (cj, oj, _) = run_live_stdin(&vec![Str::lit("--json"), Str::lit("-F"), Str::lit("abc"), Str::lit("Z")], b"abc-abc", 2);
assert!(cj == 0 && &oj == b"{\"files_scanned\":1,\"files_changed\":1,\"replacements\":2}\n");
// Invalid UTF-8 and NUL bytes preserved verbatim across 2-byte chunk boundaries.
let raw: Bytes = vec![0xff, 0, b'a', b'b', b'c', 0xfe, 0x80, b'a', b'b', b'c'];
let want_raw: Bytes = vec![0xff, 0, b'X', 0xfe, 0x80, b'X'];
let (cu, ou, _) = run_live_stdin(&vec![Str::lit("-F"), Str::lit("abc"), Str::lit("X")], &raw, 2);
assert!(cu == 0 && &ou == &want_raw);
// Mid-stream EPIPE exits 0 with empty stderr and stops reading early.
let big: Bytes = fill_bytes(200, b'x');
chunk_stdio_tape::reset(&big, 4, 0, 2, true);
assert_eq!(run_words(&vec![Str::lit("-F"), Str::lit("x"), Str::lit("y")]), 0);
assert_eq!(chunk_stdio_tape::stderr_bytes().len() as u64, 0);
assert_eq!(chunk_stdio_tape::read_calls(), 2);
let out_ep: Vec<u8> = chunk_stdio_tape::stdout_bytes();
assert!(&out_ep == b"yyyy");
// Non-EPIPE stdout write error (ENOSPC) exits 2 with stdout diagnostic.
chunk_stdio_tape::reset(&big, 4, 0, 1, false);
assert_eq!(run_words(&vec![Str::lit("-F"), Str::lit("x"), Str::lit("y")]), 2);
let err_sp: Vec<u8> = chunk_stdio_tape::stderr_bytes();
assert!(bytes_to_str(&err_sp).unwrap_or_default().contains("stdout"));
// Non-EPIPE stdout write error on --completions reports stdout and exits 2.
chunk_stdio_tape::reset(b"", 4, 0, 1, false);
assert_eq!(run_words(&vec![Str::lit("--completions"), Str::lit("bash")]), 2);
let completion_stderr = chunk_stdio_tape::stderr_bytes();
assert!(bytes_to_str(&completion_stderr).unwrap_or_default().contains("stdout"));
// --completions EPIPE exits 0 with empty stderr.
chunk_stdio_tape::reset(b"", 4, 0, 1, true);
assert_eq!(run_words(&vec![Str::lit("--completions"), Str::lit("bash")]), 0);
assert_eq!(chunk_stdio_tape::stderr_bytes().len() as u64, 0);
// Stdin read error mid-stream exits 2 with <stdin> diagnostic.
chunk_stdio_tape::reset(&big, 4, 2, 0, false);
assert_eq!(run_words(&vec![Str::lit("-F"), Str::lit("x"), Str::lit("y")]), 2);
let err_rd: Vec<u8> = chunk_stdio_tape::stderr_bytes();
assert!(bytes_to_str(&err_rd).unwrap_or_default().contains("<stdin>"));
}
// Multi-chunk streaming via standard std.sys.Stdio.Capture (> READ_SPARE = 4096 bytes) with match spanning boundary 4096.
{
let _layer_11 = rt::sys::SystemFs::provide();
let _layer_12 = rt::sys::stdio::Capture::provide();

let mut mb: Bytes = fill_bytes(9000, b'.');
put_bytes_at(&mut mb, 4094, b"NEEDLE");
put_bytes_at(&mut mb, 8190, b"NEEDLE");
rt::sys::stdio::Capture::feed(&mb);
assert_eq!(run_words(&vec![Str::lit("-F"), Str::lit("NEEDLE"), Str::lit("OK")]), 0);
let got_m: Vec<u8> = rt::sys::stdio::Capture::stdout_bytes();
assert_eq!(got_m.len() as u64, 8992);
assert!(&(&got_m)[4094..4096] == b"OK");
assert!(&(&got_m)[8186..8188] == b"OK");
let mut want_m: Bytes = fill_bytes(8992, b'.');
put_bytes_at(&mut want_m, 4094, b"OK");
put_bytes_at(&mut want_m, 8186, b"OK");
assert!(&got_m == &want_m);
Ok(())
}
});
}

#[test]
fn step_stream_chunk_and_stream_rem_guard_empty_needles_empty_buffers_short_tails_and_exhausted_limits() {
rt::testing::check(|| {
assert_eq!(stream_rem(0, 0), 0);
assert_eq!(stream_rem(5, 2), 3);
assert_eq!(stream_rem(5, 5), 0);
assert_eq!(stream_rem(5, 9), 0);
let e_empty: Engine = make_fixed(Str::new(), Str::lit("X"), false);
let e_fix: Engine = make_fixed(Str::lit("abcd"), Str::lit("WXYZ"), false);
let mut sc: ReplaceScratch = ReplaceScratch::for_engine(&e_empty);
let mut hits: Vec<u64> = Vec::new();
let mut out: Bytes = Bytes::new();
let mut pw: Option<heme_regex::PikeWork> = None;
let mut prev_word: bool = false;
let mut b1: Bytes = make_bytes("hi");
let r_ne: StreamRes = step_stream_chunk(&e_empty, &mut b1, false, 0, 0, &mut prev_word, &mut hits, &mut pw, &mut sc, &mut out);
assert!(r_ne.count == 0 && r_ne.consumed == 0);
let r_ee: StreamRes = step_stream_chunk(&e_empty, &mut b1, true, 0, 0, &mut prev_word, &mut hits, &mut pw, &mut sc, &mut out);
assert!(r_ee.count == 0 && r_ee.consumed == 2);
let mut b_zero: Bytes = Bytes::new();
let r_z: StreamRes = step_stream_chunk(&e_fix, &mut b_zero, true, 0, 0, &mut prev_word, &mut hits, &mut pw, &mut sc, &mut out);
assert!(r_z.count == 0 && r_z.consumed == 0);
let mut b_short: Bytes = make_bytes("abc");
let r_s: StreamRes = step_stream_chunk(&e_fix, &mut b_short, false, 0, 0, &mut prev_word, &mut hits, &mut pw, &mut sc, &mut out);
assert!(r_s.count == 0 && r_s.consumed == 0);
// fast_lit_spare_max never overflows near u64::MAX.
assert!(matches!(heme_regex::fast_lit_spare_max(u64::MAX, u64::MAX, 0, 1, 2), None));
Ok(())
});
}

pub(crate) fn check_live_stdin_parity(words: &Vec<Str>, eng: &Engine, data: &[u8], max_read: u64, want_reads: u64) {
let want: ReplaceOut = replace_bytes(eng, data, 0, WorkMode::Apply);
let (code, got, err) = run_live_stdin(words, data, max_read);
assert!(code == 0 && err.is_empty());
assert_eq!(chunk_stdio_tape::read_calls(), want_reads);
if want.count == 0 {
assert!(&got == data);
} else {
assert!(&got == &want.bytes);
}
}

#[test]
fn multi_chunk_newline_free_stdin_streaming_grows_read_buffer_and_matches_batch_output() {
rt::testing::check(|| {
{
let _layer_13 = rt::sys::SystemFs::provide();
let _layer_14 = ChunkStdioTapeMem::provide();
let _layer_15 = ChunkStdio::provide();

// Small chunks (17 B) across a 257 B newline-free line (16 data reads + 1 EOF read = 17).
let mut small: Bytes = fill_bytes(257, b'x');
put_bytes_at(&mut small, 0, b"k=1 ");
put_bytes_at(&mut small, 63, b" 42 tag:ab; ");
put_bytes_at(&mut small, 128, b"m=99 ");
put_bytes_at(&mut small, 240, b" tag:z; end=7");
let s_view = &small[..];
check_live_stdin_parity(&vec![Str::lit("[0-9]+"), Str::lit("N")], &compile_engine("[0-9]+", "N", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?, s_view, 17, 17);
check_live_stdin_parity(&vec![Str::lit("[a-z0-9]+"), Str::lit("W")], &compile_engine("[a-z0-9]+", "W", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?, s_view, 17, 17);
check_live_stdin_parity(&vec![Str::lit("([a-z]+)=([0-9]+)"), Str::lit("$2:$1")], &compile_engine("([a-z]+)=([0-9]+)", "$2:$1", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?, s_view, 17, 17);
check_live_stdin_parity(&vec![Str::lit("tag:([a-z]+);"), Str::lit("[$1]")], &compile_engine("tag:([a-z]+);", "[$1]", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?, s_view, 17, 17);
check_live_stdin_parity(&vec![Str::lit("(?:)tag:[a-z]+;"), Str::lit("T")], &compile_engine("(?:)tag:[a-z]+;", "T", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?, s_view, 17, 17);
// Exact STREAM_CHUNK (262,144 B) and > STREAM_CHUNK (270,336 B) newline-free inputs
// with 64 KiB reads so `ensure_read_spare` must grow `in_buf` before EOF.
let chunk: u64 = 65536;
let exact_n: u64 = STREAM_CHUNK;
let over_n: u64 = STREAM_CHUNK + 8192;
// Non-matching line-safe patterns flush unchanged at EOF.
let plain_exact: Bytes = fill_bytes(exact_n, b'a');
let plain_over: Bytes = fill_bytes(over_n, b'a');
let e_digits: Engine = compile_engine("[0-9]+", "NUM", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?;
let e_re_miss: Engine = compile_engine("(?:)zzz+[0-9]+", "Z", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?;
check_live_stdin_parity(&vec![Str::lit("[0-9]+"), Str::lit("NUM")], &e_digits, &plain_exact, chunk, 5);
check_live_stdin_parity(&vec![Str::lit("[0-9]+"), Str::lit("NUM")], &e_digits, &plain_over, chunk, 6);
check_live_stdin_parity(&vec![Str::lit("(?:)zzz+[0-9]+"), Str::lit("Z")], &e_re_miss, &plain_over, chunk, 6);
// Matching line-safe patterns with hits near start, chunk boundaries, STREAM_CHUNK, and EOF.
let mut hit_exact: Bytes = fill_bytes(exact_n, b'.');
put_bytes_at(&mut hit_exact, 0, b"12");
put_bytes_at(&mut hit_exact, 131070, b"3456");
put_bytes_at(&mut hit_exact, exact_n - 3, b"789");
check_live_stdin_parity(&vec![Str::lit("[0-9]+"), Str::lit("NUM")], &e_digits, &hit_exact, chunk, 5);
let mut hit_over: Bytes = fill_bytes(over_n, b'.');
put_bytes_at(&mut hit_over, 0, b"tag:first;");
put_bytes_at(&mut hit_over, 65532, b"tag:mid;");
put_bytes_at(&mut hit_over, STREAM_CHUNK - 4, b"tag:edge;");
put_bytes_at(&mut hit_over, over_n - 9, b"tag:last;");
let e_cap: Engine = compile_engine("tag:([a-z]+);", "[$1]", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?;
let e_re: Engine = compile_engine("(?:)tag:[a-z]+;", "X", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?;
check_live_stdin_parity(&vec![Str::lit("tag:([a-z]+);"), Str::lit("[$1]")], &e_cap, &hit_over, chunk, 6);
check_live_stdin_parity(&vec![Str::lit("(?:)tag:[a-z]+;"), Str::lit("X")], &e_re, &hit_over, chunk, 6);
Ok(())
}
});
}

#[test]
fn stdin_keeps_the_word_after_a_stray_byte_with_f_w_and_f_wi() {
rt::testing::check(|| {
{
let _layer_17 = rt::sys::SystemFs::provide();
let _layer_18 = ChunkStdioTapeMem::provide();
let _layer_19 = ChunkStdio::provide();

for (letters, input) in [(Str::lit("w"), &b"  foo\x80foo "[..]), (Str::lit("wi"), &b"  FoO\x80foo "[..])].iter() {
let (code, out, err) = run_live_stdin(&vec![Str::lit("-F"), Str::lit("-f"), rt::owned(&letters), Str::lit("foo"), Str::lit("bar")], input, 10);
assert!(code == 0 && err.is_empty() && chunk_stdio_tape::read_calls() == 2);
assert!(&out == b"  bar\x80foo ");
}
Ok(())
}
});
}
