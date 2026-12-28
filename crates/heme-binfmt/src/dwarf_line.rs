//! `pkg/binfmt/dwarf_line.blood`.
use crate::*;

/// The first byte of an extended opcode, which carries its own length.
pub const DW_LNS_EXTENDED: u8 = 0;

/// Appends a row from the registers.
pub const DW_LNS_COPY: u8 = 1;

/// Advances the address by a ULEB128 count of instructions.
pub const DW_LNS_ADVANCE_PC: u8 = 2;

/// Advances the line by an SLEB128 delta.
pub const DW_LNS_ADVANCE_LINE: u8 = 3;

/// Sets the file register to a ULEB128 index.
pub const DW_LNS_SET_FILE: u8 = 4;

/// Sets the column register to a ULEB128 value.
pub const DW_LNS_SET_COLUMN: u8 = 5;

/// Flips the `is_stmt` register.
pub const DW_LNS_NEGATE_STMT: u8 = 6;

/// Advances the address by what special opcode 255 would, appending no row.
pub const DW_LNS_CONST_ADD_PC: u8 = 8;

/// Advances the address by one unscaled little-endian `u16`.
pub const DW_LNS_FIXED_ADVANCE_PC: u8 = 9;

/// Ends a sequence: appends its closing row and resets the registers.
pub const DW_LNE_END_SEQUENCE: u8 = 1;

/// Sets the address register to a relocated target address.
pub const DW_LNE_SET_ADDRESS: u8 = 2;

/// Appends a file entry to the line program's file table (DWARF 4 §6.2.5.3).
pub(crate) const DW_LNE_DEFINE_FILE: u8 = 3;

/// The longest directory or file name a header entry may carry.
pub const LINE_NAME_MAX: u64 = 4096;

/// One file a line program names: its name, and the 1-based `include_directories` entry it sits
/// in (`0` is the compile unit's own directory).
#[derive(Clone, Debug)]
pub struct LineFile {
pub name: Str,
pub dir: u64,
}

/// One row of the line-number matrix: the first address of a run of instructions and the source
/// position they were compiled from. `end_sequence` marks the first address past a contiguous
/// block of code; its position is not a source location.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LineRow {
pub address: u64,
pub file: u64,
pub line: u64,
pub column: u64,
pub is_stmt: bool,
pub end_sequence: bool,
}
rt::shown_piece!(LineRow);
impl std::fmt::Display for LineRow {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "LineRow {{ address: {}, file: {}, line: {}, column: {}, is_stmt: {}, end_sequence: {} }}", self.address, self.file, self.line, self.column, self.is_stmt, self.end_sequence)
}
}

/// One compile unit's line-number program: its header tables and every row its opcodes append,
/// in program order. `breaks` indexes rows whose live run an address reset ended without
/// `DW_LNE_end_sequence`, so a lookup never extends them across the gap that follows.
#[derive(Clone, Debug)]
pub struct LineProgram {
pub version: u16,
pub include_dirs: Vec<Str>,
pub files: Vec<LineFile>,
pub rows: Vec<LineRow>,
pub breaks: Vec<u64>,
/// Internal flag set by `parse_one_line_program` when `rows` addresses are monotonically
/// non-decreasing, enabling O(log N) lookup in `line_for_address` when `breaks` is empty.
pub(crate) rows_monotonic: bool,
pub(crate) breaks_checked: bool,
}

/// The source position an address resolves to.
#[derive(Clone, Debug)]
pub struct LineHit {
pub path: Str,
pub line: u64,
pub column: u64,
}

/// Decodes every line-number program in `section` (`.debug_line` or `__DWARF,__debug_line`), one
/// per compile unit, or `None` when any unit is truncated, 64-bit or outside versions 2 to 4.
pub fn parse_debug_line(section: &[u8]) -> Option<Vec<LineProgram>> {
let mut out: Vec<LineProgram> = Vec::new();
let mut at: u64 = 0;
while at < section.len() as u64 {
let unit_len: u64 = u32_le(section, at)? as u64;
// `0xFFFF_FFF0` and above are reserved; `0xFFFF_FFFF` opens the 64-bit format.
if unit_len >= 0xFFFF_FFF0 {
return None;
}
let unit = span(section, at + 4, unit_len)?;
out.push(parse_line_program(unit)?);
at = at + 4 + unit_len;
}
Some(out)
}

/// A header's `line_base`: one signed byte.
pub(crate) fn line_signed_byte(b: u8) -> i64 {
if b >= 128 {
b as i64 - 256
} else {
b as i64
}
}

/// The line a row carries. A line the program drove below zero has no source position.
pub(crate) fn line_number(line: i64) -> u64 {
if line < 0 {
0
} else {
line as u64
}
}

/// Whether `DW_LNE_set_address` gives a discarded-section tombstone rather than code: ld.lld
/// writes zero for a dead `.debug_line` relocation by default, or the address-width all-ones
/// value when asked for it, and address zero maps no code either.
pub(crate) fn line_tombstone(address: u64) -> bool {
address == 0 || address == 0xFFFF_FFFF || address == 0xFFFF_FFFF_FFFF_FFFF
}

/// Decodes one program. `unit` is the unit past its `unit_length`: the version, the header and
/// the opcodes that run the state machine from its initial registers to the last sequence's end.
pub fn parse_line_program(unit: &[u8]) -> Option<LineProgram> {
let mut c = SpanCursor::new(unit);
let version: u16 = c.read_u16_le()?;
if version < 2 || version > 4 {
return None;
}
let header_len: u64 = c.read_u32_le()? as u64;
let program_at: u64 = checked_add(c.offset(), header_len)?;
if program_at > unit.len() as u64 {
return None;
}
let min_inst: u64 = c.read_u8()? as u64;
// Version 4 added `maximum_operations_per_instruction`; only scalar targets (1) are supported.
if version >= 4 {
let max_ops: u8 = c.read_u8()?;
if max_ops != 1 {
return None;
}
}
let default_is_stmt: bool = c.read_u8()? != 0;
let line_base: i64 = line_signed_byte(c.read_u8()?);
let line_range: u64 = c.read_u8()? as u64;
let opcode_base: u8 = c.read_u8()?;
if line_range == 0 || opcode_base == 0 {
return None;
}
let mut lengths: Vec<u8> = Vec::with_capacity((opcode_base - 1) as u64 as usize);
let mut op_i: u8 = 1;
while op_i < opcode_base {
lengths.push(c.read_u8()?);
op_i += 1;
}
let mut include_dirs: Vec<Str> = Vec::new();
loop {
let dir: Str = c.read_cstr(LINE_NAME_MAX + 1)?;
if dir.is_empty() {
break;
}
include_dirs.push(dir);
}
let mut files: Vec<LineFile> = Vec::new();
loop {
let name: Str = c.read_cstr(LINE_NAME_MAX + 1)?;
if name.is_empty() {
break;
}
let dir: u64 = read_uleb128(&mut c)?;
let _ = read_uleb128(&mut c)?;
let _ = read_uleb128(&mut c)?;
files.push(LineFile { name, dir });
}
if c.offset() > program_at {
return None;
}
let mut p = SpanCursor::new(unit);
if !p.seek(program_at) {
return None;
}
let rem_prog: u64 = p.remaining();
let mut rows: Vec<LineRow> = Vec::with_capacity((if rem_prog >= 64 {
(rem_prog / 2 + 1).min(65536)
} else {
0
}) as usize);
let mut breaks: Vec<u64> = Vec::new();
let mut address: u64 = 0;
let mut file: u64 = 1;
let mut line: i64 = 1;
let mut column: u64 = 0;
let mut is_stmt: bool = default_is_stmt;
let mut dead: bool = false;
let mut mono: bool = true;
let mut prev_addr: u64 = 0;
let lr_recip: u64 = (65536 + line_range - 1) / line_range;
let const_addr_adv: u64 = ((255 - opcode_base) as u64 / line_range).wrapping_mul(min_inst);
while !p.at_end() {
let op: u8 = p.read_u8()?;
if op >= opcode_base {
// A special opcode advances the address and the line together, then appends a row.
let adjusted: u64 = (op - opcode_base) as u64;
let q: u64 = (adjusted * lr_recip) >> 16u64;
let r: u64 = adjusted - q * line_range;
address = address.wrapping_add(q.wrapping_mul(min_inst));
line = line.wrapping_add(line_base + r as i64);
if !dead {
if address < prev_addr {
mono = false;
}
prev_addr = address;
rows.push(LineRow { address, file, line: line_number(line), column, is_stmt, end_sequence: false });
}
} else if op == DW_LNS_EXTENDED {
let len: u64 = read_uleb128(&mut p)?;
if len == 0 || len > p.remaining() {
return None;
}
let next: u64 = p.offset() + len;
let sub: u8 = p.read_u8()?;
if sub == DW_LNE_END_SEQUENCE {
if !dead {
if address < prev_addr {
mono = false;
}
prev_addr = address;
rows.push(LineRow { address, file, line: line_number(line), column, is_stmt, end_sequence: true });
}
address = 0;
file = 1;
line = 1;
column = 0;
is_stmt = default_is_stmt;
dead = false;
} else if sub == DW_LNE_SET_ADDRESS {
// A SET_ADDRESS without an end_sequence closes any live row it interrupts.
if !dead && !rows.is_empty() && !rows[rows.len() - 1].end_sequence && (breaks.is_empty() || breaks[breaks.len() - 1] != rows.len() as u64 - 1) {
breaks.push(rows.len() as u64 - 1);
}
if len == 9 {
address = p.read_u64_le()?;
} else if len == 5 {
address = p.read_u32_le()? as u64;
} else {
return None;
}
dead = line_tombstone(address);
} else if sub == DW_LNE_DEFINE_FILE {
let name: Str = p.read_cstr(LINE_NAME_MAX + 1)?;
let dir: u64 = read_uleb128(&mut p)?;
let _ = read_uleb128(&mut p)?;
let _ = read_uleb128(&mut p)?;
if p.offset() > next {
return None;
}
files.push(LineFile { name, dir });
}
// `DW_LNE_set_discriminator` and vendor opcodes move no
// register a row carries: their length says where the next opcode starts.
if !p.seek(next) {
return None;
}
} else if op == DW_LNS_COPY {
if !dead {
if address < prev_addr {
mono = false;
}
prev_addr = address;
rows.push(LineRow { address, file, line: line_number(line), column, is_stmt, end_sequence: false });
}
} else if op == DW_LNS_ADVANCE_PC {
address = address.wrapping_add(read_uleb128(&mut p)?.wrapping_mul(min_inst));
} else if op == DW_LNS_ADVANCE_LINE {
line = line.wrapping_add(read_sleb128(&mut p)?);
} else if op == DW_LNS_SET_FILE {
file = read_uleb128(&mut p)?;
} else if op == DW_LNS_SET_COLUMN {
column = read_uleb128(&mut p)?;
} else if op == DW_LNS_NEGATE_STMT {
is_stmt = !is_stmt;
} else if op == DW_LNS_CONST_ADD_PC {
address = address.wrapping_add(const_addr_adv);
} else if op == DW_LNS_FIXED_ADVANCE_PC {
address = address.wrapping_add(p.read_u16_le()? as u64);
} else {
// `set_basic_block`, `set_prologue_end`, `set_epilogue_begin`, `set_isa` and any
// opcode a later producer adds: skip the ULEB128 operands the header declares.
let operands: u8 = lengths[(op - 1) as u64 as usize];
let mut k: u8 = 0;
while k < operands {
let _ = read_uleb128(&mut p)?;
k += 1;
}
}
}
// `breaks` only receives strictly increasing `rows.len() - 1` indices above, so it is sorted.
Some(LineProgram { version, include_dirs, files, rows, breaks, rows_monotonic: mono, breaks_checked: true })
}

/// First index in strictly sorted `breaks` with `breaks[i] >= target` (or `breaks.len`).
pub(crate) fn breaks_lower_bound(breaks: &[u64], target: u64) -> u64 {
let mut lo: u64 = 0;
let mut hi: u64 = breaks.len() as u64;
while lo < hi {
let mid: u64 = lo + (hi - lo) / 2;
if breaks[mid as usize] < target {
lo = mid + 1;
} else {
hi = mid;
}
}
lo
}

impl LineProgram {
/// The path of file `index` (1-based, as a row's `file` register names it): its include
/// directory joined to its name, or the bare name when it sits in the compile unit's own
/// directory or is already absolute.
pub fn file_path(&self, index: u64) -> Option<Str> {
if index == 0 || index > self.files.len() as u64 {
return None;
}
let name = &self.files[(index - 1) as usize].name;
let dir_idx: u64 = self.files[(index - 1) as usize].dir;
if dir_idx == 0 || dir_idx > self.include_dirs.len() as u64 || name.starts_with("/") {
return Some(rt::owned(&name));
}
let dir = &self.include_dirs[(dir_idx - 1) as usize];
Some(rt::text(&[&dir, &"/", &name]))
}
}

/// The source position of `address`: the row that opens the run of instructions holding it, in
/// whichever program's sequence covers it. Of several rows at one address the last is the
/// position, as every DWARF consumer reads it. `None` when no sequence covers the address.
pub fn line_for_address(programs: &Vec<LineProgram>, address: u64) -> Option<LineHit> {
let mut pi: u64 = 0;
while pi < programs.len() as u64 {
let n: u64 = programs[pi as usize].rows.len() as u64;
if n == 0 {
pi += 1;
continue;
}
let raw_breaks = &programs[pi as usize].breaks;
if programs[pi as usize].rows_monotonic {
// Find upper_bound of `address` (first row with address > target).
let mut lo: u64 = 0;
let mut hi: u64 = n;
while lo < hi {
let mid: u64 = lo + (hi - lo) / 2;
if programs[pi as usize].rows[mid as usize].address <= address {
lo = mid + 1;
} else {
hi = mid;
}
}
if lo > 0 {
let idx: u64 = lo - 1;
let row: LineRow = programs[pi as usize].rows[idx as usize];
if raw_breaks.is_empty() {
if !row.end_sequence && (idx + 1 < n || address == row.address) {
return Some(LineHit { path: programs[pi as usize].file_path(row.file)?, line: row.line, column: row.column });
}
} else if row.address == address {
// Since `lo` is upper_bound, `idx` is the last row at `address` and covers it
// (either final row or strictly below `rows[idx + 1].address`).
if !row.end_sequence {
return Some(LineHit { path: programs[pi as usize].file_path(row.file)?, line: row.line, column: row.column });
}
// Otherwise an earlier tied row covers `address` iff it is live and broken.
// Find lower_bound in O(log n), then walk backwards from lower_bound(idx) in sorted `raw_breaks`.
let mut fl: u64 = 0;
let mut fh: u64 = idx;
while fl < fh {
let mid: u64 = fl + (fh - fl) / 2;
if programs[pi as usize].rows[mid as usize].address < address {
fl = mid + 1;
} else {
fh = mid;
}
}
let mut best: u64 = n;
let mut bi: u64 = breaks_lower_bound(raw_breaks, idx);
while bi > 0 {
bi -= 1;
let b: u64 = raw_breaks[bi as usize];
if b < fl {
break;
}
if !programs[pi as usize].rows[b as usize].end_sequence {
best = b;
break;
}
}
if best < n {
let brow: LineRow = programs[pi as usize].rows[best as usize];
return Some(LineHit { path: programs[pi as usize].file_path(brow.file)?, line: brow.line, column: brow.column });
}
} else if idx + 1 < n && !row.end_sequence {
// Strictly below `address`: covers iff not broken at `idx`.
let bi: u64 = breaks_lower_bound(raw_breaks, idx);
if bi >= raw_breaks.len() as u64 || raw_breaks[bi as usize] != idx {
return Some(LineHit { path: programs[pi as usize].file_path(row.file)?, line: row.line, column: row.column });
}
}
}
pi += 1;
continue;
}
let mut sorted_breaks: Vec<u64> = Vec::new();
let mut use_tmp: bool = false;
if !programs[pi as usize].breaks_checked {
let mut increasing: bool = true;
let mut j: u64 = 1;
while j < raw_breaks.len() as u64 {
if raw_breaks[j as usize] < raw_breaks[(j - 1) as usize] {
increasing = false;
break;
}
j += 1;
}
if !increasing {
let mut copy: Vec<u64> = rt::clone_vec(&programs[pi as usize].breaks);
rt::vec_::sort_u64(&mut copy);
sorted_breaks = copy;
use_tmp = true;
}
}
let br = if use_tmp {
&sorted_breaks[..]
} else {
raw_breaks
};
let mut bi: u64 = br.len() as u64;
let mut i: u64 = n;
while i > 0 {
i -= 1;
while bi > 0 && br[(bi - 1) as usize] > i {
bi -= 1;
}
let broken: bool = bi > 0 && br[(bi - 1) as usize] == i;
let row: LineRow = programs[pi as usize].rows[i as usize];
// An interrupted run has no high_pc of its own: its row answers only its own address.
// The final row has no successor to bound a run either, so it answers its own address.
let covers: bool = if broken || i + 1 == n {
address == row.address
} else {
row.address <= address && address < programs[pi as usize].rows[(i + 1) as usize].address
};
// Later rows at the same address are the position, including after a tombstone, so the
// first live covering row walking backwards is the answer.
if !row.end_sequence && covers {
return Some(LineHit { path: programs[pi as usize].file_path(row.file)?, line: row.line, column: row.column });
}
}
pi += 1;
}
None
}
