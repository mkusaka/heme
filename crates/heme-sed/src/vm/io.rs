//! `apps/bsed/vm/io.blood`.
use crate::*;

// ============================================================================
// Input
// ============================================================================
/// Marks every range state unstarted, as `-s` does when a new file begins.
pub(crate) fn vm_reset_ranges(ranges: &mut Vec<RangeState>) {
let n: u64 = ranges.len() as u64;
for i in 0..n {
ranges[i as usize] = RangeState { active: false, end_line: 0, hit_zero: false };
}
}

/// Rewinds the `R` cursors, as `-s` does when a new file begins.
pub(crate) fn vm_rewind_rfiles(st: &mut VmState) {
let n: u64 = st.rpos.len() as u64;
for i in 0..n {
st.rpos[i as usize] = 0;
}
}

/// Copies the current input file's name for `F`, falling back to `-` for standard input.
pub(crate) fn vm_set_cur_name(st: &mut VmState, file_idx: u64) {
st.cur_name.clear();
if file_idx < st.reader.files.len() as u64 {
let path = &st.reader.files[file_idx as usize];
rt::push_bytes(&mut st.cur_name, path.as_bytes());
return;
}
rt::push_bytes(&mut st.cur_name, "-".as_bytes());
}

/// Writes any staged stdout bytes to `out`, latching `st.broken_pipe` on a closed pipe.
/// Answers `false` once stdout's pipe is broken so callers stop without reading further input.
pub(crate) fn vm_flush_out(st: &mut VmState, out: &mut OutWriter) -> Result<bool, SedError> {
if st.out.is_empty() {
return Ok(!st.broken_pipe);
}
let status: WriteStatus = out.write_bytes(&st.out)?;
st.out.clear();
if matches!(status, WriteStatus::BrokenPipe) {
st.broken_pipe = true;
return Ok(false);
}
Ok(true)
}

/// Flushes staged output whenever `-u` is active or `st.out` reaches `VM_FLUSH_MARK` (before a
/// potentially blocking read, at cycle end, or on backward jumps / `D` restarts), stopping on
/// `BrokenPipe`.
pub(crate) fn vm_flush_if_due(st: &mut VmState, out: &mut OutWriter) -> Result<bool, SedError> {
if st.broken_pipe {
return Ok(false);
}
if st.out.is_empty() {
return Ok(true);
}
if !st.unbuffered && (st.out.len() as u64) < VM_FLUSH_MARK {
return Ok(true);
}
vm_flush_out(st, out)
}

/// Transfers control to `target`, flushing staged output on backward jumps so loops without reads
/// honour `-u`, `VM_FLUSH_MARK`, and `BrokenPipe`.
pub(crate) fn vm_take_branch(target: u32, cur_pc: u64, pc: &mut u64, st: &mut VmState, out: &mut OutWriter) -> Result<bool, SedError> {
let next_pc: u64 = target as u64;
*pc = next_pc;
if next_pc <= cur_pc {
return vm_flush_if_due(st, out);
}
Ok(true)
}

pub(crate) fn vm_read_record_raw(st: &mut VmState, out: &mut OutWriter) -> Result<LineReadResult, SedError> {
if !vm_flush_if_due(st, out)? {
return Ok(LineReadResult { has_line: false, chomped: false, file_idx: 0 });
}
st.scratch.clear();
st.reader.next_line(&mut st.scratch)
}

/// Reports whether the current record is the last line of the stream (or of the current file under
/// `-s`), probing the reader only when the answer is not already known without I/O. Flushes due
/// output before any read or file open, and refreshes `st.cur_name` for `F` when probing advances
/// to a later file (matching GNU sed 4.9); callers must check `st.broken_pipe` before continuing.
pub(crate) fn vm_is_last_line(st: &mut VmState, out: &mut OutWriter) -> Result<bool, SedError> {
if let Some(at_end) = line_reader_known_end(&st.reader) {
return Ok(at_end);
}
if !vm_flush_if_due(st, out)? {
return Ok(false);
}
let prev_file: u64 = st.reader.cur_file;
let at_end: bool = line_reader_at_end(&mut st.reader)?;
let next_file: u64 = st.reader.cur_file;
let nfiles: u64 = st.reader.files.len() as u64;
if next_file != prev_file && nfiles > 0 {
// Skipping an unreadable trailing file leaves `cur_file == nfiles`; keep that last name.
let name_idx: u64 = if next_file < nfiles {
next_file
} else {
nfiles - 1
};
vm_set_cur_name(st, name_idx);
}
Ok(at_end)
}

pub(crate) fn vm_apply_read_meta(st: &mut VmState, res: LineReadResult) {
let changed_file: bool = match st.cur_file_idx {
Some(idx) => res.file_idx != idx,
None => true,
};
if changed_file {
st.cur_file_idx = Some(res.file_idx);
vm_set_cur_name(st, res.file_idx);
if st.separate {
st.line_num = 0;
st.hs.clear();
st.hs_start = 0;
st.hs_chomped = false;
vm_reset_ranges(&mut st.range_states);
vm_rewind_rfiles(st);
}
}
st.line_num += 1;
st.ps_chomped = res.chomped;
st.subst_flag = false;
}

/// Reads the next record into `scratch`, flushing queued `a`/`r`/`R` output first, and updates the
/// line number, the chomped flag, the substitution flag and any `-s` reset.
pub(crate) fn vm_read_record(prog: &Program, st: &mut VmState, out: &mut OutWriter) -> Result<bool, SedError> {
vm_flush_appends(prog, st);
let res: LineReadResult = vm_read_record_raw(st, out)?;
if !res.has_line {
return Ok(false);
}
vm_apply_read_meta(st, res);
Ok(true)
}

/// Moves `scratch` into the pattern space and hands the old buffer back to `scratch`, cleared.
pub(crate) fn vm_swap_scratch_into_ps(st: &mut VmState) {
let old: Bytes = std::mem::take(&mut st.ps);
st.ps = std::mem::take(&mut st.scratch);
st.ps_start = 0;
st.scratch = old;
st.scratch.clear();
}

/// Reads the first record of a cycle into the pattern space.
pub(crate) fn vm_read_cycle_line(prog: &Program, st: &mut VmState, out: &mut OutWriter) -> Result<bool, SedError> {
if !vm_read_record(prog, st, out)? {
return Ok(false);
}
vm_swap_scratch_into_ps(st);
Ok(true)
}

// ============================================================================
// Queued `a` / `r` / `R` output
// ============================================================================
/// Loads an `R` file's text once, silently treating a missing file as empty.
pub(crate) fn vm_ensure_rfile(prog: &Program, st: &mut VmState, rfile_id: ReadLineFileId) {
let i: u64 = rfile_id.raw as u64;
if i >= st.rloaded.len() as u64 || st.rloaded[i as usize] {
return;
}
st.rloaded[i as usize] = true;
let _ok = read_file_bytes(&prog.read_line_files[i as usize], &mut st.rbufs[i as usize]);
}

/// Writes the next line of an `R` file, verbatim: its separator only when the file had one there.
pub(crate) fn vm_emit_r_line(st: &mut VmState, rfile_id: ReadLineFileId) {
let i: u64 = rfile_id.raw as u64;
if i >= st.rbufs.len() as u64 {
return;
}
let total: u64 = st.rbufs[i as usize].len() as u64;
let pos: u64 = st.rpos[i as usize];
if pos >= total {
return;
}
{ let sep = st.sep; vm_emit_sep_if_pending(&mut st.out, sep, &mut st.pending_sep) };
let at: u64 = rt::bytes::find_byte(&st.rbufs[i as usize], pos, total, st.sep);
if at < total {
rt::push_bytes(&mut st.out, &st.rbufs[i as usize][pos as usize..at as usize]);
rt::push_byte(&mut st.out, st.sep);
st.rpos[i as usize] = at + 1;
} else {
rt::push_bytes(&mut st.out, &st.rbufs[i as usize][pos as usize..total as usize]);
st.rpos[i as usize] = total;
}
}

/// Writes and releases the append queue. `a` and `r` settle any owed separator unconditionally
/// (even when `r` reads an empty or missing file), while `R` settles it only when a line is read,
/// matching GNU sed 4.9.
pub(crate) fn vm_flush_appends(prog: &Program, st: &mut VmState) {
if st.append_queue.is_empty() {
return;
}
let n: u64 = st.append_queue.len() as u64;
for i in 0..n {
let item: AppendItem = st.append_queue[i as usize];
match item {
AppendItem::Empty => {
{ let sep = st.sep; vm_emit_sep_if_pending(&mut st.out, sep, &mut st.pending_sep) };
},
AppendItem::Text(text_id) => {
{ let sep = st.sep; vm_emit_sep_if_pending(&mut st.out, sep, &mut st.pending_sep) };
rt::push_bytes(&mut st.out, &prog.texts[text_id.raw as u64 as usize]);
// GNU sed keeps the script newline on queued append text even under -z.
rt::push_byte(&mut st.out, b'\n');
},
AppendItem::ReadFile(path_id) => {
{ let sep = st.sep; vm_emit_sep_if_pending(&mut st.out, sep, &mut st.pending_sep) };
let mut rbuf = Bytes::new();
let _ok = read_file_bytes(&prog.read_files[path_id.raw as u64 as usize], &mut rbuf);
rt::push_bytes(&mut st.out, &rbuf);
},
AppendItem::ReadLine(rfile_id) => {
vm_emit_r_line(st, rfile_id);
},
}
}
st.append_queue.clear();
}

// ============================================================================
// `w` / `W` files
// ============================================================================
/// Pays a `w` file's owed separator, if its last record was chomped.
pub(crate) fn vm_flush_wpending(st: &mut VmState, wfiles: &mut WriteFileTable, wfile_id: WriteFileId) -> Result<(), SedError> {
let i: u64 = wfile_id.raw as u64;
if st.wpend[i as usize] {
st.wpend[i as usize] = false;
wfiles.write_line(wfile_id, b"", Some(st.sep))?;
};
Ok(())
}

/// `w`: writes the pattern space to a `w` file with its separator when the record had one.
pub(crate) fn vm_write_ps_file(st: &mut VmState, wfiles: &mut WriteFileTable, wfile_id: WriteFileId) -> Result<(), SedError> {
if st.out_is_stdout && wfiles.is_stdout(wfile_id) {
vm_emit_ps(st);
return Ok(());
}
let add_sep: bool = !st.ps_chomped;
vm_flush_wpending(st, wfiles, wfile_id)?;
let sep: Option<u8> = if add_sep {
Some(st.sep)
} else {
None
};
wfiles.write_line(wfile_id, vm_ps_view(&st.ps, st.ps_start), sep)?;
if !add_sep {
st.wpend[wfile_id.raw as u64 as usize] = true;
};
Ok(())
}

/// `W`: writes the first line of the pattern space to a `w` file.
pub(crate) fn vm_write_first_file(st: &mut VmState, wfiles: &mut WriteFileTable, wfile_id: WriteFileId) -> Result<(), SedError> {
if st.out_is_stdout && wfiles.is_stdout(wfile_id) {
vm_emit_first_line(st);
return Ok(());
}
let start: u64 = st.ps_start;
let total: u64 = st.ps.len() as u64;
let at: u64 = rt::bytes::find_byte(&st.ps, start, total, st.sep);
let found: bool = at < total;
let end: u64 = if found {
at
} else {
total
};
let add_sep: bool = found || !st.ps_chomped;
vm_flush_wpending(st, wfiles, wfile_id)?;
let sep: Option<u8> = if add_sep {
Some(st.sep)
} else {
None
};
wfiles.write_line(wfile_id, &st.ps[start as usize..end as usize], sep)?;
if !add_sep {
st.wpend[wfile_id.raw as u64 as usize] = true;
};
Ok(())
}
