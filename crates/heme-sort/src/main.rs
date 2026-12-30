//! `apps/bsort/main.blood`.
use crate::*;

/// The smallest single input the zero-copy map path takes (1 MiB: below it one `read` and the
/// per-line scan cost less than a mapping and its page faults).
pub(crate) const MAIN_MMAP_MIN: u64 = 1_048_576;

/// GNU `sort`'s exit status for a usage or I/O error (`0` is success, `1` an unsorted input).
pub(crate) const MAIN_EXIT_FAULT: u8 = 2;

/// Chunk size (256 KiB) for copying a staged temp output into an overlapping `-o` file in place.
pub(crate) const MAIN_COPY_CHUNK: u64 = 262_144;

pub fn main() -> u8 {
{
{
let _layer_1 = SystemDarwinHostMem::provide();

let guard: Option<SigpipeGuard> = rt::sys::ignore_sigpipe_scoped().ok();
let raw_args: Vec<Bytes> = rt::os::args_bytes();
let (code, caught) = exec_raw_with_prog_status(CLI_PROG, &raw_args);
let mut broken_pipe: bool = false;
if let Some(number) = caught {
if number == rt::sys::SIGPIPE {
broken_pipe = true;
} else {
main_reraise_signal(number);
}
}
match guard {
Some(g) => if broken_pipe {
g.reraise();
} else {
g.restore();
},
None => {},
}
if broken_pipe && (cfg!(target_os = "linux") || cfg!(target_os = "macos")) {
rt::sys::stdio::eprintln("hsort: write error: Broken pipe");
return MAIN_EXIT_FAULT;
}
code
}
}
}

/// Sends `sig` to the current process on Linux and macOS, ignoring delivery errors.
pub(crate) fn main_reraise_signal(sig: i32) {
if cfg!(target_os = "linux") || cfg!(target_os = "macos") {
let _ = match 'try_2: {
match rt::sys::process::kill(rt::sys::process::pid() as u64, sig) { Ok(v) => v, Err(e) => break 'try_2 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };
}
}

pub(crate) const DARWIN_CTL_HW: i32 = 6;

pub(crate) const DARWIN_HW_MEMSIZE: i32 = 24;

#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub(crate) struct DarwinMemBuf {
pub(crate) b: [u8; 8],
}

pub mod darwin_mem_sys {
    use super::*;
    /// `sysctl(3)`. Only macOS has these names, and the caller asks for the system first.
    pub fn sysctl_mem(mib: &mut [i32], out: &mut DarwinMemBuf, len: &mut u64, _newp: u64, _newlen: u64) -> Result<i32, Errno> {
        #[cfg(target_os = "macos")]
        {
            let mut room = (*len as usize).min(out.b.len());
            // SAFETY: `mib` and `out` are valid for the lengths that are passed, and nothing is set.
            let got = unsafe {
                libc::sysctl(mib.as_mut_ptr(), mib.len() as u32, out.b.as_mut_ptr().cast(), &mut room, std::ptr::null_mut(), 0)
            };
            *len = room as u64;
            if got == 0 { Ok(got) } else { Err(Errno { code: std::io::Error::last_os_error().raw_os_error().unwrap_or(0) }) }
        }
        #[cfg(not(target_os = "macos"))]
        {
            let _ = (mib, out, len);
            Err(Errno { code: libc::ENOSYS })
        }
    }
}

pub(crate) fn main_has_percent_arg(raw: &[Bytes]) -> bool {
for item in raw.iter() {
let b = item;
if !b.is_empty() && b[b.len() - 1] == b'%' {
return true;
}
}
false
}

pub trait DarwinHostMem: Send + Sync {
fn memsize(&self) -> Option<u64> {
rt::service::undefined("DarwinHostMem.memsize")
}
}
pub static DARWIN_HOST_MEM: rt::service::Service<dyn DarwinHostMem> = rt::service::Service::new();
pub mod darwin_host_mem {
use super::*;
pub fn memsize() -> Option<u64> {
match DARWIN_HOST_MEM.active() {
Some(layer) => layer.memsize(),
None => FallbackDarwinHostMem.memsize(),
}
}
}

pub struct FallbackDarwinHostMem;
impl FallbackDarwinHostMem {
pub fn provide() -> rt::service::Provided {
DARWIN_HOST_MEM.provide_fixed(&(&Self as &dyn DarwinHostMem))
}
}
impl DarwinHostMem for FallbackDarwinHostMem {
fn memsize(&self) -> Option<u64> {
None
}
}

pub struct SystemDarwinHostMem;
impl SystemDarwinHostMem {
pub fn provide() -> rt::service::Provided {
DARWIN_HOST_MEM.provide_fixed(&(&Self as &dyn DarwinHostMem))
}
}
impl DarwinHostMem for SystemDarwinHostMem {
fn memsize(&self) -> Option<u64> {
main_darwin_physical_bytes()
}
}

/// Read macOS physical memory via `sysctl(CTL_HW, HW_MEMSIZE)`, returning `.None` on error.
pub(crate) fn main_darwin_physical_bytes() -> Option<u64> {
if target_os() != Os::MacOs {
return None;
}
let mut mib: [i32; 2] = [DARWIN_CTL_HW, DARWIN_HW_MEMSIZE];
let mut buf: DarwinMemBuf = DarwinMemBuf { b: [0u8; 8] };
let mut len: u64 = 8;
let ok: bool = match 'try_4: {
let _ = match darwin_mem_sys::sysctl_mem(&mut mib, &mut buf, &mut len, 0, 0) { Ok(v) => v, Err(e) => break 'try_4 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };
if ok && len == 8 {
let bytes = load_u64_le(&buf.b, 0);
if bytes > 0 {
return Some(bytes);
}
}
None
}

/// Parses a `Key: <kib> kB` line from Linux `/proc/meminfo` text, returning bytes on success
/// (including `.Some(0)` so `MemAvailable: 0 kB` is not mistaken for a missing field).
pub(crate) fn main_meminfo_bytes(text: &str, key: &str) -> Option<u64> {
let mut pos: u64 = 0;
while pos < text.len() as u64 {
let nl = rt::bytes::find_byte(text.as_bytes(), pos, text.len() as u64, b'\n');
let line = &text[pos as usize..nl as usize];
if line.starts_with(key) {
let mut i = key.len() as u64;
if let Some(count) = cli_digits(line, &mut i) {
let kib = count.value;
if !count.overflow && kib <= u64::MAX / 1024 {
return Some(kib * 1024);
}
}
return None;
}
pos = if nl < text.len() as u64 {
nl + 1
} else {
text.len() as u64
};
}
None
}

/// Read actual physical memory only when a percentage argument could be present
/// (Linux `/proc/meminfo`, macOS `hw.memsize`); other hosts use the portable 16 GiB fallback.
pub(crate) fn main_physical_bytes_raw(raw: &[Bytes]) -> u64 {
if !main_has_percent_arg(raw) {
return CLI_PHYS_BYTES;
}
if cfg!(target_os = "macos") {
return match darwin_host_mem::memsize() {
Some(b) if b > 0 => b,
_ => CLI_PHYS_BYTES,
};
}
if !cfg!(target_os = "linux") {
return CLI_PHYS_BYTES;
}
let mem = match rt::sys::fs::read("/proc/meminfo") { Ok(v) => v, Err(IoError { .. }) => return CLI_PHYS_BYTES, };
let text = bytes_to_str(&mem).unwrap_or_default();
match main_meminfo_bytes(&text, "MemTotal:") {
Some(b) if b > 0 => b,
_ => CLI_PHYS_BYTES,
}
}

/// Probes host-reported memory to bound a single run below both reported RAM and its ceiling.
/// Default runs stay capped at `EXT_BASE_CHUNK` (512 MiB) because host `/proc/meminfo` omits
/// Linux cgroup limits, shrinking to half of `MemAvailable` (a quarter of total RAM) only on
/// low-memory hosts. Explicit `-S` is honored up to three quarters of host-reported RAM within
/// `EXT_MAX_CHUNK` to leave headroom for runtime and I/O buffers.
pub(crate) fn main_probe_chunk_cap(opts: &Options) -> u64 {
let explicit = opts.buffer_size != 0;
let ceiling = if explicit {
EXT_MAX_CHUNK
} else {
EXT_BASE_CHUNK
};
let (mem, is_avail): (u64, bool) = if cfg!(target_os = "macos") {
match darwin_host_mem::memsize() {
Some(b) if b > 0 => (b, false),
_ => return ceiling,
}
} else if cfg!(target_os = "linux") {
let raw = match rt::sys::fs::read("/proc/meminfo") { Ok(v) => v, Err(IoError { .. }) => return ceiling, };
let text = bytes_to_str(&raw).unwrap_or_default();
match main_meminfo_bytes(&text, "MemAvailable:") {
Some(b) => (b, true),
None => match main_meminfo_bytes(&text, "MemTotal:") {
Some(b) if b > 0 => (b, false),
_ => return ceiling,
},
}
} else {
return ceiling;
};
let budget = if explicit {
mem - mem / 4
} else if is_avail {
mem / 2
} else {
mem / 4
};
rt::clamp(budget, EXT_PAR_SPILL_MIN, ceiling)
}

/// The embedded status and, separately, a signal to re-raise at the
/// process boundary. Every output, including help, uses the same writer.
pub(crate) fn exec_raw_with_prog_status(prog: &str, raw: &[Bytes]) -> (u8, Option<i32>) {
let (_, seed) = rt::sys::fs::temp_seed(CLI_PROG);
match 'try_6: {
let files = rt::os::nofile_soft_limit();
let limits = CliContext { physical: main_physical_bytes_raw(raw), max_batch: cli_max_batch(files) };
let opts = match cli_parse_raw_args(prog, raw, seed, limits) { Ok(v) => v, Err(e) => break 'try_6 Err(e) };
match opts.action {
CliAction::Help => {
match io_emit_stdout(cli_help_text().as_bytes()) { Ok(v) => v, Err(e) => break 'try_6 Err(e) };
return (0, None);
},
CliAction::Version => {
match io_emit_stdout(cli_version_text().as_bytes()) { Ok(v) => v, Err(e) => break 'try_6 Err(e) };
return (0, None);
},
CliAction::Run => {},
}
Ok((match exec_opts(&opts) { Ok(v) => v, Err(e) => break 'try_6 Err(e) }, None))
} { Ok(v) => v, Err(fault) => main_report(prog, &fault), }
}

/// Shell-convention exit status for a process terminated by `sig`.
pub(crate) fn main_signal_exit(sig: Signal) -> u8 {
(128 + rt::Signal::number(sig)) as u8
}

/// Opens a watcher for `SIGINT`, `SIGTERM`, and `SIGHUP`, degrading to `None` if the host
/// cannot watch signals.
pub(crate) fn main_open_signals() -> Option<SignalWatcher> {
rt::sys::signals::open(&vec![Signal::Int, Signal::Term, Signal::Hup]).ok()
}

/// Closes an optional signal watcher without failing, restoring prior signal dispositions.
pub(crate) fn sig_close_quiet(watch: Option<SignalWatcher>) {
match watch {
Some(w) => {
let _ = match 'try_7: {
match rt::sys::signals::close(w) { Ok(v) => v, Err(e) => break 'try_7 Err(e) };
Ok(true)
} { Ok(v) => v, Err(IoError { .. }) => false, };
},
None => {},
}
}

/// Report a fault once, after the sort has released all owned resources.
pub(crate) fn main_report(prog: &str, fault: &SortFault) -> (u8, Option<i32>) {
match fault {
SortFault::Usage(msg) => {
rt::sys::stdio::eprintln(&rt::text(&[&prog, &": ", &msg]));

},
SortFault::OptionError(msg) => {
rt::sys::stdio::eprintln(&rt::text(&[&prog, &": ", &msg, &"\nTry '", &prog, &" --help' for more information."]));
},
SortFault::Choice { msg, valid } => {
rt::sys::stdio::eprintln(&rt::text(&[&prog, &": ", &msg, &"\nValid arguments are:\n", &valid, &"\nTry '", &prog, &" --help' for more information."]));
return (1, None);
},
SortFault::Io(msg) => {
rt::sys::stdio::eprintln(msg);

},
SortFault::Interrupted(sig) => return (main_signal_exit(*sig), Some(rt::Signal::number(*sig))),
SortFault::BrokenPipe => return (0, Some(rt::sys::SIGPIPE)),
}
(MAIN_EXIT_FAULT, None)
}

/// Mapping an overlapping output would invalidate our own input. Otherwise
/// try a read-only mapping, accepting it only if both the data and the exact
/// index fit the run budget. Unknown inputs (including pipes) stream.
pub(crate) fn exec_opts(opts: &Options) -> Result<u8, SortFault> {
if !matches!(opts.check, CheckMode::None) {
return eng_check_inputs(opts);
}
let overlaps = match &opts.output_path {
Some(path) => io_output_overlaps_inputs_os(path, &opts.files),
None => false,
};
let mut cap_hint: Option<u64> = None;
if !opts.merge {
let total = io_total_input_size(&opts.files);
if total > 0 {
let mut limits = ext_limits(opts, EXT_BASE_CHUNK);
// Probe once worst-case charged work (all 1-byte records plus per-file trailing
// delimiters) can exceed `EXT_PAR_SPILL_MIN`, so tiny inputs skip `/proc/meminfo`.
if limits.work > EXT_PAR_SPILL_MIN && total.saturating_add(opts.files.len() as u64) > EXT_PAR_SPILL_MIN / (limits.per_line + 1) {
let c = main_probe_chunk_cap(opts);
cap_hint = Some(c);
limits = ext_limits(opts, c);
}
if opts.files.len() == 1 && total >= MAIN_MMAP_MIN && !overlaps {
if main_mapped(opts, limits)? {
return Ok(0);
}
}
let fits_lines = total <= limits.work / (limits.per_line + 1);
if total <= limits.work && fits_lines && (opts.files.len() as u64) <= limits.work - total {
main_memory(opts, total, ext_sort_work_cap(limits, matches!(cap_hint, Some(_))))?;
return Ok(0);
}
}
}
let watch = main_open_signals();
let mut watch_scope = Scoped::new(watch, sig_close_quiet);
let watch = &mut *watch_scope;
// A spilling sort finishes reading *all* original inputs before its
// first output write. Only -m may read an aliased file while writing.
if opts.merge && overlaps {
if let Some(out) = &opts.output_path {
let mut temps = ext_temp_set(opts);
let end_8__: rt::Flow<std::convert::Infallible, _, std::convert::Infallible, std::convert::Infallible> = 'defer_8: {
let tmp: OsPath = {
let (path, mut sink) = match ext_temp(opts, &mut temps) { Ok(v) => v, Err(e) => break 'defer_8 rt::Flow::Return(Err(e)) };
{
let mut sink_scope__ = Scoped::new(sink, io_sink_close_quiet);
{
let sink = &mut *sink_scope__;
match ext_merge_files(opts, sink, watch) { Ok(v) => v, Err(e) => break 'defer_8 rt::Flow::Return(Err(e)) };
}
sink = sink_scope__.release();
}
match io_sink_finish(sink) { Ok(v) => v, Err(e) => break 'defer_8 rt::Flow::Return(Err(e)) };
path
};
match main_copy_in_place_os(&tmp, out, watch) { Ok(v) => v, Err(e) => break 'defer_8 rt::Flow::Return(Err(e)) };
break 'defer_8 rt::Flow::Return(Ok(0));
};
ext_remove_files(&temps);
match end_8__ {
rt::Flow::Return(v) => return v,
}
}
}
let mut sink = io_stream_sink(&opts.output_path);
{
let mut sink_scope__ = Scoped::new(sink, io_sink_close_quiet);
{
let sink = &mut *sink_scope__;
if opts.merge {
ext_merge_files(opts, sink, watch)?;
} else {
ext_sort_external(opts, cap_hint, sink, watch)?;
}
}
sink = sink_scope__.release();
}
io_sink_finish(sink)?;
Ok(0)
}

/// Sorts one large regular file zero-copy: `std.sys.Fs.mmap_ro_os` maps it read-only, the line scan
/// and sort read the mapping in place, and the map is unmapped on every exit path.
pub(crate) fn main_mapped(opts: &Options, limits: RunLimits) -> Result<bool, SortFault> {
let map_opt: Option<ReadMap> = rt::sys::fs::mmap_ro_os(&opts.files[0]).ok();
match map_opt {
Some(m) => {
let map: ReadMap = m;
let end_9__ = 'defer_9: {
let data = rt::ReadMap::view_of(&map);
if data.len() as u64 > limits.work.saturating_sub(limits.per_line) {
let workers = ext_run_workers(opts, limits, data.len() as u64);
let end = rdx_find_byte_par(data, limits.delim, workers);
if end < data.len() as u64 - 1 {
if opts.buffer_size != 0 || data.len() as u64 > u32::MAX as u64 {
break 'defer_9 Ok(false);
}
break 'defer_9 main_sparse(opts, data, end, limits);
}
let mut sink = io_stream_sink(&opts.output_path);
{
let mut sink_scope__ = Scoped::new(sink, io_sink_close_quiet);
{
let sink = &mut *sink_scope__;
match io_sink_write_line(sink, data, 0, end, limits.delim) { Ok(v) => v, Err(e) => break 'defer_9 Err(e) };
}
sink = sink_scope__.release();
}
match io_sink_finish(sink) { Ok(v) => v, Err(e) => break 'defer_9 Err(e) };
break 'defer_9 Ok(true);
}
let rows = (limits.work - data.len() as u64) / limits.per_line;
match rdx_sort_bounded(data, opts, eng_sort_workers(opts, data.len() as u64), rows, limits.work) {
Some(run) => {
match main_emit(opts, data, &run) { Ok(v) => v, Err(e) => break 'defer_9 Err(e) };
Ok(true)
},
None => Ok(false),
}
};
{
let _closed: bool = match 'try_10: {
match rt::ReadMap::close(map) { Ok(v) => v, Err(e) => break 'try_10 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };

}
end_9__
},
None => Ok(false),
}
}

/// A few long records need only a small index over the read-only map.
/// Stop at the parallel threshold (at most 1 MiB for rows and scratch)
/// and decline before opening output if this is really a dense input.
pub(crate) fn main_sparse(opts: &Options, data: &[u8], first_end: u64, limits: RunLimits) -> Result<bool, SortFault> {
let plan = rdx_primary(opts);
let mut part = rdx_empty();
let mut filter_buf: Bytes = Bytes::new();
part.rows.push(rdx_record(data, 0, first_end, plan, &mut filter_buf));
let mut longest = first_end;
let mut start = first_end + 1;
while start < data.len() as u64 {
if part.rows.len() as u64 >= RDX_PAR_MIN {
return Ok(false);
}
let end = rt::bytes::find_byte(data, start, data.len() as u64, limits.delim);
if end - start > longest {
longest = end - start;
}
part.rows.push(rdx_record(data, start, end, plan, &mut filter_buf));
start = end + 1;
}
// Charge everything except the one record a run must always accept.
if data.len() as u64 - longest + part.rows.len() as u64 * limits.per_line > limits.work {
return Ok(false);
}
let run = rdx_single(data, plan, opts, part);
main_emit(opts, data, &run)?;
Ok(true)
}

/// Indexes `data`'s records across the run's workers, sorts them in place, and writes them through
/// the run's output.
pub(crate) fn main_sort_emit(opts: &Options, data: &[u8], work_cap: u64) -> Result<(), SortFault> {
let run = rdx_sort(data, opts, eng_sort_workers(opts, data.len() as u64), work_cap);
main_emit(opts, data, &run)
}

pub(crate) fn main_emit(opts: &Options, data: &[u8], run: &SortedRun) -> Result<(), SortFault> {
let mut sink = io_stream_sink(&opts.output_path);
{
let mut sink_scope__ = Scoped::new(sink, io_sink_close_quiet);
{
let sink = &mut *sink_scope__;
let data_len: u64 = data.len() as u64;
if !opts.unique && data_len >= 1_048_576 {
let need: u64 = if data[(data_len - 1) as usize] == types_delim(opts) {
data_len
} else if data_len < u64::MAX {
data_len + 1
} else {
data_len
};
io_sink_preallocate(sink, need)?;
}
eng_emit_sorted(data, run, opts, sink)?;
}
sink = sink_scope__.release();
}
io_sink_finish(sink)
}

/// Reads every input into one buffer and sorts it there.
pub(crate) fn main_memory(opts: &Options, total: u64, work_cap: u64) -> Result<(), SortFault> {
let buf: Bytes = io_read_files(&opts.files, types_delim(opts), total)?;
let data = &buf[..];
main_sort_emit(opts, data, work_cap)
}

/// Copies the staged file `tmp` into `out` in place via `O_WRONLY | O_CREAT | O_TRUNC`,
/// preserving `out`'s inode, permissions, hardlinks, and symlink target.
pub(crate) fn main_copy_in_place_os(tmp: &OsPath, out: &OsPath, watch: &Option<SignalWatcher>) -> Result<(), SortFault> {
sig_check(watch)?;
let tmp_shown: Str = tmp.display_safe();
let src: Fd = match rt::sys::fs::open_os(tmp, OpenHow::Read) { Ok(v) => v, Err(IoError { kind, .. }) => return Err(SortFault::Io(rt::text(&[&"hsort: cannot open ", &tmp_shown, &" (", &kind, &")"]))), };
let _src_guard = Scoped::new(src, rt::sys::close_quiet);
let mut dst: OutSink = io_sink_file_os(out)?;
let mut buf: Bytes = Bytes::with_capacity(MAIN_COPY_CHUNK as usize);
{
let mut dst_scope__ = Scoped::new(dst, io_sink_close_quiet);
{
let dst = &mut *dst_scope__;
loop {
sig_check(watch)?;
buf.truncate(0);
let got: u64 = match rt::sys::fs::read_some(src, &mut buf) { Ok(v) => v, Err(IoError { kind, .. }) => return Err(SortFault::Io(rt::text(&[&"hsort: cannot read ", &tmp_shown, &" (", &kind, &")"]))), };
if got == 0 {
break;
}
sig_check(watch)?;
io_sink_write(dst, &buf)?;
}
}
dst = dst_scope__.release();
}
io_sink_finish(dst)
}
