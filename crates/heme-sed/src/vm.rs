//! `apps/bsed/vm.blood`.
use crate::*;

/// Staged stdout bytes are handed to the driver's sink once they reach this many bytes.
pub const VM_FLUSH_MARK: u64 = 262144;

/// Minimum dead prefix required before `vm_buf_compact_half` shifts a buffer's tail back to 0.
pub(crate) const VM_COMPACT_MIN: u64 = 4096;

/// One thing queued by `a`, `r` or `R`, written at the next read (or by `q`) in command order.
#[derive(Clone, Copy, Debug)]
pub(crate) enum AppendItem {
Empty,
Text(TextId),
ReadFile(ReadFileId),
ReadLine(ReadLineFileId),
}

/// How one cycle ended: keep going, or stop with `q`/`Q`'s status.
#[derive(Clone, Copy, Debug)]
pub(crate) enum VmCycle {
Continue,
Finished,
Quit(u8),
}

/// How a run of cycles ended (EOF/broken pipe, or explicit `q`/`Q`).
#[derive(Clone, Copy, Debug)]
pub(crate) enum VmRunStatus {
Finished,
Quit(u8),
}

/// The `sed` machine. `ps` is the pattern space and `hs` the hold space, each remembering whether
/// its record lacked its trailing separator (`ps_chomped`, `hs_chomped`); `pending_sep` is the
/// separator a chomped record owes the next output, exactly like GNU's `missing_newline`.
/// The logical pattern space is always `ps[ps_start..ps.len()]` (`D` advances `ps_start` and
/// compacts lazily, so draining a multi-line pattern space stays O(1) amortized) and the logical
/// hold space is always `hs[hs_start..hs.len()]` (`G;h` folds into room left in front of it, so
/// a stack-growing script prepends instead of copying the whole hold space). `x` swaps both
/// buffers and cursors in O(1).
#[derive(Debug)]
pub(crate) struct VmState {
pub(crate) sep: u8,
pub(crate) separate: bool,
pub(crate) posix: bool,
/// `-n`, `--quiet` or a `#n` script becomes the default of not printing the pattern space.
pub(crate) quiet: bool,
/// `-u` / `--unbuffered`: flush staged output after every cycle and before blocking reads.
pub(crate) unbuffered: bool,
/// Latched once stdout reports `BrokenPipe` so reads and cycle flushes stop cleanly.
pub(crate) broken_pipe: bool,
/// True when the primary output stream is stdout rather than an `-i` temporary file, so
/// `w /dev/stdout` and `W /dev/stdout` stage into `out` in exact execution order.
pub(crate) out_is_stdout: bool,
pub(crate) reader: LineReader,
pub(crate) re_scratch: RegexScratch,
pub(crate) ps: Bytes,
/// Where the logical pattern space starts inside `ps` (always `<= ps.len()`).
pub(crate) ps_start: u64,
pub(crate) hs: Bytes,
/// Where the logical hold space starts inside `hs` (always `<= hs.len()`): the fold leaves
/// headroom in front so a prepend copies only the new record.
pub(crate) hs_start: u64,
pub(crate) hs_chomped: bool,
/// Reusable scratch: `N`'s next record, `s///`'s result, `l`'s text, `r`'s file bytes.
pub(crate) scratch: Bytes,
/// Staged stdout bytes.
pub(crate) out: Bytes,
pub(crate) range_states: Vec<RangeState>,
pub(crate) append_queue: Vec<AppendItem>,
/// Per `w` file: a chomped record was written, so the next write owes a separator.
pub(crate) wpend: Vec<bool>,
/// Per `R` file: its text, the read cursor and whether it has been loaded yet.
pub(crate) rbufs: Vec<Bytes>,
pub(crate) rpos: Vec<u64>,
pub(crate) rloaded: Vec<bool>,
/// The regex `//` reuses: the last non-empty regex any address or `s///` evaluated.
pub(crate) last_regex: Option<RegexId>,
/// Per `prog.regexes` slot: true once compiled for or already reused by `s///`, mirroring GNU
/// sed 4.9's `REG_NOSUB` on address regexes (which checks `max_group` once on first `s//.../`
/// reuse, and only outside `--posix`).
pub(crate) regex_has_sub: Vec<bool>,
pub(crate) subst_flag: bool,
pub(crate) line_num: u64,
pub(crate) ps_chomped: bool,
pub(crate) pending_sep: bool,
pub(crate) cur_name: Bytes,
/// Current input file index once at least one record has been read, or `None` before the first.
pub(crate) cur_file_idx: Option<u64>,
}

// ============================================================================
// Output primitives: GNU's `output_line` and `output_missing_newline`
// ============================================================================
/// Writes the separator a chomped record owes, if any.
#[inline]
pub(crate) fn vm_emit_sep_if_pending(out: &mut Bytes, sep: u8, pending: &mut bool) {
if *pending {
rt::push_byte(out, sep);
*pending = false;
}
}

/// GNU's `output_line`: settle any owed separator, write `data`, then either the record's
/// separator (`add_sep`) or a debt the next output pays.
pub(crate) fn vm_emit_line(out: &mut Bytes, data: &[u8], sep: u8, add_sep: bool, pending: &mut bool) {
vm_emit_sep_if_pending(out, sep, pending);
if !data.is_empty() {
rt::push_bytes(out, data);
}
if add_sep {
rt::push_byte(out, sep);
} else {
*pending = true;
}
}

/// Writes insert or change text followed by the record separator.
pub(crate) fn vm_emit_text(out: &mut Bytes, text: &[u8], sep: u8, pending: &mut bool) {
vm_emit_sep_if_pending(out, sep, pending);
rt::push_bytes(out, text);
rt::push_byte(out, sep);
}

/// Writes the pattern space, honouring its chomped flag.
pub(crate) fn vm_emit_ps(st: &mut VmState) {
{ let data = vm_ps_view(&st.ps, st.ps_start); let sep = st.sep; let add_sep = !st.ps_chomped; vm_emit_line(&mut st.out, data, sep, add_sep, &mut st.pending_sep) }
}

/// Writes the first line of the pattern space, honouring its chomped flag when single-line.
pub(crate) fn vm_emit_first_line(st: &mut VmState) {
let start: u64 = st.ps_start;
let total: u64 = st.ps.len() as u64;
let at: u64 = rt::bytes::find_byte(&st.ps, start, total, st.sep);
if at < total {
{ let data = &st.ps[start as usize..at as usize]; let sep = st.sep; vm_emit_line(&mut st.out, data, sep, true, &mut st.pending_sep) }
} else {
{ let data = &st.ps[start as usize..total as usize]; let sep = st.sep; let add_sep = !st.ps_chomped; vm_emit_line(&mut st.out, data, sep, add_sep, &mut st.pending_sep) }
}
}

// ============================================================================
// Pattern and hold space
// ============================================================================
/// Logical bytes `ps[start..ps.len()]` of the pattern space, taking the buffer and cursor directly
/// so callers can hold mutable borrows on sibling `VmState` fields (`out`, `hs`, `scratch`).
#[inline]
pub(crate) fn vm_ps_view(ps: &Bytes, start: u64) -> &[u8] {
&ps[start as usize..]
}

/// Empties the pattern space and resets its logical start cursor to 0.
#[inline]
pub(crate) fn vm_ps_clear(st: &mut VmState) {
st.ps.clear();
st.ps_start = 0;
}

/// Shifts a cursor-backed buffer's tail back to byte 0 once at least `VM_COMPACT_MIN` bytes and at
/// least half of the buffer are dead prefix, keeping repeated advances O(1) amortized.
#[inline]
pub(crate) fn vm_buf_compact_half(buf: &mut Bytes, start: &mut u64) {
let total: u64 = buf.len() as u64;
if *start >= VM_COMPACT_MIN && *start >= total - *start {
buf.drain(..*start as usize);
*start = 0;
}
}

/// Replaces the whole hold space (`h`), dropping any prepend headroom.
pub(crate) fn vm_hs_set(hs: &mut Bytes, data: &[u8]) {
hs.clear();
rt::push_bytes(hs, data);
}

/// Appends `sep` and then `data` to the hold space (`H`).
pub(crate) fn vm_hs_append(hs: &mut Bytes, sep: u8, data: &[u8]) {
rt::push_byte(hs, sep);
rt::push_bytes(hs, data);
}

/// Puts `data` and then `sep` in front of the logical hold space `hs[start..]`, answering the new
/// logical start. A buffer that already has `data.len + 1` bytes of headroom copies only `data`
/// (O(data.len), never the whole hold space); one that does not grows its headroom geometrically
/// first, so a fold that runs on every line stays O(total bytes) instead of O(lines * total).
pub(crate) fn vm_hs_prepend(hs: &mut Bytes, start: u64, data: &[u8], sep: u8) -> u64 {
let need: u64 = data.len() as u64 + 1;
if start >= need {
let new_start: u64 = start - need;
copy_bytes(hs, new_start, data, 0, data.len() as u64);
hs[(new_start + data.len() as u64) as usize] = sep;
return new_start;
}
let cur_len: u64 = hs.len() as u64 - start;
let extra: u64 = if cur_len > need {
cur_len
} else {
need
};
let headroom: u64 = if extra < 4096 {
4096
} else {
extra
};
let total: u64 = headroom + need + cur_len;
let mut fresh: Bytes = vec![0; total as usize];
copy_bytes(&mut fresh, headroom, data, 0, data.len() as u64);
fresh[(headroom + data.len() as u64) as usize] = sep;
copy_bytes(&mut fresh, headroom + need, &hs[start as usize..], 0, cur_len);
*hs = fresh;
headroom
}

// ============================================================================
// `l`
// ============================================================================
/// The `l` display of byte `b` in `dst[0..4]`: printable ASCII as itself (with `\` doubled), the
/// named escapes, and everything else as three octal digits. Returns how many bytes it wrote.
pub(crate) fn vm_list_form(b: u8, dst: &mut [u8]) -> u64 {
if b >= b' ' && b <= b'~' {
dst[0] = b;
if b == b'\\' {
dst[1] = b'\\';
return 2;
}
return 1;
}
dst[0] = b'\\';
if b == 7 {
dst[1] = b'a';
return 2;
}
if b == 8 {
dst[1] = b'b';
return 2;
}
if b == 12 {
dst[1] = b'f';
return 2;
}
if b == 10 {
dst[1] = b'n';
return 2;
}
if b == 13 {
dst[1] = b'r';
return 2;
}
if b == 9 {
dst[1] = b't';
return 2;
}
if b == 11 {
dst[1] = b'v';
return 2;
}
dst[1] = b'0' + b / 64;
dst[2] = b'0' + (b / 8) % 8;
dst[3] = b'0' + b % 8;
4
}

/// `l`: escaped, `$`-terminated pattern space, wrapped with a trailing `\` every `width` columns
/// (splitting an escape when the column limit falls inside one), exactly as GNU sed does.
pub(crate) fn vm_do_list(st: &mut VmState, width: u64) {
{ let sep = st.sep; vm_emit_sep_if_pending(&mut st.out, sep, &mut st.pending_sep) };
let total: u64 = st.ps.len() as u64;
let mut col: u64 = 0;
let mut form: [u8; 4] = [0u8; 4];
for i in st.ps_start..total {
let b: u8 = st.ps[i as usize];
let olen: u64 = vm_list_form(b, &mut form);
if width > 0 && col + olen >= width {
rt::push_byte(&mut st.out, b'\\');
rt::push_byte(&mut st.out, st.sep);
col = 0;
}
rt::push_bytes(&mut st.out, &form[..olen as usize]);
col += olen;
}
rt::push_byte(&mut st.out, b'$');
rt::push_byte(&mut st.out, st.sep);
}

// ============================================================================
// The cycle
// ============================================================================
/// Runs the program over the pattern space once, from `pc = 0`, and reports whether the run ends.
pub(crate) fn vm_exec_cycle(prog: &Program, st: &mut VmState, out: &mut OutWriter, wfiles: &mut WriteFileTable) -> Result<VmCycle, SedError> {
let code_len: u64 = prog.instrs.len() as u64;
let mut pc: u64 = 0;
let mut autoprint: bool = true;
let mut quitting: bool = false;
let mut quit_code: u8 = 0;
while pc < code_len {
let cur_pc: u64 = pc;
let inst: Instr = prog.instrs[pc as usize];
pc += 1;
let op: Op = inst.op;
let mk: MatchKind = vm_eval_addr(prog, st, out, inst.addr)?;
if st.broken_pipe {
return Ok(VmCycle::Finished);
}
if matches!(mk, MatchKind::No) {
// A failed address skips the command. A '{' is the one command that acts on failure:
// it jumps past its block. The range state was already advanced by address evaluation.
if let Op::JumpIfNo(target) = op {
pc = target as u64;
}
continue;
}
match op {
// Unreachable: a '{' whose address matched falls through into its block.
Op::JumpIfNo(..) => {},
Op::Subst(subst_id) => {
let sid: u64 = subst_id.raw as u64;
let re_idx: u64 = vm_resolve_regex(st, prog.substs[sid as usize].re)?;
if !st.regex_has_sub[re_idx as usize] {
st.regex_has_sub[re_idx as usize] = true;
if !st.posix && prog.regexes[re_idx as usize].num_groups < prog.substs[sid as usize].max_group {
return Err(make_error("invalid reference on `s' command's RHS"));
}
}
st.scratch.clear();
let hit: bool = apply_subst_on_slice(&prog.substs[sid as usize], &prog.regexes[re_idx as usize], re_idx, vm_ps_view(&st.ps, st.ps_start), &mut st.re_scratch, &mut st.scratch)?;
if hit {
vm_swap_scratch_into_ps(st);
st.subst_flag = true;
if prog.substs[sid as usize].print {
vm_emit_ps(st);
}
if let Some(wf) = prog.substs[sid as usize].write_file {
vm_write_ps_file(st, wfiles, wf)?;
}
}
},
Op::Translit(lut_id) => {
let lid: u64 = lut_id.raw as u64;
let total: u64 = st.ps.len() as u64;
for i in st.ps_start..total {
let b: u8 = st.ps[i as usize];
let mapped: u8 = prog.luts[lid as usize][b as u64 as usize];
st.ps[i as usize] = mapped;
}
},
Op::Delete => {
vm_ps_clear(st);
autoprint = false;
break;
},
Op::DeleteFirstLine => {
let total: u64 = st.ps.len() as u64;
let at: u64 = rt::bytes::find_byte(&st.ps, st.ps_start, total, st.sep);
if at < total {
st.ps_start = at + 1;
vm_buf_compact_half(&mut st.ps, &mut st.ps_start);
pc = 0;
if !vm_flush_if_due(st, out)? {
return Ok(VmCycle::Finished);
}
} else {
vm_ps_clear(st);
autoprint = false;
break;
}
},
Op::Print => {
vm_emit_ps(st);
},
Op::PrintFirstLine => {
vm_emit_first_line(st);
},
Op::Next => {
if !st.quiet {
vm_emit_ps(st);
}
if st.separate {
let last: bool = vm_is_last_line(st, out)?;
if st.broken_pipe {
return Ok(VmCycle::Finished);
}
if last {
autoprint = false;
break;
}
}
if !vm_read_cycle_line(prog, st, out)? {
autoprint = false;
break;
}
},
Op::NextAppend => {
if st.separate {
let last: bool = vm_is_last_line(st, out)?;
if st.broken_pipe {
return Ok(VmCycle::Finished);
}
if last {
if !st.posix && !st.quiet {
vm_emit_ps(st);
}
vm_flush_appends(prog, st);
autoprint = false;
break;
}
}
let res: LineReadResult = vm_read_record_raw(st, out)?;
if st.broken_pipe {
autoprint = false;
break;
}
if !res.has_line {
if !st.posix && !st.quiet {
vm_emit_ps(st);
}
vm_flush_appends(prog, st);
autoprint = false;
break;
}
vm_flush_appends(prog, st);
vm_apply_read_meta(st, res);
vm_buf_compact_half(&mut st.ps, &mut st.ps_start);
rt::push_byte(&mut st.ps, st.sep);
rt::push_bytes(&mut st.ps, &st.scratch);
},
Op::HoldCopy => {
vm_hs_set(&mut st.hs, vm_ps_view(&st.ps, st.ps_start));
st.hs_start = 0;
st.hs_chomped = st.ps_chomped;
},
Op::HoldAppend => {
vm_buf_compact_half(&mut st.hs, &mut st.hs_start);
{ let sep = st.sep; vm_hs_append(&mut st.hs, sep, vm_ps_view(&st.ps, st.ps_start)) };
st.hs_chomped = st.ps_chomped;
},
Op::GetCopy => {
vm_ps_clear(st);
rt::push_bytes(&mut st.ps, &st.hs[st.hs_start as usize..]);
st.ps_chomped = st.hs_chomped;
},
Op::GetAppend => {
// GNU's `G;h;d` on a stack script copies the whole growing hold space twice per
// line. When unaddressed `h` and a fold-eligible `d` follow this `G` and the `d`
// address already holds (the usual `$!d`), the three commands are one prepend (see
// `vm_addr_is_pure` for why probing `$` early is safe): the hold space
// becomes `ps + sep + hs`, the pattern space is discarded, and nothing is
// autoprinted — bit-for-bit what the three steps build, in O(ps.len) per line.
let mut folded: bool = false;
if pc + 1 < code_len {
let h: Instr = prog.instrs[pc as usize];
let del: Instr = prog.instrs[(pc + 1) as usize];
if matches!(h.op, Op::HoldCopy) && h.addr.is_unaddressed() && matches!(del.op, Op::Delete) && vm_addr_is_pure(del.addr) {
let dmk: MatchKind = vm_eval_addr(prog, st, out, del.addr)?;
if st.broken_pipe {
return Ok(VmCycle::Finished);
}
if !matches!(dmk, MatchKind::No) {
let new_start: u64 = { let start = st.hs_start; let data = vm_ps_view(&st.ps, st.ps_start); let sep = st.sep; vm_hs_prepend(&mut st.hs, start, data, sep) };
st.hs_start = new_start;
vm_ps_clear(st);
autoprint = false;
folded = true;
}
}
}
if folded {
break;
}
vm_buf_compact_half(&mut st.ps, &mut st.ps_start);
rt::push_byte(&mut st.ps, st.sep);
rt::push_bytes(&mut st.ps, &st.hs[st.hs_start as usize..]);
st.ps_chomped = st.hs_chomped;
},
Op::Exchange => {
// Both spaces carry their own start cursor, so `x` swaps buffers and cursors in
// O(1) without shifting any dead prefix or folded-in prepend headroom.
std::mem::swap(&mut st.ps, &mut st.hs);
let keep_start: u64 = st.ps_start;
st.ps_start = st.hs_start;
st.hs_start = keep_start;
let was: bool = st.ps_chomped;
st.ps_chomped = st.hs_chomped;
st.hs_chomped = was;
},
Op::LineNum => {
{ let sep = st.sep; vm_emit_sep_if_pending(&mut st.out, sep, &mut st.pending_sep) };
{ let x = st.line_num; rt::bytes::bytes_::push_u64(&mut st.out, x) };
rt::push_byte(&mut st.out, st.sep);
},
Op::List(width) => {
vm_do_list(st, width);
},
Op::Append(text) => {
if let Some(text_id) = text {
st.append_queue.push(AppendItem::Text(text_id));
} else {
st.append_queue.push(AppendItem::Empty);
}
},
Op::Insert(text) => {
if let Some(text_id) = text {
{ let item_4__ = &prog.texts[text_id.raw as u64 as usize]; let sep = st.sep; vm_emit_text(&mut st.out, item_4__, sep, &mut st.pending_sep) };
}
},
Op::Change(text) => {
if matches!(mk, MatchKind::End) {
if let Some(text_id) = text {
{ let item_5__ = &prog.texts[text_id.raw as u64 as usize]; let sep = st.sep; vm_emit_text(&mut st.out, item_5__, sep, &mut st.pending_sep) };
}
}
vm_ps_clear(st);
autoprint = false;
break;
},
Op::Quit(code) => {
if !st.quiet {
vm_emit_ps(st);
}
{ let sep = st.sep; vm_emit_sep_if_pending(&mut st.out, sep, &mut st.pending_sep) };
vm_flush_appends(prog, st);
quit_code = code;
quitting = true;
autoprint = false;
break;
},
Op::QuitSilent(code) => {
quit_code = code;
quitting = true;
autoprint = false;
break;
},
Op::ReadFile(path_id) => {
st.append_queue.push(AppendItem::ReadFile(path_id));
},
Op::ReadLine(rfile_id) => {
vm_ensure_rfile(prog, st, rfile_id);
st.append_queue.push(AppendItem::ReadLine(rfile_id));
},
Op::WriteFile(wfile_id) => {
vm_write_ps_file(st, wfiles, wfile_id)?;
},
Op::WriteFirstLine(wfile_id) => {
vm_write_first_file(st, wfiles, wfile_id)?;
},
Op::Branch(target) => {
if !vm_take_branch(target, cur_pc, &mut pc, st, out)? {
return Ok(VmCycle::Finished);
}
},
Op::TestBranch(target) => {
if st.subst_flag {
st.subst_flag = false;
if !vm_take_branch(target, cur_pc, &mut pc, st, out)? {
return Ok(VmCycle::Finished);
}
}
},
Op::TestFailBranch(target) => {
let was: bool = st.subst_flag;
st.subst_flag = false;
if !was {
if !vm_take_branch(target, cur_pc, &mut pc, st, out)? {
return Ok(VmCycle::Finished);
}
}
},
Op::FileName => {
{ let sep = st.sep; vm_emit_sep_if_pending(&mut st.out, sep, &mut st.pending_sep) };
rt::push_bytes(&mut st.out, &st.cur_name);
rt::push_byte(&mut st.out, st.sep);
},
Op::ClearPS => {
vm_ps_clear(st);
},
Op::Nop => {},
}
}
if quitting {
return Ok(VmCycle::Quit(quit_code));
}
if autoprint && !st.quiet {
vm_emit_ps(st);
}
if !st.broken_pipe {
vm_flush_appends(prog, st);
}
Ok(VmCycle::Continue)
}

/// One cycle: read a record, then run the program over it.
pub(crate) fn vm_step(prog: &Program, st: &mut VmState, out: &mut OutWriter, wfiles: &mut WriteFileTable) -> Result<VmCycle, SedError> {
if !vm_read_cycle_line(prog, st, out)? {
return Ok(VmCycle::Finished);
}
vm_exec_cycle(prog, st, out, wfiles)
}

/// Runs cycles until the run ends or stdout's pipe closes, flushing staged bytes per cycle under
/// `-u` and whenever `st.out` reaches `VM_FLUSH_MARK`.
pub(crate) fn vm_run_chunk(prog: &Program, st: &mut VmState, out: &mut OutWriter, wfiles: &mut WriteFileTable) -> Result<VmRunStatus, SedError> {
loop {
let cycle: VmCycle = vm_step(prog, st, out, wfiles)?;
match cycle {
VmCycle::Continue => {},
VmCycle::Finished => return Ok(VmRunStatus::Finished),
VmCycle::Quit(code) => return Ok(VmRunStatus::Quit(code)),
}
if !vm_flush_if_due(st, out)? {
return Ok(VmRunStatus::Finished);
}
}
}

// ============================================================================
// Drivers
// ============================================================================
/// State preserved across separate `-i` input files: pending `w` separators, the last
/// evaluated regex for `//`, and which `prog.regexes` slots are already subexpression-ready.
/// Mirrors GNU sed 4.9, which keeps regex and `w` state across `-i` files while constructing a
/// fresh per-file state for hold space, pattern space, line numbers, ranges, `t`, and queues.
#[derive(Debug)]
pub(crate) struct VmSharedState {
pub(crate) wpend: Vec<bool>,
pub(crate) last_regex: Option<RegexId>,
pub(crate) regex_has_sub: Vec<bool>,
}

/// Initializes shared cross-file VM state for `prog`.
pub(crate) fn vm_shared_new(prog: &Program) -> VmSharedState {
let mut regex_has_sub: Vec<bool> = vec![false; prog.regexes.len()];
for i in 0..prog.substs.len() as u64 {
if let Some(id) = prog.substs[i as usize].re {
let idx: u64 = id.raw as u64;
if idx < regex_has_sub.len() as u64 {
regex_has_sub[idx as usize] = true;
}
}
}
VmSharedState { wpend: vec![false; prog.write_files.len()], last_regex: None, regex_has_sub }
}

impl VmState {
/// Builds the machine: sizes the range and per-file tables from the program and takes `reader`
/// and `shared` over. Callers own the shared [[WriteFileTable]] and [[VmSharedState]] so `-i`
/// keeps `w` files and regex state across input files while resetting all per-file VM state.
pub(crate) fn new(prog: &Program, cfg: &CliConfig, reader: LineReader, out_is_stdout: bool, shared: VmSharedState) -> VmState {
let sep: u8 = sep_byte(cfg.sep);
let re_scratch: RegexScratch = RegexScratch::for_program(prog);
let nr: u64 = prog.read_line_files.len() as u64;
let mut rbufs: Vec<Bytes> = Vec::with_capacity(nr as usize);
let rpos: Vec<u64> = vec![0; nr as usize];
let rloaded: Vec<bool> = vec![false; nr as usize];
for _i in 0..nr {
rbufs.push(Bytes::new());
}
let nslots: u64 = prog.num_range_slots as u64;
let range_states: Vec<RangeState> = vec![RangeState { active: false, end_line: 0, hit_zero: false }; nslots as usize];
let VmSharedState { wpend, last_regex, regex_has_sub } = shared;
VmState { sep, separate: matches!(cfg.mode, RunMode::Separate), posix: cfg.posix, quiet: prog.quiet || cfg.quiet, unbuffered: matches!(cfg.buffering, Buffering::Unbuffered), broken_pipe: false, out_is_stdout, reader, re_scratch, ps: Bytes::with_capacity(IO_BUF_CAP as usize), ps_start: 0, hs: Bytes::new(), hs_start: 0, hs_chomped: false, scratch: Bytes::new(), out: Bytes::with_capacity(IO_BUF_CAP as usize), range_states, append_queue: Vec::new(), wpend, rbufs, rpos, rloaded, last_regex, regex_has_sub, subst_flag: false, line_num: 0, ps_chomped: false, pending_sep: false, cur_name: Bytes::new(), cur_file_idx: None }
}
}

/// Closes `st`'s input reader, returning `(had_error, shared)` so callers can carry pending `w`
/// separators and regex state across `-i` input files (and restore `shared` on error exits too).
pub(crate) fn vm_finish(st: VmState) -> (bool, VmSharedState) {
let had_io_error: bool = st.reader.had_error;
let VmState { reader, wpend, last_regex, regex_has_sub, .. } = st;
reader.close();
(had_io_error, VmSharedState { wpend, last_regex, regex_has_sub })
}

/// Runs `prog` over `files` (standard input when empty) into `out`, writing `w`/`W`/`s///w`
/// commands to the caller-owned `wfiles` table and restoring `shared` on every exit.
pub(crate) fn run_vm_with(prog: &Program, cfg: &CliConfig, files: &[Str], out: &mut OutWriter, wfiles: &mut WriteFileTable, shared: &mut VmSharedState) -> Result<StreamResult, SedError> {
let mut reader: LineReader = LineReader::new(files, cfg.sep, cfg.mode);
reader.unbuffered = matches!(cfg.buffering, Buffering::Unbuffered);
let cur_shared: VmSharedState = std::mem::replace(shared, VmSharedState { wpend: Vec::new(), last_regex: None, regex_has_sub: Vec::new() });
let mut st: VmState = VmState::new(prog, cfg, reader, out.is_stdout(), cur_shared);
let loop_res: Result<(u8, bool, WriteStatus), SedError> = match 'try_9: {
let (exit_code, did_quit): (u8, bool) = match match vm_run_chunk(prog, &mut st, out, wfiles) { Ok(v) => v, Err(e) => break 'try_9 Err(e) } {
VmRunStatus::Finished => (0, false),
VmRunStatus::Quit(code) => (code, true),
};
let tail: WriteStatus = match out.write_bytes(&st.out) { Ok(v) => v, Err(e) => break 'try_9 Err(e) };
st.out.clear();
let flushed: WriteStatus = match out.flush() { Ok(v) => v, Err(e) => break 'try_9 Err(e) };
let status: WriteStatus = if st.broken_pipe || matches!(tail, WriteStatus::BrokenPipe) || matches!(flushed, WriteStatus::BrokenPipe) {
WriteStatus::BrokenPipe
} else {
WriteStatus::Ok
};
Ok(Ok((exit_code, did_quit, status)))
} { Ok(v) => v, Err(e) => Err(e), };
match &loop_res {
Err(err) => {
let (_, next_shared) = vm_finish(st);
*shared = next_shared;
Err(err.clone())
},
Ok((exit_code, did_quit, tail)) => {
let (had_io_error, next_shared) = vm_finish(st);
*shared = next_shared;
if matches!(*tail, WriteStatus::BrokenPipe) {
return Ok(StreamResult { code: 0, had_io_error, quit: *did_quit });
}
let code: u8 = if *exit_code == 0 && had_io_error {
2
} else {
*exit_code
};
Ok(StreamResult { code, had_io_error, quit: *did_quit })
},
}
}

/// Runs `prog` over `files` (standard input when empty) into `out`, opening and closing every `w`
/// file once for the whole stream.
pub(crate) fn run_vm(prog: &Program, cfg: &CliConfig, files: &[Str], out: &mut OutWriter) -> Result<StreamResult, SedError> {
let mut wfiles: WriteFileTable = WriteFileTable::open_all(&prog.write_files, cfg.buffering)?;
let mut shared: VmSharedState = vm_shared_new(prog);
let res: Result<StreamResult, SedError> = match 'try_10: {
Ok(Ok(match run_vm_with(prog, cfg, files, out, &mut wfiles, &mut shared) { Ok(v) => v, Err(e) => break 'try_10 Err(e) }))
} { Ok(v) => v, Err(e) => Err(e), };
match &res {
Err(err) => {
wfiles.close_quiet();
Err(err.clone())
},
Ok(sr) => {
wfiles.flush_and_close()?;
Ok(*sr)
},
}
}

/// Runs `prog` over one in-memory stream, appending the output to `out_bytes` (for tests).
pub(crate) fn run_vm_bytes(prog: &Program, cfg: &CliConfig, input: &[u8], out_bytes: &mut Bytes) -> Result<u8, SedError> {
{
let _layer_12 = NullSedHost::provide();

let mut wfiles: WriteFileTable = WriteFileTable::open_all(&prog.write_files, cfg.buffering)?;
let shared: VmSharedState = vm_shared_new(prog);
let mut out: OutWriter = out_writer_buffer();
let reader: LineReader = line_reader_from_bytes(input, cfg.sep);
let mut st: VmState = VmState::new(prog, cfg, reader, true, shared);
let loop_res: Result<u8, SedError> = match 'try_11: {
let exit_code: u8 = match match vm_run_chunk(prog, &mut st, &mut out, &mut wfiles) { Ok(v) => v, Err(e) => break 'try_11 Err(e) } {
VmRunStatus::Finished => 0,
VmRunStatus::Quit(code) => code,
};
let _ = match out.write_bytes(&st.out) { Ok(v) => v, Err(e) => break 'try_11 Err(e) };
st.out.clear();
Ok(Ok(exit_code))
} { Ok(v) => v, Err(e) => Err(e), };
match &loop_res {
Err(err) => {
let _ = vm_finish(st);
out.close_quiet();
wfiles.close_quiet();
Err(err.clone())
},
Ok(exit_code) => {
out_writer_drain_into(&mut out, out_bytes);
out.close_quiet();
let _ = vm_finish(st);
wfiles.flush_and_close()?;
Ok(*exit_code)
},
}
}
}
