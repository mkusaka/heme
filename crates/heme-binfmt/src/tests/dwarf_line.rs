//! `pkg/binfmt/dwarf_line_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_binfmt_audit::*;
#[allow(unused_imports)]
use crate::tests_binfmt::*;
#[allow(unused_imports)]
use crate::tests_elf64::*;
#[allow(unused_imports)]
use crate::tests_patch_miss::*;
#[allow(unused_imports)]
use crate::tests_patch::*;
#[allow(unused_imports)]
use crate::tests_pe_rva::*;
#[allow(unused_imports)]
use crate::tests_x86_isa_scan::*;

/// The header every fixture shares: version 4, 4-byte instructions, `line_base` -5,
/// `line_range` 14, `opcode_base` 13, directory `src`, and the files `a.blood` (in `src`) and
/// `b.blood` (in the compile directory). The unit and header lengths are patched once known.
pub(crate) fn line_unit(version: u16, program: &[u8]) -> Vec<u8> {
let mut s: ByteSink = ByteSink::new();
let unit_len_at: u64 = s.reserve(4);
s.push_u16_le(version);
let header_len_at: u64 = s.reserve(4);
let header_at: u64 = s.len();
s.push_u8(4);
if version >= 4 {
s.push_u8(1);
}
s.push_u8(1);
s.push_u8(0xFB);
s.push_u8(14);
s.push_u8(13);
s.push_bytes(b"\x00\x01\x01\x01\x01\x00\x00\x00\x01\x00\x00\x01");
s.push_bytes(b"src\x00\x00");
s.push_bytes(b"a.blood\x00\x01\x00\x00");
s.push_bytes(b"b.blood\x00\x00\x00\x00");
s.push_u8(0);
let _ = { let v = (s.len() - header_at) as u32; s.patch_u32_le(header_len_at, v) };
s.push_bytes(program);
let _ = { let v = (s.len() - 4) as u32; s.patch_u32_le(unit_len_at, v) };
s.into_vec()
}

/// `DW_LNE_set_address` with an 8-byte target.
pub(crate) fn push_set_address(s: &mut ByteSink, address: u64) {
s.push_u8(DW_LNS_EXTENDED);
push_uleb128(s, 9);
s.push_u8(DW_LNE_SET_ADDRESS);
s.push_u64_le(address);
}

/// `DW_LNE_set_address` with a 4-byte target.
pub(crate) fn push_set_address32(s: &mut ByteSink, address: u32) {
s.push_u8(DW_LNS_EXTENDED);
push_uleb128(s, 5);
s.push_u8(DW_LNE_SET_ADDRESS);
s.push_u32_le(address);
}

/// `DW_LNE_end_sequence`.
pub(crate) fn push_end_sequence(s: &mut ByteSink) {
s.push_u8(DW_LNS_EXTENDED);
push_uleb128(s, 1);
s.push_u8(DW_LNE_END_SEQUENCE);
}

pub(crate) fn row(address: u64, file: u64, line: u64, column: u64, is_stmt: bool, end_sequence: bool) -> LineRow {
LineRow { address, file, line, column, is_stmt, end_sequence }
}

/// A program assembled directly from rows and breaks: files 1 and 2 are the bare names
/// `a.blood` and `b.blood` in the compile unit's own directory.
pub(crate) fn line_program_with_files(rows: &Vec<LineRow>, breaks: &Vec<u64>) -> LineProgram {
let mut files: Vec<LineFile> = Vec::new();
files.push(LineFile { name: Str::lit("a.blood"), dir: 0 });
files.push(LineFile { name: Str::lit("b.blood"), dir: 0 });
LineProgram { version: 4, include_dirs: Vec::new(), files, rows: rt::clone_vec(rows), breaks: rt::clone_vec(breaks), rows_monotonic: false, breaks_checked: false }
}

/// Check the wire bytes independently of the reader. In particular the last group of a signed
/// line delta must retain its sign, even when the magnitude fits in seven bits.
#[test]
fn debug_line_encodes_pc_advances_and_signed_line_deltas_as_canonical_leb128() {
rt::testing::check(|| {
let mut operands = ByteSink::new();
push_uleb128(&mut operands, 624485);
push_sleb128(&mut operands, 64);
push_sleb128(&mut operands, -65);
push_sleb128(&mut operands, -624485);
assert!(operands.view() == b"\xE5\x8E\x26\xC0\x00\xBF\x7F\x9B\xF1\x59");
Ok(())
});
}

/// Every opcode class in one program: an extended `set_address`, the standard opcodes with
/// single- and multi-byte LEB128 operands, special opcodes that move address and line together,
/// opcodes that carry no row register, and two sequences whose registers reset between them.
#[test]
fn debug_line_state_machine_runs_standard_special_and_extended_opcodes_into_exact_rows() {
rt::testing::check(|| {
let mut p: ByteSink = ByteSink::new();
push_set_address(&mut p, 0x1000);
p.push_u8(DW_LNS_ADVANCE_LINE);
push_sleb128(&mut p, 9);
p.push_u8(DW_LNS_SET_COLUMN);
push_uleb128(&mut p, 5);
p.push_u8(DW_LNS_COPY);
// Special opcode 34: adjusted 21 = one instruction (21 / 14) and line -5 + (21 % 14) = +2.
p.push_u8(34);
p.push_u8(DW_LNS_SET_FILE);
push_uleb128(&mut p, 2);
p.push_u8(DW_LNS_ADVANCE_PC);
push_uleb128(&mut p, 3);
p.push_u8(DW_LNS_ADVANCE_LINE);
push_sleb128(&mut p, -4);
p.push_u8(DW_LNS_NEGATE_STMT);
p.push_u8(DW_LNS_COPY);
// `const_add_pc` is special opcode 255's address step: (255 - 13) / 14 = 17 instructions.
p.push_u8(DW_LNS_CONST_ADD_PC);
p.push_u8(DW_LNS_FIXED_ADVANCE_PC);
p.push_u16_le(0x10);
// `set_prologue_end`, `set_isa 1` and `set_discriminator 7` leave every row register alone.
p.push_u8(10);
p.push_u8(12);
push_uleb128(&mut p, 1);
p.push_u8(DW_LNS_EXTENDED);
push_uleb128(&mut p, 2);
p.push_u8(4);
push_uleb128(&mut p, 7);
// Special opcode 18: adjusted 5 = no address step and line -5 + 5 = +0.
p.push_u8(18);
// Multi-byte operands: ULEB128 624485 instructions and SLEB128 +300, then -129.
p.push_u8(DW_LNS_ADVANCE_PC);
p.push_bytes(b"\xE5\x8E\x26");
p.push_u8(DW_LNS_ADVANCE_LINE);
p.push_bytes(b"\xAC\x02");
p.push_u8(DW_LNS_COPY);
p.push_u8(DW_LNS_ADVANCE_LINE);
p.push_bytes(b"\xFF\x7E");
p.push_u8(DW_LNS_ADVANCE_PC);
push_uleb128(&mut p, 1);
push_end_sequence(&mut p);
push_set_address(&mut p, 0x2000);
p.push_u8(DW_LNS_COPY);
p.push_u8(DW_LNS_ADVANCE_PC);
push_uleb128(&mut p, 2);
push_end_sequence(&mut p);
let unit: Vec<u8> = line_unit(4, p.view());
let programs: Vec<LineProgram> = parse_debug_line(&unit).unwrap_or_else(|| Vec::new());
assert_eq!(programs.len() as u64, 1);
let rows: Vec<LineRow> = rt::clone_vec(&programs[0].rows);
assert_eq!(programs[0].version, 4);
assert_eq!(rows.len() as u64, 8);
assert!(rows[0] == row(0x1000, 1, 10, 5, true, false));
assert!(rows[1] == row(0x1004, 1, 12, 5, true, false));
assert!(rows[2] == row(0x1010, 2, 8, 5, false, false));
assert!(rows[3] == row(0x1064, 2, 8, 5, false, false));
assert!(rows[4] == row(0x1064 + 624485 * 4, 2, 308, 5, false, false));
assert!(rows[5] == row(0x1068 + 624485 * 4, 2, 179, 5, false, true));
assert!(rows[6] == row(0x2000, 1, 1, 0, true, false));
assert!(rows[7] == row(0x2008, 1, 1, 0, true, true));
assert!(programs[0].file_path(1) == Some(Str::lit("src/a.blood")));
assert!(programs[0].file_path(2) == Some(Str::lit("b.blood")));
assert!(matches!(programs[0].file_path(0), None));
assert!(matches!(programs[0].file_path(3), None));
Ok(())
});
}

/// A lookup answers the row that opens the run holding the address, never a row from the gap
/// between two sequences or the closing row of one.
#[test]
fn line_for_address_resolves_an_address_to_the_file_and_line_of_its_run() {
rt::testing::check(|| {
let mut p: ByteSink = ByteSink::new();
push_set_address(&mut p, 0x1000);
p.push_u8(DW_LNS_ADVANCE_LINE);
push_sleb128(&mut p, 9);
p.push_u8(DW_LNS_COPY);
p.push_u8(34);
p.push_u8(DW_LNS_SET_FILE);
push_uleb128(&mut p, 2);
// Two rows at one address: the later one is the position.
p.push_u8(34);
p.push_u8(DW_LNS_ADVANCE_LINE);
push_sleb128(&mut p, 20);
p.push_u8(DW_LNS_COPY);
p.push_u8(DW_LNS_ADVANCE_PC);
push_uleb128(&mut p, 2);
push_end_sequence(&mut p);
let unit: Vec<u8> = line_unit(4, p.view());
let programs: Vec<LineProgram> = parse_debug_line(&unit).unwrap_or_else(|| Vec::new());
let first: LineHit = line_for_address(&programs, 0x1000).unwrap_or_else(|| LineHit { path: Str::new(), line: 0, column: 0 });
assert!(first.path == "src/a.blood" && first.line == 10);
let inside: LineHit = line_for_address(&programs, 0x1007).unwrap_or_else(|| LineHit { path: Str::new(), line: 0, column: 0 });
assert!(inside.path == "src/a.blood" && inside.line == 12);
let later: LineHit = line_for_address(&programs, 0x1008).unwrap_or_else(|| LineHit { path: Str::new(), line: 0, column: 0 });
assert!(later.path == "b.blood" && later.line == 34);
let last: LineHit = line_for_address(&programs, 0x100F).unwrap_or_else(|| LineHit { path: Str::new(), line: 0, column: 0 });
assert!(last.path == "b.blood" && last.line == 34);
assert!(matches!(line_for_address(&programs, 0x0FFF), None));
assert!(matches!(line_for_address(&programs, 0x1010), None));
Ok(())
});
}

/// A section is one program per compile unit, back to back; versions 2 and 3 carry no
/// `maximum_operations_per_instruction` byte.
#[test]
fn debug_line_reads_every_unit_of_a_section_across_versions_2_to_4() {
rt::testing::check(|| {
let mut p: ByteSink = ByteSink::new();
push_set_address(&mut p, 0x40);
p.push_u8(DW_LNS_COPY);
p.push_u8(DW_LNS_ADVANCE_PC);
push_uleb128(&mut p, 1);
push_end_sequence(&mut p);
let mut section: ByteSink = ByteSink::new();
let versions: [u16; 3] = [2, 3, 4];
let mut i: u64 = 0;
while i < 3 {
let unit: Vec<u8> = line_unit(versions[i as usize], p.view());
section.push_bytes(&unit);
i += 1;
}
let programs: Vec<LineProgram> = parse_debug_line(section.view()).unwrap_or_else(|| Vec::new());
assert_eq!(programs.len() as u64, 3);
let mut k: u64 = 0;
while k < 3 {
assert_eq!(programs[k as usize].version, versions[k as usize]);
assert_eq!(programs[k as usize].rows.len() as u64, 2);
assert!(programs[k as usize].rows[0] == row(0x40, 1, 1, 0, true, false));
assert!(programs[k as usize].rows[1] == row(0x44, 1, 1, 0, true, true));
k += 1;
}
Ok(())
});
}

/// Each malformed program is `None`, never a trap: a version this reader does not know, the
/// 64-bit format, a unit or header that runs past its buffer, a zero `line_range`, an extended
/// opcode longer than what remains, a `set_address` of no known width and a cut LEB128 operand.
#[test]
fn debug_line_refuses_unsupported_versions_and_every_truncation() {
rt::testing::check(|| {
let mut ok: ByteSink = ByteSink::new();
push_set_address(&mut ok, 0x40);
ok.push_u8(DW_LNS_COPY);
push_end_sequence(&mut ok);
let good: Vec<u8> = line_unit(4, ok.view());
assert!(matches!(parse_debug_line(&good), Some(_)));
let v5: Vec<u8> = line_unit(5, ok.view());
assert!(matches!(parse_debug_line(&v5), None));
assert!(matches!(parse_debug_line(b"\xFF\xFF\xFF\xFF\x04\x00"), None));
assert!(matches!(parse_debug_line(b"\x40\x00\x00\x00\x04\x00"), None));
assert!(matches!(parse_debug_line(&(&good)[..good.len() - 1]), None));
assert!(matches!(parse_debug_line(b"\x01"), None));
let mut long_header: Vec<u8> = rt::clone_vec(&good);
set_at(&mut long_header, 6, 0xFF).unwrap_or_else(|_| ());
assert!(matches!(parse_debug_line(&long_header), None));
let mut zero_range: Vec<u8> = rt::clone_vec(&good);
set_at(&mut zero_range, 14, 0).unwrap_or_else(|_| ());
assert!(matches!(parse_debug_line(&zero_range), None));
let mut over: ByteSink = ByteSink::new();
over.push_u8(DW_LNS_EXTENDED);
push_uleb128(&mut over, 9);
over.push_u8(DW_LNE_SET_ADDRESS);
over.push_u8(0x40);
let cut_ext: Vec<u8> = line_unit(4, over.view());
assert!(matches!(parse_debug_line(&cut_ext), None));
let mut odd: ByteSink = ByteSink::new();
odd.push_u8(DW_LNS_EXTENDED);
push_uleb128(&mut odd, 3);
odd.push_u8(DW_LNE_SET_ADDRESS);
odd.push_u16_le(0x40);
let odd_width: Vec<u8> = line_unit(4, odd.view());
assert!(matches!(parse_debug_line(&odd_width), None));
let mut leb: ByteSink = ByteSink::new();
leb.push_u8(DW_LNS_ADVANCE_PC);
leb.push_u8(0x80);
let cut_leb: Vec<u8> = line_unit(4, leb.view());
assert!(matches!(parse_debug_line(&cut_leb), None));
assert_eq!(parse_debug_line(b"").unwrap_or_else(|| vec![LineProgram { version: 0, include_dirs: Vec::new(), files: Vec::new(), rows: Vec::new(), breaks: Vec::new(), rows_monotonic: false, breaks_checked: false }]).len() as u64, 0);
Ok(())
});
}

/// Dead ld.lld sequences (`u64.MAX`, `u32.MAX` and zero) emit no rows even when their
/// special opcodes or PC advances would wrap into low addresses, and real sequences still
/// decode after them with their own registers.
#[test]
fn debug_line_drops_dead_32_bit_and_64_bit_tombstone_sequences_and_keeps_live_rows() {
rt::testing::check(|| {
let mut p: ByteSink = ByteSink::new();
// 64-bit all-ones tombstone: advance, special and fixed advances must not wrap into rows.
push_set_address(&mut p, 0xFFFF_FFFF_FFFF_FFFF);
p.push_u8(DW_LNS_ADVANCE_PC);
push_uleb128(&mut p, 1);
p.push_u8(DW_LNS_COPY);
p.push_u8(34);
p.push_u8(DW_LNS_FIXED_ADVANCE_PC);
p.push_u16_le(0xFFFC);
p.push_u8(DW_LNS_COPY);
push_end_sequence(&mut p);
// Live sequence at 0x1000.
push_set_address(&mut p, 0x1000);
p.push_u8(DW_LNS_ADVANCE_LINE);
push_sleb128(&mut p, 9);
p.push_u8(DW_LNS_SET_COLUMN);
push_uleb128(&mut p, 5);
p.push_u8(DW_LNS_COPY);
p.push_u8(34);
p.push_u8(DW_LNS_ADVANCE_PC);
push_uleb128(&mut p, 2);
push_end_sequence(&mut p);
// 32-bit all-ones tombstone.
push_set_address32(&mut p, 0xFFFF_FFFF);
p.push_u8(DW_LNS_ADVANCE_PC);
push_uleb128(&mut p, 1);
p.push_u8(DW_LNS_COPY);
p.push_u8(34);
p.push_u8(DW_LNS_FIXED_ADVANCE_PC);
p.push_u16_le(0xFFF0);
p.push_u8(DW_LNS_COPY);
push_end_sequence(&mut p);
// 64-bit zero tombstone.
push_set_address(&mut p, 0);
p.push_u8(DW_LNS_COPY);
p.push_u8(18);
p.push_u8(DW_LNS_ADVANCE_PC);
push_uleb128(&mut p, 3);
p.push_u8(DW_LNS_COPY);
push_end_sequence(&mut p);
// 32-bit zero tombstone.
push_set_address32(&mut p, 0);
p.push_u8(DW_LNS_COPY);
p.push_u8(DW_LNS_ADVANCE_PC);
push_uleb128(&mut p, 4);
push_end_sequence(&mut p);
// Real sequence at 0x3000 after every dead tombstone.
push_set_address(&mut p, 0x3000);
p.push_u8(DW_LNS_COPY);
p.push_u8(DW_LNS_ADVANCE_PC);
push_uleb128(&mut p, 1);
p.push_u8(DW_LNS_ADVANCE_LINE);
push_sleb128(&mut p, 2);
p.push_u8(DW_LNS_COPY);
p.push_u8(DW_LNS_ADVANCE_PC);
push_uleb128(&mut p, 1);
push_end_sequence(&mut p);
let unit: Vec<u8> = line_unit(4, p.view());
let programs: Vec<LineProgram> = parse_debug_line(&unit).unwrap_or_else(|| Vec::new());
assert_eq!(programs.len() as u64, 1);
let rows: Vec<LineRow> = rt::clone_vec(&programs[0].rows);
assert_eq!(rows.len() as u64, 6);
assert!(rows[0] == row(0x1000, 1, 10, 5, true, false));
assert!(rows[1] == row(0x1004, 1, 12, 5, true, false));
assert!(rows[2] == row(0x100C, 1, 12, 5, true, true));
assert!(rows[3] == row(0x3000, 1, 1, 0, true, false));
assert!(rows[4] == row(0x3004, 1, 3, 0, true, false));
assert!(rows[5] == row(0x3008, 1, 3, 0, true, true));
assert!(matches!(line_for_address(&programs, 0), None));
assert!(matches!(line_for_address(&programs, 3), None));
assert!(matches!(line_for_address(&programs, 7), None));
assert!(matches!(line_for_address(&programs, 12), None));
assert!(matches!(line_for_address(&programs, 0xFFFF_FFFF), None));
assert!(matches!(line_for_address(&programs, 0x1_0000_0003), None));
assert!(matches!(line_for_address(&programs, 0xFFFF_FFFF_FFFF_FFFF), None));
assert!(matches!(line_for_address(&programs, 0x1800), None));
let first: LineHit = line_for_address(&programs, 0x1000).unwrap_or_else(|| LineHit { path: Str::new(), line: 0, column: 0 });
assert!(first.path == "src/a.blood" && first.line == 10 && first.column == 5);
let later: LineHit = line_for_address(&programs, 0x1005).unwrap_or_else(|| LineHit { path: Str::new(), line: 0, column: 0 });
assert!(later.path == "src/a.blood" && later.line == 12 && later.column == 5);
assert!(matches!(line_for_address(&programs, 0x100C), None));
let real: LineHit = line_for_address(&programs, 0x3004).unwrap_or_else(|| LineHit { path: Str::new(), line: 0, column: 0 });
assert!(real.path == "src/a.blood" && real.line == 3 && real.column == 0);
assert!(matches!(line_for_address(&programs, 0x3008), None));
Ok(())
});
}

/// A dead sequence resumed by a live `DW_LNE_set_address` with no `end_sequence` keeps the
/// state machine's file, line, column and statement registers; after a real `end_sequence`
/// the next sequence starts from the defaults again.
#[test]
fn debug_line_resumes_live_from_a_dead_tombstone_without_end_sequence_and_keeps_registers() {
rt::testing::check(|| {
let mut p: ByteSink = ByteSink::new();
push_set_address(&mut p, 0xFFFF_FFFF_FFFF_FFFF);
p.push_u8(DW_LNS_SET_FILE);
push_uleb128(&mut p, 2);
p.push_u8(DW_LNS_ADVANCE_LINE);
push_sleb128(&mut p, 4);
p.push_u8(DW_LNS_SET_COLUMN);
push_uleb128(&mut p, 7);
p.push_u8(DW_LNS_NEGATE_STMT);
p.push_u8(DW_LNS_ADVANCE_PC);
push_uleb128(&mut p, 3);
p.push_u8(DW_LNS_COPY);
p.push_u8(34);
p.push_u8(DW_LNS_CONST_ADD_PC);
p.push_u8(DW_LNS_FIXED_ADVANCE_PC);
p.push_u16_le(0x10);
// No end_sequence: the live set_address clears the tombstone and resumes with the state.
push_set_address(&mut p, 0x4000);
p.push_u8(DW_LNS_COPY);
p.push_u8(34);
p.push_u8(DW_LNS_ADVANCE_PC);
push_uleb128(&mut p, 1);
p.push_u8(DW_LNS_COPY);
p.push_u8(DW_LNS_ADVANCE_PC);
push_uleb128(&mut p, 1);
push_end_sequence(&mut p);
push_set_address(&mut p, 0x5000);
p.push_u8(DW_LNS_COPY);
p.push_u8(DW_LNS_ADVANCE_PC);
push_uleb128(&mut p, 1);
push_end_sequence(&mut p);
let unit: Vec<u8> = line_unit(4, p.view());
let programs: Vec<LineProgram> = parse_debug_line(&unit).unwrap_or_else(|| Vec::new());
assert_eq!(programs.len() as u64, 1);
let rows: Vec<LineRow> = rt::clone_vec(&programs[0].rows);
assert_eq!(rows.len() as u64, 6);
assert!(rows[0] == row(0x4000, 2, 7, 7, false, false));
assert!(rows[1] == row(0x4004, 2, 9, 7, false, false));
assert!(rows[2] == row(0x4008, 2, 9, 7, false, false));
assert!(rows[3] == row(0x400C, 2, 9, 7, false, true));
assert!(rows[4] == row(0x5000, 1, 1, 0, true, false));
assert!(rows[5] == row(0x5004, 1, 1, 0, true, true));
assert!(matches!(line_for_address(&programs, 0), None));
assert!(matches!(line_for_address(&programs, 11), None));
assert!(matches!(line_for_address(&programs, 15), None));
assert!(matches!(line_for_address(&programs, 83), None));
assert!(matches!(line_for_address(&programs, 99), None));
let dead_low: LineHit = line_for_address(&programs, 0x4000).unwrap_or_else(|| LineHit { path: Str::new(), line: 0, column: 0 });
assert!(dead_low.path == "b.blood" && dead_low.line == 7 && dead_low.column == 7);
let resumed: LineHit = line_for_address(&programs, 0x4008).unwrap_or_else(|| LineHit { path: Str::new(), line: 0, column: 0 });
assert!(resumed.path == "b.blood" && resumed.line == 9 && resumed.column == 7);
let reset: LineHit = line_for_address(&programs, 0x5000).unwrap_or_else(|| LineHit { path: Str::new(), line: 0, column: 0 });
assert!(reset.path == "src/a.blood" && reset.line == 1 && reset.column == 0);
assert!(matches!(line_for_address(&programs, 0x400C), None));
Ok(())
});
}

/// A live row before a dead tombstone without `end_sequence` answers only its own address:
/// no lookup in the gap or the next live sequence may fall back to it.
#[test]
fn line_for_address_does_not_bleed_a_live_row_across_a_dead_sequence_gap() {
rt::testing::check(|| {
let mut p: ByteSink = ByteSink::new();
push_set_address(&mut p, 0x1000);
p.push_u8(DW_LNS_COPY);
p.push_u8(DW_LNS_ADVANCE_PC);
push_uleb128(&mut p, 1);
p.push_u8(DW_LNS_COPY);
p.push_u8(DW_LNS_ADVANCE_PC);
push_uleb128(&mut p, 3);
push_end_sequence(&mut p);
push_set_address(&mut p, 0xFFFF_FFFF_FFFF_FFFF);
p.push_u8(DW_LNS_ADVANCE_PC);
push_uleb128(&mut p, 1);
p.push_u8(DW_LNS_COPY);
push_end_sequence(&mut p);
push_set_address(&mut p, 0x2000);
p.push_u8(DW_LNS_COPY);
p.push_u8(DW_LNS_ADVANCE_PC);
push_uleb128(&mut p, 2);
push_end_sequence(&mut p);
// Open live row, then a dead 32-bit tombstone without an end_sequence, then live again.
push_set_address(&mut p, 0x3000);
p.push_u8(DW_LNS_ADVANCE_PC);
push_uleb128(&mut p, 1);
p.push_u8(DW_LNS_COPY);
push_set_address32(&mut p, 0xFFFF_FFFF);
p.push_u8(DW_LNS_COPY);
push_set_address(&mut p, 0x4000);
p.push_u8(DW_LNS_COPY);
p.push_u8(DW_LNS_ADVANCE_PC);
push_uleb128(&mut p, 1);
push_end_sequence(&mut p);
let unit: Vec<u8> = line_unit(4, p.view());
let programs: Vec<LineProgram> = parse_debug_line(&unit).unwrap_or_else(|| Vec::new());
assert_eq!(programs.len() as u64, 1);
let rows: Vec<LineRow> = rt::clone_vec(&programs[0].rows);
assert_eq!(rows.len() as u64, 8);
assert!(rows[0] == row(0x1000, 1, 1, 0, true, false));
assert!(rows[1] == row(0x1004, 1, 1, 0, true, false));
assert!(rows[2] == row(0x1010, 1, 1, 0, true, true));
assert!(rows[3] == row(0x2000, 1, 1, 0, true, false));
assert!(rows[4] == row(0x2008, 1, 1, 0, true, true));
assert!(rows[5] == row(0x3004, 1, 1, 0, true, false));
assert!(rows[6] == row(0x4000, 1, 1, 0, true, false));
assert!(rows[7] == row(0x4004, 1, 1, 0, true, true));
let before_gap: LineHit = line_for_address(&programs, 0x100F).unwrap_or_else(|| LineHit { path: Str::new(), line: 0, column: 0 });
assert!(before_gap.path == "src/a.blood" && before_gap.line == 1);
assert!(matches!(line_for_address(&programs, 0x1010), None));
assert!(matches!(line_for_address(&programs, 0x1800), None));
assert!(matches!(line_for_address(&programs, 0x2800), None));
let open_row: LineHit = line_for_address(&programs, 0x3004).unwrap_or_else(|| LineHit { path: Str::new(), line: 0, column: 0 });
assert!(open_row.path == "src/a.blood" && open_row.line == 1);
assert!(matches!(line_for_address(&programs, 0x3005), None));
assert!(matches!(line_for_address(&programs, 0x3800), None));
let after_gap: LineHit = line_for_address(&programs, 0x4003).unwrap_or_else(|| LineHit { path: Str::new(), line: 0, column: 0 });
assert!(after_gap.path == "src/a.blood" && after_gap.line == 1);
Ok(())
});
}

/// A live row interrupted by a tombstone without an end_sequence can be the program's final
/// row; a lookup at the row's own address still answers it, and nowhere after.
#[test]
fn line_for_address_answers_a_broken_final_row_at_its_own_address() {
rt::testing::check(|| {
let mut p: ByteSink = ByteSink::new();
push_set_address(&mut p, 0x1000);
p.push_u8(DW_LNS_ADVANCE_LINE);
push_sleb128(&mut p, 9);
p.push_u8(DW_LNS_COPY);
p.push_u8(DW_LNS_ADVANCE_PC);
push_uleb128(&mut p, 2);
p.push_u8(DW_LNS_ADVANCE_LINE);
push_sleb128(&mut p, 2);
p.push_u8(DW_LNS_COPY);
// No end_sequence and no later row: the tombstone closes the final live row at 0x1008.
push_set_address(&mut p, 0xFFFF_FFFF_FFFF_FFFF);
p.push_u8(DW_LNS_COPY);
let unit: Vec<u8> = line_unit(4, p.view());
let programs: Vec<LineProgram> = parse_debug_line(&unit).unwrap_or_else(|| Vec::new());
assert_eq!(programs.len() as u64, 1);
assert_eq!(programs[0].rows.len() as u64, 2);
assert!(programs[0].breaks.len() == 1 && programs[0].breaks[0] == 1);
let first: LineHit = line_for_address(&programs, 0x1000).unwrap_or_else(|| LineHit { path: Str::new(), line: 0, column: 0 });
assert!(first.path == "src/a.blood" && first.line == 10);
let last: LineHit = line_for_address(&programs, 0x1008).unwrap_or_else(|| LineHit { path: Str::new(), line: 0, column: 0 });
assert!(last.path == "src/a.blood" && last.line == 12);
assert!(matches!(line_for_address(&programs, 0x1009), None));
assert!(matches!(line_for_address(&programs, 0xFFFF_FFFF_FFFF_FFFF), None));
Ok(())
});
}

/// Duplicate addresses after a dead tombstone resolve to the last live row at that address,
/// both when a successor row bounds the run and when that last row ends the program.
#[test]
fn line_for_address_prefers_the_last_row_at_an_address_after_a_tombstone() {
rt::testing::check(|| {
let mut p: ByteSink = ByteSink::new();
push_set_address(&mut p, 0x1000);
p.push_u8(DW_LNS_ADVANCE_LINE);
push_sleb128(&mut p, 9);
p.push_u8(DW_LNS_COPY);
// Tombstone interrupts line 10 at 0x1000; resume at the same address with line 12.
push_set_address(&mut p, 0xFFFF_FFFF_FFFF_FFFF);
push_set_address(&mut p, 0x1000);
p.push_u8(DW_LNS_ADVANCE_LINE);
push_sleb128(&mut p, 2);
p.push_u8(DW_LNS_COPY);
p.push_u8(DW_LNS_ADVANCE_PC);
push_uleb128(&mut p, 1);
p.push_u8(DW_LNS_COPY);
push_end_sequence(&mut p);
// Duplicate final pair after a tombstone at 0x2000: line 1 interrupted, line 5 last.
push_set_address(&mut p, 0x2000);
p.push_u8(DW_LNS_COPY);
push_set_address(&mut p, 0xFFFF_FFFF_FFFF_FFFF);
push_set_address(&mut p, 0x2000);
p.push_u8(DW_LNS_ADVANCE_LINE);
push_sleb128(&mut p, 4);
p.push_u8(DW_LNS_COPY);
let unit: Vec<u8> = line_unit(4, p.view());
let programs: Vec<LineProgram> = parse_debug_line(&unit).unwrap_or_else(|| Vec::new());
assert_eq!(programs.len() as u64, 1);
assert_eq!(programs[0].rows.len() as u64, 6);
assert_eq!(programs[0].breaks.len() as u64, 2);
let same_next: LineHit = line_for_address(&programs, 0x1000).unwrap_or_else(|| LineHit { path: Str::new(), line: 0, column: 0 });
assert!(same_next.path == "src/a.blood" && same_next.line == 12);
let inside: LineHit = line_for_address(&programs, 0x1002).unwrap_or_else(|| LineHit { path: Str::new(), line: 0, column: 0 });
assert!(inside.path == "src/a.blood" && inside.line == 12);
assert!(matches!(line_for_address(&programs, 0x1004), None));
let final_dup: LineHit = line_for_address(&programs, 0x2000).unwrap_or_else(|| LineHit { path: Str::new(), line: 0, column: 0 });
assert!(final_dup.path == "src/a.blood" && final_dup.line == 5);
assert!(matches!(line_for_address(&programs, 0x2001), None));
Ok(())
});
}

/// `line_for_address` walks rows backwards with a reverse cursor over sorted breaks: empty,
/// sorted (start, middle, end), duplicate and out-of-range indices, unsorted manual breaks
/// copied and sorted, duplicate rows at one address (last live row wins, a trailing
/// `end_sequence` does not overwrite it) and `end_sequence` rows.
#[test]
fn line_for_address_scans_breaks_backwards_for_sorted_unsorted_duplicate_and_out_of_range_indices() {
rt::testing::check(|| {
let mut base: Vec<LineRow> = Vec::new();
base.push(row(0x1000, 1, 10, 1, true, false));
base.push(row(0x1010, 1, 11, 1, true, false));
base.push(row(0x1020, 2, 12, 2, false, false));
base.push(row(0x1030, 1, 13, 3, true, true));
base.push(row(0x2000, 1, 20, 1, true, false));
base.push(row(0x2010, 2, 21, 2, true, true));
let plain_breaks: Vec<u64> = Vec::new();
let mut plain_programs: Vec<LineProgram> = Vec::new();
plain_programs.push(line_program_with_files(&base, &plain_breaks));
let plain_start: LineHit = line_for_address(&plain_programs, 0x1004).unwrap_or_else(|| LineHit { path: Str::new(), line: 0, column: 0 });
assert!(plain_start.path == "a.blood" && plain_start.line == 10 && plain_start.column == 1);
assert!(matches!(line_for_address(&plain_programs, 0x1030), None));
assert!(matches!(line_for_address(&plain_programs, 0x1035), None));
let plain_mid: LineHit = line_for_address(&plain_programs, 0x2008).unwrap_or_else(|| LineHit { path: Str::new(), line: 0, column: 0 });
assert!(plain_mid.path == "a.blood" && plain_mid.line == 20);
assert!(matches!(line_for_address(&plain_programs, 0x2010), None));
assert!(matches!(line_for_address(&plain_programs, 0x2011), None));
let sorted_breaks: Vec<u64> = vec![0, 2, 4];
let mut sorted_programs: Vec<LineProgram> = Vec::new();
sorted_programs.push(line_program_with_files(&base, &sorted_breaks));
let sorted_start: LineHit = line_for_address(&sorted_programs, 0x1000).unwrap_or_else(|| LineHit { path: Str::new(), line: 0, column: 0 });
assert!(sorted_start.path == "a.blood" && sorted_start.line == 10);
assert!(matches!(line_for_address(&sorted_programs, 0x1004), None));
let sorted_between: LineHit = line_for_address(&sorted_programs, 0x1018).unwrap_or_else(|| LineHit { path: Str::new(), line: 0, column: 0 });
assert!(sorted_between.path == "a.blood" && sorted_between.line == 11);
let sorted_middle: LineHit = line_for_address(&sorted_programs, 0x1020).unwrap_or_else(|| LineHit { path: Str::new(), line: 0, column: 0 });
assert!(sorted_middle.path == "b.blood" && sorted_middle.line == 12 && sorted_middle.column == 2);
assert!(matches!(line_for_address(&sorted_programs, 0x1025), None));
let sorted_end: LineHit = line_for_address(&sorted_programs, 0x2000).unwrap_or_else(|| LineHit { path: Str::new(), line: 0, column: 0 });
assert!(sorted_end.path == "a.blood" && sorted_end.line == 20);
assert!(matches!(line_for_address(&sorted_programs, 0x2005), None));
let dup_breaks: Vec<u64> = vec![2, 2, 4, 4];
let mut dup_programs: Vec<LineProgram> = Vec::new();
dup_programs.push(line_program_with_files(&base, &dup_breaks));
let dup_before: LineHit = line_for_address(&dup_programs, 0x101F).unwrap_or_else(|| LineHit { path: Str::new(), line: 0, column: 0 });
assert!(dup_before.path == "a.blood" && dup_before.line == 11);
let dup_middle: LineHit = line_for_address(&dup_programs, 0x1020).unwrap_or_else(|| LineHit { path: Str::new(), line: 0, column: 0 });
assert!(dup_middle.path == "b.blood" && dup_middle.line == 12);
assert!(matches!(line_for_address(&dup_programs, 0x1024), None));
let dup_end: LineHit = line_for_address(&dup_programs, 0x2000).unwrap_or_else(|| LineHit { path: Str::new(), line: 0, column: 0 });
assert!(dup_end.path == "a.blood" && dup_end.line == 20);
assert!(matches!(line_for_address(&dup_programs, 0x2001), None));
let unsorted_breaks: Vec<u64> = vec![4, 0];
let mut unsorted_programs: Vec<LineProgram> = Vec::new();
unsorted_programs.push(line_program_with_files(&base, &unsorted_breaks));
let unsorted_start: LineHit = line_for_address(&unsorted_programs, 0x1000).unwrap_or_else(|| LineHit { path: Str::new(), line: 0, column: 0 });
assert!(unsorted_start.path == "a.blood" && unsorted_start.line == 10);
assert!(matches!(line_for_address(&unsorted_programs, 0x1004), None));
let unsorted_middle: LineHit = line_for_address(&unsorted_programs, 0x1024).unwrap_or_else(|| LineHit { path: Str::new(), line: 0, column: 0 });
assert!(unsorted_middle.path == "b.blood" && unsorted_middle.line == 12);
let unsorted_end: LineHit = line_for_address(&unsorted_programs, 0x2000).unwrap_or_else(|| LineHit { path: Str::new(), line: 0, column: 0 });
assert!(unsorted_end.path == "a.blood" && unsorted_end.line == 20);
assert!(matches!(line_for_address(&unsorted_programs, 0x2005), None));
assert_eq!(unsorted_programs[0].breaks.len() as u64, 2);
assert!(unsorted_programs[0].breaks[0] == 4 && unsorted_programs[0].breaks[1] == 0);
let range_breaks: Vec<u64> = vec![2, 6, 7, 100];
let mut range_programs: Vec<LineProgram> = Vec::new();
range_programs.push(line_program_with_files(&base, &range_breaks));
let range_before: LineHit = line_for_address(&range_programs, 0x1010).unwrap_or_else(|| LineHit { path: Str::new(), line: 0, column: 0 });
assert!(range_before.path == "a.blood" && range_before.line == 11);
let range_middle: LineHit = line_for_address(&range_programs, 0x1020).unwrap_or_else(|| LineHit { path: Str::new(), line: 0, column: 0 });
assert!(range_middle.path == "b.blood" && range_middle.line == 12);
assert!(matches!(line_for_address(&range_programs, 0x1024), None));
let range_end: LineHit = line_for_address(&range_programs, 0x2004).unwrap_or_else(|| LineHit { path: Str::new(), line: 0, column: 0 });
assert!(range_end.path == "a.blood" && range_end.line == 20);
assert!(matches!(line_for_address(&range_programs, 0x2010), None));
let mut same_rows: Vec<LineRow> = Vec::new();
same_rows.push(row(0x3000, 1, 30, 0, true, false));
same_rows.push(row(0x3000, 2, 31, 0, true, false));
same_rows.push(row(0x3010, 1, 32, 0, true, false));
same_rows.push(row(0x3020, 1, 33, 0, true, true));
let same_breaks: Vec<u64> = Vec::new();
let mut same_programs: Vec<LineProgram> = Vec::new();
same_programs.push(line_program_with_files(&same_rows, &same_breaks));
let same_zero: LineHit = line_for_address(&same_programs, 0x3000).unwrap_or_else(|| LineHit { path: Str::new(), line: 0, column: 0 });
assert!(same_zero.path == "b.blood" && same_zero.line == 31);
let same_run: LineHit = line_for_address(&same_programs, 0x3004).unwrap_or_else(|| LineHit { path: Str::new(), line: 0, column: 0 });
assert!(same_run.path == "b.blood" && same_run.line == 31);
let same_next: LineHit = line_for_address(&same_programs, 0x3014).unwrap_or_else(|| LineHit { path: Str::new(), line: 0, column: 0 });
assert!(same_next.path == "a.blood" && same_next.line == 32);
assert!(matches!(line_for_address(&same_programs, 0x3020), None));
assert!(matches!(line_for_address(&same_programs, 0x3021), None));
let mut tomb_rows: Vec<LineRow> = Vec::new();
tomb_rows.push(row(0x4000, 1, 40, 0, true, false));
tomb_rows.push(row(0x4000, 2, 41, 0, true, false));
tomb_rows.push(row(0x4000, 1, 42, 0, true, true));
let tomb_breaks: Vec<u64> = vec![0, 1];
let mut tomb_programs: Vec<LineProgram> = Vec::new();
tomb_programs.push(line_program_with_files(&tomb_rows, &tomb_breaks));
let tomb_hit: LineHit = line_for_address(&tomb_programs, 0x4000).unwrap_or_else(|| LineHit { path: Str::new(), line: 0, column: 0 });
assert!(tomb_hit.path == "b.blood" && tomb_hit.line == 41 && tomb_hit.column == 0);
assert!(matches!(line_for_address(&tomb_programs, 0x4001), None));
let bad_file_rows: Vec<LineRow> = vec![row(0x1010, 9, 99, 0, true, false)];
let bad_file_programs: Vec<LineProgram> = vec![line_program_with_files(&bad_file_rows, &vec![0]), line_program_with_files(&base, &Vec::new())];
assert!(matches!(line_for_address(&bad_file_programs, 0x1010), None));
let empty_rows: Vec<LineRow> = Vec::new();
let empty_breaks: Vec<u64> = Vec::new();
let final_breaks: Vec<u64> = Vec::new();
let mut multi_programs: Vec<LineProgram> = Vec::new();
multi_programs.push(line_program_with_files(&empty_rows, &empty_breaks));
multi_programs.push(line_program_with_files(&base, &final_breaks));
let multi_hit: LineHit = line_for_address(&multi_programs, 0x1018).unwrap_or_else(|| LineHit { path: Str::new(), line: 0, column: 0 });
assert!(multi_hit.path == "a.blood" && multi_hit.line == 11 && multi_hit.column == 1);
Ok(())
});
}

/// Repeated `DW_LNE_set_address` resets without `end_sequence` (leading, forward, back-to-back
/// without an intervening row, backward to an earlier address, repeated tombstones, and a reset
/// after `end_sequence`) emit strictly increasing deduplicated `breaks`, keep interrupted rows
/// from bleeding across gaps, and return identical answers under repeated non-monotonic queries.
#[test]
fn line_for_address_handles_repeated_address_resets_without_duplicating_breaks() {
rt::testing::check(|| {
let empty_programs: Vec<LineProgram> = Vec::new();
assert!(matches!(line_for_address(&empty_programs, 0x1000), None));
let mut p: ByteSink = ByteSink::new();
// Leading back-to-back resets before any row produce no breaks.
push_set_address(&mut p, 0x0500);
push_set_address(&mut p, 0x1000);
p.push_u8(DW_LNS_ADVANCE_LINE);
push_sleb128(&mut p, 9);
p.push_u8(DW_LNS_COPY);
p.push_u8(DW_LNS_ADVANCE_PC);
push_uleb128(&mut p, 2);
p.push_u8(DW_LNS_ADVANCE_LINE);
push_sleb128(&mut p, 1);
p.push_u8(DW_LNS_COPY);
// Back-to-back live forward resets close row 1 once without duplicating its break index.
push_set_address(&mut p, 0x2000);
push_set_address(&mut p, 0x3000);
p.push_u8(DW_LNS_ADVANCE_LINE);
push_sleb128(&mut p, 9);
p.push_u8(DW_LNS_COPY);
// Backward reset to 0x1000 closes row 2 and shadows [0x1000, 0x1004) over row 0.
push_set_address(&mut p, 0x1000);
p.push_u8(DW_LNS_SET_FILE);
push_uleb128(&mut p, 2);
p.push_u8(DW_LNS_ADVANCE_LINE);
push_sleb128(&mut p, 10);
p.push_u8(DW_LNS_COPY);
p.push_u8(DW_LNS_ADVANCE_PC);
push_uleb128(&mut p, 1);
p.push_u8(DW_LNS_ADVANCE_LINE);
push_sleb128(&mut p, 1);
p.push_u8(DW_LNS_COPY);
// Repeated tombstones then live resume close row 4 once and drop rows while dead.
push_set_address(&mut p, 0);
p.push_u8(DW_LNS_COPY);
push_set_address32(&mut p, 0xFFFF_FFFF);
push_set_address(&mut p, 0x4000);
p.push_u8(DW_LNS_ADVANCE_LINE);
push_sleb128(&mut p, 9);
p.push_u8(DW_LNS_COPY);
p.push_u8(DW_LNS_ADVANCE_PC);
push_uleb128(&mut p, 2);
push_end_sequence(&mut p);
// Reset after `end_sequence` does not add a break for the closing row.
push_set_address(&mut p, 0x5000);
p.push_u8(DW_LNS_COPY);
p.push_u8(DW_LNS_ADVANCE_PC);
push_uleb128(&mut p, 1);
push_end_sequence(&mut p);
let unit: Vec<u8> = line_unit(4, p.view());
let programs: Vec<LineProgram> = parse_debug_line(&unit).unwrap_or_else(|| Vec::new());
assert_eq!(programs.len() as u64, 1);
assert_eq!(programs[0].rows.len() as u64, 9);
assert_eq!(programs[0].breaks.len() as u64, 3);
assert!(programs[0].breaks[0] == 1 && programs[0].breaks[1] == 2 && programs[0].breaks[2] == 4);
assert!(matches!(line_for_address(&programs, 0x0500), None));
assert!(matches!(line_for_address(&programs, 0x0FFF), None));
let h_1000: LineHit = line_for_address(&programs, 0x1000).unwrap_or_else(|| LineHit { path: Str::new(), line: 0, column: 0 });
assert!(h_1000.path == "b.blood" && h_1000.line == 30);
let h_1003: LineHit = line_for_address(&programs, 0x1003).unwrap_or_else(|| LineHit { path: Str::new(), line: 0, column: 0 });
assert!(h_1003.path == "b.blood" && h_1003.line == 30);
let h_1004: LineHit = line_for_address(&programs, 0x1004).unwrap_or_else(|| LineHit { path: Str::new(), line: 0, column: 0 });
assert!(h_1004.path == "b.blood" && h_1004.line == 31);
// Row 4 is broken so it covers only 0x1004; 0x1005..0x1007 still fall in unbroken row 0.
let h_1005: LineHit = line_for_address(&programs, 0x1005).unwrap_or_else(|| LineHit { path: Str::new(), line: 0, column: 0 });
assert!(h_1005.path == "src/a.blood" && h_1005.line == 10);
let h_1008: LineHit = line_for_address(&programs, 0x1008).unwrap_or_else(|| LineHit { path: Str::new(), line: 0, column: 0 });
assert!(h_1008.path == "src/a.blood" && h_1008.line == 11);
assert!(matches!(line_for_address(&programs, 0x1009), None));
assert!(matches!(line_for_address(&programs, 0x2000), None));
let h_3000: LineHit = line_for_address(&programs, 0x3000).unwrap_or_else(|| LineHit { path: Str::new(), line: 0, column: 0 });
assert!(h_3000.path == "src/a.blood" && h_3000.line == 20);
assert!(matches!(line_for_address(&programs, 0x3001), None));
let h_4000: LineHit = line_for_address(&programs, 0x4000).unwrap_or_else(|| LineHit { path: Str::new(), line: 0, column: 0 });
assert!(h_4000.path == "b.blood" && h_4000.line == 40);
let h_4007: LineHit = line_for_address(&programs, 0x4007).unwrap_or_else(|| LineHit { path: Str::new(), line: 0, column: 0 });
assert!(h_4007.path == "b.blood" && h_4007.line == 40);
assert!(matches!(line_for_address(&programs, 0x4008), None));
let h_5002: LineHit = line_for_address(&programs, 0x5002).unwrap_or_else(|| LineHit { path: Str::new(), line: 0, column: 0 });
assert!(h_5002.path == "src/a.blood" && h_5002.line == 1);
assert!(matches!(line_for_address(&programs, 0x5004), None));
// Resetting and querying backwards across the same program stays exact.
let r_5002: LineHit = line_for_address(&programs, 0x5002).unwrap_or_else(|| LineHit { path: Str::new(), line: 0, column: 0 });
assert!(r_5002.path == "src/a.blood" && r_5002.line == 1);
let r_3000: LineHit = line_for_address(&programs, 0x3000).unwrap_or_else(|| LineHit { path: Str::new(), line: 0, column: 0 });
assert!(r_3000.path == "src/a.blood" && r_3000.line == 20);
assert!(matches!(line_for_address(&programs, 0x0FFF), None));
let r_1008: LineHit = line_for_address(&programs, 0x1008).unwrap_or_else(|| LineHit { path: Str::new(), line: 0, column: 0 });
assert!(r_1008.path == "src/a.blood" && r_1008.line == 11);
let r_1000: LineHit = line_for_address(&programs, 0x1000).unwrap_or_else(|| LineHit { path: Str::new(), line: 0, column: 0 });
assert!(r_1000.path == "b.blood" && r_1000.line == 30);
Ok(())
});
}

/// Dead sequences still parse every operand, length and width, so a malformed opcode inside a
/// tombstone sequence answers `None` instead of being skipped silently.
#[test]
fn debug_line_rejects_malformed_operands_and_lengths_inside_dead_tombstone_sequences() {
rt::testing::check(|| {
let mut cut_leb: ByteSink = ByteSink::new();
push_set_address(&mut cut_leb, 0xFFFF_FFFF_FFFF_FFFF);
cut_leb.push_u8(DW_LNS_ADVANCE_PC);
cut_leb.push_u8(0x80);
let cut_leb_unit: Vec<u8> = line_unit(4, cut_leb.view());
assert!(matches!(parse_debug_line(&cut_leb_unit), None));
let mut odd: ByteSink = ByteSink::new();
push_set_address(&mut odd, 0);
odd.push_u8(DW_LNS_EXTENDED);
push_uleb128(&mut odd, 3);
odd.push_u8(DW_LNE_SET_ADDRESS);
odd.push_u16_le(0);
let odd_unit: Vec<u8> = line_unit(4, odd.view());
assert!(matches!(parse_debug_line(&odd_unit), None));
let mut short: ByteSink = ByteSink::new();
push_set_address32(&mut short, 0xFFFF_FFFF);
short.push_u8(DW_LNS_EXTENDED);
push_uleb128(&mut short, 9);
short.push_u8(DW_LNE_SET_ADDRESS);
short.push_u8(0);
let short_unit: Vec<u8> = line_unit(4, short.view());
assert!(matches!(parse_debug_line(&short_unit), None));
let mut zero_len: ByteSink = ByteSink::new();
push_set_address(&mut zero_len, 0);
zero_len.push_u8(DW_LNS_EXTENDED);
push_uleb128(&mut zero_len, 0);
let zero_len_unit: Vec<u8> = line_unit(4, zero_len.view());
assert!(matches!(parse_debug_line(&zero_len_unit), None));
let mut cut_fixed: ByteSink = ByteSink::new();
push_set_address(&mut cut_fixed, 0);
cut_fixed.push_u8(DW_LNS_FIXED_ADVANCE_PC);
cut_fixed.push_u8(1);
let cut_fixed_unit: Vec<u8> = line_unit(4, cut_fixed.view());
assert!(matches!(parse_debug_line(&cut_fixed_unit), None));
let mut cut_isa: ByteSink = ByteSink::new();
push_set_address(&mut cut_isa, 0xFFFF_FFFF_FFFF_FFFF);
cut_isa.push_u8(12);
let cut_isa_unit: Vec<u8> = line_unit(4, cut_isa.view());
assert!(matches!(parse_debug_line(&cut_isa_unit), None));
Ok(())
});
}

/// Builds a version-4 line unit whose header carries the raw directory-list bytes and raw
/// file-list bytes, so malformed names can be assembled without the fixed line_unit helper.
pub(crate) fn line_unit_with_names(dir: &[u8], names: &[u8]) -> Vec<u8> {
let mut s: ByteSink = ByteSink::new();
let unit_len_at: u64 = s.reserve(4);
s.push_u16_le(4);
let header_len_at: u64 = s.reserve(4);
let header_at: u64 = s.len();
s.push_u8(4);
s.push_u8(1);
s.push_u8(1);
s.push_u8(0xFB);
s.push_u8(14);
s.push_u8(13);
s.push_bytes(b"\x00\x01\x01\x01\x01\x00\x00\x00\x01\x00\x00\x01");
s.push_bytes(dir);
s.push_bytes(names);
let _ = { let v = (s.len() - header_at) as u32; s.patch_u32_le(header_len_at, v) };
let _ = { let v = (s.len() - 4) as u32; s.patch_u32_le(unit_len_at, v) };
s.into_vec()
}

/// A directory or file name longer than LINE_NAME_MAX is refused instead of being split across
/// two entries by a fixed-width read; an exact LINE_NAME_MAX name still fits.
#[test]
fn debug_line_refuses_over_long_directory_and_file_names() {
rt::testing::check(|| {
let mut over_dir: Vec<u8> = vec![0x61; (LINE_NAME_MAX + 1) as usize];
over_dir.push(0);
over_dir.push(0);
let unit_dir: Vec<u8> = line_unit_with_names(&over_dir, b"\0");
assert!(matches!(parse_debug_line(&unit_dir), None));
let mut over_name: Vec<u8> = vec![0x62; (LINE_NAME_MAX + 1) as usize];
over_name.push(0);
let unit_name: Vec<u8> = line_unit_with_names(b"\0", &over_name);
assert!(matches!(parse_debug_line(&unit_name), None));
let mut max_dir: Vec<u8> = vec![0x61; LINE_NAME_MAX as usize];
max_dir.push(0);
max_dir.push(0);
let unit_max: Vec<u8> = line_unit_with_names(&max_dir, b"\0");
let programs: Vec<LineProgram> = parse_debug_line(&unit_max).unwrap_or_else(|| Vec::new());
assert_eq!(programs.len() as u64, 1);
assert_eq!(programs[0].include_dirs.len() as u64, 1);
let dir: Str = programs[0].include_dirs.get(0).cloned().ok_or(NotFound {}).unwrap_or_default();
assert_eq!(dir.len() as u64, LINE_NAME_MAX);
Ok(())
});
}

/// DWARF v4 requires maximum_operations_per_instruction == 1 for scalar targets; 0 and > 1 return None.
#[test]
fn debug_line_v4_rejects_maximum_operations_per_instruction_other_than_one() {
rt::testing::check(|| {
let valid_v4: Vec<u8> = line_unit(4, b"");
// Offset 11 holds maximum_operations_per_instruction: unit_len(4) + version(2) + header_len(4) + min_inst(1).
assert_eq!(valid_v4[11], 1);
assert!(matches!(parse_line_program(&(&valid_v4)[4..valid_v4.len()]), Some(_)));
let bad_values: [u8; 3] = [0, 2, 255];
for &bad in bad_values.iter() {
let mut unit: Vec<u8> = rt::clone_vec(&valid_v4);
set_at(&mut unit, 11, bad).unwrap_or_else(|_| ());
assert!(matches!(parse_line_program(&(&unit)[4..unit.len()]), None));
}
let valid_v3: Vec<u8> = line_unit(3, b"");
assert!(matches!(parse_line_program(&(&valid_v3)[4..valid_v3.len()]), Some(_)));
Ok(())
});
}

#[test]
fn debug_line_handles_dw_lne_define_file_and_appends_to_files_table() {
rt::testing::check(|| {
let mut prog: Bytes = Bytes::new();
// DW_LNE_define_file: ext(0), len(8), sub(3), "a.c\0", dir=0, mtime=0, size=0
rt::push_bytes(&mut prog, &[0, 8, 3, b'a', b'.', b'c', 0, 0, 0, 0]);
// line_unit already puts 2 files (a.blood, b.blood) in the header; defined file is index 3.
rt::push_bytes(&mut prog, &[4, 3]);
rt::push_bytes(&mut prog, &[0, 9, 2, 0x00, 0x10, 0, 0, 0, 0, 0, 0]);
rt::push_byte(&mut prog, 1);
rt::push_bytes(&mut prog, &[0, 1, 1]);
let unit: Vec<u8> = line_unit(4, &prog);
let Some(lp) = parse_line_program(&(&unit)[4..unit.len()]) else {
assert!(false);
return Ok(());
};
assert_eq!(lp.files.len() as u64, 3);
assert!(lp.files[2].name == "a.c" && lp.files[2].dir == 0);
assert!(lp.rows.len() >= 1 && lp.rows[0].file == 3);
// Truncated DW_LNE_define_file extending past extended-opcode length must fail closed.
let bad = line_unit(4, &[0, 5, 3, b'a', b'.', b'c', 0]);
assert!(matches!(parse_line_program(&(&bad)[4..bad.len()]), None));
Ok(())
});
}
