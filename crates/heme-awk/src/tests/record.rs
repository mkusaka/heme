//! `apps/bawk2/record_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_array::*;
#[allow(unused_imports)]
use crate::tests_compound_assign::*;
#[allow(unused_imports)]
use crate::tests_eval_parity::*;
#[allow(unused_imports)]
use crate::tests_fmt::*;
#[allow(unused_imports)]
use crate::tests_inline_budget::*;
#[allow(unused_imports)]
use crate::tests_num::*;
#[allow(unused_imports)]
use crate::tests_opt::*;
#[allow(unused_imports)]
use crate::tests_parser::*;
#[allow(unused_imports)]
use crate::tests_pinv::*;
#[allow(unused_imports)]
use crate::tests_prefilter_arr_len::*;
#[allow(unused_imports)]
use crate::tests_regex_ere::*;
#[allow(unused_imports)]
use crate::tests_spine::*;
#[allow(unused_imports)]
use crate::tests_streams::*;
#[allow(unused_imports)]
use crate::tests_value_parity::*;
#[allow(unused_imports)]
use crate::tests_vm::*;

#[derive(Debug)]
pub(crate) struct RecChunkState {
pub(crate) data: Bytes,
pub(crate) ends: Vec<u64>,
pub(crate) pos: u64,
pub(crate) idx: u64,
pub(crate) reads: u64,
pub(crate) fail_at: u64,
}

pub trait RecChunkTape: Send + Sync {
fn push_chunk(&self, bytes: &[u8]) {
rt::service::undefined("RecChunkTape.push_chunk")
}
fn push_split(&self, bytes: &[u8], chunk_size: u64) {
rt::service::undefined("RecChunkTape.push_split")
}
fn fail_on_read(&self, n: u64) {
rt::service::undefined("RecChunkTape.fail_on_read")
}
fn reads(&self) -> u64 {
rt::service::undefined("RecChunkTape.reads")
}
fn next_chunk(&self, into: &mut Bytes) -> Result<u64, IoError> {
rt::service::undefined("RecChunkTape.next_chunk")
}
}
pub static REC_CHUNK_TAPE: rt::service::Service<dyn RecChunkTape> = rt::service::Service::new();
pub mod rec_chunk_tape {
use super::*;
pub fn push_chunk(bytes: &[u8]) {
match REC_CHUNK_TAPE.active() {
Some(layer) => layer.push_chunk(bytes),
None => REC_CHUNK_TAPE.required("RecChunkTape").push_chunk(bytes),
}
}
pub fn push_split(bytes: &[u8], chunk_size: u64) {
match REC_CHUNK_TAPE.active() {
Some(layer) => layer.push_split(bytes, chunk_size),
None => REC_CHUNK_TAPE.required("RecChunkTape").push_split(bytes, chunk_size),
}
}
pub fn fail_on_read(n: u64) {
match REC_CHUNK_TAPE.active() {
Some(layer) => layer.fail_on_read(n),
None => REC_CHUNK_TAPE.required("RecChunkTape").fail_on_read(n),
}
}
pub fn reads() -> u64 {
match REC_CHUNK_TAPE.active() {
Some(layer) => layer.reads(),
None => REC_CHUNK_TAPE.required("RecChunkTape").reads(),
}
}
pub fn next_chunk(into: &mut Bytes) -> Result<u64, IoError> {
match REC_CHUNK_TAPE.active() {
Some(layer) => layer.next_chunk(into),
None => REC_CHUNK_TAPE.required("RecChunkTape").next_chunk(into),
}
}
}

pub struct RecChunkTapeMem {
state: std::sync::Arc<rt::sync::Mutex<RecChunkState>>,
}
impl RecChunkTapeMem {
pub fn provide() -> rt::service::Provided {
let state = std::sync::Arc::new(rt::sync::Mutex::new(RecChunkState { data: Bytes::new(), ends: Vec::new(), pos: 0, idx: 0, reads: 0, fail_at: u64::MAX }));
let layer = std::sync::Arc::new(Self { state });
REC_CHUNK_TAPE.provide(layer)
}
}
impl RecChunkTape for RecChunkTapeMem {
fn push_chunk(&self, bytes: &[u8]) {
(|st: &mut RecChunkState| -> ()  {
rt::push_bytes(&mut st.data, bytes);
st.ends.push(st.data.len() as u64);
})(&mut *self.state.lock());
}
fn push_split(&self, bytes: &[u8], chunk_size: u64) {
let step: u64 = if chunk_size == 0 {
1
} else {
chunk_size
};
(|st: &mut RecChunkState| -> ()  {
let mut at: u64 = 0;
while at < bytes.len() as u64 {
let rem: u64 = bytes.len() as u64 - at;
let take: u64 = if rem < step {
rem
} else {
step
};
rt::push_bytes(&mut st.data, &bytes[at as usize..(at + take) as usize]);
st.ends.push(st.data.len() as u64);
at += take;
}
})(&mut *self.state.lock());
}
fn fail_on_read(&self, n: u64) {
(|st: &mut RecChunkState| -> ()  {
st.fail_at = n;
})(&mut *self.state.lock());
}
fn reads(&self) -> u64 {
(|st: &mut RecChunkState| st.reads)(&mut *self.state.lock())
}
fn next_chunk(&self, into: &mut Bytes) -> Result<u64, IoError> {
let mut out: Bytes = Bytes::new();
let should_fail: bool = (|st: &mut RecChunkState| -> bool  {
let cur_read: u64 = st.reads;
st.reads += 1;
if cur_read == st.fail_at {
true
} else {
if st.idx < st.ends.len() as u64 {
let end: u64 = st.ends[st.idx as usize];
if end > st.pos {
rt::push_bytes(&mut out, &st.data[st.pos as usize..end as usize]);
}
st.pos = end;
st.idx += 1;
}
false
}
})(&mut *self.state.lock());
if should_fail {
return Err(rt::sys::io_of(libc::EIO, "<stdin>"));
}
let n: u64 = out.len() as u64;
if n > 0 {
rt::push_bytes(into, &out);
}
Ok(n)
}
}

pub struct RecChunkStdio;
impl RecChunkStdio {
pub fn provide() -> rt::service::Provided {
rt::sys::STDIO.provide_fixed(&(&Self as &dyn rt::sys::Stdio))
}
}
impl rt::sys::Stdio for RecChunkStdio {
fn read_in(&self, into: &mut Bytes) -> Result<u64, IoError> {
rec_chunk_tape::next_chunk(into)
}
fn write_out(&self, _bytes: &[u8]) -> Result<(), IoError> {
Ok(())
}
fn write_err_bytes(&self, _bytes: &[u8]) -> Result<(), IoError> {
Ok(())
}
fn eprintln(&self, _s: &str) {
}
fn is_tty(&self, _fd: i32) -> bool {
false
}
}

pub(crate) fn rt_bytes(xs: &[u8]) -> Bytes {
let mut b: Bytes = Bytes::with_capacity(xs.len());
rt::push_bytes(&mut b, xs);
b
}

pub(crate) fn rt_rec_bytes(rec: &RecordState, rbuf: &[u8]) -> Bytes {
if rec.is_owned {
rt_bytes(&*rec.owned_rec)
} else {
rt_bytes(&rbuf[rec.borrow_lo as usize..rec.borrow_hi as usize])
}
}

pub(crate) fn rt_field_eq(rec: &RecordState, rbuf: &[u8], idx0: u64, want: &[u8]) -> bool {
let b: Bytes = rt_field_bytes(rec, rbuf, idx0);
&b == want
}

pub(crate) fn rt_field_len(rec: &RecordState, rbuf: &[u8], idx0: u64) -> u64 {
let b: Bytes = rt_field_bytes(rec, rbuf, idx0);
b.len() as u64
}

pub(crate) fn rt_field_bytes(rec: &RecordState, rbuf: &[u8], idx0: u64) -> Bytes {
let base: Bytes = rt_rec_bytes(rec, rbuf);
let fr: FieldRef = rec.fields[idx0 as usize];
if fr.is_modified() {
rt_bytes(b"<MOD>")
} else {
rt_bytes(&base[fr.lo as usize..fr.hi() as usize])
}
}

pub(crate) fn rt_assert_balanced(pool: &StrPool) -> Result<(), RuntimeError> {
let zeros: Vec<u32> = vec![0; pool.refs.len()];
assert_str_pool_balanced(pool, &zeros, false)
}

pub(crate) fn rt_collect_mem(data: &[u8], rs: &[u8], crlf: bool) -> Result<Vec<Bytes>, rt::OneOf2<IoError, RuntimeError>> {
{
let _layer_3 = rt::sys::fs::Empty::provide();
let _layer_4 = rt::sys::stdio::Null::provide();
let _layer_5 = rt::sys::process::Test::provide();

let r: InputReader = InputReader::from_mem(1, rt_bytes(data));
let mut r_scope = Scoped::new(r, InputReader::close);
let r = &mut *r_scope;
let mut rec: RecordState = RecordState::new();
let mut pool: StrPool = StrPool::new();
let mut re_cache: RegexCache = RegexCache::new();
let mut out: Vec<Bytes> = Vec::new();
while next_record_with_opts(r, &mut rec, &mut pool, rs, FsSnap::DefaultSpace, &mut re_cache, Encoding::Utf8, RsRegexMode::Default, crlf, MAX_REGEX_RS_BYTES)? {
if !rec.rec0_strnum {
return Err(rt::OneOf2::B(RuntimeError { msg: Str::lit("expected rec0_strnum"), safe: false }));
}
out.push(rt_rec_bytes(&rec, &*r.buf));
}
rec.reset(&mut pool);
rt_assert_balanced(&pool).map_err(rt::OneOf2::B)?;
Ok(out)
}
}

pub(crate) fn rt_collect_chunked(data: &[u8], chunk_size: u64, rs: &[u8], crlf: bool) -> Result<Vec<Bytes>, rt::OneOf2<IoError, RuntimeError>> {
{
let _layer_7 = rt::sys::fs::Empty::provide();
let _layer_8 = RecChunkTapeMem::provide();
let _layer_9 = RecChunkStdio::provide();
let _layer_10 = rt::sys::process::Test::provide();

rec_chunk_tape::push_split(data, chunk_size);
let r: InputReader = InputReader::from_stdin(2);
let mut r_scope = Scoped::new(r, InputReader::close);
let r = &mut *r_scope;
let mut rec: RecordState = RecordState::new();
let mut pool: StrPool = StrPool::new();
let mut re_cache: RegexCache = RegexCache::new();
let mut out: Vec<Bytes> = Vec::new();
while next_record_with_opts(r, &mut rec, &mut pool, rs, FsSnap::DefaultSpace, &mut re_cache, Encoding::Utf8, RsRegexMode::Default, crlf, MAX_REGEX_RS_BYTES)? {
out.push(rt_rec_bytes(&rec, &*r.buf));
}
rec.reset(&mut pool);
rt_assert_balanced(&pool).map_err(rt::OneOf2::B)?;
Ok(out)
}
}

pub(crate) fn rt_compile_longest(pat: &str) -> Result<heme_regex::Matcher, heme_regex::Refused> {
let parsed: heme_regex::Parsed = heme_regex::parse_unicode(pat)?;
heme_regex::Matcher::from_parsed(&parsed, heme_regex::CompileOptions { budget: heme_regex::BudgetMode::Runtime, longest: true, unicode: true, ucp: false, word: false, dialect: heme_regex::Dialect::Default })
}

#[test]
fn single_byte_rs_newline_pipe_nul_missing_trailing_newline_embedded_nul_crlf() {
rt::testing::check(|| {
// Empty input -> 0 records.
assert_eq!(rt_collect_mem(b"", b"\n", false)?.len() as u64, 0);
assert_eq!(rt_collect_mem(b"", b"|", false)?.len() as u64, 0);
// Single and double newline.
let n1: Vec<Bytes> = rt_collect_mem(b"\n", b"\n", false)?;
assert!(n1.len() == 1 && n1[0].is_empty());
let n2: Vec<Bytes> = rt_collect_mem(b"\n\n", b"\n", false)?;
assert!(n2.len() == 2 && n2[0].is_empty() && n2[1].is_empty());
// Missing trailing newline.
let m1: Vec<Bytes> = rt_collect_mem(b"alpha\nbeta\ngamma", b"\n", false)?;
assert_eq!(m1.len() as u64, 3);
assert!(&m1[0] == b"alpha");
assert!(&m1[1] == b"beta");
assert!(&m1[2] == b"gamma");
// Pipe delimiter preserves newlines.
let p1: Vec<Bytes> = rt_collect_mem(b"a\nb|c||d", b"|", false)?;
assert_eq!(p1.len() as u64, 4);
assert!(&p1[0] == b"a\nb");
assert!(&p1[1] == b"c");
assert_eq!(p1[2].len() as u64, 0);
assert!(&p1[3] == b"d");
// NUL delimiter and embedded NUL bytes inside newline-delimited record.
let nul_rs: Bytes = rt_bytes(&[0]);
let nul_data: Bytes = rt_bytes(&[b'a', 0, b'\n', b'b', 0]);
let z1: Vec<Bytes> = rt_collect_mem(&nul_data, &nul_rs, false)?;
assert_eq!(z1.len() as u64, 2);
assert!(&z1[0] == b"a");
assert!(&z1[1] == b"\nb");
let emb_nul: Bytes = rt_bytes(&[b'x', 0, b'y', b'\n', b'z']);
let z2: Vec<Bytes> = rt_collect_mem(&emb_nul, b"\n", false)?;
assert_eq!(z2.len() as u64, 2);
assert!(&z2[0] == &[b'x', 0, b'y']);
assert!(&z2[1] == b"z");
// POSIX (crlf=false) preserves \r; Windows (crlf=true) strips \r only before \n.
let pos_cr: Vec<Bytes> = rt_collect_mem(b"a\r\nb\r\r\nc\r", b"\n", false)?;
assert_eq!(pos_cr.len() as u64, 3);
assert!(&pos_cr[0] == b"a\r");
assert!(&pos_cr[1] == b"b\r\r");
assert!(&pos_cr[2] == b"c\r");
let win_cr: Vec<Bytes> = rt_collect_mem(b"a\r\nb\r\r\nc\r", b"\n", true)?;
assert_eq!(win_cr.len() as u64, 3);
assert!(&win_cr[0] == b"a");
assert!(&win_cr[1] == b"b\r");
assert!(&win_cr[2] == b"c\r");
// Custom RS and RS="\0" never strip \r even when crlf=true.
let win_pipe: Vec<Bytes> = rt_collect_mem(b"a\r|b\r|", b"|", true)?;
assert!(win_pipe.len() == 2 && &win_pipe[0] == b"a\r");
Ok(())
});
}

#[test]
fn rs_empty_paragraph_mode_lf_crlf_chunked_boundaries_and_fs_promotion() {
rt::testing::check(|| {
assert_eq!(rt_collect_mem(b"", b"", false)?.len() as u64, 0);
assert_eq!(rt_collect_mem(b"\n\n\n\n", b"", false)?.len() as u64, 0);
let para: Vec<Bytes> = rt_collect_mem(b"\n\na\nb\n\n\nc\nd\n\n", b"", false)?;
assert_eq!(para.len() as u64, 2);
assert!(&para[0] == b"a\nb");
assert!(&para[1] == b"c\nd");
// Missing trailing newline and single trailing newline.
let para2: Vec<Bytes> = rt_collect_mem(b"only\nline", b"", false)?;
assert!(para2.len() == 1 && &para2[0] == b"only\nline");
let para3: Vec<Bytes> = rt_collect_mem(b"only\nline\n", b"", false)?;
assert!(para3.len() == 1 && &para3[0] == b"only\nline");
// 1-byte and 2-byte chunked paragraph mode crossing \n|\n.
for cs in 1u64..4 {
let ch: Vec<Bytes> = rt_collect_chunked(b"\n\nfirst\n1\n\n\nsecond\n2\n", cs, b"", false)?;
assert_eq!(ch.len() as u64, 2);
assert!(&ch[0] == b"first\n1");
assert!(&ch[1] == b"second\n2");
}
// CRLF paragraph mode across 1-byte chunks (split \r|\n, \n|\r\n, \n\r|\n) + lone \r preserved.
let crlf_in: Str = Str::lit("\r\n\nline1\r\nline2\rx\r\n\r\n\np2a\r\np2b\r\n");
for cs in 1u64..4 {
let ch: Vec<Bytes> = rt_collect_chunked(crlf_in.as_bytes(), cs, b"", true)?;
assert_eq!(ch.len() as u64, 2);
assert!(&ch[0] == b"line1\nline2\rx");
assert!(&ch[1] == b"p2a\np2b");
}
assert_eq!(rt_collect_chunked(b"\r\n\r\n\n", 1, b"", true)?.len() as u64, 0);
// Paragraph mode promotes SingleByte(',') -> ParagraphByte(',') and Regex -> ParagraphRegex.
{
let _layer_13 = rt::sys::fs::Empty::provide();
let _layer_14 = rt::sys::stdio::Null::provide();
let _layer_15 = rt::sys::process::Test::provide();

let r: InputReader = InputReader::from_mem(3, rt_bytes(b"a,b\nc,d\n\ne,f"));
let mut r_scope = Scoped::new(r, InputReader::close);
let r = &mut *r_scope;
let mut rec: RecordState = RecordState::new();
let mut pool: StrPool = StrPool::new();
let mut re_cache: RegexCache = RegexCache::new();
assert!(r.next_record(&mut rec, &mut pool, b"", FsSnap::SingleByte(b','), &mut re_cache, Encoding::Utf8)?);
assert!(rec.saved_fs == FsSnap::ParagraphByte(b','));
rec.ensure_field(u32::MAX, &*r.buf, &mut re_cache, Encoding::Utf8);
assert_eq!(rec.fields.len() as u64, 4);
assert!(rt_field_eq(&rec, &*r.buf, 0, b"a"));
assert!(rt_field_eq(&rec, &*r.buf, 1, b"b"));
assert!(rt_field_eq(&rec, &*r.buf, 2, b"c"));
assert!(rt_field_eq(&rec, &*r.buf, 3, b"d"));
let h: RegexHandle = re_cache.get_or_compile(b"[,;]+", Encoding::Utf8, false, false)?;
assert!(r.next_record(&mut rec, &mut pool, b"", FsSnap::Regex(h), &mut re_cache, Encoding::Utf8)?);
assert!(rec.saved_fs == FsSnap::ParagraphRegex(h));
rec.reset(&mut pool);
rt_assert_balanced(&pool)?;
Ok(())
}
});
}

#[test]
fn streaming_literal_multi_char_rs_crosses_refill_and_compaction_boundaries() {
rt::testing::check(|| {
// RS = "\r\n" split across exact chunk boundary "abc\r" | "\ndef\r\n\r\nghi".
{
let _layer_17 = rt::sys::fs::Empty::provide();
let _layer_18 = RecChunkTapeMem::provide();
let _layer_19 = RecChunkStdio::provide();
let _layer_20 = rt::sys::process::Test::provide();

rec_chunk_tape::push_chunk(b"abc\r");
rec_chunk_tape::push_chunk(b"\ndef\r");
rec_chunk_tape::push_chunk(b"\n\r");
rec_chunk_tape::push_chunk(b"\nghi");
let r: InputReader = InputReader::from_stdin(4);
let mut r_scope = Scoped::new(r, InputReader::close);
let r = &mut *r_scope;
let mut rec: RecordState = RecordState::new();
let mut pool: StrPool = StrPool::new();
let mut re_cache: RegexCache = RegexCache::new();
let mut got: Vec<Bytes> = Vec::new();
while r.next_record(&mut rec, &mut pool, b"\r\n", FsSnap::DefaultSpace, &mut re_cache, Encoding::Utf8)? {
got.push(rt_rec_bytes(&rec, &*r.buf));
}
assert_eq!(got.len() as u64, 4);
assert!(&got[0] == b"abc");
assert!(&got[1] == b"def");
assert_eq!(got[2].len() as u64, 0);
assert!(&got[3] == b"ghi");
// Verify EOF-less streaming didn't buffer as regex (no RegexCache entry added).
assert_eq!(re_cache.entries.len() as u64, 0);
rec.reset(&mut pool);
rt_assert_balanced(&pool)?;
}
// Overlapping prefix RS = "aaab" across 1-byte chunks.
let ov: Vec<Bytes> = rt_collect_chunked(b"baaaabaaabc", 1, b"aaab", false)?;
assert_eq!(ov.len() as u64, 3);
assert!(&ov[0] == b"ba");
assert_eq!(ov[1].len() as u64, 0);
assert!(&ov[2] == b"c");
// Valid UTF-8 multi-byte literal RS = "§" ([0xc2, 0xa7]) across 1-byte chunks.
let sec_rs: Bytes = rt_bytes(&[0xc2, 0xa7]);
let sec_in: Bytes = rt_bytes(&[b'1', 0xc2, 0xa7, b'2', 0xc2, 0xa7, b'3']);
let uv: Vec<Bytes> = rt_collect_chunked(&sec_in, 1, &sec_rs, false)?;
assert_eq!(uv.len() as u64, 3);
assert!(&uv[0] == b"1");
assert!(&uv[1] == b"2");
assert!(&uv[2] == b"3");
// Large stream (> 96 KiB) with RS = "\r\n" split across compaction boundary; buffer stays bounded.
{
let _layer_24 = rt::sys::fs::Empty::provide();
let _layer_25 = RecChunkTapeMem::provide();
let _layer_26 = RecChunkStdio::provide();
let _layer_27 = rt::sys::process::Test::provide();

let mut row: Bytes = Bytes::with_capacity(102);
for _ in 0u64..100 {
rt::push_byte(&mut row, b'x');
}
rt::push_bytes(&mut row, "\r\n".as_bytes());
let total_rows: u64 = 1000;
for _ in 0..total_rows {
// Split each row awkwardly so "\r" and "\n" cross refill boundaries.
rec_chunk_tape::push_chunk(&row[..101]);
rec_chunk_tape::push_chunk(&row[101..102]);
}
let r: InputReader = InputReader::from_stdin(5);
let mut r_scope = Scoped::new(r, InputReader::close);
let r = &mut *r_scope;
let mut rec: RecordState = RecordState::new();
let mut pool: StrPool = StrPool::new();
let mut re_cache: RegexCache = RegexCache::new();
let mut count: u64 = 0;
let mut max_buf: u64 = 0;
while r.next_record(&mut rec, &mut pool, b"\r\n", FsSnap::DefaultSpace, &mut re_cache, Encoding::Utf8)? {
let cur_len: u64 = rec.borrow_hi - rec.borrow_lo;
assert_eq!(cur_len, 100);
if r.buf.len() as u64 > max_buf {
max_buf = r.buf.len() as u64;
}
count += 1;
}
assert_eq!(count, total_rows);
assert!(max_buf < 70_000);
assert!(r.buf_gen > 0);
rec.reset(&mut pool);
Ok(())
}
});
}

#[test]
fn regex_rs_classification_eof_buffering_leftmost_longest_anchors_and_cap() {
rt::testing::check(|| {
assert!(is_streaming_literal_rs(b"\r\n", Encoding::Utf8));
assert!(is_streaming_literal_rs(&[0xc2, 0xa7], Encoding::Utf8));
assert!(!is_streaming_literal_rs(&[0xa7, 0xa7], Encoding::Utf8));
assert!(is_streaming_literal_rs(&[0xa7, 0xa7], Encoding::Single));
assert!(!is_streaming_literal_rs(b"[,;]+", Encoding::Utf8));
assert!(!is_streaming_literal_rs(b"a.*z|b", Encoding::Utf8));
assert!(!is_streaming_literal_rs(b"a\\.b", Encoding::Utf8));
// 1. Live `next_record` integration with `RegexCache`: always compiles & buffers to EOF.
{
let _layer_29 = rt::sys::fs::Empty::provide();
let _layer_30 = RecChunkTapeMem::provide();
let _layer_31 = RecChunkStdio::provide();
let _layer_32 = rt::sys::process::Test::provide();

rec_chunk_tape::push_chunk(b"abx");
rec_chunk_tape::push_chunk(b"z");
let r: InputReader = InputReader::from_stdin(6);
let mut r_scope = Scoped::new(r, InputReader::close);
let r = &mut *r_scope;
let mut rec: RecordState = RecordState::new();
let mut pool: StrPool = StrPool::new();
let mut re_cache: RegexCache = RegexCache::new();
let probe_h: RegexHandle = re_cache.get_or_compile(b"[,;]+", Encoding::Utf8, false, false)?;
let backend_live: bool = matches!(re_cache.find_from(probe_h, b"a,b", 0, 0), Some(_));
assert!(backend_live);
let got1: bool = r.next_record(&mut rec, &mut pool, b"a.*z|b", FsSnap::DefaultSpace, &mut re_cache, Encoding::Utf8)?;
assert!(got1);
// Must have buffered all chunks through EOF before committing any match!
assert!(r.eof);
assert!(re_cache.entries.len() >= 2);
assert_eq!(rec.borrow_hi, rec.borrow_lo);
assert!(!r.next_record(&mut rec, &mut pool, b"a.*z|b", FsSnap::DefaultSpace, &mut re_cache, Encoding::Utf8)?);
let r2: InputReader = InputReader::from_mem(7, rt_bytes(b"a,b;c,,d"));
let mut r2_scope = Scoped::new(r2, InputReader::close);
let r2 = &mut *r2_scope;
let mut parts: Vec<Bytes> = Vec::new();
while r2.next_record(&mut rec, &mut pool, b"[,;]+", FsSnap::DefaultSpace, &mut re_cache, Encoding::Utf8)? {
parts.push(rt_rec_bytes(&rec, &*r2.buf));
}
assert_eq!(parts.len() as u64, 4);
assert!(&parts[0] == b"a");
assert!(&parts[1] == b"b");
assert!(&parts[2] == b"c");
assert!(&parts[3] == b"d");
rec.reset(&mut pool);
rt_assert_balanced(&pool)?;
}
// 2. Exact leftmost-longest regex RS framing through `scan_regex_rs_cached` and `RegexCache`.
{
let _layer_36 = rt::sys::fs::Empty::provide();
let _layer_37 = RecChunkTapeMem::provide();
let _layer_38 = RecChunkStdio::provide();
let _layer_39 = rt::sys::process::Test::provide();

let mut re_cache = RegexCache::new();
// "[,;]+" on "a,b;c,,d" and trailing ";;".
let r1: InputReader = InputReader::from_mem(8, rt_bytes(b"a,b;c,,d;;"));
let mut r1_scope = Scoped::new(r1, InputReader::close);
let r1 = &mut *r1_scope;
let mut p1: Vec<Bytes> = Vec::new();
loop {
match scan_regex_rs_cached(r1, b"[,;]+", &mut re_cache, Encoding::Utf8, RsRegexMode::Default, MAX_REGEX_RS_BYTES)? {
Some((lo, hi)) => p1.push(rt_bytes(&r1.buf[lo as usize..hi as usize])),
None => break,
}
}
assert_eq!(p1.len() as u64, 4);
assert!(&p1[0] == b"a");
assert!(&p1[1] == b"b");
assert!(&p1[2] == b"c");
assert!(&p1[3] == b"d");
// "a.*z|b" across chunked "abx" + "z": must NOT prematurely match "b"!
rec_chunk_tape::push_chunk(b"abx");
rec_chunk_tape::push_chunk(b"z");
let r2: InputReader = InputReader::from_stdin(9);
let mut r2_scope = Scoped::new(r2, InputReader::close);
let r2 = &mut *r2_scope;
let mut p2: Vec<Bytes> = Vec::new();
loop {
match scan_regex_rs_cached(r2, b"a.*z|b", &mut re_cache, Encoding::Utf8, RsRegexMode::Default, MAX_REGEX_RS_BYTES)? {
Some((lo, hi)) => p2.push(rt_bytes(&r2.buf[lo as usize..hi as usize])),
None => break,
}
}
assert!(p2.len() == 1 && p2[0].is_empty());
// "xabxz" -> ["x"]; "xabxy" -> ["xa", "xy"].
let r3: InputReader = InputReader::from_mem(10, rt_bytes(b"xabxz"));
let mut r3_scope = Scoped::new(r3, InputReader::close);
let r3 = &mut *r3_scope;
let p3 = scan_regex_rs_cached(r3, b"a.*z|b", &mut re_cache, Encoding::Utf8, RsRegexMode::Default, MAX_REGEX_RS_BYTES)?;
assert!(matches!(p3, Some((0, 1))));
assert!(matches!(scan_regex_rs_cached(r3, b"a.*z|b", &mut re_cache, Encoding::Utf8, RsRegexMode::Default, MAX_REGEX_RS_BYTES)?, None));
// Anchor "^a" matches only at byte 0, not at pos >= 1.
let r4: InputReader = InputReader::from_mem(11, rt_bytes(b"aabaa"));
let mut r4_scope = Scoped::new(r4, InputReader::close);
let r4 = &mut *r4_scope;
let a1 = scan_regex_rs_cached(r4, b"^a", &mut re_cache, Encoding::Utf8, RsRegexMode::Default, MAX_REGEX_RS_BYTES)?;
assert!(matches!(a1, Some((0, 0))));
let a2 = scan_regex_rs_cached(r4, b"^a", &mut re_cache, Encoding::Utf8, RsRegexMode::Default, MAX_REGEX_RS_BYTES)?;
assert!(matches!(a2, Some((1, 5))));
// Nullable "a*" on "aba" skips zero-length match at 'b' -> ["", "b"].
let r5: InputReader = InputReader::from_mem(12, rt_bytes(b"aba"));
let mut r5_scope = Scoped::new(r5, InputReader::close);
let r5 = &mut *r5_scope;
let mut pn: Vec<Bytes> = Vec::new();
loop {
match scan_regex_rs_cached(r5, b"a*", &mut re_cache, Encoding::Utf8, RsRegexMode::Default, MAX_REGEX_RS_BYTES)? {
Some((lo, hi)) => pn.push(rt_bytes(&r5.buf[lo as usize..hi as usize])),
None => break,
}
}
assert!(pn.len() == 2 && pn[0].is_empty() && &pn[1] == b"b");
}
// 3. Bounded regex RS cap: exact limit passes, limit + 1 fails and preserves `rec`.
{
let _layer_41 = rt::sys::fs::Empty::provide();
let _layer_42 = RecChunkTapeMem::provide();
let _layer_43 = RecChunkStdio::provide();
let _layer_44 = rt::sys::process::Test::provide();

let mut rec: RecordState = RecordState::new();
rec.owned_rec = std::rc::Rc::new(rt_bytes(b"keep-me"));
let mut pool: StrPool = StrPool::new();
let mut re_cache: RegexCache = RegexCache::new();
let r_ok: InputReader = InputReader::from_mem(13, rt_bytes(b"0123456789abcdef"));
let mut r_ok_scope = Scoped::new(r_ok, InputReader::close);
let r_ok = &mut *r_ok_scope;
assert!(next_record_with_opts(r_ok, &mut rec, &mut pool, b"[,;]+", FsSnap::DefaultSpace, &mut re_cache, Encoding::Utf8, RsRegexMode::Default, false, 16)?);
rec.detach_rec0(&*r_ok.buf);
rec_chunk_tape::push_chunk(b"0123456789");
rec_chunk_tape::push_chunk(b"abcdef!");
let r_big: InputReader = InputReader::from_stdin(14);
let mut r_big_scope = Scoped::new(r_big, InputReader::close);
let r_big = &mut *r_big_scope;
let failed: bool = match 'try_40: {
let _ = match next_record_with_opts(r_big, &mut rec, &mut pool, b"[,;]+", FsSnap::DefaultSpace, &mut re_cache, Encoding::Utf8, RsRegexMode::Default, false, 16) { Ok(v) => v, Err(e) => break 'try_40 Err(e) };
Ok(false)
} { Ok(v) => v, Err(rt::OneOf2::B(RuntimeError { .. })) => true, Err(e) => return Err(e.into()), };
assert!(failed);
assert!(&*rec.owned_rec == b"0123456789abcdef");
rec.reset(&mut pool);
rt_assert_balanced(&pool)?;
Ok(())
}
});
}

#[test]
fn fs_modes_defaultspace_simd_singlebyte_trailing_sep_paragraphbyte_emptychars_utf_8_lazy_split() {
rt::testing::check(|| {
{
let _layer_51 = rt::sys::fs::Empty::provide();
let _layer_52 = rt::sys::stdio::Null::provide();
let _layer_53 = rt::sys::process::Test::provide();

let mut pool: StrPool = StrPool::new();
let mut re_cache: RegexCache = RegexCache::new();
let mut rec: RecordState = RecordState::new();
// Lazy split on DefaultSpace: only splits up to requested field!
let r1: InputReader = InputReader::from_mem(20, rt_bytes(b"  one\ttwo\nthree   four five  |"));
let mut r1_scope = Scoped::new(r1, InputReader::close);
let r1 = &mut *r1_scope;
assert!(r1.next_record(&mut rec, &mut pool, b"|", FsSnap::DefaultSpace, &mut re_cache, Encoding::Utf8)?);
rec.ensure_field(0, &*r1.buf, &mut re_cache, Encoding::Utf8);
assert!(rec.fields.is_empty() && !rec.split_done);
rec.ensure_field(2, &*r1.buf, &mut re_cache, Encoding::Utf8);
assert!(rec.fields.len() == 2 && !rec.split_done);
assert!(rt_field_eq(&rec, &*r1.buf, 0, b"one"));
assert!(rt_field_eq(&rec, &*r1.buf, 1, b"two"));
rec.ensure_field(2, &*r1.buf, &mut re_cache, Encoding::Utf8);
assert!(rec.fields.len() == 2 && !rec.split_done);
rec.ensure_field(5, &*r1.buf, &mut re_cache, Encoding::Utf8);
assert!(rec.fields.len() == 5 && !rec.split_done);
assert!(rt_field_eq(&rec, &*r1.buf, 2, b"three"));
assert!(rt_field_eq(&rec, &*r1.buf, 3, b"four"));
assert!(rt_field_eq(&rec, &*r1.buf, 4, b"five"));
rec.ensure_field(6, &*r1.buf, &mut re_cache, Encoding::Utf8);
assert!(rec.fields.len() == 5 && rec.split_done);
// All-whitespace DefaultSpace record -> 0 fields.
let r_ws: InputReader = InputReader::from_mem(19, rt_bytes(b"   \t\n  |"));
let mut r_ws_scope = Scoped::new(r_ws, InputReader::close);
let r_ws = &mut *r_ws_scope;
assert!(r_ws.next_record(&mut rec, &mut pool, b"|", FsSnap::DefaultSpace, &mut re_cache, Encoding::Utf8)?);
rec.ensure_field(u32::MAX, &*r_ws.buf, &mut re_cache, Encoding::Utf8);
assert!(rec.fields.is_empty() && rec.split_done);
// Long (> 192 B) DefaultSpace record exercising mask64_3, all-ws 64B chunk, cross-boundary token, pause/resume.
let mut big: Bytes = Bytes::new();
for _ in 0u64..70 {
rt::push_byte(&mut big, b' ');
}
rt::push_bytes(&mut big, "tok1".as_bytes());
for _ in 0u64..50 {
rt::push_byte(&mut big, b'\t');
}
// Cross byte 128 boundary.
rt::push_bytes(&mut big, "crossboundarytoken".as_bytes());
rt::push_byte(&mut big, b' ');
rt::push_bytes(&mut big, "tok3".as_bytes());
for _ in 0u64..70 {
rt::push_byte(&mut big, b' ');
}
let r_big: InputReader = InputReader::from_mem(21, big);
let mut r_big_scope = Scoped::new(r_big, InputReader::close);
let r_big = &mut *r_big_scope;
assert!(r_big.next_record(&mut rec, &mut pool, b"\n", FsSnap::DefaultSpace, &mut re_cache, Encoding::Utf8)?);
rec.ensure_field(1, &*r_big.buf, &mut re_cache, Encoding::Utf8);
assert!(rec.fields.len() == 1 && !rec.split_done);
assert!(rt_field_eq(&rec, &*r_big.buf, 0, b"tok1"));
rec.ensure_field(u32::MAX, &*r_big.buf, &mut re_cache, Encoding::Utf8);
assert!(rec.fields.len() == 3 && rec.split_done);
assert!(rt_field_eq(&rec, &*r_big.buf, 1, b"crossboundarytoken"));
assert!(rt_field_eq(&rec, &*r_big.buf, 2, b"tok3"));
// SingleByte trailing separator with lazy pause right at `n` (incl. 64-byte SIMD boundary).
let r_sb: InputReader = InputReader::from_mem(22, rt_bytes(b"a,b,"));
let mut r_sb_scope = Scoped::new(r_sb, InputReader::close);
let r_sb = &mut *r_sb_scope;
assert!(r_sb.next_record(&mut rec, &mut pool, b"\n", FsSnap::SingleByte(b','), &mut re_cache, Encoding::Utf8)?);
rec.ensure_field(2, &*r_sb.buf, &mut re_cache, Encoding::Utf8);
assert!(rec.fields.len() == 2 && !rec.split_done);
rec.ensure_field(3, &*r_sb.buf, &mut re_cache, Encoding::Utf8);
assert!(rec.fields.len() == 3 && rec.split_done);
assert_eq!(rt_field_len(&rec, &*r_sb.buf, 2), 0);
let mut sb64: Bytes = Bytes::new();
for _ in 0u64..63 {
rt::push_byte(&mut sb64, b'a');
}
rt::push_byte(&mut sb64, b',');
let r_sb64: InputReader = InputReader::from_mem(23, sb64);
let mut r_sb64_scope = Scoped::new(r_sb64, InputReader::close);
let r_sb64 = &mut *r_sb64_scope;
assert!(r_sb64.next_record(&mut rec, &mut pool, b"\n", FsSnap::SingleByte(b','), &mut re_cache, Encoding::Utf8)?);
rec.ensure_field(1, &*r_sb64.buf, &mut re_cache, Encoding::Utf8);
assert!(rec.fields.len() == 1 && !rec.split_done);
rec.ensure_field(2, &*r_sb64.buf, &mut re_cache, Encoding::Utf8);
assert!(rec.fields.len() == 2 && rec.split_done);
assert_eq!(rt_field_len(&rec, &*r_sb64.buf, 0), 63);
assert_eq!(rt_field_len(&rec, &*r_sb64.buf, 1), 0);
// Long SingleByte (> 150 B) with no separator -> 1 field.
let mut sb_long: Bytes = Bytes::new();
for _ in 0u64..150 {
rt::push_byte(&mut sb_long, b'z');
}
let r_sbl: InputReader = InputReader::from_mem(24, sb_long);
let mut r_sbl_scope = Scoped::new(r_sbl, InputReader::close);
let r_sbl = &mut *r_sbl_scope;
assert!(r_sbl.next_record(&mut rec, &mut pool, b"\n", FsSnap::SingleByte(b','), &mut re_cache, Encoding::Utf8)?);
rec.ensure_field(u32::MAX, &*r_sbl.buf, &mut re_cache, Encoding::Utf8);
assert!(rec.fields.len() == 1 && rt_field_len(&rec, &*r_sbl.buf, 0) == 150);
// Lone comma -> 2 empty fields; empty record -> 0 fields.
let r_c: InputReader = InputReader::from_mem(25, rt_bytes(b","));
let mut r_c_scope = Scoped::new(r_c, InputReader::close);
let r_c = &mut *r_c_scope;
assert!(r_c.next_record(&mut rec, &mut pool, b"\n", FsSnap::SingleByte(b','), &mut re_cache, Encoding::Utf8)?);
rec.ensure_field(u32::MAX, &*r_c.buf, &mut re_cache, Encoding::Utf8);
assert_eq!(rec.fields.len() as u64, 2);
let r_e: InputReader = InputReader::from_mem(26, rt_bytes(b"\n"));
let mut r_e_scope = Scoped::new(r_e, InputReader::close);
let r_e = &mut *r_e_scope;
assert!(r_e.next_record(&mut rec, &mut pool, b"\n", FsSnap::SingleByte(b','), &mut re_cache, Encoding::Utf8)?);
assert!(rec.split_done && rec.fields.is_empty());
// ParagraphByte (> 70 B) with both sep and \n and trailing \n.
let mut pb: Bytes = Bytes::new();
for _ in 0u64..66 {
rt::push_byte(&mut pb, b'k');
}
rt::push_bytes(&mut pb, ",m\nn\n".as_bytes());
rec.reset(&mut pool);
rec.owned_rec = std::rc::Rc::new(pb);
rec.is_owned = true;
rec.saved_fs = FsSnap::ParagraphByte(b',');
rec.split_done = false;
rec.ensure_field(3, b"", &mut re_cache, Encoding::Utf8);
assert!(rec.fields.len() == 3 && !rec.split_done);
rec.ensure_field(4, b"", &mut re_cache, Encoding::Utf8);
assert!(rec.fields.len() == 4 && rec.split_done);
assert_eq!(rec.owned_rec.len() as u64, 71);
assert!(rt_field_eq(&rec, b"", 1, b"m"));
assert!(rt_field_eq(&rec, b"", 2, b"n"));
assert_eq!(rt_field_len(&rec, b"", 3), 0);
// FS = "" on UTF-8 "café" (+ malformed 0xff) and Single encoding.
let cafe: Bytes = rt_bytes(&[b'c', b'a', b'f', 0xc3, 0xa9]);
let r_u8: InputReader = InputReader::from_mem(27, rt_bytes(&cafe));
let mut r_u8_scope = Scoped::new(r_u8, InputReader::close);
let r_u8 = &mut *r_u8_scope;
assert!(r_u8.next_record(&mut rec, &mut pool, b"\n", FsSnap::EmptyChars, &mut re_cache, Encoding::Utf8)?);
rec.ensure_field(2, &*r_u8.buf, &mut re_cache, Encoding::Utf8);
assert!(rec.fields.len() == 2 && !rec.split_done);
rec.ensure_field(u32::MAX, &*r_u8.buf, &mut re_cache, Encoding::Utf8);
assert!(rec.fields.len() == 4 && rec.split_done);
assert!(rt_field_eq(&rec, &*r_u8.buf, 0, b"c"));
assert!(rt_field_eq(&rec, &*r_u8.buf, 1, b"a"));
assert!(rt_field_eq(&rec, &*r_u8.buf, 2, b"f"));
assert!(rt_field_eq(&rec, &*r_u8.buf, 3, &[0xc3, 0xa9]));
let r_s1: InputReader = InputReader::from_mem(28, cafe);
let mut r_s1_scope = Scoped::new(r_s1, InputReader::close);
let r_s1 = &mut *r_s1_scope;
assert!(r_s1.next_record(&mut rec, &mut pool, b"\n", FsSnap::EmptyChars, &mut re_cache, Encoding::Single)?);
rec.ensure_field(u32::MAX, &*r_s1.buf, &mut re_cache, Encoding::Single);
assert_eq!(rec.fields.len() as u64, 5);
let bad_u8: Bytes = rt_bytes(&[b'a', 0xff, 0xc3, 0xa9]);
let r_bu: InputReader = InputReader::from_mem(29, bad_u8);
let mut r_bu_scope = Scoped::new(r_bu, InputReader::close);
let r_bu = &mut *r_bu_scope;
assert!(r_bu.next_record(&mut rec, &mut pool, b"\n", FsSnap::EmptyChars, &mut re_cache, Encoding::Utf8)?);
rec.ensure_field(u32::MAX, &*r_bu.buf, &mut re_cache, Encoding::Utf8);
assert_eq!(rec.fields.len() as u64, 3);
assert!(rt_field_eq(&rec, &*r_bu.buf, 1, &[0xff]));
// Regex FS & ParagraphRegex & single-char multi-byte UTF-8 FS via real `pkg/regex` matcher.
let m_fs: heme_regex::Matcher = rt_compile_longest("[,;]+")?;
let mut fields: Vec<FieldRef> = Vec::new();
let mut cur: u64 = 0;
let mut done: bool = false;
split_regex_with(b"a,,b;c;", false, Encoding::Utf8, 2, &mut fields, &mut cur, &mut done, |hay, from| match m_fs.find_bytes_at(hay, from) {
Some(sp) => Some(MatchSpan { lo: sp.lo, hi: sp.hi }),
None => None,
});
assert!(fields.len() == 2 && !done);
split_regex_with(b"a,,b;c;", false, Encoding::Utf8, 3, &mut fields, &mut cur, &mut done, |hay, from| match m_fs.find_bytes_at(hay, from) {
Some(sp) => Some(MatchSpan { lo: sp.lo, hi: sp.hi }),
None => None,
});
assert!(fields.len() == 3 && !done);
split_regex_with(b"a,,b;c;", false, Encoding::Utf8, 10, &mut fields, &mut cur, &mut done, |hay, from| match m_fs.find_bytes_at(hay, from) {
Some(sp) => Some(MatchSpan { lo: sp.lo, hi: sp.hi }),
None => None,
});
assert!(fields.len() == 4 && done);
assert!(fields[0] == FieldRef::span(0, 1));
assert!(fields[1] == FieldRef::span(3, 4));
assert!(fields[2] == FieldRef::span(5, 6));
assert!(fields[3] == FieldRef::span(7, 7));
// ParagraphRegex splits on both `[,;]+` and `\n`, and resolves tie-break `[\n,]+` > `\n`.
let mut pfields: Vec<FieldRef> = Vec::new();
let mut pcur: u64 = 0;
let mut pdone: bool = false;
let m_nlc: heme_regex::Matcher = rt_compile_longest("[\\n,]+")?;
split_regex_with(b"a\n,b\nc", true, Encoding::Utf8, 10, &mut pfields, &mut pcur, &mut pdone, |hay, from| match m_nlc.find_bytes_at(hay, from) {
Some(sp) => Some(MatchSpan { lo: sp.lo, hi: sp.hi }),
None => None,
});
assert!(pfields.len() == 3 && pdone);
assert!(pfields[0] == FieldRef::span(0, 1));
assert!(pfields[1] == FieldRef::span(3, 4));
assert!(pfields[2] == FieldRef::span(5, 6));
// Single-char multi-byte UTF-8 FS "é" on "aébéc".
let e_bytes: Bytes = rt_bytes(&[0xc3, 0xa9]);
let e_str: Str = bytes_to_str(&e_bytes)?;
let m_utf: heme_regex::Matcher = rt_compile_longest(&e_str)?;
let utf_hay: Bytes = rt_bytes(&[b'a', 0xc3, 0xa9, b'b', 0xc3, 0xa9, b'c']);
let mut ufields: Vec<FieldRef> = Vec::new();
let mut ucur: u64 = 0;
let mut udone: bool = false;
split_regex_with(&utf_hay, false, Encoding::Utf8, 10, &mut ufields, &mut ucur, &mut udone, |hay, from| match m_utf.find_bytes_at(hay, from) {
Some(sp) => Some(MatchSpan { lo: sp.lo, hi: sp.hi }),
None => None,
});
assert!(ufields.len() == 3 && udone);
assert!(ufields[0] == FieldRef::span(0, 1));
assert!(ufields[1] == FieldRef::span(3, 4));
assert!(ufields[2] == FieldRef::span(6, 7));
rec.reset(&mut pool);
rt_assert_balanced(&pool)?;
Ok(())
}
});
}

#[test]
fn detach_rec0_ensure_rec0_rebuild_savefs_reset_source_and_i_o_errors() {
rt::testing::check(|| {
{
let _layer_59 = rt::sys::fs::Empty::provide();
let _layer_60 = RecChunkTapeMem::provide();
let _layer_61 = RecChunkStdio::provide();
let _layer_62 = rt::sys::process::Test::provide();

let mut pool: StrPool = StrPool::new();
let mut re_cache: RegexCache = RegexCache::new();
let mut rec: RecordState = RecordState::new();
let consts: Bytes = rt_bytes(b"");
let spans: Vec<ByteSpan> = vec![ByteSpan { off: 0, len: 0 }];
// Borrowed record at borrow_lo > 0: detach_rec0 preserves 0-based spans after buffer clear.
let r: InputReader = InputReader::from_mem(30, rt_bytes(b"first\n10 20 30 40\n"));
let mut r_scope = Scoped::new(r, InputReader::close);
let r = &mut *r_scope;
assert!(r.next_record(&mut rec, &mut pool, b"\n", FsSnap::DefaultSpace, &mut re_cache, Encoding::Utf8)?);
let mut cur_fs: FsSnap = FsSnap::SingleByte(b' ');
assert!(r.next_record(&mut rec, &mut pool, b"\n", cur_fs, &mut re_cache, Encoding::Utf8)?);
cur_fs = FsSnap::SingleByte(b',');
assert!(rec.saved_fs == FsSnap::SingleByte(b' '));
assert!(!rec.is_owned && rec.borrow_lo == 6 && rec.borrow_hi == 17);
rec.ensure_field(2, &*r.buf, &mut re_cache, Encoding::Utf8);
assert!(rec.fields.len() == 2 && !rec.split_done);
rec.detach_rec0(&*r.buf);
assert!(rec.is_owned && rec.borrow_lo == 0 && rec.borrow_hi == 0);
rt::own_mut(&mut r.buf).clear();
// Existing spans still valid & lazy split resumes cleanly on owned_rec.
assert!(rt_field_eq(&rec, b"", 0, b"10"));
assert!(rt_field_eq(&rec, b"", 1, b"20"));
// Modify $2 = 99 (Int) while tail ($3, $4) is still unsplit; ensure_rec0 finishes splitting & rebuilds.
rec.mod_fields.push(Val::int(99));
rec.mod_count = 1;
rec.fields[1] = FieldRef::modified(0);
rec.rec0_dirty = true;
assert!(rec.rec0_strnum);
rec.ensure_rec0(&pool, &consts, &spans, b"", b"|", b"%.6g", Encoding::Utf8);
assert!(!rec.rec0_dirty && !rec.rec0_strnum && rec.split_done && rec.is_owned);
assert!(&*rec.owned_rec == b"10|99|30|40");
assert!(rec.fields[0] == FieldRef::span(0, 2));
assert!(rec.fields[1] == FieldRef::modified(0));
assert!(rec.fields[2] == FieldRef::span(6, 8));
assert!(rec.fields[3] == FieldRef::span(9, 11));
// Second rebuild with modified string field and NF = 0.
let s_id: StrId = pool.alloc_bytes(b"hello")?;
rec.mod_fields.push(Val::str_val(s_id));
rec.mod_count = 2;
rec.fields[0] = FieldRef::modified(1);
rec.rec0_dirty = true;
rec.ensure_rec0(&pool, &consts, &spans, b"", b"::", b"%.6g", Encoding::Utf8);
assert!(&*rec.owned_rec == b"hello::99::30::40");
assert!(rt_field_eq(&rec, b"", 2, b"30"));
rec.fields.clear();
rec.rec0_dirty = true;
rec.ensure_rec0(&pool, &consts, &spans, b"", b",", b"%.6g", Encoding::Utf8);
assert!(rec.owned_rec.is_empty() && !rec.rec0_strnum);
// Closed reader returns false and preserves rec.
rec.owned_rec = std::rc::Rc::new(rt_bytes(b"stay"));
let rc: InputReader = InputReader::closed(31);
let mut rc_scope = Scoped::new(rc, InputReader::close);
let rc = &mut *rc_scope;
assert!(!rc.next_record(&mut rec, &mut pool, b"\n", FsSnap::DefaultSpace, &mut re_cache, Encoding::Utf8)?);
assert!(&*rec.owned_rec == b"stay");
// reset_source increments buf_gen and Closed returns false preserving rec.
let prev_gen: u64 = r.buf_gen;
r.reset_source(ReaderSource::Closed);
assert_eq!(r.buf_gen, prev_gen + 1);
assert!(!r.next_record(&mut rec, &mut pool, b"\n", FsSnap::DefaultSpace, &mut re_cache, Encoding::Utf8)?);
assert!(&*rec.owned_rec == b"stay");
// Stdio I/O error fails RuntimeError and preserves rec.
rec_chunk_tape::fail_on_read(0);
r.reset_source(ReaderSource::Stdin);
let io_err: bool = match 'try_54: {
let _ = match r.next_record(&mut rec, &mut pool, b"\n", FsSnap::DefaultSpace, &mut re_cache, Encoding::Utf8) { Ok(v) => v, Err(e) => break 'try_54 Err(e) };
Ok(false)
} { Ok(v) => v, Err(RuntimeError { .. }) => true, };
assert!(io_err);
assert!(&*rec.owned_rec == b"stay");
// Redirected getline returns -1 on mid-stream IoError in both RS modes while preserving rec,
// and still propagates non-I/O RuntimeError (such as an invalid regex RS).
for &mode in [RsRegexMode::Default, RsRegexMode::Posix].iter() {
let base_reads = rec_chunk_tape::reads();
rec_chunk_tape::push_chunk(b"first\n");
rec_chunk_tape::fail_on_read(base_reads + 1);
r.reset_source(ReaderSource::Stdin);
assert_eq!(read_getline_stream(r, &mut rec, &mut pool, b"\n", FsSnap::DefaultSpace, &mut re_cache, Encoding::Utf8, mode)?, 1);
rec.detach_rec0(&*r.buf);
assert!(&*rec.owned_rec == b"first");
assert_eq!(read_getline_stream(r, &mut rec, &mut pool, b"\n", FsSnap::DefaultSpace, &mut re_cache, Encoding::Utf8, mode)?, -1);
assert!(&*rec.owned_rec == b"first");
let bad_rs = match 'try_56: {
let _ = match read_getline_stream(r, &mut rec, &mut pool, b"[unclosed", FsSnap::DefaultSpace, &mut re_cache, Encoding::Utf8, mode) { Ok(v) => v, Err(e) => break 'try_56 Err(e) };
Ok(false)
} { Ok(v) => v, Err(RuntimeError { .. }) => true, };
assert!(bad_rs);
assert!(&*rec.owned_rec == b"first");
// next_record_with_defaults surfaces the raw std.sys.IoError (not a formatted RuntimeError).
let want_io = rt::sys::io_of(libc::EIO, "<stdin>");
rec_chunk_tape::fail_on_read(rec_chunk_tape::reads());
r.reset_source(ReaderSource::Stdin);
let typed_io = match 'try_57: {
let _ = match next_record_with_defaults(r, &mut rec, &mut pool, b"\n", FsSnap::DefaultSpace, &mut re_cache, Encoding::Utf8, mode) { Ok(v) => v, Err(e) => break 'try_57 Err(e) };
Ok(false)
} { Ok(v) => v, Err(rt::OneOf2::A(IoError { kind, path })) => kind == want_io.kind && path == "<stdin>", Err(e) => return Err(e.into()), };
assert!(typed_io);
assert!(&*rec.owned_rec == b"first");
}
// next_record_in_mode (.Posix) still formats IoError into RuntimeError.
rec_chunk_tape::fail_on_read(rec_chunk_tape::reads());
r.reset_source(ReaderSource::Stdin);
let posix_io = match 'try_58: {
let _ = match next_record_in_mode(r, &mut rec, &mut pool, b"\n", FsSnap::DefaultSpace, &mut re_cache, Encoding::Utf8, RsRegexMode::Posix) { Ok(v) => v, Err(e) => break 'try_58 Err(e) };
Ok(false)
} { Ok(v) => v, Err(RuntimeError { msg, .. }) => msg.starts_with("error reading input: "), };
assert!(posix_io);
assert!(&*rec.owned_rec == b"first");
rec.reset(&mut pool);
rt_assert_balanced(&pool)?;
Ok(())
}
});
}

#[test]
fn pin_slot_preserves_str_vs_strnum_offsets_rec_gen_check_and_balanced_strpool() {
rt::testing::check(|| {
{
let _layer_64 = rt::sys::fs::Empty::provide();
let _layer_65 = rt::sys::stdio::Null::provide();
let _layer_66 = rt::sys::process::Test::provide();

let mut pool: StrPool = StrPool::new();
let mut re_cache: RegexCache = RegexCache::new();
let mut rec: RecordState = RecordState::new();
let consts: Bytes = rt_bytes(b"");
let spans: Vec<ByteSpan> = vec![ByteSpan { off: 0, len: 0 }];
let r: InputReader = InputReader::from_mem(40, rt_bytes(b"00\n10 abc\n"));
let mut r_scope = Scoped::new(r, InputReader::close);
let r = &mut *r_scope;
assert!(r.next_record(&mut rec, &mut pool, b"\n", FsSnap::DefaultSpace, &mut re_cache, Encoding::Utf8)?);
let g1: u64 = rec.gen_;
// Non-RecSpan returns false untouched.
let mut v_int: Val = Val::int(7);
assert!(!pin_slot(&mut pool, &mut rec, &*r.buf, &consts, &spans, b" ", b"%.6g", Encoding::Utf8, &mut v_int)?);
assert!(v_int.is_int() && v_int.as_i64() == 7);
// Fresh input "00" -> Strnum(0.0) preserving exact spelling "00".
let mut s0: Val = Val::rec_span(0, g1);
assert!(pin_slot(&mut pool, &mut rec, &*r.buf, &consts, &spans, b" ", b"%.6g", Encoding::Utf8, &mut s0)?);
assert!(s0.is_strnum() && s0.as_f64() == 0.0);
assert!(pool.dyn_slice(s0.str_id()) == b"00");
// Explicit string assignment "00" (rec0_strnum = false) -> Str, NOT Strnum; $1 is Strnum.
rec.rec0_strnum = false;
let mut s0_str: Val = Val::rec_span(0, g1);
assert!(pin_slot(&mut pool, &mut rec, &*r.buf, &consts, &spans, b" ", b"%.6g", Encoding::Utf8, &mut s0_str)?);
assert!(s0_str.is_str() && pool.dyn_slice(s0_str.str_id()) == b"00");
rec.ensure_field(1, &*r.buf, &mut re_cache, Encoding::Utf8);
let mut s1_sn: Val = Val::rec_span(1, g1);
assert!(pin_slot(&mut pool, &mut rec, &*r.buf, &consts, &spans, b" ", b"%.6g", Encoding::Utf8, &mut s1_sn)?);
assert!(s1_sn.is_strnum() && s1_sn.as_f64() == 0.0);
// Advance to 2nd record at borrow_lo > 0 ("10 abc"): stale g1 must fail!
assert!(r.next_record(&mut rec, &mut pool, b"\n", FsSnap::DefaultSpace, &mut re_cache, Encoding::Utf8)?);
let g2: u64 = rec.gen_;
assert!(g2 != g1);
let mut stale: Val = Val::rec_span(0, g1);
let stale_failed: bool = match 'try_63: {
let _ = match pin_slot(&mut pool, &mut rec, &*r.buf, &consts, &spans, b" ", b"%.6g", Encoding::Utf8, &mut stale) { Ok(v) => v, Err(e) => break 'try_63 Err(e) };
Ok(false)
} { Ok(v) => v, Err(RuntimeError { .. }) => true, };
assert!(stale_failed);
// Borrowed $1 ("10") and $2 ("abc") at borrow_lo == 3.
rec.ensure_field(2, &*r.buf, &mut re_cache, Encoding::Utf8);
let mut f1: Val = Val::rec_span(1, g2);
let mut f2: Val = Val::rec_span(2, g2);
let mut f9: Val = Val::rec_span(9, g2);
assert!(pin_slot(&mut pool, &mut rec, &*r.buf, &consts, &spans, b" ", b"%.6g", Encoding::Utf8, &mut f1)?);
assert!(pin_slot(&mut pool, &mut rec, &*r.buf, &consts, &spans, b" ", b"%.6g", Encoding::Utf8, &mut f2)?);
assert!(pin_slot(&mut pool, &mut rec, &*r.buf, &consts, &spans, b" ", b"%.6g", Encoding::Utf8, &mut f9)?);
assert!(f1.is_strnum() && f1.as_f64() == 10.0 && pool.dyn_slice(f1.str_id()) == b"10");
assert!(f2.is_str() && pool.dyn_slice(f2.str_id()) == b"abc");
assert!(f9.is_str() && f9.str_id() == STR_EMPTY);
// Modified dynamic string field retains refcount cleanly; dirty $0 rebuild yields Str.
let mod_id: StrId = pool.alloc_bytes(b"mod")?;
rec.mod_fields.push(Val::str_val(mod_id));
rec.mod_count = 1;
rec.fields[1] = FieldRef::modified(0);
rec.rec0_dirty = true;
let mut fm: Val = Val::rec_span(2, g2);
assert!(pin_slot(&mut pool, &mut rec, &*r.buf, &consts, &spans, b" ", b"%.6g", Encoding::Utf8, &mut fm)?);
assert_eq!(pool.refs[mod_id.index() as usize], 2);
assert!(fm.is_str() && pool.dyn_slice(fm.str_id()) == b"mod");
let mut d0: Val = Val::rec_span(0, g2);
assert!(pin_slot(&mut pool, &mut rec, &*r.buf, &consts, &spans, b" ", b"%.6g", Encoding::Utf8, &mut d0)?);
assert!(!rec.rec0_dirty && !rec.rec0_strnum);
assert!(d0.is_str() && pool.dyn_slice(d0.str_id()) == b"10 mod");
// Drop every slot and reset record -> StrPool strictly balanced with zero immortals.
drop_slot(&mut pool, &mut s0);
drop_slot(&mut pool, &mut s0_str);
drop_slot(&mut pool, &mut s1_sn);
drop_slot(&mut pool, &mut f1);
drop_slot(&mut pool, &mut f2);
drop_slot(&mut pool, &mut f9);
drop_slot(&mut pool, &mut fm);
drop_slot(&mut pool, &mut d0);
rec.reset(&mut pool);
rt_assert_balanced(&pool)?;
Ok(())
}
});
}

#[test]
fn file_fd_source_chunked_crlf_sentinel_anchor_after_compaction_nullable_regex_and_ensure_rec0_variants() {
rt::testing::check(|| {
// 1. ReaderSource.File { fd } backed by MemFs (zero raw-fd conversions).
{
let _layer_68 = rt::sys::MemFs::provide();
let _layer_69 = rt::sys::stdio::Null::provide();
let _layer_70 = rt::sys::process::Test::provide();

rt::sys::write_text("/sample.txt", "row1\nrow2\nrow3")?;
let fd: Fd = rt::sys::fs::open("/sample.txt", OpenHow::Read)?;
let r: InputReader = InputReader::closed(50);
let mut r_scope = Scoped::new(r, InputReader::close);
let r = &mut *r_scope;
r.reset_source(ReaderSource::File(fd));
let mut rec: RecordState = RecordState::new();
let mut pool: StrPool = StrPool::new();
let mut re_cache: RegexCache = RegexCache::new();
let mut rows: Vec<Bytes> = Vec::new();
while r.next_record(&mut rec, &mut pool, b"\n", FsSnap::DefaultSpace, &mut re_cache, Encoding::Utf8)? {
rows.push(rt_rec_bytes(&rec, &*r.buf));
}
assert_eq!(rows.len() as u64, 3);
assert!(&rows[0] == b"row1");
assert!(&rows[1] == b"row2");
assert!(&rows[2] == b"row3");
// Re-reading after EOF preserves previous rec once detached.
rec.detach_rec0(&*r.buf);
assert!(!r.next_record(&mut rec, &mut pool, b"\n", FsSnap::DefaultSpace, &mut re_cache, Encoding::Utf8)?);
assert!(&*rec.owned_rec == b"row3");
rec.reset(&mut pool);
rt_assert_balanced(&pool)?;
}
// 2. Chunked CRLF single-byte RS split right between `\r` and `\n`.
let ch_cr: Vec<Bytes> = rt_collect_chunked(b"a\r\nb\r\nc", 2, b"\n", true)?;
assert_eq!(ch_cr.len() as u64, 3);
assert!(&ch_cr[0] == b"a");
assert!(&ch_cr[1] == b"b");
assert!(&ch_cr[2] == b"c");
// 3. Compaction retains 1 sentinel byte so `^a` does not match after consuming > 40 KiB.
let m_astar: heme_regex::Matcher = rt_compile_longest("a*")?;
{
let _layer_72 = rt::sys::fs::Empty::provide();
let _layer_73 = RecChunkTapeMem::provide();
let _layer_74 = RecChunkStdio::provide();
let _layer_75 = rt::sys::process::Test::provide();

let mut pad: Bytes = Bytes::new();
for _ in 0u64..40_000 {
rt::push_byte(&mut pad, b'p');
}
rt::push_byte(&mut pad, b'\n');
rec_chunk_tape::push_chunk(&pad);
rec_chunk_tape::push_chunk(b"after");
let r: InputReader = InputReader::from_stdin(51);
let mut r_scope = Scoped::new(r, InputReader::close);
let r = &mut *r_scope;
let mut rec: RecordState = RecordState::new();
let mut pool: StrPool = StrPool::new();
let mut re_cache: RegexCache = RegexCache::new();
assert!(r.next_record(&mut rec, &mut pool, b"\n", FsSnap::DefaultSpace, &mut re_cache, Encoding::Utf8)?);
assert!(!r.at_stream_start);
// Now switch to regex RS = "^a": compaction keeps 1 sentinel byte (pos == 1), so `^a` MUST NOT match "after"!
let sp_opt = scan_regex_rs_cached(r, b"^a", &mut re_cache, Encoding::Utf8, RsRegexMode::Default, MAX_REGEX_RS_BYTES)?;
assert!(matches!(sp_opt, Some((lo, hi)) if &r.buf[lo as usize..hi as usize] == b"after"));
// "xabxy" with "a.*z|b" -> ["xa", "xy"].
let r2: InputReader = InputReader::from_mem(52, rt_bytes(b"xabxy"));
let mut r2_scope = Scoped::new(r2, InputReader::close);
let r2 = &mut *r2_scope;
let s1 = scan_regex_rs_cached(r2, b"a.*z|b", &mut re_cache, Encoding::Utf8, RsRegexMode::Default, MAX_REGEX_RS_BYTES)?;
let s2 = scan_regex_rs_cached(r2, b"a.*z|b", &mut re_cache, Encoding::Utf8, RsRegexMode::Default, MAX_REGEX_RS_BYTES)?;
assert!(matches!(s1, Some((0, 2))) && matches!(s2, Some((3, 5))));
// Nullable "x*" on "abc" -> ["abc"].
let r3: InputReader = InputReader::from_mem(53, rt_bytes(b"abc"));
let mut r3_scope = Scoped::new(r3, InputReader::close);
let r3 = &mut *r3_scope;
let sx = scan_regex_rs_cached(r3, b"x*", &mut re_cache, Encoding::Utf8, RsRegexMode::Default, MAX_REGEX_RS_BYTES)?;
assert!(matches!(sx, Some((0, 3))));
rec.reset(&mut pool);
rt_assert_balanced(&pool)?;
}
// 4. ParagraphRegex with nullable `a*` and `x*`.
let mut af: Vec<FieldRef> = Vec::new();
let mut ac: u64 = 0;
let mut ad: bool = false;
split_regex_with(b"b\nc", true, Encoding::Utf8, 10, &mut af, &mut ac, &mut ad, |hay, from| match m_astar.find_bytes_at(hay, from) {
Some(sp) => Some(MatchSpan { lo: sp.lo, hi: sp.hi }),
None => None,
});
assert!(af.len() == 2 && ad && af[0] == FieldRef::span(0, 1) && af[1] == FieldRef::span(2, 3));
// 5. ensure_rec0 directly on borrowed record (borrow_lo > 0) with trailing sep, Float/Uninit/ConstS,
//    clean `!rec0_dirty` no-op, and dirty rebuild of "00" -> Str (not Strnum).
{
let _layer_76 = rt::sys::fs::Empty::provide();
let _layer_77 = rt::sys::stdio::Null::provide();
let _layer_78 = rt::sys::process::Test::provide();

let mut pool: StrPool = StrPool::new();
let mut re_cache: RegexCache = RegexCache::new();
let mut rec: RecordState = RecordState::new();
let consts: Bytes = rt_bytes(b"K");
let spans: Vec<ByteSpan> = vec![ByteSpan { off: 0, len: 0 }, ByteSpan { off: 0, len: 1 }];
let r: InputReader = InputReader::from_mem(54, rt_bytes(b"skip\na,b,\n00\n\n"));
let mut r_scope = Scoped::new(r, InputReader::close);
let r = &mut *r_scope;
assert!(r.next_record(&mut rec, &mut pool, b"\n", FsSnap::DefaultSpace, &mut re_cache, Encoding::Utf8)?);
assert!(r.next_record(&mut rec, &mut pool, b"\n", FsSnap::SingleByte(b','), &mut re_cache, Encoding::Utf8)?);
// Clean ensure_rec0 is a no-op and preserves rec0_strnum + borrow.
rec.ensure_rec0(&pool, &consts, &spans, &*r.buf, b"-", b"%.6g", Encoding::Utf8);
assert!(!rec.is_owned && rec.rec0_strnum);
// Split only 1 field (leaving "b" and trailing empty field pending), modify $1 = ConstS("K"), rebuild directly while borrowed.
rec.ensure_field(1, &*r.buf, &mut re_cache, Encoding::Utf8);
rec.mod_fields.push(Val::str_val(StrId::from_const(1)));
rec.mod_fields.push(Val::float(1.5));
rec.mod_fields.push(Val::uninit());
rec.mod_count = 3;
rec.fields[0] = FieldRef::modified(0);
rec.rec0_dirty = true;
rec.ensure_rec0(&pool, &consts, &spans, &*r.buf, b"-", b"%.6g", Encoding::Utf8);
assert!(&*rec.owned_rec == b"K-b-");
assert!(rec.fields.len() == 3 && !rec.rec0_strnum && rec.is_owned);
// Replace $2 with float 1.5 and $3 with uninit.
rec.fields[1] = FieldRef::modified(1);
rec.fields[2] = FieldRef::modified(2);
rec.rec0_dirty = true;
rec.ensure_rec0(&pool, &consts, &spans, &*r.buf, b"|", b"%.6g", Encoding::Utf8);
assert!(&*rec.owned_rec == b"K|1.5|");
// Fresh "00" marked dirty -> pin_slot($0) rebuilds and yields Str (NOT Strnum!).
assert!(r.next_record(&mut rec, &mut pool, b"\n", FsSnap::DefaultSpace, &mut re_cache, Encoding::Utf8)?);
rec.ensure_field(1, &*r.buf, &mut re_cache, Encoding::Utf8);
rec.rec0_dirty = true;
let mut v00: Val = Val::rec_span(0, rec.gen_);
assert!(pin_slot(&mut pool, &mut rec, &*r.buf, &consts, &spans, b" ", b"%.6g", Encoding::Utf8, &mut v00)?);
assert!(v00.is_str() && !v00.is_strnum() && pool.dyn_slice(v00.str_id()) == b"00");
drop_slot(&mut pool, &mut v00);
// Fresh empty record "" -> pin_slot($0) yields Str(STR_EMPTY).
assert!(r.next_record(&mut rec, &mut pool, b"\n", FsSnap::DefaultSpace, &mut re_cache, Encoding::Utf8)?);
let mut ve: Val = Val::rec_span(0, rec.gen_);
assert!(pin_slot(&mut pool, &mut rec, &*r.buf, &consts, &spans, b" ", b"%.6g", Encoding::Utf8, &mut ve)?);
assert!(ve.is_str() && ve.str_id() == STR_EMPTY);
rec.reset(&mut pool);
rt_assert_balanced(&pool)?;
Ok(())
}
});
}

#[test]
fn record_fieldref_is_16_bytes_and_round_trips_span_modified_byteset_find_all_fs() {
rt::testing::check(|| {
assert_eq!(std::mem::size_of::<FieldRef>() as u64, 16);
let s: FieldRef = FieldRef::span(12, 345);
assert!(!s.is_modified() && s.lo == 12 && s.hi() == 345);
let m: FieldRef = FieldRef::modified(7);
assert!(m.is_modified() && m.mod_idx() == 7);
{
let _layer_79 = rt::sys::MemFs::provide();
let _layer_80 = rt::sys::stdio::Capture::provide();
let _layer_81 = rt::sys::process::Test::provide();

let mut pool: StrPool = StrPool::new();
let mut rc: RegexCache = RegexCache::new();
let mut rec: RecordState = RecordState::new();
// ByteSet+ FS: [,; \t]+
let h_bs: RegexHandle = rc.get_or_compile(b"[,; \t]+", Encoding::Utf8, false, false)?;
let f_bs: FsSnap = FsSnap::Regex(h_bs);
let r1: InputReader = InputReader::from_mem(1, rt_bytes(b"a,  b;\tc\n"));
let mut r1_scope = Scoped::new(r1, InputReader::close);
let r1 = &mut *r1_scope;
assert!(r1.next_record(&mut rec, &mut pool, b"\n", f_bs, &mut rc, Encoding::Utf8)?);
rec.ensure_field(16, &*r1.buf, &mut rc, Encoding::Utf8);
assert_eq!(rec.fields.len() as u64, 3);
assert!(rt_field_eq(&rec, &*r1.buf, 0, b"a"));
assert!(rt_field_eq(&rec, &*r1.buf, 1, b"b"));
assert!(rt_field_eq(&rec, &*r1.buf, 2, b"c"));
rec.reset(&mut pool);
// Single-byte class FS with trailing empty field: [:|/]
let h_alt: RegexHandle = rc.get_or_compile(b"[:|/]", Encoding::Single, false, false)?;
let f_alt: FsSnap = FsSnap::Regex(h_alt);
let r2: InputReader = InputReader::from_mem(2, rt_bytes(b"x:y|z/\n"));
let mut r2_scope = Scoped::new(r2, InputReader::close);
let r2 = &mut *r2_scope;
assert!(r2.next_record(&mut rec, &mut pool, b"\n", f_alt, &mut rc, Encoding::Single)?);
rec.ensure_field(16, &*r2.buf, &mut rc, Encoding::Single);
assert_eq!(rec.fields.len() as u64, 4);
assert_eq!(rec.fields[3].lo, rec.fields[3].hi());
rec.reset(&mut pool);
// Multi-byte / quantified regex FS hitting fill_all_spans_idx
let h_fa: RegexHandle = rc.get_or_compile(b"[:=]{2}", Encoding::Utf8, false, false)?;
let f_fa: FsSnap = FsSnap::Regex(h_fa);
let r3: InputReader = InputReader::from_mem(3, rt_bytes(b"one==two::three==\n"));
let mut r3_scope = Scoped::new(r3, InputReader::close);
let r3 = &mut *r3_scope;
assert!(r3.next_record(&mut rec, &mut pool, b"\n", f_fa, &mut rc, Encoding::Utf8)?);
rec.ensure_field(16, &*r3.buf, &mut rc, Encoding::Utf8);
assert_eq!(rec.fields.len() as u64, 4);
assert!(rt_field_eq(&rec, &*r3.buf, 0, b"one"));
assert!(rt_field_eq(&rec, &*r3.buf, 1, b"two"));
assert!(rt_field_eq(&rec, &*r3.buf, 2, b"three"));
assert_eq!(rec.fields[3].lo, rec.fields[3].hi());
rec.reset(&mut pool);
// Partial want on ByteSet+ does not over-split past want.
let r4: InputReader = InputReader::from_mem(4, rt_bytes(b"p,q,r,s\n"));
let mut r4_scope = Scoped::new(r4, InputReader::close);
let r4 = &mut *r4_scope;
assert!(r4.next_record(&mut rec, &mut pool, b"\n", f_bs, &mut rc, Encoding::Utf8)?);
rec.ensure_field(2, &*r4.buf, &mut rc, Encoding::Utf8);
assert!(rec.fields.len() >= 2 && rt_field_eq(&rec, &*r4.buf, 1, b"q"));
rec.ensure_field(16, &*r4.buf, &mut rc, Encoding::Utf8);
assert!(rec.fields.len() == 4 && rt_field_eq(&rec, &*r4.buf, 3, b"s"));
rec.reset(&mut pool);
rt_assert_balanced(&pool)?;
Ok(())
}
});
}

pub(crate) fn rt_ref_nth_ws(rec: &[u8], k: u64) -> (u64, u64) {
if k == 0 {
return (0, 0);
}
let mut i: u64 = 0;
let mut seen: u64 = 0;
let n: u64 = rec.len() as u64;
while i < n {
while i < n && (rec[i as usize] == b' ' || rec[i as usize] == b'\t' || rec[i as usize] == b'\n') {
i += 1;
}
if i >= n {
break;
}
let lo: u64 = i;
while i < n && rec[i as usize] != b' ' && rec[i as usize] != b'\t' && rec[i as usize] != b'\n' {
i += 1;
}
seen += 1;
if seen == k {
return (lo, i);
}
}
(0, 0)
}

#[test]
fn find_nth_field_ws_and_find_bytes_from_pair_simd_boundaries() {
rt::testing::check(|| {
let lens: &[u64] = &[0, 1, 15, 16, 17, 31, 32, 33, 42, 63, 64, 65, 128];
for li in 0..lens.len() as u64 {
let len: u64 = lens[li as usize];
for pat in 0u64..5 {
let mut b: Bytes = Bytes::with_capacity(len as usize);
for i in 0..len {
let ch: u8 = if pat == 0 {
if (i % 2) == 0 {
b' '
} else {
b'\t'
}
} else if pat == 1 {
b'a' + (i % 26) as u8
} else if pat == 2 {
if (i % 7) == 0 {
b' '
} else if (i % 11) == 0 {
b'\t'
} else {
b'x'
}
} else if pat == 3 {
if i < 2 || i + 2 >= len {
b' '
} else if (i % 5) == 0 {
b'\t'
} else {
b'9'
}
} else {
if i == 15 || i == 16 || i == 31 || i == 32 || i == 63 || i == 64 {
b'z'
} else if (i % 9) == 0 {
b' '
} else {
b'k'
}
};
rt::push_byte(&mut b, ch);
}
let s = &b[..];
assert!(find_nth_field_ws(s, 0) == (0, 0));
for k in 1u64..20 {
assert!(find_nth_field_ws(s, k) == rt_ref_nth_ws(s, k));
}
if len >= 64 {
let (nl_m, ws_m) = ws_line_masks64(s, 0);
assert_eq!(nl_m, 0);
for bit in 0u64..64 {
let is_w: bool = s[bit as usize] == b' ' || s[bit as usize] == b'\t' || s[bit as usize] == b'\n';
assert!((((ws_m >> bit) & 1) != 0) == is_w);
}
}
}
}
// Dual-byte SIMD find_bytes_from_pair across short, 32/64, and >=256B haystacks.
let mut hay: Bytes = Bytes::with_capacity(320);
for _ in 0u64..32 {
rt::push_bytes(&mut hay, "/api/users".as_bytes());
}
let hs = &hay[..];
let needles: &[Str] = &[Str::new(), Str::lit("u"), Str::lit("us"), Str::lit("api"), Str::lit("user"), Str::lit("/api/users"), Str::lit("users/api/users"), Str::lit("missing_needle"), Str::lit("aa")];
for ni in 0..needles.len() as u64 {
let nd = needles[ni as usize].as_bytes();
let p0: u64 = 0;
let p1: u64 = if nd.len() >= 2 {
nd.len() as u64 - 1
} else {
0
};
let b0: u8 = if !nd.is_empty() {
nd[p0 as usize]
} else {
0
};
let b1: u8 = if !nd.is_empty() {
nd[p1 as usize]
} else {
0
};
let h_lens: &[u64] = &[0, 1, 15, 16, 31, 32, 63, 64, 65, 255, 256, 320];
for hi in 0..h_lens.len() as u64 {
let sub = &hs[..h_lens[hi as usize] as usize];
let got: Option<u64> = find_bytes_from_pair(sub, 0, nd, p0, p1, b0, b1);
let want: Option<u64> = find_bytes_from(sub, 0, nd);
assert!(got == want);
if nd.len() >= 2 {
assert!(find_bytes_from_pair(sub, 0, nd, 0, 0, b0, b0) == want);
}
}
}
// Non-zero nl_m and non-zero `at` offset for ws_line_masks64 (lane 0/1 edges).
let mut nl_buf: Bytes = Bytes::with_capacity(72);
for i in 0u64..72 {
let ch: u8 = if i == 5 || i == 36 || i == 37 || i == 68 {
b'\n'
} else if i == 6 || i == 38 {
b' '
} else if i == 7 || i == 67 {
b'\t'
} else {
b'x'
};
rt::push_byte(&mut nl_buf, ch);
}
let (nl_m5, ws_m5) = ws_line_masks64(&nl_buf, 5);
let want_nl: u64 = 1 | (1u64 << 31) | (1u64 << 32) | (1u64 << 63);
let want_ws: u64 = want_nl | (1u64 << 1) | (1u64 << 2) | (1u64 << 33) | (1u64 << 62);
assert_eq!(nl_m5, want_nl);
assert_eq!(ws_m5, want_ws);
// find_bytes_from_pair with from > 0, from == hay.len, and from > hay.len.
let froms: &[u64] = &[1, 4, 15, 31, 64, 127, 255, 309, 319, 320, 321, 1000];
for fi in 0..froms.len() as u64 {
let fr: u64 = froms[fi as usize];
let want_u: Option<u64> = if fr <= 315 {
Some(((fr + 4) / 10) * 10 + 5)
} else {
None
};
let want_us: Option<u64> = if fr <= 310 {
Some(((fr + 9) / 10) * 10)
} else {
None
};
assert!(find_bytes_from_pair(hs, fr, b"users", 0, 4, b'u', b's') == want_u);
assert!(find_bytes_from_pair(hs, fr, b"/api/users", 0, 9, b'/', b's') == want_us);
assert!(find_bytes_from_pair(hs, fr, b"", 0, 0, 0, 0) == (if fr <= hs.len() as u64 {
Some(fr)
} else {
None
}));
}
assert!(matches!(find_bytes_from_pair(&hs[..10], 1, b"u", 0, 0, b'u', b'u'), Some(5)));
assert!(matches!(find_bytes_from_pair(&hs[..10], 6, b"u", 0, 0, b'u', b'u'), None));
assert!(matches!(find_bytes_from_pair(&hs[..10], 10, b"u", 0, 0, b'u', b'u'), None));
assert!(matches!(find_bytes_from_pair(&hs[..10], 11, b"u", 0, 0, b'u', b'u'), None));
Ok(())
});
}

pub(crate) fn scalar_fields_into(src: &[u8], sep: u8, sep2: u8, out: &mut Vec<FieldRef>) {
out.clear();
let n: u64 = src.len() as u64;
if n == 0 {
return;
}
let mut cur: u64 = 0;
for i in 0..n {
let b: u8 = src[i as usize];
if b == sep || b == sep2 {
out.push(FieldRef::span(cur, i));
cur = i + 1;
}
}
out.push(FieldRef::span(cur, n));
}

#[test]
fn single_byte_and_paragraph_splits_match_scalar_fields_across_simd_boundaries() {
rt::testing::check(|| {
let mut pool: StrPool = StrPool::new();
let mut re_cache: RegexCache = RegexCache::new();
let mut rec: RecordState = RecordState::new();
let mut expected: Vec<FieldRef> = Vec::new();
let lens: &[u64] = &[0, 1, 15, 31, 32, 33, 47, 63, 64, 65, 95, 96, 97, 127, 128, 129, 160];
for &n in lens.iter() {
for layout in 0u64..7 {
let mut b: Bytes = Bytes::with_capacity(n as usize);
let tail_sep: u64 = if n >= 64 {
63
} else if n >= 32 {
31
} else {
0
};
for i in 0..n {
let boundary: bool = i == 0 || i == 30 || i == 31 || i == 32 || i == 33 || i == 62 || i == 63 || i == 64 || i == 65 || i == 95 || i == 96 || (n > 0 && i == n - 1) || (n > 1 && i == n - 2) || (n >= 33 && (i == n - 32 || i == n - 33));
let ch: u8 = if layout == 0 {
b'a'
} else if layout == 1 {
b','
} else if layout == 2 {
if boundary {
b','
} else {
b'a'
}
} else if layout == 3 {
if (i % 7) == 0 || (i % 7) == 1 {
b','
} else {
b'a'
}
} else if layout == 4 {
if n > 0 && i == n - 1 {
b','
} else {
b'a'
}
} else if layout == 5 {
if n > 10 && i == 10 {
b','
} else {
b'a'
}
} else {
if i == tail_sep {
b','
} else {
b'a'
}
};
rt::push_byte(&mut b, ch);
}
let data = &b[..];
scalar_fields_into(data, b',', b',', &mut expected);
accept_borrowed_record_fast(&mut rec, &mut pool, 0, n, FsSnap::SingleByte(b','));
rec.ensure_field(u32::MAX, data, &mut re_cache, Encoding::Single);
assert!(rec.split_done);
assert_eq!(rec.fields.len() as u64, expected.len() as u64);
for j in 0..expected.len() as u64 {
assert!(rec.fields[j as usize] == expected[j as usize]);
}
let kmax: u64 = expected.len() as u64 + 1;
let sparse_steps: bool = layout == 1 && n > 65;
accept_borrowed_record_fast(&mut rec, &mut pool, 0, n, FsSnap::SingleByte(b','));
for k in 1..=kmax {
let keep: bool = !sparse_steps || k == 1 || k == 2 || k == 31 || k == 32 || k == 33 || k == 63 || k == 64 || k == 65 || k == kmax - 2 || k == kmax - 1 || k == kmax;
if keep {
rec.ensure_field(k as u32, data, &mut re_cache, Encoding::Single);
let want_len: u64 = if k < expected.len() as u64 {
k
} else {
expected.len() as u64
};
assert_eq!(rec.fields.len() as u64, want_len);
for j in 0..rec.fields.len() as u64 {
assert!(rec.fields[j as usize] == expected[j as usize]);
}
assert!(rec.split_done == (k >= expected.len() as u64));
}
}
assert!(find_nth_field_byte(data, b',', 0) == (0, 0));
assert!(matches!(find_nth_field_byte_opt(data, b',', 0), None));
for k in 1..=kmax {
let got: (u64, u64) = find_nth_field_byte(data, b',', k);
let got_opt: Option<(u64, u64)> = find_nth_field_byte_opt(data, b',', k);
if k <= expected.len() as u64 {
let want: FieldRef = expected[(k - 1) as usize];
assert!(got == (want.lo, want.hi()));
assert!(got_opt == Some((want.lo, want.hi())));
} else {
assert!(got == (0, 0));
assert!(matches!(got_opt, None));
}
}
assert!(find_nth_field_byte(data, b',', kmax + 7) == (0, 0));
assert!(matches!(find_nth_field_byte_opt(data, b',', kmax + 7), None));
}
}
let p_lens: &[u64] = &[0, 1, 31, 32, 63, 64, 65, 96, 128, 129];
for &n in p_lens.iter() {
for layout in 0u64..3 {
let mut b: Bytes = Bytes::with_capacity(n as usize);
for i in 0..n {
let boundary: bool = i == 0 || i == 31 || i == 62 || i == 63 || i == 64 || (n > 0 && i == n - 1);
let ch: u8 = if layout == 0 {
if !boundary {
b'a'
} else if i == 0 || i == 62 || i == 64 {
b','
} else {
b'\n'
}
} else if layout == 1 {
if n > 10 && i == 10 {
b','
} else {
b'a'
}
} else {
if n > 0 && i == n - 1 {
b'\n'
} else {
b'a'
}
};
rt::push_byte(&mut b, ch);
}
let data = &b[..];
scalar_fields_into(data, b',', b'\n', &mut expected);
accept_borrowed_record_fast(&mut rec, &mut pool, 0, n, FsSnap::ParagraphByte(b','));
if layout == 0 && (n == 64 || n == 65) {
rec.detach_rec0(data);
assert!(rec.is_owned);
}
rec.ensure_field(u32::MAX, if rec.is_owned {
b""
} else {
data
}, &mut re_cache, Encoding::Single);
assert!(rec.split_done);
assert_eq!(rec.fields.len() as u64, expected.len() as u64);
for j in 0..expected.len() as u64 {
assert!(rec.fields[j as usize] == expected[j as usize]);
}
let kmax: u64 = expected.len() as u64 + 1;
accept_borrowed_record_fast(&mut rec, &mut pool, 0, n, FsSnap::ParagraphByte(b','));
for k in 1..=kmax {
rec.ensure_field(k as u32, data, &mut re_cache, Encoding::Single);
let want_len: u64 = if k < expected.len() as u64 {
k
} else {
expected.len() as u64
};
assert_eq!(rec.fields.len() as u64, want_len);
for j in 0..rec.fields.len() as u64 {
assert!(rec.fields[j as usize] == expected[j as usize]);
}
assert!(rec.split_done == (k >= expected.len() as u64));
}
}
}
Ok(())
});
}

pub(crate) fn exercise_record_zero_alloc(interior_reader: &mut InputReader, start_reader: &mut InputReader, zero_reader: &mut InputReader, crlf_buffer: &mut Bytes, plain_buffer: &mut Bytes) -> (u64, u64) {
let _budget = AllocBudget::new(0);
assert_eq!(skip_crlf_blank_tail(b"\r\n\n\r\nx", 0, 6), 5);
assert_eq!(skip_crlf_blank_tail(b"\n\r", 0, 2), 1);
assert_eq!(skip_crlf_blank_tail(b"\r\n\rx", 0, 4), 2);
assert_eq!(skip_crlf_blank_tail(b"ab", 2, 2), 2);
assert_eq!(skip_crlf_blank_tail(b"\n\r\n", 0, 3), 3);
let metacharacters = "^$.*+?()[]{}|\\";
assert!(is_pure_literal_ere(b"plain123_-"));
assert!(is_pure_literal_ere(b""));
assert!(!is_pure_literal_ere(b"a.b"));
for index in 0..metacharacters.len() as u64 {
assert!(!is_pure_literal_ere((&metacharacters[index as usize..(index + 1) as usize]).as_bytes()));
}
assert!(promote_paragraph_fs(FsSnap::SingleByte(b',')) == FsSnap::ParagraphByte(b','));
assert!(promote_paragraph_fs(FsSnap::SingleByte(b'\n')) == FsSnap::SingleByte(b'\n'));
let regex_handle = RegexHandle { id: 3, gen_: 2 };
let promoted_regex = promote_paragraph_fs(FsSnap::Regex(regex_handle));
assert!(promoted_regex == FsSnap::ParagraphRegex(regex_handle));
assert!(promote_paragraph_fs(FsSnap::DefaultSpace) == FsSnap::DefaultSpace);
let early_span = MatchSpan { lo: 2, hi: 4 };
let late_span = MatchSpan { lo: 8, hi: 9 };
let same_span = MatchSpan { lo: 5, hi: 7 };
let zero_span = MatchSpan { lo: 5, hi: 5 };
assert!(matches!(select_regex_sep(None, 3, 10, false), None));
assert!(select_regex_sep(Some(late_span), 5, 10, false) == Some(late_span));
assert!(matches!(select_regex_sep(None, 5, 5, true), None));
assert!(select_regex_sep(Some(late_span), 5, 5, true) == Some(late_span));
assert!(select_regex_sep(None, 3, 10, true) == (Some(MatchSpan { lo: 3, hi: 4 })));
assert!(select_regex_sep(Some(early_span), 5, 10, true) == Some(early_span));
assert!(select_regex_sep(Some(late_span), 5, 10, true) == (Some(MatchSpan { lo: 5, hi: 6 })));
assert!(select_regex_sep(Some(same_span), 5, 10, true) == Some(same_span));
assert!(select_regex_sep(Some(zero_span), 5, 10, true) == (Some(MatchSpan { lo: 5, hi: 6 })));
compact_reader_buf(interior_reader);
compact_reader_buf(start_reader);
compact_reader_buf(zero_reader);
let crlf_length = crlf_buffer.len() as u64;
let crlf_end = compact_crlf_in_place(crlf_buffer, 0, crlf_length);
let plain_length = plain_buffer.len() as u64;
let plain_end = compact_crlf_in_place(plain_buffer, 0, plain_length);
(crlf_end, plain_end)
}

#[test]
fn bawk2_record_entry_points_perform_zero_heap_allocations() {
rt::testing::check(|| {
{
let _layer_110 = rt::sys::fs::Empty::provide();
let _layer_111 = rt::sys::process::Test::provide();

let mut interior_reader = InputReader::from_mem(1, rt_bytes(b"HEADrest"));
interior_reader.pos = 5;
interior_reader.at_stream_start = false;
let mut start_reader = InputReader::from_mem(2, rt_bytes(b"skiprest"));
start_reader.pos = 4;
start_reader.at_stream_start = true;
let mut zero_reader = InputReader::from_mem(3, rt_bytes(b"keep"));
let mut crlf_buffer = rt_bytes(b"a\r\nb\rc\n\r\n\r");
let mut plain_buffer = rt_bytes(b"plain\ntext");
let (crlf_end, plain_end) = exercise_record_zero_alloc(&mut interior_reader, &mut start_reader, &mut zero_reader, &mut crlf_buffer, &mut plain_buffer);
assert_eq!(crlf_end, 8);
assert_eq!(crlf_buffer.len() as u64, 10);
assert!(&crlf_buffer[..crlf_end as usize] == b"a\nb\rc\n\n\r");
assert_eq!(plain_end, 10);
assert_eq!(plain_buffer.len() as u64, 10);
assert!(&plain_buffer[..plain_end as usize] == b"plain\ntext");
assert_eq!(interior_reader.pos, 1);
assert_eq!(interior_reader.buf_gen, 1);
assert_eq!(interior_reader.buf.len() as u64, 4);
assert!(&interior_reader.buf[..4] == b"rest");
assert_eq!(start_reader.pos, 0);
assert_eq!(start_reader.buf_gen, 1);
assert_eq!(start_reader.buf.len() as u64, 4);
assert!(&start_reader.buf[..4] == b"rest");
assert_eq!(zero_reader.pos, 0);
assert_eq!(zero_reader.buf_gen, 0);
assert_eq!(zero_reader.buf.len() as u64, 4);
assert!(&zero_reader.buf[..4] == b"keep");
InputReader::close(interior_reader);
InputReader::close(start_reader);
InputReader::close(zero_reader);
Ok(())
}
});
}
