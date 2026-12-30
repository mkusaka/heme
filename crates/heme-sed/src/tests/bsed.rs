//! `apps/bsed/bsed_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_bracket_class::*;
#[allow(unused_imports)]
use crate::tests_gnu_compat::*;
#[allow(unused_imports)]
use crate::tests_parser::*;
#[allow(unused_imports)]
use crate::tests_posix::*;
#[allow(unused_imports)]
use crate::tests_raw_filename::*;

// Helper types and zero-allocation budgets
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RowOrder {
Asc,
Desc,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum EnvPosix {
Off,
On,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SedMode {
Bre,
Ere,
QuietBre,
PosixBre,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum WriteFault {
None,
BrokenPipe,
BrokenAfter(u64),
Full,
}

#[derive(Debug)]
pub(crate) enum InPlaceSink {
Temp,
ReadOnly(Str),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LutShape {
Identity,
Shift,
Random,
}

#[derive(Debug)]
pub(crate) struct ExecBytes {
pub(crate) code: u8,
pub(crate) out_buf: Bytes,
pub(crate) err_buf: Bytes,
pub(crate) write_lens: Vec<u64>,
}

#[derive(Debug)]
pub(crate) struct LockstepResult {
pub(crate) code: u8,
pub(crate) out_text: Str,
pub(crate) snaps: Vec<Str>,
pub(crate) file_snaps: Vec<Str>,
pub(crate) reads: u64,
pub(crate) writes: u64,
pub(crate) max_write: u64,
}

#[derive(Debug)]
pub(crate) struct TestStdioState {
pub(crate) stdin: Vec<u8>,
pub(crate) pos: u64,
pub(crate) chunk_lens: Vec<u64>,
pub(crate) chunk_idx: u64,
pub(crate) out_raw: Vec<u8>,
pub(crate) write_lens: Vec<u64>,
pub(crate) err_raw: Vec<u8>,
}

#[derive(Debug)]
pub(crate) struct LockstepState {
pub(crate) chunks: Vec<Str>,
pub(crate) chunk_index: u64,
pub(crate) chunk_offset: u64,
pub(crate) read_idx: u64,
pub(crate) write_count: u64,
pub(crate) max_write: u64,
pub(crate) out_raw: Vec<u8>,
pub(crate) snapshots: Vec<Str>,
pub(crate) file_snapshots: Vec<Str>,
pub(crate) watch_path: Str,
pub(crate) watch_fds: Vec<i32>,
pub(crate) watch_file: Vec<u8>,
pub(crate) fault: WriteFault,
}

pub(crate) fn budget_par_is_blank(b: u8) -> bool {
let _budget = AllocBudget::new(0);
par_is_blank(b)
}

pub(crate) fn budget_par_starts_addr(b: u8) -> bool {
let _budget = AllocBudget::new(0);
par_starts_addr(b)
}

pub(crate) fn budget_par_is_gnu_only_cmd(cmd: u8) -> bool {
let _budget = AllocBudget::new(0);
par_is_gnu_only_cmd(cmd)
}

pub(crate) fn budget_fast_count_lines(data: &[u8], sep: u8) -> u64 {
let _budget = AllocBudget::new(0);
fast_count_lines(data, sep)
}

pub(crate) fn budget_fast_effective_lut(lut: [u8; 256], sep: u8) -> [u8; 256] {
let _budget = AllocBudget::new(0);
fast_effective_lut(lut, sep)
}

pub(crate) fn budget_fast_detect_shift(lut: [u8; 256]) -> Option<FastShift> {
let _budget = AllocBudget::new(0);
fast_detect_shift(lut)
}

pub(crate) fn budget_find_literal_icase(hay: &[u8], from: u64, needle: &[u8]) -> u64 {
let _budget = AllocBudget::new(0);
find_literal_icase(hay, from, needle)
}

pub(crate) fn budget_vm_list_form(b: u8, dst: &mut [u8]) -> u64 {
let _budget = AllocBudget::new(0);
vm_list_form(b, dst)
}

// Shared helpers and deterministic fakes
pub(crate) fn str_bytes(s: &str) -> Bytes {
s.as_bytes().to_vec()
}

pub(crate) fn raw_arg_tail(prefix: &str, tail: &[u8]) -> Bytes {
let mut b = Bytes::with_capacity(prefix.len() + tail.len());
rt::push_bytes(&mut b, prefix.as_bytes());
rt::push_bytes(&mut b, tail);
b
}

pub(crate) fn nul_records(parts: &[Str]) -> Bytes {
let mut b = Bytes::new();
for part in parts.iter() {
rt::push_bytes(&mut b, part.as_bytes());
rt::push_byte(&mut b, 0);
}
b
}

pub(crate) fn raw_words(words: &[Str]) -> Vec<Bytes> {
let mut res: Vec<Bytes> = Vec::with_capacity(words.len());
for word in words.iter() {
res.push(str_bytes(word));
}
res
}

pub(crate) fn mode_cfg(mode: SedMode) -> CliConfig {
match mode {
SedMode::Bre => CliConfig { quiet: false, dialect: RegexDialect::Bre, in_place: None, mode: RunMode::Combined, sep: LineSep::Newline, buffering: Buffering::Buffered, posix: false, line_wrap: 70, scripts: Vec::new(), files: Vec::new() },
SedMode::Ere => CliConfig { dialect: RegexDialect::Ere, quiet: false, in_place: None, mode: RunMode::Combined, sep: LineSep::Newline, buffering: Buffering::Buffered, posix: false, line_wrap: 70, scripts: Vec::new(), files: Vec::new() },
SedMode::QuietBre => CliConfig { quiet: true, dialect: RegexDialect::Bre, in_place: None, mode: RunMode::Combined, sep: LineSep::Newline, buffering: Buffering::Buffered, posix: false, line_wrap: 70, scripts: Vec::new(), files: Vec::new() },
SedMode::PosixBre => CliConfig { posix: true, quiet: false, dialect: RegexDialect::Bre, in_place: None, mode: RunMode::Combined, sep: LineSep::Newline, buffering: Buffering::Buffered, line_wrap: 70, scripts: Vec::new(), files: Vec::new() },
}
}

pub(crate) fn parse_prog(script: &str, cfg: &CliConfig) -> Result<Program, SedError> {
parse_program(script.as_bytes(), Vec::new(), cfg)
}

pub(crate) fn parse_cli(words: &[Str], env: EnvPosix) -> Result<CliOutcome, SedError> {
parse_cli_raw(&raw_words(words), matches!(env, EnvPosix::On))
}

pub(crate) fn is_fast_script(script: &str) -> Result<bool, SedError> {
Ok(!matches!(parse_prog(script, &CliConfig { quiet: false, dialect: RegexDialect::Bre, in_place: None, mode: RunMode::Combined, sep: LineSep::Newline, buffering: Buffering::Buffered, posix: false, line_wrap: 70, scripts: Vec::new(), files: Vec::new() })?.fast_plan, FastPlan::None))
}

pub(crate) fn make_numbered(n: u64, order: RowOrder) -> Str {
let pad = rt::text::repeat("x", 64);
let mut text = Str::with_capacity((n * 68) as usize);
for k in 0..n {
let idx = match order {
RowOrder::Asc => k,
RowOrder::Desc => n - 1 - k,
};
text.push_str(&pad);
text.push_str("-");
rt::text::push_u64(&mut text, idx);
text.push_str("\n");
}
text
}

pub(crate) fn make_big_text() -> Str {
let mut row = rt::text::repeat("a", 63);
row.push_str("\n");
rt::text::repeat(&row, 10_240)
}

pub(crate) fn run_tool(prog: &str, args: &[Str]) -> bool {
let mut cmd = rt::sys::command(prog);
for a in args.iter() {
rt::sys::arg(&mut cmd, a);
}
match 'try_5: {
Ok(matches!((match rt::sys::process::run_status(&cmd) { Ok(v) => v, Err(e) => break 'try_5 Err(e) }).status, Exit::Code(0)))
} { Ok(v) => v, Err(IoError { .. }) => false, }
}

pub(crate) fn has_temp_files(dir: &str) -> Result<bool, IoError> {
let entries = rt::sys::fs::list(dir)?;
for entry in (&entries).iter() {
if entry.name.contains(".heme-tmp-") {
return Ok(true);
}
}
Ok(false)
}

pub(crate) fn run_vm_raw(script: &str, input: &[u8], cfg: &CliConfig) -> Result<Bytes, SedError> {
let prog = parse_prog(script, cfg)?;
let mut dst = Bytes::with_capacity(64);
let _ = run_vm_bytes(&prog, cfg, input, &mut dst)?;
Ok(dst)
}

pub(crate) fn run_vm_str_code(script: &str, input: &str, cfg: &CliConfig) -> Result<(Str, u8), SedError> {
let prog = parse_prog(script, cfg)?;
let mut dst = Bytes::with_capacity(64);
let code = run_vm_bytes(&prog, cfg, input.as_bytes(), &mut dst)?;
Ok((rt::bytes::bytes_::into_str_lossy(dst), code))
}

pub(crate) fn run_vm_str(script: &str, input: &str, cfg: &CliConfig) -> Result<Str, SedError> {
let (text, _) = run_vm_str_code(script, input, cfg)?;
Ok(text)
}

pub(crate) fn run_fast_pair(script: &str, input: &[u8], cfg: &CliConfig) -> Result<(Bytes, Bytes, bool), SedError> {
let prog = parse_prog(script, cfg)?;
let mut vm_out = Bytes::with_capacity(64);
let _ = run_vm_bytes(&prog, cfg, input, &mut vm_out)?;
let mut fast_out = Bytes::with_capacity(64);
let handled = run_fast_bytes(&prog, cfg, input, &mut fast_out)?;
Ok((fast_out, vm_out, handled))
}

pub(crate) fn run_sources_str(srcs: &Vec<ScriptSource>) -> Result<Str, SedError> {
let cfg = CliConfig { quiet: false, dialect: RegexDialect::Bre, in_place: None, mode: RunMode::Combined, sep: LineSep::Newline, buffering: Buffering::Buffered, posix: false, line_wrap: 70, scripts: Vec::new(), files: Vec::new() };
let prog = parse_script_sources(srcs, &cfg)?;
let mut dst = Bytes::with_capacity(64);
let _ = run_vm_bytes(&prog, &cfg, b"x\n", &mut dst)?;
Ok(rt::bytes::bytes_::into_str_lossy(dst))
}

pub(crate) fn run_exprs_str(parts: &[Str]) -> Result<Str, SedError> {
let mut srcs: Vec<ScriptSource> = Vec::with_capacity(parts.len());
for part in parts.iter() {
srcs.push(ScriptSource::Expr(str_bytes(part)));
}
run_sources_str(&srcs)
}

pub(crate) fn parse_err_msg(script: &str, cfg: &CliConfig) -> Str {
match 'try_8: {
let _ = match parse_prog(script, cfg) { Ok(v) => v, Err(e) => break 'try_8 Err(e) };
Ok(Str::new())
} { Ok(v) => v, Err(SedError { code, msg }) => if code == 2 {
msg
} else {
Str::lit("bad-code")
}, }
}

pub(crate) fn sources_err_msg(srcs: &Vec<ScriptSource>, cfg: &CliConfig) -> Str {
match 'try_9: {
let _ = match parse_script_sources(srcs, cfg) { Ok(v) => v, Err(e) => break 'try_9 Err(e) };
Ok(Str::new())
} { Ok(v) => v, Err(SedError { code, msg }) => if code == 2 {
msg
} else {
Str::lit("bad-code")
}, }
}

pub(crate) fn close_writer_result(writer: OutWriter) -> (u8, Str) {
match 'try_10: {
match writer.close() { Ok(v) => v, Err(e) => break 'try_10 Err(e) };
Ok((0, Str::new()))
} { Ok(v) => v, Err(SedError { msg, code }) => (code, msg), }
}

pub(crate) fn edit_in_place_code(script: &str, path: &str, sink: &InPlaceSink) -> Result<u8, rt::OneOf2<IoError, SedError>> {
{
let _layer_13 = SystemSedHost::provide();

let cfg = CliConfig { mode: RunMode::Separate, in_place: Some(Str::new()), quiet: false, dialect: RegexDialect::Bre, sep: LineSep::Newline, buffering: Buffering::Buffered, posix: false, line_wrap: 70, scripts: Vec::new(), files: Vec::new() };
let prog = parse_prog(script, &cfg).map_err(rt::OneOf2::B)?;
let mut wfiles = WriteFileTable::open_all(&prog.write_files, cfg.buffering).map_err(rt::OneOf2::B)?;
let mut shared = vm_shared_new(&prog);
let end_11__ = 'defer_11: {
let InPlaceOpen { target, out: tmp_out } = match InPlaceTarget::begin(path, "", cfg.buffering) { Ok(v) => v, Err(e) => break 'defer_11 Err(rt::OneOf2::B(e)) };
let writer = match sink {
InPlaceSink::ReadOnly(ro_path) => {
tmp_out.close_quiet();
let ro_fd = match rt::sys::fs::open(ro_path, OpenHow::Read) { Ok(v) => v, Err(e) => break 'defer_11 Err(rt::OneOf2::A(e)) };
OutWriter::for_fd(ro_fd, cfg.buffering)
},
InPlaceSink::Temp => tmp_out,
};
Ok(match 'try_12: {
let _ = match edit_in_place_target(&prog, &cfg, path, &target, writer, &mut wfiles, &mut shared) { Ok(v) => v, Err(e) => break 'try_12 Err(e) };
Ok(0)
} { Ok(v) => v, Err(SedError { code, .. }) => code, })
};
wfiles.close_quiet();
end_11__
}
}

pub(crate) fn edit_in_place_close_fail(script: &str, path: &str, suffix: &str) -> Result<u8, SedError> {
let cfg = CliConfig { mode: RunMode::Separate, in_place: Some(rt::owned(&suffix)), quiet: false, dialect: RegexDialect::Bre, sep: LineSep::Newline, buffering: Buffering::Buffered, posix: false, line_wrap: 70, scripts: Vec::new(), files: Vec::new() };
let prog = parse_prog(script, &cfg)?;
let InPlaceOpen { target, out: mut tmp_out } = InPlaceTarget::begin(path, suffix, cfg.buffering)?;
let stage_err: Option<SedError> = match 'try_14: {
let _ = match tmp_out.write_bytes(b"clobbered\n") { Ok(v) => v, Err(e) => break 'try_14 Err(e) };
let _ = match tmp_out.flush() { Ok(v) => v, Err(e) => break 'try_14 Err(e) };
Ok(None)
} { Ok(v) => v, Err(e) => Some(e), };
if let Some(err) = &stage_err {
tmp_out.close_quiet();
target.abort();
return Err(err.clone());
}
tmp_out.close()?;
let mut wfiles = WriteFileTable::open_all(&[], cfg.buffering)?;
let end_15__ = {
let mut shared = vm_shared_new(&prog);
let stale_out = OutWriter::for_fd(rt::os::from_raw(9999), cfg.buffering);
Ok(match 'try_16: {
let _ = match edit_in_place_target(&prog, &cfg, path, &target, stale_out, &mut wfiles, &mut shared) { Ok(v) => v, Err(e) => break 'try_16 Err(e) };
Ok(0)
} { Ok(v) => v, Err(SedError { code, .. }) => code, })
};
wfiles.close_quiet();
end_15__
}

pub trait TestStdioTape: Send + Sync {
fn feed(&self, data: &[u8]) {
rt::service::undefined("TestStdioTape.feed")
}
fn feed_chunked(&self, data: &[u8], lens: &[u64]) {
rt::service::undefined("TestStdioTape.feed_chunked")
}
fn take_out(&self) -> Bytes {
rt::service::undefined("TestStdioTape.take_out")
}
fn take_write_lens(&self) -> Vec<u64> {
rt::service::undefined("TestStdioTape.take_write_lens")
}
fn take_err(&self) -> Bytes {
rt::service::undefined("TestStdioTape.take_err")
}
fn take_unread(&self) -> Vec<u8> {
rt::service::undefined("TestStdioTape.take_unread")
}
fn read_in(&self, into: &mut Bytes) -> Result<u64, IoError> {
rt::service::undefined("TestStdioTape.read_in")
}
fn read_in_max(&self, max_bytes: u64, into: &mut Bytes) -> Result<u64, IoError> {
rt::service::undefined("TestStdioTape.read_in_max")
}
fn write_out(&self, data: &[u8]) -> Result<(), IoError> {
rt::service::undefined("TestStdioTape.write_out")
}
fn write_err(&self, data: &[u8]) -> Result<(), IoError> {
rt::service::undefined("TestStdioTape.write_err")
}
fn eprintln(&self, s: &str) {
rt::service::undefined("TestStdioTape.eprintln")
}
}
pub static TEST_STDIO_TAPE: rt::service::Service<dyn TestStdioTape> = rt::service::Service::new();
pub mod test_stdio_tape {
use super::*;
pub fn feed(data: &[u8]) {
match TEST_STDIO_TAPE.active() {
Some(layer) => layer.feed(data),
None => TEST_STDIO_TAPE.required("TestStdioTape").feed(data),
}
}
pub fn feed_chunked(data: &[u8], lens: &[u64]) {
match TEST_STDIO_TAPE.active() {
Some(layer) => layer.feed_chunked(data, lens),
None => TEST_STDIO_TAPE.required("TestStdioTape").feed_chunked(data, lens),
}
}
pub fn take_out() -> Bytes {
match TEST_STDIO_TAPE.active() {
Some(layer) => layer.take_out(),
None => TEST_STDIO_TAPE.required("TestStdioTape").take_out(),
}
}
pub fn take_write_lens() -> Vec<u64> {
match TEST_STDIO_TAPE.active() {
Some(layer) => layer.take_write_lens(),
None => TEST_STDIO_TAPE.required("TestStdioTape").take_write_lens(),
}
}
pub fn take_err() -> Bytes {
match TEST_STDIO_TAPE.active() {
Some(layer) => layer.take_err(),
None => TEST_STDIO_TAPE.required("TestStdioTape").take_err(),
}
}
pub fn take_unread() -> Vec<u8> {
match TEST_STDIO_TAPE.active() {
Some(layer) => layer.take_unread(),
None => TEST_STDIO_TAPE.required("TestStdioTape").take_unread(),
}
}
pub fn read_in(into: &mut Bytes) -> Result<u64, IoError> {
match TEST_STDIO_TAPE.active() {
Some(layer) => layer.read_in(into),
None => TEST_STDIO_TAPE.required("TestStdioTape").read_in(into),
}
}
pub fn read_in_max(max_bytes: u64, into: &mut Bytes) -> Result<u64, IoError> {
match TEST_STDIO_TAPE.active() {
Some(layer) => layer.read_in_max(max_bytes, into),
None => TEST_STDIO_TAPE.required("TestStdioTape").read_in_max(max_bytes, into),
}
}
pub fn write_out(data: &[u8]) -> Result<(), IoError> {
match TEST_STDIO_TAPE.active() {
Some(layer) => layer.write_out(data),
None => TEST_STDIO_TAPE.required("TestStdioTape").write_out(data),
}
}
pub fn write_err(data: &[u8]) -> Result<(), IoError> {
match TEST_STDIO_TAPE.active() {
Some(layer) => layer.write_err(data),
None => TEST_STDIO_TAPE.required("TestStdioTape").write_err(data),
}
}
pub fn eprintln(s: &str) {
match TEST_STDIO_TAPE.active() {
Some(layer) => layer.eprintln(s),
None => TEST_STDIO_TAPE.required("TestStdioTape").eprintln(s),
}
}
}

pub(crate) fn read_tape_max(state: &std::sync::Arc<rt::sync::Mutex<TestStdioState>>, max_bytes: u64, into: &mut Bytes) -> u64 {
let got: Vec<u8> = (|st: &mut TestStdioState| -> Vec<u8>  {
let left = st.stdin.len() as u64 - st.pos;
let cap = if st.chunk_idx < st.chunk_lens.len() as u64 {
let chunk_cap = st.chunk_lens[st.chunk_idx as usize];
st.chunk_idx += 1;
max_bytes.min(chunk_cap)
} else {
max_bytes
};
let stop = st.pos + left.min(cap);
let piece = st.stdin[st.pos as usize..stop as usize].to_vec();
st.pos = stop;
piece
})(&mut *state.lock());
rt::push_bytes(into, &got);
got.len() as u64
}

pub struct TestStdioTapeMem {
state: std::sync::Arc<rt::sync::Mutex<TestStdioState>>,
}
impl TestStdioTapeMem {
pub fn provide() -> rt::service::Provided {
let state = std::sync::Arc::new(rt::sync::Mutex::new(TestStdioState { stdin: Vec::new(), pos: 0, chunk_lens: Vec::new(), chunk_idx: 0, out_raw: Vec::new(), write_lens: Vec::new(), err_raw: Vec::new() }));
let layer = std::sync::Arc::new(Self { state });
TEST_STDIO_TAPE.provide(layer)
}
}
impl TestStdioTape for TestStdioTapeMem {
fn feed(&self, data: &[u8]) {
(|st: &mut TestStdioState| st.stdin.extend_from_slice(data))(&mut *self.state.lock());
}
fn feed_chunked(&self, data: &[u8], lens: &[u64]) {
(|st: &mut TestStdioState| -> ()  {
st.stdin.extend_from_slice(data);
for &n in lens.iter() {
st.chunk_lens.push(n);
}
})(&mut *self.state.lock());
}
fn take_out(&self) -> Bytes {
let got = (|st: &mut TestStdioState| std::mem::take(&mut st.out_raw))(&mut *self.state.lock());
got
}
fn take_write_lens(&self) -> Vec<u64> {
(|st: &mut TestStdioState| std::mem::take(&mut st.write_lens))(&mut *self.state.lock())
}
fn take_err(&self) -> Bytes {
let got = (|st: &mut TestStdioState| std::mem::take(&mut st.err_raw))(&mut *self.state.lock());
got
}
fn take_unread(&self) -> Vec<u8> {
(|st: &mut TestStdioState| st.stdin[st.pos as usize..st.stdin.len()].to_vec())(&mut *self.state.lock())
}
fn read_in(&self, into: &mut Bytes) -> Result<u64, IoError> {
Ok(read_tape_max(&self.state, rt::sys::READ_SPARE, into))
}
fn read_in_max(&self, max_bytes: u64, into: &mut Bytes) -> Result<u64, IoError> {
if max_bytes == 0 {
Ok(0)
} else {
Ok(read_tape_max(&self.state, max_bytes.min(rt::sys::READ_SPARE), into))
}
}
fn write_out(&self, data: &[u8]) -> Result<(), IoError> {
(|st: &mut TestStdioState| -> ()  {
st.out_raw.extend_from_slice(data);
st.write_lens.push(data.len() as u64);
})(&mut *self.state.lock());
Ok(())
}
fn write_err(&self, data: &[u8]) -> Result<(), IoError> {
(|st: &mut TestStdioState| st.err_raw.extend_from_slice(data))(&mut *self.state.lock());
Ok(())
}
fn eprintln(&self, s: &str) {
(|st: &mut TestStdioState| push_err_line(&mut st.err_raw, s))(&mut *self.state.lock());
}
}

pub struct TestStdio;
impl TestStdio {
pub fn provide() -> rt::service::Provided {
rt::sys::STDIO.provide_fixed(&(&Self as &dyn rt::sys::Stdio))
}
}
impl rt::sys::Stdio for TestStdio {
fn read_in(&self, into: &mut Bytes) -> Result<u64, IoError> {
test_stdio_tape::read_in(into)
}
fn write_out(&self, data: &[u8]) -> Result<(), IoError> {
test_stdio_tape::write_out(data)
}
fn write_err_bytes(&self, data: &[u8]) -> Result<(), IoError> {
test_stdio_tape::write_err(data)
}
fn eprintln(&self, s: &str) {
test_stdio_tape::eprintln(s);
}
fn is_tty(&self, _fd: i32) -> bool {
false
}
fn read_in_max(&self, into: &mut Bytes, max_bytes: u64) -> Result<u64, IoError> {
test_stdio_tape::read_in_max(max_bytes, into)
}
}

pub struct TestSedHost;
impl TestSedHost {
pub fn provide() -> rt::service::Provided {
SED_HOST.provide_fixed(&(&Self as &dyn SedHost))
}
}
impl SedHost for TestSedHost {
fn write_err(&self, data: &[u8]) -> Result<(), IoError> {
test_stdio_tape::write_err(data)
}
fn chmod_temp(&self, _fd: Fd, _mode: u32) {
}
}

pub struct FailErrSedHost;
impl FailErrSedHost {
pub fn provide() -> rt::service::Provided {
SED_HOST.provide_fixed(&(&Self as &dyn SedHost))
}
}
impl SedHost for FailErrSedHost {
fn write_err(&self, _data: &[u8]) -> Result<(), IoError> {
Err(rt::sys::io_of(libc::ENOSPC, "<stderr>"))
}
fn chmod_temp(&self, _fd: Fd, _mode: u32) {
}
}

pub struct FailReadStdio;
impl FailReadStdio {
pub fn provide() -> rt::service::Provided {
rt::sys::STDIO.provide_fixed(&(&Self as &dyn rt::sys::Stdio))
}
}
impl rt::sys::Stdio for FailReadStdio {
fn read_in(&self, _into: &mut Bytes) -> Result<u64, IoError> {
Err(rt::sys::io_of(libc::EIO, "<stdin>"))
}
fn write_out(&self, _data: &[u8]) -> Result<(), IoError> {
Ok(())
}
fn write_err_bytes(&self, _data: &[u8]) -> Result<(), IoError> {
Ok(())
}
fn eprintln(&self, _s: &str) {
}
fn is_tty(&self, _fd: i32) -> bool {
false
}
fn read_in_max(&self, _into: &mut Bytes, max_bytes: u64) -> Result<u64, IoError> {
if max_bytes == 0 {
return Ok(0);
}
Err(rt::sys::io_of(libc::EIO, "<stdin>"))
}
}

pub trait LockstepTape: Send + Sync {
fn setup(&self, chunks: &[Str], watch_path: &str, fault: WriteFault) {
rt::service::undefined("LockstepTape.setup")
}
fn note_open(&self, path: &str, raw: i32) {
rt::service::undefined("LockstepTape.note_open")
}
fn note_write(&self, raw: i32, data: &[u8]) {
rt::service::undefined("LockstepTape.note_write")
}
fn note_close(&self, raw: i32) {
rt::service::undefined("LockstepTape.note_close")
}
fn record_and_read(&self, max_bytes: u64, into: &mut Bytes) -> u64 {
rt::service::undefined("LockstepTape.record_and_read")
}
fn write_out(&self, data: &[u8]) -> Result<(), IoError> {
rt::service::undefined("LockstepTape.write_out")
}
fn finish(&self) -> LockstepResult {
rt::service::undefined("LockstepTape.finish")
}
}
pub static LOCKSTEP_TAPE: rt::service::Service<dyn LockstepTape> = rt::service::Service::new();
pub mod lockstep_tape {
use super::*;
pub fn setup(chunks: &[Str], watch_path: &str, fault: WriteFault) {
match LOCKSTEP_TAPE.active() {
Some(layer) => layer.setup(chunks, watch_path, fault),
None => LOCKSTEP_TAPE.required("LockstepTape").setup(chunks, watch_path, fault),
}
}
pub fn note_open(path: &str, raw: i32) {
match LOCKSTEP_TAPE.active() {
Some(layer) => layer.note_open(path, raw),
None => LOCKSTEP_TAPE.required("LockstepTape").note_open(path, raw),
}
}
pub fn note_write(raw: i32, data: &[u8]) {
match LOCKSTEP_TAPE.active() {
Some(layer) => layer.note_write(raw, data),
None => LOCKSTEP_TAPE.required("LockstepTape").note_write(raw, data),
}
}
pub fn note_close(raw: i32) {
match LOCKSTEP_TAPE.active() {
Some(layer) => layer.note_close(raw),
None => LOCKSTEP_TAPE.required("LockstepTape").note_close(raw),
}
}
pub fn record_and_read(max_bytes: u64, into: &mut Bytes) -> u64 {
match LOCKSTEP_TAPE.active() {
Some(layer) => layer.record_and_read(max_bytes, into),
None => LOCKSTEP_TAPE.required("LockstepTape").record_and_read(max_bytes, into),
}
}
pub fn write_out(data: &[u8]) -> Result<(), IoError> {
match LOCKSTEP_TAPE.active() {
Some(layer) => layer.write_out(data),
None => LOCKSTEP_TAPE.required("LockstepTape").write_out(data),
}
}
pub fn finish() -> LockstepResult {
match LOCKSTEP_TAPE.active() {
Some(layer) => layer.finish(),
None => LOCKSTEP_TAPE.required("LockstepTape").finish(),
}
}
}

pub struct LockstepTapeMem {
state: std::sync::Arc<rt::sync::Mutex<LockstepState>>,
}
impl LockstepTapeMem {
pub fn provide() -> rt::service::Provided {
let state = std::sync::Arc::new(rt::sync::Mutex::new(LockstepState { chunks: Vec::new(), chunk_index: 0, chunk_offset: 0, read_idx: 0, write_count: 0, max_write: 0, out_raw: Vec::new(), snapshots: Vec::new(), file_snapshots: Vec::new(), watch_path: Str::new(), watch_fds: Vec::new(), watch_file: Vec::new(), fault: WriteFault::None }));
let layer = std::sync::Arc::new(Self { state });
LOCKSTEP_TAPE.provide(layer)
}
}
impl LockstepTape for LockstepTapeMem {
fn setup(&self, chunks: &[Str], watch_path: &str, fault: WriteFault) {
(|st: &mut LockstepState| -> ()  {
st.chunks = chunks.to_vec();
st.watch_path = rt::owned(&watch_path);
st.fault = fault;
})(&mut *self.state.lock());
}
fn note_open(&self, path: &str, raw: i32) {
(|st: &mut LockstepState| if !st.watch_path.is_empty() && *path == st.watch_path {
st.watch_fds.push(raw);
})(&mut *self.state.lock());
}
fn note_write(&self, raw: i32, data: &[u8]) {
(|st: &mut LockstepState| -> ()  {
for &fd in (&st.watch_fds).iter() {
if fd == raw {
st.watch_file.extend_from_slice(data);
break;
}
}
})(&mut *self.state.lock());
}
fn note_close(&self, raw: i32) {
(|st: &mut LockstepState| -> ()  {
let mut kept: Vec<i32> = Vec::new();
for &fd in (&st.watch_fds).iter() {
if fd != raw {
kept.push(fd);
}
}
st.watch_fds = kept;
})(&mut *self.state.lock());
}
fn record_and_read(&self, max_bytes: u64, into: &mut Bytes) -> u64 {
if max_bytes == 0 {
return 0;
}
let piece: Vec<u8> = (|st: &mut LockstepState| {
if st.chunk_offset == 0 {
st.snapshots.push(rt::text::from_utf8_lossy(&st.out_raw));
st.file_snapshots.push(rt::text::from_utf8_lossy(&st.watch_file));
st.read_idx += 1;
}
if st.chunk_index >= st.chunks.len() as u64 {
Vec::new()
} else {
let raw = st.chunks[st.chunk_index as usize].as_bytes();
let start = st.chunk_offset;
let stop = start + (raw.len() as u64 - start).min(max_bytes);
let part = (&raw[start as usize..stop as usize]).to_vec();
if stop >= raw.len() as u64 {
st.chunk_index += 1;
st.chunk_offset = 0;
} else {
st.chunk_offset = stop;
}
part
}
})(&mut *self.state.lock());
if !piece.is_empty() {
rt::push_bytes(into, &piece);
}
piece.len() as u64
}
fn write_out(&self, data: &[u8]) -> Result<(), IoError> {
let hit: Option<IoError> = (|st: &mut LockstepState| {
st.write_count += 1;
st.max_write = st.max_write.max(data.len() as u64);
match st.fault {
WriteFault::None => {
st.out_raw.extend_from_slice(data);
None
},
WriteFault::BrokenPipe => Some(rt::sys::io(IoKind::BrokenPipe, "<stdout>")),
WriteFault::BrokenAfter(limit) => {
if st.out_raw.len() as u64 + data.len() as u64 > limit {
Some(rt::sys::io(IoKind::BrokenPipe, "<stdout>"))
} else {
st.out_raw.extend_from_slice(data);
None
}
},
WriteFault::Full => Some(rt::sys::io_of(libc::ENOSPC, "<stdout>")),
}
})(&mut *self.state.lock());
if let Some(err) = &hit {
return Err(err.clone());
};
Ok(())
}
fn finish(&self) -> LockstepResult {
(|st: &mut LockstepState| LockstepResult { code: 0, out_text: rt::text::from_utf8_lossy(&st.out_raw), snaps: std::mem::take(&mut st.snapshots), file_snaps: std::mem::take(&mut st.file_snapshots), reads: st.read_idx, writes: st.write_count, max_write: st.max_write })(&mut *self.state.lock())
}
}

pub struct LockstepStdio;
impl LockstepStdio {
pub fn provide() -> rt::service::Provided {
rt::sys::STDIO.provide_fixed(&(&Self as &dyn rt::sys::Stdio))
}
}
impl rt::sys::Stdio for LockstepStdio {
fn read_in(&self, into: &mut Bytes) -> Result<u64, IoError> {
Ok(lockstep_tape::record_and_read(u64::MAX, into))
}
fn write_out(&self, data: &[u8]) -> Result<(), IoError> {
lockstep_tape::write_out(data)
}
fn write_err_bytes(&self, _data: &[u8]) -> Result<(), IoError> {
Ok(())
}
fn eprintln(&self, _s: &str) {
}
fn is_tty(&self, _fd: i32) -> bool {
false
}
fn read_in_max(&self, into: &mut Bytes, max_bytes: u64) -> Result<u64, IoError> {
Ok(lockstep_tape::record_and_read(max_bytes, into))
}
}

pub struct LockstepFs;
impl LockstepFs {
pub fn provide() -> rt::service::Provided {
rt::sys::FS.provide_fixed(&(&Self as &dyn rt::sys::Fs))
}
}
impl rt::sys::Fs for LockstepFs {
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
/// The metadata of the file open as `fd` (`fstat`), in the shape `stat` answers for a path.
/// A caller can compare its file_id with the path's without closing the descriptor.
fn stat_fd(&self, fd: Fd) -> Result<Stat, IoError> {
rt::sys::fs::stat_fd(fd)
}
/// Initial byte reservation hint (at most `READ_BACKED_PREALLOC_CAP`) for
/// [[std.sys.Fs.read_regular_bounded_fd]] on regular files larger than `READ_PREALLOC_CAP`.
/// Defaults to `READ_PREALLOC_CAP` (and `priv` keeps it out of the public surface and implicit
/// `..` forwarding); [[std.sys.SystemFs]] answers the block-backed `fstat` hint.
fn read_prealloc_fd(&self, _fd: Fd) -> u64 {
rt::sys::fs::read_prealloc_fd(_fd)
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
fn open(&self, path: &str, how: OpenHow) -> Result<Fd, IoError> {
let fd = rt::sys::fs::open(path, how)?;
if !matches!(how, OpenHow::Read) {
lockstep_tape::note_open(path, fd.raw);
}
Ok(fd)
}
/// Reads once from `fd` onto the end of `into` (`std.bytes.Bytes.read_from_fd`): how many
/// bytes landed, `0` at end of file.
fn read_some(&self, fd: Fd, into: &mut Bytes) -> Result<u64, IoError> {
rt::sys::fs::read_some(fd, into)
}
fn write_all(&self, fd: Fd, data: &[u8]) -> Result<(), IoError> {
rt::sys::fs::write_all(fd, data)?;
lockstep_tape::note_write(fd.raw, data);
Ok(())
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
lockstep_tape::note_close(fd.raw);
rt::sys::fs::close(fd)
}
fn open_mode_os(&self, path: &OsPath, how: OpenHow, mode: u32) -> Result<Fd, IoError> {
let fd = rt::sys::fs::open_mode_os(path, how, mode)?;
if !matches!(how, OpenHow::Read) {
lockstep_tape::note_open(&path.to_str_lossy(), fd.raw);
}
Ok(fd)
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
/// Metadata for lossless `OsPath` `path` following symbolic links (`stat`).
fn stat_follow_os(&self, path: &OsPath) -> Result<Stat, IoError> {
rt::sys::fs::stat_follow_os(path)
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

pub struct BsedStatModeFs {
mode: u16,
}
impl BsedStatModeFs {
pub fn provide(mode: u16) -> rt::service::Provided {
let layer = std::sync::Arc::new(Self { mode });
rt::sys::FS.provide(layer)
}
}
impl rt::sys::Fs for BsedStatModeFs {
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
rt::sys::fs::stat_fd(fd)
}
fn read_prealloc_fd(&self, _fd: Fd) -> u64 {
rt::sys::fs::read_prealloc_fd(_fd)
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
/// Opens `path` as `how` asks (permission bits `0644` when it creates the file). The
/// descriptor is close-on-exec, and `close` is the only way to give it back.
fn open(&self, path: &str, how: OpenHow) -> Result<Fd, IoError> {
rt::sys::fs::open(path, how)
}
fn read_some(&self, fd: Fd, into: &mut Bytes) -> Result<u64, IoError> {
rt::sys::fs::read_some(fd, into)
}
/// Writes all of `bytes` to `fd`.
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
/// Opens lossless `OsPath` `path` as `how` asks with explicit POSIX permission bits `mode`
/// when creating a new file (ignored on virtual/in-memory layers).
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
let mut st = rt::sys::fs::stat_follow_os(path)?;
st.mode = self.mode;
Ok(st)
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

pub trait BsedChmodLog: Send + Sync {
fn take_modes(&self) -> Vec<u32> {
rt::service::undefined("BsedChmodLog.take_modes")
}
}
pub static BSED_CHMOD_LOG: rt::service::Service<dyn BsedChmodLog> = rt::service::Service::new();
pub mod bsed_chmod_log {
use super::*;
pub fn take_modes() -> Vec<u32> {
match BSED_CHMOD_LOG.active() {
Some(layer) => layer.take_modes(),
None => BSED_CHMOD_LOG.required("BsedChmodLog").take_modes(),
}
}
}

pub struct BsedRecordChmodHost {
modes: std::sync::Arc<rt::sync::Mutex<Vec<u32>>>,
}
impl BsedRecordChmodHost {
pub fn provide() -> (rt::service::Provided, rt::service::Provided) {
let modes = std::sync::Arc::new(rt::sync::Mutex::new(Vec::new()));
let layer = std::sync::Arc::new(Self { modes });
let guard_0 = SED_HOST.provide(layer.clone());
let guard_1 = BSED_CHMOD_LOG.provide(layer);
(guard_1, guard_0)
}
}
impl SedHost for BsedRecordChmodHost {
fn write_err(&self, _data: &[u8]) -> Result<(), IoError> {
Ok(())
}
fn chmod_temp(&self, _fd: Fd, mode: u32) {
(|st: &mut Vec<u32>| st.push(mode))(&mut *self.modes.lock());
}
}
impl BsedChmodLog for BsedRecordChmodHost {
fn take_modes(&self) -> Vec<u32> {
(|st: &mut Vec<u32>| std::mem::take(st))(&mut *self.modes.lock())
}
}

#[derive(Clone, Debug)]
pub(crate) enum SyncProbeFault {
None,
Write,
Sync,
Close,
RenameAt(u64),
RenameFrom(u64),
SyncDir(Str),
}

#[derive(Clone, Debug)]
pub(crate) struct SyncProbeState {
pub(crate) tmp_fd: Option<i32>,
pub(crate) renames: u64,
pub(crate) events: Vec<Str>,
}

/// Allocates a fresh shared event log for `SyncProbeFs`.
pub(crate) fn new_sync_log() -> std::sync::Arc<rt::sync::Mutex<SyncProbeState>> {
std::sync::Arc::new(rt::sync::Mutex::new(SyncProbeState { tmp_fd: None, renames: 0, events: Vec::new() }))
}

/// Drains recorded events from `log`, collapsing consecutive `"write"` entries into one.
pub(crate) fn take_sync_events(log: &std::sync::Arc<rt::sync::Mutex<SyncProbeState>>) -> Vec<Str> {
let raw = (|st: &mut SyncProbeState| std::mem::take(&mut st.events))(&mut *log.lock());
let mut out: Vec<Str> = Vec::new();
for ev in (&raw).iter() {
if ev == "write" && !out.is_empty() && out[out.len() - 1] == "write" {
continue;
}
out.push(rt::owned(&ev));
}
out
}

pub struct SyncProbeFs {
state: std::sync::Arc<rt::sync::Mutex<SyncProbeState>>,
fault: SyncProbeFault,
}
impl SyncProbeFs {
pub fn provide(state: std::sync::Arc<rt::sync::Mutex<SyncProbeState>>, fault: SyncProbeFault) -> rt::service::Provided {
let layer = std::sync::Arc::new(Self { state, fault });
rt::sys::FS.provide(layer)
}
}
impl rt::sys::Fs for SyncProbeFs {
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
rt::sys::fs::stat_fd(fd)
}
fn read_prealloc_fd(&self, _fd: Fd) -> u64 {
rt::sys::fs::read_prealloc_fd(_fd)
}
fn remove(&self, path: &str) -> Result<(), IoError> {
rt::sys::fs::remove(path)
}
fn rename(&self, from: &str, to: &str) -> Result<(), IoError> {
let call = (|st: &mut SyncProbeState| -> u64  {
st.renames += 1;
st.events.push(Str::lit("rename"));
st.renames
})(&mut *self.state.lock());
let fail_rename = match &self.fault {
SyncProbeFault::RenameAt(target_call) => call == *target_call,
SyncProbeFault::RenameFrom(first_call) => call >= *first_call,
SyncProbeFault::None | SyncProbeFault::Write | SyncProbeFault::Sync | SyncProbeFault::Close | SyncProbeFault::SyncDir(..) => false,
};
if fail_rename {
return Err(rt::sys::io_of(libc::EIO, from));
}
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
fn write_all(&self, fd: Fd, data: &[u8]) -> Result<(), IoError> {
let raw = fd.raw;
let is_tmp = (|st: &mut SyncProbeState| if let Some(t) = st.tmp_fd && t == raw {
st.events.push(Str::lit("write"));
true
} else {
false
})(&mut *self.state.lock());
if is_tmp && matches!(self.fault, SyncProbeFault::Write) {
return Err(rt::sys::io_of(libc::EIO, ""));
}
rt::sys::fs::write_all(fd, data)
}
fn sync(&self, fd: Fd, how: SyncMode) -> Result<(), IoError> {
let raw = fd.raw;
let label = match how {
SyncMode::Stable => Str::lit("sync:stable"),
SyncMode::Ordered => Str::lit("sync:ordered"),
};
let is_tmp = (|st: &mut SyncProbeState| if let Some(t) = st.tmp_fd && t == raw {
st.events.push(label.clone());
true
} else {
false
})(&mut *self.state.lock());
if is_tmp && matches!(self.fault, SyncProbeFault::Sync) {
return Err(rt::sys::io_of(libc::EIO, ""));
}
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
let raw = fd.raw;
let is_tmp = (|st: &mut SyncProbeState| if let Some(t) = st.tmp_fd && t == raw {
st.events.push(Str::lit("close"));
st.tmp_fd = None;
true
} else {
false
})(&mut *self.state.lock());
rt::sys::fs::close(fd)?;
if is_tmp && matches!(self.fault, SyncProbeFault::Close) {
return Err(rt::sys::io_of(libc::EIO, ""));
};
Ok(())
}
fn open_mode_os(&self, path: &OsPath, how: OpenHow, mode: u32) -> Result<Fd, IoError> {
let fd = rt::sys::fs::open_mode_os(path, how, mode)?;
if path.display_safe().contains(".heme-tmp-") {
let raw = fd.raw;
(|st: &mut SyncProbeState| -> ()  {
st.tmp_fd = Some(raw);
})(&mut *self.state.lock());
}
Ok(fd)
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
let shown = dir.display_safe();
(|st: &mut SyncProbeState| st.events.push(rt::text(&[&"sync_dir:", &shown])))(&mut *self.state.lock());
if let SyncProbeFault::SyncDir(target) = &self.fault && *target == shown {
return Err(rt::sys::io_of(libc::EIO, &shown));
}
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

/// Runs `exec_in_fs(words, "")` under `SyncProbeFs(fault)` and returns `(code, err, events)`.
pub(crate) fn run_sync_probe(fault: &SyncProbeFault, words: &[Str]) -> Result<(u8, Str, Vec<Str>), Malformed> {
let log = new_sync_log();
let mut log_scope = Scoped::new(log, drop);
let log = &mut *log_scope;
let (code, _, err) = {
let _layer_21 = SyncProbeFs::provide(log.clone(), fault.clone());

exec_in_fs(words, "")?
};
Ok((code, err, take_sync_events(log)))
}

pub struct CutTarget {
flag: Str,
script: Str,
before: Str,
after: Str,
backup_path: Option<Str>,
}
impl CutTarget {
pub fn provide(flag: Str, script: Str, before: Str, after: Str, backup_path: Option<Str>) -> rt::service::Provided {
let layer = std::sync::Arc::new(Self { flag, script, before, after, backup_path });
rt::sim::CUT_SWEEP_TARGET.provide(layer)
}
}
impl rt::sim::CutSweepTarget for CutTarget {
fn setup(&self) -> Result<(), IoError> {
rt::sys::fs::make_dir_all("/work")?;
if let Some(bp) = &self.backup_path && bp.starts_with("/bak/") {
rt::sys::fs::make_dir_all("/bak/work")?;
}
rt::sys::fs::write("/work/n.txt", &self.before.as_bytes().to_vec())
}
fn run(&self) -> Result<(), IoError> {
let code = {
let _layer_23 = rt::sys::env::Test::provide();

match 'try_22: {
let (c, _, _) = match exec_in_fs(&[self.flag.clone(), self.script.clone(), Str::lit("/work/n.txt")], "") { Ok(v) => v, Err(e) => break 'try_22 Err(e) };
Ok(c)
} { Ok(v) => v, Err(Malformed { .. }) => 2, }
};
if code != 0 {
return Err(rt::sys::io_of(libc::EIO, "/work/n.txt"));
};
Ok(())
}
fn verify(&self) -> Result<bool, IoError> {
let want_before = self.before.as_bytes().to_vec();
if rt::sys::fs::exists("/work/n.txt")? {
let got = rt::sys::fs::read("/work/n.txt")?;
if got == want_before {
return Ok(true);
}
if got == self.after.as_bytes().to_vec() {
let Some(bp) = &self.backup_path else {
return Ok(true);
};
return Ok(rt::sys::fs::exists(bp)? && rt::sys::fs::read(bp)? == want_before);
}
return Ok(false);
}
if let Some(bp) = &self.backup_path && rt::sys::fs::exists(bp)? {
return Ok(rt::sys::fs::read(bp)? == want_before);
}
Ok(false)
}
}

pub(crate) fn exec_bytes_full(raw_args: &Vec<Bytes>, stdin_bytes: &[u8], chunk_lens: &[u64]) -> ExecBytes {
{
let _layer_24 = TestStdioTapeMem::provide();
let _layer_25 = TestStdio::provide();
let _layer_26 = TestSedHost::provide();

if !chunk_lens.is_empty() {
test_stdio_tape::feed_chunked(stdin_bytes, chunk_lens);
} else if !stdin_bytes.is_empty() {
test_stdio_tape::feed(stdin_bytes);
}
let code = exec_raw_words_hosted(raw_args);
ExecBytes { code, out_buf: test_stdio_tape::take_out(), err_buf: test_stdio_tape::take_err(), write_lens: test_stdio_tape::take_write_lens() }
}
}

pub(crate) fn exec_raw_in_fs(raw_args: &Vec<Bytes>, stdin_text: &str) -> Result<(u8, Str, Str), Malformed> {
let no_chunks: [u64; 0] = [];
let ExecBytes { code, out_buf, err_buf, write_lens: _ } = exec_bytes_full(raw_args, stdin_text.as_bytes(), &no_chunks);
Ok((code, rt::bytes_into_str(out_buf)?, rt::bytes_into_str(err_buf)?))
}

pub(crate) fn exec_in_fs(words: &[Str], stdin_text: &str) -> Result<(u8, Str, Str), Malformed> {
exec_raw_in_fs(&raw_words(words), stdin_text)
}

pub(crate) fn exec_hermetic(words: &[Str], stdin_text: &str) -> Result<(u8, Str, Str), Malformed> {
{
let _layer_27 = rt::sys::MemFs::provide();
let _layer_28 = rt::sys::env::Test::provide();

exec_in_fs(words, stdin_text)
}
}

pub(crate) fn exec_counted(words: &[Str], stdin_text: &str) -> Result<(u8, Str, Str, Vec<u64>), Malformed> {
{
let _layer_29 = rt::sys::MemFs::provide();
let _layer_30 = rt::sys::env::Test::provide();

let no_chunks: [u64; 0] = [];
let ExecBytes { code, out_buf, err_buf, write_lens } = exec_bytes_full(&raw_words(words), stdin_text.as_bytes(), &no_chunks);
Ok((code, rt::bytes_into_str(out_buf)?, rt::bytes_into_str(err_buf)?, write_lens))
}
}

pub(crate) fn run_lockstep(words: &[Str], chunks: &[Str], watch_path: &str, fault: WriteFault) -> LockstepResult {
{
let _layer_32 = LockstepTapeMem::provide();
let _layer_33 = LockstepStdio::provide();
let _layer_34 = NullSedHost::provide();

lockstep_tape::setup(chunks, watch_path, fault);
let code = if !watch_path.is_empty() {
{
let _layer_31 = LockstepFs::provide();

exec_raw_words_hosted(&raw_words(words))
}
} else {
exec_raw_words_hosted(&raw_words(words))
};
let mut res = lockstep_tape::finish();
res.code = code;
res
}
}

pub(crate) fn assert_sed(script: &str, input: &str, want: &str, cfg: &CliConfig) -> Result<(), SedError> {
assert_eq!(&*run_vm_str(script, input, cfg)?, AsRef::<str>::as_ref(&want));
Ok(())
}

pub(crate) fn assert_sed_cases(cases: &[(Str, Str, Str)], cfg: &CliConfig) -> Result<(), SedError> {
for (script, input, want) in cases.iter() {
assert_eq!(&*run_vm_str(script, input, cfg)?, AsRef::<str>::as_ref(&want));
}
Ok(())
}

pub(crate) fn assert_sed_mode_cases(cases: &[(SedMode, Str, Str, Str)]) -> Result<(), SedError> {
for (mode, script, input, want) in cases.iter() {
assert_eq!(&*run_vm_str(script, input, &mode_cfg(*mode))?, AsRef::<str>::as_ref(&want));
}
Ok(())
}

pub(crate) fn assert_sed_both_modes(cases: &[(Str, Str, Str)]) -> Result<(), SedError> {
for (script, input, want) in cases.iter() {
assert_eq!(&*run_vm_str(script, input, &CliConfig { quiet: false, dialect: RegexDialect::Bre, in_place: None, mode: RunMode::Combined, sep: LineSep::Newline, buffering: Buffering::Buffered, posix: false, line_wrap: 70, scripts: Vec::new(), files: Vec::new() })?, AsRef::<str>::as_ref(&want));
assert_eq!(&*run_vm_str(script, input, &CliConfig { posix: true, quiet: false, dialect: RegexDialect::Bre, in_place: None, mode: RunMode::Combined, sep: LineSep::Newline, buffering: Buffering::Buffered, line_wrap: 70, scripts: Vec::new(), files: Vec::new() })?, AsRef::<str>::as_ref(&want));
}
Ok(())
}

pub(crate) fn assert_sed_code(script: &str, input: &str, want_out: &str, want_code: u8, cfg: &CliConfig) -> Result<(), SedError> {
let (got, code) = run_vm_str_code(script, input, cfg)?;
assert_eq!(&*got, AsRef::<str>::as_ref(&want_out));
assert_eq!(code, want_code);
Ok(())
}

pub(crate) fn assert_sed_bytes(script: &str, input: &[u8], want: &[u8], cfg: &CliConfig) -> Result<(), SedError> {
let got = run_vm_raw(script, input, cfg)?;
assert!(&got == want);
Ok(())
}

pub(crate) fn assert_fast_matches_vm(script: &str, input: &[u8], cfg: &CliConfig) -> Result<(), SedError> {
let (fast_out, vm_out, handled) = run_fast_pair(script, input, cfg)?;
assert!(handled);
assert!(&fast_out == &vm_out);
Ok(())
}

pub(crate) fn assert_fast_eq(script: &str, input: &[u8], want: &[u8], cfg: &CliConfig) -> Result<(), SedError> {
let (fast_out, vm_out, handled) = run_fast_pair(script, input, cfg)?;
assert!(handled);
assert!(&fast_out == &vm_out);
assert!(&fast_out == want);
Ok(())
}

pub(crate) fn assert_parse_err(script: &str, cfg: &CliConfig) {
let msg = parse_err_msg(script, cfg);
assert!(!msg.is_empty());
assert!(msg != "bad-code");
}

pub(crate) fn assert_parse_err_exact(script: &str, cfg: &CliConfig, want: &str) {
assert_eq!(&*parse_err_msg(script, cfg), AsRef::<str>::as_ref(&want));
}

pub(crate) fn assert_parse_ok(script: &str, cfg: &CliConfig) {
assert_eq!(&*parse_err_msg(script, cfg), "");
}

pub(crate) fn assert_cli_err(words: &[Str]) {
let failed = match 'try_38: {
let _ = match parse_cli(words, EnvPosix::Off) { Ok(v) => v, Err(e) => break 'try_38 Err(e) };
Ok(false)
} { Ok(v) => v, Err(SedError { code, msg }) => code == 2 && !msg.is_empty(), };
assert!(failed);
}

pub(crate) fn assert_exit2(words: &[Str], stdin_text: &str, needle: &str) -> Result<(), Malformed> {
let (code, out_text, err_text) = exec_hermetic(words, stdin_text)?;
assert_eq!(code, 2);
assert_eq!(&*out_text, "");
assert!(err_text.starts_with("hsed: "));
assert!(err_text.contains(needle));
Ok(())
}

pub(crate) fn assert_exec_ok(words: &[Str], stdin_text: &str, want_out: &str) -> Result<(), Malformed> {
let (code, out_text, err_text) = exec_hermetic(words, stdin_text)?;
assert_eq!(code, 0);
assert_eq!(&*err_text, "");
assert_eq!(&*out_text, AsRef::<str>::as_ref(&want_out));
Ok(())
}

pub(crate) fn assert_exec_in_fs_ok(words: &[Str], stdin_text: &str, want_out: &str) -> Result<(), Malformed> {
let (code, out_text, err_text) = exec_in_fs(words, stdin_text)?;
assert_eq!(code, 0);
assert_eq!(&*err_text, "");
assert_eq!(&*out_text, AsRef::<str>::as_ref(&want_out));
Ok(())
}

pub(crate) fn assert_exec_in_fs_err(words: &[Str], stdin_text: &str, want_code: u8, want_out: &str, needle: &str) -> Result<(), Malformed> {
let (code, out_text, err_text) = exec_in_fs(words, stdin_text)?;
assert_eq!(code, want_code);
assert_eq!(&*out_text, AsRef::<str>::as_ref(&want_out));
assert!(err_text.contains(needle));
Ok(())
}

pub(crate) fn assert_exec_bytes_stderr(words: &[Str], stdin_bytes: &[u8], want_err: &[u8]) {
let no_chunks: [u64; 0] = [];
let ExecBytes { code, out_buf, err_buf, write_lens: _ } = exec_bytes_full(&raw_words(words), stdin_bytes, &no_chunks);
assert_eq!(code, 0);
assert_eq!(out_buf.len() as u64, 0);
assert!(&err_buf == want_err);
}

pub(crate) fn assert_str_slice_eq(got: &[Str], want: &[Str]) {
assert_eq!(got.len() as u64, want.len() as u64);
assert!(got == want);
}

pub(crate) fn assert_default_cfg(cfg: &CliConfig, want_scripts: u64, want_files: u64) {
assert!(!cfg.quiet);
assert!(matches!(cfg.dialect, RegexDialect::Bre));
assert!(matches!(cfg.in_place, None));
assert!(matches!(cfg.mode, RunMode::Combined));
assert!(matches!(cfg.sep, LineSep::Newline));
assert!(matches!(cfg.buffering, Buffering::Buffered));
assert!(!cfg.posix);
assert_eq!(cfg.line_wrap, 70);
assert_eq!(cfg.scripts.len() as u64, want_scripts);
assert_eq!(cfg.files.len() as u64, want_files);
}

pub(crate) fn ref_find_icase(hay: &[u8], from: u64, needle: &[u8]) -> Option<u64> {
let n = needle.len() as u64;
if n == 0 {
return Some(from);
}
if from > hay.len() as u64 || n > hay.len() as u64 - from {
return None;
}
for pos in from..=(hay.len() as u64 - n) {
let matched = 'find_40: { for k in 0..n {
if hay[(pos + k) as usize].to_ascii_lowercase() != needle[k as usize].to_ascii_lowercase() {
break 'find_40 false;
}
}
true
 };
if matched {
return Some(pos);
}
}
None
}

pub(crate) fn ref_count_lines(data: &[u8], sep: u8) -> u64 {
if data.is_empty() {
return 0;
}
let mut count: u64 = 0;
for &b in data.iter() {
if b == sep {
count += 1;
}
}
if data[data.len() - 1] == sep {
count
} else {
count + 1
}
}

/// Returns the sole maximal contiguous run of equal nonzero wrapping deltas across `0..256`, or `.None` when there are zero or several.
pub(crate) fn classify_shift_runs(lut: [u8; 256]) -> Option<FastShift> {
let mut runs: Vec<FastShift> = Vec::new();
let mut active: Option<FastShift> = None;
for i in 0u64..256 {
let b = i as u8;
let d = lut[i as usize].wrapping_sub(b);
if d == 0 {
if let Some(cur) = active {
runs.push(cur);
active = None;
}
} else {
active = match active {
Some(cur) => {
if cur.delta == d {
Some(FastShift { lo: cur.lo, hi: b, delta: d })
} else {
runs.push(cur);
Some(FastShift { lo: b, hi: b, delta: d })
}
},
None => Some(FastShift { lo: b, hi: b, delta: d }),
};
}
}
if let Some(cur) = active {
runs.push(cur);
}
if runs.len() == 1 {
Some(runs[0])
} else {
None
}
}

pub(crate) fn ref_list_form(b: u8, dst: &mut [u8]) -> u64 {
if b == b'\\' {
dst[0] = b'\\';
dst[1] = b'\\';
return 2;
}
if b >= b' ' && b <= b'~' {
dst[0] = b;
return 1;
}
dst[0] = b'\\';
let esc: Option<u8> = match b {
0x07 => Some(b'a'),
0x08 => Some(b'b'),
b'\t' => Some(b't'),
b'\n' => Some(b'n'),
0x0b => Some(b'v'),
0x0c => Some(b'f'),
b'\r' => Some(b'r'),
_ => None,
};
match esc {
Some(ch) => {
dst[1] = ch;
2
},
None => {
dst[1] = b'0' + b / 64;
dst[2] = b'0' + (b / 8) % 8;
dst[3] = b'0' + b % 8;
4
},
}
}

pub(crate) fn fill_random_bytes(max_len: u64, dst: &mut Bytes, t: &mut Tape) {
let n = t.pick(max_len + 1);
dst.resize(n as usize, 0xaa);
let pool = *b"aAbBcCxX012 \t\n\r\x00\x80\xc0\xe0\xff";
for i in 0..n {
let choice = t.pick(pool.len() as u64 + 4);
dst[i as usize] = if choice < pool.len() as u64 {
pool[choice as usize]
} else {
t.pick(256) as u8
};
}
}

pub(crate) fn fill_ascii_lines(max_lines: u64, max_cols: u64, sep: u8, dst: &mut Bytes, t: &mut Tape) {
dst.clear();
let lines = t.pick(max_lines + 1);
let alpha = *b"aAbBcCxXyY012 ";
for li in 0..lines {
let cols = t.pick(max_cols + 1);
for _ in 0..cols {
rt::push_byte(dst, alpha[t.pick(alpha.len() as u64) as usize]);
}
if li + 1 < lines || t.pick(2) == 1 {
rt::push_byte(dst, sep);
}
}
}

pub(crate) fn pick_str(items: &[Str], t: &mut Tape) -> Str {
items[t.pick(items.len() as u64) as usize].clone()
}

pub(crate) fn push_err_line(dst: &mut Vec<u8>, s: &str) {
dst.extend_from_slice(s.as_bytes());
dst.push(b'\n');
}

pub(crate) fn make_decoy_buf(a_off: u64, a0: u8, a1: u8, a2: u8, b_off: u64, b0: u8, b1: u8, b2: u8) -> Bytes {
let mut buf = Bytes::new();
buf.resize(96, b'x');
buf[a_off as usize] = a0;
buf[(a_off + 1) as usize] = a1;
buf[(a_off + 2) as usize] = a2;
buf[b_off as usize] = b0;
buf[(b_off + 1) as usize] = b1;
buf[(b_off + 2) as usize] = b2;
buf
}

pub(crate) fn assert_counted(words: &[Str], stdin_text: &str, want_out: &str, want_lens: &[u64]) -> Result<(), Malformed> {
let (code, out_text, err_text, lens) = exec_counted(words, stdin_text)?;
assert_eq!(code, 0);
assert_eq!(&*err_text, "");
assert_eq!(&*out_text, AsRef::<str>::as_ref(&want_out));
assert!(&lens == want_lens);
Ok(())
}

pub(crate) fn assert_lockstep_snaps(words: &[Str], chunks: &[Str], want_out: &str, want_snaps: &[Str]) {
let res = run_lockstep(words, chunks, "", WriteFault::None);
assert_eq!(res.code, 0);
assert_eq!(&*res.out_text, AsRef::<str>::as_ref(&want_out));
assert_str_slice_eq(&res.snaps, want_snaps);
}

pub(crate) fn assert_lockstep_fault(words: &[Str], fault: WriteFault, want_code: u8, want_reads: u64) {
let res = run_lockstep(words, &[Str::lit("1\n"), Str::lit("2\n")], "", fault);
assert_eq!(res.code, want_code);
assert_eq!(res.reads, want_reads);
}

pub(crate) fn assert_lockstep_stop(words: &[Str], chunks: &[Str], fault: WriteFault, want_code: u8, want_out: &str, want_reads: u64, want_writes: u64, want_max: u64) {
let res = run_lockstep(words, chunks, "", fault);
assert_eq!(res.code, want_code);
assert_eq!(&*res.out_text, AsRef::<str>::as_ref(&want_out));
assert_eq!(res.reads, want_reads);
assert_eq!(res.writes, want_writes);
assert_eq!(res.max_write, want_max);
}

pub(crate) fn expect_prog_regex(script: &str, cfg: &CliConfig) -> Result<Program, SedError> {
let prog = parse_prog(script, cfg)?;
assert!(prog.regexes.len() >= 1);
Ok(prog)
}

pub(crate) fn assert_in_place_pair_code(script: &str, prefix: &str, in1: &str, in2: &str, want_code: u8, want1: &str, want2: &str) -> Result<(), rt::OneOf2<IoError, Malformed>> {
let f1 = rt::text(&[&prefix, &"1.txt"]);
let f2 = rt::text(&[&prefix, &"2.txt"]);
rt::sys::write_text(&f1, in1).map_err(rt::OneOf2::A)?;
rt::sys::write_text(&f2, in2).map_err(rt::OneOf2::A)?;
let (code, out_text, err_text) = exec_in_fs(&[Str::lit("-i"), rt::owned(&script), f1.clone(), f2.clone()], "").map_err(rt::OneOf2::B)?;
assert_eq!(code, want_code);
assert_eq!(&*out_text, "");
assert_eq!(&*err_text, "");
assert_eq!(&*rt::sys::fs::read_text(&f1)?, AsRef::<str>::as_ref(&want1));
assert_eq!(&*rt::sys::fs::read_text(&f2)?, AsRef::<str>::as_ref(&want2));
Ok(())
}

pub(crate) fn assert_in_place_pair(script: &str, tag: &str, in1: &str, in2: &str, want1: &str, want2: &str) -> Result<(), rt::OneOf2<IoError, Malformed>> {
assert_in_place_pair_code(script, &rt::text(&[&"/re/", &tag]), in1, in2, 0, want1, want2)
}

pub(crate) fn assert_mode_forward(path: &str, raw_mode: u16, want: Option<u32>) -> Result<(), SedError> {
{
let _layer_47 = BsedStatModeFs::provide(raw_mode);
let _layer_48 = BsedRecordChmodHost::provide();

let InPlaceOpen { target, out: tmp_out } = InPlaceTarget::begin(path, "", Buffering::Buffered)?;
assert!(target.tmp_path != *path);
tmp_out.close_quiet();
target.abort();
let modes = bsed_chmod_log::take_modes();
match want {
None => { { assert_eq!(modes.len() as u64, 0); }; Ok(()) },
Some(bits) => {
assert_eq!(modes.len() as u64, 1);
assert_eq!(modes[0], bits);
Ok(())
},
}
}
}

// Data-driven contract tables
pub(crate) const INVALID_LINE_LEN_PAIR: [&str; 8] = ["", "abc", "10abc", "12abc", "-1", "+10", " 10", "10 "];

pub(crate) const INVALID_LINE_LEN_SINGLE: [&str; 9] = ["--line-length=", "-labc", "--line-length=abc", "-l12abc", "-l10x", "--line-length=70px", "--line-length=-5", "--line-length=+70", "--line-length=12.5"];

pub(crate) const SCRIPT_SYNTAX_ERRS: [(&str, &str); 38] = [("s/a/b", "unterminated `s' command"), ("s", "unterminated `s' command"), ("y/a/b", "unterminated `y' command"), ("y/ab/c/", "different lengths"), ("s/a/b/0", "may not be zero"), ("s/a/b/gg", "multiple `g' options"), ("s/a/b/1 2", "multiple number options"), ("s/a/b/2g3", "multiple number options"), ("s/a/b/Z", "unknown option to `s'"), ("s//b/I", "cannot specify modifiers on empty regexp"), ("//Ip", "cannot specify modifiers on empty regexp"), ("s/a/\\1/", "invalid reference"), ("/abc", "unterminated address regex"), ("\\", "unterminated address regex"), ("0p", "invalid usage of line address 0"), ("0,2p", "invalid usage of line address 0"), ("0~0p", "invalid usage of line address 0"), ("1,", "unexpected `,'"), ("1,+p", "unexpected `,'"), ("1,~p", "unexpected `,'"), ("1!!p", "multiple `!'s"), ("1", "missing command"), ("1#comment", "comments don't accept any addresses"), ("1:lbl", ": doesn't want any addresses"), (":", "lacks a label"), ("1,2q", "command only uses one address"), ("{p", "unmatched `{'"), ("}", "unexpected `}'"), ("{p;1}", "unexpected `}'"), ("p extra", "extra characters after command"), ("a", "expected \\ after"), ("r", "missing filename"), ("w", "missing filename"), ("s/a/b/w", "missing filename"), ("X", "unknown command"), ("//p", "no previous regular expression"), ("s//x/", "no previous regular expression"), ("s//x/g", "no previous regular expression")];

pub(crate) const BRE_PARSE_FAILS: [&str; 17] = ["s/a\\{3,1\\}/X/", "s/a\\{2,1\\}/X/", "s/a/\\1/", "s/\\(a\\)/\\2/", "s/a/b/0", "s/a/b/q", "s/a", "s/a/b", "y/ab/c/", "y/a/ab/", "0p", "0,5d", "0,2d", "0,2~0p", "0~0,2p", "1{p}2{p}", "1{p} 2{p}"];

pub(crate) const BRE_COMPILE_CASES: [(SedMode, &str, &str, &str); 29] = [(SedMode::Bre, "s/^\\(ab\\)\\+$/X/", "abab\n", "X\n"), (SedMode::Bre, "s/ab\\?c/X/", "ac\n", "X\n"), (SedMode::Bre, "s/a\\|b/X/g", "ab\n", "XX\n"), (SedMode::Bre, "s/\\(ab\\)\\{2\\}/X/", "ababab\n", "Xab\n"), (SedMode::Bre, "s/a+/X/g", "a+b+c\n", "Xb+c\n"), (SedMode::Bre, "s/(a)/[X]/", "(a)\n", "[X]\n"), (SedMode::Bre, "s/a|b/X/g", "a|b\n", "X\n"), (SedMode::Bre, "s/a{2}/X/", "a{2}\n", "X\n"), (SedMode::Bre, "s/a\\{2,3\\}/X/", "aaaaa\n", "Xaa\n"), (SedMode::Bre, "s/a\\{2,\\}/X/", "aaaa\n", "X\n"), (SedMode::Bre, "s/\\(^a\\)/X/", "aa\n", "Xa\n"), (SedMode::Bre, "s/\\(b$\\)/X/", "ab\n", "aX\n"), (SedMode::Bre, "s/\\(a^b\\)/X/", "a^b\n", "X\n"), (SedMode::Bre, "s/^b/X/", "ab\n", "ab\n"), (SedMode::Bre, "s/[]a]/X/g", "a]b\n", "XXb\n"), (SedMode::Bre, "s/[^]a]/X/g", "a]b\n", "a]X\n"), (SedMode::Ere, "s/a^b/X/", "a^b\n", "a^b\n"), (SedMode::Ere, "s/a$b/X/", "a$b\n", "a$b\n"), (SedMode::Ere, "s/x^y/X/", "x^y\n", "x^y\n"), (SedMode::Ere, "s/x$y/X/", "x$y\n", "x$y\n"), (SedMode::Ere, "s/^^/X/", "a\n", "Xa\n"), (SedMode::Ere, "s/$$/X/", "a\n", "aX\n"), (SedMode::Bre, "s/a^b/X/", "a^b\n", "X\n"), (SedMode::Bre, "s/a$b/X/", "a$b\n", "X\n"), (SedMode::Bre, "s/a\\{,\\}/X/", "aaaaa\n", "X\n"), (SedMode::Bre, "s/a\\{,3\\}/X/", "aaaaa\n", "Xaa\n"), (SedMode::Ere, "s/a{,}/X/g", "aaaaa\n", "X\n"), (SedMode::Ere, "s/a{,3}/X/g", "aaaaa\n", "XX\n"), (SedMode::Bre, "s/*a/X/", "*a\n", "X\n")];

pub(crate) const BRE_STAR_AND_BRACKET_CASES: [(&str, &str, &str); 31] = [("s/b\\*$/X/g", "ab.\n", "ab.\n"), ("s/b\\*$/X/", "ab*\n", "aX\n"), ("s/[ab]b\\*/[&]/g", "bba.xxcaca\n", "bba.xxcaca\n"), ("s/[ab]b\\*/[&]/g", "ab*bb*x\n", "[ab*][bb*]x\n"), ("s/\\(c\\)\\*\\*$/[&]/", "c**\n", "[c**]\n"), ("s/\\*/X/g", "a*b*c\n", "aXbXc\n"), ("/a\\*b/s/.*/HIT/", "a*b\nab\n", "HIT\nab\n"), ("s/a\\*\\*/X/", "a**b\nab\n", "Xb\nab\n"), ("/^\\*/s/.*/STAR/", "*hi\nhi\n", "STAR\nhi\n"), ("s/a\\*\\+/X/", "a***b\nab\n", "Xb\nab\n"), ("s/a\\**/X/", "a**b\nab\n", "Xb\nXb\n"), ("s/b\\+/X/", "abb\n", "aX\n"), ("s/b\\?/X/", "ab\n", "Xab\n"), ("s/[\\]/X/", "a\\b\n", "aXb\n"), ("s/[\\\\]/X/", "a\\b\n", "aXb\n"), ("s/[\\]]/X/", "a\\]b\n", "aXb\n"), ("s/[\\]]/X/", "a]b\n", "a]b\n"), ("s/[\\\\]]/X/", "a\\]b\n", "aXb\n"), ("s/[^^]/X/g", "a^b\n", "X^X\n"), ("s/[^^]]/X/", "a]b\n", "Xb\n"), ("s/[^^]]/X/", "a^]b\n", "a^]b\n"), ("s/[^]]/X/g", "a]b\n", "X]X\n"), ("s/[]]/X/g", "a]b\n", "aXb\n"), ("s/[\\^]/X/g", "a\\^b\n", "aXXb\n"), ("s/[\\/]/X/g", "a\\/b\n", "aXXb\n"), ("N;s/[\\n]/X/", "a\nb\n", "aXb\n"), ("s/[\\c]]/X/", "a\x1db\n", "aXb\n"), ("/[\\]/d", "a\\b\ncd\n", "cd\n"), ("/[^^]/d", "^\na\n", "^\n"), ("s/$*a/X/", "a\n$$a\n$*a\n", "X\nX\n$*X\n"), ("s/^$*a/X/", "a\n$$a\n$*a\n", "X\nX\n$*a\n")];

pub(crate) const STACKED_QUANT_CASES: [(SedMode, &str, &str, &str); 15] = [(SedMode::Ere, "s/(ab)+?/X/", "abab\n", "X\n"), (SedMode::Ere, "s/(ab)+?/X/", "abb\n", "Xb\n"), (SedMode::Ere, "s/(ab)+?/X/", "cd\n", "Xcd\n"), (SedMode::Ere, "s/(ab)+?/[\\1]/", "abab\n", "[ab]\n"), (SedMode::Ere, "s/(ab)+?/[\\1]/", "a\n", "[]a\n"), (SedMode::Bre, "s/\\(ab\\)\\+\\?/X/", "abab\n", "X\n"), (SedMode::Bre, "s/\\(ab\\)\\+\\?/X/", "abb\n", "Xb\n"), (SedMode::Bre, "s/\\(ab\\)\\+\\?/X/", "cd\n", "Xcd\n"), (SedMode::Ere, "s/(a(b))+?/X/", "abab\n", "X\n"), (SedMode::Ere, "s/(a(b))+?/X/", "abb\n", "Xb\n"), (SedMode::Ere, "s/(a(b))+?/[\\1,\\2]/", "abab\n", "[ab,b]\n"), (SedMode::Ere, "s/((ab)+)+?/X/", "abab\n", "X\n"), (SedMode::Ere, "s/((ab)+)+?/X/", "cd\n", "Xcd\n"), (SedMode::Ere, "s/(ab){2}?/X/", "abab\n", "X\n"), (SedMode::Ere, "s/(ab){2}?/X/", "ab\n", "Xab\n")];

pub(crate) const S_IFMT: u16 = 0o170000;

pub(crate) const S_IFDIR: u16 = 0o040000;

pub(crate) const S_IFREG: u16 = 0o100000;

pub(crate) const S_IFLNK: u16 = 0o120000;

pub(crate) const PERM_BITS: u16 = 0o777;

pub(crate) const MODE_0600: u32 = 0o600;

pub(crate) const MODE_0640: u32 = 0o640;

pub(crate) const SUBST_CASES: [(SedMode, &str, &str, &str); 49] = [(SedMode::Bre, "s/a/b/", "aaa\n", "baa\n"), (SedMode::Bre, "s/a/b/", "bbb\n", "bbb\n"), (SedMode::Bre, "s/a/b/g", "aaa\n", "bbb\n"), (SedMode::Bre, "s/a/b/g", "banana\n", "bbnbnb\n"), (SedMode::Bre, "s/a/X/2", "aaaa\n", "aXaa\n"), (SedMode::Bre, "s/a/X/2g", "aaaa\n", "aXXX\n"), (SedMode::Bre, "s/a/X/3", "aaaa\n", "aaXa\n"), (SedMode::Bre, "s/a/X/2g", "a\n", "a\n"), (SedMode::QuietBre, "s/a/X/p", "a\nb\n", "X\n"), (SedMode::Bre, "s/a/X/p", "a\nb\n", "X\nX\nb\n"), (SedMode::Bre, "s/a/X/I", "A\n", "X\n"), (SedMode::Bre, "s/A/x/i", "a\n", "x\n"), (SedMode::Bre, "N;s/^b/X/M", "a\nb\n", "a\nX\n"), (SedMode::Bre, "N;s/^b/X/", "a\nb\n", "a\nb\n"), (SedMode::Bre, "N;s/a$/X/M", "a\nb\n", "X\nb\n"), (SedMode::Bre, "s/b/[&]/", "abc\n", "a[b]c\n"), (SedMode::Bre, "s/b/[\\0]/", "abc\n", "a[b]c\n"), (SedMode::Bre, "s/\\(a\\)\\(b\\)/[&=\\1\\2]/", "ab\n", "[ab=ab]\n"), (SedMode::Bre, "s/x/\\u\\LFOO/", "x\n", "foo\n"), (SedMode::Bre, "s/.*/\\Ufoo\\lbar\\Ebaz/", "x\n", "FOObARbaz\n"), (SedMode::Bre, "s/abc/\\u&/", "abc\n", "Abc\n"), (SedMode::Bre, "s/.*/\\L&/", "HeLLo\n", "hello\n"), (SedMode::Bre, "s/\\(a\\)\\(b\\)/\\U\\1\\E\\2/", "ab\n", "Ab\n"), (SedMode::Bre, "s/^/X/g", "abc\n", "Xabc\n"), (SedMode::Bre, "s/a*/X/g", "bbb\n", "XbXbXbX\n"), (SedMode::Bre, "s/a*/X/g", "baaac\n", "XbXcX\n"), (SedMode::Bre, "s/$/X/g", "abc\n", "abcX\n"), (SedMode::Bre, "s|a|b|", "a|a\n", "b|a\n"), (SedMode::Bre, "s/[a/b]/x/", "a/b\n", "x/b\n"), (SedMode::Bre, "s#/usr/bin#/bin#", "/usr/bin/x\n", "/bin/x\n"), (SedMode::Bre, "s/x/\\x41/", "x\n", "A\n"), (SedMode::Bre, "s/x/\\o101/", "x\n", "A\n"), (SedMode::Bre, "s/x/\\d65/", "x\n", "A\n"), (SedMode::Bre, "s/x/\\cA/", "x\n", "\x01\n"), (SedMode::Bre, "s/a/X/4294967296", "a\n", "a\n"), (SedMode::Bre, "s/a/X/4294967297", "a\n", "a\n"), (SedMode::Bre, "s/a/X/4294967296g", "aaa\n", "aaa\n"), (SedMode::Bre, "N;s/a.b/X/M", "a\nb\n", "a\nb\n"), (SedMode::Bre, "N;s/a.b/X/m", "a\nb\n", "a\nb\n"), (SedMode::Bre, "N;s/a.b/X/", "a\nb\n", "X\n"), (SedMode::Bre, "N;/a.b/M s/.*/HIT/", "a\nb\n", "a\nb\n"), (SedMode::Bre, "N;/a.b/ s/.*/HIT/", "a\nb\n", "HIT\n"), (SedMode::Bre, "N;s/a[^x]b/X/M", "a\nb\n", "a\nb\n"), (SedMode::Bre, "N;s/a[^x]b/X/", "a\nb\n", "X\n"), (SedMode::Ere, "N;s/(a).(b)/\\1_\\2/M", "a\nb\n", "a\nb\n"), (SedMode::Ere, "N;s/(a).(b)/\\1_\\2/", "a\nb\n", "a_b\n"), (SedMode::Bre, "N;s/\\(a\\).\\1/X/M", "a\na\n", "a\na\n"), (SedMode::Bre, "N;s/\\(a\\).\\1/X/", "a\na\n", "X\n"), (SedMode::Ere, "N;s/[^x]+/Y/M", "a\nb\n", "Y\nb\n")];

pub(crate) const WORD_BOUNDARY_CASES: [(&str, &str, &str); 13] = [("s/\\bfoo/bar/2", "foobar foo\n", "foobar bar\n"), ("s/\\bfoo/bar/2", "xfoo foo\n", "xfoo foo\n"), ("s/\\bfoo/bar/2", "foo xfoo foo\n", "foo xfoo bar\n"), ("s/\\bfoo/bar/g", "foobar foo\n", "barbar bar\n"), ("s/\\bfoo/bar/g", "xfoo foo\n", "xfoo bar\n"), ("s/^foo/bar/g", "foo foo\n", "bar foo\n"), ("s/^foo/bar/g", "foofoo\n", "barfoo\n"), ("s/^/X/g", "abc\n", "Xabc\n"), ("s/\\Bfoo/bar/g", "afoo bfoo\n", "abar bbar\n"), ("s/\\Bfoo/bar/2", "afoo foo bfoo\n", "afoo foo bbar\n"), ("s/\\<foo/bar/2", "xfoo foo foo\n", "xfoo foo bar\n"), ("s/\\b/X/g", "ab cd\n", "XabX XcdX\n"), ("N;s/^foo/bar/mg", "foo\nfoo\n", "bar\nbar\n")];

pub(crate) const ALT_AND_LEFTMOST_CASES: [(SedMode, &str, &str, &str); 45] = [(SedMode::Ere, "s/(a|ab)/\\1/", "ab\n", "ab\n"), (SedMode::Ere, "s/(a|ab)/[&][\\1]/", "ab\n", "[ab][ab]\n"), (SedMode::Ere, "s/(a|ab)/[&][\\1]/g", "ab a ab\n", "[ab][ab] [a][a] [ab][ab]\n"), (SedMode::Ere, "s/(a|ab)/[&][\\1]/2", "ab ab\n", "ab [ab][ab]\n"), (SedMode::Ere, "s/((a|ab))/[&][\\1][\\2]/", "ab\n", "[ab][ab][ab]\n"), (SedMode::Ere, "s/(a|ab|abc)/[&][\\1]/", "abc\n", "[abc][abc]\n"), (SedMode::Ere, "s/(a|ab)(b|c)/[&][\\1][\\2]/", "abc\n", "[abc][ab][c]\n"), (SedMode::Ere, "s/(a|ab)(b|bc)/[&][\\1][\\2]/", "abc\n", "[abc][a][bc]\n"), (SedMode::Ere, "s/(a|ab)(b?)/[&][\\1][\\2]/", "ab\n", "[ab][a][b]\n"), (SedMode::Ere, "s/^(a|ab)$/[&][\\1]/", "ab\n", "[ab][ab]\n"), (SedMode::Bre, "s/\\(a\\|ab\\)/[&][\\1]/", "ab\n", "[ab][ab]\n"), (SedMode::Ere, "s/(a|ab)/X/", "ab\n", "X\n"), (SedMode::Ere, "s/.|.../X/", "abc\n", "X\n"), (SedMode::Ere, "s/.|.../X/g", "abcdefg\n", "XXX\n"), (SedMode::Ere, "s/.|.../X/g", "ab\na\n\nabcd\n", "XX\nX\n\nXX\n"), (SedMode::Ere, "s/..|....|./[&]/g", "abcdefg\n", "[abcd][ef][g]\n"), (SedMode::Ere, "s/.|.../X/2", "abcdefg\n", "abcXg\n"), (SedMode::Ere, "s/.|.../X/2g", "abcdefg\n", "abcXX\n"), (SedMode::Bre, "s/.\\|.../X/g", "abcdefg\n", "XXX\n"), (SedMode::Ere, "s/.|.../X/gi", "aBcDeFg\n", "XXX\n"), (SedMode::Ere, "s/a.|bcde/[&]/", "abcde\n", "[ab]cde\n"), (SedMode::Ere, "s/..|.bcd/[&]/", "abcd\n", "[abcd]\n"), (SedMode::Ere, "s/[^x]|[^x][^x][^x]/[&]/g", "abcxdefg\n", "[abc]x[def][g]\n"), (SedMode::Ere, "s/|.../[&]/", "abc\n", "[abc]\n"), (SedMode::Ere, "s/|.../[&]/g", "abcdefg\n", "[abc][def]g[]\n"), (SedMode::Ere, "s/()|(...)/[&][\\1][\\2]/g", "abcd\n", "[abc][][abc]d[][][]\n"), (SedMode::Ere, "N;s/.|.../[&]/g", "ab\ncdef\n", "[ab\n][cde][f]\n"), (SedMode::Ere, "N;s/.|.../[&]/gm", "ab\ncdef\n", "[a][b]\n[cde][f]\n"), (SedMode::Ere, "N;s/a|ab/X/gm", "ab\nab\n", "X\nX\n"), (SedMode::Ere, "N;s/(a)|(ab)/[&][\\1][\\2]/gm", "ab\na\n", "[ab][][ab]\n[a][a][]\n"), (SedMode::Ere, "s/^a|^ab|zz/[&]/g", "abzz\n", "[ab][zz]\n"), (SedMode::Ere, "s/(^a)|(^ab)|(zz)/[&][\\1][\\2][\\3]/g", "abzz\n", "[ab][][ab][][zz][][][zz]\n"), (SedMode::Ere, "s/(.|...)/[&][\\1]/g", "abcdefg\n", "[abc][abc][def][def][g][g]\n"), (SedMode::Ere, "s/(.|...)/\\1/g", "abcdefg\n", "abcdefg\n"), (SedMode::Ere, "s/a(.|...)z/[\\1]/", "abbbz\n", "[bbb]\n"), (SedMode::Ere, "s/(.)|(...)/[&][\\1][\\2]/g", "abcdefg\n", "[abc][][abc][def][][def][g][g][]\n"), (SedMode::Ere, "s/(.)|(...)/[&][\\1][\\2]/2", "abcdefg\n", "abc[def][][def]g\n"), (SedMode::Ere, "s/((.|...))/[&][\\1][\\2]/g", "abcd\n", "[abc][abc][abc][d][d][d]\n"), (SedMode::Ere, "s/(.|...)(.)/[&][\\1][\\2]/", "abcde\n", "[abcd][abc][d]e\n"), (SedMode::Ere, "s/(.|...)(x?)/[&][\\1][\\2]/", "abc\n", "[abc][abc][]\n"), (SedMode::Ere, "s/([0-9])|([0-9]..)/[&][\\1][\\2]/", "zz123ww\n", "zz[123][][123]ww\n"), (SedMode::Ere, "s/((.)|(...))\\b/[&][\\1][\\2][\\3]/", "abc d\n", "[abc][abc][][abc] d\n"), (SedMode::Bre, "s/\\(.\\)\\|\\(...\\)/[&][\\1][\\2]/g", "abcd\n", "[abc][][abc][d][d][]\n"), (SedMode::Ere, "/(.)|(...)/s//[\\2:\\1]/g", "abcd\n", "[abc:][:d]\n"), (SedMode::Ere, "s/(.)|(...)/\\U\\2\\1/g", "abcd\n", "ABCD\n")];

pub(crate) const EMPTY_RE_CASES: [(SedMode, &str, &str, &str); 29] = [(SedMode::Bre, "s/foo/foo/;s//\\1/", "foo\n", "\n"), (SedMode::PosixBre, "s/foo/foo/;s//\\1/", "foo\n", "\n"), (SedMode::Bre, "s/foo/foo/;s//\\9/", "foo\n", "\n"), (SedMode::Bre, "s/foo/foo/;s//\\1/", "bar\n", "bar\n"), (SedMode::Bre, "s/zzz/zzz/;s//\\1/", "zzz\n", "\n"), (SedMode::Bre, "s/zzz/zzz/;s//\\1/", "foo\n", "foo\n"), (SedMode::Bre, "s/foo/foo/;//p;s//\\1/", "foo\n", "foo\n\n"), (SedMode::Bre, "s/\\(a\\)b/ab/;s//[\\1,\\2]/", "ab\n", "[a,]\n"), (SedMode::Ere, "s/(foo)/x/;s//\\1/", "foo\n", "x\n"), (SedMode::Ere, "s/(foo)/foo/;s//[\\1]/", "foo\n", "[foo]\n"), (SedMode::Ere, "s/(foo)/foo/;s//[\\1]/", "x\n", "x\n"), (SedMode::Ere, "s/(foo)/foo/;s//[\\2]/", "foo\n", "[]\n"), (SedMode::Bre, "/foo/{s/foo/x/;s//\\1/;}", "foo\n", "x\n"), (SedMode::Bre, "/foo/{s/foo/foo/;s//\\1/;}", "foo\n", "\n"), (SedMode::Bre, "s/foo/foo/;/bar/s//\\1/", "foo\n", "foo\n"), (SedMode::Bre, "/foo/p;s//foo/;s//\\1/", "foo\n", "foo\n\n"), (SedMode::Bre, "/foo/{1s//foo/;2s//\\1/;}", "foo\nfoo\n", "foo\n\n"), (SedMode::Bre, "/foo/p;1s//foo/;2s//\\1/", "bar\nfoo\n", "bar\nfoo\n\n"), (SedMode::Bre, "/foo/p;1s//x/;1s/b/b/;2s//\\1/", "bar\nfoo\n", "bar\nfoo\n\n"), (SedMode::Bre, "/\\(a\\)/p;s//\\1/;s//[\\2]/", "a\n", "a\n[]\n"), (SedMode::Bre, "/foo/s//\\1/", "bar\n", "bar\n"), (SedMode::Bre, "/\\(foo\\)/s//[\\1]/", "foo\n", "[foo]\n"), (SedMode::Ere, "/(foo)/s//[\\1]/", "foo\n", "[foo]\n"), (SedMode::Ere, "/(a)(b)/s//[\\2\\1]/", "ab\n", "[ba]\n"), (SedMode::PosixBre, "/foo/s//\\1/", "foo\n", "\n"), (SedMode::PosixBre, "/foo/s//\\1/", "bar\n", "bar\n"), (SedMode::PosixBre, "/foo/p;s//\\1/", "foo\n", "foo\n\n"), (SedMode::PosixBre, "/foo/p;s//\\1/", "bar\n", "bar\n"), (SedMode::PosixBre, "s/foo/foo/;/bar/s//\\1/", "bar\n", "\n")];

pub(crate) const GNU_ESC_CASES: [(SedMode, &str, &str, &str); 42] = [(SedMode::Bre, "1a\\\\x41", "1\n", "1\nA\n"), (SedMode::Bre, "1i\\\\o101", "1\n", "A\n1\n"), (SedMode::Bre, "2a\\\\d65", "1\n2\n3\n", "1\n2\nA\n3\n"), (SedMode::Bre, "1a\\\\cA", "1\n", "1\n\x01\n"), (SedMode::Bre, "s/\\f//g", "coffee\x0cflag\n", "coffeeflag\n"), (SedMode::Bre, "s/\\a//g", "a\x07b\x07c\n", "abc\n"), (SedMode::Bre, "s/\\v//g", "a\x0bb\x0bc\n", "abc\n"), (SedMode::Ere, "s/(\\a|\\f|\\v)//g", "a\x07f\x0cv\x0b\n", "afv\n"), (SedMode::Bre, "/\\f/d", "keep\nform\x0cfeed\nlast\n", "keep\nlast\n"), (SedMode::Bre, "\\fa\\ffd", "af\na\x0c\n", "a\x0c\n"), (SedMode::Bre, "\\fa\\x0cfd", "af\na\x0c\n", "af\n"), (SedMode::Ere, "/(\\a|\\v)/d", "bell\x07\nkeep\nvertical\x0b\n", "keep\n"), (SedMode::Bre, "s/[\\a\\f\\v]//g", "a\x07f\x0cv\x0b\n", "afv\n"), (SedMode::Ere, "s/[\\a\\f\\v]+//g", "a\x07f\x0cv\x0b\n", "afv\n"), (SedMode::Bre, "s/[\\f-\\r]//g", "f\x0bv\x0cr\x0d\n", "f\x0bvr\n"), (SedMode::Bre, "s/[\\x41\\o102\\d065\\cC]//g", "AB\x43\x03abc\n", "Cabc\n"), (SedMode::Bre, "s/X/\\a\\f\\v/", "X\n", "\x07\x0c\x0b\n"), (SedMode::Bre, "y/\\a\\f\\v/AFV/", "\x07\x0c\x0b\n", "AFV\n"), (SedMode::Bre, "y/AFV/\\a\\f\\v/", "AFV\n", "\x07\x0c\x0b\n"), (SedMode::Bre, "y/b/\\x41/", "b\n", "A\n"), (SedMode::Bre, "y/abc/\\d065\\o102\\cC/", "abc\n", "AB\x03\n"), (SedMode::Bre, "y/\\\\/\\x41/", "\\\n", "A\n"), (SedMode::Bre, "1a\\\\a\\f\\v", "row\n", "row\n\x07\x0c\x0b\n"), (SedMode::Bre, "1i\\\\a\\f\\v", "row\n", "\x07\x0c\x0b\nrow\n"), (SedMode::Bre, "1c\\\\a\\f\\v", "row\n", "\x07\x0c\x0b\n"), (SedMode::Bre, "N;y/\\x0a/Z/", "a\nb\n", "aZb\n"), (SedMode::Bre, "sfa\\ffbXf", "af\n", "bX\n"), (SedMode::Bre, "yfafbf", "a\n", "b\n"), (SedMode::Bre, "yf\\ffbf", "f\n", "b\n"), (SedMode::Bre, "s/\\\\f/X/", "\\f\n", "X\n"), (SedMode::Bre, "s/\\\\f/X/", "\x0cf\n", "\x0cf\n"), (SedMode::Bre, "s&a&\\&&", "a\n", "&\n"), (SedMode::Bre, "y1a1\\x41", "a\n", "\x04\n"), (SedMode::Bre, "y4\\x14Z4", "\x01\n", "Z\n"), (SedMode::Bre, "s4a4\\x14", "a\n", "\x01\n"), (SedMode::Bre, "y9a9\\d69", "a\n", "\x06\n"), (SedMode::Bre, "y7a7\\o17", "a\n", "\x01\n"), (SedMode::Bre, "s/a/\\c?/", "a\n", "\x7f\n"), (SedMode::Bre, "s/a/\\c0/", "a\n", "p\n"), (SedMode::Bre, "y/a/\\c\\\\/", "a\n", "\x1c\n"), (SedMode::Bre, "y/ab/\\c\\\\f/", "ab\n", "\x1cf\n"), (SedMode::Bre, "y/ab/\\c\\\\\\f/", "ab\n", "\x1c\x0c\n")];

pub(crate) const DELIM_ESC_SUB_CASES: [(&str, &str); 10] = [("saza\\a41a", "a41\n"), ("sfzf\\f41f", "f41\n"), ("svzv\\v41v", "v41\n"), ("snzn\\n41n", "n41\n"), ("srzr\\r41r", "r41\n"), ("stzt\\t41t", "t41\n"), ("sxzx\\x41x", "x41\n"), ("sozo\\o41o", "o41\n"), ("sdzd\\d41d", "d41\n"), ("sczc\\c41c", "c41\n")];

pub(crate) const DELIM_ESC_Y_CASES: [(&str, &str); 10] = [("ya\\aaZa", "a\n"), ("yf\\ffZf", "f\n"), ("yv\\vvZv", "v\n"), ("yn\\nnZn", "n\n"), ("yr\\rrZr", "r\n"), ("yt\\ttZt", "t\n"), ("yx\\xxZx", "x\n"), ("yo\\ooZo", "o\n"), ("yd\\ddZd", "d\n"), ("yc\\ccZc", "c\n")];

pub(crate) const TRAILING_C_CASES: [(&str, &str, &str); 9] = [("1a\\\nfoo\\c\np\n", "line\n", "line\nline\nfooc\n"), ("1a\\\nfoo\\c\nd\n", "line\n", "fooc\n"), ("1a\\\nfoo\\c\n", "line\n", "line\nfooc\n"), ("1a\\\nfoo\\c", "line\n", "line\nfooc\n"), ("1a\\\nfoo\\\nbar\\c\np\n", "line\n", "line\nline\nfoo\nbarc\n"), ("1i\\\nfoo\\c\np\n", "line\n", "fooc\nline\nline\n"), ("1c\\\nfoo\\c\n2s/2/TWO/\n", "1\n2\n", "fooc\nTWO\n"), ("1a\\\nfoo\\cA\np\n", "line\n", "line\nline\nfoo\x01\n"), ("1a\\\nfoo\\c\\\\\np\n", "line\n", "line\nline\nfoo\x1c\n")];

pub(crate) const CTRL_ESC_OK_CASES: [(&str, &str, &str); 15] = [("s/a/\\c\\\n/", "a\n", "J\n"), ("s/a/\\c\\\n\\\n/", "a\n", "J\n\n"), ("y/a/\\c\\\n/", "a\n", "J\n"), ("s/\\c\\\n/X/", "J\n", "X\n"), ("/\\c\\\n/s/J/X/", "J\n", "X\n"), ("s/^\\c\\\n/X/", "J\n", "X\n"), ("s/a/\\c\\\\/", "a\n", "\x1c\n"), ("s/a/\\c\\\\\\\n/", "a\n", "\x1c\n\n"), ("s/a/\\c\\//", "a\n", "o\n"), ("y/a/\\c\\//", "a\n", "o\n"), ("s&\\c\\&&X&", "f\n", "X\n"), ("s&a&foo\\&bar&", "a\n", "foo&bar\n"), ("y&\\&&X&", "&\n", "X\n"), ("1a\\\nfoo\\c\\\\\n", "x\n", "x\nfoo\x1c\n"), ("1a\\\nfoo\\c\\\\\\\nbar\n", "x\n", "x\nfoo\x1c\nbar\n")];

pub(crate) const CTRL_ESC_REC_ALL: [&str; 14] = ["s/a/\\c\\n/", "y/a/\\c\\n/", "s/\\c\\n/X/", "s/^\\c\\n/X/", "s&a&\\c\\&&", "y&a&\\c\\&&", "s/a/\\c\\&/", "s/a/\\c\\0/", "s/a/\\c\\1/", "s/a/\\c\\x41/", "1a\\\nfoo\\c\\\nbar\n", "1a\\\nfoo\\c\\\n", "1a\\\nfoo\\c\\n\n", "1a\\\nfoo\\c\\n"];

pub(crate) const CTRL_ESC_REC_BR: [&str; 7] = ["s/[\\c\\a]/X/", "s/[\\c\\n]/X/", "s/[\\c\\]/X/", "s/[\\c\\]]/X/", "s/[\\c\\c]/X/", "s/[\\c\\c]]/X/", "s/[\\c\\/]/X/"];

pub(crate) const CTRL_ESC_UNTERM: [&str; 4] = ["s/[\\c\\\n]/X/", "s/[\\c\\a", "s/[\\c\\", "s/[\\c\\/X/"];

pub(crate) const UNPAIRED_BS_CASES: [(&str, &str); 19] = [("1a\\\nfoo\\c\\n\\", "x\nfoo\\c\\n\n"), ("1a\\\nfoo\\c\\", "x\nfoo\\c\n"), ("1a\\\nfoo\\", "x\nfoo\n"), ("1a\\\n\\", "x\n\n"), ("1a\\\nfoo\\\\\\", "x\nfoo\\\\\n"), ("1a\\\nfoo\\a\\\nbar\\", "x\nfoo\\a\\\nbar\n"), ("1a\\\nfoo\\c\\n\\\nbar\\", "x\nfoo\\c\\n\\\nbar\n"), ("1a\\\n\\c\\J\\", "x\n\\c\\J\n"), ("1i\\\nfoo\\c\\n\\", "foo\\c\\n\nx\n"), ("1c\\\nfoo\\c\\n\\", "foo\\c\\n\n"), ("1a\\\\\\", "x\n\\\n"), ("1a\\\\\\\\\\", "x\n\\\\\\\n"), ("1a \\\\\\", "x\n\\\n"), ("1a\\\\x\\", "x\n\\x\n"), ("1a\\\\n\\", "x\n\\n\n"), ("1a\\\\\\n\\", "x\n\\\\n\n"), ("1a\\\\c\\n\\", "x\n\\c\\n\n"), ("1a\\x\\", "x\nx\n"), ("1a\\x\\\\\\", "x\nx\\\\\n")];

pub(crate) const PAIRED_BS_CASES: [(&str, &str); 13] = [("1a\\\nfoo\\\\", "x\nfoo\\\n"), ("1a\\\\", "x\n\n"), ("1i\\\\", "\nx\n"), ("1c\\\\", "\n"), ("1a \\\\", "x\n\n"), ("1a\\\\\\\\", "x\n\\\n"), ("1a \\\\\\\\", "x\n\\\n"), ("1a\\\\\\\\\\\\", "x\n\\\\\n"), ("1a\\\\\np\n", "x\nx\n\n"), ("1a\\\\\\\nbar", "x\n\\\nbar\n"), ("1a\\\\\\\\\n", "x\n\\\n"), ("1a\\\\x", "x\nx\n"), ("1a\\x\\\\", "x\nx\\\n")];

pub(crate) const EXPR_BOUNDARY_PAIRS: [[&str; 2]; 6] = [["N;s/a\\", "b/X/"], ["N;/a\\", "b/d"], ["s/\\c\\", "/X/"], ["y/a/\\c\\", "/"], ["s/a/\\c\\", "/"], ["s/x/b\\", "c/"]];

pub(crate) const FILE_BOUNDARY_PAIRS: [[&str; 2]; 5] = [["N;s/a\\", "b/X/"], ["N;s/a\\\n", "b/X/"], ["N;/a\\\n", "b/p"], ["y/a/\\c\\\n", "/"], ["s/a/foo\\\n", "bar/"]];

pub(crate) const POSIX_ESC_CASES: [(&str, &str, &str); 14] = [("s/X/\\a\\f\\v\\t\\r\\x41\\o101\\d065\\cA/", "X\n", "\x07\x0c\x0b\t\rAAA\x01\n"), ("s/X/\\n/", "X\n", "\n\n"), ("y/\\a\\f\\v/AFV/", "afv\x07\x0c\x0b\n", "afvAFV\n"), ("1a\\\\a\\f\\v", "row\n", "row\n\x07\x0c\x0b\n"), ("s/\\f//g", "f\x0c\n", "f\n"), ("s/[\\f]//g", "\\f\x0c\n", "\x0c\n"), ("s/\\x41//g", "x41A\n", "x41\n"), ("N;s/[\\n]/Z/g", "a\nn\n", "a\nZ\n"), ("N;s/\\n/Z/", "a\nb\n", "aZb\n"), ("s/a/\\uX/", "a\n", "uX\n"), ("s/a/\\UX/", "a\n", "UX\n"), ("s/a/\\LX/", "a\n", "LX\n"), ("s/a/\\lX/", "a\n", "lX\n"), ("s/a/\\EX/", "a\n", "EX\n")];

pub(crate) const TRANSLIT_AND_ADDR_CASES: [(SedMode, &str, &str, &str); 37] = [(SedMode::Bre, "y/abc/xyz/", "abcabc\n", "xyzxyz\n"), (SedMode::Bre, "y/abcdefghijklmnopqrstuvwxyz/ABCDEFGHIJKLMNOPQRSTUVWXYZ/", "hello world\n", "HELLO WORLD\n"), (SedMode::Bre, "N;y/\\n/ /", "a\nb\n", "a b\n"), (SedMode::Bre, "y/ab/\\n\\t/", "ab\n", "\n\t\n"), (SedMode::Bre, "y/\\\\/X/", "a\\b\n", "aXb\n"), (SedMode::Bre, "y/ab/AB/", "ab\n", "AB\n"), (SedMode::Bre, "2d", "1\n2\n3\n4\n", "1\n3\n4\n"), (SedMode::Bre, "$d", "1\n2\n3\n4\n", "1\n2\n3\n"), (SedMode::Bre, "2~2d", "1\n2\n3\n4\n5\n", "1\n3\n5\n"), (SedMode::Bre, "0~2d", "1\n2\n3\n4\n5\n", "1\n3\n5\n"), (SedMode::QuietBre, "1~0p", "1\n2\n3\n", "1\n"), (SedMode::QuietBre, "2~3p", "1\n2\n3\n4\n5\n6\n7\n", "2\n5\n"), (SedMode::Bre, "/b/d", "a\nb\nc\n", "a\nc\n"), (SedMode::Bre, "\\,b,d", "a\nb\nc\n", "a\nc\n"), (SedMode::QuietBre, "/^b$/p", "a\nb\nc\n", "b\n"), (SedMode::Bre, "/b/d;//d", "a\nb\nc\nb\n", "a\nc\n"), (SedMode::QuietBre, "/b/p;//p", "a\nb\nc\n", "b\nb\n"), (SedMode::Bre, "2,3d", "1\n2\n3\n4\n", "1\n4\n"), (SedMode::QuietBre, "5,2p", "1\n2\n3\n4\n5\n", "5\n"), (SedMode::Bre, "0,/b/d", "a\nb\nc\nb\n", "c\nb\n"), (SedMode::QuietBre, "0,/a/p", "a\nb\n", "a\n"), (SedMode::Bre, "2,+1d", "1\n2\n3\n4\n", "1\n4\n"), (SedMode::Bre, "2,~3d", "1\n2\n3\n4\n5\n", "1\n4\n5\n"), (SedMode::Bre, "2!d", "1\n2\n3\n", "2\n"), (SedMode::Bre, "1,3{2d}", "1\n2\n3\n4\n", "1\n3\n4\n"), (SedMode::Bre, "1,2!d", "1\n2\n3\n", "1\n2\n"), (SedMode::QuietBre, "/b/{s/b/B/;p}", "a\nb\n", "B\n"), (SedMode::Bre, "2,3d;2,3d", "1\n2\n3\n4\n5\n", "1\n4\n5\n"), (SedMode::QuietBre, "2d;2,3p", "1\n2\n3\n4\n5\n", "3\n"), (SedMode::QuietBre, "2,3d;2,3p", "1\n2\n3\n4\n5\n", ""), (SedMode::Bre, "s/a/X/99999999999999999999", "a\n", "a\n"), (SedMode::Bre, "s/a/X/99999999999999999999g", "a\n", "a\n"), (SedMode::Bre, "99999999999999999999p", "a\n", "a\n"), (SedMode::QuietBre, "99999999999999999999p", "a\n", ""), (SedMode::Bre, "0~99999999999999999999p", "a\n", "a\n"), (SedMode::Bre, "1,+99999999999999999999p", "a\n", "a\na\n"), (SedMode::Bre, "1,~99999999999999999999p", "a\n", "a\na\n")];

pub(crate) const CMD_AND_CHOMP_CASES: [(SedMode, &str, &str, &str); 42] = [(SedMode::Bre, "d", "a\nb\n", ""), (SedMode::Bre, "1d", "a\nb\n", "b\n"), (SedMode::Bre, "2D", "1\n2\n3\n", "1\n3\n"), (SedMode::Bre, "N;D", "a\nb\nc\n", "c\n"), (SedMode::QuietBre, "1D;p", "a\nb\n", "b\n"), (SedMode::QuietBre, "p", "a\nb\n", "a\nb\n"), (SedMode::QuietBre, "N;P", "a\nb\n", "a\n"), (SedMode::Bre, "P", "a\nb\n", "a\na\nb\nb\n"), (SedMode::QuietBre, "n;p", "a\nb", "b"), (SedMode::Bre, "N;s/\\n/ /", "a\nb\nc\n", "a b\nc\n"), (SedMode::PosixBre, "N;s/\\n/ /", "a\nb\nc\n", "a b\n"), (SedMode::Bre, "=", "a\nb\n", "1\na\n2\nb\n"), (SedMode::QuietBre, "=", "a\nb\n", "1\n2\n"), (SedMode::QuietBre, "l", "a\tb\n", "a\\tb$\n"), (SedMode::QuietBre, "l", "a\x01b\n", "a\\001b$\n"), (SedMode::QuietBre, "l", "a\\b\n", "a\\\\b$\n"), (SedMode::Bre, "2a\\X", "1\n2\n3\n", "1\n2\nX\n3\n"), (SedMode::Bre, "1i\\X", "1\n2\n3\n", "X\n1\n2\n3\n"), (SedMode::Bre, "2,3i\\X", "1\n2\n3\n4\n", "1\nX\n2\nX\n3\n4\n"), (SedMode::Bre, "2c\\X", "1\n2\n3\n", "1\nX\n3\n"), (SedMode::Bre, "2,3c\\X", "1\n2\n3\n4\n", "1\nX\n4\n"), (SedMode::Bre, "5,2c\\X", "1\n2\n3\n4\n5\n", "1\n2\n3\n4\nX\n"), (SedMode::Bre, "#n\np", "a\nb\n", "a\nb\n"), (SedMode::Bre, "#n", "a\nb\n", ""), (SedMode::Bre, "#n\n=", "a\nb\n", "1\n2\n"), (SedMode::Bre, "s/a/b/", "a", "b"), (SedMode::QuietBre, "p", "a", "a"), (SedMode::Bre, "p", "a", "a\na"), (SedMode::QuietBre, "$p", "a\nb", "b"), (SedMode::Bre, "s/a/A/", "a\nb", "A\nb"), (SedMode::Bre, "=", "a", "1\na"), (SedMode::Bre, "a\\X", "a", "a\nX\n"), (SedMode::Bre, "i\\X", "a", "X\na"), (SedMode::Bre, "c\\X", "a", "X\n"), (SedMode::Bre, "N;a\\X", "1\n2\n", "1\n2\nX\n"), (SedMode::Bre, "N;a\\X", "1\n2\n3\n", "1\n2\nX\n3\n"), (SedMode::Bre, "N;a\\X", "1\n2", "1\n2\nX\n"), (SedMode::Bre, "a\\", "1\n2\n", "1\n2\n"), (SedMode::Bre, "i\\", "1\n2\n", "1\n2\n"), (SedMode::Bre, "c\\", "1\n2\n", ""), (SedMode::Bre, "c\\", "1\n2", ""), (SedMode::Bre, "l 99999999999999999999", "a\n", "a$\na\n")];

pub(crate) const RANGE_CHANGE_CASES: [(&str, &str, &str); 8] = [("2,5c\\X", "a\nb\n", "a\n"), ("2,5c\\X", "a\nb\nc\n", "a\n"), ("/b/,/z/c\\X", "a\nb\n", "a\n"), ("1,3c\\X", "a\nb\n", ""), ("2,5c\\X", "a\nb", "a\n"), ("2,$c\\X", "a\nb\n", "a\nX\n"), ("2,+1c\\X", "a\nb\n", "a\n"), ("/b/,/z/c\\X", "a\nb\nz\n", "a\nX\n")];

pub(crate) const PS_START_CASES: [(SedMode, &str, &str, &str); 14] = [(SedMode::Bre, "1{N;D};y/abc/XYZ/", "skip\nabc\n", "XYZ\n"), (SedMode::Bre, "1{N;D};y/abc/XYZ/", "abc\nabc", "XYZ"), (SedMode::QuietBre, "1{N;D};l", "skip\ta\na\tb\\c\n", "a\\tb\\\\c$\n"), (SedMode::QuietBre, "1{N;D};N;l", "skip\na\nb\n", "a\\nb$\n"), (SedMode::Bre, "1{N;D};/abc/s/b/B/", "abc\nabc\n", "aBc\n"), (SedMode::Bre, "1{N;D};/abc/s/y/Y/", "abc\nxyz\n", "xyz\n"), (SedMode::Bre, "1{N;D};s/abc/NO/", "abc\nxyz\n", "xyz\n"), (SedMode::Bre, "1{N;D};/^xyz$/s/y/Y/", "abc\nxyz\n", "xYz\n"), (SedMode::Bre, "1{N;D};s/y/Y/", "abc\nxyz", "xYz"), (SedMode::QuietBre, "1{N;D};2{s/a/A/;N;D};p", "x\na\nb\n", "b\n"), (SedMode::Bre, "1{N;D};2z", "skip\nhello\n", "\n"), (SedMode::QuietBre, "1{N;D};P;l", "a\n\n", "\n$\n"), (SedMode::QuietBre, "1{N;D};y/a/A/;p", "a\n\n", "\n"), (SedMode::QuietBre, "1{N;D};D", "a\n\n", "")];

pub(crate) const LABEL_SAME_CASES: [(&str, &str, &str); 21] = [(":lbl p", "hi\n", "hi\nhi\n"), (":a\tp", "hi\n", "hi\nhi\n"), (":a s/x//;ta", "x\n", "\n"), (":a s/x//;ta", "xxx\n", "\n"), (":a", "hi\n", "hi\n"), (":a;p", "hi\n", "hi\nhi\n"), ("{:a p}", "hi\n", "hi\nhi\n"), (":foo;q;b foo p", "hi\n", "hi\n"), ("b foo p;:foo;i\\\nHIT", "hi\n", "HIT\nhi\n"), (":foo;q;b foo x", "hi\n", "hi\n"), ("t foo p;:foo;q", "hi\n", "hi\nhi\n"), ("s/h/H/;t foo p;:foo;q", "hi\n", "Hi\n"), ("b p;d;:p", "hi\n", "hi\n"), (":foo;q;b foo # comment\n", "hi\n", "hi\n"), (":a # comment\np", "hi\n", "hi\nhi\n"), (":a#c\np", "hi\n", "hi\nhi\n"), (":a\np", "hi\n", "hi\nhi\n"), ("b;p", "hi\n", "hi\n"), ("{:lbl}", "hi\n", "hi\n"), ("b", "hi\n", "hi\n"), ("b a b;d;:a;s/h/A/;:b", "hi\n", "Ai\n")];

pub(crate) const DUP_LABEL_CASES: [(&str, &str, &str); 8] = [("b a;:a d;:a", "hello\n", "hello\n"), ("b a;:a s/x/1/;:a s/x/2/", "x\n", "2\n"), ("b a;:a s/x/1/;:a s/x/2/;:a s/x/3/", "x\n", "3\n"), (":a d;:a", "hello\n", ""), (":a s/h/H/;:a s/e/E/", "hello\n", "HEllo\n"), (":a s/1/2/;t a;:a s/2/3/", "1\n", "3\n"), (":a s/1/2/;b a;:a s/2/3/", "1\n", "3\n"), ("b a;{:a s/x/1/;};{:a s/x/2/;}", "x\n", "2\n")];

pub(crate) const E3_SCRIPTS: [(RegexDialect, &str); 8] = [(RegexDialect::Bre, "/foo/s/a/X/g"), (RegexDialect::Bre, "/foo/s/a/X/"), (RegexDialect::Bre, "/foo/s/a/X/2"), (RegexDialect::Bre, "/foo/!s/a/X/g"), (RegexDialect::Bre, "/f/s/abcdef/X/g"), (RegexDialect::Bre, "/foo/Is/bar/X/I"), (RegexDialect::Ere, "/^[0-9]+/s/[0-9]+/N/g"), (RegexDialect::Bre, "/foo/s/foo//")];

pub(crate) const FAST_NONGLOBAL_LITS: [&str; 6] = ["s/foo/bar/", "s/foo/x/", "s/foo/longer/", "s/foo//", "s/foo/foo/", "s/a/b/"];

pub(crate) const FAST_ICASE_LITS: [&str; 10] = ["s/a/Z/I", "s/a/Z/gI", "s/ab/XY/I", "s/foo/bar/I", "s/foo/foo/I", "s/foo/bar/gI", "s/abcd/W/gI", "s/abcdefgh/Z/I", "s/abcdefghij/Q/gI", "s/_\\[a/X/gI"];

pub(crate) const FAST_TRIM_SCRIPTS: [&str; 9] = ["s/^/P:/", "s/^//", "s/$/!/", "s/$//", "s/^[ \t]*//", "s/^[ \t]\\+//", "s/[ \t]*$//", "s/[ \t]\\+$//", "s/^[^a\\n]*//"];

pub(crate) const FAST_TRANSLIT_SCRIPTS: [&str; 5] = ["y/aeiou/AEIOU/", "y/ab/ba/", "y/abc/abc/", "y/abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ/ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz/", "y/abcdefghijkl/1234567890xy/"];

pub(crate) const SEED_PATS: [&str; 10] = ["a", "A", "ab", "x", "0", "01", "foo", "[0-9]+", "a|ab", "^a"];

pub(crate) const SEED_REPLS: [&str; 7] = ["", "Z", "xy", "LONG", "&", "[&]", "1"];

pub(crate) const SEED_EXPR_PARTS: [&str; 12] = ["s/a/A/g", "s/b/B/", "y/xy/YX/", "/0/d", "p", "h", "g", "x", "s/c/cc/g", "=", "s/a+/X/g", "s/a/\\u&/g"];

pub(crate) const SEED_STREAM_SCRIPTS: [&str; 8] = ["s/a/A/g", "y/ab/BA/", "N;P;D", "1,3d", "2q", "s/foo/BAR/", "p", "s/x//g"];

#[test]
fn zero_allocation_helpers_match_scalar_references_and_enforce_allocation_budgets() {
rt::testing::check(|| {
for i in 0u64..256 {
let b = i as u8;
assert!(budget_par_is_blank(b) == (b == b' ' || b == b'\t'));
let want_addr = (b >= b'0' && b <= b'9') || b == b'$' || b == b'/' || b == b'\\';
assert!(budget_par_starts_addr(b) == want_addr);
let want_gnu = b == b'Q' || b == b'T' || b == b'R' || b == b'W' || b == b'F' || b == b'z';
assert!(budget_par_is_gnu_only_cmd(b) == want_gnu);
let mut got_form: [u8; 4] = [0xaa; 4];
let mut ref_form: [u8; 4] = [0xaa; 4];
let got_len = budget_vm_list_form(b, &mut got_form);
let ref_len = ref_list_form(b, &mut ref_form);
assert_eq!(got_len, ref_len);
assert!(&got_form[..got_len as usize] == &ref_form[..ref_len as usize]);
assert!(&got_form[got_len as usize..4] == &ref_form[ref_len as usize..4]);
}
assert_eq!(budget_fast_count_lines(b"", b'\n'), 0);
assert_eq!(budget_fast_count_lines(b"abc", b'\n'), 1);
assert_eq!(budget_fast_count_lines(b"a\nb\n", b'\n'), 2);
assert_eq!(budget_fast_count_lines(b"a\nb", b'\n'), 2);
assert_eq!(budget_fast_count_lines(b"a\x00b\x00c", 0), 3);
let mut ident: [u8; 256] = [0u8; 256];
let mut upper: [u8; 256] = [0u8; 256];
for i in 0u64..256 {
let b = i as u8;
ident[i as usize] = b;
upper[i as usize] = b.to_ascii_uppercase();
}
assert!(matches!(budget_fast_detect_shift(ident), None));
assert!(budget_fast_detect_shift(upper) == (Some(FastShift { lo: b'a', hi: b'z', delta: 224 })));
let nl_idx: u64 = b'\n' as u64;
let eff_nl = budget_fast_effective_lut(ident, b'\n');
assert_eq!(eff_nl[nl_idx as usize], b'\n');
let mut bad_nl = ident;
bad_nl[nl_idx as usize] = b'X';
let eff_fixed = budget_fast_effective_lut(bad_nl, b'\n');
assert_eq!(eff_fixed[nl_idx as usize], b'\n');
assert!(matches!(budget_fast_detect_shift(eff_fixed), None));
assert_eq!(budget_find_literal_icase(b"Abc DEF", 0, b"def"), 4);
assert_eq!(budget_find_literal_icase(b"Abc DEF", 5, b"def"), 8);
assert_eq!(budget_find_literal_icase(b"Abc DEF", 3, b""), 3);
Ok(())
});
}

#[test]
fn cli_option_parsing_populates_config_defaults_flags_bundles_and_help_version_outcomes() {
rt::testing::check(|| {
let base = parse_cli(&[Str::lit("p")], EnvPosix::Off)?;
assert!(matches!(base.kind, CliOutcomeKind::Run));
assert_default_cfg(&base.cfg, 1, 0);
let quiet = parse_cli(&[Str::lit("-n"), Str::lit("p")], EnvPosix::Off)?;
let ext = parse_cli(&[Str::lit("-E"), Str::lit("p")], EnvPosix::Off)?;
let ext_r = parse_cli(&[Str::lit("-r"), Str::lit("p")], EnvPosix::Off)?;
assert!(quiet.cfg.quiet);
assert!(!ext.cfg.quiet);
assert!(!ext_r.cfg.quiet);
assert!(matches!(ext.cfg.dialect, RegexDialect::Ere));
assert!(matches!(ext_r.cfg.dialect, RegexDialect::Ere));
assert!(matches!(quiet.cfg.dialect, RegexDialect::Bre));
assert_eq!(quiet.cfg.scripts.len() as u64, 1);
assert_eq!(ext.cfg.files.len() as u64, 0);
let nul = parse_cli(&[Str::lit("-z"), Str::lit("p")], EnvPosix::Off)?;
let sep = parse_cli(&[Str::lit("-s"), Str::lit("p")], EnvPosix::Off)?;
let unbuf = parse_cli(&[Str::lit("-u"), Str::lit("p")], EnvPosix::Off)?;
assert!(matches!(nul.cfg.sep, LineSep::Nul));
assert!(matches!(sep.cfg.mode, RunMode::Separate));
assert!(matches!(unbuf.cfg.buffering, Buffering::Unbuffered));
assert!(matches!(sep.cfg.sep, LineSep::Newline));
assert!(matches!(unbuf.cfg.mode, RunMode::Combined));
assert!(matches!(nul.cfg.buffering, Buffering::Buffered));
assert_eq!(nul.cfg.files.len() as u64, 0);
assert_eq!(sep.cfg.files.len() as u64, 0);
assert_eq!(unbuf.cfg.files.len() as u64, 0);
let plain = parse_cli(&[Str::lit("-i"), Str::lit("s/a/b/"), Str::lit("f.txt")], EnvPosix::Off)?;
let backup = parse_cli(&[Str::lit("-i.bak"), Str::lit("s/a/b/"), Str::lit("f.txt")], EnvPosix::Off)?;
assert!(plain.cfg.in_place == Some(Str::new()));
assert!(backup.cfg.in_place == Some(Str::lit(".bak")));
assert_eq!(plain.cfg.files.len() as u64, 1);
assert_eq!(backup.cfg.files.len() as u64, 1);
assert_eq!(&*plain.cfg.files[0], "f.txt");
assert_eq!(&*backup.cfg.files[0], "f.txt");
let multi = parse_cli(&[Str::lit("-e"), Str::lit("p"), Str::lit("-e"), Str::lit("d"), Str::lit("f1.txt"), Str::lit("f2.txt")], EnvPosix::Off)?;
let file_cli = parse_cli(&[Str::lit("-f"), Str::lit("prog.sed"), Str::lit("f1.txt")], EnvPosix::Off)?;
assert_eq!(multi.cfg.scripts.len() as u64, 2);
assert_eq!(multi.cfg.files.len() as u64, 2);
assert_eq!(file_cli.cfg.scripts.len() as u64, 1);
assert_eq!(file_cli.cfg.files.len() as u64, 1);
assert_eq!(&*file_cli.cfg.files[0], "f1.txt");
let bundled = parse_cli(&[Str::lit("-nE"), Str::lit("p")], EnvPosix::Off)?;
let attached = parse_cli(&[Str::lit("-nep")], EnvPosix::Off)?;
assert!(bundled.cfg.quiet);
assert!(matches!(bundled.cfg.dialect, RegexDialect::Ere));
assert!(attached.cfg.quiet);
assert_eq!(attached.cfg.scripts.len() as u64, 1);
assert_eq!(attached.cfg.files.len() as u64, 0);
let help = parse_cli(&[Str::lit("--help")], EnvPosix::Off)?;
let ver = parse_cli(&[Str::lit("--version")], EnvPosix::Off)?;
assert!(matches!(help.kind, CliOutcomeKind::Help));
assert!(matches!(ver.kind, CliOutcomeKind::Version));
assert_default_cfg(&help.cfg, 0, 0);
assert_default_cfg(&ver.cfg, 0, 0);
let posix_cli = parse_cli(&[Str::lit("--posix"), Str::lit("s/a/b/"), Str::lit("f1.txt")], EnvPosix::Off)?;
let dashdash = parse_cli(&[Str::lit("--"), Str::lit("s/a/b/"), Str::lit("-x")], EnvPosix::Off)?;
assert!(posix_cli.cfg.posix);
assert_eq!(posix_cli.cfg.files.len() as u64, 1);
assert_eq!(&*posix_cli.cfg.files[0], "f1.txt");
assert_eq!(dashdash.cfg.files.len() as u64, 1);
assert_eq!(&*dashdash.cfg.files[0], "-x");
assert!(!dashdash.cfg.posix);
assert_eq!(parse_cli(&[Str::lit("-l"), Str::lit("12"), Str::lit("p")], EnvPosix::Off)?.cfg.line_wrap, 12);
assert_eq!(parse_cli(&[Str::lit("--line-length=0012"), Str::lit("p")], EnvPosix::Off)?.cfg.line_wrap, 12);
assert_eq!(parse_cli(&[Str::lit("--line-length=18446744073709551615"), Str::lit("l")], EnvPosix::Off)?.cfg.line_wrap, u64::MAX);
Ok(())
});
}

#[test]
fn cli_rejects_invalid_line_length_missing_arguments_unknown_flags_and_invalid_utf_8_paths() {
rt::testing::check(|| {
let empty_words: Vec<Str> = Vec::new();
assert_cli_err(&empty_words);
assert_cli_err(&[Str::lit("-n")]);
assert_cli_err(&[Str::lit("-Q"), Str::lit("p")]);
assert_cli_err(&[Str::lit("--bogus")]);
assert_cli_err(&[Str::lit("-e")]);
assert_cli_err(&[Str::lit("-f")]);
for bad in INVALID_LINE_LEN_PAIR.iter().copied() {
assert_exit2(&[Str::lit("-l"), rt::owned(&bad), Str::lit("p")], "", "invalid line-length argument")?;
}
for tok in INVALID_LINE_LEN_SINGLE.iter().copied() {
assert_exit2(&[rt::owned(&tok), Str::lit("p")], "", "invalid line-length argument")?;
}
assert_exit2(&[Str::lit("--line-length"), Str::lit("abc"), Str::lit("p")], "", "invalid line-length argument")?;
assert_exit2(&[Str::lit("-l"), Str::lit("18446744073709551616"), Str::lit("p")], "", "line-length argument out of range")?;
assert_exit2(&[Str::lit("--line-length=99999999999999999999"), Str::lit("p")], "", "line-length argument out of range")?;
assert_exec_ok(&[Str::lit("-n"), Str::lit("-l"), Str::lit("0"), Str::lit("l")], "abcdefghijkl\n", "abcdefghijkl$\n")?;
assert_exec_ok(&[Str::lit("-n"), Str::lit("--line-length=6"), Str::lit("l")], "abcdefgh\n", "abcde\\\nfgh$\n")?;
assert_exit2(&empty_words, "", "no script specified")?;
assert_exit2(&[Str::lit("-E"), Str::lit("-u"), Str::lit("-s")], "", "no script specified")?;
assert_exit2(&[Str::lit("-i"), Str::lit("s/a/b/"), Str::lit("-")], "", "cannot use -i with standard input")?;
let err1: [(Str, Str); 11] = [(Str::lit("-n"), Str::lit("no script specified")), (Str::lit("--"), Str::lit("no script specified")), (Str::lit("-e"), Str::lit("option requires an argument -- 'e'")), (Str::lit("-ne"), Str::lit("option requires an argument -- 'e'")), (Str::lit("-f"), Str::lit("option requires an argument -- 'f'")), (Str::lit("-l"), Str::lit("option requires an argument -- 'l'")), (Str::lit("--expression"), Str::lit("option '--expression' requires an argument")), (Str::lit("--file"), Str::lit("option '--file' requires an argument")), (Str::lit("--line-length"), Str::lit("option '--line-length' requires an argument")), (Str::lit("--help=1"), Str::lit("unrecognized option '--help=1'")), (Str::lit("--version=1"), Str::lit("unrecognized option '--version=1'"))];
for (a, needle) in err1.iter() {
assert_exit2(&[rt::owned(&a)], "", needle)?;
}
let err2: [(Str, Str, Str); 6] = [(Str::lit("-i"), Str::lit("s/a/b/"), Str::lit("no input files")), (Str::lit("-i.bak"), Str::lit("s/a/b/"), Str::lit("no input files")), (Str::lit("-Q"), Str::lit("p"), Str::lit("invalid option -- 'Q'")), (Str::lit("-nQ"), Str::lit("p"), Str::lit("invalid option -- 'Q'")), (Str::lit("--bogus"), Str::lit("p"), Str::lit("unrecognized option '--bogus'")), (Str::lit("--quiet=1"), Str::lit("p"), Str::lit("unrecognized option '--quiet=1'"))];
for (a, b, needle) in err2.iter() {
assert_exit2(&[rt::owned(&a), rt::owned(&b)], "", needle)?;
}
assert_exit2(&[Str::lit("--in-place"), Str::lit("-e"), Str::lit("s/a/b/")], "", "no input files")?;
assert_exit2(&[Str::lit("--in-place=.bak"), Str::lit("-e"), Str::lit("s/a/b/")], "", "no input files")?;
{
let _layer_55 = rt::sys::MemFs::provide();
let _layer_56 = rt::sys::env::Test::provide();

let (c1, o1, e1) = exec_raw_in_fs(&vec![raw_arg_tail("-l", b"\xff"), str_bytes("p")], "")?;
assert_eq!(c1, 2);
assert_eq!(&*o1, "");
assert!(e1.contains("invalid line-length argument"));
let (c2, o2, e2) = exec_raw_in_fs(&vec![raw_arg_tail("--line-length=", b"\xff"), str_bytes("p")], "")?;
assert_eq!(c2, 2);
assert_eq!(&*o2, "");
assert!(e2.contains("invalid line-length argument"));
let (cf, _, ef) = exec_raw_in_fs(&vec![str_bytes("-f"), raw_arg_tail("bad", b"\xfe")], "")?;
assert_eq!(cf, 2);
assert!(ef.contains("invalid UTF-8 byte sequence"));
let (ci, _, ei) = exec_raw_in_fs(&vec![raw_arg_tail("--in-place=", b"\xfe"), str_bytes("p"), str_bytes("a.txt")], "")?;
assert_eq!(ci, 2);
assert!(ei.contains("invalid UTF-8 byte sequence"));
let (co, _, eo) = exec_raw_in_fs(&vec![str_bytes("p"), raw_arg_tail("file", b"\xfe")], "")?;
assert_eq!(co, 2);
assert!(eo.contains("invalid UTF-8 byte sequence"));
rt::sys::env::Test::set("POSIXLY_CORRECT", "1");
assert_exec_in_fs_err(&[Str::lit("Q")], "hi\n", 2, "", "unknown command")?;
Ok(())
}
});
}

#[test]
fn script_syntax_address_substitution_and_missing_label_errors_report_expected_exit_codes() {
rt::testing::check(|| {
let bre = CliConfig { quiet: false, dialect: RegexDialect::Bre, in_place: None, mode: RunMode::Combined, sep: LineSep::Newline, buffering: Buffering::Buffered, posix: false, line_wrap: 70, scripts: Vec::new(), files: Vec::new() };
for bad in BRE_PARSE_FAILS.iter().copied() {
assert_parse_err(bad, &bre);
}
assert_parse_ok("1{p};2{p}", &bre);
assert_parse_err("s/a/b/gg", &bre);
assert_parse_err("s/a/b/g2g", &bre);
assert_parse_err("s/a/b/ggp", &bre);
assert_parse_ok("s/a/b/gp", &bre);
assert_parse_err("s/a{2,1}/X/", &CliConfig { dialect: RegexDialect::Ere, quiet: false, in_place: None, mode: RunMode::Combined, sep: LineSep::Newline, buffering: Buffering::Buffered, posix: false, line_wrap: 70, scripts: Vec::new(), files: Vec::new() });
assert_parse_err("s/*a/X/g", &CliConfig { dialect: RegexDialect::Ere, quiet: false, in_place: None, mode: RunMode::Combined, sep: LineSep::Newline, buffering: Buffering::Buffered, posix: false, line_wrap: 70, scripts: Vec::new(), files: Vec::new() });
assert_parse_err("s/+a/X/g", &CliConfig { dialect: RegexDialect::Ere, quiet: false, in_place: None, mode: RunMode::Combined, sep: LineSep::Newline, buffering: Buffering::Buffered, posix: false, line_wrap: 70, scripts: Vec::new(), files: Vec::new() });
assert_parse_err("s/?a/X/g", &CliConfig { dialect: RegexDialect::Ere, quiet: false, in_place: None, mode: RunMode::Combined, sep: LineSep::Newline, buffering: Buffering::Buffered, posix: false, line_wrap: 70, scripts: Vec::new(), files: Vec::new() });
assert_parse_err("s/a/X/0", &bre);
{
let _layer_58 = rt::sys::MemFs::provide();
let _layer_59 = rt::sys::stdio::Null::provide();

assert_sed("1{p};2{p}", "a\nb\n", "a\nb\n", &CliConfig { quiet: true, dialect: RegexDialect::Bre, in_place: None, mode: RunMode::Combined, sep: LineSep::Newline, buffering: Buffering::Buffered, posix: false, line_wrap: 70, scripts: Vec::new(), files: Vec::new() })?;
}
for (script, needle) in SCRIPT_SYNTAX_ERRS.iter() {
assert_exit2(&[rt::owned(&script)], "a\n", needle)?;
}
assert_exec_ok(&[Str::lit("//d")], "", "")?;
let (code, out_text, err_text) = exec_hermetic(&[Str::lit("b missing")], "a\n")?;
assert_eq!(code, 4);
assert_eq!(&*out_text, "");
assert!(err_text.contains("can't find label for jump to `missing'"));
Ok(())
});
}

#[test]
fn bre_and_ere_compilation_handles_groups_anchors_intervals_and_leading_brackets() {
rt::testing::check(|| {
let anchored = compile_sed_regex(b"^a", RegexDialect::Bre, RegexFlags { icase: false, multiline: false, null_data: false, posix: false })?;
assert!(anchored.anchored_start);
assert!(!anchored.anchored_end);
assert_eq!(anchored.num_groups, 0);
assert!(!anchored.has_captures);
let grouped = compile_sed_regex(b"\\(a\\)\\(b\\)$", RegexDialect::Bre, RegexFlags { icase: false, multiline: false, null_data: false, posix: false })?;
assert_eq!(grouped.num_groups, 2);
assert!(grouped.has_captures);
assert!(grouped.anchored_end);
assert!(!grouped.anchored_start);
let folded = compile_sed_regex(b"abc", RegexDialect::Ere, RegexFlags { icase: true, multiline: false, null_data: false, posix: false })?;
assert!(folded.icase);
assert!(!folded.multiline);
assert!(!folded.has_captures);
{
let _layer_61 = rt::sys::MemFs::provide();
let _layer_62 = rt::sys::stdio::Null::provide();

assert_sed_mode_cases(&BRE_COMPILE_CASES.map(|(x0, x1, x2, x3)| (x0, Str::from(x1), Str::from(x2), Str::from(x3))))?;
Ok(())
}
});
}

#[test]
fn regex_compilation_handles_escaped_asterisks_stacked_quantifiers_brackets_and_posix_plus() {
rt::testing::check(|| {
let bre = CliConfig { quiet: false, dialect: RegexDialect::Bre, in_place: None, mode: RunMode::Combined, sep: LineSep::Newline, buffering: Buffering::Buffered, posix: false, line_wrap: 70, scripts: Vec::new(), files: Vec::new() };
let bre_posix = CliConfig { posix: true, quiet: false, dialect: RegexDialect::Bre, in_place: None, mode: RunMode::Combined, sep: LineSep::Newline, buffering: Buffering::Buffered, line_wrap: 70, scripts: Vec::new(), files: Vec::new() };
let ere = CliConfig { dialect: RegexDialect::Ere, quiet: false, in_place: None, mode: RunMode::Combined, sep: LineSep::Newline, buffering: Buffering::Buffered, posix: false, line_wrap: 70, scripts: Vec::new(), files: Vec::new() };
for &bad in ["s/[^]/X/", "s/[\\c]/X/", "s/[\\"].iter() {
assert_parse_err(bad, &bre);
}
for &script in [r"s/a**/X/", r"s/\(a\)\{1,2\}*/X/", r"s/a*\{2\}/X/"].iter() {
assert_parse_err_exact(script, &bre, "Invalid preceding regular expression");
assert_parse_err_exact(script, &bre_posix, "Invalid preceding regular expression");
}
assert_parse_err(r"s/a\?*/X/", &bre);
assert_parse_err(r"s/a\+\{2\}/X/", &bre);
assert_parse_err(r"s/a\|**/X/", &bre_posix);
{
let _layer_65 = rt::sys::MemFs::provide();
let _layer_66 = rt::sys::stdio::Null::provide();

assert_sed_cases(&BRE_STAR_AND_BRACKET_CASES.map(|(x0, x1, x2)| (Str::from(x0), Str::from(x1), Str::from(x2))), &bre)?;
assert_sed_mode_cases(&STACKED_QUANT_CASES.map(|(x0, x1, x2, x3)| (x0, Str::from(x1), Str::from(x2), Str::from(x3))))?;
assert_sed("s/a**/X/", "aab\n", "Xb\n", &ere)?;
assert_sed(r"s/a*\+/X/", "aab\n", "Xb\n", &bre)?;
assert_sed(r"s/a*\+/X/", "aab\naa+b\n", "aab\nXb\n", &bre_posix)?;
assert_sed(r"s/a\?*/X/", "aa\n", "Xa\n", &bre_posix)?;
assert_sed(r"s/a\|\{2\}/X/", "a||\n", "X\n", &bre_posix)?;
}
assert_exec_ok(&[Str::lit("-E"), Str::lit("--posix"), Str::lit("s/a**/X/;s/[b]+/Y/g")], "aabb\n", "XY\n")?;
let posix_plus: [(Str, Str, Str); 4] = [(Str::from(r"s/[a]\+/X/g"), Str::lit("aa+\n"), Str::lit("aX\n")), (Str::from(r"s/^[a]\+//"), Str::lit("aa+\n"), Str::lit("aa+\n")), (Str::from(r"s/[a]\+$//"), Str::lit("aa+\n"), Str::lit("a\n")), (Str::from(r"s/[a]\+:[b]\+/X/g"), Str::lit("a:b a+:b+\n"), Str::lit("a:b X\n"))];
for (script, input, want) in posix_plus.iter() {
assert_exec_ok(&[Str::lit("--posix"), rt::owned(&script)], input, want)?;
}
Ok(())
});
}

#[test]
fn backreferences_end_after_one_digit_and_reject_step_budget_exhaustion() {
rt::testing::check(|| {
let bre = CliConfig { quiet: false, dialect: RegexDialect::Bre, in_place: None, mode: RunMode::Combined, sep: LineSep::Newline, buffering: Buffering::Buffered, posix: false, line_wrap: 70, scripts: Vec::new(), files: Vec::new() };
let ere = CliConfig { dialect: RegexDialect::Ere, quiet: false, in_place: None, mode: RunMode::Combined, sep: LineSep::Newline, buffering: Buffering::Buffered, posix: false, line_wrap: 70, scripts: Vec::new(), files: Vec::new() };
let bre_posix = CliConfig { posix: true, quiet: false, dialect: RegexDialect::Bre, in_place: None, mode: RunMode::Combined, sep: LineSep::Newline, buffering: Buffering::Buffered, line_wrap: 70, scripts: Vec::new(), files: Vec::new() };
let input = "aa1\na\t\n";
let pat = "s/\\(a\\|a\\)*\\(b\\|b\\)*\\(c\\)\\3/<<MATCH>>/";
let ok_in = "aaaaaaaabbbbbbbbxcc\n";
let bomb_in = "aaaaaaaaaaaabbbbbbbbbbbbxcc\n";
{
let _layer_72 = rt::sys::MemFs::provide();
let _layer_73 = rt::sys::stdio::Null::provide();

assert_sed("s/[[:digit:]]\\+/N/", "abc123\n", "abcN\n", &bre)?;
assert_sed("s/\\(a\\)\\(b\\)\\(c\\)/\\3\\2\\1/", "abc\n", "cba\n", &bre)?;
assert_sed("s/\\(a\\)\\(b\\)\\(c\\)\\(d\\)\\(e\\)\\(f\\)\\(g\\)\\(h\\)\\(i\\)/\\9\\8\\7\\6\\5\\4\\3\\2\\1/", "abcdefghi\n", "ihgfedcba\n", &bre)?;
assert_sed(r"s/\(a\)\11/X/", input, "X\na\t\n", &bre)?;
assert_sed(r"/\(a\)\11/d", input, "a\t\n", &bre)?;
assert_sed(r"s/(a)\10/X/", "aa0\n", "X\n", &ere)?;
assert_sed(r"s/(a)(b)(c)(d)(e)(f)(g)(h)(i)(j)\10/X/", "abcdefghija0\nabcdefghijj\n", "X\nabcdefghijj\n", &ere)?;
assert_sed(r"s/(a)\1\o061/X/", input, "X\na\t\n", &ere)?;
assert_sed(r"s/\(a\)\11/\11:\01/", input, "a1:aa11\na\t\n", &bre_posix)?;
assert_sed(r"s/[\11]/X/g", "1\\\t\n", "XX\t\n", &bre)?;
assert_sed(r"s/\011/X/;s/\o011/Y/", "011\t\n", "XY\n", &bre)?;
assert_sed(pat, ok_in, "aaaaaaaabbbbbbbbx<<MATCH>>\n", &bre)?;
let sub_err = match 'try_69: {
let _ = match run_vm_str(pat, bomb_in, &bre) { Ok(v) => v, Err(e) => break 'try_69 Err(e) };
Ok(Str::new())
} { Ok(v) => v, Err(SedError { msg, .. }) => msg.clone(), };
assert!(sub_err.contains("step limit"));
let addr_err = match 'try_71: {
let _ = match run_vm_str("/\\(a\\|a\\)*\\(b\\|b\\)*\\(c\\)\\3/d", bomb_in, &bre) { Ok(v) => v, Err(e) => break 'try_71 Err(e) };
Ok(Str::new())
} { Ok(v) => v, Err(SedError { msg, .. }) => msg, };
assert!(addr_err.contains("step limit"));
}
{
let _layer_74 = rt::sys::MemFs::provide();
let _layer_75 = rt::sys::env::Test::provide();

rt::sys::write_text("/budget_in.txt", bomb_in)?;
let (code, _, _) = exec_in_fs(&[Str::lit("-i"), rt::owned(&pat), Str::lit("/budget_in.txt")], "")?;
assert!(code != 0);
assert_eq!(&*rt::sys::fs::read_text("/budget_in.txt")?, AsRef::<str>::as_ref(&bomb_in));
Ok(())
}
});
}

#[test]
fn substitution_handles_flags_captures_case_escapes_zero_length_matches_and_word_boundaries() {
rt::testing::check(|| {
{
let _layer_76 = rt::sys::MemFs::provide();
let _layer_77 = rt::sys::stdio::Null::provide();

assert_sed_mode_cases(&SUBST_CASES.map(|(x0, x1, x2, x3)| (x0, Str::from(x1), Str::from(x2), Str::from(x3))))?;
}
for (script, input, want) in WORD_BOUNDARY_CASES.iter() {
assert_exec_ok(&[rt::owned(&script)], input, want)?;
}
assert_exec_ok(&[Str::lit("-E"), Str::lit("s/^foo|bar/X/g")], "foobar foo bar\n", "XX foo X\n")?;
{
let _layer_79 = rt::sys::MemFs::provide();
let _layer_80 = rt::sys::env::Test::provide();

let no_chunks: [u64; 0] = [];
let ExecBytes { code: cg, out_buf: og, err_buf: eg, write_lens: _ } = exec_bytes_full(&raw_words(&[Str::lit("s/\\bfoo/bar/g")]), b"\xfffoo xfoo foo\n", &no_chunks);
assert_eq!(cg, 0);
assert_eq!(eg.len() as u64, 0);
assert!(&og == b"\xffbar xfoo bar\n");
let ExecBytes { code: c2, out_buf: o2, err_buf: e2, write_lens: _ } = exec_bytes_full(&raw_words(&[Str::lit("s/\\bfoo/bar/2")]), b"\xfffoo xfoo foo\n", &no_chunks);
assert_eq!(c2, 0);
assert_eq!(e2.len() as u64, 0);
assert!(&o2 == b"\xfffoo xfoo bar\n");
Ok(())
}
});
}

#[test]
fn alternation_captures_and_non_dfa_backends_pick_posix_leftmost_longest_matches() {
rt::testing::check(|| {
let ere = CliConfig { dialect: RegexDialect::Ere, quiet: false, in_place: None, mode: RunMode::Combined, sep: LineSep::Newline, buffering: Buffering::Buffered, posix: false, line_wrap: 70, scripts: Vec::new(), files: Vec::new() };
let ere_nul = CliConfig { dialect: RegexDialect::Ere, sep: LineSep::Nul, quiet: false, in_place: None, mode: RunMode::Combined, buffering: Buffering::Buffered, posix: false, line_wrap: 70, scripts: Vec::new(), files: Vec::new() };
let dot_prog = parse_prog("s/.|.../X/", &ere)?;
assert!(dot_prog.regexes.len() >= 1);
let uses_pike = match &dot_prog.regexes[0].engine {
RegexEngine::Dfa { matcher, .. } => matcher.uses_pike(),
_ => false,
};
assert!(uses_pike);
let mut wide_arms = Str::with_capacity(320);
for d1 in 0u64..7 {
for d0 in 0u64..10 {
if !wide_arms.is_empty() {
wide_arms.push_str("|");
}
wide_arms.push_str("k");
rt::text::push_u64(&mut wide_arms, d1);
rt::text::push_u64(&mut wide_arms, d0);
}
}
{
let _layer_83 = rt::sys::MemFs::provide();
let _layer_84 = rt::sys::stdio::Null::provide();

assert_sed_mode_cases(&ALT_AND_LEFTMOST_CASES.map(|(x0, x1, x2, x3)| (x0, Str::from(x1), Str::from(x2), Str::from(x3))))?;
assert_sed(&rt::text(&[&"s/", &wide_arms, &"|a|ab/[&]/g"]), "ab a k00\n", "[ab] [a] [k00]\n", &ere)?;
assert_sed(&rt::text(&[&"s/(", &wide_arms, &")|(a)|(ab)/[&][\\2][\\3]/g"]), "ab a\n", "[ab][][ab] [a][a][]\n", &ere)?;
assert_fast_eq("s/\\xff|\\xff\\xff\\xff/X/g", b"\xff\xff\xff\xff\n", b"XX\n", &ere)?;
let raw_in = *b"\x80\x81\x82\xff\n";
assert_fast_eq("s/.|.../X/g", &raw_in, b"XX\n", &ere)?;
assert_fast_eq("s/(.)|(...)/[\\2:\\1]/g", &raw_in, b"[\x80\x81\x82:][:\xff]\n", &ere)?;
assert_fast_eq("s/(.)|(...)/[\\1:\\2]/g", b"abcdefg\nab\nc\n", b"[:abc][:def][g:]\n[a:][b:]\n[c:]\n", &ere)?;
assert_fast_eq("/a/s/.|.../X/", b"abc\nxyz\n", b"X\nxyz\n", &ere)?;
assert_fast_eq("s/.|.../X/g;s/X/Y/g", b"abcdefg\n", b"YYY\n", &ere)?;
assert_fast_eq("s/.|.../X/g", b"abcdefg\x00a\nb\x00", b"XXX\x00X\x00", &ere_nul)?;
}
{
let _layer_85 = rt::sys::MemFs::provide();
let _layer_86 = rt::sys::env::Test::provide();

rt::sys::write_text("/alt_cap.txt", "ab\n")?;
assert_exec_in_fs_ok(&[Str::lit("-E"), Str::lit("-i"), Str::lit("s/(a|ab)/\\1/"), Str::lit("/alt_cap.txt")], "", "")?;
assert_eq!(&*rt::sys::fs::read_text("/alt_cap.txt")?, "ab\n");
Ok(())
}
});
}

#[test]
fn capture_replacements_keep_posix_right_context_at_the_match_end() {
rt::testing::check(|| {
let ere = CliConfig { dialect: RegexDialect::Ere, quiet: false, in_place: None, mode: RunMode::Combined, sep: LineSep::Newline, buffering: Buffering::Buffered, posix: false, line_wrap: 70, scripts: Vec::new(), files: Vec::new() };
let ere_nul = CliConfig { dialect: RegexDialect::Ere, sep: LineSep::Nul, quiet: false, in_place: None, mode: RunMode::Combined, buffering: Buffering::Buffered, posix: false, line_wrap: 70, scripts: Vec::new(), files: Vec::new() };
let cases: &[(Str, Str, Str)] = &[(Str::lit("s/\\b(un|under)\\B/&-/"), Str::lit("understand\n"), Str::lit("under-stand\n")), (Str::lit("s/\\b(un|under)\\B/\\1-/"), Str::lit("understand\n"), Str::lit("under-stand\n")), (Str::lit("s/\\b(un|under)\\B/\\1-/"), Str::lit("x understand\n"), Str::lit("x under-stand\n")), (Str::lit("s/(fo)|(foo$)|(foo)/[\\1|\\2|\\3]/"), Str::lit("foobar\n"), Str::lit("[||foo]bar\n")), (Str::lit("s/(fo)|(foo$)/[\\1|\\2]/"), Str::lit("foo\n"), Str::lit("[|foo]\n")), (Str::lit("s/(foo)\\b/[\\1]/"), Str::lit("foobar\n"), Str::lit("foobar\n")), (Str::lit("s/(foo)\\b/[\\1]/"), Str::lit("foo bar\n"), Str::lit("[foo] bar\n")), (Str::lit("s/(fo)|(foo\\b)|(foo)/[\\1|\\2|\\3]/"), Str::lit("foobar\n"), Str::lit("[||foo]bar\n")), (Str::lit("s/(fo)|(foo\\b)/[\\1|\\2]/"), Str::lit("foo bar\n"), Str::lit("[|foo] bar\n")), (Str::lit("s/(foo)\\>/[\\1]/"), Str::lit("foobar\n"), Str::lit("foobar\n")), (Str::lit("s/(foo)\\>/[\\1]/"), Str::lit("foo bar\n"), Str::lit("[foo] bar\n")), (Str::lit("s/(fo)|(foo\\>)|(foo)/[\\1|\\2|\\3]/"), Str::lit("foobar\n"), Str::lit("[||foo]bar\n")), (Str::lit("s/(fo)|(foo\\>)/[\\1|\\2]/"), Str::lit("foo bar\n"), Str::lit("[|foo] bar\n")), (Str::lit("s/(a )|(a  \\<)/[\\1|\\2]/"), Str::lit("a  b\n"), Str::lit("[|a  ]b\n")), (Str::lit("s/(a )|(a  \\<)/[\\1|\\2]/"), Str::lit("a  !\n"), Str::lit("[a |] !\n")), (Str::lit("N;s/(fo)|(foo$)|(foo)/[\\1|\\2|\\3]/m"), Str::lit("foo!bar\nx\n"), Str::lit("[||foo]!bar\nx\n")), (Str::lit("N;s/(fo)|(foo$)/[\\1|\\2]/m"), Str::lit("foo\nbar\n"), Str::lit("[|foo]\nbar\n")), (Str::lit("N;s/(fo)|(foo\\')|(foo)/[\\1|\\2|\\3]/m"), Str::lit("foo\nbar\n"), Str::lit("[||foo]\nbar\n")), (Str::lit("s/\\b(un|under)\\B/\\1-/I"), Str::lit("Understand\n"), Str::lit("Under-stand\n")), (Str::lit("s/\\b(un|under)\\B/\\1-/I"), Str::lit("UNDERstand\n"), Str::lit("UNDER-stand\n"))];
{
let _layer_89 = rt::sys::MemFs::provide();
let _layer_90 = rt::sys::stdio::Null::provide();

assert_sed_cases(cases, &ere)?;
assert_sed("s/\\b\\(un\\|under\\)\\B/\\1-/", "understand\n", "under-stand\n", &CliConfig { quiet: false, dialect: RegexDialect::Bre, in_place: None, mode: RunMode::Combined, sep: LineSep::Newline, buffering: Buffering::Buffered, posix: false, line_wrap: 70, scripts: Vec::new(), files: Vec::new() })?;
let mut deep: Str = Str::with_capacity(128);
deep.push_str("s/\\b");
for _i in 0..31u64 {
deep.push_str("(");
}
deep.push_str("un|under");
for _i in 0..31u64 {
deep.push_str(")");
}
deep.push_str("\\B/\\1-/");
assert_sed(&deep, "understand\n", "under-stand\n", &ere)?;
assert_fast_eq("s/\\b(un|under)\\B/\\1-/g", b"understand\n", b"under-stand\n", &ere)?;
assert_fast_eq("s/(fo)|(foo$)|(foo)/[\\1|\\2|\\3]/g", b"foobar\n", b"[||foo]bar\n", &ere)?;
assert_fast_eq("s/(fo)|(foo)|(XYZ)/[\\1|\\2|\\3]/g", b"foobar foo\n", b"[|foo|]bar [|foo|]\n", &ere)?;
assert_fast_eq("s/(fo)|(foo$)|(foo)/[\\1|\\2|\\3]/g", b"foo\x00\n", b"[||foo]\x00\n", &ere)?;
assert_fast_eq("s/(fo)|(foo$)|(foo)/[\\1|\\2|\\3]/g", b"foo\r\n", b"[||foo]\r\n", &ere)?;
assert_fast_eq("s/(fo)|(foo$)|(foo)/[\\1|\\2|\\3]/g", b"foo\x80\n", b"[||foo]\x80\n", &ere)?;
assert_fast_eq("s/(fo)|(foo$)|(foo)/[\\1|\\2|\\3]/g", b"foo\xc3\xa9\n", b"[||foo]\xc3\xa9\n", &ere)?;
assert_fast_eq("s/(fo)|(foo$)|(foo)/[\\1|\\2|\\3]/g", b"foo\xff\n", b"[||foo]\xff\n", &ere)?;
assert_fast_eq("s/(fo)|(foo$)|(foo)/[\\1|\\2|\\3]/gm", b"foobar\x00", b"[||foo]bar\x00", &ere_nul)?;
assert_fast_eq("s/(fo)|(foo$)|(foo)/[\\1|\\2|\\3]/gm", b"foo\nbar\x00", b"[||foo]\nbar\x00", &ere_nul)?;
assert_fast_eq("s/(\\xa9)|(\\xa9\\xa9$)|(\\xa9\\xa9)/[\\1|\\2|\\3]/g", b"\xc3\xa9\xa9x\n", b"\xc3[||\xa9\xa9]x\n", &ere)?;
assert_fast_eq("s/(\\xa9)|(\\xa9\\xa9\\<)/[\\1|\\2]/g", b"\xc3\xa9\xa9x\n", b"\xc3[|\xa9\xa9]x\n", &ere)?;
}
{
let _layer_91 = rt::sys::MemFs::provide();
let _layer_92 = rt::sys::env::Test::provide();

rt::sys::write_text("/caps.txt", "understand\n")?;
assert_exec_in_fs_ok(&[Str::lit("-E"), Str::lit("-i"), Str::lit("s/\\b(un|under)\\B/\\1-/g"), Str::lit("/caps.txt")], "", "")?;
assert_eq!(&*rt::sys::fs::read_text("/caps.txt")?, "under-stand\n");
rt::sys::write_text("/caps.txt", "foobar\n")?;
assert_exec_in_fs_ok(&[Str::lit("-E"), Str::lit("-i"), Str::lit("s/(fo)|(foo$)|(foo)/[\\1|\\2|\\3]/g"), Str::lit("/caps.txt")], "", "")?;
assert_eq!(&*rt::sys::fs::read_text("/caps.txt")?, "[||foo]bar\n");
Ok(())
}
});
}

#[test]
fn empty_regex_substitution_matches_gnu_and_posix_backreference_rules() {
rt::testing::check(|| {
assert_exit2(&[Str::lit("s//\\1/")], "foo\n", "no previous regular expression")?;
assert_exit2(&[Str::lit("--posix"), Str::lit("s//\\1/")], "foo\n", "no previous regular expression")?;
assert_exit2(&[Str::lit("y/a/a/;s//\\1/")], "a\n", "no previous regular expression")?;
assert_exit2(&[Str::lit("/foo/s//\\1/")], "foo\n", "invalid reference")?;
assert_exit2(&[Str::lit("/\\(foo\\)/s//\\2/")], "foo\n", "invalid reference")?;
assert_exit2(&[Str::lit("-E"), Str::lit("/(foo)/s//\\2/")], "foo\n", "invalid reference")?;
assert_exit2(&[Str::lit("/foo/p;s//\\1/")], "foo\n", "invalid reference")?;
assert_exit2(&[Str::lit("/foo/p;s//\\1/")], "bar\n", "invalid reference")?;
assert_exit2(&[Str::lit("/foo/p;//p;s//\\1/")], "foo\n", "invalid reference")?;
assert_exit2(&[Str::lit("s/foo/foo/;/bar/s//\\1/")], "bar\n", "invalid reference")?;
assert_exit2(&[Str::lit("1{/foo/s//foo/;};2{/foo/s//\\1/;}")], "foo\nfoo\n", "invalid reference")?;
assert_exec_ok(&[Str::lit("-E"), Str::lit("--posix"), Str::lit("/(foo)/s//\\2/")], "foo\n", "\n")?;
{
let _layer_93 = rt::sys::MemFs::provide();
let _layer_94 = rt::sys::stdio::Null::provide();

assert_sed_mode_cases(&EMPTY_RE_CASES.map(|(x0, x1, x2, x3)| (x0, Str::from(x1), Str::from(x2), Str::from(x3))))?;
Ok(())
}
});
}

#[test]
fn gnu_control_escapes_decode_in_patterns_replacements_transliteration_and_command_text() {
rt::testing::check(|| {
let bre = CliConfig { quiet: false, dialect: RegexDialect::Bre, in_place: None, mode: RunMode::Combined, sep: LineSep::Newline, buffering: Buffering::Buffered, posix: false, line_wrap: 70, scripts: Vec::new(), files: Vec::new() };
let nul_bre = CliConfig { sep: LineSep::Nul, quiet: false, dialect: RegexDialect::Bre, in_place: None, mode: RunMode::Combined, buffering: Buffering::Buffered, posix: false, line_wrap: 70, scripts: Vec::new(), files: Vec::new() };
for &bad in ["y/a\\", "y/a/b\\", "y/a/b/\\", "y1a1\\x411", "y/a/\\c//", "y/a/\n/", "y/a/\\c\n/"].iter() {
assert_parse_err(bad, &bre);
}
{
let _layer_98 = rt::sys::MemFs::provide();
let _layer_99 = rt::sys::stdio::Null::provide();

assert_sed_mode_cases(&GNU_ESC_CASES.map(|(x0, x1, x2, x3)| (x0, Str::from(x1), Str::from(x2), Str::from(x3))))?;
for (script, want) in DELIM_ESC_SUB_CASES.iter() {
assert_sed(script, "z\n", want, &bre)?;
}
for (script, input) in DELIM_ESC_Y_CASES.iter() {
assert_sed(script, input, "Z\n", &bre)?;
}
assert_sed("s/a/\\c\\\\f/", "a\n", "\x1cf\n", &bre)?;
assert_sed("s/\\c\\\\/X/", "\x1c\n", "X\n", &bre)?;
assert_sed("s/[\\c\\\\f]/X/g", "\x1cf\\\n", "XX\\\n", &bre)?;
assert_sed("1a\\\\c\\\\f", "row\n", "row\n\x1cf\n", &bre)?;
assert_sed("y/a/\\c\\//", "a\n", "o\n", &bre)?;
assert_sed("s/a/\\c\\//", "a\n", "o\n", &bre)?;
assert_sed("y/a/\\\n/", "a\n", "\n\n", &bre)?;
assert_fast_eq("s/\\f//g", b"coffee\x0cflag\n", b"coffeeflag\n", &bre)?;
assert_fast_eq("y/\\a\\f\\v/AFV/", b"\x07\x0c\x0b\n", b"AFV\n", &bre)?;
assert_fast_eq("y/\\x0a/Z/", b"a\nb\n", b"a\nb\n", &bre)?;
let nul_ab = nul_records(&[Str::lit("a"), Str::lit("b")]);
assert_fast_eq("y/\\x00/Z/", &nul_ab, &nul_ab, &nul_bre)?;
assert_sed("y/\\x00/Z/", "a\x00b\n", "aZb\n", &bre)?;
assert_fast_eq("y/\\x00/Z/", b"a\x00b\n", b"aZb\n", &bre)?;
Ok(())
}
});
}

#[test]
fn control_escapes_decode_backslash_c_backslash_lf_reject_recursive_escapes_and_stop_at_a_i_c_newlines() {
rt::testing::check(|| {
let bre = CliConfig { quiet: false, dialect: RegexDialect::Bre, in_place: None, mode: RunMode::Combined, sep: LineSep::Newline, buffering: Buffering::Buffered, posix: false, line_wrap: 70, scripts: Vec::new(), files: Vec::new() };
let bre_posix = CliConfig { posix: true, quiet: false, dialect: RegexDialect::Bre, in_place: None, mode: RunMode::Combined, sep: LineSep::Newline, buffering: Buffering::Buffered, line_wrap: 70, scripts: Vec::new(), files: Vec::new() };
let ere = CliConfig { dialect: RegexDialect::Ere, quiet: false, in_place: None, mode: RunMode::Combined, sep: LineSep::Newline, buffering: Buffering::Buffered, posix: false, line_wrap: 70, scripts: Vec::new(), files: Vec::new() };
let nul_bre = CliConfig { sep: LineSep::Nul, quiet: false, dialect: RegexDialect::Bre, in_place: None, mode: RunMode::Combined, buffering: Buffering::Buffered, posix: false, line_wrap: 70, scripts: Vec::new(), files: Vec::new() };
for cfg in [CliConfig { quiet: false, dialect: RegexDialect::Bre, in_place: None, mode: RunMode::Combined, sep: LineSep::Newline, buffering: Buffering::Buffered, posix: false, line_wrap: 70, scripts: Vec::new(), files: Vec::new() }, CliConfig { posix: true, quiet: false, dialect: RegexDialect::Bre, in_place: None, mode: RunMode::Combined, sep: LineSep::Newline, buffering: Buffering::Buffered, line_wrap: 70, scripts: Vec::new(), files: Vec::new() }].iter() {
let bad_label = match 'try_101: {
let _ = match parse_prog("1a\\\nfoo\\c\nbar\n", cfg) { Ok(v) => v, Err(e) => break 'try_101 Err(e) };
Ok(false)
} { Ok(v) => v, Err(SedError { code, msg }) => code == 4 && msg.contains("can't find label"), };
assert!(bad_label);
assert_parse_err("1a\\\nfoo\\c\n{\n", cfg);
}
assert_parse_err("s/[\\c\n]/X/", &bre);
{
let _layer_102 = rt::sys::MemFs::provide();
let _layer_103 = rt::sys::stdio::Null::provide();

assert_sed_both_modes(&TRAILING_C_CASES.map(|(x0, x1, x2)| (Str::from(x0), Str::from(x1), Str::from(x2))))?;
assert_sed_both_modes(&CTRL_ESC_OK_CASES.map(|(x0, x1, x2)| (Str::from(x0), Str::from(x1), Str::from(x2))))?;
assert_sed("s/\\c\\\n/X/", "J\n", "X\n", &ere)?;
assert_sed_bytes("s/a\\\nb/X/", b"a\nb\x00", b"X\x00", &nul_bre)?;
assert_sed_bytes("s/a\\\nb/X/", b"ab\x00", b"ab\x00", &nul_bre)?;
assert_sed("s/[\\c\\\\]/X/", "\x1c\n", "X\n", &bre)?;
assert_sed("s/[\\c\\a]/X/", "a\n", "X\n", &bre_posix)?;
assert_sed("s&a&\\\\\\&&", "a\n", "\\&\n", &bre)?;
}
for script in CTRL_ESC_REC_ALL.iter().copied() {
assert_parse_err_exact(script, &bre, RECURSIVE_CTRL_ESCAPE);
assert_parse_err_exact(script, &bre_posix, RECURSIVE_CTRL_ESCAPE);
}
assert_parse_err_exact("s/\\c\\n/X/", &ere, RECURSIVE_CTRL_ESCAPE);
for script in CTRL_ESC_REC_BR.iter().copied() {
assert_parse_err_exact(script, &bre, RECURSIVE_CTRL_ESCAPE);
}
for script in CTRL_ESC_UNTERM.iter().copied() {
let err = parse_err_msg(script, &bre);
assert!(err.contains("unterminated"));
assert!(!err.contains("recursive"));
let err_p = parse_err_msg(script, &bre_posix);
assert!(err_p.contains("unterminated"));
assert!(!err_p.contains("recursive"));
}
Ok(())
});
}

#[test]
fn unpaired_trailing_backslashes_and_escaped_source_boundary_newlines_follow_gnu_and_posix_rules() {
rt::testing::check(|| {
let bre = CliConfig { quiet: false, dialect: RegexDialect::Bre, in_place: None, mode: RunMode::Combined, sep: LineSep::Newline, buffering: Buffering::Buffered, posix: false, line_wrap: 70, scripts: Vec::new(), files: Vec::new() };
let bre_posix = CliConfig { posix: true, quiet: false, dialect: RegexDialect::Bre, in_place: None, mode: RunMode::Combined, sep: LineSep::Newline, buffering: Buffering::Buffered, line_wrap: 70, scripts: Vec::new(), files: Vec::new() };
{
let _layer_114 = rt::sys::MemFs::provide();
let _layer_115 = rt::sys::stdio::Null::provide();

for (script, want) in UNPAIRED_BS_CASES.iter() {
assert_sed(script, "x\n", want, &bre)?;
assert_parse_err_exact(script, &bre_posix, "incomplete command");
}
for (script, want) in PAIRED_BS_CASES.iter() {
assert_sed(script, "x\n", want, &bre)?;
assert_sed(script, "x\n", want, &bre_posix)?;
}
let expr2: [(Str, Str, Str); 8] = [(Str::lit("1afoo\\"), Str::lit("bar\\"), Str::lit("x\nfoo\nbar\n")), (Str::lit("1a\\\\\\"), Str::lit("bar\\"), Str::lit("x\n\\\nbar\n")), (Str::lit("1a\\\\\\\\\\"), Str::lit("bar\\"), Str::lit("x\n\\\\\\\nbar\n")), (Str::lit("1a\\\\\\"), Str::lit("\\"), Str::lit("x\n\\\n\n")), (Str::lit("1a\\\\"), Str::lit("p"), Str::lit("x\nx\n\n")), (Str::lit("1a\\\\\\"), Str::lit("bar"), Str::lit("x\n\nbar\n")), (Str::lit("1a\\\\\\\\\\"), Str::lit("bar"), Str::lit("x\n\\\nbar\n")), (Str::lit("1afoo\\c\\"), Str::lit("bar"), Str::lit("x\nfooJbar\n"))];
for (a, b, want) in expr2.iter() {
assert_eq!(&*run_exprs_str(&[rt::owned(&a), rt::owned(&b)])?, AsRef::<str>::as_ref(&want));
}
let expr3: [(Str, Str, Str, Str); 10] = [(Str::lit("1a\\"), Str::lit("foo\\"), Str::lit("bar\\"), Str::lit("x\nfoo\nbar\n")), (Str::lit("1a\\"), Str::lit("foo\\n\\"), Str::lit("baz\\n\\\nqux\\"), Str::lit("x\nfoo\\n\nbaz\\n\\\nqux\n")), (Str::lit("1a\\"), Str::lit("foo\\\\\\"), Str::lit("bar\\"), Str::lit("x\nfoo\\\\\nbar\n")), (Str::lit("1a\\"), Str::lit("\\"), Str::lit("bar\\"), Str::lit("x\n\nbar\n")), (Str::lit("1a\\"), Str::lit("foo\\"), Str::lit("\\"), Str::lit("x\nfoo\n\n")), (Str::lit("1a\\"), Str::lit("foo\\c\\"), Str::lit("bar\\"), Str::lit("x\nfoo\\c\nbar\n")), (Str::lit("1a\\"), Str::lit("foo\\a\\"), Str::new(), Str::lit("x\nfoo\x07\n\n")), (Str::lit("1a\\"), Str::lit("foo\\c\\"), Str::lit("p"), Str::lit("x\nfooJp\n")), (Str::lit("1a\\"), Str::lit("foo\\c\\"), Str::new(), Str::lit("x\nfooJ\n")), (Str::lit("1a\\"), Str::lit("foo\\c\\\\\\"), Str::lit("bar"), Str::lit("x\nfoo\x1c\nbar\n"))];
for (a, b, c, want) in expr3.iter() {
assert_eq!(&*run_exprs_str(&[rt::owned(&a), rt::owned(&b), rt::owned(&c)])?, AsRef::<str>::as_ref(&want));
}
rt::sys::write_text("/s1.sed", "1a\\\nfoo\\n\\")?;
rt::sys::write_text("/s2.sed", "bar\\")?;
let fsrcs: Vec<ScriptSource> = vec![ScriptSource::File(Str::lit("/s1.sed")), ScriptSource::File(Str::lit("/s2.sed"))];
assert_eq!(&*run_sources_str(&fsrcs)?, "x\nfoo\\n\nbar\n");
rt::sys::write_text("/sp1.sed", "1a\\\nfoo\\\n")?;
rt::sys::write_text("/spc.sed", "1a\\\nfoo\\c\\\n")?;
let psrcs: Vec<ScriptSource> = vec![ScriptSource::File(Str::lit("/sp1.sed")), ScriptSource::Expr(str_bytes("p"))];
assert_eq!(&*run_sources_str(&psrcs)?, "x\nx\nfoo\n\n");
assert_eq!(&*sources_err_msg(&psrcs, &bre_posix), "");
rt::sys::write_text("/sp2.sed", "bar\\\n")?;
let msrcs: Vec<ScriptSource> = vec![ScriptSource::File(Str::lit("/s1.sed")), ScriptSource::File(Str::lit("/sp2.sed")), ScriptSource::Expr(str_bytes("p"))];
assert_eq!(&*run_sources_str(&msrcs)?, "x\nx\nfoo\n\nbar\n\n");
let pcsrcs: Vec<ScriptSource> = vec![ScriptSource::File(Str::lit("/spc.sed")), ScriptSource::Expr(str_bytes("p"))];
assert_eq!(&*sources_err_msg(&pcsrcs, &bre), RECURSIVE_CTRL_ESCAPE);
for &pair in [["1a\\\\\\", "foo"], ["1a\\", "foo"], ["1a\\", "foo\\"]].iter() {
let srcs: Vec<ScriptSource> = vec![ScriptSource::Expr(str_bytes(pair[0])), ScriptSource::Expr(str_bytes(pair[1]))];
assert_eq!(&*sources_err_msg(&srcs, &bre_posix), "incomplete command");
}
assert_eq!(&*sources_err_msg(&fsrcs, &bre_posix), "incomplete command");
for pair in EXPR_BOUNDARY_PAIRS.iter() {
let srcs: Vec<ScriptSource> = vec![ScriptSource::Expr(str_bytes(&pair[0])), ScriptSource::Expr(str_bytes(&pair[1]))];
assert!(sources_err_msg(&srcs, &bre).contains("unterminated"));
assert!(sources_err_msg(&srcs, &bre_posix).contains("unterminated"));
}
for pair in FILE_BOUNDARY_PAIRS.iter() {
rt::sys::write_text("/r1.sed", &pair[0])?;
rt::sys::write_text("/r2.sed", &pair[1])?;
let rsrcs: Vec<ScriptSource> = vec![ScriptSource::File(Str::lit("/r1.sed")), ScriptSource::File(Str::lit("/r2.sed"))];
assert!(sources_err_msg(&rsrcs, &bre).contains("unterminated"));
assert!(sources_err_msg(&rsrcs, &bre_posix).contains("unterminated"));
}
Ok(())
}
});
}

#[test]
fn posix_mode_filters_gnu_extensions_while_preserving_non_bracket_escapes() {
rt::testing::check(|| {
let bre = CliConfig { quiet: false, dialect: RegexDialect::Bre, in_place: None, mode: RunMode::Combined, sep: LineSep::Newline, buffering: Buffering::Buffered, posix: false, line_wrap: 70, scripts: Vec::new(), files: Vec::new() };
let bre_posix = CliConfig { posix: true, quiet: false, dialect: RegexDialect::Bre, in_place: None, mode: RunMode::Combined, sep: LineSep::Newline, buffering: Buffering::Buffered, line_wrap: 70, scripts: Vec::new(), files: Vec::new() };
for &bad in ["Q", "s/a/b/I", "s/a/b/i", "1,+2p", "/abc/Ip", "/abc/Mp", "\\#abc#Ip", "\\#abc#Mp", "a hello", "i hello", "c hello"].iter() {
assert_parse_err(bad, &bre_posix);
}
for &good in ["s/a/b/g", "a\\\nhello", "a\\hello", "\\#abc#p", "/abc/p"].iter() {
assert_parse_ok(good, &bre_posix);
}
{
let _layer_118 = rt::sys::MemFs::provide();
let _layer_119 = rt::sys::stdio::Null::provide();

assert_sed_cases(&POSIX_ESC_CASES.map(|(x0, x1, x2)| (Str::from(x0), Str::from(x1), Str::from(x2))), &bre_posix)?;
assert_sed("N;s/[\\n]/Z/g", "a\nn\n", "aZn\n", &bre)?;
}
assert_exec_ok(&[Str::lit("--posix"), Str::lit("-E"), Str::lit("s/\\f//g")], "f\x0c\n", "f\n")?;
{
let _layer_120 = rt::sys::MemFs::provide();
let _layer_121 = rt::sys::env::Test::provide();

rt::sys::fs::make_dir_all("/gnu-escapes")?;
rt::sys::write_text("/gnu-escapes/input_gnu.txt", "coffee\x0cflag\n")?;
assert_exec_in_fs_ok(&[Str::lit("-i"), Str::lit("s/\\f//g"), Str::lit("/gnu-escapes/input_gnu.txt")], "", "")?;
assert_eq!(&*rt::sys::fs::read_text("/gnu-escapes/input_gnu.txt")?, "coffeeflag\n");
assert!(!has_temp_files("/gnu-escapes")?);
rt::sys::env::Test::set("POSIXLY_CORRECT", "1");
rt::sys::write_text("/gnu-escapes/input_posix.txt", "coffee\x0cflag\n")?;
assert_exec_in_fs_ok(&[Str::lit("-i"), Str::lit("s/\\f//g"), Str::lit("/gnu-escapes/input_posix.txt")], "", "")?;
assert_eq!(&*rt::sys::fs::read_text("/gnu-escapes/input_posix.txt")?, "coffeeflag\n");
assert!(!has_temp_files("/gnu-escapes")?);
Ok(())
}
});
}

#[test]
fn transliteration_addresses_steps_ranges_and_numeric_saturation_match_expected_behavior() {
rt::testing::check(|| {
let bre = CliConfig { quiet: false, dialect: RegexDialect::Bre, in_place: None, mode: RunMode::Combined, sep: LineSep::Newline, buffering: Buffering::Buffered, posix: false, line_wrap: 70, scripts: Vec::new(), files: Vec::new() };
let quiet = CliConfig { quiet: true, dialect: RegexDialect::Bre, in_place: None, mode: RunMode::Combined, sep: LineSep::Newline, buffering: Buffering::Buffered, posix: false, line_wrap: 70, scripts: Vec::new(), files: Vec::new() };
let bre_posix = CliConfig { posix: true, quiet: false, dialect: RegexDialect::Bre, in_place: None, mode: RunMode::Combined, sep: LineSep::Newline, buffering: Buffering::Buffered, line_wrap: 70, scripts: Vec::new(), files: Vec::new() };
assert_parse_err("5,3~0d", &bre_posix);
assert_parse_err("0~0,/2/p", &bre_posix);
{
let _layer_122 = rt::sys::MemFs::provide();
let _layer_123 = rt::sys::stdio::Null::provide();

assert_sed_mode_cases(&TRANSLIT_AND_ADDR_CASES.map(|(x0, x1, x2, x3)| (x0, Str::from(x1), Str::from(x2), Str::from(x3))))?;
let seven = "1\n2\n3\n4\n5\n6\n7\n";
assert_sed("5,3~0d", seven, "1\n2\n3\n4\n6\n7\n", &bre)?;
assert_fast_matches_vm("5,3~0d", seven.as_bytes(), &bre)?;
assert_sed("3,3~0p", seven, "3\n", &quiet)?;
assert_sed("3,5~0p", seven, "3\n4\n5\n", &quiet)?;
assert_sed("5d;3,5~0p", seven, "3\n4\n", &quiet)?;
assert_sed("/[35]/,1~0p", seven, "3\n5\n", &quiet)?;
assert_sed("3,0~0p", seven, "3\n", &quiet)?;
assert_fast_matches_vm("3,0~0p", seven.as_bytes(), &quiet)?;
let four = "1\n2\n3\n4\n";
assert_sed("2d;2~0,$p", four, "3\n4\n", &quiet)?;
assert_sed("2d;2~0,1~0p", four, "", &quiet)?;
assert_sed("0~0,/2/p", four, "1\n2\n", &quiet)?;
let five = "1\n2\n3\n4\n5\n";
assert_sed("3,2~1p", five, "3\n", &quiet)?;
assert_sed("3,2~2p", five, "3\n4\n", &quiet)?;
assert_sed_code("q 99999999999999999999", "a\n", "a\n", 255, &bre)?;
assert_sed_code("Q 99999999999999999999", "a\n", "", 255, &bre)?;
assert_sed_code("q 256", "a\n", "a\n", 0, &bre)?;
assert_sed_code("q 257", "a\n", "a\n", 1, &bre)?;
assert_fast_eq("1,99999999999999999999d", b"a\nb\n", b"", &bre)?;
assert_fast_eq("1,+99999999999999999999p", b"a\nb\n", b"a\nb\n", &quiet)?;
assert_fast_eq("99999999999999999999q", b"a\nb\n", b"a\nb\n", &bre)?;
Ok(())
}
});
}

#[test]
fn gnu_step_and_relative_addresses_allow_blanks_around_and_after() {
rt::testing::check(|| {
let quiet = CliConfig { quiet: true, dialect: RegexDialect::Bre, in_place: None, mode: RunMode::Combined, sep: LineSep::Newline, buffering: Buffering::Buffered, posix: false, line_wrap: 70, scripts: Vec::new(), files: Vec::new() };
let posix = CliConfig { posix: true, quiet: false, dialect: RegexDialect::Bre, in_place: None, mode: RunMode::Combined, sep: LineSep::Newline, buffering: Buffering::Buffered, line_wrap: 70, scripts: Vec::new(), files: Vec::new() };
for &bad in ["1\n~2p", "1~\n2p", "1,\n+2p", "1,+\n2p", "1,~\n2p", "1 ~ ", "1,+ ", "1,~ "].iter() {
assert_parse_err(bad, &quiet);
}
for &bad in ["1 ~ 2p", "1,+ 2p", "1,~ 2p"].iter() {
assert_parse_err(bad, &posix);
}
let cases: &[(Str, Str)] = &[(Str::lit("1 ~ 2p"), Str::lit("1\n3\n5\n")), (Str::lit("1~ 2p"), Str::lit("1\n3\n5\n")), (Str::lit("1 ~2p"), Str::lit("1\n3\n5\n")), (Str::lit("1\t~\t2p"), Str::lit("1\n3\n5\n")), (Str::lit("1, +2p"), Str::lit("1\n2\n3\n")), (Str::lit("1,+ 2p"), Str::lit("1\n2\n3\n")), (Str::lit("1, + 1p"), Str::lit("1\n2\n")), (Str::lit("1,\t+ 2p"), Str::lit("1\n2\n3\n")), (Str::lit("1, ~2p"), Str::lit("1\n2\n")), (Str::lit("1,~ 2p"), Str::lit("1\n2\n")), (Str::lit("1, ~ 2p"), Str::lit("1\n2\n")), (Str::lit("1,\t~\t2p"), Str::lit("1\n2\n"))];
{
let _layer_127 = rt::sys::MemFs::provide();
let _layer_128 = rt::sys::stdio::Null::provide();

for (script, want) in cases.iter() {
assert_sed(script, "1\n2\n3\n4\n5\n", want, &quiet)?;
}
Ok(())
}
});
}

#[test]
fn pattern_space_commands_quit_codes_n_and_chomped_final_lines_behave_as_specified() {
rt::testing::check(|| {
let bre = CliConfig { quiet: false, dialect: RegexDialect::Bre, in_place: None, mode: RunMode::Combined, sep: LineSep::Newline, buffering: Buffering::Buffered, posix: false, line_wrap: 70, scripts: Vec::new(), files: Vec::new() };
let quiet = CliConfig { quiet: true, dialect: RegexDialect::Bre, in_place: None, mode: RunMode::Combined, sep: LineSep::Newline, buffering: Buffering::Buffered, posix: false, line_wrap: 70, scripts: Vec::new(), files: Vec::new() };
let mut line80 = rt::text::repeat("a", 80);
line80.push_str("\n");
{
let _layer_129 = rt::sys::MemFs::provide();
let _layer_130 = rt::sys::stdio::Null::provide();

assert_sed_mode_cases(&CMD_AND_CHOMP_CASES.map(|(x0, x1, x2, x3)| (x0, Str::from(x1), Str::from(x2), Str::from(x3))))?;
let wrapped = run_vm_str("l", &line80, &quiet)?;
assert_eq!(wrapped.len() as u64, 84);
assert!(wrapped.contains("\\\n"));
assert!(wrapped.ends_with("$\n"));
assert_sed_code("2q", "1\n2\n3\n", "1\n2\n", 0, &bre)?;
assert_sed_code("2q5", "1\n2\n3\n", "1\n2\n", 5, &bre)?;
assert_sed_code("2Q7", "1\n2\n3\n", "1\n", 7, &bre)?;
assert_sed_code("q", "a", "a\n", 0, &bre)?;
assert_sed_code("Q", "a", "", 0, &bre)?;
}
{
let _layer_132 = rt::sys::MemFs::provide();
let _layer_133 = rt::sys::env::Test::provide();

for (script, input, want) in RANGE_CHANGE_CASES.iter() {
assert_exec_in_fs_ok(&[rt::owned(&script)], input, want)?;
}
rt::sys::write_text("/ca.txt", "a\nb\n")?;
rt::sys::write_text("/cb.txt", "c\nd\n")?;
assert_exec_in_fs_ok(&[Str::lit("-s"), Str::lit("2,5c\\X"), Str::lit("/ca.txt"), Str::lit("/cb.txt")], "", "a\nc\n")?;
assert_exec_in_fs_ok(&[Str::lit("2,5c\\X"), Str::lit("/ca.txt"), Str::lit("/cb.txt")], "", "a\n")?;
Ok(())
}
});
}

#[test]
fn hold_space_folding_and_pattern_space_cursor_sliding_stay_exact_across_compaction() {
rt::testing::check(|| {
let bre = CliConfig { quiet: false, dialect: RegexDialect::Bre, in_place: None, mode: RunMode::Combined, sep: LineSep::Newline, buffering: Buffering::Buffered, posix: false, line_wrap: 70, scripts: Vec::new(), files: Vec::new() };
let quiet = CliConfig { quiet: true, dialect: RegexDialect::Bre, in_place: None, mode: RunMode::Combined, sep: LineSep::Newline, buffering: Buffering::Buffered, posix: false, line_wrap: 70, scripts: Vec::new(), files: Vec::new() };
let pad = rt::text::repeat("x", 64);
let n5_rev = make_numbered(5, RowOrder::Desc);
let n20 = make_numbered(20, RowOrder::Asc);
let n20_rev = make_numbered(20, RowOrder::Desc);
let n100 = make_numbered(100, RowOrder::Asc);
let n100_rev = make_numbered(100, RowOrder::Desc);
let n200 = make_numbered(200, RowOrder::Asc);
let n200_rev = make_numbered(200, RowOrder::Desc);
let n200_end = rt::text(&[&n200, &"END\n"]);
let n200_chomp = rt::text(&[&n200, &"tail"]);
let mut tail100 = Str::with_capacity((100 * 69) as usize);
for i in 100u64..200 {
tail100.push_str(&pad);
tail100.push_str("-");
rt::text::push_u64(&mut tail100, i);
tail100.push_str("\n");
}
{
let _layer_135 = rt::sys::MemFs::provide();
let _layer_136 = rt::sys::stdio::Null::provide();

assert_sed("1h;2G", "1\n2\n3\n", "1\n2\n1\n3\n", &bre)?;
assert_sed("1h;2g", "1\n2\n", "1\n1\n", &bre)?;
assert_sed("1h;2x", "1\n2\n", "1\n1\n", &bre)?;
assert_sed("1!G;h;$!d", "a\nb\nc\n", "c\nb\na\n", &bre)?;
assert_sed("1!G;h;$!d", "1\n2\n3\n4\n", "4\n3\n2\n1\n", &bre)?;
let rev = "1!G;h;$!d";
assert_sed(rev, "a\n", "a\n", &bre)?;
assert_sed(rev, "a\nb\n", "b\na\n", &bre)?;
assert_sed(rev, &n20, &n20_rev, &bre)?;
assert_sed(rev, "a\nb", "b\na\n", &bre)?;
assert_sed(rev, &n200, &n200_rev, &bre)?;
let revx = "1!G;h;$!d;x";
assert_sed(revx, &n20, &n20_rev, &bre)?;
assert_sed(revx, &make_numbered(5, RowOrder::Asc), &n5_rev, &bre)?;
assert_sed(revx, "a\n", "a\n", &bre)?;
assert_sed(revx, "a\nb", "b\na\n", &bre)?;
assert_sed("1!G;h;$!d;x;g", &make_numbered(5, RowOrder::Asc), &n5_rev, &bre)?;
assert_sed("2,$x;1!G;h;$!d", "a\nb\nc\nd\n", "a\nb\nc\nd\n", &bre)?;
assert_sed("2,$x;1!G;h;$!d", &n20, &n20, &bre)?;
assert_sed(":a;N;$!ba;:b;P;D", "a\nb\nc\n", "a\nb\nc\n", &bre)?;
assert_sed(":a;N;$!ba;:b;P;D", "a\nb\nc", "a\nb\nc", &bre)?;
assert_sed(":a;N;$!ba;:b;P;D", &n200, &n200, &bre)?;
assert_sed("$!{:a;N;$!ba};P;D", &n200, &n200, &quiet)?;
assert_sed("$!{:a;N;$!ba};P;D", &n200_chomp, &n200_chomp, &quiet)?;
assert_sed("$!{:a;N;$!ba};P;D", "solo", "solo", &quiet)?;
assert_sed("1{h;d};2,200{H;d};/^END$/x;P;D", &n200_end, &n200, &quiet)?;
assert_sed("$!{1!G;h;d};/^END$/x;P;D", &n200_end, &n200_rev, &quiet)?;
assert_sed("1,2{1!G;h;d};3,3{H;d};x", "a\nb\nc\nEND\n", "b\na\nc\n", &bre)?;
assert_sed("1,100{1!G;h;d};101,200{H;d};x", &n200_end, &rt::text(&[&n100_rev, &tail100]), &bre)?;
assert_sed("1{x;s/^/init/;x};/^FLUSH$/{x;H;x;p;q};N;D", &rt::text(&[&n100, &"FLUSH\n"]), "FLUSH\ninit\n", &quiet)?;
assert_sed("1h;/^END$/{G;p;q};N;D", &rt::text(&[&n100, &"END\n"]), &rt::text(&[&"END\n", &pad, &"-0\n"]), &quiet)?;
assert_sed("N;D", &n200, &rt::text(&[&pad, &"-199\n"]), &bre)?;
assert_sed("N;D", &n200_chomp, "tail", &bre)?;
assert_sed("N;P;D", &n200, &n200, &bre)?;
assert_sed("N;P;D", &n200_chomp, &n200_chomp, &bre)?;
assert_sed(":a;$q;N;4,$D;ba", &n200, &rt::text(&[&pad, &"-197\n", &pad, &"-198\n", &pad, &"-199\n"]), &bre)?;
assert_sed(":a;$q;N;101,$D;ba", &n200, &tail100, &bre)?;
assert_sed_mode_cases(&PS_START_CASES.map(|(x0, x1, x2, x3)| (x0, Str::from(x1), Str::from(x2), Str::from(x3))))?;
}
{
let _layer_137 = rt::sys::MemFs::provide();
let _layer_138 = rt::sys::env::Test::provide();

assert_exec_in_fs_ok(&[Str::lit("-n"), Str::lit("1{N;D};2{N;W /first.txt\nw /all.txt\n}")], "skip\nL1\nL2\n", "")?;
assert_eq!(&*rt::sys::fs::read_text("/first.txt")?, "L1\n");
assert_eq!(&*rt::sys::fs::read_text("/all.txt")?, "L1\nL2\n");
assert_exec_in_fs_ok(&[Str::lit("-n"), Str::lit("1{N;D};W /chomp.txt")], "skip\nlast", "")?;
assert_eq!(&*rt::sys::fs::read_text("/chomp.txt")?, "last");
assert_exec_in_fs_ok(&[Str::lit("-n"), Str::lit("1,80{N;D};81W /big.txt")], &n100, "")?;
assert_eq!(&*rt::sys::fs::read_text("/big.txt")?, &*rt::text(&[&pad, &"-80\n"]));
Ok(())
}
});
}

#[test]
fn labels_branching_and_duplicate_label_resolution_follow_gnu_and_posix_rules() {
rt::testing::check(|| {
let bre = CliConfig { quiet: false, dialect: RegexDialect::Bre, in_place: None, mode: RunMode::Combined, sep: LineSep::Newline, buffering: Buffering::Buffered, posix: false, line_wrap: 70, scripts: Vec::new(), files: Vec::new() };
for &ok_script in [":a;p;ba", "{:a;p;ba}", ":a # comment\np", ":foo;q;b foo ; p", "{b foo};:foo"].iter() {
assert_parse_ok(ok_script, &bre);
}
assert_parse_ok(":lbl p", &CliConfig { posix: true, quiet: false, dialect: RegexDialect::Bre, in_place: None, mode: RunMode::Combined, sep: LineSep::Newline, buffering: Buffering::Buffered, line_wrap: 70, scripts: Vec::new(), files: Vec::new() });
{
let _layer_140 = rt::sys::MemFs::provide();
let _layer_141 = rt::sys::stdio::Null::provide();

assert_sed(":a;s/aa/a/;ta", "aaaa\n", "a\n", &bre)?;
assert_sed("b end;s/a/b/;:end", "a\n", "a\n", &bre)?;
assert_sed("t end;s/a/b/;:end", "a\n", "b\n", &bre)?;
assert_sed("s/a/A/;T end;s/$/!/;:end", "a\n", "A!\n", &bre)?;
assert_sed("s/x/y/;T end;s/$/!/;:end", "a\n", "a\n", &bre)?;
assert_sed("t check;N;s/a/A/;D;:check;s/$/!/", "a\nb\n", "b!\n", &bre)?;
assert_sed("s/x/y/;t end;s/$/!/;:end", "a\n", "a!\n", &bre)?;
assert_sed("s/a/A/;T skip;t yes;s/$/!/;:yes;s/$/?/;:skip", "a\n", "A!?\n", &bre)?;
assert_sed_both_modes(&LABEL_SAME_CASES.map(|(x0, x1, x2)| (Str::from(x0), Str::from(x1), Str::from(x2))))?;
assert_sed("{:a }", "hi\n", "hi\n", &bre)?;
assert_sed("{b a };:a", "hi\n", "hi\n", &bre)?;
assert_sed("b\tfoo\tp;:foo", "hi\n", "hi\n", &bre)?;
assert_sed("T foo p;:foo;q", "hi\n", "hi\n", &bre)?;
assert_sed("s/h/H/;T foo p;:foo;q", "hi\n", "Hi\nHi\n", &bre)?;
assert_sed_both_modes(&DUP_LABEL_CASES.map(|(x0, x1, x2)| (Str::from(x0), Str::from(x1), Str::from(x2))))?;
assert_sed("s/x/x/;t a;b;:a s/x/1/;:a s/x/2/", "x\n", "2\n", &bre)?;
assert_sed("T a;b;:a s/x/1/;:a s/x/2/", "x\n", "2\n", &bre)?;
}
assert_exit2(&[Str::lit("--posix"), Str::lit("T foo p;:foo;q")], "hi\n", "unknown command")?;
let missing_jumps: [(Str, Str); 7] = [(Str::lit(":foo;q;b foo bar"), Str::lit("can't find label for jump to `ar'")), (Str::lit("b foo p"), Str::lit("can't find label for jump to `foo'")), (Str::lit("t foo p"), Str::lit("can't find label for jump to `foo'")), (Str::lit("T foo p"), Str::lit("can't find label for jump to `foo'")), (Str::lit("b p"), Str::lit("can't find label for jump to `p'")), (Str::lit("b foo bar"), Str::lit("can't find label for jump to `ar'")), (Str::lit("b foo bar;:ar s/h/H/"), Str::lit("can't find label for jump to `foo'"))];
{
let _layer_143 = rt::sys::MemFs::provide();
let _layer_144 = rt::sys::env::Test::provide();

for (script, needle) in missing_jumps.iter() {
let (code, _, err_text) = exec_in_fs(&[rt::owned(&script)], "hi\n")?;
assert_eq!(code, 4);
assert!(err_text.contains(&**needle));
}
let (cp1, _, ep1) = exec_in_fs(&[Str::lit("--posix"), Str::lit(":foo;q;b foo bar")], "hi\n")?;
assert_eq!(cp1, 4);
assert!(ep1.contains("can't find label for jump to `ar'"));
let (cp2, _, ep2) = exec_in_fs(&[Str::lit("--posix"), Str::lit("b foo bar")], "hi\n")?;
assert_eq!(cp2, 4);
assert!(ep2.contains("can't find label for jump to `ar'"));
assert_exec_in_fs_ok(&[Str::lit("-e"), Str::lit("b a"), Str::lit("-e"), Str::lit(":a"), Str::lit("-e"), Str::lit("d"), Str::lit("-e"), Str::lit(":a"), Str::lit("-e"), Str::lit("s/x/2/")], "x\n", "2\n")?;
assert_exec_in_fs_ok(&[Str::lit("--posix"), Str::lit("-e"), Str::lit("b a"), Str::lit("-e"), Str::lit(":a"), Str::lit("-e"), Str::lit("d"), Str::lit("-e"), Str::lit(":a"), Str::lit("-e"), Str::lit("s/x/2/")], "x\n", "2\n")?;
rt::sys::fs::make_dir_all("/dup")?;
rt::sys::write_text("/dup/a.txt", "hello\n")?;
assert_exec_in_fs_ok(&[Str::lit("-i.bak"), Str::lit("b a;:a d;:a"), Str::lit("/dup/a.txt")], "", "")?;
assert_eq!(&*rt::sys::fs::read_text("/dup/a.txt")?, "hello\n");
assert_eq!(&*rt::sys::fs::read_text("/dup/a.txt.bak")?, "hello\n");
rt::sys::write_text("/dup/b.txt", "hello\n")?;
assert_exec_in_fs_ok(&[Str::lit("--posix"), Str::lit("-i"), Str::lit("b a;:a d;:a"), Str::lit("/dup/b.txt")], "", "")?;
assert_eq!(&*rt::sys::fs::read_text("/dup/b.txt")?, "hello\n");
}
assert_exit2(&[Str::lit(":foo;q;b foo 1")], "hi\n", "missing command")?;
assert_exit2(&[Str::lit(": ;p")], "hi\n", "lacks a label")?;
assert_exit2(&[Str::lit("{:lbl}p")], "hi\n", "extra characters after command")?;
assert_exit2(&[Str::lit("--posix"), Str::lit("{:lbl}p")], "hi\n", "extra characters after command")?;
Ok(())
});
}

#[test]
fn nul_delimited_mode_preserves_records_multiline_boundaries_and_a_i_c_terminators() {
rt::testing::check(|| {
let nul_bre = CliConfig { sep: LineSep::Nul, quiet: false, dialect: RegexDialect::Bre, in_place: None, mode: RunMode::Combined, buffering: Buffering::Buffered, posix: false, line_wrap: 70, scripts: Vec::new(), files: Vec::new() };
let nul_ere = CliConfig { sep: LineSep::Nul, dialect: RegexDialect::Ere, quiet: false, in_place: None, mode: RunMode::Combined, buffering: Buffering::Buffered, posix: false, line_wrap: 70, scripts: Vec::new(), files: Vec::new() };
let inp = *b"a\nb\0c\nd\0";
{
let _layer_147 = rt::sys::MemFs::provide();
let _layer_148 = rt::sys::stdio::Null::provide();

let nul_aa = nul_records(&[Str::lit("a"), Str::lit("a")]);
let nul_bb = nul_records(&[Str::lit("b"), Str::lit("b")]);
assert_sed_bytes("s/a/b/g", &nul_aa, &nul_bb, &nul_bre)?;
let nul_a = nul_records(&[Str::lit("a")]);
assert_sed_bytes("q", b"a\0b", &nul_a, &nul_bre)?;
let ml_cases: [(Str, &[u8], &[u8]); 33] = [(Str::lit("N;s/^/Q/gm"), &inp[..], &b"Qa\nb\0Qc\nd\0"[..]), (Str::lit("N;s/$/Q/gm"), &inp[..], &b"a\nbQ\0c\ndQ\0"[..]), (Str::lit("N;s/^c/Q/m"), &inp[..], &b"a\nb\0Q\nd\0"[..]), (Str::lit("N;s/^b/Q/m"), &inp[..], &inp[..]), (Str::lit("N;s/b$/Q/m"), &inp[..], &b"a\nQ\0c\nd\0"[..]), (Str::lit("N;s/a$/Q/m"), &inp[..], &inp[..]), (Str::lit("N;s/^c\\nd$/Q/m"), &inp[..], &b"a\nb\0Q\0"[..]), (Str::lit("N;s/./X/gm"), &inp[..], &b"X\nX\0X\nX\0"[..]), (Str::lit("N;s/[^x]/X/gm"), &inp[..], &b"X\nX\0X\nX\0"[..]), (Str::lit("N;s/\\n/L/gm"), &b"a\nb\0c\0"[..], &b"aLb\0c\0"[..]), (Str::lit("N;s/b\\x00c/X/gm"), &b"a\nb\0c\0"[..], &b"a\nb\0c\0"[..]), (Str::lit("N;s/\\x00/Z/gm"), &b"a\nb\0c\0"[..], &b"a\nb\0c\0"[..]), (Str::lit("N;s/^/Q/2m"), &b"a\0b\0"[..], &b"a\0Qb\0"[..]), (Str::lit("N;s/a/X/3m"), &b"a a\0a\0"[..], &b"a a\0X\0"[..]), (Str::lit("N;N;s/^$/Q/gm"), &b"a\0\0b\0"[..], &b"a\0Q\0b\0"[..]), (Str::lit("N;s/\\(a\\)\\n\\1/X/gm"), &b"a\na\0b\0"[..], &b"X\0b\0"[..]), (Str::lit("N;s/\\(c\\)\\\\n\\(d\\)$/\\2\\1/m"), &inp[..], &inp[..]), (Str::lit("N;s/\\(c\\)\\n\\(d\\)$/\\2\\1/m"), &inp[..], &b"a\nb\0dc\0"[..]), (Str::lit("N;/^c/Mp"), &b"a\nb\0c\0"[..], &b"a\nb\0c\0a\nb\0c\0"[..]), (Str::lit("N;/^b/Mp"), &b"a\nb\0c\0"[..], &b"a\nb\0c\0"[..]), (Str::lit("N;s/a*/X/gm"), &b"\0\0"[..], &b"X\0X\0"[..]), (Str::lit("N;s/a*/X/gm"), &b"b\0c\0"[..], &b"XbX\0XcX\0"[..]), (Str::lit("N;s/a*/X/gm"), &b"a\0b\0"[..], &b"X\0XbX\0"[..]), (Str::lit("N;s/a*/X/2m"), &b"a\0b\0"[..], &b"a\0Xb\0"[..]), (Str::lit("N;s/a/X/2gm"), &b"a a\0a a\0"[..], &b"a X\0X X\0"[..]), (Str::lit("N;s/a/X/5m;t hit;s/$/!/;:hit"), &b"a\0a\0"[..], &b"a\0a!\0"[..]), (Str::lit("N;s/b$/Q/m"), &b"a\nb\n\0c\0"[..], &b"a\nb\n\0c\0"[..]), (Str::lit("N;s/\\(a\\)\\1$/Q/m"), &b"aa\n\0aa\0"[..], &b"aa\n\0Q\0"[..]), (Str::lit("N;s/^a/X/igm"), &b"A\0a\0"[..], &b"X\0X\0"[..]), (Str::lit("N;s/\\(a\\|ab\\)/[\\1]/gm"), &b"ab\0ab\0"[..], &b"[ab]\0[ab]\0"[..]), (Str::lit("N;s/\\(^a\\|^ab\\)/[\\1]/gm"), &b"x\0ab\0"[..], &b"x\0[ab]\0"[..]), (Str::lit("N;s/[^x]\\+/X/gm"), &b"ab\ncd\0ef\n\0"[..], &b"X\nX\0X\n\0"[..]), (Str::lit("N;/^c/Ms//Q/g"), &b"a\nb\0c\0"[..], &b"a\nb\0Q\0"[..])];
for (script, src, want) in ml_cases.iter() {
assert_sed_bytes(script, src, want, &nul_bre)?;
}
assert_sed_bytes("N;s/(^| )c/Q/gm", b"a c\0c d\0", b"aQ\0Q d\0", &nul_ere)?;
assert_fast_eq("s/[^x]\\+/X/gm", &inp, b"X\nX\0X\nX\0", &nul_bre)?;
assert_fast_eq("s/^/Q/gm", &inp, b"Qa\nb\0Qc\nd\0", &nul_bre)?;
let pipe_in = *b"a:b\nc\0";
assert_fast_eq("s/:/\\x00/g;s/^/Q/gm", &pipe_in, b"Qa\0Qb\nc\0", &nul_bre)?;
let nul_ab = nul_records(&[Str::lit("a"), Str::lit("b")]);
let (_, v4, h4) = run_fast_pair("N;s/\0/Z/m", &nul_ab, &nul_bre)?;
assert!(!h4);
assert!(&v4 == b"a\0b\0");
assert_fast_eq("s/:/\\x00/g;s/a\0b/Z/gm", &pipe_in, b"a\0b\nc\0", &nul_bre)?;
assert_fast_eq("s/:/\\x00/g;/a\0b/Md", &pipe_in, b"a\0b\nc\0", &nul_bre)?;
let mut big_in = Bytes::with_capacity(8200);
let mut big_exp = Bytes::with_capacity(8200);
big_in.resize(8192, b'a');
big_exp.resize(8192, b'X');
rt::push_bytes(&mut big_in, b"\0\na\0");
rt::push_bytes(&mut big_exp, b"\0\nX\0");
assert_sed_bytes("N;s/./X/gm", &big_in, &big_exp, &nul_bre)?;
let zw_cases: [(Str, &[u8], &[u8]); 8] = [(Str::lit("N;s/$/Q/M"), &b"a\0b\0"[..], &b"aQ\0b\0"[..]), (Str::lit("N;s/$/Q/m"), &b"a\0b\0"[..], &b"aQ\0b\0"[..]), (Str::lit("N;s/$/Q/M"), &b"a\0b"[..], &b"aQ\0b"[..]), (Str::lit("N;s/^/Q/M"), &b"\0b\0"[..], &b"Q\0b\0"[..]), (Str::lit("N;N;s/$/Q/2M"), &b"a\0b\0c\0"[..], &b"a\0bQ\0c\0"[..]), (Str::lit("N;s/a*/X/2M"), &b"b\0c\0"[..], &b"bX\0c\0"[..]), (Str::lit("N;s/a*/X/M"), &b"\0b\0"[..], &b"X\0b\0"[..]), (Str::lit("N;N;s/$/Q/2gM"), &b"a\0b\0c\0"[..], &b"a\0bQ\0cQ\0"[..])];
for (script, src, want) in zw_cases.iter() {
assert_sed_bytes(script, src, want, &nul_bre)?;
}
assert_sed_bytes("1a\\X", &nul_ab, b"a\0X\nb\0", &nul_bre)?;
let exp_i = nul_records(&[Str::lit("X"), Str::lit("a"), Str::lit("b")]);
let exp_c = nul_records(&[Str::lit("X"), Str::lit("b")]);
assert_sed_bytes("1i\\X", &nul_ab, &exp_i, &nul_bre)?;
assert_sed_bytes("1c\\X", &nul_ab, &exp_c, &nul_bre)?;
assert_sed_bytes("1a\\X", b"a", b"a\0X\n", &nul_bre)?;
assert_sed_bytes("1a\\X", &nul_a, b"a\0X\n", &nul_bre)?;
Ok(())
}
});
}

#[test]
fn empty_append_settles_a_pending_separator_on_an_unterminated_record() {
rt::testing::check(|| {
let bre = CliConfig { quiet: false, dialect: RegexDialect::Bre, in_place: None, mode: RunMode::Combined, sep: LineSep::Newline, buffering: Buffering::Buffered, posix: false, line_wrap: 70, scripts: Vec::new(), files: Vec::new() };
let quiet = CliConfig { quiet: true, dialect: RegexDialect::Bre, in_place: None, mode: RunMode::Combined, sep: LineSep::Newline, buffering: Buffering::Buffered, posix: false, line_wrap: 70, scripts: Vec::new(), files: Vec::new() };
let nul = CliConfig { sep: LineSep::Nul, quiet: false, dialect: RegexDialect::Bre, in_place: None, mode: RunMode::Combined, buffering: Buffering::Buffered, posix: false, line_wrap: 70, scripts: Vec::new(), files: Vec::new() };
{
let _layer_149 = rt::sys::MemFs::provide();
let _layer_150 = rt::sys::stdio::Null::provide();

assert_sed_bytes("1a\\", b"ab", b"ab\n", &bre)?;
assert_sed_bytes("1a\\", b"ab", b"ab\0", &nul)?;
assert_sed_bytes("1a\\", b"ab\n", b"ab\n", &bre)?;
assert_sed_bytes("1a\\", b"ab\0", b"ab\0", &nul)?;
assert_sed_bytes("1a\\", b"ab", b"", &quiet)?;
assert_sed_bytes("1a\\", b"", b"", &bre)?;
assert_sed_bytes("1i\\", b"ab", b"ab", &bre)?;
assert_sed_bytes("1c\\", b"ab", b"", &bre)?;
assert_sed_bytes("1p\n1a\\", b"ab", b"ab\n", &quiet)?;
assert_sed_bytes("1p\n1i\\", b"ab", b"ab", &quiet)?;
assert_sed_bytes("1p\n1c\\", b"ab", b"ab", &quiet)?;
assert_sed_bytes("1a\\x\n1a\\", b"ab", b"ab\nx\n", &bre)?;
assert_sed_bytes("1a\\x\n1a\\", b"ab", b"ab\0x\n", &nul)?;
assert_sed_bytes("1a\\", b"ab\ncd", b"ab\ncd", &bre)?;
assert_sed_bytes("2a\\", b"ab\ncd", b"ab\ncd\n", &bre)?;
assert_sed_bytes("1N\n1a\\", b"ab", b"ab", &bre)?;
assert_sed_bytes("1N\n2a\\", b"ab\ncd", b"ab\ncd\n", &bre)?;
assert_sed_bytes("1d\n1a\\", b"ab", b"", &bre)?;
Ok(())
}
});
}

#[test]
fn fast_paths_a_through_e2_match_the_vm_across_terminated_chomped_and_nul_inputs() {
rt::testing::check(|| {
let bre = CliConfig { quiet: false, dialect: RegexDialect::Bre, in_place: None, mode: RunMode::Combined, sep: LineSep::Newline, buffering: Buffering::Buffered, posix: false, line_wrap: 70, scripts: Vec::new(), files: Vec::new() };
let nul_bre = CliConfig { sep: LineSep::Nul, quiet: false, dialect: RegexDialect::Bre, in_place: None, mode: RunMode::Combined, buffering: Buffering::Buffered, posix: false, line_wrap: 70, scripts: Vec::new(), files: Vec::new() };
assert!(matches!(parse_prog("s/a/A/g;s/b/B/g", &bre)?.fast_plan, FastPlan::GlobalLiteralChain));
assert!(matches!(parse_prog("y/abc/xyz/", &bre)?.fast_plan, FastPlan::WholeTranslit { .. }));
assert!(matches!(parse_prog("/foo/d", &bre)?.fast_plan, FastPlan::LineFilter { action: FilterAction::DeleteMatch, .. }));
assert!(matches!(parse_prog("#n\n/foo/p", &bre)?.fast_plan, FastPlan::LineFilter { action: FilterAction::PrintMatch, .. }));
assert!(matches!(parse_prog("#n\n2,3p", &bre)?.fast_plan, FastPlan::LineSlice { op: LineSliceOp::PrintRange, start_line: 2, end_line: 3, .. }));
assert!(matches!(parse_prog("2,3d", &bre)?.fast_plan, FastPlan::LineSlice { op: LineSliceOp::DeleteRange, .. }));
assert!(matches!(parse_prog("3q", &bre)?.fast_plan, FastPlan::LineSlice { op: LineSliceOp::QuitAt, .. }));
assert!(matches!(parse_prog("s/[0-9]/N/g", &bre)?.fast_plan, FastPlan::SingleRegexSubst(..)));
assert!(matches!(parse_prog("s/a/b/;s/c/d/", &bre)?.fast_plan, FastPlan::LinearPipeline));
assert!(matches!(parse_prog("s/,/\\n/;y/\\n/X/", &bre)?.fast_plan, FastPlan::LinearPipeline));
{
let _layer_152 = rt::sys::MemFs::provide();
let _layer_153 = rt::sys::stdio::Null::provide();

let pairs: [(Str, Str); 13] = [(Str::lit("s/a/A/g;s/b/B/g"), Str::lit("abab\n")), (Str::lit("s/a/A/g;s/b/B/g"), Str::lit("abab")), (Str::lit("s/a/A/g;s/b/B/g"), Str::lit("abab\ncd\n")), (Str::lit("y/abc/xyz/"), Str::lit("abcabc\n")), (Str::lit("y/abc/xyz/"), Str::lit("cab")), (Str::lit("/foo/d"), Str::lit("foo\nbar\nfood\n")), (Str::lit("/foo/d"), Str::lit("foo\nbar\n")), (Str::lit("#n\n/foo/p"), Str::lit("foo\nbar\nfood")), (Str::lit("#n\n2,3p"), Str::lit("1\n2\n3\n4\n")), (Str::lit("2,3d"), Str::lit("1\n2\n3\n4")), (Str::lit("s/[0-9]/N/g"), Str::lit("a1b2c3\n")), (Str::lit("s/[0-9]/N/g"), Str::lit("x9")), (Str::lit("s/a/b/;s/c/d/"), Str::lit("a c\nx\n"))];
for (s, inp) in pairs.iter() {
assert_fast_matches_vm(s, inp.as_bytes(), &bre)?;
}
assert_fast_matches_vm("s/a/b/;s/c/d/", b"ca", &bre)?;
assert_fast_matches_vm("s/a/A/g;s/b/B/g", &nul_records(&[Str::lit("ab"), Str::lit("ab")]), &nul_bre)?;
assert_fast_matches_vm("y/a/b/", &nul_records(&[Str::lit("a"), Str::lit("a")]), &nul_bre)?;
assert_fast_matches_vm("/foo/d", &nul_records(&[Str::lit("foo"), Str::lit("bar")]), &nul_bre)?;
assert_fast_matches_vm("2,3d", &nul_records(&[Str::lit("1"), Str::lit("2"), Str::lit("3"), Str::lit("4")]), &nul_bre)?;
assert_fast_matches_vm("s/[0-9]/N/g", &nul_records(&[Str::lit("1"), Str::lit("2")]), &nul_bre)?;
assert_fast_matches_vm("s/a/b/;s/c/d/", &nul_records(&[Str::lit("ac"), Str::lit("x")]), &nul_bre)?;
assert_fast_eq("s/,/\\n/;y/\\n/X/", b"a,b\nc,d\n", b"aXb\ncXd\n", &bre)?;
assert_fast_eq("s/,/\\n/;y/\\n/X/", b"a,b", b"aXb", &bre)?;
assert_fast_eq("s/a/A/;s/,/\\n/;y/\\n/X/", b"a,b\n", b"AXb\n", &bre)?;
assert_fast_eq("y/\\n/X/;s/a/b/", b"a\nb\n", b"b\nb\n", &bre)?;
assert_fast_eq("y/\\n/X/", b"a\nb\n", b"a\nb\n", &bre)?;
let raw_script = "s/,/\\x00/;y/\0/X/";
assert!(matches!(parse_prog(raw_script, &nul_bre)?.fast_plan, FastPlan::LinearPipeline));
assert_fast_eq(raw_script, &nul_records(&[Str::lit("a,b"), Str::lit("c,d")]), &nul_records(&[Str::lit("aXb"), Str::lit("cXd")]), &nul_bre)?;
Ok(())
}
});
}

#[test]
fn fast_path_e1_engines_and_e2_anchors_match_the_vm_across_block_boundaries() {
rt::testing::check(|| {
let bre = CliConfig { quiet: false, dialect: RegexDialect::Bre, in_place: None, mode: RunMode::Combined, sep: LineSep::Newline, buffering: Buffering::Buffered, posix: false, line_wrap: 70, scripts: Vec::new(), files: Vec::new() };
let ere = CliConfig { dialect: RegexDialect::Ere, quiet: false, in_place: None, mode: RunMode::Combined, sep: LineSep::Newline, buffering: Buffering::Buffered, posix: false, line_wrap: 70, scripts: Vec::new(), files: Vec::new() };
let kv = "s/([a-z]+)=([0-9]+)/\\2:\\1/g";
let kv_prog = parse_prog(kv, &ere)?;
assert_eq!(kv_prog.regexes.len() as u64, 1);
assert!(matches!(kv_prog.regexes[0].engine, RegexEngine::PivotPair { .. }));
assert!(matches!(kv_prog.fast_plan, FastPlan::SingleRegexSubst(..)));
let plain = "s/[a-z]+=[0-9]+/X/g";
assert!(matches!(expect_prog_regex(plain, &ere)?.regexes[0].engine, RegexEngine::PivotPair { left_group: 0, right_group: 0, .. }));
let nth = "s/([a-z]+)=([0-9]+)/\\2:\\1/2";
assert!(matches!(parse_prog(nth, &ere)?.fast_plan, FastPlan::None));
let nthg = "s/([a-z]+)=([0-9]+)/\\2:\\1/2g";
assert!(matches!(expect_prog_regex(nthg, &ere)?.regexes[0].engine, RegexEngine::PivotPair { .. }));
let kv_case = "s/([A-Za-z]+)=([0-9]+)/\\U\\2:\\L\\1/g";
assert!(matches!(expect_prog_regex(kv_case, &ere)?.regexes[0].engine, RegexEngine::PivotPair { pivot: b'=', .. }));
let digits = "s/[0-9]+/N/g";
assert!(matches!(expect_prog_regex(digits, &ere)?.regexes[0].engine, RegexEngine::ByteClassPlus { is_range: true, range_lo: b'0', range_hi: b'9', .. }));
let lower = "s/[a-z]+/W/g";
assert!(matches!(expect_prog_regex(lower, &ere)?.regexes[0].engine, RegexEngine::ByteClassPlus { is_range: true, .. }));
let star = "s/[0-9][0-9]*/N/g";
assert!(matches!(expect_prog_regex(star, &ere)?.regexes[0].engine, RegexEngine::ByteClassPlus { .. }));
let head = "s/^/[LOG] /g";
let head_prog = parse_prog(head, &bre)?;
assert!(head_prog.regexes.len() >= 1);
assert!(matches!(head_prog.regexes[0].engine, RegexEngine::AnchorStart));
assert!(matches!(head_prog.fast_plan, FastPlan::SingleRegexSubst(..)));
let tail = "s/$/!/g";
assert!(matches!(expect_prog_regex(tail, &bre)?.regexes[0].engine, RegexEngine::AnchorEnd));
assert!(matches!(parse_prog("s/^/[LOG] /", &bre)?.fast_plan, FastPlan::SingleRegexSubst(..)));
assert!(matches!(parse_prog("s/$/!/", &bre)?.fast_plan, FastPlan::SingleRegexSubst(..)));
assert!(matches!(parse_prog("s/foo/bar/g;/DEBUG/d;s/^/[LOG] /", &bre)?.fast_plan, FastPlan::LinearPipeline));
let a63 = rt::text::repeat("a", 63);
let b60 = rt::text::repeat("b", 60);
let a70 = rt::text::repeat("a", 70);
let z60 = rt::text::repeat("Z", 60);
let q60 = rt::text::repeat("q", 60);
let z10 = rt::text::repeat("Z", 10);
{
let _layer_154 = rt::sys::MemFs::provide();
let _layer_155 = rt::sys::stdio::Null::provide();

assert_fast_eq(kv, b"foo=42 bar=7\n", b"42:foo 7:bar\n", &ere)?;
assert_fast_matches_vm(kv, b"x=1 y=22 z=333", &ere)?;
assert_fast_eq("s/\\([a-z]\\+\\)=\\([0-9]\\+\\)/\\2:\\1/g", b"foo=42 bar=7\n", b"42:foo 7:bar\n", &bre)?;
assert_fast_eq(plain, b"abc=123 x=9\n", b"X X\n", &ere)?;
assert_sed(nth, "a=1 b=2 c=3\n", "a=1 2:b c=3\n", &ere)?;
let (_, vm_nthg, h_nthg) = run_fast_pair(nthg, b"a=1 b=2 c=3\n", &ere)?;
assert!(!h_nthg);
assert!(&vm_nthg == b"a=1 2:b 3:c\n");
assert_sed("s/(a|ab)/X/g", "aab\nabab\n", "XX\nXX\n", &ere)?;
assert_fast_eq(kv_case, b"Foo=42 Bar=7\n", b"42:foo 7:bar\n", &ere)?;
assert_fast_matches_vm(kv_case, b"Ab=1\nCd=2", &ere)?;
assert_fast_eq(kv, rt::text(&[&a63, &"=12345", &b60, &"\n"]).as_bytes(), rt::text(&[&"12345:", &a63, &b60, &"\n"]).as_bytes(), &ere)?;
assert_fast_eq(digits, rt::text(&[&a63, &"12345", &b60, &"\n"]).as_bytes(), rt::text(&[&a63, &"N", &b60, &"\n"]).as_bytes(), &ere)?;
assert_fast_eq(digits, rt::text(&[&a70, &"999"]).as_bytes(), rt::text(&[&a70, &"N"]).as_bytes(), &ere)?;
assert_sed(digits, "abc123\n", "abcN\n", &ere)?;
assert_fast_eq(lower, rt::text(&[&z60, &"12", &q60, &z10, &"\n"]).as_bytes(), rt::text(&[&z60, &"12W", &z10, &"\n"]).as_bytes(), &ere)?;
assert_fast_eq(star, rt::text(&[&a63, &"12345", &b60, &"\n"]).as_bytes(), rt::text(&[&a63, &"N", &b60, &"\n"]).as_bytes(), &ere)?;
assert_fast_eq(head, b"a\nb\n", b"[LOG] a\n[LOG] b\n", &bre)?;
assert_fast_eq(tail, b"a\nb\n", b"a!\nb!\n", &bre)?;
assert_fast_eq("s/^/[LOG] /", b"a\nb\n", b"[LOG] a\n[LOG] b\n", &bre)?;
assert_fast_eq("s/$/!/", b"a\nb\n", b"a!\nb!\n", &bre)?;
assert_fast_matches_vm(head, b"no newline here", &bre)?;
assert_fast_eq("s/foo/bar/g;/DEBUG/d;s/^/[LOG] /", b"foo\nDEBUG x\nbar\n", b"[LOG] bar\n[LOG] bar\n", &bre)?;
assert_fast_eq("s/foo/bar/g;/DEBUG/d;s/^/[LOG] /", b"foo\nDEBUG x\nbar", b"[LOG] bar\n[LOG] bar", &bre)?;
assert_fast_eq("s/foo/bar/g;/DEBUG/d;s/$/!/", b"foo\nDEBUG x\nbar\n", b"bar!\nbar!\n", &bre)?;
Ok(())
}
});
}

#[test]
fn fast_paths_e3_and_f_handle_addressed_substitution_and_pair_joining_in_gnu_and_posix_modes() {
rt::testing::check(|| {
let bre = CliConfig { quiet: false, dialect: RegexDialect::Bre, in_place: None, mode: RunMode::Combined, sep: LineSep::Newline, buffering: Buffering::Buffered, posix: false, line_wrap: 70, scripts: Vec::new(), files: Vec::new() };
let bre_posix = CliConfig { posix: true, quiet: false, dialect: RegexDialect::Bre, in_place: None, mode: RunMode::Combined, sep: LineSep::Newline, buffering: Buffering::Buffered, line_wrap: 70, scripts: Vec::new(), files: Vec::new() };
let nul_bre = CliConfig { sep: LineSep::Nul, quiet: false, dialect: RegexDialect::Bre, in_place: None, mode: RunMode::Combined, buffering: Buffering::Buffered, posix: false, line_wrap: 70, scripts: Vec::new(), files: Vec::new() };
let join_sp = "N;s/\\n/ /";
assert!(matches!(parse_prog(join_sp, &bre)?.fast_plan, FastPlan::PairJoin(..)));
assert!(matches!(parse_prog("N;s/\\n/,/g", &bre)?.fast_plan, FastPlan::PairJoin(..)));
let e3_in = "foo aaa bar\nplain aaa bar\nFOO BAR\n123 abcdef\nf abcdef\nfoo tail";
{
let _layer_157 = rt::sys::MemFs::provide();
let _layer_158 = rt::sys::stdio::Null::provide();

assert_fast_eq(join_sp, b"1\n2\n3\n4\n", b"1 2\n3 4\n", &bre)?;
assert_fast_eq("N;s/\\n/,/g", b"a\nb\nc\nd\n", b"a,b\nc,d\n", &bre)?;
assert_fast_eq(join_sp, b"1\n2\n3\n4\n5\n", b"1 2\n3 4\n5\n", &bre)?;
assert_fast_eq(join_sp, b"1\n2\n3", b"1 2\n3", &bre)?;
assert_fast_eq(join_sp, b"1\n", b"1\n", &bre)?;
assert_fast_eq(join_sp, b"1\n", b"", &bre_posix)?;
assert_fast_eq(join_sp, b"1\n2\n3\n4\n5\n", b"1 2\n3 4\n", &bre_posix)?;
assert_fast_eq(join_sp, b"1\n2\n3", b"1 2\n", &bre_posix)?;
let empty = Bytes::new();
assert_fast_eq(join_sp, &empty, b"", &bre)?;
for (dialect, script) in E3_SCRIPTS.iter() {
let cfg = CliConfig { dialect: *dialect, quiet: false, in_place: None, mode: RunMode::Combined, sep: LineSep::Newline, buffering: Buffering::Buffered, posix: false, line_wrap: 70, scripts: Vec::new(), files: Vec::new() };
assert!(matches!(parse_prog(script, &cfg)?.fast_plan, FastPlan::AddressedSingleSubst { .. }));
assert_fast_matches_vm(script, e3_in.as_bytes(), &cfg)?;
}
assert_fast_eq("/needle/s/a/X/g", b"aaa\nbbb\n", b"aaa\nbbb\n", &bre)?;
assert_fast_eq("/foo/s/foo/BAR/", b"foo", b"BAR", &bre)?;
let z_want = nul_records(&[Str::lit("foo XX"), Str::lit("bar aa")]);
assert_fast_eq("/foo/s/a/X/g", &nul_records(&[Str::lit("foo aa"), Str::lit("bar aa")]), &z_want, &nul_bre)?;
Ok(())
}
});
}

#[test]
fn fast_paths_cover_non_global_literals_icase_prefix_filters_identity_ranges_trim_and_translit() {
rt::testing::check(|| {
let bre = CliConfig { quiet: false, dialect: RegexDialect::Bre, in_place: None, mode: RunMode::Combined, sep: LineSep::Newline, buffering: Buffering::Buffered, posix: false, line_wrap: 70, scripts: Vec::new(), files: Vec::new() };
let quiet = CliConfig { quiet: true, dialect: RegexDialect::Bre, in_place: None, mode: RunMode::Combined, sep: LineSep::Newline, buffering: Buffering::Buffered, posix: false, line_wrap: 70, scripts: Vec::new(), files: Vec::new() };
let ere = CliConfig { dialect: RegexDialect::Ere, quiet: false, in_place: None, mode: RunMode::Combined, sep: LineSep::Newline, buffering: Buffering::Buffered, posix: false, line_wrap: 70, scripts: Vec::new(), files: Vec::new() };
let pad80 = rt::text::repeat("x", 80);
let gap400 = rt::text::repeat("a", 400);
let k40 = rt::text::repeat("k", 40);
let v40 = rt::text::repeat("9", 40);
let na_ip = heme_regex::fast_icase_pair_new(b"a\xe0z");
assert_eq!(fast_icase_find_from(b"x\xc0Y\xe0z A\xe0Z", 0, b"a\xe0z", na_ip), 6);
assert_eq!(fast_icase_find_from(b"x\xc0Y A\xc0Z", 0, b"a\xe0z", na_ip), 7);
let na_ip1 = heme_regex::fast_icase_pair_new(b"\xe0");
assert_eq!(fast_icase_find_from(b"x\xc0y\xe0z", 0, b"\xe0", na_ip1), 3);
assert!(matches!(parse_prog("", &bre)?.fast_plan, FastPlan::Identity(false)));
assert!(matches!(parse_prog("p", &quiet)?.fast_plan, FastPlan::Identity(false)));
assert!(matches!(parse_prog("p", &bre)?.fast_plan, FastPlan::Identity(true)));
assert!(matches!(parse_prog("/ERR/!p", &quiet)?.fast_plan, FastPlan::LineFilter { action: FilterAction::DeleteMatch, .. }));
assert!(matches!(parse_prog("/S/,/E/d", &bre)?.fast_plan, FastPlan::LineRangeFilter { action: FilterAction::DeleteMatch, .. }));
assert!(matches!(parse_prog("/S/,/E/p", &quiet)?.fast_plan, FastPlan::LineRangeFilter { action: FilterAction::PrintMatch, .. }));
assert!(matches!(parse_prog("/S/,/E/!p", &quiet)?.fast_plan, FastPlan::LineRangeFilter { action: FilterAction::DeleteMatch, .. }));
{
let _layer_171 = rt::sys::MemFs::provide();
let _layer_172 = rt::sys::stdio::Null::provide();

for s in FAST_NONGLOBAL_LITS.iter().copied() {
assert!(matches!(parse_prog(s, &bre)?.fast_plan, FastPlan::SingleRegexSubst(..)));
assert_fast_matches_vm(s, b"foo foo foo\nnone\nfoo", &bre)?;
assert_fast_matches_vm(s, b"", &bre)?;
}
for s in FAST_ICASE_LITS.iter().copied() {
assert!(matches!(parse_prog(s, &bre)?.fast_plan, FastPlan::SingleRegexSubst(..)));
assert_fast_matches_vm(s, b"FOO foo FoO aBcDeFgHiJ _[A _{a \x7f[A\n", &bre)?;
assert_fast_matches_vm(s, b"x", &bre)?;
}
let p_in = rt::text(&[&"#first\n\n#", &pad80, &"\n#foo hit\n#foo", &pad80, &"\ninline #keep\nno_nl #no\n#tail"]);
for &s in ["/^#/d", "/^#foo/d", "/^^/d", "/^*/d", "/^#first$/d"].iter() {
assert_fast_matches_vm(s, p_in.as_bytes(), &bre)?;
assert_fast_matches_vm(s, b"", &bre)?;
}
for &s in ["/^#/p", "/^#foo/p"].iter() {
assert_fast_matches_vm(s, p_in.as_bytes(), &quiet)?;
}
assert_fast_matches_vm("s/alpha/ERROR/\n/ERROR/d", b"keep\nalpha line\nalpha alpha\nERROR raw\nend", &bre)?;
assert_fast_matches_vm("s/alpha/omega/\n/ERROR/d", b"no match here\nonly alpha twice alpha\nERROR and alpha\nERROR", &bre)?;
assert_fast_matches_vm("s/alpha/omega/\n/ERROR/d", b"plain1\nplain2", &bre)?;
assert_fast_matches_vm("s/[0-9]+/NUM/g", rt::text(&[&"12 ", &gap400, &" 345 ", &gap400, &" 6"]).as_bytes(), &ere)?;
assert_fast_matches_vm("s/foo/X/g", rt::text(&[&"foo ", &gap400, &" foo ", &gap400, &" foo"]).as_bytes(), &bre)?;
let piv_in = rt::text(&[&"a=1 ", &k40, &"=", &v40, &" status=ok ", &pad80, &"z=7 b=22"]);
assert_fast_matches_vm("s/([a-z]+)=([0-9]+)/\\2:\\1/g", piv_in.as_bytes(), &ere)?;
assert_fast_matches_vm("s/([a-z]+)=([0-9]+)/\\1=\\2/g", piv_in.as_bytes(), &ere)?;
let id_inputs: [Str; 7] = [Str::new(), Str::lit("a"), Str::lit("a\nb\n"), Str::lit("a\nb"), Str::lit("\n\n"), rt::text(&[&pad80, &"\ntail"]), rt::text(&[&"head\n", &pad80])];
for inp in id_inputs.iter() {
assert_fast_matches_vm("", inp.as_bytes(), &bre)?;
assert_fast_matches_vm("p", inp.as_bytes(), &quiet)?;
assert_fast_matches_vm("p", inp.as_bytes(), &bre)?;
}
assert_sed("p", "a\nb", "a\na\nb\nb", &bre)?;
let rin = "a\nS and E\nmid\nE\nb\nS open\nlast";
for &s in ["/S/,/E/d", "/S/,/E/!d", "/s/,/e/Id", "/S/,/S/d"].iter() {
assert_fast_matches_vm(s, rin.as_bytes(), &bre)?;
assert_fast_matches_vm(s, b"no match", &bre)?;
}
for &s in ["/S/,/E/p", "/S/,/E/!p", "/err/!p", "/err/Ip", "/err/I!p"].iter() {
assert_fast_matches_vm(s, rin.as_bytes(), &quiet)?;
assert_fast_matches_vm(s, b"err\nERR\nok\nErR", &quiet)?;
}
let tin = rt::text(&[&"  \ta\n\n   \n", &pad80, &"  \t\n  ", &pad80, &"\nend  "]);
for s in FAST_TRIM_SCRIPTS.iter().copied() {
assert!(matches!(parse_prog(s, &bre)?.fast_plan, FastPlan::SingleRegexSubst(..)));
assert_fast_matches_vm(s, tin.as_bytes(), &bre)?;
assert_fast_matches_vm(s, b"   ", &bre)?;
}
let cin = rt::text(&[&"12 abc 345 ", &pad80, &" 9 0"]);
for &s in ["s/[0-9]\\+/[&]/g", "s/\\([0-9]\\+\\)/\\1x/g", "s/\\([0-9]\\+\\)/\\0!/g", "s/ /--/g", "s/ //g"].iter() {
assert_fast_matches_vm(s, cin.as_bytes(), &bre)?;
}
assert_sed("s/\\([0-9]\\+\\)/(\\1)/", "12 34", "(12) 34", &bre)?;
for &s in ["s/([0-9]+)/<\\1>/g", "s/([0-9]+)/&x/g", "s/([0-9]+)|([a-z]+)/X/g", "s/([0-9]+)/\\1\\1/g"].iter() {
assert_fast_matches_vm(s, cin.as_bytes(), &ere)?;
}
let big_tr = rt::text::repeat("aAbBcCeEiIoOuUzZ 0123 ", 30);
for s in FAST_TRANSLIT_SCRIPTS.iter().copied() {
assert_fast_matches_vm(s, big_tr.as_bytes(), &bre)?;
}
for &s in ["s/a/b/g\n/skip/d", "s/foo/bar/g\n/skip/d", "s/foo//g\n/bar/d", "s/a/skip/g\n/skip/d"].iter() {
assert_fast_matches_vm(s, b"foo skip\naaa\nfoo bar\nkeep", &bre)?;
}
assert_fast_matches_vm("s/a/a/g\n/x/d", b"aaa\n", &bre)?;
assert_fast_matches_vm("s/a//g\n/x/d", b"aaa\n", &bre)?;
assert_fast_matches_vm("s/svc-([0-9]+)/S\\1/\n1,2s/INFO/OK/\n/DEBUG/d", b"INFO svc-12\nDEBUG svc-9\nINFO svc-3\nWARN svc-x svc-44", &ere)?;
assert_fast_matches_vm("3,1s/a/b/\n/z/d", b"a\na\na\na\n", &bre)?;
Ok(())
}
});
}

#[test]
fn quiet_n_s_p_stays_on_fast_path_e1_and_matches_the_vm_across_edge_cases() {
rt::testing::check(|| {
let bre = CliConfig { quiet: false, dialect: RegexDialect::Bre, in_place: None, mode: RunMode::Combined, sep: LineSep::Newline, buffering: Buffering::Buffered, posix: false, line_wrap: 70, scripts: Vec::new(), files: Vec::new() };
let quiet = CliConfig { quiet: true, dialect: RegexDialect::Bre, in_place: None, mode: RunMode::Combined, sep: LineSep::Newline, buffering: Buffering::Buffered, posix: false, line_wrap: 70, scripts: Vec::new(), files: Vec::new() };
let q_ere = CliConfig { quiet: true, dialect: RegexDialect::Ere, in_place: None, mode: RunMode::Combined, sep: LineSep::Newline, buffering: Buffering::Buffered, posix: false, line_wrap: 70, scripts: Vec::new(), files: Vec::new() };
let q_nul = CliConfig { quiet: true, sep: LineSep::Nul, dialect: RegexDialect::Bre, in_place: None, mode: RunMode::Combined, buffering: Buffering::Buffered, posix: false, line_wrap: 70, scripts: Vec::new(), files: Vec::new() };
let q_posix = CliConfig { quiet: true, posix: true, dialect: RegexDialect::Bre, in_place: None, mode: RunMode::Combined, sep: LineSep::Newline, buffering: Buffering::Buffered, line_wrap: 70, scripts: Vec::new(), files: Vec::new() };
let q_unbuf = CliConfig { quiet: true, buffering: Buffering::Unbuffered, dialect: RegexDialect::Bre, in_place: None, mode: RunMode::Combined, sep: LineSep::Newline, posix: false, line_wrap: 70, scripts: Vec::new(), files: Vec::new() };
let fast_bre: [Str; 12] = [Str::lit("s/ERROR/FATAL/p"), Str::lit("s/ERROR/FATAL/gp"), Str::lit("s/ERROR/FATAL/2p"), Str::lit("s/ERROR/FATAL/2gp"), Str::lit("s/ERROR/ERROR/p"), Str::lit("s/ERROR//p"), Str::lit("s/ERROR/X\\n/p"), Str::lit("s/error/FATAL/Ip"), Str::lit("s/error/FATAL/gIp"), Str::lit("s/ERROR/[&]/p"), Str::lit("s/a*/X/gp"), Str::lit("s/^/>/p")];
for s in fast_bre.iter() {
assert!(matches!(parse_prog(s, &quiet)?.fast_plan, FastPlan::SingleRegexSubst(..)));
}
assert!(matches!(parse_prog("#n\ns/ERROR/FATAL/p", &bre)?.fast_plan, FastPlan::SingleRegexSubst(..)));
assert!(matches!(parse_prog("s/$/!/p", &quiet)?.fast_plan, FastPlan::SingleRegexSubst(..)));
assert!(matches!(parse_prog("s/ms=([0-9]+)/lat=\\1/p", &q_ere)?.fast_plan, FastPlan::SingleRegexSubst(..)));
assert!(matches!(parse_prog("s/\\([a-z]\\)\\1/[\\1]/gp", &quiet)?.fast_plan, FastPlan::SingleRegexSubst(..)));
assert!(matches!(parse_prog("s/ERROR/FATAL/p", &q_posix)?.fast_plan, FastPlan::SingleRegexSubst(..)));
assert!(matches!(parse_prog("s/ERROR/FATAL/p", &q_nul)?.fast_plan, FastPlan::SingleRegexSubst(..)));
// Excluded shapes stay on the VM (and `e` remains rejected by the parser).
assert!(matches!(parse_prog("s/ERROR/FATAL/p", &bre)?.fast_plan, FastPlan::None));
assert!(matches!(parse_prog("s/ERROR/FATAL/", &quiet)?.fast_plan, FastPlan::None));
assert!(matches!(parse_prog("s/ERROR/FATAL/p", &q_unbuf)?.fast_plan, FastPlan::None));
assert!(matches!(parse_prog("s/ERROR/FATAL/pw /out.txt", &quiet)?.fast_plan, FastPlan::None));
assert!(matches!(parse_prog("s/a/b/p;s/c/d/p", &quiet)?.fast_plan, FastPlan::None));
assert!(matches!(parse_prog("2s/a/b/p", &quiet)?.fast_plan, FastPlan::None));
assert!(matches!(parse_prog("/x/s/a/b/p", &quiet)?.fast_plan, FastPlan::None));
assert!(matches!(parse_prog("!s/a/b/p", &quiet)?.fast_plan, FastPlan::None));
assert!(matches!(parse_prog("s//b/p", &quiet)?.fast_plan, FastPlan::None));
assert_parse_err("s/a/b/ep", &quiet);
let samples: [Str; 6] = [Str::new(), Str::lit("ok\nstill ok\n"), Str::lit("ok\nERROR one\nERROR a ERROR b ERROR\nerror ErRoR\n"), Str::lit("ok\r\nERROR one ERROR\r\nERROR\r\n"), Str::lit("ERROR"), Str::lit("ERROR\n\nno hit")];
{
let _layer_178 = rt::sys::MemFs::provide();
let _layer_179 = rt::sys::stdio::Null::provide();

for s in fast_bre.iter() {
for inp in samples.iter() {
assert_fast_matches_vm(s, inp.as_bytes(), &quiet)?;
}
}
for &s in ["s/a/X/p", "s/a/X/gp", "s/a/X/Ip", "s/a/X/gIp", "s/a*/X/p", "s/$/!/p", "s/a\\nb/X/p"].iter() {
assert_fast_matches_vm(s, b"a\r\nbaaA\n\nzzz\na", &quiet)?;
}
assert_fast_matches_vm("s/ms=([0-9]+)/lat=\\1/p", b"ok\nms=12 ms=34\nms=5", &q_ere)?;
assert_fast_matches_vm("s/ms=([0-9]+)/lat=\\1/gp", b"ok\nms=12 ms=34\nms=5", &q_ere)?;
assert_fast_matches_vm("s/\\([a-z]\\)\\1/[\\1]/gp", b"ab\naabcc\ndd", &quiet)?;
assert_fast_matches_vm("s/ERROR/FATAL/p", b"ok\nERROR 1\nERROR 2", &q_posix)?;
assert_fast_matches_vm("s/ERROR/FATAL/gp", b"\xff\xfeERROR\x80ERROR\nok\xc0\n\xe0ERROR", &quiet)?;
assert_fast_matches_vm("s/error/FATAL/gIp", b"\xc0error\xe0\nERROR\xff", &quiet)?;
assert_fast_matches_vm("s/ERROR/FATAL/gp", b"a\nERROR\nERROR\0ok\n\0ERROR", &q_nul)?;
assert_fast_matches_vm("s/ERROR/FATAL/2p", b"ERROR\0ERROR x ERROR\0ERROR y ERROR", &q_nul)?;
// Cross a FAST_CHUNK (256 KiB) boundary with a trailing unterminated match.
let mut big = Bytes::with_capacity((FAST_CHUNK + 256) as usize);
let pad = rt::text::repeat("x", 63);
for _ in 0u64..4100 {
rt::push_bytes(&mut big, pad.as_bytes());
rt::push_byte(&mut big, b'\n');
}
rt::push_bytes(&mut big, "head ERROR mid ERROR\nskip\ntail ERROR".as_bytes());
assert_fast_eq("s/ERROR/FATAL/p", &big, b"head FATAL mid ERROR\ntail FATAL", &quiet)?;
assert_fast_eq("s/ERROR/FATAL/gp", &big, b"head FATAL mid FATAL\ntail FATAL", &quiet)?;
}
// Exercise `run_fast_plan` (including equal-length in-place bypass and cross-file `st.pend`).
{
let _layer_180 = rt::sys::MemFs::provide();
let _layer_181 = rt::sys::env::Test::provide();

rt::sys::write_text("/q1", "ERROR")?;
rt::sys::write_text("/q2", "ok\n")?;
rt::sys::write_text("/q3", "ok")?;
rt::sys::write_text("/q4", "ERROR2")?;
rt::sys::write_text("/q5", "ERROR\n")?;
rt::sys::write_text("/q6", "keep\nERROR x ERROR\nmiss\n")?;
assert_exec_in_fs_ok(&[Str::lit("-n"), Str::lit("s/ERROR/FATAL/p"), Str::lit("/q6")], "", "FATAL x ERROR\n")?;
assert_exec_in_fs_ok(&[Str::lit("-n"), Str::lit("s/ERROR/FATAL/"), Str::lit("/q6")], "", "")?;
assert_exec_in_fs_ok(&[Str::lit("s/ERROR/FATAL/p"), Str::lit("/q6")], "", "keep\nFATAL x ERROR\nFATAL x ERROR\nmiss\n")?;
assert_exec_in_fs_ok(&[Str::lit("-n"), Str::lit("s/ERROR/FATAL/p"), Str::lit("/q1"), Str::lit("/q2")], "", "FATAL")?;
assert_exec_in_fs_ok(&[Str::lit("-n"), Str::lit("s/ERROR/FATAL/p"), Str::lit("/q1"), Str::lit("/q3"), Str::lit("/q4")], "", "FATAL\nFATAL2")?;
assert_exec_in_fs_ok(&[Str::lit("-n"), Str::lit("s/ERROR/FATAL/p"), Str::lit("/q3"), Str::lit("/q5")], "", "FATAL\n")?;
assert_exec_in_fs_ok(&[Str::lit("-n"), Str::lit("s/ERROR//p"), Str::lit("/q1"), Str::lit("/q5")], "", "\n\n")?;
assert_exec_in_fs_ok(&[Str::lit("-n"), Str::lit("s/ERROR/X\\n/p"), Str::lit("/q1"), Str::lit("/q5")], "", "X\n\nX\n\n")?;
assert_exec_in_fs_ok(&[Str::lit("-n"), Str::lit("s/ERROR/[&]/p"), Str::lit("/q1"), Str::lit("/q2")], "", "[ERROR]")?;
assert_exec_in_fs_ok(&[Str::lit("-n"), Str::lit("s/ERROR/[&]/p"), Str::lit("/q1"), Str::lit("/q4")], "", "[ERROR]\n[ERROR]2")?;
}
// Reusing `PcreScratch` in `regex_captures_at` preserves captures across hits and misses
// and propagates step-limit exhaustion directly.
let pcre_prog = parse_prog("s/\\(a\\|a\\)*\\(b\\|b\\)*\\(c\\)\\3/[\\3]/", &bre)?;
assert!(matches!(pcre_prog.regexes[0].engine, RegexEngine::Pcre { .. }));
let mut sc = RegexScratch::for_program(&pcre_prog);
let c_miss = regex_captures_at(&pcre_prog.regexes[0], 0, b"xyz", 0, &mut sc)?;
assert!(!c_miss.matched);
let c_hit = regex_captures_at(&pcre_prog.regexes[0], 0, b"abcc", 0, &mut sc)?;
assert!(c_hit.matched && c_hit.present[3] && c_hit.starts[3] == 2 && c_hit.ends[3] == 3);
let lim_err = match 'try_183: {
let _ = match regex_captures_at(&pcre_prog.regexes[0], 0, b"aaaaaaaaaaaaabbbbbbbbbbbbbxcc", 0, &mut sc) { Ok(v) => v, Err(e) => break 'try_183 Err(e) };
Ok(Str::new())
} { Ok(v) => v, Err(SedError { msg, .. }) => msg, };
assert!(lim_err.contains("step limit"));
// Scratch stays usable after a step-limit error.
let c_after = regex_captures_at(&pcre_prog.regexes[0], 0, b"cc", 0, &mut sc)?;
assert!(c_after.matched && c_after.present[3]);
Ok(())
});
}

#[test]
fn find_literal_icase_folds_ascii_case_with_exact_edge_boundary_and_non_ascii_behavior() {
rt::testing::check(|| {
let hay = *b"Abc DEF ghi";
let cases: [(&[u8], u64, &[u8], u64); 48] = [(&hay[..], 0, &b""[..], 0), (&hay[..], 5, &b""[..], 5), (&hay[..], 99, &b""[..], 99), (&hay[..], 12, &b"a"[..], 12), (&hay[..], 99, &b"a"[..], 12), (&hay[..], 10, &b"hi"[..], 12), (&hay[..], 11, &b"a"[..], 12), (&hay[..], 0, &b"Abc DEF ghi!"[..], 12), (&hay[..], 0, &b"a"[..], 0), (&hay[..], 0, &b"A"[..], 0), (&hay[..], 1, &b"a"[..], 12), (&hay[..], 0, &b"d"[..], 4), (&hay[..], 0, &b"D"[..], 4), (&hay[..], 5, &b"d"[..], 12), (&hay[..], 0, &b"i"[..], 10), (&hay[..], 0, &b" "[..], 3), (&hay[..], 4, &b" "[..], 7), (&hay[..], 8, &b" "[..], 12), (&b"x-z"[..], 0, &b"-"[..], 1), (&b"x_z"[..], 0, &b"-"[..], 4), (&b"x{z"[..], 0, &b"["[..], 4), (&hay[..], 0, &b"aBc"[..], 0), (&hay[..], 0, &b"dEf"[..], 4), (&hay[..], 0, &b"gHi"[..], 8), (&hay[..], 0, &b"abc"[..], 0), (&hay[..], 0, &b"bcD"[..], 12), (&hay[..], 0, &b"ghiX"[..], 12), (&hay[..], 0, &b"dE"[..], 4), (&hay[..], 0, &b"dF"[..], 12), (&hay[..], 0, &b"dG"[..], 12), (&b"tail HeLLo"[..], 0, &b"hello"[..], 5), (&b"tail HeLLo"[..], 0, &b"HELLO"[..], 5), (&b"tail HeLLo"[..], 6, &b"hello"[..], 11), (&b"xx_AbC_abC"[..], 0, &b"_abc"[..], 2), (&b"xx_AbC_abC"[..], 3, &b"_abc"[..], 6), (&b"abxdabcd"[..], 0, &b"abcd"[..], 4), (&b"ABxDaBcD"[..], 0, &b"abcd"[..], 4), (&b"x\xc0Y\xe0z"[..], 0, &b"\xc0"[..], 1), (&b"x\xc0Y\xe0z"[..], 2, &b"\xe0"[..], 3), (&b"x\xc0Y\xe0z"[..], 0, &b"\xe0"[..], 3), (&b"x\xe0z"[..], 0, &b"\xc0"[..], 4), (&b"x\xc0z"[..], 0, &b"\xe0"[..], 4), (&b"A\xe0Z"[..], 0, &b"a\xe0z"[..], 0), (&b"A\xe0Z"[..], 0, &b"a\xc0z"[..], 4), (&b"xA\xe0"[..], 0, &b"a\xe0"[..], 1), (&b"xA\xe0"[..], 0, &b"a\xc0"[..], 4), (&b"x\xc0Ab"[..], 0, &b"\xc0aB"[..], 1), (&b"x\xc0Ab"[..], 0, &b"\xe0ab"[..], 5)];
for &(src, from, needle, want) in cases.iter() {
assert_eq!(find_literal_icase(src, from, needle), want);
}
let mut prefix = Bytes::with_capacity(80);
prefix.resize(70, b'a');
rt::push_bytes(&mut prefix, "XABc".as_bytes());
assert_eq!(find_literal_icase(&prefix, 0, b"abc"), 71);
assert_eq!(find_literal_icase(&prefix, 72, b"abc"), 75);
let hi_first = make_decoy_buf(5, b'A', b'q', b'C', 72, b'a', b'B', b'c');
assert_eq!(find_literal_icase(&hi_first, 0, b"abc"), 72);
assert_eq!(find_literal_icase(&hi_first, 73, b"abc"), 97);
let lo_first = make_decoy_buf(17, b'a', b'Z', b'C', 79, b'A', b'b', b'C');
assert_eq!(find_literal_icase(&lo_first, 0, b"abc"), 79);
assert_eq!(find_literal_icase(&lo_first, 18, b"abc"), 79);
assert_eq!(find_literal_icase(&lo_first, 80, b"abc"), 97);
let ord_buf = make_decoy_buf(20, b'A', b'b', b'C', 70, b'a', b'B', b'c');
assert_eq!(find_literal_icase(&ord_buf, 0, b"abc"), 20);
assert_eq!(find_literal_icase(&ord_buf, 21, b"abc"), 70);
Ok(())
});
}

#[test]
fn file_routing_r_r_cursors_w_w_s_w_and_dev_std_work_hermetically() {
rt::testing::check(|| {
{
let _layer_185 = rt::sys::MemFs::provide();
let _layer_186 = rt::sys::stdio::Null::provide();

rt::sys::write_text("/rn.txt", "R1\n")?;
let bre = CliConfig { quiet: false, dialect: RegexDialect::Bre, in_place: None, mode: RunMode::Combined, sep: LineSep::Newline, buffering: Buffering::Buffered, posix: false, line_wrap: 70, scripts: Vec::new(), files: Vec::new() };
assert_sed("r /rn.txt\nN", "a\n", "a\nR1\n", &bre)?;
assert_sed("r /rn.txt\nN", "a\nb\n", "R1\na\nb\n", &bre)?;
assert_sed("r /rn.txt\nN;s/\\n/ /", "a\nb\nc\n", "R1\na b\nc\nR1\n", &bre)?;
}
{
let _layer_187 = rt::sys::MemFs::provide();
let _layer_188 = rt::sys::env::Test::provide();

assert_exec_in_fs_ok(&[Str::lit("s/foo/bar/g")], "foo one\nfoo two", "bar one\nbar two")?;
assert_exec_in_fs_ok(&[Str::lit("1!G;h;$!d")], "1\n2\n3\n", "3\n2\n1\n")?;
rt::sys::write_text("/data.txt", "alpha\nbeta\n")?;
assert_exec_in_fs_ok(&[Str::lit("-f"), Str::lit("-"), Str::lit("/data.txt")], "s/a/A/g\n", "AlphA\nbetA\n")?;
rt::sys::write_text("/inc.txt", "INC\n")?;
rt::sys::write_text("/rlines.txt", "R1\nR2\n")?;
rt::sys::write_text("/f1.txt", "one\n")?;
rt::sys::write_text("/f2.txt", "two")?;
rt::sys::write_text("/prog.sed", "F\n1,2R /rlines.txt\n1r /inc.txt\n2r /no_such_r.txt\ns/o/O/w /sub.txt\nw /all.txt\nw /dev/stderr\n")?;
let (cm, om, em) = exec_in_fs(&[Str::lit("-f"), Str::lit("/prog.sed"), Str::lit("/f1.txt"), Str::lit("-"), Str::lit("/f2.txt")], "mid\n")?;
assert_eq!(cm, 0);
assert_eq!(&*om, "/f1.txt\nOne\nR1\nINC\n-\nmid\nR2\n/f2.txt\ntwO");
assert_eq!(&*em, "One\nmid\ntwO");
assert_eq!(&*rt::sys::fs::read_text("/sub.txt")?, "One\ntwO");
assert_eq!(&*rt::sys::fs::read_text("/all.txt")?, "One\nmid\ntwO");
assert_exec_in_fs_ok(&[Str::lit("-n"), Str::lit("N;W /first.txt\nw /dev/stdout")], "L1\nL2\n", "L1\nL2\n")?;
assert_eq!(&*rt::sys::fs::read_text("/first.txt")?, "L1\n");
rt::sys::fs::create_dir("/adir")?;
let (cef, oef, eef) = exec_in_fs(&[Str::lit("s/one/ONE/g"), Str::lit("/missing.txt"), Str::lit("/adir"), Str::lit("/f1.txt")], "")?;
assert_eq!(cef, 2);
assert_eq!(&*oef, "ONE\n");
assert!(eef.contains("can't read /missing.txt"));
assert!(eef.contains("can't read /adir"));
let (cev, oev, eev) = exec_in_fs(&[Str::lit("F"), Str::lit("/missing.txt"), Str::lit("/adir"), Str::lit("/f1.txt")], "")?;
assert_eq!(cev, 2);
assert_eq!(&*oev, "/f1.txt\none\n");
assert!(eev.contains("can't read /missing.txt"));
assert!(eev.contains("can't read /adir"));
let (cfe, _, efe) = exec_in_fs(&[Str::lit("-f"), Str::lit("/no_such_script.sed"), Str::lit("/f1.txt")], "")?;
assert_eq!(cfe, 4);
assert!(efe.contains("couldn't open file /no_such_script.sed"));
let (cwe, _, ewe) = exec_in_fs(&[Str::lit("w /no_such_dir/out.txt"), Str::lit("/f1.txt")], "")?;
assert_eq!(cwe, 4);
assert!(ewe.contains("couldn't open file /no_such_dir/out.txt"));
let raw_in: Vec<u8> = vec![0xff, 0xfe, b'o', b'k', b'\n', 0x80, 0xc3, 0x28];
rt::sys::fs::write("/raw.bin", &raw_in)?;
assert_exec_bytes_stderr(&[Str::lit("-n"), Str::lit("w /dev/stderr"), Str::lit("/raw.bin")], b"", &raw_in);
let want_first: [u8; 5] = [0xff, 0xfe, b'o', b'k', b'\n'];
assert_exec_bytes_stderr(&[Str::lit("-n"), Str::lit("1W /dev/stderr"), Str::lit("/raw.bin")], b"", &want_first);
let want_sub: [u8; 5] = [0xff, 0xfe, b'O', b'K', b'\n'];
assert_exec_bytes_stderr(&[Str::lit("-n"), Str::lit("s/ok/OK/w /dev/stderr"), Str::lit("/raw.bin")], b"", &want_sub);
rt::sys::write_text("/c1.txt", "first")?;
rt::sys::write_text("/c2.txt", "second")?;
assert_exec_bytes_stderr(&[Str::lit("-n"), Str::lit("w /dev/stderr"), Str::lit("/c1.txt"), Str::lit("/c2.txt")], b"", b"first\nsecond");
let nul_in: [u8; 10] = [b'a', b'1', 0, 0xff, b'2', 0, b't', b'a', b'i', b'l'];
assert_exec_bytes_stderr(&[Str::lit("-n"), Str::lit("-z"), Str::lit("w /dev/stderr")], &nul_in, &nul_in);
assert_exec_in_fs_ok(&[Str::lit("-n"), Str::lit("s/a/1/;p;s/1/2/;w /dev/stdout")], "a\n", "1\n2\n")?;
assert_exec_in_fs_ok(&[Str::lit("w /dev/stdout")], "a\nb", "a\na\nb\nb")?;
rt::sys::write_text("/nums", "1\n2\n3\n")?;
rt::sys::write_text("/letters", "A\nB\n")?;
assert_exec_in_fs_ok(&[Str::lit("-e"), Str::lit("1R /nums"), Str::lit("-e"), Str::lit("2R /nums")], "x\ny\n", "x\n1\ny\n2\n")?;
assert_exec_in_fs_ok(&[Str::lit("-s"), Str::lit("R /nums\nR /letters\nR /nums"), Str::lit("/letters"), Str::lit("/letters")], "", "A\n1\nA\n2\nB\n3\nB\nA\n1\nA\n2\nB\n3\nB\n")?;
rt::sys::write_text("/empty.txt", "")?;
rt::sys::write_text("/one.txt", "x")?;
assert_exec_in_fs_ok(&[Str::lit("R /empty.txt")], "hi", "hi")?;
assert_exec_in_fs_ok(&[Str::lit("R /missing.txt")], "hi", "hi")?;
assert_exec_in_fs_ok(&[Str::lit("R /one.txt")], "hi", "hi\nx")?;
assert_exec_in_fs_ok(&[Str::lit("r /empty.txt")], "hi", "hi\n")?;
}
{
let _layer_189 = rt::sys::MemFs::provide();
let _layer_190 = rt::sys::env::Test::provide();
let _layer_191 = rt::sys::stdio::Null::provide();
let _layer_192 = FailErrSedHost::provide();

rt::sys::write_text("/in.txt", "hi\n")?;
assert_eq!(exec_raw_words_hosted(&raw_words(&[Str::lit("-n"), Str::lit("w /dev/stderr"), Str::lit("/in.txt")])), 4);
Ok(())
}
});
}

#[test]
fn separate_file_mode_isolates_hold_state_preserves_exit_codes_on_quit_and_bounds_lookahead() {
rt::testing::check(|| {
let sep_cfg = CliConfig { mode: RunMode::Separate, files: vec![Str::lit("/missing.txt"), Str::lit("/a.txt")], quiet: false, dialect: RegexDialect::Bre, in_place: None, sep: LineSep::Newline, buffering: Buffering::Buffered, posix: false, line_wrap: 70, scripts: Vec::new() };
assert!(matches!(parse_prog("1q", &sep_cfg)?.fast_plan, FastPlan::LineSlice { op: LineSliceOp::QuitAt, .. }));
assert!(matches!(parse_prog("1q 0", &sep_cfg)?.fast_plan, FastPlan::LineSlice { op: LineSliceOp::QuitAt, .. }));
assert!(matches!(parse_prog("1q 5", &sep_cfg)?.fast_plan, FastPlan::LineSlice { op: LineSliceOp::QuitAt, .. }));
{
let _layer_195 = rt::sys::MemFs::provide();
let _layer_196 = rt::sys::env::Test::provide();

rt::sys::write_text("/f1.txt", "abc")?;
rt::sys::write_text("/f2.txt", "def\n")?;
assert_exec_in_fs_ok(&[Str::lit("-s"), Str::lit("-n"), Str::lit("-e"), Str::lit("/abc/h"), Str::lit("-e"), Str::lit("/def/{g;p}")], "", "")?;
assert_exec_in_fs_ok(&[Str::lit("-s"), Str::lit("-n"), Str::lit("-e"), Str::lit("/abc/h"), Str::lit("-e"), Str::lit("/def/{g;p}"), Str::lit("/f1.txt"), Str::lit("/f2.txt")], "", "\n")?;
let (c2, o2, e2) = exec_in_fs(&[Str::lit("-s"), Str::lit("-n"), Str::lit("-e"), Str::lit("/abc/h"), Str::lit("-e"), Str::lit("/def/{G;p}"), Str::lit("/f1.txt"), Str::lit("/f2.txt")], "")?;
let (c4, o4, e4) = exec_in_fs(&[Str::lit("-n"), Str::lit("-e"), Str::lit("/def/{G;p}"), Str::lit("/f2.txt")], "")?;
assert_eq!(c2, 0);
assert_eq!(&*e2, "");
assert_eq!(&*o2, "def\n\n");
assert_eq!(&*o2, &*o4);
assert_eq!(c4, 0);
assert_eq!(&*e4, "");
assert_exec_in_fs_ok(&[Str::lit("-s"), Str::lit("-n"), Str::lit("-e"), Str::lit("/abc/h"), Str::lit("-e"), Str::lit("/def/{x;p}"), Str::lit("/f1.txt"), Str::lit("/f2.txt")], "", "\n")?;
rt::sys::write_text("/a.txt", "a1\na2\n")?;
rt::sys::write_text("/b.txt", "b1\nb2\n")?;
rt::sys::write_text("/one.txt", "only\n")?;
rt::sys::write_text("/nonl.txt", "nonl")?;
rt::sys::write_text("/empty.txt", "")?;
let (cf1, of1, ef1) = exec_in_fs(&[Str::lit("-s"), Str::lit("1q"), Str::lit("/missing.txt"), Str::lit("/a.txt"), Str::lit("/later_missing.txt")], "")?;
assert_eq!(cf1, 2);
assert_eq!(&*of1, "a1\n");
assert!(ef1.contains("can't read /missing.txt"));
assert!(!ef1.contains("/later_missing.txt"));
let miss_q: [(Str, Str, Str); 5] = [(Str::lit("1q 0"), Str::lit("/a.txt"), Str::lit("a1\n")), (Str::lit("2q"), Str::lit("/one.txt"), Str::lit("only\n")), (Str::lit("q"), Str::lit("/a.txt"), Str::lit("a1\n")), (Str::lit("1Q"), Str::lit("/a.txt"), Str::new()), (Str::lit("1Q 0"), Str::lit("/a.txt"), Str::new())];
for (sc, f, want) in miss_q.iter() {
assert_exec_in_fs_err(&[Str::lit("-s"), rt::owned(&sc), Str::lit("/missing.txt"), rt::owned(&f)], "", 2, want, "can't read /missing.txt")?;
}
assert_exec_in_fs_err(&[Str::lit("-s"), Str::lit("-u"), Str::lit("1q"), Str::lit("/missing.txt"), Str::lit("/a.txt")], "", 2, "a1\n", "can't read /missing.txt")?;
assert_exec_in_fs_err(&[Str::lit("-s"), Str::lit("-u"), Str::lit("1q 0"), Str::lit("/missing.txt"), Str::lit("/a.txt")], "", 2, "a1\n", "can't read /missing.txt")?;
let (c5_ok, o5_ok, e5_ok) = exec_in_fs(&[Str::lit("-s"), Str::lit("1q 5"), Str::lit("/a.txt")], "")?;
assert_eq!(c5_ok, 5);
assert_eq!(&*o5_ok, "a1\n");
assert_eq!(&*e5_ok, "");
assert_exec_in_fs_err(&[Str::lit("-s"), Str::lit("1q 5"), Str::lit("/missing.txt"), Str::lit("/a.txt")], "", 5, "a1\n", "can't read /missing.txt")?;
assert_exec_in_fs_err(&[Str::lit("-s"), Str::lit("-u"), Str::lit("1q 5"), Str::lit("/missing.txt"), Str::lit("/a.txt")], "", 5, "a1\n", "can't read /missing.txt")?;
let q_no_open: [(Str, Str, Str); 4] = [(Str::lit("1p;1q"), Str::lit("/one.txt"), Str::lit("only\n")), (Str::lit("1p;1q"), Str::lit("/nonl.txt"), Str::lit("nonl\n")), (Str::lit("1p;1q"), Str::lit("/a.txt"), Str::lit("a1\n")), (Str::lit("$p;$q"), Str::lit("/a.txt"), Str::lit("a2\n"))];
for (sc, f, want) in q_no_open.iter() {
assert_exec_in_fs_ok(&[Str::lit("-s"), Str::lit("-n"), rt::owned(&sc), rt::owned(&f), Str::lit("/missing.txt")], "", want)?;
}
assert_exec_in_fs_ok(&[Str::lit("-s"), Str::lit("1Q"), Str::lit("/one.txt"), Str::lit("/missing.txt")], "", "")?;
let ls = run_lockstep(&[Str::lit("-s"), Str::lit("-n"), Str::lit("1p;1q"), Str::lit("/one.txt"), Str::lit("-")], &[Str::lit("stdin\n")], "", WriteFault::None);
assert_eq!(ls.code, 0);
assert_eq!(&*ls.out_text, "only\n");
assert_eq!(ls.reads, 0);
assert_exec_in_fs_ok(&[Str::lit("-s"), Str::lit("-n"), Str::lit("$p"), Str::lit("/a.txt"), Str::lit("/b.txt")], "", "a2\nb2\n")?;
assert_exec_in_fs_ok(&[Str::lit("-s"), Str::lit("-n"), Str::lit("$p"), Str::lit("/nonl.txt"), Str::lit("/b.txt")], "", "nonl\nb2\n")?;
assert_exec_in_fs_err(&[Str::lit("-s"), Str::lit("-n"), Str::lit("$p"), Str::lit("/a.txt"), Str::lit("/missing.txt")], "", 2, "a2\n", "can't read /missing.txt")?;
assert_exec_in_fs_err(&[Str::lit("-s"), Str::lit("1q"), Str::lit("/empty.txt"), Str::lit("/missing.txt")], "", 2, "", "can't read /missing.txt")?;
assert_exec_in_fs_ok(&[Str::lit("-s"), Str::lit("n;s/^/>/"), Str::lit("/one.txt"), Str::lit("/b.txt")], "", "only\nb1\n>b2\n")?;
assert_exec_in_fs_ok(&[Str::lit("-s"), Str::lit("N;s/\\n/:/"), Str::lit("/one.txt"), Str::lit("/b.txt")], "", "only\nb1:b2\n")?;
assert_exec_in_fs_ok(&[Str::lit("-n"), Str::lit("$p"), Str::lit("/a.txt"), Str::lit("/empty.txt")], "", "a2\n")?;
assert_exec_in_fs_ok(&[Str::lit("-n"), Str::lit("$p"), Str::lit("/nonl.txt"), Str::lit("/empty.txt")], "", "nonl")?;
assert_exec_in_fs_err(&[Str::lit("-n"), Str::lit("$p;$q"), Str::lit("/a.txt"), Str::lit("/missing.txt")], "", 2, "a2\n", "can't read /missing.txt")?;
Ok(())
}
});
}

pub struct CountOpenFs {
watched: Str,
count: std::sync::Arc<rt::sync::Mutex<u64>>,
}
impl CountOpenFs {
pub fn provide(watched: Str, count: std::sync::Arc<rt::sync::Mutex<u64>>) -> rt::service::Provided {
let layer = std::sync::Arc::new(Self { watched, count });
rt::sys::FS.provide(layer)
}
}
impl rt::sys::Fs for CountOpenFs {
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
rt::sys::fs::stat_fd(fd)
}
fn read_prealloc_fd(&self, _fd: Fd) -> u64 {
rt::sys::fs::read_prealloc_fd(_fd)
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
if *path == self.watched {
(|n: &mut u64| -> ()  {
*n += 1;
})(&mut *self.count.lock());
}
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
fn dollar_address_probes_eof_lazily_and_skips_later_files_on_early_quit() {
rt::testing::check(|| {
{
let _layer_203 = rt::sys::MemFs::provide();
let _layer_204 = rt::sys::env::Test::provide();

for (p, body) in [(Str::lit("/first.txt"), Str::lit("STOP\n")), (Str::lit("/two.txt"), Str::lit("a\nSTOP\n")), (Str::lit("/second.txt"), Str::lit("b\n")), (Str::lit("/nonl.txt"), Str::lit("STOP")), (Str::lit("/empty.txt"), Str::new()), (Str::lit("/nul.txt"), Str::lit("STOP\x00")), (Str::lit("/ip.txt"), Str::lit("STOP\n"))].iter() {
rt::sys::write_text(p, body)?;
}
rt::sys::fs::create_dir("/adir")?;
let no_open: [(bool, Str, Str, u8, Str); 13] = [(true, Str::lit("/STOP/q; $q 1"), Str::lit("/first.txt"), 0, Str::new()), (false, Str::lit("1q; $p"), Str::lit("/first.txt"), 0, Str::lit("STOP\n")), (false, Str::lit("1q 7; $p"), Str::lit("/first.txt"), 7, Str::lit("STOP\n")), (false, Str::lit("1Q; $p"), Str::lit("/first.txt"), 0, Str::new()), (false, Str::lit("1Q 5; $p"), Str::lit("/first.txt"), 5, Str::new()), (false, Str::lit("2q; $p"), Str::lit("/two.txt"), 0, Str::lit("a\nSTOP\n")), (false, Str::lit("1q; $p"), Str::lit("/nonl.txt"), 0, Str::lit("STOP\n")), (true, Str::lit("2,$p; 1q"), Str::lit("/first.txt"), 0, Str::new()), (true, Str::lit("/NOPE/,$p; 1q"), Str::lit("/first.txt"), 0, Str::new()), (true, Str::lit("1,$p; 1q"), Str::lit("/two.txt"), 0, Str::lit("a\n")), (true, Str::lit("2{$p}; 1q"), Str::lit("/first.txt"), 0, Str::new()), (true, Str::lit("/STOP/b end; $q 1; :end; q"), Str::lit("/first.txt"), 0, Str::new()), (true, Str::lit("1q; G; h; $!d"), Str::lit("/first.txt"), 0, Str::new())];
for (quiet, sc, f, want_code, want_out) in no_open.iter() {
let (code, out_text, err_text) = if *quiet {
exec_in_fs(&[Str::lit("-n"), rt::owned(&sc), rt::owned(&f), Str::lit("/missing.txt")], "")?
} else {
exec_in_fs(&[rt::owned(&sc), rt::owned(&f), Str::lit("/missing.txt")], "")?
};
assert_eq!(code, *want_code);
assert_eq!(&*out_text, AsRef::<str>::as_ref(&want_out));
assert_eq!(&*err_text, "");
}
assert_exec_in_fs_ok(&[Str::lit("-n"), Str::lit("/STOP/q; $q 1"), Str::lit("/first.txt"), Str::lit("/adir")], "", "")?;
assert_exec_in_fs_ok(&[Str::lit("-z"), Str::lit("-n"), Str::lit("/STOP/q; $q 1"), Str::lit("/nul.txt"), Str::lit("/missing.txt")], "", "")?;
assert_exec_in_fs_ok(&[Str::lit("-s"), Str::lit("-n"), Str::lit("/STOP/q; $q 1"), Str::lit("/first.txt"), Str::lit("/missing.txt")], "", "")?;
assert_exec_in_fs_ok(&[Str::lit("-s"), Str::lit("-n"), Str::lit("$p; /STOP/q"), Str::lit("/first.txt"), Str::lit("/missing.txt")], "", "STOP\n")?;
assert_exec_in_fs_ok(&[Str::lit("-i"), Str::lit("-n"), Str::lit("/STOP/q; $q 1"), Str::lit("/ip.txt"), Str::lit("/missing.txt")], "", "")?;
assert_exec_in_fs_ok(&[Str::lit("-n"), Str::lit("1q; $p"), Str::lit("-"), Str::lit("/missing.txt")], "STOP\n", "")?;
let (cm, om, em) = exec_in_fs(&[Str::lit("-n"), Str::lit("1q; $p"), Str::lit("/missing.txt"), Str::lit("/first.txt"), Str::lit("/later.txt")], "")?;
assert_eq!(cm, 2);
assert_eq!(&*om, "");
assert!(em.contains("can't read /missing.txt"));
assert!(!em.contains("/later.txt"));
for (sc, want) in [(Str::lit("N; 2q; $p"), Str::lit("STOP\nb\n")), (Str::lit("n; 2q; $p"), Str::lit("STOP\nb\n")), (Str::lit("$!N; 2q; $p"), Str::lit("STOP\nb\n")), (Str::lit("1{N;D}; 2q; $p"), Str::lit("b\n"))].iter() {
assert_exec_in_fs_ok(&[rt::owned(&sc), Str::lit("/first.txt"), Str::lit("/second.txt"), Str::lit("/missing.txt")], "", want)?;
}
assert_exec_in_fs_ok(&[Str::lit("-n"), Str::lit("$p"), Str::lit("/first.txt"), Str::lit("/second.txt")], "", "b\n")?;
assert_exec_in_fs_ok(&[Str::lit("-n"), Str::lit("$p"), Str::lit("/first.txt"), Str::lit("/empty.txt")], "", "STOP\n")?;
assert_exec_in_fs_ok(&[Str::lit("-n"), Str::lit("$p"), Str::lit("/first.txt"), Str::lit("/empty.txt"), Str::lit("/second.txt")], "", "b\n")?;
assert_exec_in_fs_ok(&[Str::lit("-n"), Str::lit("$p"), Str::lit("/nonl.txt"), Str::lit("/second.txt")], "", "b\n")?;
assert_exec_in_fs_ok(&[Str::lit("-n"), Str::lit("$p"), Str::lit("/empty.txt"), Str::lit("/first.txt")], "", "STOP\n")?;
assert_exec_in_fs_ok(&[Str::lit("-n"), Str::lit("1{$p; N; $p}"), Str::lit("/first.txt"), Str::lit("/second.txt"), Str::lit("/empty.txt")], "", "STOP\nb\n")?;
assert_exec_in_fs_ok(&[Str::lit("-n"), Str::lit("1{$p; n; $p}"), Str::lit("/first.txt"), Str::lit("/second.txt"), Str::lit("/empty.txt")], "", "b\n")?;
assert_exec_in_fs_ok(&[Str::lit("-n"), Str::lit("F; $p"), Str::lit("/first.txt"), Str::lit("/empty.txt"), Str::lit("/second.txt")], "", "/first.txt\n/second.txt\nb\n")?;
assert_exec_in_fs_ok(&[Str::lit("1!G; h; $!d"), Str::lit("/first.txt"), Str::lit("/second.txt")], "", "b\nSTOP\n")?;
assert_exec_in_fs_ok(&[Str::lit("-s"), Str::lit("-n"), Str::lit("$p"), Str::lit("/first.txt"), Str::lit("/second.txt")], "", "STOP\nb\n")?;
for (sc, f, want) in [(Str::lit("$p; 1q"), Str::lit("/first.txt"), Str::lit("STOP\n")), (Str::lit("1,$p; 1q"), Str::lit("/first.txt"), Str::lit("STOP\n")), (Str::lit("1,$p; 2q"), Str::lit("/two.txt"), Str::lit("a\nSTOP\n")), (Str::lit("/STOP/,$p; 1q"), Str::lit("/first.txt"), Str::lit("STOP\n")), (Str::lit("G; h; $!d; 1q"), Str::lit("/first.txt"), Str::new()), (Str::lit("1q; $p"), Str::lit("/empty.txt"), Str::new())].iter() {
assert_exec_in_fs_err(&[Str::lit("-n"), rt::owned(&sc), rt::owned(&f), Str::lit("/missing.txt")], "", 2, want, "can't read /missing.txt")?;
}
assert_exec_in_fs_err(&[Str::lit("-n"), Str::lit("$p"), Str::lit("/first.txt"), Str::lit("/missing.txt"), Str::lit("/second.txt")], "", 2, "b\n", "can't read /missing.txt")?;
let opens = std::sync::Arc::new(rt::sync::Mutex::new(0));
let mut opens_scope = Scoped::new(opens, drop);
let opens = &mut *opens_scope;
{
let _layer_201 = CountOpenFs::provide(Str::lit("/second.txt"), opens.clone());

assert_exec_in_fs_ok(&[Str::lit("-n"), Str::lit("/STOP/q; $q 1"), Str::lit("/first.txt"), Str::lit("/second.txt")], "", "")?;
assert_eq!(run_lockstep(&[Str::lit("-u"), Str::lit("-n"), Str::lit("p; $p"), Str::lit("/first.txt"), Str::lit("/second.txt")], &[], "", WriteFault::BrokenPipe).code, 0);
}
assert_eq!(*opens.lock(), 0);
{
let _layer_202 = CountOpenFs::provide(Str::lit("/missing.txt"), opens.clone());

assert_exec_in_fs_err(&[Str::lit("-n"), Str::lit("$p; $q"), Str::lit("/first.txt"), Str::lit("/missing.txt")], "", 2, "STOP\n", "can't read /missing.txt")?;
}
assert_eq!(*opens.lock(), 1);
let ls_file = run_lockstep(&[Str::lit("-n"), Str::lit("/STOP/q; $q 1"), Str::lit("/first.txt"), Str::lit("-")], &[Str::lit("stdin\n")], "", WriteFault::None);
assert_eq!(ls_file.code, 0);
assert_eq!(ls_file.reads, 0);
assert_lockstep_fault(&[Str::lit("-n"), Str::lit("1q; $p")], WriteFault::None, 0, 1);
assert_lockstep_fault(&[Str::lit("-s"), Str::lit("-n"), Str::lit("1q; $p")], WriteFault::None, 0, 1);
assert_lockstep_fault(&[Str::lit("-s"), Str::lit("-n"), Str::lit("1q")], WriteFault::None, 0, 1);
let ls_byte = run_lockstep(&[Str::lit("-u"), Str::lit("-n"), Str::lit("p; $p; 1q")], &[Str::lit("STOP\n"), Str::lit("x"), Str::lit("rest\n")], "", WriteFault::None);
assert_eq!(ls_byte.code, 0);
assert_eq!(&*ls_byte.out_text, "STOP\n");
assert_eq!(ls_byte.reads, 2);
assert_lockstep_snaps(&[Str::lit("-u"), Str::lit("-n"), Str::lit("p; $p")], &[Str::lit("STOP\n"), Str::lit("x"), Str::lit("\n")], "STOP\nx\nx\n", &[Str::new(), Str::lit("STOP\n"), Str::lit("STOP\n"), Str::lit("STOP\nx\n")]);
assert_lockstep_snaps(&[Str::lit("-s"), Str::lit("-u"), Str::lit("n")], &[Str::lit("1\n"), Str::lit("2\n")], "1\n2\n", &[Str::new(), Str::lit("1\n"), Str::lit("1\n2\n")]);
let bp_w = run_lockstep(&[Str::lit("-u"), Str::lit("-n"), Str::lit("p; $p; w /side.txt")], &[Str::lit("1\n"), Str::lit("2\n")], "/side.txt", WriteFault::BrokenPipe);
assert_eq!(bp_w.code, 0);
assert_eq!(bp_w.reads, 1);
assert_eq!(&*rt::sys::fs::read_text("/side.txt")?, "");
assert_lockstep_fault(&[Str::lit("-u"), Str::lit("-n"), Str::lit("p; $p")], WriteFault::Full, 4, 1);
assert_lockstep_fault(&[Str::lit("-s"), Str::lit("-u"), Str::lit("n")], WriteFault::BrokenPipe, 0, 1);
assert_lockstep_fault(&[Str::lit("-s"), Str::lit("-u"), Str::lit("-n"), Str::lit("p; N")], WriteFault::BrokenPipe, 0, 1);
assert_lockstep_fault(&[Str::lit("-u"), Str::lit("-n"), Str::lit("p; G; h; $!d")], WriteFault::BrokenPipe, 0, 1);
Ok(())
}
});
}

pub(crate) fn assert_stdin_unread(words: &[Str], stdin_bytes: &[u8], want_output: &[u8], want_unread: &[u8]) {
{
let _layer_205 = TestStdioTapeMem::provide();
let _layer_206 = TestStdio::provide();
let _layer_207 = TestSedHost::provide();

test_stdio_tape::feed(stdin_bytes);
let code = exec_raw_words_hosted(&raw_words(words));
let output = test_stdio_tape::take_out();
let unread = test_stdio_tape::take_unread();
assert_eq!(code, 0);
assert!(&output == want_output);
assert!(&unread == want_unread);
}
}

#[test]
fn unbuffered_mode_stops_reading_at_the_quitting_record_delimiter() {
rt::testing::check(|| {
{
let _layer_208 = rt::sys::MemFs::provide();
let _layer_209 = rt::sys::env::Test::provide();

assert_stdin_unread(&[Str::lit("-u"), Str::lit("1q")], b"a\nb\nc\n", b"a\n", b"b\nc\n");
assert_stdin_unread(&[Str::lit("-u"), Str::lit("1Q")], b"a\nb\nc\n", b"", b"b\nc\n");
assert_stdin_unread(&[Str::lit("-u"), Str::lit("2q")], b"a\nb\nc\n", b"a\nb\n", b"c\n");
assert_stdin_unread(&[Str::lit("-u"), Str::lit("-z"), Str::lit("1q")], b"a\x00b\x00c\x00", b"a\x00", b"b\x00c\x00");
assert_stdin_unread(&[Str::lit("-uz"), Str::lit("2q")], b"a\x00b\x00c\x00", b"a\x00b\x00", b"c\x00");
assert_stdin_unread(&[Str::lit("-u"), Str::lit("1q")], b"a", b"a\n", b"");
assert_stdin_unread(&[Str::lit("-u"), Str::lit("1q")], b"", b"", b"");
assert_stdin_unread(&[Str::lit("-u"), Str::lit("-n"), Str::lit("p; $p; 1q")], b"a\nb\nc\n", b"a\n", b"\nc\n");
assert_stdin_unread(&[Str::lit("1q")], b"a\nb\nc\n", b"a\n", b"");
assert_stdin_unread(&[Str::lit("-z"), Str::lit("1q")], b"a\x00b\x00c\x00", b"a\x00", b"");
rt::sys::write_text("/in.txt", "a\nb\nc\n")?;
assert_exec_in_fs_ok(&[Str::lit("-u"), Str::lit("1q"), Str::lit("/in.txt")], "", "a\n")?;
assert_exec_in_fs_ok(&[Str::lit("-u"), Str::lit("2q"), Str::lit("/in.txt")], "", "a\nb\n")?;
}
{
let _layer_210 = rt::sys::MemFs::provide();
let _layer_211 = rt::sys::env::Test::provide();
let _layer_212 = FailReadStdio::provide();
let _layer_213 = NullSedHost::provide();

assert_eq!(exec_raw_words_hosted(&raw_words(&[Str::lit("-u"), Str::lit("1q")])), 4);
Ok(())
}
});
}

#[test]
fn unbuffered_streaming_lockstep_flushing_write_faults_and_chunked_long_lines_work_cleanly() {
rt::testing::check(|| {
{
let _layer_214 = rt::sys::MemFs::provide();
let _layer_215 = rt::sys::env::Test::provide();
let _layer_216 = rt::sys::stdio::BrokenPipe::provide();

rt::sys::write_text("/in.txt", "alpha\nbeta\n")?;
assert_eq!(exec_raw_words(&raw_words(&[Str::lit("--help")])), 0);
assert_eq!(exec_raw_words(&raw_words(&[Str::lit("--version")])), 0);
assert_eq!(exec_raw_words(&raw_words(&[Str::lit("s/a/A/g"), Str::lit("/in.txt")])), 0);
assert_eq!(exec_raw_words(&raw_words(&[Str::lit("G"), Str::lit("/in.txt")])), 0);
assert_eq!(exec_raw_words(&raw_words(&[Str::lit("q 5"), Str::lit("/in.txt")])), 0);
assert_eq!(exec_raw_words(&raw_words(&[Str::lit("-n"), Str::lit("w /dev/stdout"), Str::lit("/in.txt")])), 0);
assert_eq!(exec_raw_words(&raw_words(&[Str::lit("-i"), Str::lit("w /dev/stdout\ns/a/A/g"), Str::lit("/in.txt")])), 0);
assert_eq!(&*rt::sys::fs::read_text("/in.txt")?, "AlphA\nbetA\n");
}
{
let _layer_217 = rt::sys::MemFs::provide();
let _layer_218 = rt::sys::env::Test::provide();
let _layer_219 = rt::sys::stdio::Full::provide();

rt::sys::write_text("/in.txt", "alpha\nbeta\n")?;
assert_eq!(exec_raw_words(&raw_words(&[Str::lit("--help")])), 4);
assert_eq!(exec_raw_words(&raw_words(&[Str::lit("--version")])), 4);
assert_eq!(exec_raw_words(&raw_words(&[Str::lit("s/a/A/g"), Str::lit("/in.txt")])), 4);
assert_eq!(exec_raw_words(&raw_words(&[Str::lit("G"), Str::lit("/in.txt")])), 4);
assert_eq!(exec_raw_words(&raw_words(&[Str::lit("-n"), Str::lit("w /dev/stdout"), Str::lit("/in.txt")])), 4);
}
{
let _layer_220 = rt::sys::MemFs::provide();
let _layer_221 = rt::sys::env::Test::provide();
let _layer_222 = FailReadStdio::provide();
let _layer_223 = NullSedHost::provide();

assert_eq!(exec_raw_words_hosted(&raw_words(&[Str::lit("s/a/A/g")])), 4);
assert_eq!(exec_raw_words_hosted(&raw_words(&[Str::lit("G")])), 4);
assert_eq!(exec_raw_words_hosted(&raw_words(&[Str::lit("-f"), Str::lit("-")])), 4);
}
let one6: [u64; 1] = [6];
let two3: [u64; 3] = [2, 2, 2];
assert_counted(&[Str::lit("-n"), Str::lit("p")], "a\nb\nc\n", "a\nb\nc\n", &one6)?;
assert_counted(&[Str::lit("-u"), Str::lit("-n"), Str::lit("p")], "a\nb\nc\n", "a\nb\nc\n", &two3)?;
assert_counted(&[Str::lit("s/a/A/g")], "a\nb\na\n", "A\nb\nA\n", &one6)?;
assert_counted(&[Str::lit("-u"), Str::lit("s/a/A/g")], "a\nb\na\n", "A\nb\nA\n", &two3)?;
{
let _layer_226 = rt::sys::MemFs::provide();
let _layer_227 = rt::sys::env::Test::provide();

assert_lockstep_snaps(&[Str::lit("-u"), Str::lit("1a\\X")], &[Str::lit("1\n"), Str::lit("2\n")], "1\nX\n2\n", &[Str::new(), Str::lit("1\nX\n"), Str::lit("1\nX\n2\n")]);
rt::sys::write_text("/inc.txt", "R\n")?;
assert_lockstep_snaps(&[Str::lit("-u"), Str::lit("1r /inc.txt")], &[Str::lit("1\n"), Str::lit("2\n")], "1\nR\n2\n", &[Str::new(), Str::lit("1\nR\n"), Str::lit("1\nR\n2\n")]);
assert_exec_in_fs_ok(&[Str::lit("-u"), Str::lit("1a\\X\nQ")], "1\n2\n", "")?;
assert_lockstep_snaps(&[Str::lit("-u"), Str::lit("n")], &[Str::lit("1\n"), Str::lit("2\n")], "1\n2\n", &[Str::new(), Str::lit("1\n"), Str::lit("1\n2\n")]);
assert_lockstep_snaps(&[Str::lit("-u"), Str::lit("-n"), Str::lit("p;N")], &[Str::lit("1\n"), Str::lit("2\n")], "1\n", &[Str::new(), Str::lit("1\n"), Str::lit("1\n")]);
assert_lockstep_snaps(&[Str::lit("-u"), Str::lit("-n"), Str::lit("N;P;D")], &[Str::lit("1\n"), Str::lit("2\n"), Str::lit("3\n")], "1\n2\n", &[Str::new(), Str::new(), Str::lit("1\n"), Str::lit("1\n2\n")]);
assert_lockstep_snaps(&[Str::lit("-u"), Str::lit("/1/c\\X")], &[Str::lit("1\n"), Str::lit("2\n")], "X\n2\n", &[Str::new(), Str::lit("X\n"), Str::lit("X\n2\n")]);
let rw = run_lockstep(&[Str::lit("-u"), Str::lit("-n"), Str::lit("w /w_unbuf.txt")], &[Str::lit("1\n"), Str::lit("2\n")], "/w_unbuf.txt", WriteFault::None);
assert_eq!(rw.code, 0);
assert_str_slice_eq(&rw.file_snaps, &[Str::new(), Str::lit("1\n"), Str::lit("1\n2\n")]);
assert_eq!(&*rt::sys::fs::read_text("/w_unbuf.txt")?, "1\n2\n");
let rwb = run_lockstep(&[Str::lit("-n"), Str::lit("w /w_buf.txt")], &[Str::lit("1\n"), Str::lit("2\n")], "/w_buf.txt", WriteFault::None);
assert_eq!(rwb.code, 0);
assert_eq!(rwb.file_snaps.len() as u64, 3);
assert_eq!(&*rwb.file_snaps[1], "");
assert_eq!(&*rt::sys::fs::read_text("/w_buf.txt")?, "1\n2\n");
assert_lockstep_fault(&[Str::lit("-u"), Str::lit("n")], WriteFault::Full, 4, 1);
assert_lockstep_fault(&[Str::lit("-u"), Str::lit("-n"), Str::lit("p;N")], WriteFault::Full, 4, 1);
assert_lockstep_fault(&[Str::lit("-u"), Str::lit("n")], WriteFault::BrokenPipe, 0, 1);
assert_lockstep_fault(&[Str::lit("-u"), Str::lit("-n"), Str::lit("p;N")], WriteFault::BrokenPipe, 0, 1);
assert_lockstep_stop(&[Str::lit("-n"), Str::lit(":a;p;ba")], &[Str::lit("a\n"), Str::lit("b\n")], WriteFault::BrokenPipe, 0, "", 1, 1, VM_FLUSH_MARK);
assert_lockstep_stop(&[Str::lit("-u"), Str::lit("-n"), Str::lit(":a;p;ba")], &[Str::lit("a\n"), Str::lit("b\n")], WriteFault::BrokenPipe, 0, "", 1, 1, 2);
assert_lockstep_stop(&[Str::lit("-u"), Str::lit("-n"), Str::lit(":a;p;ba")], &[Str::lit("a\n")], WriteFault::BrokenAfter(6), 0, "a\na\na\n", 1, 4, 2);
assert_lockstep_stop(&[Str::lit("-n"), Str::lit(":a;p;ba")], &[Str::lit("a\n")], WriteFault::Full, 4, "", 1, 1, VM_FLUSH_MARK);
let ltu = run_lockstep(&[Str::lit("-u"), Str::lit("-n"), Str::lit(":a;p;s/x//;ta")], &[Str::lit("xxx\n")], "", WriteFault::None);
assert_eq!(ltu.code, 0);
assert_eq!(&*ltu.out_text, "xxx\nxx\nx\n\n");
assert_eq!(ltu.writes, 4);
let ltb = run_lockstep(&[Str::lit("-n"), Str::lit(":a;p;s/x//;ta")], &[Str::lit("xxx\n")], "", WriteFault::None);
assert_eq!(ltb.code, 0);
assert_eq!(&*ltb.out_text, "xxx\nxx\nx\n\n");
assert_eq!(ltb.writes, 1);
assert_lockstep_stop(&[Str::lit("-u"), Str::lit("-n"), Str::lit(":a;p;Ta")], &[Str::lit("a\n")], WriteFault::BrokenPipe, 0, "", 1, 1, 2);
let ldu = run_lockstep(&[Str::lit("-u"), Str::lit("-n"), Str::lit("s/x/1\\n2\\n3/;P;D")], &[Str::lit("x\n")], "", WriteFault::None);
assert_eq!(ldu.code, 0);
assert_eq!(&*ldu.out_text, "1\n2\n3\n");
assert_eq!(ldu.writes, 3);
assert_lockstep_stop(&[Str::lit("-u"), Str::lit("-n"), Str::lit("s/x/1\\n2\\n3/;P;D")], &[Str::lit("x\n"), Str::lit("y\n")], WriteFault::BrokenPipe, 0, "", 1, 1, 2);
assert!(matches!(parse_prog("s/NEEDLE/X/g", &CliConfig { quiet: false, dialect: RegexDialect::Bre, in_place: None, mode: RunMode::Combined, sep: LineSep::Newline, buffering: Buffering::Buffered, posix: false, line_wrap: 70, scripts: Vec::new(), files: Vec::new() })?.fast_plan, FastPlan::GlobalLiteralChain));
assert!(matches!(parse_prog("s/NEEDLE/X/g", &CliConfig { sep: LineSep::Nul, quiet: false, dialect: RegexDialect::Bre, in_place: None, mode: RunMode::Combined, buffering: Buffering::Buffered, posix: false, line_wrap: 70, scripts: Vec::new(), files: Vec::new() })?.fast_plan, FastPlan::GlobalLiteralChain));
let pad = rt::text::repeat("a", 200_000);
let total = rt::text(&[&pad, &pad, &pad, &"NEEDLE\ntailNEEDLE"]);
let vm_out = {
let _layer_224 = rt::sys::stdio::Null::provide();

run_vm_str("s/NEEDLE/X/g", &total, &CliConfig { quiet: false, dialect: RegexDialect::Bre, in_place: None, mode: RunMode::Combined, sep: LineSep::Newline, buffering: Buffering::Buffered, posix: false, line_wrap: 70, scripts: Vec::new(), files: Vec::new() })?
};
let l1 = run_lockstep(&[Str::lit("s/NEEDLE/X/g")], &[pad.clone(), pad.clone(), pad.clone(), Str::lit("NEEDLE\ntailNEEDLE")], "", WriteFault::None);
assert_eq!(l1.code, 0);
assert_eq!(&*l1.out_text, &*vm_out);
let l2 = run_lockstep(&[Str::lit("s/NEEDLE/X/g")], &[Str::lit("\nNEEDLE"), Str::lit("aaa"), Str::lit("\ntail"), Str::lit("NEEDLE\n"), Str::lit("end")], "", WriteFault::None);
assert_eq!(l2.code, 0);
assert_eq!(&*l2.out_text, "\nXaaa\ntailX\nend");
assert_eq!(l2.writes, 1);
let lz = run_lockstep(&[Str::lit("-z"), Str::lit("s/NEEDLE/X/g")], &[Str::lit("\x00NEEDLE"), Str::lit("a\na"), Str::lit("\x00tail"), Str::lit("NEEDLE\x00"), Str::lit("end")], "", WriteFault::None);
assert_eq!(lz.code, 0);
assert_eq!(&*lz.out_text, "\x00Xa\na\x00tailX\x00end");
assert_eq!(lz.writes, 1);
let no_nl = rt::text(&[&pad, &pad, &pad, &"NEEDLE"]);
let vm_no_nl = {
let _layer_225 = rt::sys::stdio::Null::provide();

run_vm_str("s/NEEDLE/X/g", &no_nl, &CliConfig { quiet: false, dialect: RegexDialect::Bre, in_place: None, mode: RunMode::Combined, sep: LineSep::Newline, buffering: Buffering::Buffered, posix: false, line_wrap: 70, scripts: Vec::new(), files: Vec::new() })?
};
let l3 = run_lockstep(&[Str::lit("s/NEEDLE/X/g")], &[pad.clone(), pad.clone(), pad, Str::lit("NEEDLE")], "", WriteFault::None);
assert_eq!(l3.code, 0);
assert_eq!(&*l3.out_text, &*vm_no_nl);
Ok(())
}
});
}

#[test]
fn outwriter_writefiletable_and_systemsedhost_enforce_flush_close_and_id_bounds() {
rt::testing::check(|| {
{
let _layer_230 = rt::sys::MemFs::provide();
let _layer_231 = rt::sys::env::Test::provide();
let _layer_232 = rt::sys::stdio::Null::provide();
let _layer_233 = NullSedHost::provide();

let mut table = WriteFileTable::open_all(&[], Buffering::Buffered)?;
{
let bad_code = match 'try_229: {
match table.write_line(WriteFileId { raw: u32::MAX }, b"x", Some(b'\n')) { Ok(v) => v, Err(e) => break 'try_229 Err(e) };
Ok(0u8)
} { Ok(v) => v, Err(SedError { code, msg }) => if code == 2 && msg.contains("write file index out of range") {
2
} else {
0
}, };
assert_eq!(bad_code, 2);
let out_w = OutWriter::stdout(Buffering::Buffered);
assert!(out_w.is_stdout());
out_w.close_quiet();
}
table.close_quiet();
}
{
let _layer_235 = rt::sys::MemFs::provide();
let _layer_236 = rt::sys::stdio::Capture::provide();

{
let _layer_234 = SystemSedHost::provide();

sed_host::write_err(b"")?;
sed_host::write_err(b"err-line\n")?;
}
assert_eq!(&*rt::sys::stdio::Capture::stderr_text()?, "err-line\n");
}
{
let _layer_241 = rt::sys::MemFs::provide();
let _layer_242 = rt::sys::stdio::Null::provide();

let fd = rt::sys::fs::open("/buffered.txt", OpenHow::Truncate)?;
let mut writer = OutWriter::for_fd(fd, Buffering::Buffered);
let ok = match 'try_237: {
Ok(matches!(match writer.write_bytes(b"hello\n") { Ok(v) => v, Err(e) => break 'try_237 Err(e) }, WriteStatus::Ok))
} { Ok(v) => v, Err(SedError { .. }) => false, };
assert!(ok);
writer.close()?;
assert_eq!(&*rt::sys::fs::read_text("/buffered.txt")?, "hello\n");
rt::sys::write_text("/ro.txt", "")?;
let ro_fd = rt::sys::fs::open("/ro.txt", OpenHow::Read)?;
let ro_raw = rt::os::into_raw(ro_fd);
let mut w1 = OutWriter::for_fd(rt::os::from_raw(ro_raw), Buffering::Buffered);
let s1 = match 'try_238: {
Ok(matches!(match w1.write_bytes(b"hi\n") { Ok(v) => v, Err(e) => break 'try_238 Err(e) }, WriteStatus::Ok))
} { Ok(v) => v, Err(SedError { .. }) => false, };
let (c1, m1) = close_writer_result(w1);
let closed_after_err = match 'try_239: {
match rt::sys::fs::close(rt::os::from_raw(ro_raw)) { Ok(v) => v, Err(e) => break 'try_239 Err(e) };
Ok(false)
} { Ok(v) => v, Err(IoError { .. }) => true, };
assert!(s1);
assert_eq!(c1, 4);
assert_eq!(&*m1, "write error");
assert!(closed_after_err);
let mut w2 = OutWriter::for_fd(rt::os::from_raw(9999), Buffering::Buffered);
let s2 = match 'try_240: {
Ok(matches!(match w2.write_bytes(b"hi\n") { Ok(v) => v, Err(e) => break 'try_240 Err(e) }, WriteStatus::Ok))
} { Ok(v) => v, Err(SedError { .. }) => false, };
let (c2, m2) = close_writer_result(w2);
assert!(s2);
assert_eq!(c2, 4);
assert_eq!(&*m2, "write error");
let w3 = OutWriter::for_fd(rt::os::from_raw(9998), Buffering::Buffered);
let (c3, m3) = close_writer_result(w3);
assert_eq!(c3, 4);
assert_eq!(&*m3, "close error");
Ok(())
}
});
}

#[test]
fn in_place_editing_handles_backups_stdin_rejection_shared_w_and_quit_stopping() {
rt::testing::check(|| {
{
let _layer_243 = rt::sys::MemFs::provide();
let _layer_244 = rt::sys::env::Test::provide();

rt::sys::fs::make_dir_all("/work")?;
rt::sys::write_text("/work/a.txt", "hello\nworld\n")?;
rt::sys::write_text("/work/b.txt", "hello\nagain")?;
assert_exec_in_fs_ok(&[Str::lit("-i.bak"), Str::lit("1s/hello/HI/"), Str::lit("/work/a.txt"), Str::lit("/work/b.txt")], "", "")?;
assert_eq!(&*rt::sys::fs::read_text("/work/a.txt")?, "HI\nworld\n");
assert_eq!(&*rt::sys::fs::read_text("/work/a.txt.bak")?, "hello\nworld\n");
assert_eq!(&*rt::sys::fs::read_text("/work/b.txt")?, "HI\nagain");
assert_eq!(&*rt::sys::fs::read_text("/work/b.txt.bak")?, "hello\nagain");
assert!(!has_temp_files("/work")?);
assert_exec_in_fs_err(&[Str::lit("--in-place=*.orig"), Str::lit("s/HI/BYE/"), Str::lit("/work/nope.txt"), Str::lit("/work/a.txt")], "", 2, "", "can't read /work/nope.txt")?;
assert_eq!(&*rt::sys::fs::read_text("/work/a.txt")?, "BYE\nworld\n");
assert_eq!(&*rt::sys::fs::read_text("/work/a.txt.orig")?, "HI\nworld\n");
assert!(!has_temp_files("/work")?);
rt::sys::fs::make_dir_all("/stdin")?;
rt::sys::write_text("/stdin/a.txt", "aaa\n")?;
rt::sys::write_text("/stdin/b.txt", "bbb\n")?;
let (cs1, os1, es1) = exec_in_fs(&[Str::lit("-i"), Str::lit("s/a/b/"), Str::lit("/stdin/a.txt"), Str::lit("-")], "stdin\n")?;
assert_eq!(cs1, 2);
assert_eq!(&*os1, "");
assert!(es1.starts_with("hsed: "));
assert!(es1.contains("cannot use -i with standard input"));
assert_eq!(&*rt::sys::fs::read_text("/stdin/a.txt")?, "aaa\n");
assert!(!has_temp_files("/stdin")?);
assert_exec_in_fs_err(&[Str::lit("-i.bak"), Str::lit("s/a/b/"), Str::lit("/stdin/a.txt"), Str::lit("/stdin/b.txt"), Str::lit("-")], "", 2, "", "cannot use -i with standard input")?;
assert_eq!(&*rt::sys::fs::read_text("/stdin/a.txt")?, "aaa\n");
assert_eq!(&*rt::sys::fs::read_text("/stdin/b.txt")?, "bbb\n");
assert!(!rt::sys::fs::exists("/stdin/a.txt.bak")?);
assert!(!has_temp_files("/stdin")?);
assert_exec_in_fs_err(&[Str::lit("--in-place"), Str::lit("s/a/b/"), Str::lit("-"), Str::lit("/stdin/a.txt")], "", 2, "", "cannot use -i with standard input")?;
assert_eq!(&*rt::sys::fs::read_text("/stdin/a.txt")?, "aaa\n");
assert_exec_in_fs_err(&[Str::lit("-i"), Str::lit("s/a/b/"), Str::lit("--"), Str::lit("/stdin/a.txt"), Str::lit("-")], "", 2, "", "cannot use -i with standard input")?;
assert_eq!(&*rt::sys::fs::read_text("/stdin/a.txt")?, "aaa\n");
rt::sys::write_text("/i1.txt", "a1\na2\n")?;
rt::sys::write_text("/i2.txt", "b1\nb2\n")?;
assert_exec_in_fs_ok(&[Str::lit("-i"), Str::lit("-e"), Str::lit("s/1/X/"), Str::lit("-e"), Str::lit("w /wout.txt"), Str::lit("/i1.txt"), Str::lit("/i2.txt")], "", "")?;
assert_eq!(&*rt::sys::fs::read_text("/i1.txt")?, "aX\na2\n");
assert_eq!(&*rt::sys::fs::read_text("/i2.txt")?, "bX\nb2\n");
assert_eq!(&*rt::sys::fs::read_text("/wout.txt")?, "aX\na2\nbX\nb2\n");
rt::sys::write_text("/c1.txt", "a1")?;
rt::sys::write_text("/c2.txt", "b1")?;
assert_exec_in_fs_ok(&[Str::lit("-i"), Str::lit("-e"), Str::lit("w /wc.txt"), Str::lit("/c1.txt"), Str::lit("/c2.txt")], "", "")?;
assert_eq!(&*rt::sys::fs::read_text("/wc.txt")?, "a1\nb1");
let (cm, _, _) = exec_in_fs(&[Str::lit("-i"), Str::lit("-e"), Str::lit("w /wmissing.txt"), Str::lit("/no_such.txt")], "")?;
assert_eq!(cm, 2);
assert_eq!(&*rt::sys::fs::read_text("/wmissing.txt")?, "");
rt::sys::write_text("/q1.txt", "a1\na2\n")?;
rt::sys::write_text("/q2.txt", "b1\nb2\n")?;
assert_exec_in_fs_ok(&[Str::lit("-i.bak"), Str::lit("1q"), Str::lit("/q1.txt"), Str::lit("/q2.txt")], "", "")?;
assert_eq!(&*rt::sys::fs::read_text("/q1.txt")?, "a1\n");
assert_eq!(&*rt::sys::fs::read_text("/q1.txt.bak")?, "a1\na2\n");
assert_eq!(&*rt::sys::fs::read_text("/q2.txt")?, "b1\nb2\n");
assert!(!rt::sys::fs::exists("/q2.txt.bak")?);
assert_in_place_pair_code("1q 7", "/qq", "a1\na2\n", "b1\nb2\n", 7, "a1\n", "b1\nb2\n")?;
assert_in_place_pair_code("1Q 3", "/qs", "a1\na2\n", "b1\nb2\n", 3, "", "b1\nb2\n")?;
rt::sys::write_text("/qw1.txt", "a1\na2\n")?;
rt::sys::write_text("/qw2.txt", "b1\nb2\n")?;
assert_exec_in_fs_ok(&[Str::lit("-i"), Str::lit("-e"), Str::lit("w /wq.txt"), Str::lit("-e"), Str::lit("1q"), Str::lit("/qw1.txt"), Str::lit("/qw2.txt")], "", "")?;
assert_eq!(&*rt::sys::fs::read_text("/qw1.txt")?, "a1\n");
assert_eq!(&*rt::sys::fs::read_text("/qw2.txt")?, "b1\nb2\n");
assert_eq!(&*rt::sys::fs::read_text("/wq.txt")?, "a1\n");
rt::sys::write_text("/qm1.txt", "a1\na2\n")?;
rt::sys::write_text("/qm2.txt", "b1\nb2\n")?;
let (cqm, _, _) = exec_in_fs(&[Str::lit("-i"), Str::lit("1q 5"), Str::lit("/missing.txt"), Str::lit("/qm1.txt"), Str::lit("/qm2.txt")], "")?;
assert_eq!(cqm, 2);
assert_eq!(&*rt::sys::fs::read_text("/qm1.txt")?, "a1\n");
assert_eq!(&*rt::sys::fs::read_text("/qm2.txt")?, "b1\nb2\n");
rt::sys::write_text("/s1.txt", "a1\n")?;
rt::sys::write_text("/s2.txt", "b1\nb2\nb3\n")?;
rt::sys::write_text("/s3.txt", "c1\nc2\n")?;
assert_exec_in_fs_ok(&[Str::lit("-i"), Str::lit("2q"), Str::lit("/s1.txt"), Str::lit("/s2.txt"), Str::lit("/s3.txt")], "", "")?;
assert_eq!(&*rt::sys::fs::read_text("/s1.txt")?, "a1\n");
assert_eq!(&*rt::sys::fs::read_text("/s2.txt")?, "b1\nb2\n");
assert_eq!(&*rt::sys::fs::read_text("/s3.txt")?, "c1\nc2\n");
Ok(())
}
});
}

#[test]
fn multi_file_i_and_s_share_regex_state_across_files_while_isolating_per_file_vm_state() {
rt::testing::check(|| {
{
let _layer_245 = rt::sys::MemFs::provide();
let _layer_246 = rt::sys::env::Test::provide();

rt::sys::fs::make_dir_all("/re")?;
let warm = "/foo/{$!s//foo/;$s//\\1/;}";
rt::sys::write_text("/re/s1.txt", "foo\nbar\n")?;
rt::sys::write_text("/re/s2.txt", "foo\n")?;
assert_exec_in_fs_ok(&[Str::lit("-s"), rt::owned(&warm), Str::lit("/re/s1.txt"), Str::lit("/re/s2.txt")], "", "foo\nbar\n\n")?;
assert_in_place_pair(warm, "f", "foo\nbar\n", "foo\n", "foo\nbar\n", "\n")?;
rt::sys::write_text("/re/fp1.txt", "foo\nbar\n")?;
rt::sys::write_text("/re/fp2.txt", "foo\n")?;
assert_exec_in_fs_ok(&[Str::lit("--posix"), Str::lit("-i"), rt::owned(&warm), Str::lit("/re/fp1.txt"), Str::lit("/re/fp2.txt")], "", "")?;
assert_eq!(&*rt::sys::fs::read_text("/re/fp1.txt")?, "foo\nbar\n");
assert_eq!(&*rt::sys::fs::read_text("/re/fp2.txt")?, "\n");
rt::sys::write_text("/re/m1.txt", "foo\nbar\n")?;
rt::sys::write_text("/re/m_empty.txt", "")?;
rt::sys::write_text("/re/m2.txt", "foo\n")?;
assert_exec_in_fs_ok(&[Str::lit("-i"), rt::owned(&warm), Str::lit("/re/m1.txt"), Str::lit("/re/m_empty.txt"), Str::lit("/re/m2.txt")], "", "")?;
assert_eq!(&*rt::sys::fs::read_text("/re/m1.txt")?, "foo\nbar\n");
assert_eq!(&*rt::sys::fs::read_text("/re/m_empty.txt")?, "");
assert_eq!(&*rt::sys::fs::read_text("/re/m2.txt")?, "\n");
rt::sys::write_text("/re/only.txt", "foo\n")?;
assert_exec_in_fs_err(&[Str::lit("-i"), rt::owned(&warm), Str::lit("/re/only.txt")], "", 2, "", "invalid reference")?;
assert_eq!(&*rt::sys::fs::read_text("/re/only.txt")?, "foo\n");
rt::sys::write_text("/re/p1.txt", "foo\nfoo\n")?;
rt::sys::write_text("/re/p2.txt", "foo\n")?;
assert_exec_in_fs_ok(&[Str::lit("-s"), Str::lit("/foo/p;2s//x/;$s//\\1/"), Str::lit("/re/p1.txt"), Str::lit("/re/p2.txt")], "", "foo\nfoo\nfoo\nx\nfoo\n\n")?;
assert_exec_in_fs_ok(&[Str::lit("-i"), Str::lit("/foo/p;2s//x/;$s//\\1/"), Str::lit("/re/p1.txt"), Str::lit("/re/p2.txt")], "", "")?;
assert_eq!(&*rt::sys::fs::read_text("/re/p1.txt")?, "foo\nfoo\nfoo\nx\n");
assert_eq!(&*rt::sys::fs::read_text("/re/p2.txt")?, "foo\n\n");
let carry = "$!s/foo/X/;1{$s//Y/;}";
rt::sys::write_text("/re/l1.txt", "foo\nbar\n")?;
rt::sys::write_text("/re/l2.txt", "foo\n")?;
assert_exec_in_fs_ok(&[Str::lit("-s"), rt::owned(&carry), Str::lit("/re/l1.txt"), Str::lit("/re/l2.txt")], "", "X\nbar\nY\n")?;
assert_exec_in_fs_ok(&[Str::lit("-i"), rt::owned(&carry), Str::lit("/re/l1.txt"), Str::lit("/re/l2.txt")], "", "")?;
assert_eq!(&*rt::sys::fs::read_text("/re/l1.txt")?, "X\nbar\n");
assert_eq!(&*rt::sys::fs::read_text("/re/l2.txt")?, "Y\n");
rt::sys::write_text("/re/le1.txt", "")?;
rt::sys::write_text("/re/le2.txt", "foo\n")?;
assert_exec_in_fs_err(&[Str::lit("-i"), rt::owned(&carry), Str::lit("/re/le1.txt"), Str::lit("/re/le2.txt")], "", 2, "", "no previous regular expression")?;
assert_eq!(&*rt::sys::fs::read_text("/re/le2.txt")?, "foo\n");
assert_in_place_pair("$!s/\\(foo\\)/[\\1]/;1{$s//<\\1>/;}", "c", "foo1\nbar\n", "foo2\n", "[foo]1\nbar\n", "<foo>2\n")?;
assert_in_place_pair("$!s/foo/X/;1{$ {//s/o/O/g;};}", "a", "foo\nbar\n", "foo\n", "X\nbar\n", "fOO\n")?;
rt::sys::write_text("/re/g1.txt", "foo\nbar\n")?;
rt::sys::write_text("/re/g2.txt", "foo\n")?;
assert_exec_in_fs_err(&[Str::lit("-i"), rt::owned(&carry), Str::lit("/re/g1.txt"), Str::lit("/re/missing.txt"), Str::lit("/re/g2.txt")], "", 2, "", "can't read /re/missing.txt")?;
assert_eq!(&*rt::sys::fs::read_text("/re/g1.txt")?, "X\nbar\n");
assert_eq!(&*rt::sys::fs::read_text("/re/g2.txt")?, "Y\n");
rt::sys::write_text("/re/e1.txt", "foo\n")?;
rt::sys::write_text("/re/e2.txt", "bar\n")?;
assert_exec_in_fs_err(&[Str::lit("-i"), Str::lit("/bar/s//\\1/;s/foo/X/"), Str::lit("/re/e1.txt"), Str::lit("/re/e2.txt")], "", 2, "", "invalid reference")?;
assert_eq!(&*rt::sys::fs::read_text("/re/e1.txt")?, "X\n");
assert_eq!(&*rt::sys::fs::read_text("/re/e2.txt")?, "bar\n");
assert_in_place_pair("/H/h;/S/x", "h", "H\n", "S\n", "H\n", "\n")?;
assert_in_place_pair("=", "n", "a\nb\n", "c\nd\n", "1\na\n2\nb\n", "1\nc\n2\nd\n")?;
assert_in_place_pair("t hit;s/foo/X/;b;:hit s/.*/HIT/", "t", "foo\n", "bar\n", "X\n", "bar\n")?;
assert_in_place_pair("/start/,/end/s/.*/IN/", "r", "start\nmid\n", "next\nend\n", "IN\nIN\n", "next\nend\n")?;
assert_in_place_pair("1{s/foo/X/;q;};s//Y/", "q", "foo\nbar\n", "foo\n", "X\n", "foo\n")?;
assert!(!has_temp_files("/re")?);
Ok(())
}
});
}

#[test]
fn in_place_editing_aborts_cleanly_on_begin_close_commit_and_shared_w_errors() {
rt::testing::check(|| {
assert!(is_fast_script("1,2d")?);
assert!(!is_fast_script("x;d")?);
{
let _layer_255 = rt::sys::MemFs::provide();
let _layer_256 = rt::sys::env::Test::provide();
let _layer_257 = rt::sys::stdio::Null::provide();
let _layer_258 = NullSedHost::provide();

rt::sys::fs::make_dir_all("/work")?;
rt::sys::write_text("/work/seed.txt", "seed\n")?;
let InPlaceOpen { target: w_target, out: w_tmp } = InPlaceTarget::begin("/work/seed.txt", ".bak", Buffering::Buffered)?;
w_tmp.close()?;
let w_fd = rt::sys::fs::open(&w_target.tmp_path, OpenHow::Truncate)?;
let w_raw = rt::os::into_raw(w_fd);
let mut w_out = OutWriter::for_fd(rt::os::from_raw(w_raw), Buffering::Buffered);
let prep_ok = match 'try_247: {
let wrote = matches!(match w_out.write_bytes(b"updated\n") { Ok(v) => v, Err(e) => break 'try_247 Err(rt::OneOf2::B(e)) }, WriteStatus::Ok);
let flushed = matches!(match w_out.flush() { Ok(v) => v, Err(e) => break 'try_247 Err(rt::OneOf2::B(e)) }, WriteStatus::Ok);
match rt::sys::fs::close(rt::os::from_raw(w_raw)) { Ok(v) => v, Err(e) => break 'try_247 Err(rt::OneOf2::A(e)) };
Ok(wrote && flushed)
} { Ok(v) => v, Err(rt::OneOf2::B(SedError { .. })) => false, Err(rt::OneOf2::A(IoError { .. })) => false, };
let close_code = if prep_ok {
let (cc, _) = close_writer_result(w_out);
cc
} else {
w_out.close_quiet();
0
};
w_target.abort();
assert!(prep_ok);
assert_eq!(close_code, 4);
assert_eq!(&*rt::sys::fs::read_text("/work/seed.txt")?, "seed\n");
assert!(!has_temp_files("/work")?);
let mut close_idx: u64 = 0;
for &script in ["1,2d", "x;d"].iter() {
let path = rt::text(&[&"/work/in_", &close_idx, &".txt"]);
let bak = rt::text(&[&"/work/in_", &close_idx, &".txt.bak"]);
close_idx += 1;
rt::sys::write_text(&path, "a1\na2\n")?;
assert_eq!(edit_in_place_close_fail(script, &path, ".bak")?, 4);
assert_eq!(&*rt::sys::fs::read_text(&path)?, "a1\na2\n");
assert!(!rt::sys::fs::exists(&bak)?);
assert!(!has_temp_files("/work")?);
}
rt::sys::write_text("/work/orig.txt", "keep-original\n")?;
let InPlaceOpen { target: c_target, out: c_out } = InPlaceTarget::begin("/work/orig.txt", ".bak", Buffering::Buffered)?;
c_out.close()?;
rt::sys::fs::remove(&c_target.tmp_path)?;
let commit_code = match 'try_249: {
match c_target.commit() { Ok(v) => v, Err(e) => break 'try_249 Err(e) };
Ok(0u8)
} { Ok(v) => v, Err(SedError { code, .. }) => code, };
assert_eq!(commit_code, 4);
assert_eq!(&*rt::sys::fs::read_text("/work/orig.txt")?, "keep-original\n");
assert!(!rt::sys::fs::exists("/work/orig.txt.bak")?);
rt::sys::write_text("/work/file.txt", "a\n")?;
rt::sys::write_text("/work/ro.txt", "")?;
let cfg = CliConfig { mode: RunMode::Separate, in_place: Some(Str::lit(".bak")), quiet: false, dialect: RegexDialect::Bre, sep: LineSep::Newline, buffering: Buffering::Buffered, posix: false, line_wrap: 70, scripts: Vec::new(), files: Vec::new() };
let prog = parse_prog("s/a/b/\nw /work/ro.txt", &cfg)?;
let ro_fd = rt::sys::fs::open("/work/ro.txt", OpenHow::Read)?;
let mut fds: Vec<Fd> = Vec::new();
fds.push(ro_fd);
let mut wfiles = WriteFileTable { sinks: vec![WriteSink::File(0)], fds, bufs: vec![Bytes::new()], stdout_broken_pipe: false, unbuffered: false };
let end_250__ = 'defer_250: {
let mut shared = vm_shared_new(&prog);
let InPlaceOpen { target: s_target, out: s_out } = match InPlaceTarget::begin("/work/file.txt", ".bak", cfg.buffering) { Ok(v) => v, Err(e) => break 'defer_250 Err(e.into()) };
let fail_code = match 'try_251: {
let _ = match edit_in_place_target(&prog, &cfg, "/work/file.txt", &s_target, s_out, &mut wfiles, &mut shared) { Ok(v) => v, Err(e) => break 'try_251 Err(e) };
Ok(0u8)
} { Ok(v) => v, Err(SedError { code, .. }) => code, };
assert_eq!(fail_code, 4);
assert_eq!(&*(match rt::sys::fs::read_text("/work/file.txt") { Ok(v) => v, Err(e) => break 'defer_250 Err(e.into()) }), "a\n");
assert!(!(match rt::sys::fs::exists("/work/file.txt.bak") { Ok(v) => v, Err(e) => break 'defer_250 Err(e.into()) }));
assert!(!(match has_temp_files("/work") { Ok(v) => v, Err(e) => break 'defer_250 Err(e.into()) }));
match rt::sys::write_text("/work/first.txt", "a\n") { Ok(v) => v, Err(e) => break 'defer_250 Err(e.into()) };
match rt::sys::write_text("/work/second.txt", "b\nc\n") { Ok(v) => v, Err(e) => break 'defer_250 Err(e.into()) };
match assert_exec_in_fs_err(&[Str::lit("-i"), Str::lit("-e"), Str::lit("w /work/out.txt"), Str::lit("-e"), Str::lit("2s//x/"), Str::lit("/work/first.txt"), Str::lit("/work/second.txt")], "", 2, "", "no previous regular expression") { Ok(v) => v, Err(e) => break 'defer_250 Err(e.into()) };
assert_eq!(&*(match rt::sys::fs::read_text("/work/first.txt") { Ok(v) => v, Err(e) => break 'defer_250 Err(e.into()) }), "a\n");
assert_eq!(&*(match rt::sys::fs::read_text("/work/second.txt") { Ok(v) => v, Err(e) => break 'defer_250 Err(e.into()) }), "b\nc\n");
assert_eq!(&*(match rt::sys::fs::read_text("/work/out.txt") { Ok(v) => v, Err(e) => break 'defer_250 Err(e.into()) }), "a\nb\nc\n");
assert!(!(match has_temp_files("/work") { Ok(v) => v, Err(e) => break 'defer_250 Err(e.into()) }));
let err_cfg = CliConfig { quiet: false, dialect: RegexDialect::Bre, in_place: None, mode: RunMode::Combined, sep: LineSep::Newline, buffering: Buffering::Buffered, posix: false, line_wrap: 70, scripts: Vec::new(), files: Vec::new() };
let err_prog = match parse_prog("/b/s//\\1/\nw /work/wp.txt", &err_cfg) { Ok(v) => v, Err(e) => break 'defer_250 Err(e.into()) };
let mut err_wf = match WriteFileTable::open_all(&err_prog.write_files, Buffering::Buffered) { Ok(v) => v, Err(e) => break 'defer_250 Err(e.into()) };
let end_252__ = {
let mut err_out = out_writer_buffer();
let end_253__ = 'defer_253: {
let mut saved = vm_shared_new(&err_prog);
assert!(saved.wpend.len() >= 1);
saved.wpend[0] = true;
let got_err = match 'try_254: {
let _ = match run_vm_with(&err_prog, &err_cfg, &[Str::lit("/work/second.txt")], &mut err_out, &mut err_wf, &mut saved) { Ok(v) => v, Err(e) => break 'try_254 Err(e) };
Ok(false)
} { Ok(v) => v, Err(SedError { code, .. }) => code == 2, };
assert!(got_err);
assert_eq!(saved.wpend.len() as u64, 1);
assert!(saved.wpend[0]);
assert!(matches!(saved.last_regex, Some(_)));
assert_eq!(saved.regex_has_sub.len() as u64, 1);
match rt::sys::fs::make_dir_all("/begin/dir") { Ok(v) => v, Err(e) => break 'defer_253 Err(e.into()) };
match rt::sys::write_text("/begin/a.txt", "a1\n") { Ok(v) => v, Err(e) => break 'defer_253 Err(e.into()) };
match rt::sys::write_text("/begin/b.txt", "b1\n") { Ok(v) => v, Err(e) => break 'defer_253 Err(e.into()) };
let (cb1, ob1, eb1) = match exec_in_fs(&[Str::lit("-i"), Str::lit("s/1/X/"), Str::lit("/begin/a.txt"), Str::lit("/begin/dir"), Str::lit("/begin/b.txt")], "") { Ok(v) => v, Err(e) => break 'defer_253 Err(e.into()) };
assert_eq!(cb1, 4);
assert_eq!(&*ob1, "");
assert!(eb1.contains("couldn't edit /begin/dir"));
assert!(eb1.contains("cannot edit a directory"));
assert_eq!(&*(match rt::sys::fs::read_text("/begin/a.txt") { Ok(v) => v, Err(e) => break 'defer_253 Err(e.into()) }), "aX\n");
assert_eq!(&*(match rt::sys::fs::read_text("/begin/b.txt") { Ok(v) => v, Err(e) => break 'defer_253 Err(e.into()) }), "b1\n");
assert!(!(match has_temp_files("/begin") { Ok(v) => v, Err(e) => break 'defer_253 Err(e.into()) }));
match assert_exec_in_fs_err(&[Str::lit("-i"), Str::lit("s/1/X/"), Str::lit("/begin/b.txt/"), Str::lit("/begin/b.txt")], "", 4, "", "couldn't edit /begin/b.txt/") { Ok(v) => v, Err(e) => break 'defer_253 Err(e.into()) };
assert_eq!(&*(match rt::sys::fs::read_text("/begin/b.txt") { Ok(v) => v, Err(e) => break 'defer_253 Err(e.into()) }), "b1\n");
let (cb3, ob3, eb3) = match exec_in_fs(&[Str::lit("-i"), Str::lit("s/1/X/"), Str::lit("/begin/missing.txt"), Str::lit("/begin/dir"), Str::lit("/begin/b.txt")], "") { Ok(v) => v, Err(e) => break 'defer_253 Err(e.into()) };
assert_eq!(cb3, 4);
assert_eq!(&*ob3, "");
assert!(eb3.contains("can't read /begin/missing.txt"));
assert!(eb3.contains("couldn't edit /begin/dir"));
assert_eq!(&*(match rt::sys::fs::read_text("/begin/b.txt") { Ok(v) => v, Err(e) => break 'defer_253 Err(e.into()) }), "b1\n");
match rt::sys::write_text("/begin/c.txt", "c1\n") { Ok(v) => v, Err(e) => break 'defer_253 Err(e.into()) };
match assert_exec_in_fs_err(&[Str::lit("-i"), Str::lit("-e"), Str::lit("w /begin/w.txt"), Str::lit("-e"), Str::lit("s/1/X/"), Str::lit("/begin/c.txt"), Str::lit("/begin/dir"), Str::lit("/begin/b.txt")], "", 4, "", "couldn't edit /begin/dir") { Ok(v) => v, Err(e) => break 'defer_253 Err(e.into()) };
assert_eq!(&*(match rt::sys::fs::read_text("/begin/c.txt") { Ok(v) => v, Err(e) => break 'defer_253 Err(e.into()) }), "cX\n");
assert_eq!(&*(match rt::sys::fs::read_text("/begin/w.txt") { Ok(v) => v, Err(e) => break 'defer_253 Err(e.into()) }), "c1\n");
assert_eq!(&*(match rt::sys::fs::read_text("/begin/b.txt") { Ok(v) => v, Err(e) => break 'defer_253 Err(e.into()) }), "b1\n");
assert!(!(match has_temp_files("/begin") { Ok(v) => v, Err(e) => break 'defer_253 Err(e.into()) }));
match assert_exec_in_fs_err(&[Str::lit("-i"), Str::lit("s/1/X/"), Str::lit("/begin/missing.txt"), Str::lit("/begin/b.txt")], "", 2, "", "can't read /begin/missing.txt") { Ok(v) => v, Err(e) => break 'defer_253 Err(e.into()) };
assert_eq!(&*(match rt::sys::fs::read_text("/begin/b.txt") { Ok(v) => v, Err(e) => break 'defer_253 Err(e.into()) }), "bX\n");
Ok(())
};
err_out.close_quiet();
end_253__
};
err_wf.close_quiet();
end_252__
};
wfiles.close_quiet();
end_250__
}
});
}

#[test]
fn in_place_mode_forwarding_and_host_chmod_temp_preserve_zero_and_masked_permission_bits() {
rt::testing::check(|| {
{
let _layer_261 = rt::sys::MemFs::provide();

let path = "/mode_in.txt";
rt::sys::write_text(path, "hello\n")?;
assert_mode_forward(path, S_IFREG, Some(0))?;
assert_mode_forward(path, S_IFREG | MODE_0640 as u16, Some(MODE_0640))?;
assert_mode_forward(path, 0, None)?;
{
let _layer_260 = rt::sys::stdio::Capture::provide();

{
let _layer_259 = SystemSedHost::provide();

let fd = rt::sys::fs::open(path, OpenHow::Read)?;
let _fd_guard = Scoped::new(fd, rt::sys::fs::close_quiet);
sed_host::chmod_temp(fd, 0);
}
}
}
{
let _layer_264 = rt::sys::SystemFs::provide();
let _layer_265 = rt::sys::SystemEnv::provide();
let _layer_266 = rt::sys::stdio::Capture::provide();

let td = rt::TempDir::with_prefix("bsed-chmod0")?;
let end_262__ = 'defer_262: {
let path = rt::path::join(&td.path(), "tmp.txt");
let fd = match rt::sys::fs::open_mode_os(&rt::OsPath::from_str(&path), OpenHow::CreateNew, MODE_0600) { Ok(v) => v, Err(e) => break 'defer_262 Err(e.into()) };
let _fd_guard = Scoped::new(fd, rt::sys::fs::close_quiet);
{
let _layer_263 = SystemSedHost::provide();

assert!(((match rt::sys::fs::stat_follow_os(&rt::OsPath::from_str(&path)) { Ok(v) => v, Err(e) => break 'defer_262 Err(e.into()) }).mode & PERM_BITS) != 0);
sed_host::chmod_temp(fd, 0);
assert_eq!(((match rt::sys::fs::stat_follow_os(&rt::OsPath::from_str(&path)) { Ok(v) => v, Err(e) => break 'defer_262 Err(e.into()) }).mode & PERM_BITS), 0);
sed_host::chmod_temp(fd, MODE_0640);
assert_eq!(((match rt::sys::fs::stat_follow_os(&rt::OsPath::from_str(&path)) { Ok(v) => v, Err(e) => break 'defer_262 Err(e.into()) }).mode & PERM_BITS), MODE_0640 as u16);
Ok(())
}
};
td.close_quiet();
end_262__
}
});
}

#[test]
fn in_place_editing_preserves_originals_on_host_write_failures_and_commits_clean_writes() {
rt::testing::check(|| {
assert!(is_fast_script("s/a/b/g")?);
assert!(!is_fast_script("G")?);
let texts: Vec<Str> = vec![Str::lit("a1\na2\n"), make_big_text()];
{
let _layer_272 = rt::sys::SystemFs::provide();
let _layer_273 = rt::sys::SystemEnv::provide();
let _layer_274 = rt::sys::SystemStdio::provide();
let _layer_275 = rt::sys::SystemProcess::provide();

let td = rt::TempDir::with_prefix("bsed-write")?;
let end_267__ = 'defer_267: {
let dir = td.path();
let ro = rt::path::join(&dir, "read-only.txt");
match rt::sys::write_text(&ro, "") { Ok(v) => v, Err(e) => break 'defer_267 Err(e.into()) };
let mut fail_idx: u64 = 0;
for &script in ["s/a/b/g", "G"].iter() {
for text in (&texts).iter() {
let path = rt::path::join(&dir, &rt::text(&[&"fail_", &fail_idx, &".txt"]));
fail_idx += 1;
match rt::sys::write_text(&path, text) { Ok(v) => v, Err(e) => break 'defer_267 Err(e.into()) };
assert_eq!(match edit_in_place_code(script, &path, &InPlaceSink::ReadOnly(ro.clone())) { Ok(v) => v, Err(e) => break 'defer_267 Err(e.into()) }, 4);
assert_eq!(&*(match rt::sys::fs::read_text(&path) { Ok(v) => v, Err(e) => break 'defer_267 Err(e.into()) }), AsRef::<str>::as_ref(&text));
assert!(!(match has_temp_files(&dir) { Ok(v) => v, Err(e) => break 'defer_267 Err(e.into()) }));
}
}
let mut ok_idx: u64 = 0;
for &script in ["s/a/b/g", "G"].iter() {
for text in (&texts).iter() {
let path = rt::path::join(&dir, &rt::text(&[&"ok_", &ok_idx, &".txt"]));
ok_idx += 1;
match rt::sys::write_text(&path, text) { Ok(v) => v, Err(e) => break 'defer_267 Err(e.into()) };
assert_eq!(match edit_in_place_code(script, &path, &InPlaceSink::Temp) { Ok(v) => v, Err(e) => break 'defer_267 Err(e.into()) }, 0);
assert_eq!(&*(match rt::sys::fs::read_text(&path) { Ok(v) => v, Err(e) => break 'defer_267 Err(e.into()) }), &*(match run_vm_str(script, text, &CliConfig { quiet: false, dialect: RegexDialect::Bre, in_place: None, mode: RunMode::Combined, sep: LineSep::Newline, buffering: Buffering::Buffered, posix: false, line_wrap: 70, scripts: Vec::new(), files: Vec::new() }) { Ok(v) => v, Err(e) => break 'defer_267 Err(e.into()) }));
assert!(!(match has_temp_files(&dir) { Ok(v) => v, Err(e) => break 'defer_267 Err(e.into()) }));
}
}
Ok(())
};
td.close_quiet();
end_267__
}
});
}

#[test]
fn in_place_editing_respects_host_permissions_symlinks_read_only_dirs_and_quit_codes() {
rt::testing::check(|| {
{
let _layer_285 = rt::sys::SystemFs::provide();
let _layer_286 = rt::sys::SystemEnv::provide();
let _layer_287 = rt::sys::SystemStdio::provide();
let _layer_288 = rt::sys::SystemProcess::provide();

let td_q = rt::TempDir::with_prefix("bsed-q3")?;
let end_276__ = 'defer_276: {
let q_path = rt::path::join(&td_q.path(), "lines.txt");
match rt::sys::write_text(&q_path, "hello\nworld\n") { Ok(v) => v, Err(e) => break 'defer_276 Err(e.into()) };
assert_eq!(exec_raw_words(&raw_words(&[Str::lit("-i"), Str::lit("q 3"), q_path.clone()])), 3);
assert_eq!(&*(match rt::sys::fs::read_text(&q_path) { Ok(v) => v, Err(e) => break 'defer_276 Err(e.into()) }), "hello\n");
assert!(!(match has_temp_files(&td_q.path()) { Ok(v) => v, Err(e) => break 'defer_276 Err(e.into()) }));
let td_ur = match rt::TempDir::with_prefix("bsed-unreadable") { Ok(v) => v, Err(e) => break 'defer_276 Err(e.into()) };
let end_277__ = 'defer_277: {
let secret = rt::path::join(&td_ur.path(), "secret.txt");
match rt::sys::write_text(&secret, "keep-me\n") { Ok(v) => v, Err(e) => break 'defer_277 Err(e.into()) };
assert!(run_tool("chmod", &[Str::lit("000"), secret.clone()]));
let end_278__ = 'defer_278: {
let can_open = match 'try_279: {
let fd = match rt::os::open(&secret, rt::os::O_RDONLY, 0) { Ok(v) => v, Err(e) => break 'try_279 Err(e) };
rt::os::close_quiet(fd);
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };
if !can_open {
assert!(exec_raw_words(&raw_words(&[Str::lit("-i"), Str::lit("s/keep/gone/"), secret.clone()])) != 0);
assert!(!(match has_temp_files(&td_ur.path()) { Ok(v) => v, Err(e) => break 'defer_278 Err(e.into()) }));
assert!(run_tool("chmod", &[Str::lit("600"), secret.clone()]));
assert_eq!(&*(match rt::sys::fs::read_text(&secret) { Ok(v) => v, Err(e) => break 'defer_278 Err(e.into()) }), "keep-me\n");
}
let td_dl = match rt::TempDir::with_prefix("bsed-dangling") { Ok(v) => v, Err(e) => break 'defer_278 Err(e.into()) };
let end_280__ = 'defer_280: {
let dl = rt::path::join(&td_dl.path(), "dangling");
assert!(run_tool("/bin/ln", &[Str::lit("-s"), Str::lit("/nonexistent/bsed-target"), dl.clone()]));
assert!(exec_raw_words(&raw_words(&[Str::lit("-i"), Str::lit("s/x/y/"), dl.clone()])) != 0);
assert_eq!((rt::sys::stat_mode(match rt::os::lstat(&dl) { Ok(v) => v, Err(e) => break 'defer_280 Err(e.into()) }) & S_IFMT), S_IFLNK);
assert!(!(match has_temp_files(&td_dl.path()) { Ok(v) => v, Err(e) => break 'defer_280 Err(e.into()) }));
let sub = rt::path::join(&td_dl.path(), "subdir");
match rt::sys::fs::create_dir(&sub) { Ok(v) => v, Err(e) => break 'defer_280 Err(e.into()) };
assert!(exec_raw_words(&raw_words(&[Str::lit("-i"), Str::lit("s/x/y/"), sub.clone()])) != 0);
assert_eq!((rt::sys::stat_mode(match rt::os::lstat(&sub) { Ok(v) => v, Err(e) => break 'defer_280 Err(e.into()) }) & S_IFMT), S_IFDIR);
assert!(!(match has_temp_files(&td_dl.path()) { Ok(v) => v, Err(e) => break 'defer_280 Err(e.into()) }));
let td_sl = match rt::TempDir::with_prefix("bsed-symmode") { Ok(v) => v, Err(e) => break 'defer_280 Err(e.into()) };
let end_281__ = 'defer_281: {
let tgt = rt::path::join(&td_sl.path(), "target.txt");
let sl = rt::path::join(&td_sl.path(), "link.txt");
match rt::sys::write_text(&tgt, "x\n") { Ok(v) => v, Err(e) => break 'defer_281 Err(e.into()) };
assert!(run_tool("chmod", &[Str::lit("600"), tgt.clone()]));
assert!(run_tool("/bin/ln", &[Str::lit("-s"), tgt.clone(), sl.clone()]));
assert_eq!(exec_raw_words(&raw_words(&[Str::lit("-i"), Str::lit("s/x/y/"), sl.clone()])), 0);
let st_sl = match rt::os::lstat(&sl) { Ok(v) => v, Err(e) => break 'defer_281 Err(e.into()) };
assert_eq!((rt::sys::stat_mode(st_sl) & S_IFMT), S_IFREG);
assert_eq!((rt::sys::stat_mode(st_sl) & PERM_BITS), MODE_0600 as u16);
assert_eq!(&*(match rt::sys::fs::read_text(&sl) { Ok(v) => v, Err(e) => break 'defer_281 Err(e.into()) }), "y\n");
assert_eq!(&*(match rt::sys::fs::read_text(&tgt) { Ok(v) => v, Err(e) => break 'defer_281 Err(e.into()) }), "x\n");
let td_ro = match rt::TempDir::with_prefix("bsed-rodir") { Ok(v) => v, Err(e) => break 'defer_281 Err(e.into()) };
let end_282__ = 'defer_282: {
let ro_dir = rt::path::join(&td_ro.path(), "ro");
match rt::sys::fs::create_dir(&ro_dir) { Ok(v) => v, Err(e) => break 'defer_282 Err(e.into()) };
let ro_file = rt::path::join(&ro_dir, "f.txt");
let rw_file = rt::path::join(&td_ro.path(), "rw.txt");
match rt::sys::write_text(&ro_file, "r1\n") { Ok(v) => v, Err(e) => break 'defer_282 Err(e.into()) };
match rt::sys::write_text(&rw_file, "w1\n") { Ok(v) => v, Err(e) => break 'defer_282 Err(e.into()) };
assert!(run_tool("chmod", &[Str::lit("555"), ro_dir.clone()]));
let end_283__ = 'defer_283: {
let probe = rt::path::join(&ro_dir, "probe.tmp");
let can_create = match 'try_284: {
let fd = match rt::sys::fs::open_mode_os(&rt::OsPath::from_str(&probe), OpenHow::CreateNew, MODE_0600) { Ok(v) => v, Err(e) => break 'try_284 Err(e) };
rt::sys::fs::close_quiet(fd);
let _ = rt::sys::fs::remove(&probe);
Ok(true)
} { Ok(v) => v, Err(IoError { .. }) => false, };
if !can_create {
assert_eq!(exec_raw_words(&raw_words(&[Str::lit("-i"), Str::lit("s/1/X/"), ro_file.clone(), rw_file.clone()])), 4);
assert_eq!(&*(match rt::sys::fs::read_text(&ro_file) { Ok(v) => v, Err(e) => break 'defer_283 Err(e.into()) }), "r1\n");
assert_eq!(&*(match rt::sys::fs::read_text(&rw_file) { Ok(v) => v, Err(e) => break 'defer_283 Err(e.into()) }), "w1\n");
assert!(!(match has_temp_files(&ro_dir) { Ok(v) => v, Err(e) => break 'defer_283 Err(e.into()) }));
assert!(!(match has_temp_files(&td_ro.path()) { Ok(v) => v, Err(e) => break 'defer_283 Err(e.into()) }));
};
Ok(())
};
let _ = run_tool("chmod", &[Str::lit("755"), ro_dir.clone()]);
end_283__
};
td_ro.close_quiet();
end_282__
};
td_sl.close_quiet();
end_281__
};
td_dl.close_quiet();
end_280__
};
let _ = run_tool("chmod", &[Str::lit("600"), secret.clone()]);
end_278__
};
td_ur.close_quiet();
end_277__
};
td_q.close_quiet();
end_276__
}
});
}

#[test]
fn in_place_editing_syncs_temp_file_before_rename_and_survives_power_loss_cuts() {
rt::testing::check(|| {
assert!(is_fast_script("s/old/new/")?);
assert!(!is_fast_script("G")?);
let cases: Vec<(Str, Str, Str, Str, Option<Str>)> = vec![(Str::lit("-i"), Str::lit("s/old/new/"), Str::lit("old\n"), Str::lit("new\n"), None), (Str::lit("-i"), Str::lit("G"), Str::lit("a1\na2\n"), Str::lit("a1\n\na2\n\n"), None), (Str::lit("-i.bak"), Str::lit("s/old/new/"), Str::lit("old\n"), Str::lit("new\n"), Some(Str::lit("/work/n.txt.bak"))), (Str::lit("-i/bak*"), Str::lit("s/old/new/"), Str::lit("old\n"), Str::lit("new\n"), Some(Str::lit("/bak/work/n.txt")))];
for (flag, script, before, after, bak) in cases.iter() {
let sweep = {
let _layer_290 = rt::sim::SimDisk::provide();
let _layer_291 = rt::sys::SimFs::provide();
let _layer_292 = CutTarget::provide(flag.clone(), script.clone(), before.clone(), after.clone(), bak.clone());

rt::sim::sim_fs_cut_sweep()?
};
assert!(sweep.baseline());
assert!(sweep.passed());
assert!(sweep.edges() >= 3);
let (bad_at, bad_before) = sweep.first_bad();
assert_eq!(bad_at, 0);
assert!(!bad_before);
}
let big = make_big_text();
assert!(big.len() as u64 > IO_BUF_CAP);
let want_big = {
let _layer_293 = rt::sys::MemFs::provide();
let _layer_294 = rt::sys::stdio::Null::provide();

run_vm_str("s/a/b/g", &big, &CliConfig { quiet: false, dialect: RegexDialect::Bre, in_place: None, mode: RunMode::Combined, sep: LineSep::Newline, buffering: Buffering::Buffered, posix: false, line_wrap: 70, scripts: Vec::new(), files: Vec::new() })?
};
for seed in 0u64..8 {
{
let _layer_296 = rt::sim::SimDisk::provide();
let _layer_297 = rt::sys::SimFs::provide();
let _layer_298 = rt::sys::env::Test::provide();

rt::sys::fs::make_dir_all("/work")?;
rt::sys::fs::write("/work/big.txt", &big.as_bytes().to_vec())?;
assert_exec_in_fs_ok(&[Str::lit("-i"), Str::lit("s/a/b/g"), Str::lit("/work/big.txt")], "", "")?;
rt::sim::disk::crash(seed);
assert_eq!(&*rt::sys::fs::read_text("/work/big.txt")?, &*want_big);
assert!(!has_temp_files("/work")?);
}
}
Ok(())
});
}

#[test]
fn in_place_editing_orders_sync_before_close_and_rename_and_handles_sync_faults() {
rt::testing::check(|| {
{
let _layer_309 = rt::sys::MemFs::provide();
let _layer_310 = rt::sys::env::Test::provide();

rt::sys::fs::make_dir_all("/work")?;
rt::sys::fs::make_dir_all("/bak/work")?;
let want_written = ["write", "sync:stable", "close", "rename", "sync_dir:/work"];
let want_empty = ["sync:stable", "close", "rename", "sync_dir:/work"];
for (script, input, want) in [(Str::lit("s/old/new/"), Str::lit("old\n"), Str::lit("new\n")), (Str::lit("G"), Str::lit("a1\na2\n"), Str::lit("a1\n\na2\n\n")), (Str::lit("d"), Str::lit("drop\n"), Str::new())].iter() {
rt::sys::write_text("/work/ok.txt", input)?;
let (code, err, got) = run_sync_probe(&SyncProbeFault::None, &[Str::lit("-i"), rt::owned(&script), Str::lit("/work/ok.txt")])?;
assert_eq!(code, 0);
assert_eq!(&*err, "");
if want.is_empty() {
assert_str_slice_eq(&got, &want_empty.map(Str::from));
} else {
assert_str_slice_eq(&got, &want_written.map(Str::from));
}
assert_eq!(&*rt::sys::fs::read_text("/work/ok.txt")?, AsRef::<str>::as_ref(&want));
assert!(!has_temp_files("/work")?);
}
// Direct `pub` InPlaceTarget lifecycle syncs on `OutWriter.close` too.
rt::sys::write_text("/work/direct.txt", "old\n")?;
let direct_log = new_sync_log();
let mut direct_log_scope = Scoped::new(direct_log, drop);
let direct_log = &mut *direct_log_scope;
{
let _layer_301 = SyncProbeFs::provide(direct_log.clone(), SyncProbeFault::None);
let _layer_302 = rt::sys::stdio::Null::provide();
let _layer_303 = NullSedHost::provide();

let opened = InPlaceTarget::begin("/work/direct.txt", "", Buffering::Buffered)?;
let InPlaceOpen { target, mut out } = opened;
let wrote = match 'try_300: {
Ok(match match out.write_bytes(b"new\n") { Ok(v) => v, Err(e) => break 'try_300 Err(e) } {
WriteStatus::Ok => true,
WriteStatus::BrokenPipe => false,
})
} { Ok(v) => v, Err(SedError { .. }) => false, };
out.close()?;
assert!(wrote);
target.commit()?;
}
assert_str_slice_eq(&take_sync_events(direct_log), &want_written.map(Str::from));
assert_eq!(&*rt::sys::fs::read_text("/work/direct.txt")?, "new\n");
// Flush failure on a synced writer skips `Fs.sync` and still closes the descriptor.
let flush_log = new_sync_log();
let mut flush_log_scope = Scoped::new(flush_log, drop);
let flush_log = &mut *flush_log_scope;
{
let _layer_305 = SyncProbeFs::provide(flush_log.clone(), SyncProbeFault::Write);
let _layer_306 = rt::sys::stdio::Null::provide();
let _layer_307 = NullSedHost::provide();

let opened = InPlaceTarget::begin("/work/direct.txt", "", Buffering::Buffered)?;
let InPlaceOpen { target, mut out } = opened;
let wrote = match 'try_304: {
Ok(match match out.write_bytes(b"hi\n") { Ok(v) => v, Err(e) => break 'try_304 Err(e) } {
WriteStatus::Ok => true,
WriteStatus::BrokenPipe => false,
})
} { Ok(v) => v, Err(SedError { .. }) => false, };
let (fc, fm) = close_writer_result(out);
target.abort();
assert!(wrote);
assert_eq!(fc, 4);
assert_eq!(&*fm, "write error");
}
assert_str_slice_eq(&take_sync_events(flush_log), &[Str::lit("write"), Str::lit("close")]);
// Bare relative filename syncs the working directory (`""` maps to `.`).
rt::sys::write_text("rel.txt", "old\n")?;
let (rc, re, r_ev) = run_sync_probe(&SyncProbeFault::None, &[Str::lit("-i"), Str::lit("s/old/new/"), Str::lit("rel.txt")])?;
assert_eq!(rc, 0);
assert_eq!(&*re, "");
let want_rel = ["write", "sync:stable", "close", "rename", "sync_dir:"];
assert_str_slice_eq(&r_ev, &want_rel.map(Str::from));
assert_eq!(&*rt::sys::fs::read_text("rel.txt")?, "new\n");
for &script in ["s/old/new/", "G"].iter() {
rt::sys::write_text("/work/sf.txt", "old\n")?;
let (sc, se, s_ev) = run_sync_probe(&SyncProbeFault::Sync, &[Str::lit("-i.bak"), rt::owned(&script), Str::lit("/work/sf.txt")])?;
assert_eq!(sc, 4);
assert!(se.contains("sync error"));
assert_str_slice_eq(&s_ev, &[Str::lit("write"), Str::lit("sync:stable"), Str::lit("close")]);
assert_eq!(&*rt::sys::fs::read_text("/work/sf.txt")?, "old\n");
assert!(!rt::sys::fs::exists("/work/sf.txt.bak")?);
assert!(!has_temp_files("/work")?);
rt::sys::write_text("/work/cf.txt", "old\n")?;
let (cc, ce, c_ev) = run_sync_probe(&SyncProbeFault::Close, &[Str::lit("-i.bak"), rt::owned(&script), Str::lit("/work/cf.txt")])?;
assert_eq!(cc, 4);
assert!(ce.contains("close error"));
assert_str_slice_eq(&c_ev, &[Str::lit("write"), Str::lit("sync:stable"), Str::lit("close")]);
assert_eq!(&*rt::sys::fs::read_text("/work/cf.txt")?, "old\n");
assert!(!rt::sys::fs::exists("/work/cf.txt.bak")?);
assert!(!has_temp_files("/work")?);
}
rt::sys::write_text("/work/df.txt", "old\n")?;
let (dc, de, _) = run_sync_probe(&SyncProbeFault::SyncDir(Str::lit("/work")), &[Str::lit("-i"), Str::lit("s/old/new/"), Str::lit("/work/df.txt")])?;
assert_eq!(dc, 4);
assert!(de.contains("cannot sync directory"));
assert_eq!(&*rt::sys::fs::read_text("/work/df.txt")?, "new\n");
assert!(!has_temp_files("/work")?);
rt::sys::write_text("/work/sb.txt", "old\n")?;
let (bc, be, b_ev) = run_sync_probe(&SyncProbeFault::None, &[Str::lit("-i.bak"), Str::lit("s/old/new/"), Str::lit("/work/sb.txt")])?;
assert_eq!(bc, 0);
assert_eq!(&*be, "");
let want_sb = ["write", "sync:stable", "close", "rename", "rename", "sync_dir:/work"];
assert_str_slice_eq(&b_ev, &want_sb.map(Str::from));
// Cross-dir backup syncs backup_dir between renames; failing it restores the original.
rt::sys::write_text("/work/xb.txt", "old\n")?;
let (xbc, xbe, xb_ev) = run_sync_probe(&SyncProbeFault::SyncDir(Str::lit("/bak/work")), &[Str::lit("-i/bak*"), Str::lit("s/old/new/"), Str::lit("/work/xb.txt")])?;
assert_eq!(xbc, 4);
assert!(xbe.contains("cannot sync directory"));
let want_xb_bak_fail = ["write", "sync:stable", "close", "rename", "sync_dir:/bak/work", "rename", "sync_dir:/work", "sync_dir:/bak/work"];
assert_str_slice_eq(&xb_ev, &want_xb_bak_fail.map(Str::from));
assert_eq!(&*rt::sys::fs::read_text("/work/xb.txt")?, "old\n");
assert!(!rt::sys::fs::exists("/bak/work/xb.txt")?);
assert!(!has_temp_files("/work")?);
// Failing orig_dir sync after replacement leaves both published file and backup intact.
rt::sys::write_text("/work/xb.txt", "old\n")?;
let (xoc, xoe, xo_ev) = run_sync_probe(&SyncProbeFault::SyncDir(Str::lit("/work")), &[Str::lit("-i/bak*"), Str::lit("s/old/new/"), Str::lit("/work/xb.txt")])?;
assert_eq!(xoc, 4);
assert!(xoe.contains("cannot sync directory"));
let want_xb_orig_fail = ["write", "sync:stable", "close", "rename", "sync_dir:/bak/work", "rename", "sync_dir:/work"];
assert_str_slice_eq(&xo_ev, &want_xb_orig_fail.map(Str::from));
assert_eq!(&*rt::sys::fs::read_text("/work/xb.txt")?, "new\n");
assert_eq!(&*rt::sys::fs::read_text("/bak/work/xb.txt")?, "old\n");
assert!(!has_temp_files("/work")?);
assert!(!has_temp_files("/bak/work")?);
// Second-rename failure restores original, removes temp, and syncs orig_dir first.
rt::sys::write_text("/work/rr.txt", "old\n")?;
let (rrc, rre, rr_ev) = run_sync_probe(&SyncProbeFault::RenameAt(2), &[Str::lit("-i/bak*"), Str::lit("s/old/new/"), Str::lit("/work/rr.txt")])?;
assert_eq!(rrc, 4);
assert!(rre.contains("cannot rename file"));
let want_rr = ["write", "sync:stable", "close", "rename", "sync_dir:/bak/work", "rename", "rename", "sync_dir:/work", "sync_dir:/bak/work"];
assert_str_slice_eq(&rr_ev, &want_rr.map(Str::from));
assert_eq!(&*rt::sys::fs::read_text("/work/rr.txt")?, "old\n");
assert!(!rt::sys::fs::exists("/bak/work/rr.txt")?);
assert!(!has_temp_files("/work")?);
// Failing both replacement and restore reports the backup path and leaves it intact.
rt::sys::write_text("/work/rf.txt", "old\n")?;
let (rfc, rfe, rf_ev) = run_sync_probe(&SyncProbeFault::RenameFrom(2), &[Str::lit("-i/bak*"), Str::lit("s/old/new/"), Str::lit("/work/rf.txt")])?;
assert_eq!(rfc, 4);
assert!(rfe.contains("cannot rename file"));
assert!(rfe.contains("failed to restore backup /bak/work/rf.txt"));
let want_rf = ["write", "sync:stable", "close", "rename", "sync_dir:/bak/work", "rename", "rename", "sync_dir:/bak/work"];
assert_str_slice_eq(&rf_ev, &want_rf.map(Str::from));
assert!(!rt::sys::fs::exists("/work/rf.txt")?);
assert_eq!(&*rt::sys::fs::read_text("/bak/work/rf.txt")?, "old\n");
assert!(!has_temp_files("/work")?);
}
{
let _layer_313 = rt::sys::SystemFs::provide();
let _layer_314 = rt::sys::SystemEnv::provide();
let _layer_315 = rt::sys::SystemStdio::provide();
let _layer_316 = rt::sys::SystemProcess::provide();

let td = rt::TempDir::with_prefix("bsed-ro444")?;
let end_311__ = 'defer_311: {
let path = rt::path::join(&td.path(), "ro.txt");
match rt::sys::write_text(&path, "old\n") { Ok(v) => v, Err(e) => break 'defer_311 Err(e.into()) };
assert!(run_tool("chmod", &[Str::lit("444"), path.clone()]));
let end_312__ = 'defer_312: {
assert_eq!(exec_raw_words(&raw_words(&[Str::lit("-i"), Str::lit("s/old/new/"), path.clone()])), 0);
assert_eq!(&*(match rt::sys::fs::read_text(&path) { Ok(v) => v, Err(e) => break 'defer_312 Err(e.into()) }), "new\n");
let mode = rt::sys::stat_mode(match rt::os::lstat(&path) { Ok(v) => v, Err(e) => break 'defer_312 Err(e.into()) }) & PERM_BITS;
assert_eq!(mode, 0o444);
assert!(!(match has_temp_files(&td.path()) { Ok(v) => v, Err(e) => break 'defer_312 Err(e.into()) }));
Ok(())
};
let _ = run_tool("chmod", &[Str::lit("600"), path.clone()]);
end_312__
};
td.close_quiet();
end_311__
}
});
}

// Seeded differential and invariant tests
#[test]
fn seeded_icase_literal_search_matches_scalar_ascii_lower_scan_across_arbitrary_bytes() {
fn run(seed: u64) -> TestResult {
let mut t = Tape::fresh(seed);
let mut hay = Bytes::with_capacity(200);
let mut needle = Bytes::with_capacity(48);
for _ in 0u64..48 {
fill_random_bytes(160, &mut hay, &mut t);
let nlen = if t.pick(8) == 0 {
0
} else if t.pick(4) == 0 && !hay.is_empty() {
let max_sub = (hay.len() as u64).min(24);
1 + t.pick(max_sub)
} else {
1 + t.pick(20)
};
if nlen > 0 && hay.len() as u64 >= nlen && t.pick(2) == 0 {
let start = t.pick(hay.len() as u64 - nlen + 1);
needle.resize(nlen as usize, 0xaa);
for k in 0..nlen {
let b = hay[(start + k) as usize];
let flipped = if t.pick(2) == 0 {
b.to_ascii_uppercase()
} else {
b.to_ascii_lowercase()
};
needle[k as usize] = flipped;
}
} else {
needle.resize(nlen as usize, 0xaa);
for k in 0..nlen {
needle[k as usize] = t.pick(256) as u8;
}
}
let from = t.pick(hay.len() as u64 + 8);
let hv = &hay[..];
let nv = &needle[..];
let want_opt = ref_find_icase(hv, from, nv);
let want_lit = match want_opt {
Some(pos) => pos,
None => hv.len() as u64 + 1,
};
let want_fast = match want_opt {
Some(pos) => pos,
None => hv.len() as u64,
};
assert_eq!(find_literal_icase(hv, from, nv), want_lit);
let ip = heme_regex::fast_icase_pair_new(nv);
assert_eq!(fast_icase_find_from(hv, from, nv, ip), want_fast);
}
Ok(())
}
rt::testing::check(|| (0..8).try_for_each(run));
}

#[test]
fn seeded_fast_count_lines_fast_effective_lut_and_fast_detect_shift_match_scalar_references() {
fn run(seed: u64) -> TestResult {
let mut t = Tape::fresh(seed);
let mut buf = Bytes::with_capacity(200);
let shapes: [LutShape; 3] = [LutShape::Identity, LutShape::Shift, LutShape::Random];
for _ in 0u64..40 {
let sep = if t.pick(2) == 0 {
b'\n'
} else {
0
};
fill_random_bytes(180, &mut buf, &mut t);
assert_eq!(fast_count_lines(&buf, sep), ref_count_lines(&buf, sep));
let mut lut: [u8; 256] = [0u8; 256];
for i in 0u64..256 {
lut[i as usize] = i as u8;
}
match shapes[t.pick(3) as usize] {
LutShape::Identity => { assert!(matches!(fast_detect_shift(lut), None)); },
LutShape::Shift => {
let a = t.pick(256);
let b = t.pick(256);
let lo = a.min(b);
let hi = a.max(b);
let delta = (1 + t.pick(255)) as u8;
for i in lo..=hi {
lut[i as usize] = (i as u8).wrapping_add(delta);
}
assert!(fast_detect_shift(lut) == (Some(FastShift { lo: lo as u8, hi: hi as u8, delta })));
},
LutShape::Random => {
let flips = 1 + t.pick(24);
for _ in 0..flips {
lut[t.pick(256) as usize] = t.pick(256) as u8;
}
assert!(fast_detect_shift(lut) == classify_shift_runs(lut));
},
}
let eff = fast_effective_lut(lut, sep);
for i in 0u64..256 {
let want = if i as u8 == sep {
sep
} else {
lut[i as usize]
};
assert_eq!(eff[i as usize], want);
}
let got_eff = fast_detect_shift(eff);
assert!(got_eff == classify_shift_runs(eff));
if let Some(s) = got_eff {
for i in 0u64..256 {
let b = i as u8;
let want = if b >= s.lo && b <= s.hi {
b.wrapping_add(s.delta)
} else {
b
};
assert_eq!(eff[i as usize], want);
}
}
}
Ok(())
}
rt::testing::check(|| (0..8).try_for_each(run));
}

#[test]
fn seeded_fast_paths_match_vm_byte_for_byte_across_generated_scripts_and_configs() {
fn run(seed: u64) -> TestResult {
let mut t = Tape::fresh(seed);
let mut input = Bytes::with_capacity(200);
let mut fast_out = Bytes::with_capacity(256);
let mut vm_out = Bytes::with_capacity(256);
let dialects: [RegexDialect; 2] = [RegexDialect::Bre, RegexDialect::Ere];
let seps: [LineSep; 2] = [LineSep::Newline, LineSep::Nul];
let y_srcs: [Str; 4] = [Str::lit("ab"), Str::lit("abc"), Str::lit("aA0"), Str::lit("abcdefghijklmnopqrstuvwxyz")];
let y_dsts: [Str; 4] = [Str::lit("ba"), Str::lit("XYZ"), Str::lit("Xx1"), Str::lit("ABCDEFGHIJKLMNOPQRSTUVWXYZ")];
let mut handled_count: u64 = 0;
{
let _layer_327 = rt::sys::MemFs::provide();
let _layer_328 = rt::sys::stdio::Null::provide();

for _ in 0u64..36 {
let quiet = t.pick(2) == 1;
let dialect = dialects[t.pick(2) as usize];
let sep = seps[t.pick(2) as usize];
let posix = t.pick(4) == 0;
let cfg = CliConfig { quiet, dialect, sep, posix, in_place: None, mode: RunMode::Combined, buffering: Buffering::Buffered, line_wrap: 70, scripts: Vec::new(), files: Vec::new() };
if t.pick(3) == 0 {
fill_random_bytes(96, &mut input, &mut t);
} else {
fill_ascii_lines(6, 16, sep_byte(sep), &mut input, &mut t);
}
let kind = t.pick(12);
let pat = pick_str(&SEED_PATS.map(Str::from), &mut t);
let repl = pick_str(&SEED_REPLS.map(Str::from), &mut t);
let pf = if t.pick(2) == 0 {
""
} else {
"p"
};
let script = if kind == 0 {
rt::text(&[&"s/", &pat, &"/", &repl, &"/", &pf])
} else if kind == 1 {
rt::text(&[&"s/", &pat, &"/", &repl, &"/g", &pf])
} else if kind == 2 {
rt::text(&[&"s/", &pat, &"/", &repl, &"/2", &pf])
} else if kind == 3 && !posix {
rt::text(&[&"s/", &pat, &"/", &repl, &"/gI", &pf])
} else if kind == 4 {
let yi = t.pick(4);
rt::text(&[&"y/", &y_srcs[yi as usize], &"/", &y_dsts[yi as usize], &"/"])
} else if kind == 5 {
rt::text(&[&"/", &pat, &"/d"])
} else if kind == 6 {
rt::text(&[&"/", &pat, &"/p"])
} else if kind == 7 {
let a = 1 + t.pick(5);
let b = 1 + t.pick(5);
let cmd = if t.pick(2) == 0 {
"d"
} else {
"p"
};
rt::text(&[&a, &",", &b, &cmd])
} else if kind == 8 {
let k = 1 + t.pick(6);
rt::text(&[&k, &"q"])
} else if kind == 9 && !posix {
let k = 1 + t.pick(6);
rt::text(&[&k, &"Q"])
} else if kind == 10 && matches!(sep, LineSep::Newline) {
Str::lit("N;s/\\n/ /")
} else if kind == 11 {
Str::lit("s/a/Z/g;s/b/Y/g")
} else {
Str::lit("p")
};
let prog = parse_prog(&script, &cfg)?;
fast_out.clear();
vm_out.clear();
let iv = &input[..];
let _ = run_vm_bytes(&prog, &cfg, iv, &mut vm_out)?;
let handled = run_fast_bytes(&prog, &cfg, iv, &mut fast_out)?;
if handled {
assert!(&fast_out == &vm_out);
handled_count += 1;
}
}
}
assert!(handled_count > 0);
Ok(())
}
rt::testing::check(|| (0..8).try_for_each(run));
}

#[test]
fn seeded_transliteration_substitution_hold_space_and_line_count_obey_algebraic_invariants() {
fn run(seed: u64) -> TestResult {
let mut t = Tape::fresh(seed);
let mut input = Bytes::with_capacity(160);
let mut out_a = Bytes::with_capacity(200);
let mut out_b = Bytes::with_capacity(200);
let quiet = CliConfig { quiet: true, dialect: RegexDialect::Bre, in_place: None, mode: RunMode::Combined, sep: LineSep::Newline, buffering: Buffering::Buffered, posix: false, line_wrap: 70, scripts: Vec::new(), files: Vec::new() };
let seps: [LineSep; 2] = [LineSep::Newline, LineSep::Nul];
let atoms: [Str; 5] = [Str::lit("a"), Str::lit("b"), Str::lit("x"), Str::lit("0"), Str::lit("foo")];
{
let _layer_333 = rt::sys::MemFs::provide();
let _layer_334 = rt::sys::stdio::Null::provide();

for _ in 0u64..32 {
let sep = seps[t.pick(2) as usize];
let sb = sep_byte(sep);
let cfg = CliConfig { sep, quiet: false, dialect: RegexDialect::Bre, in_place: None, mode: RunMode::Combined, buffering: Buffering::Buffered, posix: false, line_wrap: 70, scripts: Vec::new(), files: Vec::new() };
let qcfg = CliConfig { quiet: true, sep, dialect: RegexDialect::Bre, in_place: None, mode: RunMode::Combined, buffering: Buffering::Buffered, posix: false, line_wrap: 70, scripts: Vec::new(), files: Vec::new() };
fill_ascii_lines(6, 14, sb, &mut input, &mut t);
let iv = &input[..];
assert_sed_bytes("", iv, iv, &cfg)?;
let atom = pick_str(&atoms, &mut t);
assert_sed_bytes(&rt::text(&[&"s/", &atom, &"/", &atom, &"/g"]), iv, iv, &cfg)?;
assert_sed_bytes("", iv, b"", &qcfg)?;
assert_sed_bytes("d", iv, b"", &cfg)?;
assert_sed_bytes("h;d", iv, b"", &cfg)?;
assert_sed_bytes("p", iv, iv, &qcfg)?;
assert_sed_bytes("h;g", iv, iv, &cfg)?;
assert_sed_bytes("N;P;D", iv, iv, &cfg)?;
let swapped = run_vm_raw("y/ab/ba/", iv, &cfg)?;
let back = run_vm_raw("y/ab/ba/", &swapped, &cfg)?;
assert!(&back == iv);
let up_got = run_vm_raw("y/abcdefghijklmnopqrstuvwxyz/ABCDEFGHIJKLMNOPQRSTUVWXYZ/", iv, &cfg)?;
assert_eq!(up_got.len() as u64, iv.len() as u64);
for i in 0..iv.len() as u64 {
let b = iv[i as usize];
assert_eq!(up_got[i as usize], if b == sb {
sb
} else {
b.to_ascii_uppercase()
});
}
let lines = fast_count_lines(iv, sb);
if lines > 0 {
let k = 1 + t.pick(lines);
let q_prog = parse_prog(&rt::text(&[&k, &"q"]), &cfg)?;
out_a.clear();
let q_code = run_vm_bytes(&q_prog, &cfg, iv, &mut out_a)?;
assert_eq!(q_code, 0);
let mut seen: u64 = 0;
let mut end_body: u64 = 0;
for i in 0..iv.len() as u64 {
if iv[i as usize] == sb {
seen += 1;
if seen == k {
end_body = i;
break;
}
}
end_body = i + 1;
}
out_b.clear();
rt::push_bytes(&mut out_b, &iv[..end_body as usize]);
rt::push_byte(&mut out_b, sb);
assert!(&out_a == &out_b);
}
fill_ascii_lines(6, 12, b'\n', &mut input, &mut t);
let nl_v = &input[..];
let nl_lines = fast_count_lines(nl_v, b'\n');
let mut eq_want = Str::with_capacity((nl_lines * 4) as usize);
for ln in 1..=nl_lines {
rt::text::push_u64(&mut eq_want, ln);
eq_want.push_str("\n");
}
assert_sed_bytes("=", nl_v, eq_want.as_bytes(), &quiet)?;
}
Ok(())
}
}
rt::testing::check(|| (0..8).try_for_each(run));
}

#[test]
fn seeded_cli_flag_aliases_and_regex_compilation_obey_equivalence_invariants() {
fn run(seed: u64) -> TestResult {
let mut t = Tape::fresh(seed);
let mut input = Bytes::with_capacity(120);
let dialects: [RegexDialect; 2] = [RegexDialect::Bre, RegexDialect::Ere];
let mut ere_diff: u64 = 0;
let mut posix_diff: u64 = 0;
{
let _layer_337 = rt::sys::MemFs::provide();
let _layer_338 = rt::sys::env::Test::provide();
let _layer_339 = rt::sys::stdio::Null::provide();

for step in 0u64..32 {
let a = if step == 0 {
Str::lit("s/a+/X/g")
} else if step == 1 {
Str::lit("s/a/\\u&/g")
} else {
pick_str(&SEED_EXPR_PARTS.map(Str::from), &mut t)
};
let b = if step < 2 {
Str::lit("s/b/B/")
} else {
pick_str(&SEED_EXPR_PARTS.map(Str::from), &mut t)
};
let combined = rt::text(&[&a, &"\n", &b]);
fill_ascii_lines(5, 10, b'\n', &mut input, &mut t);
if step < 2 {
rt::push_bytes(&mut input, "aa\n".as_bytes());
}
let iv = &input[..];
let no_chunks: [u64; 0] = [];
let r_split = exec_bytes_full(&raw_words(&[Str::lit("-e"), a.clone(), Str::lit("-e"), b]), iv, &no_chunks);
let r_join = exec_bytes_full(&raw_words(&[combined.clone()]), iv, &no_chunks);
assert_eq!(r_split.code, 0);
assert_eq!(r_join.code, 0);
assert_eq!(r_join.err_buf.len() as u64, 0);
assert!(&r_split.out_buf == &r_join.out_buf);
assert!(&r_split.err_buf == &r_join.err_buf);
let r_e = exec_bytes_full(&raw_words(&[Str::lit("-E"), combined.clone()]), iv, &no_chunks);
let r_r = exec_bytes_full(&raw_words(&[Str::lit("-r"), combined.clone()]), iv, &no_chunks);
assert_eq!(r_e.code, 0);
assert_eq!(r_r.code, 0);
assert_eq!(r_e.err_buf.len() as u64, 0);
assert!(&r_e.out_buf == &r_r.out_buf);
assert!(&r_e.err_buf == &r_r.err_buf);
if !(&r_e.out_buf == &r_join.out_buf) {
ere_diff += 1;
}
let r_rep = exec_bytes_full(&raw_words(&[combined.clone()]), iv, &no_chunks);
assert_eq!(r_rep.code, 0);
assert!(&r_rep.out_buf == &r_join.out_buf);
assert!(&r_rep.err_buf == &r_join.err_buf);
let cli_flag = parse_cli(&[Str::lit("--posix"), a.clone()], EnvPosix::Off)?;
let cli_env = parse_cli(&[a], EnvPosix::On)?;
assert!(cli_flag.cfg.posix == cli_env.cfg.posix);
assert!(cli_flag.cfg.quiet == cli_env.cfg.quiet);
assert!(cli_flag.cfg.dialect == cli_env.cfg.dialect);
assert_eq!(cli_flag.cfg.line_wrap, cli_env.cfg.line_wrap);
let pat = pick_str(&SEED_PATS.map(Str::from), &mut t);
let dialect = dialects[t.pick(2) as usize];
let icase = t.pick(2) == 1;
let flags = RegexFlags { icase, multiline: t.pick(2) == 1, null_data: false, posix: false };
let re = compile_sed_regex(pat.as_bytes(), dialect, flags)?;
assert!(re.icase == icase);
let r_pf = exec_bytes_full(&raw_words(&[Str::lit("--posix"), combined.clone()]), iv, &no_chunks);
let r_pe = {
let _layer_336 = rt::sys::env::Test::provide();

rt::sys::env::Test::set("POSIXLY_CORRECT", "1");
exec_bytes_full(&raw_words(&[combined]), iv, &no_chunks)
};
assert_eq!(r_pf.code, 0);
assert_eq!(r_pe.code, 0);
assert_eq!(r_pf.err_buf.len() as u64, 0);
assert!(&r_pf.out_buf == &r_pe.out_buf);
assert!(&r_pf.err_buf == &r_pe.err_buf);
if !(&r_pf.out_buf == &r_join.out_buf) {
posix_diff += 1;
}
}
}
assert!(ere_diff > 0);
assert!(posix_diff > 0);
Ok(())
}
rt::testing::check(|| (0..8).try_for_each(run));
}

#[test]
fn seeded_split_stdin_reads_match_unsplit_stdin_and_run_vm_bytes_across_arbitrary_chunks() {
fn run(seed: u64) -> TestResult {
let mut t = Tape::fresh(seed);
let mut input = Bytes::with_capacity(200);
let mut vm_out = Bytes::with_capacity(256);
let mut lens: Vec<u64> = Vec::new();
{
let _layer_342 = rt::sys::MemFs::provide();
let _layer_343 = rt::sys::env::Test::provide();
let _layer_344 = rt::sys::stdio::Null::provide();

for _ in 0u64..32 {
let script = pick_str(&SEED_STREAM_SCRIPTS.map(Str::from), &mut t);
let use_nul = t.pick(2) == 1;
let use_quiet = t.pick(3) == 0;
if t.pick(2) == 0 {
fill_random_bytes(140, &mut input, &mut t);
} else {
fill_ascii_lines(6, 18, if use_nul {
0
} else {
b'\n'
}, &mut input, &mut t);
}
lens.clear();
let mut rem = input.len() as u64;
let mode = t.pick(3);
while rem > 0 {
let step = if mode == 0 {
1
} else if mode == 1 {
1 + t.pick(rem.min(7))
} else {
1 + t.pick(rem)
};
lens.push(step);
rem -= step;
}
let mut args: Vec<Str> = Vec::new();
if use_nul {
args.push(Str::lit("-z"));
}
if use_quiet {
args.push(Str::lit("-n"));
}
args.push(script.clone());
let no_chunks: [u64; 0] = [];
let iv = &input[..];
let whole = exec_bytes_full(&raw_words(&args), iv, &no_chunks);
let chunked = exec_bytes_full(&raw_words(&args), iv, &lens);
assert_eq!(whole.code, 0);
assert_eq!(chunked.code, 0);
assert_eq!(whole.err_buf.len() as u64, 0);
assert_eq!(chunked.err_buf.len() as u64, 0);
assert!(&chunked.out_buf == &whole.out_buf);
let cfg = CliConfig { quiet: use_quiet, sep: if use_nul {
LineSep::Nul
} else {
LineSep::Newline
}, dialect: RegexDialect::Bre, in_place: None, mode: RunMode::Combined, buffering: Buffering::Buffered, posix: false, line_wrap: 70, scripts: Vec::new(), files: Vec::new() };
let prog = parse_prog(&script, &cfg)?;
vm_out.clear();
let vm_code = run_vm_bytes(&prog, &cfg, iv, &mut vm_out)?;
assert_eq!(vm_code, 0);
assert!(&chunked.out_buf == &vm_out);
}
Ok(())
}
}
rt::testing::check(|| (0..8).try_for_each(run));
}
