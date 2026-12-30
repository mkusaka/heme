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

/// Builds a line unit with 4-byte instructions, `line_base` -5, `line_range` 14, `opcode_base` 13,
/// and raw directory-list and file-list bytes. The unit and header lengths are patched once known.
pub(crate) fn line_unit_raw(version: u16, dir: &[u8], names: &[u8], program: &[u8]) -> Vec<u8> {
let mut s: Vec<u8> = Vec::new();
let unit_len_at: u64 = reserve_zeros(&mut s, 4);
rt::push_bytes(&mut s, &version.to_le_bytes());
let header_len_at: u64 = reserve_zeros(&mut s, 4);
let header_at: u64 = s.len() as u64;
s.push(4);
if version >= 4 {
s.push(1);
}
s.extend_from_slice(b"\x01\xFB\x0E\x0D\x00\x01\x01\x01\x01\x00\x00\x00\x01\x00\x00\x01");
s.extend_from_slice(dir);
s.extend_from_slice(names);
let _ = { let v = (s.len() as u64 - header_at) as u32; patch_u32_le(&mut s, header_len_at, v) };
s.extend_from_slice(program);
let _ = { let v = (s.len() as u64 - 4) as u32; patch_u32_le(&mut s, unit_len_at, v) };
s
}

/// The header every fixture shares: directory `src`, and the files `a.blood` (in `src`) and
/// `b.blood` (in the compile directory).
pub(crate) fn line_unit(version: u16, program: &[u8]) -> Vec<u8> {
let names: &[u8] = b"a.blood\x00\x01\x00\x00b.blood\x00\x00\x00\x00\x00";
line_unit_raw(version, b"src\x00\x00", names, program)
}

pub(crate) fn parse_line_unit(version: u16, program: &[u8]) -> Option<Vec<LineProgram>> {
let unit: Vec<u8> = line_unit(version, program);
parse_debug_line(&unit)
}

pub(crate) fn push_uleb_op(s: &mut Vec<u8>, op: u8, value: u64) {
s.push(op);
push_uleb128(s, value);
}

pub(crate) fn push_extended(s: &mut Vec<u8>, len: u64, sub: u8) {
push_uleb_op(s, DW_LNS_EXTENDED, len);
s.push(sub);
}

/// `DW_LNE_set_address` with an 8-byte target.
pub(crate) fn push_set_address(s: &mut Vec<u8>, address: u64) {
push_extended(s, 9, DW_LNE_SET_ADDRESS);
rt::push_bytes(s, &address.to_le_bytes());
}

/// `DW_LNE_set_address` with a 4-byte target.
pub(crate) fn push_set_address32(s: &mut Vec<u8>, address: u32) {
push_extended(s, 5, DW_LNE_SET_ADDRESS);
rt::push_bytes(s, &address.to_le_bytes());
}

/// `DW_LNE_end_sequence`.
pub(crate) fn push_end_sequence(s: &mut Vec<u8>) {
push_extended(s, 1, DW_LNE_END_SEQUENCE);
}

pub(crate) fn push_advance_line(s: &mut Vec<u8>, delta: i64) {
s.push(DW_LNS_ADVANCE_LINE);
push_sleb128(s, delta);
}

pub(crate) fn push_copy_at(s: &mut Vec<u8>, address: u64) {
push_set_address(s, address);
s.push(DW_LNS_COPY);
}

pub(crate) fn push_pc_row(s: &mut Vec<u8>, delta: u64) {
push_uleb_op(s, DW_LNS_ADVANCE_PC, delta);
s.push(DW_LNS_COPY);
}

pub(crate) fn push_line_row(s: &mut Vec<u8>, delta: i64) {
push_advance_line(s, delta);
s.push(DW_LNS_COPY);
}

pub(crate) fn push_end_after(s: &mut Vec<u8>, delta: u64) {
push_uleb_op(s, DW_LNS_ADVANCE_PC, delta);
push_end_sequence(s);
}

pub(crate) fn assert_hit(programs: &Vec<LineProgram>, address: u64, path: &str, line: u64) {
let Some(hit) = line_for_address(programs, address) else {
assert!(false);
return;
};
assert_eq!(&*hit.path, AsRef::<str>::as_ref(&path));
assert_eq!(hit.line, line);
}

pub(crate) fn assert_hit_column(programs: &Vec<LineProgram>, address: u64, path: &str, line: u64, column: u64) {
let Some(hit) = line_for_address(programs, address) else {
assert!(false);
return;
};
assert_eq!(&*hit.path, AsRef::<str>::as_ref(&path));
assert_eq!(hit.line, line);
assert_eq!(hit.column, column);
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
let mut operands: Vec<u8> = Vec::new();
push_uleb128(&mut operands, 624485);
push_sleb128(&mut operands, 64);
push_sleb128(&mut operands, -65);
push_sleb128(&mut operands, -624485);
assert!(&operands == b"\xE5\x8E\x26\xC0\x00\xBF\x7F\x9B\xF1\x59");
Ok(())
});
}

/// Every opcode class in one program: an extended `set_address`, the standard opcodes with
/// single- and multi-byte LEB128 operands, special opcodes that move address and line together,
/// opcodes that carry no row register, and two sequences whose registers reset between them.
#[test]
fn debug_line_state_machine_runs_standard_special_and_extended_opcodes_into_exact_rows() {
rt::testing::check(|| {
let mut p: Vec<u8> = Vec::new();
push_set_address(&mut p, 0x1000);
push_advance_line(&mut p, 9);
push_uleb_op(&mut p, DW_LNS_SET_COLUMN, 5);
p.push(DW_LNS_COPY);
// Special opcode 34: adjusted 21 = one instruction (21 / 14) and line -5 + (21 % 14) = +2.
p.push(34);
push_uleb_op(&mut p, DW_LNS_SET_FILE, 2);
push_uleb_op(&mut p, DW_LNS_ADVANCE_PC, 3);
push_advance_line(&mut p, -4);
p.push(DW_LNS_NEGATE_STMT);
p.push(DW_LNS_COPY);
// `const_add_pc` is special opcode 255's address step: (255 - 13) / 14 = 17 instructions.
p.push(DW_LNS_CONST_ADD_PC);
p.push(DW_LNS_FIXED_ADVANCE_PC);
rt::push_bytes(&mut p, &0x10u16.to_le_bytes());
// `set_prologue_end`, `set_isa 1` and `set_discriminator 7` leave every row register alone.
p.push(10);
push_uleb_op(&mut p, 12, 1);
push_extended(&mut p, 2, 4);
push_uleb128(&mut p, 7);
// Special opcode 18: adjusted 5 = no address step and line -5 + 5 = +0.
p.push(18);
// Multi-byte operands: ULEB128 624485 instructions and SLEB128 +300, then -129.
p.push(DW_LNS_ADVANCE_PC);
p.extend_from_slice(b"\xE5\x8E\x26");
p.push(DW_LNS_ADVANCE_LINE);
p.extend_from_slice(b"\xAC\x02");
p.push(DW_LNS_COPY);
p.push(DW_LNS_ADVANCE_LINE);
p.extend_from_slice(b"\xFF\x7E");
push_end_after(&mut p, 1);
push_copy_at(&mut p, 0x2000);
push_end_after(&mut p, 2);
let programs: Vec<LineProgram> = parse_line_unit(4, &p).unwrap_or_else(|| Vec::new());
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
let mut p: Vec<u8> = Vec::new();
push_set_address(&mut p, 0x1000);
push_line_row(&mut p, 9);
p.push(34);
push_uleb_op(&mut p, DW_LNS_SET_FILE, 2);
// Two rows at one address: the later one is the position.
p.push(34);
push_line_row(&mut p, 20);
push_end_after(&mut p, 2);
let programs: Vec<LineProgram> = parse_line_unit(4, &p).unwrap_or_else(|| Vec::new());
assert_hit(&programs, 0x1000, "src/a.blood", 10);
assert_hit(&programs, 0x1007, "src/a.blood", 12);
assert_hit(&programs, 0x1008, "b.blood", 34);
assert_hit(&programs, 0x100F, "b.blood", 34);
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
let mut p: Vec<u8> = Vec::new();
push_copy_at(&mut p, 0x40);
push_end_after(&mut p, 1);
let mut section: Vec<u8> = Vec::new();
let versions: [u16; 3] = [2, 3, 4];
let mut i: u64 = 0;
while i < 3 {
let unit: Vec<u8> = line_unit(versions[i as usize], &p);
section.extend_from_slice(&unit);
i += 1;
}
let programs: Vec<LineProgram> = parse_debug_line(&section).unwrap_or_else(|| Vec::new());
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
let mut ok: Vec<u8> = Vec::new();
push_copy_at(&mut ok, 0x40);
push_end_sequence(&mut ok);
let good: Vec<u8> = line_unit(4, &ok);
assert!(matches!(parse_debug_line(&good), Some(_)));
assert!(matches!(parse_line_unit(5, &ok), None));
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
let mut over: Vec<u8> = Vec::new();
push_extended(&mut over, 9, DW_LNE_SET_ADDRESS);
over.push(0x40);
assert!(matches!(parse_line_unit(4, &over), None));
let mut odd: Vec<u8> = Vec::new();
push_extended(&mut odd, 3, DW_LNE_SET_ADDRESS);
rt::push_bytes(&mut odd, &0x40u16.to_le_bytes());
assert!(matches!(parse_line_unit(4, &odd), None));
assert!(matches!(parse_line_unit(4, &[DW_LNS_ADVANCE_PC, 0x80]), None));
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
let mut p: Vec<u8> = Vec::new();
// 64-bit all-ones tombstone: advance, special and fixed advances must not wrap into rows.
push_set_address(&mut p, 0xFFFF_FFFF_FFFF_FFFF);
push_pc_row(&mut p, 1);
p.push(34);
p.push(DW_LNS_FIXED_ADVANCE_PC);
rt::push_bytes(&mut p, &0xFFFCu16.to_le_bytes());
p.push(DW_LNS_COPY);
push_end_sequence(&mut p);
// Live sequence at 0x1000.
push_set_address(&mut p, 0x1000);
push_advance_line(&mut p, 9);
push_uleb_op(&mut p, DW_LNS_SET_COLUMN, 5);
p.push(DW_LNS_COPY);
p.push(34);
push_end_after(&mut p, 2);
// 32-bit all-ones tombstone.
push_set_address32(&mut p, 0xFFFF_FFFF);
push_pc_row(&mut p, 1);
p.push(34);
p.push(DW_LNS_FIXED_ADVANCE_PC);
rt::push_bytes(&mut p, &0xFFF0u16.to_le_bytes());
p.push(DW_LNS_COPY);
push_end_sequence(&mut p);
// 64-bit zero tombstone.
push_copy_at(&mut p, 0);
p.push(18);
push_pc_row(&mut p, 3);
push_end_sequence(&mut p);
// 32-bit zero tombstone.
push_set_address32(&mut p, 0);
p.push(DW_LNS_COPY);
push_end_after(&mut p, 4);
// Real sequence at 0x3000 after every dead tombstone.
push_copy_at(&mut p, 0x3000);
push_uleb_op(&mut p, DW_LNS_ADVANCE_PC, 1);
push_line_row(&mut p, 2);
push_end_after(&mut p, 1);
let programs: Vec<LineProgram> = parse_line_unit(4, &p).unwrap_or_else(|| Vec::new());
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
assert_hit_column(&programs, 0x1000, "src/a.blood", 10, 5);
assert_hit_column(&programs, 0x1005, "src/a.blood", 12, 5);
assert!(matches!(line_for_address(&programs, 0x100C), None));
assert_hit_column(&programs, 0x3004, "src/a.blood", 3, 0);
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
let mut p: Vec<u8> = Vec::new();
push_set_address(&mut p, 0xFFFF_FFFF_FFFF_FFFF);
push_uleb_op(&mut p, DW_LNS_SET_FILE, 2);
push_advance_line(&mut p, 4);
push_uleb_op(&mut p, DW_LNS_SET_COLUMN, 7);
p.push(DW_LNS_NEGATE_STMT);
push_pc_row(&mut p, 3);
p.push(34);
p.push(DW_LNS_CONST_ADD_PC);
p.push(DW_LNS_FIXED_ADVANCE_PC);
rt::push_bytes(&mut p, &0x10u16.to_le_bytes());
// No end_sequence: the live set_address clears the tombstone and resumes with the state.
push_copy_at(&mut p, 0x4000);
p.push(34);
push_pc_row(&mut p, 1);
push_end_after(&mut p, 1);
push_copy_at(&mut p, 0x5000);
push_end_after(&mut p, 1);
let programs: Vec<LineProgram> = parse_line_unit(4, &p).unwrap_or_else(|| Vec::new());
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
assert_hit_column(&programs, 0x4000, "b.blood", 7, 7);
assert_hit_column(&programs, 0x4008, "b.blood", 9, 7);
assert_hit_column(&programs, 0x5000, "src/a.blood", 1, 0);
assert!(matches!(line_for_address(&programs, 0x400C), None));
Ok(())
});
}

/// A live row before a dead tombstone without `end_sequence` answers only its own address:
/// no lookup in the gap or the next live sequence may fall back to it.
#[test]
fn line_for_address_does_not_bleed_a_live_row_across_a_dead_sequence_gap() {
rt::testing::check(|| {
let mut p: Vec<u8> = Vec::new();
push_copy_at(&mut p, 0x1000);
push_pc_row(&mut p, 1);
push_end_after(&mut p, 3);
push_set_address(&mut p, 0xFFFF_FFFF_FFFF_FFFF);
push_pc_row(&mut p, 1);
push_end_sequence(&mut p);
push_copy_at(&mut p, 0x2000);
push_end_after(&mut p, 2);
// Open live row, then a dead 32-bit tombstone without an end_sequence, then live again.
push_set_address(&mut p, 0x3000);
push_pc_row(&mut p, 1);
push_set_address32(&mut p, 0xFFFF_FFFF);
p.push(DW_LNS_COPY);
push_copy_at(&mut p, 0x4000);
push_end_after(&mut p, 1);
let programs: Vec<LineProgram> = parse_line_unit(4, &p).unwrap_or_else(|| Vec::new());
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
assert_hit(&programs, 0x100F, "src/a.blood", 1);
assert!(matches!(line_for_address(&programs, 0x1010), None));
assert!(matches!(line_for_address(&programs, 0x1800), None));
assert!(matches!(line_for_address(&programs, 0x2800), None));
assert_hit(&programs, 0x3004, "src/a.blood", 1);
assert!(matches!(line_for_address(&programs, 0x3005), None));
assert!(matches!(line_for_address(&programs, 0x3800), None));
assert_hit(&programs, 0x4003, "src/a.blood", 1);
Ok(())
});
}

/// A live row interrupted by a tombstone without an end_sequence can be the program's final
/// row; a lookup at the row's own address still answers it, and nowhere after.
#[test]
fn line_for_address_answers_a_broken_final_row_at_its_own_address() {
rt::testing::check(|| {
let mut p: Vec<u8> = Vec::new();
push_set_address(&mut p, 0x1000);
push_line_row(&mut p, 9);
push_uleb_op(&mut p, DW_LNS_ADVANCE_PC, 2);
push_line_row(&mut p, 2);
// No end_sequence and no later row: the tombstone closes the final live row at 0x1008.
push_copy_at(&mut p, 0xFFFF_FFFF_FFFF_FFFF);
let programs: Vec<LineProgram> = parse_line_unit(4, &p).unwrap_or_else(|| Vec::new());
assert_eq!(programs.len() as u64, 1);
assert_eq!(programs[0].rows.len() as u64, 2);
assert!(programs[0].breaks.len() == 1 && programs[0].breaks[0] == 1);
assert_hit(&programs, 0x1000, "src/a.blood", 10);
assert_hit(&programs, 0x1008, "src/a.blood", 12);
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
let mut p: Vec<u8> = Vec::new();
push_set_address(&mut p, 0x1000);
push_line_row(&mut p, 9);
// Tombstone interrupts line 10 at 0x1000; resume at the same address with line 12.
push_set_address(&mut p, 0xFFFF_FFFF_FFFF_FFFF);
push_set_address(&mut p, 0x1000);
push_line_row(&mut p, 2);
push_pc_row(&mut p, 1);
push_end_sequence(&mut p);
// Duplicate final pair after a tombstone at 0x2000: line 1 interrupted, line 5 last.
push_copy_at(&mut p, 0x2000);
push_set_address(&mut p, 0xFFFF_FFFF_FFFF_FFFF);
push_set_address(&mut p, 0x2000);
push_line_row(&mut p, 4);
let programs: Vec<LineProgram> = parse_line_unit(4, &p).unwrap_or_else(|| Vec::new());
assert_eq!(programs.len() as u64, 1);
assert_eq!(programs[0].rows.len() as u64, 6);
assert_eq!(programs[0].breaks.len() as u64, 2);
assert_hit(&programs, 0x1000, "src/a.blood", 12);
assert_hit(&programs, 0x1002, "src/a.blood", 12);
assert!(matches!(line_for_address(&programs, 0x1004), None));
assert_hit(&programs, 0x2000, "src/a.blood", 5);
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
let plain_programs: Vec<LineProgram> = vec![line_program_with_files(&base, &Vec::new())];
assert_hit_column(&plain_programs, 0x1004, "a.blood", 10, 1);
assert!(matches!(line_for_address(&plain_programs, 0x1030), None));
assert!(matches!(line_for_address(&plain_programs, 0x1035), None));
assert_hit(&plain_programs, 0x2008, "a.blood", 20);
assert!(matches!(line_for_address(&plain_programs, 0x2010), None));
assert!(matches!(line_for_address(&plain_programs, 0x2011), None));
let sorted_programs: Vec<LineProgram> = vec![line_program_with_files(&base, &vec![0, 2, 4])];
assert_hit(&sorted_programs, 0x1000, "a.blood", 10);
assert!(matches!(line_for_address(&sorted_programs, 0x1004), None));
assert_hit(&sorted_programs, 0x1018, "a.blood", 11);
assert_hit_column(&sorted_programs, 0x1020, "b.blood", 12, 2);
assert!(matches!(line_for_address(&sorted_programs, 0x1025), None));
assert_hit(&sorted_programs, 0x2000, "a.blood", 20);
assert!(matches!(line_for_address(&sorted_programs, 0x2005), None));
let dup_programs: Vec<LineProgram> = vec![line_program_with_files(&base, &vec![2, 2, 4, 4])];
assert_hit(&dup_programs, 0x101F, "a.blood", 11);
assert_hit(&dup_programs, 0x1020, "b.blood", 12);
assert!(matches!(line_for_address(&dup_programs, 0x1024), None));
assert_hit(&dup_programs, 0x2000, "a.blood", 20);
assert!(matches!(line_for_address(&dup_programs, 0x2001), None));
let unsorted_programs: Vec<LineProgram> = vec![line_program_with_files(&base, &vec![4, 0])];
assert_hit(&unsorted_programs, 0x1000, "a.blood", 10);
assert!(matches!(line_for_address(&unsorted_programs, 0x1004), None));
assert_hit(&unsorted_programs, 0x1024, "b.blood", 12);
assert_hit(&unsorted_programs, 0x2000, "a.blood", 20);
assert!(matches!(line_for_address(&unsorted_programs, 0x2005), None));
assert_eq!(unsorted_programs[0].breaks.len() as u64, 2);
assert!(unsorted_programs[0].breaks[0] == 4 && unsorted_programs[0].breaks[1] == 0);
let range_programs: Vec<LineProgram> = vec![line_program_with_files(&base, &vec![2, 6, 7, 100])];
assert_hit(&range_programs, 0x1010, "a.blood", 11);
assert_hit(&range_programs, 0x1020, "b.blood", 12);
assert!(matches!(line_for_address(&range_programs, 0x1024), None));
assert_hit(&range_programs, 0x2004, "a.blood", 20);
assert!(matches!(line_for_address(&range_programs, 0x2010), None));
let mut same_rows: Vec<LineRow> = Vec::new();
same_rows.push(row(0x3000, 1, 30, 0, true, false));
same_rows.push(row(0x3000, 2, 31, 0, true, false));
same_rows.push(row(0x3010, 1, 32, 0, true, false));
same_rows.push(row(0x3020, 1, 33, 0, true, true));
let same_programs: Vec<LineProgram> = vec![line_program_with_files(&same_rows, &Vec::new())];
assert_hit(&same_programs, 0x3000, "b.blood", 31);
assert_hit(&same_programs, 0x3004, "b.blood", 31);
assert_hit(&same_programs, 0x3014, "a.blood", 32);
assert!(matches!(line_for_address(&same_programs, 0x3020), None));
assert!(matches!(line_for_address(&same_programs, 0x3021), None));
let mut tomb_rows: Vec<LineRow> = Vec::new();
tomb_rows.push(row(0x4000, 1, 40, 0, true, false));
tomb_rows.push(row(0x4000, 2, 41, 0, true, false));
tomb_rows.push(row(0x4000, 1, 42, 0, true, true));
let tomb_programs: Vec<LineProgram> = vec![line_program_with_files(&tomb_rows, &vec![0, 1])];
assert_hit_column(&tomb_programs, 0x4000, "b.blood", 41, 0);
assert!(matches!(line_for_address(&tomb_programs, 0x4001), None));
let bad_file_rows: Vec<LineRow> = vec![row(0x1010, 9, 99, 0, true, false)];
let bad_file_programs: Vec<LineProgram> = vec![line_program_with_files(&bad_file_rows, &vec![0]), line_program_with_files(&base, &Vec::new())];
assert!(matches!(line_for_address(&bad_file_programs, 0x1010), None));
let multi_programs: Vec<LineProgram> = vec![line_program_with_files(&Vec::new(), &Vec::new()), line_program_with_files(&base, &Vec::new())];
assert_hit_column(&multi_programs, 0x1018, "a.blood", 11, 1);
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
let mut p: Vec<u8> = Vec::new();
// Leading back-to-back resets before any row produce no breaks.
push_set_address(&mut p, 0x0500);
push_set_address(&mut p, 0x1000);
push_line_row(&mut p, 9);
push_uleb_op(&mut p, DW_LNS_ADVANCE_PC, 2);
push_line_row(&mut p, 1);
// Back-to-back live forward resets close row 1 once without duplicating its break index.
push_set_address(&mut p, 0x2000);
push_set_address(&mut p, 0x3000);
push_line_row(&mut p, 9);
// Backward reset to 0x1000 closes row 2 and shadows [0x1000, 0x1004) over row 0.
push_set_address(&mut p, 0x1000);
push_uleb_op(&mut p, DW_LNS_SET_FILE, 2);
push_line_row(&mut p, 10);
push_uleb_op(&mut p, DW_LNS_ADVANCE_PC, 1);
push_line_row(&mut p, 1);
// Repeated tombstones then live resume close row 4 once and drop rows while dead.
push_copy_at(&mut p, 0);
push_set_address32(&mut p, 0xFFFF_FFFF);
push_set_address(&mut p, 0x4000);
push_line_row(&mut p, 9);
push_end_after(&mut p, 2);
// Reset after `end_sequence` does not add a break for the closing row.
push_copy_at(&mut p, 0x5000);
push_end_after(&mut p, 1);
let programs: Vec<LineProgram> = parse_line_unit(4, &p).unwrap_or_else(|| Vec::new());
assert_eq!(programs.len() as u64, 1);
assert_eq!(programs[0].rows.len() as u64, 9);
assert_eq!(programs[0].breaks.len() as u64, 3);
assert!(programs[0].breaks[0] == 1 && programs[0].breaks[1] == 2 && programs[0].breaks[2] == 4);
assert!(matches!(line_for_address(&programs, 0x0500), None));
assert!(matches!(line_for_address(&programs, 0x0FFF), None));
assert_hit(&programs, 0x1000, "b.blood", 30);
assert_hit(&programs, 0x1003, "b.blood", 30);
assert_hit(&programs, 0x1004, "b.blood", 31);
// Row 4 is broken so it covers only 0x1004; 0x1005..0x1007 still fall in unbroken row 0.
assert_hit(&programs, 0x1005, "src/a.blood", 10);
assert_hit(&programs, 0x1008, "src/a.blood", 11);
assert!(matches!(line_for_address(&programs, 0x1009), None));
assert!(matches!(line_for_address(&programs, 0x2000), None));
assert_hit(&programs, 0x3000, "src/a.blood", 20);
assert!(matches!(line_for_address(&programs, 0x3001), None));
assert_hit(&programs, 0x4000, "b.blood", 40);
assert_hit(&programs, 0x4007, "b.blood", 40);
assert!(matches!(line_for_address(&programs, 0x4008), None));
assert_hit(&programs, 0x5002, "src/a.blood", 1);
assert!(matches!(line_for_address(&programs, 0x5004), None));
// Resetting and querying backwards across the same program stays exact.
assert_hit(&programs, 0x5002, "src/a.blood", 1);
assert_hit(&programs, 0x3000, "src/a.blood", 20);
assert!(matches!(line_for_address(&programs, 0x0FFF), None));
assert_hit(&programs, 0x1008, "src/a.blood", 11);
assert_hit(&programs, 0x1000, "b.blood", 30);
Ok(())
});
}

/// Dead sequences still parse every operand, length and width, so a malformed opcode inside a
/// tombstone sequence answers `None` instead of being skipped silently.
#[test]
fn debug_line_rejects_malformed_operands_and_lengths_inside_dead_tombstone_sequences() {
rt::testing::check(|| {
let mut cut_leb: Vec<u8> = Vec::new();
push_set_address(&mut cut_leb, 0xFFFF_FFFF_FFFF_FFFF);
cut_leb.push(DW_LNS_ADVANCE_PC);
cut_leb.push(0x80);
assert!(matches!(parse_line_unit(4, &cut_leb), None));
let mut odd: Vec<u8> = Vec::new();
push_set_address(&mut odd, 0);
push_extended(&mut odd, 3, DW_LNE_SET_ADDRESS);
rt::push_bytes(&mut odd, &0u16.to_le_bytes());
assert!(matches!(parse_line_unit(4, &odd), None));
let mut short: Vec<u8> = Vec::new();
push_set_address32(&mut short, 0xFFFF_FFFF);
push_extended(&mut short, 9, DW_LNE_SET_ADDRESS);
short.push(0);
assert!(matches!(parse_line_unit(4, &short), None));
let mut zero_len: Vec<u8> = Vec::new();
push_set_address(&mut zero_len, 0);
push_uleb_op(&mut zero_len, DW_LNS_EXTENDED, 0);
assert!(matches!(parse_line_unit(4, &zero_len), None));
let mut cut_fixed: Vec<u8> = Vec::new();
push_set_address(&mut cut_fixed, 0);
cut_fixed.push(DW_LNS_FIXED_ADVANCE_PC);
cut_fixed.push(1);
assert!(matches!(parse_line_unit(4, &cut_fixed), None));
let mut cut_isa: Vec<u8> = Vec::new();
push_set_address(&mut cut_isa, 0xFFFF_FFFF_FFFF_FFFF);
cut_isa.push(12);
assert!(matches!(parse_line_unit(4, &cut_isa), None));
Ok(())
});
}

/// A directory or file name longer than LINE_NAME_MAX is refused instead of being split across
/// two entries by a fixed-width read; an exact LINE_NAME_MAX name still fits.
#[test]
fn debug_line_refuses_over_long_directory_and_file_names() {
rt::testing::check(|| {
let mut over_dir: Vec<u8> = vec![0x61; (LINE_NAME_MAX + 1) as usize];
over_dir.push(0);
over_dir.push(0);
let unit_dir: Vec<u8> = line_unit_raw(4, &over_dir, b"\0", b"");
assert!(matches!(parse_debug_line(&unit_dir), None));
let mut over_name: Vec<u8> = vec![0x62; (LINE_NAME_MAX + 1) as usize];
over_name.push(0);
let unit_name: Vec<u8> = line_unit_raw(4, b"\0", &over_name, b"");
assert!(matches!(parse_debug_line(&unit_name), None));
let mut max_dir: Vec<u8> = vec![0x61; LINE_NAME_MAX as usize];
max_dir.push(0);
max_dir.push(0);
let unit_max: Vec<u8> = line_unit_raw(4, &max_dir, b"\0", b"");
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
let mut prog: Vec<u8> = Vec::new();
// DW_LNE_define_file: ext(0), len(8), sub(3), "a.c\0", dir=0, mtime=0, size=0
prog.extend_from_slice(&[0, 8, 3, b'a', b'.', b'c', 0, 0, 0, 0]);
// line_unit already puts 2 files (a.blood, b.blood) in the header; defined file is index 3.
push_uleb_op(&mut prog, DW_LNS_SET_FILE, 3);
push_copy_at(&mut prog, 0x1000);
push_end_sequence(&mut prog);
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
