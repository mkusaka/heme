//! `pkg/binfmt/binfmt_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_binfmt_audit::*;
#[allow(unused_imports)]
use crate::tests_dwarf_line::*;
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

/// One refusal a test's own fixture plumbing can raise.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TestError {
Bad,
}
rt::shown_piece!(TestError);
impl std::fmt::Display for TestError {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
TestError::Bad => f.write_str("TestError.Bad"),
}
}
}

/// Appends `text` to a sink.
pub fn push_text(s: &mut Vec<u8>, text: &str) {
let bytes: Vec<u8> = text.as_bytes().to_vec();
s.extend_from_slice(&bytes);
}

/// Overwrites `text.len()` bytes at `at` with `text`, asserting the write fits.
pub fn patch_text(s: &mut Vec<u8>, at: u64, text: &str) {
let bytes: Vec<u8> = text.as_bytes().to_vec();
assert!(patch_bytes(s, at, &bytes));
}

/// Appends `n` copies of `b`.
pub fn repeat_byte(s: &mut Vec<u8>, b: u8, n: u64) {
let mut i: u64 = 0;
while i < n {
s.push(b);
i += 1;
}
}

/// Overwrites one byte of an owned fixture, asserting the write fits.
pub fn set_u8(v: &mut Vec<u8>, at: u64, x: u8) {
assert!(patch_u8(v, at, x));
}

/// Overwrites a little-endian `u16` of an owned fixture, asserting the write fits.
pub fn set_u16_le(v: &mut Vec<u8>, at: u64, x: u16) {
assert!(patch_u16_le(v, at, x));
}

/// Overwrites a little-endian `u32` of an owned fixture, asserting the write fits.
pub fn set_u32_le(v: &mut Vec<u8>, at: u64, x: u32) {
assert!(patch_u32_le(v, at, x));
}

/// Overwrites a big-endian `u32` of an owned fixture (the on-disk order a universal header's
/// magic word uses), asserting the write fits.
pub fn set_u32_be(v: &mut Vec<u8>, at: u64, x: u32) {
assert!(patch_u32_be(v, at, x));
}

/// Overwrites a little-endian `u64` of an owned fixture, asserting the write fits.
pub fn set_u64_le(v: &mut Vec<u8>, at: u64, x: u64) {
assert!(patch_u64_le(v, at, x));
}

// ---------------------------------------------------------------------------------------------
// endian.blood
// ---------------------------------------------------------------------------------------------
/// Reads of every width in both byte orders, and the refusal a short buffer answers.
#[test]
fn endian_reads_every_width_in_both_byte_orders_and_refuses_a_short_buffer() {
rt::testing::check(|| {
let bytes: &[u8] = b"\x01\x02\x03\x04\x05\x06\x07\x08";
assert!(u16_le(bytes, 0) == Some(0x0201));
assert!(u16_be(bytes, 0) == Some(0x0102));
assert!(u32_le(bytes, 0) == Some(0x04030201));
assert!(u32_be(bytes, 0) == Some(0x01020304));
assert!(u64_le(bytes, 0) == Some(0x0807060504030201));
assert!(u64_be(bytes, 0) == Some(0x0102030405060708));
assert!(matches!(u16_le(bytes, 7), None));
assert!(matches!(u32_le(bytes, 5), None));
assert!(matches!(u64_le(bytes, 1), None));
assert!(matches!(u16_be(bytes, 8), None));
match span(bytes, 6, 2) {
Some(v) => { assert!(v == b"\x07\x08"); },
None => { assert!(false); },
}
assert!(matches!(span(bytes, 7, 2), None));
assert!(cstr(b"ab\0cd", 0, 5) == Some(Str::lit("ab")));
Ok(())
});
}

/// A cursor advances exactly as far as it reads, and a truncated read leaves it in place.
#[test]
fn cursor_advances_only_on_success_and_answers_cstr_with_a_bound() {
rt::testing::check(|| {
let mut c = rt::Reader::new(b"\x34\x12\x78\x56\x34\x12hi\0tail");
assert_eq!(c.pos(), 0);
assert!(c.u16_le() == Some(0x1234));
assert!(c.u32_le() == Some(0x12345678));
assert_eq!(c.pos(), 6);
assert!(read_cstr(&mut c, 4) == Some(Str::lit("hi")));
assert_eq!(c.pos(), 9);
assert!(matches!(c.u64_le(), None));
assert_eq!(c.pos(), 9);
assert!(!c.is_empty());
match span(c.view_of(), 9, 4) {
Some(v) => { assert!(v == b"tail"); },
None => { assert!(false); },
}
assert!(matches!(c.skip(4), Some(())));
assert!(c.is_empty());
let mut short = rt::Reader::new(b"\x01");
assert!(matches!(short.u16_be(), None));
assert_eq!(short.pos(), 0);
assert!(matches!(short.skip(2), None));
assert!(matches!(short.seek(1), Some(())));
assert!(short.is_empty());
Ok(())
});
}

/// ULEB128 and SLEB128 round-trip every boundary value and refuse truncation and overflow.
#[test]
fn leb128_round_trips_boundaries_and_refuses_truncation_and_overflow() {
rt::testing::check(|| {
let values: [u64; 7] = [0, 1, 127, 128, 624485, 0xFFFF_FFFF, 0xFFFF_FFFF_FFFF_FFFF];
let mut i: u64 = 0;
while i < 7 {
let mut sink: Vec<u8> = Vec::new();
push_uleb128(&mut sink, values[i as usize]);
let mut c = rt::Reader::new(&sink);
assert!(read_uleb128(&mut c) == Some(values[i as usize]));
i += 1;
}
let signed: [i64; 7] = [0, -1, 63, -64, 64, -65, -9_223_372_036_854_775_808];
let mut k: u64 = 0;
while k < 7 {
let mut sink: Vec<u8> = Vec::new();
push_sleb128(&mut sink, signed[k as usize]);
let mut rc = rt::Reader::new(&sink);
assert!(read_sleb128(&mut rc) == Some(signed[k as usize]));
k += 1;
}
let mut one = rt::Reader::new(b"\x80");
assert!(matches!(read_uleb128(&mut one), None));
let mut ten = rt::Reader::new(b"\x80\x80\x80\x80\x80\x80\x80\x80\x80\x80\x01");
assert!(matches!(read_uleb128(&mut ten), None));
let mut sten = rt::Reader::new(b"\x80\x80\x80\x80\x80\x80\x80\x80\x80\x80\x01");
assert!(matches!(read_sleb128(&mut sten), None));
Ok(())
});
}

/// The tenth SLEB128 byte carries bit 63 and six copies of the sign, so only `0x00` and `0x7F`
/// are in range: any other chunk would need bits above 63 and must not be silently truncated.
#[test]
fn sleb128_refuses_a_tenth_byte_that_leaves_64_bits() {
rt::testing::check(|| {
let mut over = rt::Reader::new(b"\x80\x80\x80\x80\x80\x80\x80\x80\x80\x02");
assert!(matches!(read_sleb128(&mut over), None));
let mut neg = rt::Reader::new(b"\xff\xff\xff\xff\xff\xff\xff\xff\xff\x03");
assert!(matches!(read_sleb128(&mut neg), None));
let mut five = rt::Reader::new(b"\x80\x80\x80\x80\x80\x80\x80\x80\x80\x05");
assert!(matches!(read_sleb128(&mut five), None));
let mut top = rt::Reader::new(b"\xff\xff\xff\xff\xff\xff\xff\xff\xff\x00");
assert!(read_sleb128(&mut top) == Some(9_223_372_036_854_775_807));
let mut bottom = rt::Reader::new(b"\x80\x80\x80\x80\x80\x80\x80\x80\x80\x7f");
assert!(read_sleb128(&mut bottom) == Some(-9_223_372_036_854_775_808));
Ok(())
});
}

/// A sink's reservations are patched after the body they describe, and alignment pads to the
/// requested multiple.
#[test]
fn byte_sink_patches_reservations_and_aligns_with_a_fill_byte() {
rt::testing::check(|| {
let mut s: Vec<u8> = Vec::new();
let at: u64 = reserve_zeros(&mut s, 4);
s.push(0xAA);
assert!(patch_u32_le(&mut s, at, 0x0102_0304));
assert_eq!(s.len() as u64, 5);
assert!(&s == b"\x04\x03\x02\x01\xaa");
assert!(!patch_u32_le(&mut s, 2, 0));
assert_eq!(align(&mut s, 8, 0xEE), 8);
assert_eq!((&s)[5], 0xEE);
assert!(patch_u16_le(&mut s, 0, 0xBEEF));
assert_eq!((&s)[0], 0xEF);
assert_eq!(s.len() as u64, 8);
Ok(())
});
}

// ---------------------------------------------------------------------------------------------
// An ELF64 fixture that carries every gate fact
// ---------------------------------------------------------------------------------------------
/// Writes one `Elf64_Phdr`.
pub fn put_phdr(s: &mut Vec<u8>, at: u64, kind: u32, flags: u32, offset: u64, vaddr: u64, filesz: u64, memsz: u64, align: u64) {
let _ = patch_u32_le(s, at, kind);
let _ = patch_u32_le(s, at + 4, flags);
let _ = patch_u64_le(s, at + 8, offset);
let _ = patch_u64_le(s, at + 16, vaddr);
let _ = patch_u64_le(s, at + 24, vaddr);
let _ = patch_u64_le(s, at + 32, filesz);
let _ = patch_u64_le(s, at + 40, memsz);
let _ = patch_u64_le(s, at + 48, align);
}

/// Writes one `Elf64_Shdr`.
pub fn put_shdr(s: &mut Vec<u8>, at: u64, sh: Shdr) {
let _ = patch_u32_le(s, at, sh.sh_name);
let _ = patch_u32_le(s, at + 4, sh.sh_type);
let _ = patch_u64_le(s, at + 8, sh.sh_flags);
let _ = patch_u64_le(s, at + 16, sh.sh_addr);
let _ = patch_u64_le(s, at + 24, sh.sh_offset);
let _ = patch_u64_le(s, at + 32, sh.sh_size);
let _ = patch_u32_le(s, at + 40, sh.sh_link);
let _ = patch_u32_le(s, at + 44, sh.sh_info);
let _ = patch_u64_le(s, at + 48, sh.sh_addralign);
let _ = patch_u64_le(s, at + 56, sh.sh_entsize);
}

/// Writes one `Elf64_Dyn`.
pub fn put_dyn(s: &mut Vec<u8>, at: u64, tag: i64, val: u64) {
let _ = patch_u64_le(s, at, tag as u64);
let _ = patch_u64_le(s, at + 8, val);
}

/// A 0x600-byte ELF64 image: four program headers, a dynamic table naming `libc.so.6`, a
/// `DT_RELR` table, a `.gnu.version_r` naming GLIBC 2.34 and 2.2.5, an x86-64-v3 property note,
/// two dependent libraries, and eight section headers. With `extended`, the section count and the
/// string-table index move into section 0 the way `SHN_XINDEX` requires.
pub fn elf_fixture(extended: bool) -> Vec<u8> {
let mut s: Vec<u8> = Vec::with_capacity(0x600);
push_zeros(&mut s, 0x600);
// e_ident
let _ = patch_u8(&mut s, 0, 0x7F);
let _ = patch_u8(&mut s, 1, b'E');
let _ = patch_u8(&mut s, 2, b'L');
let _ = patch_u8(&mut s, 3, b'F');
let _ = patch_u8(&mut s, 4, ELF_CLASS64);
let _ = patch_u8(&mut s, 5, ELF_DATA_2LSB);
let _ = patch_u8(&mut s, 6, ELF_VERSION_CURRENT);
let _ = patch_u16_le(&mut s, 16, ET_DYN);
let _ = patch_u16_le(&mut s, 18, EM_X86_64);
let _ = patch_u32_le(&mut s, 20, 1);
let _ = patch_u64_le(&mut s, 24, 0x400140);
let _ = patch_u64_le(&mut s, 32, 64);
let _ = patch_u64_le(&mut s, 40, 0x400);
let _ = patch_u16_le(&mut s, 52, 64);
let _ = patch_u16_le(&mut s, 54, 56);
let _ = patch_u16_le(&mut s, 56, 4);
let _ = patch_u16_le(&mut s, 58, 64);
let _ = patch_u16_le(&mut s, 60, if extended {
0
} else {
8
});
let _ = patch_u16_le(&mut s, 62, if extended {
0xFFFF
} else {
7
});
// Program headers.
put_phdr(&mut s, 64, PT_LOAD, 5, 0, 0x400000, 0x600, 0x600, 0x1000);
put_phdr(&mut s, 120, PT_INTERP, 4, 0x120, 0x400120, 29, 29, 1);
put_phdr(&mut s, 176, PT_DYNAMIC, 6, 0x180, 0x400180, 96, 96, 8);
put_phdr(&mut s, 232, PT_NOTE, 4, 0x2C0, 0x4002C0, 32, 32, 4);
// Interpreter.
patch_text(&mut s, 0x120, "/lib64/ld-linux-x86-64.so.2");
// Dynamic table: NEEDED, STRTAB, STRSZ, RELR, RELRSZ, NULL.
put_dyn(&mut s, 0x180, DT_NEEDED, 1);
put_dyn(&mut s, 0x190, DT_STRTAB, 0x400200);
put_dyn(&mut s, 0x1A0, DT_STRSZ, 0x40);
put_dyn(&mut s, 0x1B0, DT_RELR, 0x400340);
put_dyn(&mut s, 0x1C0, DT_RELRSZ, 8);
put_dyn(&mut s, 0x1D0, 0, 0);
// Dynamic string table: libc.so.6 at 1, GLIBC_2.34 at 11, GLIBC_2.2.5 at 22.
patch_text(&mut s, 0x200, "\0libc.so.6\0GLIBC_2.34\0GLIBC_2.2.5\0");
// version_r: one Verneed, two Vernaux.
let _ = patch_u16_le(&mut s, 0x280, 1);
let _ = patch_u16_le(&mut s, 0x282, 2);
let _ = patch_u32_le(&mut s, 0x284, 1);
let _ = patch_u32_le(&mut s, 0x288, 16);
let _ = patch_u32_le(&mut s, 0x28C, 0);
let _ = patch_u32_le(&mut s, 0x290, 0);
let _ = patch_u16_le(&mut s, 0x294, 0);
let _ = patch_u16_le(&mut s, 0x296, 2);
let _ = patch_u32_le(&mut s, 0x298, 11);
let _ = patch_u32_le(&mut s, 0x29C, 16);
let _ = patch_u32_le(&mut s, 0x2A0, 0);
let _ = patch_u16_le(&mut s, 0x2A4, 0);
let _ = patch_u16_le(&mut s, 0x2A6, 3);
let _ = patch_u32_le(&mut s, 0x2A8, 22);
let _ = patch_u32_le(&mut s, 0x2AC, 0);
// GNU property note: namesz, descsz, type, "GNU\0", then X86_ISA_1_NEEDED = v3.
let _ = patch_u32_le(&mut s, 0x2C0, 4);
let _ = patch_u32_le(&mut s, 0x2C4, 16);
let _ = patch_u32_le(&mut s, 0x2C8, NT_GNU_PROPERTY_TYPE_0);
patch_text(&mut s, 0x2CC, "GNU\0");
let _ = patch_u32_le(&mut s, 0x2D0, GNU_PROPERTY_X86_ISA_1_NEEDED);
let _ = patch_u32_le(&mut s, 0x2D4, 4);
let _ = patch_u32_le(&mut s, 0x2D8, X86_ISA_1_V3);
// Dependent libraries.
patch_text(&mut s, 0x300, "libfoo.so\0libbar.so\0");
// A packed relative relocation (the gate only checks presence and size).
let _ = patch_u64_le(&mut s, 0x340, 0x10);
// Section-name string table.
let mut names: Vec<u8> = Vec::new();
names.push(0);
let n_text: u64 = names.len() as u64;
push_text(&mut names, ".text\0");
let n_dynstr: u64 = names.len() as u64;
push_text(&mut names, ".dynstr\0");
let n_verneed: u64 = names.len() as u64;
push_text(&mut names, ".gnu.version_r\0");
let n_note: u64 = names.len() as u64;
push_text(&mut names, ".note.gnu.property\0");
let n_dep: u64 = names.len() as u64;
push_text(&mut names, ".llvm.dependent_libraries\0");
let n_dynamic: u64 = names.len() as u64;
push_text(&mut names, ".dynamic\0");
let n_shstr: u64 = names.len() as u64;
push_text(&mut names, ".shstrtab\0");
let names_len: u64 = names.len() as u64;
let _ = patch_bytes(&mut s, 0x380, &names);
// Section headers.
put_shdr(&mut s, 0x400, Shdr { sh_name: 0, sh_type: 0, sh_flags: 0, sh_addr: 0, sh_offset: 0, sh_size: if extended {
8
} else {
0
}, sh_link: if extended {
7
} else {
0
}, sh_info: if extended {
4
} else {
0
}, sh_addralign: 0, sh_entsize: 0 });
put_shdr(&mut s, 0x440, Shdr { sh_name: n_text as u32, sh_type: 1, sh_flags: 6, sh_addr: 0x400140, sh_offset: 0x140, sh_size: 0x40, sh_link: 0, sh_info: 0, sh_addralign: 16, sh_entsize: 0 });
put_shdr(&mut s, 0x480, Shdr { sh_name: n_dynstr as u32, sh_type: 3, sh_flags: 2, sh_addr: 0x400200, sh_offset: 0x200, sh_size: 0x40, sh_link: 0, sh_info: 0, sh_addralign: 1, sh_entsize: 0 });
put_shdr(&mut s, 0x4C0, Shdr { sh_name: n_verneed as u32, sh_type: SHT_GNU_VERNEED, sh_flags: 2, sh_addr: 0x400280, sh_offset: 0x280, sh_size: 0x30, sh_link: 2, sh_info: 1, sh_addralign: 4, sh_entsize: 0 });
put_shdr(&mut s, 0x500, Shdr { sh_name: n_note as u32, sh_type: SHT_NOTE, sh_flags: 2, sh_addr: 0x4002C0, sh_offset: 0x2C0, sh_size: 0x20, sh_link: 0, sh_info: 0, sh_addralign: 4, sh_entsize: 0 });
put_shdr(&mut s, 0x540, Shdr { sh_name: n_dep as u32, sh_type: SHT_LLVM_DEPENDENT_LIBRARIES, sh_flags: 0, sh_addr: 0, sh_offset: 0x300, sh_size: 20, sh_link: 0, sh_info: 0, sh_addralign: 1, sh_entsize: 0 });
put_shdr(&mut s, 0x580, Shdr { sh_name: n_dynamic as u32, sh_type: 6, sh_flags: 2, sh_addr: 0x400180, sh_offset: 0x180, sh_size: 0x60, sh_link: 2, sh_info: 0, sh_addralign: 8, sh_entsize: 16 });
put_shdr(&mut s, 0x5C0, Shdr { sh_name: n_shstr as u32, sh_type: 3, sh_flags: 0, sh_addr: 0, sh_offset: 0x380, sh_size: names_len, sh_link: 0, sh_info: 0, sh_addralign: 1, sh_entsize: 0 });
s
}

/// Parses the fixture or fails the test.
pub fn elf_ok(bytes: &[u8]) -> Result<Elf64File, TestError> {
Ok(match parse_elf64(bytes) { Some(v) => v, None => (return Err(TestError::Bad)) })
}

/// A minimal ELF64 whose section table holds `count` zeroed headers: enough to prove that the
/// extended `e_shnum == 0` form keeps a count wider than 16 bits.
pub fn elf_wide_section_fixture(count: u64) -> Vec<u8> {
let total: u64 = 64 + count * 64;
let mut s: Vec<u8> = Vec::with_capacity(total as usize);
push_zeros(&mut s, total);
let _ = patch_u8(&mut s, 0, 0x7F);
let _ = patch_u8(&mut s, 1, b'E');
let _ = patch_u8(&mut s, 2, b'L');
let _ = patch_u8(&mut s, 3, b'F');
let _ = patch_u8(&mut s, 4, ELF_CLASS64);
let _ = patch_u8(&mut s, 5, ELF_DATA_2LSB);
let _ = patch_u8(&mut s, 6, ELF_VERSION_CURRENT);
let _ = patch_u16_le(&mut s, 16, ET_DYN);
let _ = patch_u16_le(&mut s, 18, EM_X86_64);
let _ = patch_u32_le(&mut s, 20, 1);
let _ = patch_u64_le(&mut s, 40, 64);
let _ = patch_u16_le(&mut s, 52, 64);
let _ = patch_u16_le(&mut s, 54, 56);
let _ = patch_u16_le(&mut s, 58, 64);
let _ = patch_u16_le(&mut s, 60, 0);
let _ = patch_u16_le(&mut s, 62, 0);
let _ = patch_u64_le(&mut s, 64 + 32, count);
s
}

/// The fixture with a second `Verneed` naming GLIBC 2.38, whose `vn_aux` is relative to its own
/// entry: reading it as an absolute offset finds the first entry's Vernaux instead.
pub fn elf_two_verneed_fixture() -> Vec<u8> {
let mut s: Vec<u8> = elf_fixture(false);
set_u64_le(&mut s, 0x4C0 + 32, 0x40);
// Verneed[0] at 0x280: one Vernaux at +0x10, next entry at +0x20.
set_u16_le(&mut s, 0x280, 1);
set_u16_le(&mut s, 0x282, 1);
set_u32_le(&mut s, 0x284, 1);
set_u32_le(&mut s, 0x288, 16);
set_u32_le(&mut s, 0x28C, 32);
set_u32_le(&mut s, 0x290, 0);
set_u16_le(&mut s, 0x294, 0);
set_u16_le(&mut s, 0x296, 2);
set_u32_le(&mut s, 0x298, 11);
set_u32_le(&mut s, 0x29C, 0);
// Verneed[1] at 0x2A0: one Vernaux at its own +0x10 (0x2B0), naming GLIBC_2.38.
set_u16_le(&mut s, 0x2A0, 1);
set_u16_le(&mut s, 0x2A2, 1);
set_u32_le(&mut s, 0x2A4, 1);
set_u32_le(&mut s, 0x2A8, 16);
set_u32_le(&mut s, 0x2AC, 0);
set_u32_le(&mut s, 0x2B0, 0);
set_u16_le(&mut s, 0x2B4, 0);
set_u16_le(&mut s, 0x2B6, 3);
set_u32_le(&mut s, 0x2B8, 33);
set_u32_le(&mut s, 0x2BC, 0);
patch_text(&mut s, 0x221, "GLIBC_2.38\0");
s
}

// ---------------------------------------------------------------------------------------------
// elf64.blood
// ---------------------------------------------------------------------------------------------
/// The header, both tables and the interpreter path read back exactly.
#[test]
fn elf64_reads_its_header_program_headers_sections_and_interpreter() {
rt::testing::check(|| {
let bytes: Vec<u8> = elf_fixture(false);
let file: Elf64File = elf_ok(&bytes)?;
assert_eq!(file.ehdr.e_type, ET_DYN);
assert_eq!(file.ehdr.e_machine, EM_X86_64);
assert_eq!(file.ehdr.e_shnum, 8);
assert_eq!(file.ehdr.e_shstrndx, 7);
assert_eq!(file.phdrs.len() as u64, 4);
assert_eq!(file.shdrs.len() as u64, 8);
assert!(interp(&bytes, &file) == Some(Str::lit("/lib64/ld-linux-x86-64.so.2")));
assert!(section_name(&bytes, &file, 1) == Some(Str::lit(".text")));
assert!(section_name(&bytes, &file, 3) == Some(Str::lit(".gnu.version_r")));
assert!(find_section(&bytes, &file, ".dynamic") == Some(6));
match section_bytes(&bytes, &file, 1) {
Some(v) => { assert!(v == &(&bytes)[0x140..0x180]); },
None => { assert!(false); },
}
assert!(matches!(find_phdr(&file, PT_DYNAMIC), Some(_)));
Ok(())
});
}

/// The extended section forms (`e_shnum == 0`, `e_shstrndx == SHN_XINDEX`) read the same sections.
#[test]
fn elf64_honours_extended_section_count_and_shn_xindex() {
rt::testing::check(|| {
let bytes: Vec<u8> = elf_fixture(true);
let file: Elf64File = elf_ok(&bytes)?;
assert_eq!(file.ehdr.e_shnum, 8);
assert_eq!(file.shdrs.len() as u64, 8);
assert_eq!(file.ehdr.e_shstrndx, 7);
assert!(section_name(&bytes, &file, 5) == Some(Str::lit(".llvm.dependent_libraries")));
Ok(())
});
}

/// A section count above 65,535 survives the extended `e_shnum == 0` form, and `e_shnum` is never
/// re-read from section 0's `sh_info` (that field belongs to `PN_XNUM`, not the section count).
#[test]
fn elf64_keeps_a_section_count_wider_than_u16_and_never_aliases_e_shnum_to_sh_info() {
rt::testing::check(|| {
let wide: Vec<u8> = elf_wide_section_fixture(65_537);
let file: Elf64File = elf_ok(&wide)?;
assert_eq!(file.ehdr.e_shnum, 65_537);
assert_eq!(file.shdrs.len() as u64, 65_537);
// `e_shnum == SHN_XINDEX` is not an escape: 0xFFFF sections stay 0xFFFF, never sh_info.
let mut many: Vec<u8> = elf_wide_section_fixture(65_537);
set_u16_le(&mut many, 60, 0xFFFF);
set_u32_le(&mut many, 64 + 44, 3);
let many_file: Elf64File = elf_ok(&many)?;
assert_eq!(many_file.shdrs.len() as u64, 65_535);
assert_eq!(many_file.ehdr.e_shnum, 65_535);
// `e_shstrndx == SHN_XINDEX` reads a wide `sh_link`: 0x10007 is not 7.
let mut index: Vec<u8> = elf_fixture(true);
set_u32_le(&mut index, 0x400 + 40, 0x1_0007);
let index_file: Elf64File = elf_ok(&index)?;
assert_eq!(index_file.ehdr.e_shstrndx, 0x1_0007);
assert!(matches!(section_name(&index, &index_file, 1), None));
Ok(())
});
}

/// `DT_NEEDED`, `DT_RELR` and `DT_RELRSZ` come out of the dynamic table.
#[test]
fn elf64_reads_dt_needed_and_the_dt_relr_presence_gate() {
rt::testing::check(|| {
let bytes: Vec<u8> = elf_fixture(false);
let file: Elf64File = elf_ok(&bytes)?;
let dyn_: DynamicInfo = match dynamic_info(&bytes, &file) { Some(v) => v, None => (return Err(TestError::Bad.into())) };
assert_eq!(dyn_.needed.len() as u64, 1);
let first: Str = dyn_.needed.get(0).cloned().ok_or(NotFound {}).unwrap_or_default();
assert_eq!(&*first, "libc.so.6");
assert!(dyn_.has_relr);
assert_eq!(dyn_.relr_size, 8);
Ok(())
});
}

/// The highest GLIBC symbol version is 2.34, and a rewritten 2.35 compares above a 2.34 ceiling.
#[test]
fn elf64_extracts_glibc_versions_and_compares_them_against_a_caller_s_ceiling() {
rt::testing::check(|| {
let bytes: Vec<u8> = elf_fixture(false);
let file: Elf64File = elf_ok(&bytes)?;
let needs: GlibcNeeds = match glibc_needs(&bytes, &file) { Some(v) => v, None => (return Err(TestError::Bad.into())) };
assert_eq!(needs.versions.len() as u64, 2);
assert_eq!(&*needs.max, "2.34");
assert!(matches!(compare_versions(&needs.max, "2.34"), Some(Ordering::Equal)));
assert!(matches!(compare_versions(&needs.max, "2.27"), Some(Ordering::Greater)));
// Same length, one digit up: 2.35.
let mut raised: Vec<u8> = elf_fixture(false);
set_u8(&mut raised, 0x214, b'5');
let higher: Elf64File = elf_ok(&raised)?;
let over: GlibcNeeds = match glibc_needs(&raised, &higher) { Some(v) => v, None => (return Err(TestError::Bad.into())) };
assert_eq!(&*over.max, "2.35");
assert!(matches!(compare_versions(&over.max, "2.34"), Some(Ordering::Greater)));
Ok(())
});
}

/// A second `Verneed`'s aux chain is reached through `at + vn_aux`, so its GLIBC_2.38 is read
/// instead of the first entry's Vernaux a second time.
#[test]
fn elf64_walks_every_verneed_entry_in_gnu_version_r() {
rt::testing::check(|| {
let bytes: Vec<u8> = elf_two_verneed_fixture();
let file: Elf64File = elf_ok(&bytes)?;
let needs: GlibcNeeds = match glibc_needs(&bytes, &file) { Some(v) => v, None => (return Err(TestError::Bad.into())) };
assert_eq!(needs.versions.len() as u64, 2);
let a: Str = needs.versions.get(0).cloned().ok_or(NotFound {}).unwrap_or_default();
let b: Str = needs.versions.get(1).cloned().ok_or(NotFound {}).unwrap_or_default();
assert_eq!(&*a, "2.34");
assert_eq!(&*b, "2.38");
assert_eq!(&*needs.max, "2.38");
assert!(matches!(compare_versions(&needs.max, "2.34"), Some(Ordering::Greater)));
Ok(())
});
}

/// The property note declares x86-64-v3; zeroing the bit clears the declaration.
#[test]
fn elf64_reads_gnu_property_x86_isa_1_needed_and_detects_x86_64_v3() {
rt::testing::check(|| {
let bytes: Vec<u8> = elf_fixture(false);
let file: Elf64File = elf_ok(&bytes)?;
let note: X86IsaNote = match x86_isa_needed(&bytes, &file) { Some(v) => v, None => (return Err(TestError::Bad.into())) };
assert!(note.present);
assert_eq!(note.needed, X86_ISA_1_V3);
assert!(declares_x86_64_v3(note));
assert!(declares_above_baseline(note));
let mut baseline: Vec<u8> = elf_fixture(false);
set_u8(&mut baseline, 0x2D8, 0);
let plain: Elf64File = elf_ok(&baseline)?;
let none: X86IsaNote = match x86_isa_needed(&baseline, &plain) { Some(v) => v, None => (return Err(TestError::Bad.into())) };
assert!(none.present);
assert!(!declares_x86_64_v3(none));
assert!(!declares_above_baseline(none));
Ok(())
});
}

/// The property note is not the first `SHT_NOTE` section: a build-id note before it must not hide
/// it, and an image with only non-property notes answers `present = false` rather than "unknown".
#[test]
fn elf64_scans_every_sht_note_section_for_the_property_note() {
rt::testing::check(|| {
let mut after: Vec<u8> = elf_fixture(false);
// No PT_NOTE program header: only the section table names the notes.
set_u32_le(&mut after, 232, 0);
// Section 4 becomes a GNU build-id note at 0x360; section 5 becomes the property note.
set_u32_le(&mut after, 0x500 + 4, SHT_NOTE);
set_u64_le(&mut after, 0x500 + 24, 0x360);
set_u64_le(&mut after, 0x500 + 32, 0x18);
set_u32_le(&mut after, 0x540 + 4, SHT_NOTE);
set_u64_le(&mut after, 0x540 + 24, 0x2C0);
set_u64_le(&mut after, 0x540 + 32, 0x20);
set_u32_le(&mut after, 0x360, 4);
set_u32_le(&mut after, 0x364, 8);
set_u32_le(&mut after, 0x368, 3);
patch_text(&mut after, 0x36C, "GNU\0");
let after_file: Elf64File = elf_ok(&after)?;
let found: X86IsaNote = match x86_isa_needed(&after, &after_file) { Some(v) => v, None => (return Err(TestError::Bad.into())) };
assert!(found.present);
assert_eq!(found.needed, X86_ISA_1_V3);
assert!(declares_x86_64_v3(found));
// Both SHT_NOTE sections are build-id notes now: no property note exists.
let mut plain: Vec<u8> = rt::clone_vec(&after);
set_u64_le(&mut plain, 0x540 + 24, 0x360);
set_u64_le(&mut plain, 0x540 + 32, 0x18);
let plain_file: Elf64File = elf_ok(&plain)?;
let absent: X86IsaNote = match x86_isa_needed(&plain, &plain_file) { Some(v) => v, None => (return Err(TestError::Bad.into())) };
assert!(!absent.present);
assert_eq!(absent.needed, 0);
assert!(!declares_x86_64_v3(absent));
Ok(())
});
}

/// A non-ELF buffer and every prefix cutting the header or section-header table answer `None`.
#[test]
fn elf64_refuses_a_wrong_magic_and_every_truncated_prefix() {
rt::testing::check(|| {
assert!(matches!(parse_elf64(b"not an elf"), None));
let bytes: Vec<u8> = elf_fixture(false);
let limits: [u64; 9] = [0, 1, 4, 16, 63, 64, 100, 0x400, 0x480];
let mut i: u64 = 0;
while i < limits.len() as u64 {
let cut: u64 = limits[i as usize];
assert!(matches!(parse_elf64(&(&bytes)[..cut as usize]), None));
i += 1;
}
Ok(())
});
}

/// Absurd table offsets and counts are refused without an overflow or a trap.
#[test]
fn elf64_refuses_overflowing_header_fields() {
rt::testing::check(|| {
let mut bytes: Vec<u8> = elf_fixture(false);
set_u64_le(&mut bytes, 40, 0xFFFF_FFFF_FFFF_FFFF);
assert!(matches!(parse_elf64(&bytes), None));
let mut many: Vec<u8> = elf_fixture(false);
set_u16_le(&mut many, 60, 0xFFFF);
set_u64_le(&mut many, 40, 0x5F0);
assert!(matches!(parse_elf64(&many), None));
let mut ph: Vec<u8> = elf_fixture(false);
set_u64_le(&mut ph, 32, 0xFFFF_FFFF_FFFF_FFF0);
assert!(matches!(parse_elf64(&ph), None));
Ok(())
});
}

/// A crafted `sh_offset`, `p_offset` or `DT_NEEDED` that would overflow an unchecked add answers
/// `None`, never an `integer_overflow` trap.
#[test]
fn elf64_refuses_offsets_that_overflow_a_64_bit_addition() {
rt::testing::check(|| {
// The section-name string table sits at the top of the address space.
let mut names: Vec<u8> = elf_fixture(false);
set_u64_le(&mut names, 0x400 + 7 * 64 + 24, 0xFFFF_FFFF_FFFF_FFFF);
let names_file: Elf64File = elf_ok(&names)?;
assert!(matches!(section_name(&names, &names_file, 1), None));
assert!(matches!(find_section(&names, &names_file, ".text"), None));
// A PT_LOAD whose vaddr-to-offset translation overflows.
let mut load: Vec<u8> = elf_fixture(false);
set_u64_le(&mut load, 64 + 8, 0xFFFF_FFFF_FFFF_FFF8);
set_u64_le(&mut load, 64 + 32, 0x50_0000);
let load_file: Elf64File = elf_ok(&load)?;
assert!(matches!(vaddr_to_offset(&load_file, 0x400200), None));
assert!(matches!(dynamic_info(&load, &load_file), None));
// A DT_NEEDED string offset above the string table.
let mut needed: Vec<u8> = elf_fixture(false);
set_u64_le(&mut needed, 0x188, 0xFFFF_FFFF_FFFF_FFFF);
let needed_file: Elf64File = elf_ok(&needed)?;
assert!(matches!(dynamic_info(&needed, &needed_file), None));
// A Verneed string table based at the top of the address space: the aux name offset has no
// room left above it.
let mut verneed: Vec<u8> = elf_fixture(false);
set_u64_le(&mut verneed, 0x480 + 24, 0xFFFF_FFFF_FFFF_0000);
set_u64_le(&mut verneed, 0x480 + 32, 0xFFFF_FFFF_FFFF_FFFF);
let verneed_file: Elf64File = elf_ok(&verneed)?;
assert!(matches!(glibc_needs(&verneed, &verneed_file), None));
Ok(())
});
}

// ---------------------------------------------------------------------------------------------
// ar / thin-ar
// ---------------------------------------------------------------------------------------------
/// A 60-byte archive member header with a decimal size and the `\x60\x0a` trailer.
pub fn ar_header(name: &str, size: u64) -> Vec<u8> {
let mut s: Vec<u8> = Vec::new();
let mut field: Str = Str::new();
field.push_str(name);
let mut i: u64 = field.len() as u64;
while i < 16 {
field.push_str(" ");
i += 1;
}
push_text(&mut s, &field);
push_text(&mut s, "0           ");
push_text(&mut s, "0     ");
push_text(&mut s, "0     ");
push_text(&mut s, "100644  ");
let mut dec: Str = Str::new();
rt::text::push_u64(&mut dec, size);
let mut k: u64 = dec.len() as u64;
while k < 10 {
dec.push_str(" ");
k += 1;
}
push_text(&mut s, &dec);
s.push(0x60);
s.push(10);
s
}

/// Appends one archive header built in a local, so its bytes never borrow a temporary.
pub fn push_ar_header(a: &mut Vec<u8>, name: &str, size: u64) {
let header: Vec<u8> = ar_header(name, size);
a.extend_from_slice(&header);
}

/// GNU long names through the `//` table, short names with a trailing slash, and a thin archive.
#[test]
fn ar_walks_short_long_and_thin_members() {
rt::testing::check(|| {
let mut a: Vec<u8> = Vec::new();
push_text(&mut a, "!<arch>");
a.push(10);
let mut table: Vec<u8> = Vec::new();
let long_at: u64 = table.len() as u64;
push_text(&mut table, "a-very-long-member-name.o/");
table.push(10);
push_ar_header(&mut a, "//", table.len() as u64);
a.extend_from_slice(&table);
a.push(0);
push_ar_header(&mut a, "first.o/", 3);
a.extend_from_slice(b"abc");
a.push(0);
let mut long_name: Str = Str::lit("/");
rt::text::push_u64(&mut long_name, long_at);
push_ar_header(&mut a, &long_name, 2);
a.extend_from_slice(b"xy");
let archive: Vec<u8> = a;
match parse_ar(&archive) {
Some(_) => {},
None => { assert!(false); },
}
let parsed: ArArchive = match parse_ar(&archive) { Some(v) => v, None => (return Err(TestError::Bad.into())) };
assert!(!parsed.thin);
assert_eq!(parsed.members.len() as u64, 3);
let m0: ArMember = match parsed.members.get(0).cloned().ok_or(NotFound {}) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
let m1: ArMember = match parsed.members.get(1).cloned().ok_or(NotFound {}) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
let m2: ArMember = match parsed.members.get(2).cloned().ok_or(NotFound {}) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
assert_eq!(&*m0.name, "//");
assert_eq!(&*m1.name, "first.o");
assert_eq!(&*m2.name, "a-very-long-member-name.o");
let mut thin: Vec<u8> = Vec::new();
push_text(&mut thin, "!<thin>");
thin.push(10);
push_ar_header(&mut thin, "one.o/", 0);
push_ar_header(&mut thin, "two.o/", 0);
let t: Vec<u8> = thin;
match parse_ar(&t) {
Some(_) => {},
None => { assert!(false); },
}
let tp: ArArchive = match parse_ar(&t) { Some(v) => v, None => (return Err(TestError::Bad.into())) };
assert!(tp.thin);
assert_eq!(tp.members.len() as u64, 2);
let t1: ArMember = match tp.members.get(1).cloned().ok_or(NotFound {}) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
assert_eq!(&*t1.name, "two.o");
// BSD #1/N inline names: ten name bytes, then three data bytes.
let mut bsd: Vec<u8> = Vec::new();
push_text(&mut bsd, "!<arch>");
bsd.push(10);
push_ar_header(&mut bsd, "#1/10", 13);
bsd.extend_from_slice(b"bsdname.o\0");
bsd.extend_from_slice(b"xyz");
bsd.push(0);
let b: Vec<u8> = bsd;
match parse_ar(&b) {
Some(_) => {},
None => { assert!(false); },
}
let bp: ArArchive = match parse_ar(&b) { Some(v) => v, None => (return Err(TestError::Bad.into())) };
let b0: ArMember = match bp.members.get(0).cloned().ok_or(NotFound {}) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
assert_eq!(&*b0.name, "bsdname.o");
Ok(())
});
}

/// A thin archive keeps headers only: a member's `size` names an external file, so no payload
/// follows (never `size > remaining`), and the `//` string table is the one member that still
/// carries bytes, so the walker must step over all of them.
#[test]
fn ar_walks_thin_external_sizes_and_the_thin_string_table() {
rt::testing::check(|| {
let mut a: Vec<u8> = Vec::new();
push_text(&mut a, "!<thin>");
a.push(10);
let mut table: Vec<u8> = Vec::new();
push_text(&mut table, "a-very-long-member-name0.o/");
table.push(10);
push_ar_header(&mut a, "//", table.len() as u64);
a.extend_from_slice(&table);
push_ar_header(&mut a, "/", 4);
a.extend_from_slice(b"\0\0\0\0");
// An external member with no payload at all, sized far past the archive's own bytes.
push_ar_header(&mut a, "big.o/", 4_294_967_296);
push_ar_header(&mut a, "next.o/", 42);
push_ar_header(&mut a, "/0", 1);
let archive: Vec<u8> = a;
let parsed: ArArchive = match parse_ar(&archive) { Some(v) => v, None => (return Err(TestError::Bad.into())) };
assert!(parsed.thin);
assert_eq!(parsed.members.len() as u64, 5);
let m0: ArMember = match parsed.members.get(0).cloned().ok_or(NotFound {}) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
let m1: ArMember = match parsed.members.get(1).cloned().ok_or(NotFound {}) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
let m2: ArMember = match parsed.members.get(2).cloned().ok_or(NotFound {}) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
let m3: ArMember = match parsed.members.get(3).cloned().ok_or(NotFound {}) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
let m4: ArMember = match parsed.members.get(4).cloned().ok_or(NotFound {}) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
assert_eq!(&*m0.name, "//");
assert!(m0.is_string_table);
assert_eq!(&*m1.name, "/");
assert!(m1.is_symbol_table);
assert_eq!(&*m2.name, "big.o");
assert_eq!(m2.size, 4_294_967_296);
assert_eq!(&*m3.name, "next.o");
assert_eq!(m3.size, 42);
assert_eq!(&*m4.name, "a-very-long-member-name0.o");
Ok(())
});
}

/// GNU 64-bit `/SYM64/` symbol table members are recognized as symbol tables rather than
/// failing the GNU `/N` decimal long-name branch (both regular and thin archives).
#[test]
fn ar_parses_gnu_sym64_symbol_table_members() {
rt::testing::check(|| {
let mut a: Vec<u8> = Vec::new();
push_text(&mut a, "!<arch>");
a.push(10);
push_ar_header(&mut a, "/SYM64/", 8);
a.extend_from_slice(b"\0\0\0\0\0\0\0\0");
push_ar_header(&mut a, "first.o/", 3);
a.extend_from_slice(b"abc");
a.push(0);
let archive: Vec<u8> = a;
let parsed: ArArchive = match parse_ar(&archive) { Some(v) => v, None => (return Err(TestError::Bad.into())) };
assert!(!parsed.thin);
assert_eq!(parsed.members.len() as u64, 2);
let m0: ArMember = match parsed.members.get(0).cloned().ok_or(NotFound {}) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
let m1: ArMember = match parsed.members.get(1).cloned().ok_or(NotFound {}) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
assert!(m0.is_symbol_table);
assert_eq!(&*m0.name, "/SYM64/");
assert_eq!(m0.size, 8);
assert!(!m1.is_symbol_table);
assert_eq!(&*m1.name, "first.o");
assert_eq!(m1.size, 3);
// Thin archive with /SYM64/ symbol table + // string table + external long-named member.
let mut thin: Vec<u8> = Vec::new();
push_text(&mut thin, "!<thin>");
thin.push(10);
push_ar_header(&mut thin, "/SYM64/", 8);
thin.extend_from_slice(b"\0\0\0\0\0\0\0\0");
let mut table: Vec<u8> = Vec::new();
push_text(&mut table, "very-long-sym64-member.o/");
table.push(10);
push_ar_header(&mut thin, "//", table.len() as u64);
thin.extend_from_slice(&table);
push_ar_header(&mut thin, "/0", 128);
let tbuf: Vec<u8> = thin;
let tp: ArArchive = match parse_ar(&tbuf) { Some(v) => v, None => (return Err(TestError::Bad.into())) };
assert!(tp.thin);
assert_eq!(tp.members.len() as u64, 3);
let tm0: ArMember = match tp.members.get(0).cloned().ok_or(NotFound {}) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
let tm2: ArMember = match tp.members.get(2).cloned().ok_or(NotFound {}) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
assert!(tm0.is_symbol_table && tm0.name == "/SYM64/");
assert!(tm2.name == "very-long-sym64-member.o" && tm2.size == 128);
Ok(())
});
}

/// A truncated or non-archive buffer is refused.
#[test]
fn ar_refuses_a_wrong_magic_and_truncated_headers() {
rt::testing::check(|| {
assert!(matches!(parse_ar(b"!<arch>"), None));
assert!(matches!(parse_ar(b"notar!!!"), None));
let mut a: Vec<u8> = Vec::new();
push_text(&mut a, "!<arch>");
a.push(10);
push_ar_header(&mut a, "x.o/", 100);
a.extend_from_slice(b"short");
assert!(matches!(parse_ar(&a), None));
Ok(())
});
}

// ---------------------------------------------------------------------------------------------
// macho64.blood
// ---------------------------------------------------------------------------------------------
/// Writes a load-command header.
pub fn put_cmd(s: &mut Vec<u8>, at: u64, cmd: u32, size: u32) {
let _ = patch_u32_le(s, at, cmd);
let _ = patch_u32_le(s, at + 4, size);
}

/// Writes one `segment_command_64` (72 bytes).
pub fn put_segment(s: &mut Vec<u8>, at: u64, name: &str, vmaddr: u64, vmsize: u64, fileoff: u64, filesize: u64, nsects: u32, flags: u32) {
put_cmd(s, at, LC_SEGMENT_64, (72 + nsects as u64 * 80) as u32);
patch_text(s, at + 8, name);
let _ = patch_u64_le(s, at + 24, vmaddr);
let _ = patch_u64_le(s, at + 32, vmsize);
let _ = patch_u64_le(s, at + 40, fileoff);
let _ = patch_u64_le(s, at + 48, filesize);
let _ = patch_u32_le(s, at + 56, 7);
let _ = patch_u32_le(s, at + 60, 5);
let _ = patch_u32_le(s, at + 64, nsects);
let _ = patch_u32_le(s, at + 68, flags);
}

/// Writes one `section_64` (80 bytes).
pub fn put_section(s: &mut Vec<u8>, at: u64, sectname: &str, segname: &str, addr: u64, size: u64, offset: u32, flags: u32) {
patch_text(s, at, sectname);
patch_text(s, at + 16, segname);
let _ = patch_u64_le(s, at + 32, addr);
let _ = patch_u64_le(s, at + 40, size);
let _ = patch_u32_le(s, at + 48, offset);
let _ = patch_u32_le(s, at + 52, 4);
let _ = patch_u32_le(s, at + 56, 0);
let _ = patch_u32_le(s, at + 60, 0);
let _ = patch_u32_le(s, at + 64, flags);
}

/// A 0x500-byte Mach-O 64 executable: `__TEXT` and `__LINKEDIT` segments, one `__text` section,
/// one `LC_LOAD_DYLIB` to libSystem, `LC_BUILD_VERSION` macOS 15.0, `LC_UUID`, `LC_MAIN`,
/// `LC_SYMTAB`, `LC_DYSYMTAB` and (unless `with_signature` is false) `LC_CODE_SIGNATURE` whose
/// 128-byte placeholder the signer replaces.
pub fn macho_fixture(uuid_byte: u8, with_signature: bool) -> Vec<u8> {
let text_cmd_size: u64 = 152;
let dylib_size: u64 = 56;
let sig_cmd_size: u64 = if with_signature {
16
} else {
0
};
let cmds: u64 = text_cmd_size + 72 + dylib_size + 24 + 24 + 24 + 24 + 80 + sig_cmd_size;
let mut s: Vec<u8> = Vec::with_capacity(0x500);
push_zeros(&mut s, 0x500);
let _ = patch_u32_le(&mut s, 0, MH_MAGIC_64);
let _ = patch_u32_le(&mut s, 4, CPU_TYPE_ARM64);
let _ = patch_u32_le(&mut s, 8, 0);
let _ = patch_u32_le(&mut s, 12, MH_EXECUTE);
let ncmds: u32 = if with_signature {
9
} else {
8
};
let _ = patch_u32_le(&mut s, 16, ncmds);
let _ = patch_u32_le(&mut s, 20, cmds as u32);
let _ = patch_u32_le(&mut s, 24, 0x0020_0085);
let _ = patch_u32_le(&mut s, 28, 0);
let mut at: u64 = 32;
put_segment(&mut s, at, "__TEXT", 0x1_0000_0000, 0x4000, 0, 0x400, 1, 0);
put_section(&mut s, at + 72, "__text", "__TEXT", 0x1_0000_0300, 0x40, 0x300, 0x8000_0400);
at += text_cmd_size;
put_segment(&mut s, at, "__LINKEDIT", 0x1_0000_4000, 0x4000, 0x400, 0x100, 0, 0);
at += 72;
put_cmd(&mut s, at, LC_LOAD_DYLIB, dylib_size as u32);
let _ = patch_u32_le(&mut s, at + 8, 24);
let _ = patch_u32_le(&mut s, at + 12, 0x0102_0304);
let _ = patch_u32_le(&mut s, at + 16, 0x0001_0000);
let _ = patch_u32_le(&mut s, at + 20, 0x0001_0000);
patch_text(&mut s, at + 24, "/usr/lib/libSystem.B.dylib");
at += dylib_size;
put_cmd(&mut s, at, LC_BUILD_VERSION, 24);
let _ = patch_u32_le(&mut s, at + 8, PLATFORM_MACOS);
let _ = patch_u32_le(&mut s, at + 12, 0x000F_0000);
let _ = patch_u32_le(&mut s, at + 16, 0x000F_0000);
let _ = patch_u32_le(&mut s, at + 20, 0);
at += 24;
put_cmd(&mut s, at, LC_UUID, 24);
let mut k: u64 = 0;
while k < 16 {
let _ = patch_u8(&mut s, at + 8 + k, uuid_byte);
k += 1;
}
at += 24;
put_cmd(&mut s, at, LC_MAIN, 24);
let _ = patch_u64_le(&mut s, at + 8, 0x300);
let _ = patch_u64_le(&mut s, at + 16, 0);
at += 24;
put_cmd(&mut s, at, LC_SYMTAB, 24);
let _ = patch_u32_le(&mut s, at + 8, 0x400);
let _ = patch_u32_le(&mut s, at + 12, 2);
let _ = patch_u32_le(&mut s, at + 16, 0x420);
let _ = patch_u32_le(&mut s, at + 20, 0x20);
at += 24;
put_cmd(&mut s, at, LC_DYSYMTAB, 80);
let _ = patch_u32_le(&mut s, at + 8, 0);
let _ = patch_u32_le(&mut s, at + 12, 1);
at += 80;
if with_signature {
put_cmd(&mut s, at, LC_CODE_SIGNATURE, 16);
let _ = patch_u32_le(&mut s, at + 8, 0x480);
let _ = patch_u32_le(&mut s, at + 12, 0x80);
let _ = patch_u32_be(&mut s, 0x480, CS_SUPERBLOB_MAGIC);
at += 16;
}
let _ = at;
s
}

/// Parses the fixture or fails the test.
pub fn macho_ok(bytes: &[u8]) -> Result<Mach64File, TestError> {
Ok(match parse_macho64(bytes) { Some(v) => v, None => (return Err(TestError::Bad)) })
}

/// A Mach-O whose `LC_BUILD_VERSION` is only 16 bytes: its `sdk` and `ntools` fields are not
/// there, so the command must be ignored rather than read from the command that follows it.
pub fn macho_short_build_fixture() -> Vec<u8> {
let mut s: Vec<u8> = Vec::with_capacity(0x80);
push_zeros(&mut s, 0x80);
let _ = patch_u32_le(&mut s, 0, MH_MAGIC_64);
let _ = patch_u32_le(&mut s, 4, CPU_TYPE_X86_64);
let _ = patch_u32_le(&mut s, 12, MH_EXECUTE);
let _ = patch_u32_le(&mut s, 16, 2);
let _ = patch_u32_le(&mut s, 20, 40);
put_cmd(&mut s, 32, LC_BUILD_VERSION, 16);
let _ = patch_u32_le(&mut s, 40, PLATFORM_MACOS);
let _ = patch_u32_le(&mut s, 44, 0x000F_0000);
put_cmd(&mut s, 48, LC_UUID, 24);
s
}

/// The header, segments, section, dylib, build version, UUID, entry point and linkedit ranges.
#[test]
fn macho64_reads_segments_dylibs_build_version_uuid_and_signature() {
rt::testing::check(|| {
let bytes: Vec<u8> = macho_fixture(0xAA, true);
let file: Mach64File = macho_ok(&bytes)?;
assert_eq!(file.header.magic, MH_MAGIC_64);
assert_eq!(file.header.cputype, CPU_TYPE_ARM64);
assert_eq!(file.header.filetype, MH_EXECUTE);
assert_eq!(file.header.ncmds, 9);
assert_eq!(file.segments.len() as u64, 2);
assert_eq!(file.sections.len() as u64, 1);
let text: Segment64 = match segment_by_name(&file, "__TEXT") { Some(v) => v, None => (return Err(TestError::Bad.into())) };
assert_eq!(&*text.name(), "__TEXT");
assert_eq!(text.vmaddr, 0x1_0000_0000);
let sec: Section64 = match section_by_name(&file, "__TEXT", "__text") { Some(v) => v, None => (return Err(TestError::Bad.into())) };
assert_eq!(&*sec.name(), "__text");
assert_eq!(sec.size, 0x40);
assert!(sec.executable());
let libs: Vec<Str> = linked_dylibs(&file);
assert_eq!(libs.len() as u64, 1);
let lib: Str = libs.get(0).cloned().ok_or(NotFound {}).unwrap_or_default();
assert_eq!(&*lib, "/usr/lib/libSystem.B.dylib");
// `dylib_command` carries `timestamp` at +12 and the two versions after it.
let dylib: Dylib = match file.dylibs.get(0).copied().ok_or(NotFound {}) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
assert_eq!(dylib.current_version, 0x0001_0000);
assert_eq!(dylib.compatibility_version, 0x0001_0000);
assert_eq!(non_system_dylibs(&file).len() as u64, 0);
match file.build {
Some(build) => {
assert_eq!(build.platform, PLATFORM_MACOS);
assert_eq!(decode_version(build.minos).major, 15);
assert!(builds_for_macos_15(&file));
},
None => { assert!(false); },
}
match file.uuid {
Some(id) => { assert_eq!(id[0], 0xAA); },
None => { assert!(false); },
}
assert!(file.entryoff == Some(0x300));
match file.code_signature {
Some(sig) => {
assert_eq!(sig.dataoff, 0x480);
assert_eq!(sig.datasize, 0x80);
},
None => { assert!(false); },
}
assert!(matches!(file.chained_fixups, None));
assert!(matches!(file.symtab, Some(_)));
assert!(matches!(file.dysymtab, Some(_)));
Ok(())
});
}

/// A universal header's slice table is read, and the requested architecture picks its slice.
#[test]
fn macho64_reads_fat_magic_slices_and_picks_by_cputype() {
rt::testing::check(|| {
let mut s: Vec<u8> = Vec::with_capacity(0x2100);
push_zeros(&mut s, 0x2100);
let _ = patch_u32_be(&mut s, 0, FAT_MAGIC);
let _ = patch_u32_be(&mut s, 4, 2);
let _ = patch_u32_be(&mut s, 8, CPU_TYPE_X86_64);
let _ = patch_u32_be(&mut s, 12, 3);
let _ = patch_u32_be(&mut s, 16, 0x1000);
let _ = patch_u32_be(&mut s, 20, 0x100);
let _ = patch_u32_be(&mut s, 24, 12);
let _ = patch_u32_be(&mut s, 28, CPU_TYPE_ARM64);
let _ = patch_u32_be(&mut s, 32, 0);
let _ = patch_u32_be(&mut s, 36, 0x2000);
let _ = patch_u32_be(&mut s, 40, 0x100);
let _ = patch_u32_be(&mut s, 44, 12);
let fat: Vec<u8> = s;
let slices: Vec<FatSlice> = fat_slices(&fat);
assert_eq!(slices.len() as u64, 2);
let first: FatSlice = match slices.get(0).copied().ok_or(NotFound {}) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
assert_eq!(first.cputype, CPU_TYPE_X86_64);
assert_eq!(first.offset, 0x1000);
let picked: (u64, u64) = match pick_slice(&fat, CPU_TYPE_ARM64) { Some(v) => v, None => (return Err(TestError::Bad.into())) };
assert_eq!(picked.0, 0x2000);
assert_eq!(picked.1, 0x100);
let fallback: (u64, u64) = match pick_slice(&fat, 0) { Some(v) => v, None => (return Err(TestError::Bad.into())) };
assert_eq!(fallback.0, 0x1000);
Ok(())
});
}

/// A `FAT_CIGAM` header is the same universal table in the other byte order: its slice entries are
/// little-endian, so the reader must swap them rather than report a thin image with a broken magic.
#[test]
fn macho64_reads_a_byte_swapped_fat_cigam_slice_table() {
rt::testing::check(|| {
let mut s: Vec<u8> = Vec::with_capacity(0x40);
push_zeros(&mut s, 0x40);
// `FAT_CIGAM` on disk is `be ba fe ca`, the byte-swapped `FAT_MAGIC`, and its fields follow
// that same little-endian order.
let _ = patch_u32_be(&mut s, 0, FAT_CIGAM);
let _ = patch_u32_le(&mut s, 4, 1);
let _ = patch_u32_le(&mut s, 8, CPU_TYPE_ARM64);
let _ = patch_u32_le(&mut s, 12, 0);
let _ = patch_u32_le(&mut s, 16, 0x1000);
let _ = patch_u32_le(&mut s, 20, 0x100);
let _ = patch_u32_le(&mut s, 24, 12);
let bytes: Vec<u8> = s;
assert!(matches!(mach_magic(&bytes), MachMagic::Universal));
let header: FatHeader = match fat_header(&bytes) { Some(v) => v, None => (return Err(TestError::Bad.into())) };
assert_eq!(header.slots, 1);
assert!(!header.wide);
assert!(header.swapped);
let slices: Vec<FatSlice> = fat_slices(&bytes);
assert_eq!(slices.len() as u64, 1);
let first: FatSlice = match slices.get(0).copied().ok_or(NotFound {}) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
assert_eq!(first.cputype, CPU_TYPE_ARM64);
assert_eq!(first.offset, 0x1000);
assert_eq!(first.size, 0x100);
assert_eq!(first.align, 12);
Ok(())
});
}

/// A `FAT_MAGIC_64` table's entries are 32 bytes wide with 64-bit slice offsets, so the one slice
/// decode must read each field at its own stride rather than the 32-bit layout's.
#[test]
fn macho64_reads_fat_magic_64_wide_slice_entries() {
rt::testing::check(|| {
let mut s: Vec<u8> = Vec::with_capacity(0x40);
push_zeros(&mut s, 0x40);
let _ = patch_u32_be(&mut s, 0, FAT_MAGIC_64);
let _ = patch_u32_be(&mut s, 4, 1);
let _ = patch_u32_be(&mut s, 8, CPU_TYPE_X86_64);
let _ = patch_u32_be(&mut s, 12, 3);
let _ = patch_u64_be(&mut s, 16, 0x1_0000);
let _ = patch_u64_be(&mut s, 24, 0x200);
let _ = patch_u32_be(&mut s, 32, 14);
let fat: Vec<u8> = s;
let header: FatHeader = match fat_header(&fat) { Some(v) => v, None => (return Err(TestError::Bad.into())) };
assert_eq!(header.slots, 1);
assert!(header.wide);
assert!(!header.swapped);
let slices: Vec<FatSlice> = fat_slices(&fat);
assert_eq!(slices.len() as u64, 1);
let first: FatSlice = match slices.get(0).copied().ok_or(NotFound {}) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
assert_eq!(first.cputype, CPU_TYPE_X86_64);
assert_eq!(first.offset, 0x1_0000);
assert_eq!(first.size, 0x200);
assert_eq!(first.align, 14);
Ok(())
});
}

/// Every load command comes from one region bounded by the header's own `sizeofcmds`, and the
/// cursor answers each command's kind, offset and size before refusing a tenth.
#[test]
fn macho64_walks_every_load_command_through_one_bounded_region() {
rt::testing::check(|| {
let bytes: Vec<u8> = macho_fixture(0xAD, true);
let file: Mach64File = macho_ok(&bytes)?;
let bounds: LoadCommands = match load_commands(&file) { Some(v) => v, None => (return Err(TestError::Bad.into())) };
assert_eq!(bounds.first, MACH_HEADER_LEN);
assert_eq!(bounds.count, 9);
assert_eq!(bounds.end, MACH_HEADER_LEN + 472);
let mut cmds: LoadCommandCursor = bounds.cursor();
let first: LoadCommand = match cmds.next(&bytes) { Some(v) => v, None => (return Err(TestError::Bad.into())) };
assert_eq!(first.cmd, LC_SEGMENT_64);
assert_eq!(first.at, 32);
assert_eq!(first.size, 152);
let second: LoadCommand = match cmds.next(&bytes) { Some(v) => v, None => (return Err(TestError::Bad.into())) };
assert_eq!(second.at, 184);
let mut seen: u64 = 2;
let mut last: LoadCommand = second;
while !cmds.done() {
let lc: LoadCommand = match cmds.next(&bytes) { Some(v) => v, None => (return Err(TestError::Bad.into())) };
assert!(lc.size >= 8);
assert_eq!(lc.size % 4, 0);
last = lc;
seen += 1;
}
assert_eq!(seen, 9);
assert_eq!(last.cmd, LC_CODE_SIGNATURE);
assert_eq!(last.at, 488);
assert_eq!(last.size, 16);
assert!(cmds.exhausted());
assert!(matches!(cmds.next(&bytes), None));
Ok(())
});
}

/// A `cmdsize` that is not a multiple of four cannot be a load command: the reader refuses it
/// instead of walking a half-word into the next command's header.
#[test]
fn macho64_refuses_a_load_command_whose_cmdsize_is_not_a_multiple_of_four() {
rt::testing::check(|| {
let mut s: Vec<u8> = Vec::with_capacity(0x80);
push_zeros(&mut s, 0x80);
let _ = patch_u32_le(&mut s, 0, MH_MAGIC_64);
let _ = patch_u32_le(&mut s, 4, CPU_TYPE_ARM64);
let _ = patch_u32_le(&mut s, 12, MH_EXECUTE);
let _ = patch_u32_le(&mut s, 16, 1);
let _ = patch_u32_le(&mut s, 20, 24);
put_cmd(&mut s, 32, 0x60, 24);
let even: Vec<u8> = s;
assert!(matches!(parse_macho64(&even), Some(_)));
let mut odd: Vec<u8> = rt::clone_vec(&even);
set_u32_le(&mut odd, 20, 26);
set_u32_le(&mut odd, 36, 26);
assert!(matches!(parse_macho64(&odd), None));
Ok(())
});
}

/// A 16-byte `LC_BUILD_VERSION` is smaller than its 24-byte fixed header: the reader must
/// reject the malformed Mach-O image instead of skipping or over-reading it.
#[test]
fn macho64_rejects_a_build_version_command_too_short_for_its_fields() {
rt::testing::check(|| {
let bytes: Vec<u8> = macho_short_build_fixture();
assert!(matches!(parse_macho64(&bytes), None));
Ok(())
});
}

/// Linkedit offsets are slice-relative, so a FAT slice's `LC_CODE_SIGNATURE` range must be moved
/// by the slice's own file offset before it names bytes in the file a compare walks.
#[test]
fn macho64_moves_a_fat_slice_s_signature_noise_range_by_its_slice_offset() {
rt::testing::check(|| {
let inner: Vec<u8> = macho_fixture(0x99, true);
let slice_at: u64 = 0x1000;
let mut s: Vec<u8> = Vec::with_capacity((slice_at + inner.len() as u64) as usize);
push_zeros(&mut s, slice_at);
let _ = patch_u32_be(&mut s, 0, FAT_MAGIC);
let _ = patch_u32_be(&mut s, 4, 1);
let _ = patch_u32_be(&mut s, 8, CPU_TYPE_ARM64);
let _ = patch_u32_be(&mut s, 12, 0);
let _ = patch_u32_be(&mut s, 16, slice_at as u32);
let _ = patch_u32_be(&mut s, 20, inner.len() as u64 as u32);
let _ = patch_u32_be(&mut s, 24, 12);
s.extend_from_slice(&inner);
let fat: Vec<u8> = s;
let file: Mach64File = macho_ok(&fat)?;
assert_eq!(file.slice_offset, slice_at);
let ranges: Vec<NoiseRange> = noise_ranges(&fat, &file);
assert_eq!(ranges.len() as u64, 2);
let sig: NoiseRange = match ranges.get(1).copied().ok_or(NotFound {}) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
assert!(matches!(sig.reason, NoiseReason::CodeSignature));
assert_eq!(sig.start, slice_at + 0x480);
assert_eq!(sig.end, slice_at + 0x500);
Ok(())
});
}

/// The noise ranges are the UUID payload and the signature blob, and stabilizing two links that
/// differ only there makes them byte-equal.
#[test]
fn macho64_finds_noise_ranges_and_stabilizes_two_links() {
rt::testing::check(|| {
let plain: Vec<u8> = macho_fixture(0xAA, true);
let file: Mach64File = macho_ok(&plain)?;
let ranges: Vec<NoiseRange> = noise_ranges(&plain, &file);
assert_eq!(ranges.len() as u64, 2);
let r0: NoiseRange = match ranges.get(0).copied().ok_or(NotFound {}) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
let r1: NoiseRange = match ranges.get(1).copied().ok_or(NotFound {}) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
assert!(matches!(r0.reason, NoiseReason::Uuid));
assert_eq!(r0.start, 32 + 152 + 72 + 56 + 24 + 8);
assert!(matches!(r1.reason, NoiseReason::CodeSignature));
assert_eq!(r1.start, 0x480);
assert_eq!(r1.end, 0x500);
let a_image: Vec<u8> = macho_fixture(0xAA, true);
let b_image: Vec<u8> = macho_fixture(0xBB, true);
let a_file: Mach64File = macho_ok(&a_image)?;
let b_file: Mach64File = macho_ok(&b_image)?;
let a: Vec<u8> = stabilize_image(&a_image, &a_file);
let b: Vec<u8> = stabilize_image(&b_image, &b_file);
assert!(&a == &b);
Ok(())
});
}

/// A Mach-O magic is required, and every prefix cutting the header or load commands (`0x1F8`
/// bytes here) answers `None` without a trap; once load commands are complete (`0x400`),
/// `parse_macho64` succeeds and downstream readers reject the truncated `__LINKEDIT` payload.
#[test]
fn macho64_refuses_a_wrong_magic_and_every_truncated_prefix() {
rt::testing::check(|| {
assert!(matches!(parse_macho64(b"not macho"), None));
let bytes: Vec<u8> = macho_fixture(0xAA, true);
let limits: [u64; 8] = [0, 1, 4, 31, 32, 64, 300, 0x1F7];
let mut i: u64 = 0;
while i < limits.len() as u64 {
assert!(matches!(parse_macho64(&(&bytes)[..limits[i as usize] as usize]), None));
i += 1;
}
let hdr_only = &(&bytes)[..0x400];
match parse_macho64(hdr_only) {
Some(parsed) => {
assert!(matches!(defined_external_symbols(hdr_only, &parsed), None));
assert!(verify_refusal(hdr_only) == Some(VerifyError::Truncated));
},
None => { assert!(false); },
}
let mut wild: Vec<u8> = macho_fixture(0xAA, true);
set_u32_le(&mut wild, 16, 0xFFFF_FFFF);
assert!(matches!(parse_macho64(&wild), None));
let mut huge: Vec<u8> = macho_fixture(0xAA, true);
set_u32_le(&mut huge, 20, 0xFFFF_FFFF);
assert!(matches!(parse_macho64(&huge), None));
Ok(())
});
}

// ---------------------------------------------------------------------------------------------
// codesign.blood
// ---------------------------------------------------------------------------------------------
/// The verifier's refusal for `bytes`, so a test asserts one error without repeating try/catch.
pub fn verify_refusal(bytes: &[u8]) -> Option<VerifyError> {
match 'try_10: {
let _ = match verify_adhoc(bytes) { Ok(v) => v, Err(e) => break 'try_10 Err(e) };
Ok(None)
} { Ok(v) => v, Err(e) => Some(e), }
}

/// The signer's refusal for `image`, so a test asserts one error without repeating try/catch.
pub fn sign_refusal(image: Vec<u8>, identifier: &str) -> Option<CodeSignError> {
match 'try_11: {
let _ = match sign_adhoc(image, identifier) { Ok(v) => v, Err(e) => break 'try_11 Err(e) };
Ok(None)
} { Ok(v) => v, Err(e) => Some(e), }
}

/// The directory reader's refusal for `bytes`, so a test asserts one error without repeating try/catch.
pub(crate) fn read_dir_refusal(bytes: &[u8], parts: SignatureParts) -> Option<CodeDirectoryError> {
match 'try_12: {
let _ = match read_code_directory(bytes, parts) { Ok(v) => v, Err(e) => break 'try_12 Err(e) };
Ok(None)
} { Ok(v) => v, Err(e) => Some(e), }
}

/// The signed CodeDirectory says what Apple's `amfi` expects, and the verifier recomputes it.
#[test]
fn codesign_signs_ad_hoc_and_verifies_every_field() {
rt::testing::check(|| {
let image: Vec<u8> = macho_fixture(0x11, true);
let signed: SignedImage = match sign_adhoc(image, "com.example.tool") { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
assert_eq!(signed.signature.dataoff, 0x480);
assert_eq!(signed.signature.pages, 1);
assert_eq!(signed.signature.datasize, 20 + 88 + 17 + 32);
assert_eq!(signed.image.len() as u64, 0x480 + signed.signature.datasize);
let flags_off: u64 = 0x480 + CS_SUPERBLOB_HEADER_LEN + CS_CD_FLAGS_OFF;
assert!(u32_be(&signed.image, flags_off) == Some(CS_ADHOC | CS_LINKER_SIGNED));
let verified: VerifiedSignature = match verify_adhoc(&signed.image) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
assert_eq!(&*verified.identifier, "com.example.tool");
assert_eq!(verified.pages, 1);
assert_eq!(verified.code_limit, 0x480);
assert_eq!(verified.dataoff, 0x480);
let file: Mach64File = macho_ok(&signed.image)?;
let linkedit: Segment64 = match segment_by_name(&file, "__LINKEDIT") { Some(v) => v, None => (return Err(TestError::Bad.into())) };
assert_eq!(linkedit.filesize, 0x80 + signed.signature.datasize);
assert_eq!(linkedit.vmsize, 0x4000);
match file.code_signature {
Some(sig) => {
assert!(sig.datasize as u64 == signed.signature.datasize);
// The parse recorded the command itself, so a signer patches it without a second walk.
assert_eq!(sig.command_offset, 32 + 152 + 72 + 56 + 24 + 24 + 24 + 24 + 80);
},
None => { assert!(false); },
}
assert!(is_signed(&signed.image));
Ok(())
});
}

/// A different identifier changes the hashed header but still verifies; the page hash covers it.
#[test]
fn codesign_identifiers_of_different_lengths_verify() {
rt::testing::check(|| {
let image: Vec<u8> = macho_fixture(0x22, true);
let signed: SignedImage = match sign_adhoc(image, "a-much-longer.identifier.for.the.test") { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
let verified: VerifiedSignature = match verify_adhoc(&signed.image) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
assert_eq!(&*verified.identifier, "a-much-longer.identifier.for.the.test");
assert_eq!(verified.pages, 1);
Ok(())
});
}

/// Flipping one covered byte fails the page hash; an image with no signature command cannot sign.
#[test]
fn codesign_refuses_a_tampered_page_and_a_missing_command() {
rt::testing::check(|| {
let image: Vec<u8> = macho_fixture(0x33, true);
let signed: SignedImage = match sign_adhoc(image, "com.example.tool") { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
let mut bad: Vec<u8> = rt::clone_vec(&signed.image);
set_u8(&mut bad, 0x300, 0xFF);
let outcome: Option<VerifyError> = match 'try_13: {
let _ = match verify_adhoc(&bad) { Ok(v) => v, Err(e) => break 'try_13 Err(e) };
Ok(None)
} { Ok(v) => v, Err(e) => Some(e), };
assert!(outcome == Some(VerifyError::BadHash(0)));
let unsignable: Vec<u8> = macho_fixture(0x44, false);
assert!(!is_signed(&unsignable));
let refused: Option<CodeSignError> = match 'try_14: {
let _ = match sign_adhoc(unsignable, "com.example.tool") { Ok(v) => v, Err(e) => break 'try_14 Err(e) };
Ok(None)
} { Ok(v) => v, Err(e) => Some(e), };
assert!(refused == Some(CodeSignError::NoCodeSignature));
Ok(())
});
}

/// A truncated image is refused by both the signer and the verifier.
#[test]
fn codesign_refuses_truncated_images() {
rt::testing::check(|| {
let image: Vec<u8> = macho_fixture(0x55, true);
let outcome: Option<VerifyError> = match 'try_15: {
let _ = match verify_adhoc(&(&image)[..16]) { Ok(v) => v, Err(e) => break 'try_15 Err(e) };
Ok(None)
} { Ok(v) => v, Err(e) => Some(e), };
assert!(outcome == Some(VerifyError::Truncated));
let small: Vec<u8> = (&(&image)[..16]).to_vec();
let refused: Option<CodeSignError> = match 'try_16: {
let _ = match sign_adhoc(small, "x") { Ok(v) => v, Err(e) => break 'try_16 Err(e) };
Ok(None)
} { Ok(v) => v, Err(e) => Some(e), };
assert!(refused == Some(CodeSignError::TooShort));
Ok(())
});
}

/// A directory that names zero pages, or a limit short of the signature offset, verifies no code
/// at all: both are refused instead of answering a signature that covers nothing.
#[test]
fn codesign_refuses_a_directory_that_covers_no_code() {
rt::testing::check(|| {
let image: Vec<u8> = macho_fixture(0x66, true);
let signed: SignedImage = match sign_adhoc(image, "com.example.tool") { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
let cd: u64 = 0x480 + 20;
let mut zero_pages: Vec<u8> = rt::clone_vec(&signed.image);
set_u32_le(&mut zero_pages, cd + 28, 0);
let no_pages: Option<VerifyError> = match 'try_17: {
let _ = match verify_adhoc(&zero_pages) { Ok(v) => v, Err(e) => break 'try_17 Err(e) };
Ok(None)
} { Ok(v) => v, Err(e) => Some(e), };
assert!(no_pages == Some(VerifyError::BadCodeLimit));
let mut short_limit: Vec<u8> = rt::clone_vec(&signed.image);
set_u32_be(&mut short_limit, cd + 32, 0x100);
let uncovered: Option<VerifyError> = match 'try_18: {
let _ = match verify_adhoc(&short_limit) { Ok(v) => v, Err(e) => break 'try_18 Err(e) };
Ok(None)
} { Ok(v) => v, Err(e) => Some(e), };
assert!(uncovered == Some(VerifyError::BadCodeLimit));
Ok(())
});
}

/// A signature command that points inside the load commands cannot be truncated into: the signer
/// refuses before the backpatch would index outside the shortened image.
#[test]
fn codesign_refuses_a_signature_range_inside_the_load_commands() {
rt::testing::check(|| {
// text(152) + linkedit(72) + dylib(56) + build(24) + uuid(24) + main(24) + symtab(24) +
// dysymtab(80), after the 32-byte header.
let sig_cmd: u64 = 32 + 152 + 72 + 56 + 24 + 24 + 24 + 24 + 80;
let mut image: Vec<u8> = macho_fixture(0x77, true);
// A `__LINKEDIT` at file offset 0 clears the "signature follows linkedit" guard, so only the
// load-command bound stands between `dataoff` and the truncation.
set_u64_le(&mut image, 32 + 152 + 40, 0);
set_u32_le(&mut image, sig_cmd + 8, 0x40);
let refused: Option<CodeSignError> = match 'try_19: {
let _ = match sign_adhoc(image, "com.example.tool") { Ok(v) => v, Err(e) => break 'try_19 Err(e) };
Ok(None)
} { Ok(v) => v, Err(e) => Some(e), };
assert!(refused == Some(CodeSignError::BadSignature));
Ok(())
});
}

/// A universal container is a FAT binary, not a broken Mach-O: every spelling of the magic is
/// classified before `MH_MAGIC_64`, so `FatUnsupported` stays reachable for `FAT_MAGIC`,
/// `FAT_CIGAM`, `FAT_MAGIC_64` and `FAT_CIGAM_64` alike.
#[test]
fn codesign_classifies_every_universal_magic_spelling_as_fatunsupported() {
rt::testing::check(|| {
let magics: [u32; 4] = [FAT_MAGIC, FAT_MAGIC_64, FAT_CIGAM, FAT_CIGAM_64];
let mut i: u64 = 0;
while i < magics.len() as u64 {
let mut fat: Vec<u8> = macho_fixture(0x9A, true);
set_u32_be(&mut fat, 0, magics[i as usize]);
assert!(matches!(mach_magic(&fat), MachMagic::Universal));
assert!(!is_signed(&fat));
let verified: Option<VerifyError> = verify_refusal(&fat);
assert!(verified == Some(VerifyError::FatUnsupported));
let refused: Option<CodeSignError> = sign_refusal(fat, "x");
assert!(refused == Some(CodeSignError::FatUnsupported));
i += 1;
}
// The thin fixture and a non-Mach-O buffer are the other two answers.
let thin: Vec<u8> = macho_fixture(0x9B, true);
assert!(matches!(mach_magic(&thin), MachMagic::Thin64));
assert!(matches!(mach_magic(b"not macho"), MachMagic::Other));
Ok(())
});
}

/// The verifier decodes the SuperBlob and its CodeDirectory through the one decoder the writer's
/// layout table feeds, so each corruption names its own refusal instead of a generic failure.
#[test]
fn codesign_verifies_through_the_one_directory_decoder_and_names_each_refusal() {
rt::testing::check(|| {
let image: Vec<u8> = macho_fixture(0xAC, true);
let signed: SignedImage = match sign_adhoc(image, "com.example.tool") { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
let verified: VerifiedSignature = match verify_adhoc(&signed.image) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
assert_eq!(&*verified.identifier, "com.example.tool");
assert_eq!(verified.dataoff, 0x480);
assert_eq!(verified.datasize, signed.signature.datasize);
assert_eq!(verified.code_limit, 0x480);
assert_eq!(verified.pages, 1);
let blob: u64 = 0x480;
let cd: u64 = blob + CS_SUPERBLOB_HEADER_LEN;
// The identifier is 16 bytes plus its NUL, so slot 0 follows an 88 + 17 byte header.
let slot: u64 = cd + CS_CD_HEADER_LEN + 17;
let mut bad_blob: Vec<u8> = rt::clone_vec(&signed.image);
set_u32_le(&mut bad_blob, blob, 0);
assert!(verify_refusal(&bad_blob) == Some(VerifyError::BadBlob));
let mut two_blobs: Vec<u8> = rt::clone_vec(&signed.image);
set_u32_le(&mut two_blobs, blob + CS_SB_COUNT_OFF, 2);
assert!(verify_refusal(&two_blobs) == Some(VerifyError::BadBlob));
let mut bad_directory: Vec<u8> = rt::clone_vec(&signed.image);
set_u32_le(&mut bad_directory, cd, 0);
assert!(verify_refusal(&bad_directory) == Some(VerifyError::BadDirectory));
let mut old_version: Vec<u8> = rt::clone_vec(&signed.image);
set_u32_le(&mut old_version, cd + CS_CD_VERSION_OFF, 0);
assert!(verify_refusal(&old_version) == Some(VerifyError::UnsupportedVersion(0)));
let mut not_adhoc: Vec<u8> = rt::clone_vec(&signed.image);
set_u32_le(&mut not_adhoc, cd + CS_CD_FLAGS_OFF, 0);
assert!(verify_refusal(&not_adhoc) == Some(VerifyError::NotAdhoc));
// The stored digests sit past `code_limit`, so no page hash covers them: a changed slot must
// still be caught by the page comparison that reads it, naming that page.
let digest_byte: u8 = (&signed.image)[slot as usize];
let mut bad_hash: Vec<u8> = rt::clone_vec(&signed.image);
set_u8(&mut bad_hash, slot, digest_byte ^ 0xFF);
assert!(verify_refusal(&bad_hash) == Some(VerifyError::BadHash(0)));
Ok(())
});
}

/// Planning from a header-only prefix and streaming page hashes across page-aligned chunks
/// reproduces `sign_adhoc` byte-for-byte, including header patches, `execSegFlags`, and the
/// `CS_SuperBlob` header.
#[test]
fn codesign_streaming_plan_and_superblob_header_match_sign_adhoc_byte_for_byte() {
rt::testing::check(|| {
assert_eq!(code_page_count(0), 0);
assert_eq!(code_page_count(1), 1);
assert_eq!(code_page_count(CS_PAGE_BYTES), 1);
assert_eq!(code_page_count(CS_PAGE_BYTES + 1), 2);
assert_eq!(code_page_count(0xFFFF_FFFF_FFFF_FFFF), 0x0010_0000_0000_0000);
let base: Vec<u8> = macho_fixture(0xBD, true);
let mut sink: Vec<u8> = Vec::with_capacity(0x2500);
sink.extend_from_slice(&base);
let mut i: u64 = base.len() as u64;
while i < 0x2500 {
sink.push(((i * 31) ^ 0x5A) as u8);
i += 1;
}
let mut image: Vec<u8> = sink;
let linkedit_cmd: u64 = 32 + 152;
let sig_cmd: u64 = 32 + 152 + 72 + 56 + 24 + 24 + 24 + 24 + 80;
let header_end: u64 = sig_cmd + 16;
// Unaligned dataoff (0x2404) rounds up to 0x2410, spanning 3 pages (two full + one partial).
set_u64_le(&mut image, linkedit_cmd + SEGMENT64_FILESIZE_OFF, 0x2500 - 0x400);
set_u32_le(&mut image, sig_cmd + LINKEDIT_DATA_DATAOFF_OFF, 0x2404);
set_u32_le(&mut image, sig_cmd + LINKEDIT_DATA_DATASIZE_OFF, (0x2500u64 - 0x2404) as u32);
let ident: Str = Str::lit("com.example.stream");
let expected: SignedImage = match sign_adhoc(rt::clone_vec(&image), &ident) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
let plan: AdhocSignPlan = match plan_adhoc(&(&image)[..header_end as usize], image.len() as u64, &ident) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
assert_eq!(&*plan.identifier, &*ident);
assert_eq!(plan.sig_off, 0x2410);
assert_eq!(plan.pages, 3);
assert_eq!(plan.exec_flags, CS_EXECSEG_MAIN_BINARY);
assert_eq!(plan.final_size, expected.image.len() as u64);
assert_eq!(plan.linkedit_filesize, plan.final_size - 0x400);
assert_eq!(plan.linkedit_vmsize, align_up(plan.linkedit_filesize, CS_LINKEDIT_VM_ALIGN));
let mut page0: Bytes = (&(&image)[..CS_PAGE_BYTES as usize]).to_vec();
plan.patch_header(&mut page0);
let mut cd: Vec<u8> = plan.start_code_directory();
push_page_hashes(&mut cd, &page0);
push_page_hashes(&mut cd, &(&image)[CS_PAGE_BYTES as usize..(2 * CS_PAGE_BYTES) as usize]);
push_page_hashes(&mut cd, &(&image)[(2 * CS_PAGE_BYTES) as usize..plan.sig_off as usize]);
assert_eq!(cd.len() as u64, plan.cd_len);
let sb: Vec<u8> = encode_superblob_header(plan.blob_len);
assert_eq!(sb.len() as u64, CS_SUPERBLOB_HEADER_LEN);
let mut streamed: Vec<u8> = Vec::with_capacity(plan.final_size as usize);
streamed.extend_from_slice(&page0);
streamed.extend_from_slice(&(&image)[CS_PAGE_BYTES as usize..plan.sig_off as usize]);
streamed.extend_from_slice(&sb);
streamed.extend_from_slice(&cd);
assert!(&streamed == &expected.image);
// Non-executable Mach-O images clear `CS_EXECSEG_MAIN_BINARY`, and a truncated file_size fails.
let mut dylib: Vec<u8> = rt::clone_vec(&image);
set_u32_le(&mut dylib, MH_FILETYPE_OFF, MH_DYLIB);
let dylib_plan: AdhocSignPlan = match plan_adhoc(&(&dylib)[..header_end as usize], dylib.len() as u64, &ident) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
assert_eq!(dylib_plan.exec_flags, 0);
let short_err: Option<CodeSignError> = match 'try_22: {
let _ = match plan_adhoc(&(&image)[..header_end as usize], 0x2000, &ident) { Ok(v) => v, Err(e) => break 'try_22 Err(e) };
Ok(None)
} { Ok(v) => v, Err(e) => Some(e), };
assert!(short_err == Some(CodeSignError::BadSignature));
Ok(())
});
}

/// `plan_adhoc` and `sign_adhoc` reject identifiers containing embedded NUL bytes (sole, leading,
/// middle, trailing, or repeated) so every accepted identifier round-trips verbatim through
/// `verify_adhoc`, including an empty identifier and a normal non-NUL identifier.
#[test]
fn codesign_rejects_embedded_nul_identifiers_and_round_trips_valid_ones() {
rt::testing::check(|| {
let base: Vec<u8> = macho_fixture(0xBE, true);
let header_end: u64 = 32 + 152 + 72 + 56 + 24 + 24 + 24 + 24 + 80 + 16;
let bad_idents: [Str; 5] = [Str::lit("\0"), Str::lit("\0lead"), Str::lit("mid\0dle"), Str::lit("trail\0"), Str::lit("a\0\0b")];
for ident in bad_idents.iter() {
let plan_err: Option<CodeSignError> = match 'try_24: {
let _ = match plan_adhoc(&(&base)[..header_end as usize], base.len() as u64, ident) { Ok(v) => v, Err(e) => break 'try_24 Err(e) };
Ok(None)
} { Ok(v) => v, Err(e) => Some(e), };
assert!(plan_err == Some(CodeSignError::BadSignature));
assert!(sign_refusal(macho_fixture(0xBE, true), ident) == Some(CodeSignError::BadSignature));
}
let good_idents: [Str; 2] = [Str::new(), Str::lit("com.example.roundtrip")];
for ident in good_idents.iter() {
let signed: SignedImage = match sign_adhoc(macho_fixture(0xBE, true), ident) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
let verified: VerifiedSignature = match verify_adhoc(&signed.image) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
assert_eq!(&*signed.signature.identifier, AsRef::<str>::as_ref(&ident));
assert_eq!(&*verified.identifier, AsRef::<str>::as_ref(&ident));
}
Ok(())
});
}

/// `AdhocSignPlan` owns a clone of its validated identifier (both inline and heap-allocated), so
/// overwriting the caller's binding cannot alter `start_code_directory()`, and `read_code_directory`
/// returns the decoded directory matching the planned layout.
#[test]
fn codesign_plan_retains_its_identifier_and_read_code_directory_decodes_the_directory() {
rt::testing::check(|| {
let header_end: u64 = 32 + 152 + 72 + 56 + 24 + 24 + 24 + 24 + 80 + 16;
let idents: [Str; 2] = [Str::new(), Str::lit("com.example.streaming.heap-allocated-identifier")];
for want in idents.iter() {
let image: Vec<u8> = macho_fixture(0xCD, true);
let mut local_ident: Str = rt::owned(&want);
let plan: AdhocSignPlan = match plan_adhoc(&(&image)[..header_end as usize], image.len() as u64, &local_ident) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
local_ident = Str::lit("com.example.different-after-plan");
assert_eq!(&*plan.identifier, AsRef::<str>::as_ref(&want));
let mut bytes: Bytes = image;
bytes.truncate(plan.sig_off as usize);
plan.patch_header(&mut bytes);
let mut cd: Vec<u8> = plan.start_code_directory();
push_page_hashes(&mut cd, &bytes);
assert_eq!(cd.len() as u64, plan.cd_len);
let sb: Vec<u8> = encode_superblob_header(plan.blob_len);
rt::push_bytes(&mut bytes, &sb);
rt::push_bytes(&mut bytes, &cd);
let verified: VerifiedSignature = match verify_adhoc(&bytes) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
assert_eq!(&*verified.identifier, AsRef::<str>::as_ref(&want));
let parts: SignatureParts = match signature_parts(&macho_ok(&bytes)?) { Some(v) => v, None => (return Err(TestError::Bad.into())) };
let dir: CodeDirectoryRef = match read_code_directory(&bytes, parts) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
assert_eq!(dir.hash_offset, plan.hash_offset);
assert_eq!(dir.cd_len, plan.cd_len);
assert_eq!(dir.n_code, plan.pages);
}
Ok(())
});
}

// ---------------------------------------------------------------------------------------------
// pe.blood
// ---------------------------------------------------------------------------------------------
/// A PE32+ fixture whose only imports are `KERNEL32.dll!ExitProcess` and ordinal 5 from the same
/// DLL, with a real optional-header checksum.
pub fn pe_fixture(dll: &str) -> Vec<u8> {
let mut s: Vec<u8> = Vec::with_capacity(0x600);
push_zeros(&mut s, 0x600);
let _ = patch_u16_le(&mut s, 0, PE_DOS_MAGIC);
let _ = patch_u32_le(&mut s, 0x3C, 0x40);
let _ = patch_u32_le(&mut s, 0x40, PE_SIGNATURE);
let coff: u64 = 0x44;
let _ = patch_u16_le(&mut s, coff, PE_MACHINE_AMD64);
let _ = patch_u16_le(&mut s, coff + 2, 2);
let _ = patch_u32_le(&mut s, coff + 4, 0x5F00_0000);
let _ = patch_u16_le(&mut s, coff + 16, 240);
let _ = patch_u16_le(&mut s, coff + 18, 0x22);
let opt: u64 = coff + 20;
let _ = patch_u16_le(&mut s, opt, PE32_PLUS_MAGIC);
let _ = patch_u32_le(&mut s, opt + 4, 0x200);
let _ = patch_u32_le(&mut s, opt + 8, 0x200);
let _ = patch_u32_le(&mut s, opt + 16, 0x1000);
let _ = patch_u64_le(&mut s, opt + 24, 0x1_4000_0000);
let _ = patch_u32_le(&mut s, opt + 32, 0x1000);
let _ = patch_u32_le(&mut s, opt + 36, 0x200);
let _ = patch_u32_le(&mut s, opt + 56, 0x3000);
let _ = patch_u32_le(&mut s, opt + 60, 0x200);
let _ = patch_u32_le(&mut s, opt + 64, 0);
let _ = patch_u16_le(&mut s, opt + 68, 3);
let _ = patch_u16_le(&mut s, opt + 70, 0x8160);
let _ = patch_u32_le(&mut s, opt + 108, 16);
let dirs: u64 = opt + 112;
let _ = patch_u32_le(&mut s, dirs + 8, 0x2000);
let _ = patch_u32_le(&mut s, dirs + 12, 40);
let table: u64 = opt + 240;
patch_text(&mut s, table, ".text");
let _ = patch_u32_le(&mut s, table + 8, 0x10);
let _ = patch_u32_le(&mut s, table + 12, 0x1000);
let _ = patch_u32_le(&mut s, table + 16, 0x200);
let _ = patch_u32_le(&mut s, table + 20, 0x200);
let _ = patch_u32_le(&mut s, table + 36, 0x6000_0020);
patch_text(&mut s, table + 40, ".idata");
let _ = patch_u32_le(&mut s, table + 48, 0x200);
let _ = patch_u32_le(&mut s, table + 52, 0x2000);
let _ = patch_u32_le(&mut s, table + 56, 0x200);
let _ = patch_u32_le(&mut s, table + 60, 0x400);
let _ = patch_u32_le(&mut s, table + 76, 0x4000_0040);
// Import descriptor at .idata+0 and its null terminator.
let _ = patch_u32_le(&mut s, 0x400, 0x2030);
let _ = patch_u32_le(&mut s, 0x40C, 0x2060);
let _ = patch_u32_le(&mut s, 0x410, 0x2048);
// ILT and IAT: one hint/name RVA, one ordinal, then zero.
let _ = patch_u64_le(&mut s, 0x430, 0x2080);
let _ = patch_u64_le(&mut s, 0x438, 0x8000_0000_0000_0005);
let _ = patch_u64_le(&mut s, 0x448, 0x2080);
let _ = patch_u64_le(&mut s, 0x450, 0x8000_0000_0000_0005);
patch_text(&mut s, 0x460, dll);
let _ = patch_u16_le(&mut s, 0x480, 0);
patch_text(&mut s, 0x482, "ExitProcess");
let mut bytes: Vec<u8> = s;
let sum: u32 = pe_checksum(&bytes, 0x98);
set_u32_le(&mut bytes, 0x98, sum);
bytes
}

/// Parses the PE fixture or fails the test.
pub fn pe_ok(bytes: &[u8]) -> Result<PeFile, TestError> {
Ok(match parse_pe(bytes) { Some(v) => v, None => (return Err(TestError::Bad)) })
}

/// A PE32 (`0x010B`) image whose ILT/IAT entries are four bytes with bit 31 as the ordinal flag,
/// the width PE32+ replaces with eight bytes and bit 63.
pub fn pe32_fixture(dll: &str) -> Vec<u8> {
let mut s: Vec<u8> = Vec::with_capacity(0x600);
push_zeros(&mut s, 0x600);
let _ = patch_u16_le(&mut s, 0, PE_DOS_MAGIC);
let _ = patch_u32_le(&mut s, 0x3C, 0x40);
let _ = patch_u32_le(&mut s, 0x40, PE_SIGNATURE);
let coff: u64 = 0x44;
let _ = patch_u16_le(&mut s, coff, PE_MACHINE_AMD64);
let _ = patch_u16_le(&mut s, coff + 2, 1);
let _ = patch_u32_le(&mut s, coff + 4, 0x5F00_0000);
let _ = patch_u16_le(&mut s, coff + 16, 224);
let _ = patch_u16_le(&mut s, coff + 18, 0x102);
let opt: u64 = coff + 20;
let _ = patch_u16_le(&mut s, opt, PE32_MAGIC);
let _ = patch_u32_le(&mut s, opt + 4, 0x200);
let _ = patch_u32_le(&mut s, opt + 8, 0x200);
let _ = patch_u32_le(&mut s, opt + 16, 0x1000);
let _ = patch_u32_le(&mut s, opt + 28, 0x0040_0000);
let _ = patch_u32_le(&mut s, opt + 32, 0x1000);
let _ = patch_u32_le(&mut s, opt + 36, 0x200);
let _ = patch_u32_le(&mut s, opt + 56, 0x3000);
let _ = patch_u32_le(&mut s, opt + 60, 0x200);
let _ = patch_u16_le(&mut s, opt + 68, 3);
let _ = patch_u16_le(&mut s, opt + 70, 0x8160);
let _ = patch_u32_le(&mut s, opt + 92, 16);
let dirs: u64 = opt + 96;
let _ = patch_u32_le(&mut s, dirs + 8, 0x2000);
let _ = patch_u32_le(&mut s, dirs + 12, 40);
let table: u64 = opt + 224;
patch_text(&mut s, table, ".idata");
let _ = patch_u32_le(&mut s, table + 8, 0x200);
let _ = patch_u32_le(&mut s, table + 12, 0x2000);
let _ = patch_u32_le(&mut s, table + 16, 0x200);
let _ = patch_u32_le(&mut s, table + 20, 0x400);
let _ = patch_u32_le(&mut s, table + 36, 0x4000_0040);
// Import descriptor, four-byte ILT/IAT thunks, the DLL name and one hint/name.
let _ = patch_u32_le(&mut s, 0x400, 0x2030);
let _ = patch_u32_le(&mut s, 0x40C, 0x2060);
let _ = patch_u32_le(&mut s, 0x410, 0x2048);
let _ = patch_u32_le(&mut s, 0x430, 0x2080);
let _ = patch_u32_le(&mut s, 0x434, 0x8000_0005);
let _ = patch_u32_le(&mut s, 0x448, 0x2080);
let _ = patch_u32_le(&mut s, 0x44C, 0x8000_0005);
patch_text(&mut s, 0x460, dll);
let _ = patch_u16_le(&mut s, 0x480, 0);
patch_text(&mut s, 0x482, "ExitProcess");
let mut bytes: Vec<u8> = s;
let sum: u32 = pe_checksum(&bytes, 0x98);
set_u32_le(&mut bytes, 0x98, sum);
bytes
}

/// The COFF header, optional header, sections and RVA resolver.
#[test]
fn pe_reads_pe32_headers_sections_and_rva_to_offset() {
rt::testing::check(|| {
let bytes: Vec<u8> = pe_fixture("KERNEL32.dll");
let file: PeFile = pe_ok(&bytes)?;
assert_eq!(file.header.machine, PE_MACHINE_AMD64);
assert!(file.header.pe32_plus);
assert_eq!(file.header.magic, PE32_PLUS_MAGIC);
assert_eq!(file.header.image_base, 0x1_4000_0000);
assert_eq!(file.header.number_of_sections, 2);
assert_eq!(file.sections.len() as u64, 2);
let text: PeSection = match file.sections.get(0).copied().ok_or(NotFound {}) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
let idata: PeSection = match file.sections.get(1).copied().ok_or(NotFound {}) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
assert_eq!(&*text.name(), ".text");
assert_eq!(&*idata.name(), ".idata");
assert!(text.executable());
assert!(!idata.executable());
assert!(rva_to_offset(&file, 0x1000) == Some(0x200));
assert!(rva_to_offset(&file, 0x1008) == Some(0x208));
assert!(matches!(rva_to_offset(&file, 0x1010), None));
assert!(rva_to_offset(&file, 0x2000) == Some(0x400));
assert!(matches!(rva_to_offset(&file, 0x2500), None));
assert!(matches!(rva_to_offset(&file, 0x9000), None));
assert!(validate_pe32_plus(&bytes) == PeValidation::Valid(PE_MACHINE_AMD64));
Ok(())
});
}

/// The import directory's ILT/IAT walk names the DLL, its function and its ordinal.
#[test]
fn pe_reads_idata_imports_by_name_and_by_ordinal() {
rt::testing::check(|| {
let bytes: Vec<u8> = pe_fixture("KERNEL32.dll");
let file: PeFile = pe_ok(&bytes)?;
let imports: Vec<PeImport> = parse_imports(&bytes, &file);
assert_eq!(imports.len() as u64, 1);
let first: PeImport = match imports.get(0).cloned().ok_or(NotFound {}) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
assert_eq!(&*first.dll, "KERNEL32.dll");
assert_eq!(first.functions.len() as u64, 1);
let name: Str = first.functions.get(0).cloned().ok_or(NotFound {}).unwrap_or_default();
assert_eq!(&*name, "ExitProcess");
assert_eq!(first.ordinals.len() as u64, 1);
let ordinal: u16 = first.ordinals.get(0).copied().ok_or(NotFound {}).unwrap_or(0);
assert_eq!(ordinal, 5);
let dlls: Vec<Str> = imported_dlls(&bytes, &file);
assert_eq!(dlls.len() as u64, 1);
let only: Str = dlls.get(0).cloned().ok_or(NotFound {}).unwrap_or_default();
assert_eq!(&*only, "KERNEL32.dll");
assert_eq!(forbidden_dll_imports(&bytes, &file).len() as u64, 0);
Ok(())
});
}

/// A PE32 image's four-byte thunks name their function and ordinal exactly as the PE32+ fixture's
/// eight-byte ones do.
#[test]
fn pe_reads_pe32_imports_through_four_byte_thunks() {
rt::testing::check(|| {
let bytes: Vec<u8> = pe32_fixture("KERNEL32.dll");
let file: PeFile = pe_ok(&bytes)?;
assert!(!file.header.pe32_plus);
assert_eq!(file.header.magic, PE32_MAGIC);
assert_eq!(file.header.image_base, 0x0040_0000);
let imports: Vec<PeImport> = parse_imports(&bytes, &file);
assert_eq!(imports.len() as u64, 1);
let first: PeImport = match imports.get(0).cloned().ok_or(NotFound {}) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
assert_eq!(&*first.dll, "KERNEL32.dll");
assert_eq!(first.functions.len() as u64, 1);
let name: Str = first.functions.get(0).cloned().ok_or(NotFound {}).unwrap_or_default();
assert_eq!(&*name, "ExitProcess");
assert_eq!(first.ordinals.len() as u64, 1);
let ordinal: u16 = first.ordinals.get(0).copied().ok_or(NotFound {}).unwrap_or(0);
assert_eq!(ordinal, 5);
Ok(())
});
}

/// The DLL allowlist matches the release gate: system shims pass, MinGW/MSYS DLLs fail, anything
/// else is merely unlisted.
#[test]
fn pe_classifies_dll_imports_against_the_release_allowlist() {
rt::testing::check(|| {
assert!(matches!(classify_dll("KERNEL32.dll"), DllKind::System));
assert!(matches!(classify_dll("api-ms-win-core-file-l1-1-0.dll"), DllKind::System));
assert!(matches!(classify_dll("VCRUNTIME140.dll"), DllKind::System));
assert!(matches!(classify_dll("libwinpthread-1.dll"), DllKind::Forbidden));
assert!(matches!(classify_dll("libgcc_s_seh-1.dll"), DllKind::Forbidden));
assert!(matches!(classify_dll("msys-2.0.dll"), DllKind::Forbidden));
assert!(matches!(classify_dll("zlib1.dll"), DllKind::Forbidden));
assert!(matches!(classify_dll("mystery.dll"), DllKind::Unlisted));
let bytes: Vec<u8> = pe_fixture("libwinpthread-1.dll");
let file: PeFile = pe_ok(&bytes)?;
let bad: Vec<Str> = forbidden_dll_imports(&bytes, &file);
assert_eq!(bad.len() as u64, 1);
let name: Str = bad.get(0).cloned().ok_or(NotFound {}).unwrap_or_default();
assert_eq!(&*name, "libwinpthread-1.dll");
Ok(())
});
}

/// The optional-header checksum matches when intact and fails after one changed byte.
#[test]
fn pe_checksum_matches_and_detects_a_change() {
rt::testing::check(|| {
let bytes: Vec<u8> = pe_fixture("KERNEL32.dll");
let file: PeFile = pe_ok(&bytes)?;
assert!(checksum_matches(&bytes, &file));
let mut changed: Vec<u8> = pe_fixture("KERNEL32.dll");
set_u8(&mut changed, 0x300, 0x7F);
assert!(!checksum_matches(&changed, &file));
Ok(())
});
}

/// The `CheckSum` field is four bytes wide, so both of its 16-bit words are excluded: changing the
/// high half alone cannot change the sum, while any other byte still does.
#[test]
fn pe_checksum_ignores_both_words_of_the_checksum_field() {
rt::testing::check(|| {
let bytes: Vec<u8> = pe_fixture("KERNEL32.dll");
let sum: u32 = pe_checksum(&bytes, 0x98);
let mut other: Vec<u8> = pe_fixture("KERNEL32.dll");
set_u32_le(&mut other, 0x98, 0xDEAD_BEEF);
assert_eq!(pe_checksum(&other, 0x98), sum);
let mut moved: Vec<u8> = pe_fixture("KERNEL32.dll");
set_u8(&mut moved, 0x300, 0x7F);
assert!(pe_checksum(&moved, 0x98) != sum);
Ok(())
});
}

/// Machine and magic refusals, plus every truncated prefix and an absurd `e_lfanew`.
#[test]
fn pe_refuses_wrong_machine_magic_truncation_and_overflow() {
rt::testing::check(|| {
let bytes: Vec<u8> = pe_fixture("KERNEL32.dll");
assert!(validate_pe32_plus(&bytes) == PeValidation::Valid(PE_MACHINE_AMD64));
let mut arm: Vec<u8> = pe_fixture("KERNEL32.dll");
set_u16_le(&mut arm, 0x44, PE_MACHINE_ARM64);
assert!(validate_pe32_plus(&arm) == PeValidation::Valid(PE_MACHINE_ARM64));
let mut pe32: Vec<u8> = pe_fixture("KERNEL32.dll");
set_u16_le(&mut pe32, 0x58, PE32_MAGIC);
match validate_pe32_plus(&pe32) {
PeValidation::Valid(..) => { assert!(false); },
PeValidation::Invalid(..) => {},
}
assert!(!matches!(validate_pe32_plus(b"MZ"), PeValidation::Valid(..)));
// Headers and section table end at 0x198; every shorter prefix returns `None`, while 0x200
// holds complete headers without section bodies (`.idata` at RVA 0x2000 / offset 0x400).
let limits: [u64; 7] = [0, 1, 2, 0x3C, 0x40, 0x100, 0x197];
let mut i: u64 = 0;
while i < limits.len() as u64 {
assert!(matches!(parse_pe(&(&bytes)[..limits[i as usize] as usize]), None));
i += 1;
}
let hdr_only = &(&bytes)[..0x200];
match parse_pe(hdr_only) {
Some(parsed) => {
assert!(matches!(rva_to_offset(&parsed, 0x2000), None));
assert_eq!(imported_dlls(hdr_only, &parsed).len() as u64, 0);
},
None => { assert!(false); },
}
let mut wild: Vec<u8> = pe_fixture("KERNEL32.dll");
set_u32_le(&mut wild, 0x3C, 0xFFFF_FFFF);
assert!(matches!(parse_pe(&wild), None));
let mut sections: Vec<u8> = pe_fixture("KERNEL32.dll");
set_u16_le(&mut sections, 0x46, 0xFFFF);
assert!(matches!(parse_pe(&sections), None));
Ok(())
});
}

// ---------------------------------------------------------------------------------------------
// x86_isa_scan.blood
// ---------------------------------------------------------------------------------------------
/// SSE2-only text decodes instruction by instruction and flags nothing.
#[test]
fn x86_scanner_passes_clean_sse2_text() {
rt::testing::check(|| {
let code: &[u8] = b"\x55\x48\x89\xe5\x0f\x28\xc1\x0f\x57\xc0\x5d\xc3";
let scan: IsaScan = scan_x86_64(code);
assert_eq!(scan.instructions, 6);
assert_eq!(scan.undecodable, 0);
assert_eq!(scan.hits.len() as u64, 0);
assert!(is_baseline_compatible(&scan));
assert!(!uses_vex(&scan));
assert!(!uses_bmi_or_fma(&scan));
Ok(())
});
}

/// VEX2, VEX3, EVEX, BMI2, FMA, TZCNT and LZCNT each land in the right bucket.
#[test]
fn x86_scanner_flags_vex_evex_bmi2_and_tzcnt_with_exact_offsets() {
rt::testing::check(|| {
let vzeroupper: &[u8] = b"\xc5\xf8\x77";
let s1: IsaScan = scan_x86_64(vzeroupper);
assert_eq!(s1.hits.len() as u64, 1);
let h1: IsaHit = match s1.hits.get(0).copied().ok_or(NotFound {}) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
assert_eq!(h1.at, 0);
assert!(matches!(h1.kind, IsaKind::Vex));
assert!(uses_vex(&s1));
let vmovdqa: &[u8] = b"\xc5\xfd\x6f\x07";
let s2: IsaScan = scan_x86_64(vmovdqa);
assert_eq!(s2.hits.len() as u64, 1);
assert_eq!(s2.instructions, 1);
let bextr: &[u8] = b"\xc4\xe2\xf8\xf7\xc1";
let s3: IsaScan = scan_x86_64(bextr);
assert_eq!(s3.hits.len() as u64, 1);
let h3: IsaHit = match s3.hits.get(0).copied().ok_or(NotFound {}) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
assert!(matches!(h3.kind, IsaKind::Bmi1));
assert!(uses_bmi_or_fma(&s3));
let mulx: &[u8] = b"\xc4\xe2\xfb\xf6\xc1";
let s3b: IsaScan = scan_x86_64(mulx);
let h3b: IsaHit = match s3b.hits.get(0).copied().ok_or(NotFound {}) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
assert!(matches!(h3b.kind, IsaKind::Bmi2));
let evex: &[u8] = b"\x62\xf1\x7c\x48\x28\xc0";
let s4: IsaScan = scan_x86_64(evex);
assert_eq!(s4.hits.len() as u64, 1);
let h4: IsaHit = match s4.hits.get(0).copied().ok_or(NotFound {}) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
assert!(matches!(h4.kind, IsaKind::Evex));
let tzcnt: &[u8] = b"\xf3\x0f\xbc\xc1";
let s5: IsaScan = scan_x86_64(tzcnt);
assert_eq!(s5.hits.len() as u64, 1);
let h5: IsaHit = match s5.hits.get(0).copied().ok_or(NotFound {}) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
assert!(matches!(h5.kind, IsaKind::Tzcnt));
let lzcnt: &[u8] = b"\xf3\x0f\xbd\xc1";
let s6: IsaScan = scan_x86_64(lzcnt);
assert_eq!(s6.hits.len() as u64, 1);
let h6: IsaHit = match s6.hits.get(0).copied().ok_or(NotFound {}) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
assert!(matches!(h6.kind, IsaKind::Lzcnt));
let fma: &[u8] = b"\xc4\xe2\xf1\x98\xc1";
let s7: IsaScan = scan_x86_64(fma);
assert_eq!(s7.hits.len() as u64, 1);
let h7: IsaHit = match s7.hits.get(0).copied().ok_or(NotFound {}) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
assert!(matches!(h7.kind, IsaKind::Fma));
Ok(())
});
}

/// A VEX-looking byte inside a `movabs` immediate is immediate data, not an instruction.
#[test]
fn x86_scanner_does_not_mistake_immediates_for_vex() {
rt::testing::check(|| {
let code: &[u8] = b"\x48\xb8\xc5\xf8\x77\x62\xf1\x7c\x48\x90\x90";
let scan: IsaScan = scan_x86_64(code);
assert_eq!(scan.undecodable, 0);
assert_eq!(scan.hits.len() as u64, 0);
assert_eq!(scan.instructions, 2);
// The same bytes at an instruction boundary do flag.
let direct: &[u8] = b"\xc5\xf8\x77";
assert_eq!(scan_x86_64(direct).hits.len() as u64, 1);
Ok(())
});
}

/// A truncated VEX or EVEX prefix is counted, never read past the buffer.
#[test]
fn x86_scanner_counts_a_truncated_prefix_as_undecodable() {
rt::testing::check(|| {
let scan: IsaScan = scan_x86_64(b"\xc5");
assert_eq!(scan.hits.len() as u64, 0);
assert_eq!(scan.undecodable, 1);
assert!(!is_baseline_compatible(&scan));
let evex: IsaScan = scan_x86_64(b"\x62\xf1");
assert_eq!(evex.hits.len() as u64, 0);
assert_eq!(evex.undecodable, 1);
assert!(!is_baseline_compatible(&evex));
let mixed = scan_x86_64(b"\x90\xc5");
assert_eq!(mixed.instructions, 1);
assert_eq!(mixed.hits.len() as u64, 0);
assert_eq!(mixed.undecodable, 1);
assert!(!is_baseline_compatible(&mixed));
Ok(())
});
}

/// In 64-bit mode a VEX prefix with `~R`/`~X` at zero names r8..15 and ymm8..15, so those forms are
/// still VEX/BMI/FMA; RORX lives in `0F 3A`, and `TEST`/`LEA` take a ModRM instead of the
/// `AL, imm` form the ALU opcodes share.
#[test]
fn x86_scanner_decodes_high_register_vex_rorx_and_modrm_legacy_forms() {
rt::testing::check(|| {
let high_vex2: &[u8] = b"\xc5\x78\x77";
let s1: IsaScan = scan_x86_64(high_vex2);
assert_eq!(s1.hits.len() as u64, 1);
assert_eq!(s1.undecodable, 0);
let h1: IsaHit = match s1.hits.get(0).copied().ok_or(NotFound {}) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
assert!(matches!(h1.kind, IsaKind::Vex));
let high_bextr: &[u8] = b"\xc4\x02\xf8\xf7\xc1";
let s2: IsaScan = scan_x86_64(high_bextr);
assert_eq!(s2.undecodable, 0);
let h2: IsaHit = match s2.hits.get(0).copied().ok_or(NotFound {}) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
assert!(matches!(h2.kind, IsaKind::Bmi1));
let high_fma: &[u8] = b"\xc4\x02\xf1\x98\xc1";
let s3: IsaScan = scan_x86_64(high_fma);
assert_eq!(s3.undecodable, 0);
let h3: IsaHit = match s3.hits.get(0).copied().ok_or(NotFound {}) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
assert!(matches!(h3.kind, IsaKind::Fma));
let rorx: &[u8] = b"\xc4\xe3\x7b\xf0\xc1\x05";
let s4: IsaScan = scan_x86_64(rorx);
assert_eq!(s4.instructions, 1);
assert_eq!(s4.undecodable, 0);
let h4: IsaHit = match s4.hits.get(0).copied().ok_or(NotFound {}) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
assert!(matches!(h4.kind, IsaKind::Bmi2));
// test al, al; lea rax, [rip+0x10]; add al, 5; nop.
let legacy: &[u8] = b"\x84\xc0\x48\x8d\x05\x10\x00\x00\x00\x04\x05\x90";
let s5: IsaScan = scan_x86_64(legacy);
assert_eq!(s5.instructions, 4);
assert_eq!(s5.undecodable, 0);
assert_eq!(s5.hits.len() as u64, 0);
Ok(())
});
}

/// Group 3 `TEST` carries an immediate only for `/0` and `/1`, SHLD by CL has none, a ModRM that
/// never arrives is undecodable, and an EVEX `0F 3A` opcode keeps its imm8 through `mm`.
#[test]
fn x86_scanner_sizes_test_shld_and_evex_immediates() {
rt::testing::check(|| {
let test8: &[u8] = b"\xf6\xc0\x01\x90";
let s1: IsaScan = scan_x86_64(test8);
assert_eq!(s1.instructions, 2);
assert_eq!(s1.undecodable, 0);
let test32: &[u8] = b"\xf7\xc1\x01\x00\x00\x00\xc3";
let s2: IsaScan = scan_x86_64(test32);
assert_eq!(s2.instructions, 2);
assert_eq!(s2.undecodable, 0);
// not eax has no immediate.
let not32: &[u8] = b"\xf7\xd0\xc3";
let s3: IsaScan = scan_x86_64(not32);
assert_eq!(s3.instructions, 2);
assert_eq!(s3.undecodable, 0);
let shld: &[u8] = b"\x0f\xa5\xc1\xc3";
let s4: IsaScan = scan_x86_64(shld);
assert_eq!(s4.instructions, 2);
assert_eq!(s4.undecodable, 0);
let truncated: &[u8] = b"\x80";
let s5: IsaScan = scan_x86_64(truncated);
assert_eq!(s5.instructions, 0);
assert_eq!(s5.undecodable, 1);
// EVEX with mm == 3: rorx-shaped, imm8, then two nops and a ret.
let evex_3a: &[u8] = b"\x62\xf3\x7d\x48\x25\xc1\x05\x90\x90\xc3";
let s6: IsaScan = scan_x86_64(evex_3a);
assert_eq!(s6.instructions, 4);
assert_eq!(s6.undecodable, 0);
assert_eq!(s6.hits.len() as u64, 1);
Ok(())
});
}

/// VEX/EVEX immediate widths are keyed by opcode map: `0F 38` (map 2) has no immediate byte even
/// on opcodes such as `BA` (`VFMSUB231PD`), `70`, or `C4`, while `0F` (map 1) keeps `imm8` on its
/// immediate-taking opcodes and `0F 3A` (map 3) always keeps `imm8`.
#[test]
fn x86_scanner_keys_vex_and_evex_immediates_by_opcode_map() {
rt::testing::check(|| {
// VFMSUB231PD xmm0, xmm1, xmm1 (VEX.128.66.0F38.W1 BA /r): 5 bytes, no immediate.
let fma_alone: &[u8] = b"\xc4\xe2\xf1\xba\xc1";
let d_alone: Instr = decode_instruction(fma_alone, 0);
assert_eq!(d_alone.len, 5);
assert!(matches!(d_alone.kind, Some(IsaKind::Fma)));
assert_eq!(d_alone.opcode, 0xBA);
let s_alone: IsaScan = scan_x86_64(fma_alone);
assert_eq!(s_alone.instructions, 1);
assert_eq!(s_alone.undecodable, 0);
assert_eq!(s_alone.hits.len() as u64, 1);
let h_alone: IsaHit = match s_alone.hits.get(0).copied().ok_or(NotFound {}) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
assert!(h_alone.at == 0 && matches!(h_alone.kind, IsaKind::Fma) && h_alone.opcode == 0xBA);
// Followed by RET (C3): 5-byte FMA plus a separate 1-byte RET, zero undecodable bytes.
let fma_ret: &[u8] = b"\xc4\xe2\xf1\xba\xc1\xc3";
let d_fma: Instr = decode_instruction(fma_ret, 0);
assert!(d_fma.len == 5 && matches!(d_fma.kind, Some(IsaKind::Fma)) && d_fma.opcode == 0xBA);
let d_ret: Instr = decode_instruction(fma_ret, 5);
assert!(d_ret.len == 1 && matches!(d_ret.kind, None) && d_ret.opcode == 0xC3);
let s_ret: IsaScan = scan_x86_64(fma_ret);
assert_eq!(s_ret.instructions, 2);
assert_eq!(s_ret.undecodable, 0);
assert_eq!(s_ret.hits.len() as u64, 1);
let h_ret: IsaHit = match s_ret.hits.get(0).copied().ok_or(NotFound {}) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
assert!(h_ret.at == 0 && matches!(h_ret.kind, IsaKind::Fma) && h_ret.opcode == 0xBA);
// Truncated before ModRM is still rejected.
assert_eq!(decode_instruction(b"\xc4\xe2\xf1\xba", 0).len, 0);
// EVEX map 0F 38 opcodes colliding with map 0F's imm8 set (C4 VPCONFLICTD, 70 VPSHLDVW) take no immediate.
let evex_c4_ret: &[u8] = b"\x62\xf2\x7d\x48\xc4\xc1\xc3";
assert_eq!(decode_instruction(evex_c4_ret, 0).len, 6);
assert_eq!(decode_instruction(evex_c4_ret, 6).len, 1);
let s_c4: IsaScan = scan_x86_64(evex_c4_ret);
assert!(s_c4.instructions == 2 && s_c4.undecodable == 0 && s_c4.hits.len() == 1);
let h_c4: IsaHit = match s_c4.hits.get(0).copied().ok_or(NotFound {}) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
assert!(h_c4.at == 0 && matches!(h_c4.kind, IsaKind::Evex) && h_c4.opcode == 0xC4);
let evex_70: &[u8] = b"\x62\xf2\xfd\x48\x70\xc1";
assert_eq!(decode_instruction(evex_70, 0).len, 6);
let s_70: IsaScan = scan_x86_64(evex_70);
assert!(s_70.instructions == 1 && s_70.undecodable == 0 && s_70.hits.len() == 1);
// Map 0F (VEX2, VEX3, EVEX) still consumes imm8 on 0F immediate opcodes.
let vex2_shuf: &[u8] = b"\xc5\xf9\x70\xc1\x1b\xc3";
assert_eq!(decode_instruction(vex2_shuf, 0).len, 5);
assert_eq!(decode_instruction(vex2_shuf, 5).len, 1);
let s_v2: IsaScan = scan_x86_64(vex2_shuf);
assert!(s_v2.instructions == 2 && s_v2.undecodable == 0 && s_v2.hits.len() == 1);
assert_eq!(decode_instruction(b"\xc5\xf9\x70\xc1", 0).len, 0);
let vex3_shuf: &[u8] = b"\xc4\xe1\xf9\x70\xc1\x1b\xc3";
assert_eq!(decode_instruction(vex3_shuf, 0).len, 6);
assert_eq!(decode_instruction(vex3_shuf, 6).len, 1);
let s_v3: IsaScan = scan_x86_64(vex3_shuf);
assert!(s_v3.instructions == 2 && s_v3.undecodable == 0 && s_v3.hits.len() == 1);
let evex_cmp: &[u8] = b"\x62\xf1\x7c\x48\xc2\xc0\x00\xc3";
assert_eq!(decode_instruction(evex_cmp, 0).len, 7);
assert_eq!(decode_instruction(evex_cmp, 7).len, 1);
let s_cmp: IsaScan = scan_x86_64(evex_cmp);
assert!(s_cmp.instructions == 2 && s_cmp.undecodable == 0 && s_cmp.hits.len() == 1);
// Map 0F 3A still consumes imm8 and rejects missing imm8.
let rorx_ret: &[u8] = b"\xc4\xe3\x7b\xf0\xc1\x05\xc3";
assert_eq!(decode_instruction(rorx_ret, 0).len, 6);
assert_eq!(decode_instruction(rorx_ret, 6).len, 1);
let s_rorx: IsaScan = scan_x86_64(rorx_ret);
assert!(s_rorx.instructions == 2 && s_rorx.undecodable == 0 && s_rorx.hits.len() == 1);
assert_eq!(decode_instruction(b"\xc4\xe3\x7b\xf0\xc1", 0).len, 0);
Ok(())
});
}

/// A 64 KiB run of legacy prefix bytes scans in linear time (no quadratic rescan) and still
/// preserves trailing prefixes before a real instruction (such as `F3 0F BC` TZCNT).
#[test]
fn x86_scanner_stays_linear_on_a_64_kib_prefix_run_and_keeps_trailing_prefixes() {
rt::testing::check(|| {
let run_only: Vec<u8> = vec![0x66; 65_536];
let s1: IsaScan = scan_x86_64(&run_only);
assert_eq!(s1.instructions, 0);
assert_eq!(s1.undecodable, 65_536);
assert_eq!(s1.hits.len() as u64, 0);
// 64 KiB of 0x66 followed by F3 0F BC C0 (tzcnt eax, eax): the excess prefixes are marked
// undecodable in O(n), while the trailing F3 prefix is preserved so TZCNT is still detected.
let mut with_tzcnt: Vec<u8> = vec![0x66; 65_536];
with_tzcnt.push(0xF3);
with_tzcnt.push(0x0F);
with_tzcnt.push(0xBC);
with_tzcnt.push(0xC0);
let s2: IsaScan = scan_x86_64(&with_tzcnt);
assert_eq!(s2.instructions, 1);
assert_eq!(s2.undecodable, 65_525);
assert_eq!(s2.hits.len() as u64, 1);
let hit: IsaHit = match s2.hits.get(0).copied().ok_or(NotFound {}) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
assert!(matches!(hit.kind, IsaKind::Tzcnt));
assert_eq!(hit.at, 65_525);
Ok(())
});
}

/// Printable ASCII runs and UTF-16LE runs are both found, and the release needles match them.
#[test]
fn x86_string_scanner_finds_ascii_utf_16_and_release_leaks() {
rt::testing::check(|| {
let mut blob: Vec<u8> = Vec::new();
push_text(&mut blob, "build: /Users/alice/blood/tool");
blob.push(0);
blob.push(0);
let wide: Str = Str::lit("/home/alice");
let mut i: u64 = 0;
while i < wide.len() as u64 {
blob.push(wide.as_bytes()[i as usize]);
blob.push(0);
i += 1;
}
blob.push(0);
blob.push(0);
let bytes: Vec<u8> = blob;
let strings: Vec<FoundString> = find_strings(&bytes, 4);
assert_eq!(strings.len() as u64, 2);
let narrow: FoundString = match strings.get(0).cloned().ok_or(NotFound {}) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
assert!(!narrow.utf16);
assert!(narrow.text.contains("/Users/alice"));
let wide_found: FoundString = match strings.get(1).cloned().ok_or(NotFound {}) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
assert!(wide_found.utf16);
assert_eq!(&*wide_found.text, "/home/alice");
let needles: [Str; 2] = [Str::lit("/Users/"), Str::lit("/home/")];
let leaks: Vec<LeakFind> = scan_leaks(&bytes, &needles);
assert_eq!(leaks.len() as u64, 2);
let l0: LeakFind = match leaks.get(0).cloned().ok_or(NotFound {}) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
let l1: LeakFind = match leaks.get(1).cloned().ok_or(NotFound {}) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
assert_eq!(&*l0.needle, "/Users/");
assert_eq!(&*l1.needle, "/home/");
let clean: &[u8] = b"release notes for blood-lang.org\0nothing private";
assert_eq!(scan_leaks(clean, &needles).len() as u64, 0);
Ok(())
});
}

// ---------------------------------------------------------------------------------------------
// Adversarial fuzz: every parser over truncated and corrupted inputs
// ---------------------------------------------------------------------------------------------
/// No parser traps on a prefix of any length, nor on a byte replaced with 0xA5.
#[test]
fn fuzz_every_parser_over_truncation_and_single_byte_corruption() {
rt::testing::check(|| {
let elf: Vec<u8> = elf_fixture(false);
let macho: Vec<u8> = macho_fixture(0x77, true);
let pe: Vec<u8> = pe_fixture("KERNEL32.dll");
let limits: [u64; 12] = [0, 1, 2, 3, 8, 16, 32, 56, 64, 128, 0x200, 0x400];
let mut checks: u64 = 0;
let mut i: u64 = 0;
while i < limits.len() as u64 {
let cut: u64 = limits[i as usize];
if cut <= elf.len() as u64 {
let _ = parse_elf64(&(&elf)[..cut as usize]);
let _ = parse_ar(&(&elf)[..cut as usize]);
checks += 2;
}
if cut <= macho.len() as u64 {
let _ = parse_macho64(&(&macho)[..cut as usize]);
checks += 1;
}
if cut <= pe.len() as u64 {
let _ = parse_pe(&(&pe)[..cut as usize]);
let _ = validate_pe32_plus(&(&pe)[..cut as usize]);
checks += 2;
}
i += 1;
}
let mut broken_elf: Vec<u8> = rt::clone_vec(&elf);
let mut broken_macho: Vec<u8> = rt::clone_vec(&macho);
let mut broken_pe: Vec<u8> = rt::clone_vec(&pe);
let mut at: u64 = 0;
while at < 0x400 {
let elf_byte: u8 = (&broken_elf)[at as usize];
set_u8(&mut broken_elf, at, 0xA5);
let _ = parse_elf64(&broken_elf);
set_u8(&mut broken_elf, at, elf_byte);
let macho_byte: u8 = (&broken_macho)[at as usize];
set_u8(&mut broken_macho, at, 0xA5);
let _ = parse_macho64(&broken_macho);
let _ = scan_x86_64(&(&broken_macho)[0x300..0x340]);
set_u8(&mut broken_macho, at, macho_byte);
let pe_byte: u8 = (&broken_pe)[at as usize];
set_u8(&mut broken_pe, at, 0xA5);
let _ = parse_pe(&broken_pe);
let _ = validate_pe32_plus(&broken_pe);
set_u8(&mut broken_pe, at, pe_byte);
checks += 5;
at += 97;
}
assert_eq!(checks, 115);
Ok(())
});
}

/// Walks `bytes`'s Mach-O 64 load commands and returns the file offset of the first `want`
/// command header, or `.None` when absent or malformed.
pub(crate) fn find_load_command(bytes: &[u8], want: u32) -> Option<u64> {
let file: Mach64File = parse_macho64(bytes)?;
let bounds: LoadCommands = load_commands(&file)?;
let mut cmds: LoadCommandCursor = bounds.cursor();
while !cmds.done() {
let lc: LoadCommand = cmds.next(bytes)?;
if lc.cmd == want {
return Some(lc.at);
}
}
None
}

/// A codesign blob with impossible offsets or sizes refuses instead of reading outside the image.
#[test]
fn fuzz_codesign_refuses_impossible_signature_ranges() {
rt::testing::check(|| {
let signed: SignedImage = match sign_adhoc(macho_fixture(0x88, true), "com.example.tool") { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
assert!(matches!(verify_refusal(&signed.image), None));
let sig_cmd: u64 = match find_load_command(&signed.image, LC_CODE_SIGNATURE) { Some(v) => v, None => (return Err(TestError::Bad.into())) };
let file: Mach64File = macho_ok(&signed.image)?;
let parts: SignatureParts = match signature_parts(&file) { Some(v) => v, None => (return Err(TestError::Bad.into())) };
assert_eq!(sig_cmd, parts.signature_cmd);
assert!(u32_le(&signed.image, sig_cmd + LC_CMD_OFF) == Some(LC_CODE_SIGNATURE));
assert!(u32_le(&signed.image, sig_cmd + LC_CMDSIZE_OFF) == Some(16));
assert!(u32_le(&signed.image, sig_cmd + LINKEDIT_DATA_DATAOFF_OFF) == Some(signed.signature.dataoff as u32));
assert!(u32_le(&signed.image, sig_cmd + LINKEDIT_DATA_DATASIZE_OFF) == Some(signed.signature.datasize as u32));
// `dataoff` past EOF fails as `Truncated`.
let mut huge: Vec<u8> = rt::clone_vec(&signed.image);
set_u32_le(&mut huge, sig_cmd + LINKEDIT_DATA_DATAOFF_OFF, 0xFFFF_FFF0);
assert!(verify_refusal(&huge) == Some(VerifyError::Truncated));
// `datasize` shrunk to 1 byte without shrinking `__LINKEDIT` fails as `BadCodeLimit`
// because `sig_end != linkedit_end`.
let mut tiny: Vec<u8> = rt::clone_vec(&signed.image);
set_u32_le(&mut tiny, sig_cmd + LINKEDIT_DATA_DATASIZE_OFF, 1);
assert!(verify_refusal(&tiny) == Some(VerifyError::BadCodeLimit));
// `datasize` shrunk to 1 byte while kept flush with `__LINKEDIT` fails as `Truncated`
// (`datasize < CS_SUPERBLOB_HEADER_LEN`).
let mut tiny_flush: Vec<u8> = rt::clone_vec(&signed.image);
set_u32_le(&mut tiny_flush, sig_cmd + LINKEDIT_DATA_DATASIZE_OFF, 1);
set_u64_le(&mut tiny_flush, parts.linkedit_cmd + SEGMENT64_FILESIZE_OFF, (signed.signature.dataoff - parts.linkedit_fileoff) + 1);
assert!(verify_refusal(&tiny_flush) == Some(VerifyError::Truncated));
// `datasize` past EOF and 32-bit-wrapping `dataoff + datasize` both fail as `Truncated`.
let mut huge_size: Vec<u8> = rt::clone_vec(&signed.image);
set_u32_le(&mut huge_size, sig_cmd + LINKEDIT_DATA_DATASIZE_OFF, 0xFFFF_FFF0);
assert!(verify_refusal(&huge_size) == Some(VerifyError::Truncated));
let mut wrap: Vec<u8> = rt::clone_vec(&signed.image);
set_u32_le(&mut wrap, sig_cmd + LINKEDIT_DATA_DATAOFF_OFF, 0xFFFF_FFF0);
set_u32_le(&mut wrap, sig_cmd + LINKEDIT_DATA_DATASIZE_OFF, 0x20);
assert!(verify_refusal(&wrap) == Some(VerifyError::Truncated));
Ok(())
});
}

/// ELF64 images with nonzero table counts at offset 0 or undersized header entries are rejected.
#[test]
fn elf64_rejects_zero_phoff_shoff_with_nonzero_count_and_undersized_phentsize_shentsize() {
rt::testing::check(|| {
let base: Vec<u8> = elf_fixture(false);
assert!(matches!(parse_elf64(&base), Some(_)));
// e_phnum > 0 with e_phoff == 0
let mut zero_phoff: Vec<u8> = rt::clone_vec(&base);
set_u64_le(&mut zero_phoff, 32, 0);
assert!(matches!(parse_elf64(&zero_phoff), None));
// e_shnum > 0 with e_shoff == 0
let mut zero_shoff: Vec<u8> = rt::clone_vec(&base);
set_u64_le(&mut zero_shoff, 40, 0);
assert!(matches!(parse_elf64(&zero_shoff), None));
// e_phnum > 0 with e_phentsize < 56
let mut small_ph: Vec<u8> = rt::clone_vec(&base);
set_u16_le(&mut small_ph, 54, 48);
assert!(matches!(parse_elf64(&small_ph), None));
// e_shnum > 0 with e_shentsize < 64
let mut small_sh: Vec<u8> = rt::clone_vec(&base);
set_u16_le(&mut small_sh, 58, 48);
assert!(matches!(parse_elf64(&small_sh), None));
Ok(())
});
}

/// Mach-O 64 rejects undersized known load commands and unconsumed bytes in `sizeofcmds`.
#[test]
fn macho64_rejects_undersized_known_load_commands_and_ncmds_sizeofcmds_mismatch() {
rt::testing::check(|| {
// ncmds == 0 with sizeofcmds == 72 (unconsumed command bytes)
let mut s0: Vec<u8> = Vec::with_capacity(0x80);
push_zeros(&mut s0, 0x80);
let _ = patch_u32_le(&mut s0, 0, MH_MAGIC_64);
let _ = patch_u32_le(&mut s0, 4, CPU_TYPE_ARM64);
let _ = patch_u32_le(&mut s0, 12, MH_EXECUTE);
let _ = patch_u32_le(&mut s0, 16, 0);
let _ = patch_u32_le(&mut s0, 20, 72);
let v0: Vec<u8> = s0;
assert!(matches!(parse_macho64(&v0), None));
// ncmds == 1 with LC_UUID (24 B) but sizeofcmds == 40 (16 trailing bytes unconsumed)
let mut s1: Vec<u8> = Vec::with_capacity(0x80);
push_zeros(&mut s1, 0x80);
let _ = patch_u32_le(&mut s1, 0, MH_MAGIC_64);
let _ = patch_u32_le(&mut s1, 4, CPU_TYPE_ARM64);
let _ = patch_u32_le(&mut s1, 12, MH_EXECUTE);
let _ = patch_u32_le(&mut s1, 16, 1);
let _ = patch_u32_le(&mut s1, 20, 40);
put_cmd(&mut s1, 32, LC_UUID, 24);
let v1: Vec<u8> = s1;
assert!(matches!(parse_macho64(&v1), None));
// Undersized known load commands: LC_SEGMENT_64 (64 < 72), LC_SYMTAB (16 < 24),
// LC_DYSYMTAB (40 < 80), LC_LOAD_DYLIB (16 < 24), LC_UUID (16 < 24), LC_MAIN (16 < 24),
// LC_CODE_SIGNATURE (12 < 16), LC_DYLD_CHAINED_FIXUPS (12 < 16).
let cases: Vec<(u32, u32)> = vec![(LC_SEGMENT_64, 64), (LC_SYMTAB, 16), (LC_DYSYMTAB, 40), (LC_LOAD_DYLIB, 16), (LC_UUID, 16), (LC_MAIN, 16), (LC_CODE_SIGNATURE, 12), (LC_DYLD_CHAINED_FIXUPS, 12)];
for &pair in cases.iter() {
let mut sc: Vec<u8> = Vec::with_capacity(0x100);
push_zeros(&mut sc, 0x100);
let _ = patch_u32_le(&mut sc, 0, MH_MAGIC_64);
let _ = patch_u32_le(&mut sc, 4, CPU_TYPE_ARM64);
let _ = patch_u32_le(&mut sc, 12, MH_EXECUTE);
let _ = patch_u32_le(&mut sc, 16, 1);
let _ = patch_u32_le(&mut sc, 20, pair.1);
put_cmd(&mut sc, 32, pair.0, pair.1);
let vc: Vec<u8> = sc;
assert!(matches!(parse_macho64(&vc), None));
}
Ok(())
});
}

/// PE32+ rejects undersized `SizeOfOptionalHeader` and `NumberOfRvaAndSizes` past optional header.
#[test]
fn pe32_rejects_undersized_sizeofoptionalheader_and_overflowing_numberofrvaandsizes() {
rt::testing::check(|| {
let base: Vec<u8> = pe_fixture("KERNEL32.dll");
assert!(matches!(parse_pe(&base), Some(_)));
let pe_off: u64 = pe_offset(&base).unwrap_or(0);
let coff: u64 = pe_off + 4;
let opt: u64 = coff + 20;
// SizeOfOptionalHeader smaller than the 112-byte fixed PE32+ optional header.
let mut short_opt: Vec<u8> = rt::clone_vec(&base);
set_u16_le(&mut short_opt, coff + 16, 96);
assert!(matches!(parse_pe(&short_opt), None));
// NumberOfRvaAndSizes exceeds data directory slots within SizeOfOptionalHeader (240 => max 16).
let mut too_many_dirs: Vec<u8> = rt::clone_vec(&base);
set_u32_le(&mut too_many_dirs, opt + 108, 17);
assert!(matches!(parse_pe(&too_many_dirs), None));
// Huge NumberOfRvaAndSizes must not overflow `num_rva * 8`.
let mut huge_dirs: Vec<u8> = rt::clone_vec(&base);
set_u32_le(&mut huge_dirs, opt + 108, 0xFFFF_FFFF);
assert!(matches!(parse_pe(&huge_dirs), None));
// PE32 undersized SizeOfOptionalHeader (< 96).
let base32: Vec<u8> = pe32_fixture("KERNEL32.dll");
assert!(matches!(parse_pe(&base32), Some(_)));
let pe32_off: u64 = pe_offset(&base32).unwrap_or(0);
let mut short32: Vec<u8> = rt::clone_vec(&base32);
set_u16_le(&mut short32, pe32_off + 4 + 16, 80);
assert!(matches!(parse_pe(&short32), None));
Ok(())
});
}

// ---------------------------------------------------------------------------------------------
// Soundness regression tests: x86 prefixes, PE extents, Mach-O FAT tables, ELF glibc/ar,
// codesign directory offsets and cstr bounds
// ---------------------------------------------------------------------------------------------
/// Legacy prefixes accumulate, a legacy prefix after REX clears REX.W, and 66/REX.W immediate
/// widths (05, A9, 81, C7, 69, F7) plus 68 PUSH keep the next instruction on its real boundary.
#[test]
fn x86_scanner_accumulates_prefixes_resets_rex_w_and_sizes_every_immediate_form() {
rt::testing::check(|| {
let code: &[u8] = b"\x66\x05\x34\x12\xc5\xf9\xef\xc0";
let scan: IsaScan = scan_x86_64(code);
assert_eq!(scan.instructions, 2);
assert_eq!(scan.undecodable, 0);
assert_eq!(scan.hits.len() as u64, 1);
let hit: IsaHit = match scan.hits.get(0).copied().ok_or(NotFound {}) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
assert_eq!(hit.at, 4);
assert!(matches!(hit.kind, IsaKind::Vex));
let rex_then_legacy: &[u8] = b"\x48\x66\x05\x34\x12\xc5\xf9\xef\xc0";
let s2: IsaScan = scan_x86_64(rex_then_legacy);
assert_eq!(s2.instructions, 2);
let h2: IsaHit = match s2.hits.get(0).copied().ok_or(NotFound {}) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
assert_eq!(h2.at, 5);
let rex_immediate: &[u8] = b"\x66\x48\x05\x01\x02\x03\x04\xc5\xf9\xef\xc0";
let s3: IsaScan = scan_x86_64(rex_immediate);
assert_eq!(s3.instructions, 2);
let h3: IsaHit = match s3.hits.get(0).copied().ok_or(NotFound {}) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
assert_eq!(h3.at, 7);
let tzcnt: &[u8] = b"\xf3\x66\x0f\xbc\xc0";
let s4: IsaScan = scan_x86_64(tzcnt);
assert_eq!(s4.instructions, 1);
assert_eq!(s4.undecodable, 0);
let h4: IsaHit = match s4.hits.get(0).copied().ok_or(NotFound {}) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
assert!(matches!(h4.kind, IsaKind::Tzcnt));
// PUSH imm16 needs 66 without a later REX.W; 66 REX.W takes imm32.
let push16: &[u8] = b"\x66\x40\x68\x34\x12\xc5\xf9\xef\xc0";
let s5: IsaScan = scan_x86_64(push16);
assert_eq!(s5.instructions, 2);
let h5: IsaHit = match s5.hits.get(0).copied().ok_or(NotFound {}) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
assert_eq!(h5.at, 5);
let push32_66w: &[u8] = b"\x66\x48\x68\x01\x02\x03\x04\xc5\xf9\xef\xc0";
let s5b: IsaScan = scan_x86_64(push32_66w);
assert_eq!(s5b.instructions, 2);
let h5b: IsaHit = match s5b.hits.get(0).copied().ok_or(NotFound {}) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
assert_eq!(h5b.at, 7);
let a9_16: &[u8] = b"\x66\xa9\x34\x12\xc5\xf9\xef\xc0";
let s6: IsaScan = scan_x86_64(a9_16);
assert_eq!(s6.instructions, 2);
let h6: IsaHit = match s6.hits.get(0).copied().ok_or(NotFound {}) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
assert_eq!(h6.at, 4);
let a9_64: &[u8] = b"\x66\x48\xa9\x01\x02\x03\x04\xc5\xf9\xef\xc0";
let s7: IsaScan = scan_x86_64(a9_64);
assert_eq!(s7.instructions, 2);
let h7: IsaHit = match s7.hits.get(0).copied().ok_or(NotFound {}) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
assert_eq!(h7.at, 7);
let group16: &[u8] = b"\x66\x81\xc0\x34\x12\xc5\xf9\xef\xc0";
let s8: IsaScan = scan_x86_64(group16);
assert_eq!(s8.instructions, 2);
let h8: IsaHit = match s8.hits.get(0).copied().ok_or(NotFound {}) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
assert_eq!(h8.at, 5);
let group64: &[u8] = b"\x66\x48\x81\xc0\x01\x02\x03\x04\xc5\xf9\xef\xc0";
let s9: IsaScan = scan_x86_64(group64);
assert_eq!(s9.instructions, 2);
let h9: IsaHit = match s9.hits.get(0).copied().ok_or(NotFound {}) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
assert_eq!(h9.at, 8);
let test16: &[u8] = b"\x66\xf7\xc1\x34\x12\xc5\xf9\xef\xc0";
let s10: IsaScan = scan_x86_64(test16);
assert_eq!(s10.instructions, 2);
let h10: IsaHit = match s10.hits.get(0).copied().ok_or(NotFound {}) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
assert_eq!(h10.at, 5);
let test64: &[u8] = b"\x66\x48\xf7\xc1\x01\x02\x03\x04\xc5\xf9\xef\xc0";
let s11: IsaScan = scan_x86_64(test64);
assert_eq!(s11.instructions, 2);
let h11: IsaHit = match s11.hits.get(0).copied().ok_or(NotFound {}) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
assert_eq!(h11.at, 8);
Ok(())
});
}

/// A truncated instruction never returns a length past the buffer or counts as decoded.
#[test]
fn x86_scanner_caps_instruction_length_at_the_remaining_bytes() {
rt::testing::check(|| {
let truncated_call: &[u8] = b"\xe8\x01\x02\x03";
assert_eq!(decode_instruction(truncated_call, 0).len, 0);
let full_call: &[u8] = b"\xe8\x01\x02\x03\x04";
assert_eq!(decode_instruction(full_call, 0).len, 5);
let truncated_movabs: &[u8] = b"\x48\xb8\x01\x02";
assert_eq!(decode_instruction(truncated_movabs, 0).len, 0);
let s: IsaScan = scan_x86_64(b"\xe8");
assert_eq!(s.instructions, 0);
assert_eq!(s.hits.len() as u64, 0);
assert_eq!(s.undecodable, 1);
Ok(())
});
}

/// POPCNT, MOVBE/CRC32 and every legacy 0F 38/0F 3A sub-map are flagged non-baseline.
#[test]
fn x86_scanner_classifies_popcnt_movbe_crc32_and_ssse3_sse4_maps() {
rt::testing::check(|| {
let popcnt: IsaScan = scan_x86_64(b"\xf3\x0f\xb8\xc0");
assert!(popcnt.instructions == 1 && popcnt.undecodable == 0);
let hp: IsaHit = match popcnt.hits.get(0).copied().ok_or(NotFound {}) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
assert!(matches!(hp.kind, IsaKind::Popcnt));
let movbe: IsaScan = scan_x86_64(b"\x0f\x38\xf0\x00");
let hm: IsaHit = match movbe.hits.get(0).copied().ok_or(NotFound {}) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
assert!(matches!(hm.kind, IsaKind::Movbe));
let movbe16: IsaScan = scan_x86_64(b"\x66\x0f\x38\xf1\x00");
let hm16: IsaHit = match movbe16.hits.get(0).copied().ok_or(NotFound {}) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
assert!(matches!(hm16.kind, IsaKind::Movbe));
let crc32: IsaScan = scan_x86_64(b"\xf2\x0f\x38\xf0\xc0");
let hc: IsaHit = match crc32.hits.get(0).copied().ok_or(NotFound {}) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
assert!(matches!(hc.kind, IsaKind::Crc32));
let crc32_16: IsaScan = scan_x86_64(b"\xf2\x66\x0f\x38\xf1\xc0");
let hc16: IsaHit = match crc32_16.hits.get(0).copied().ok_or(NotFound {}) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
assert!(matches!(hc16.kind, IsaKind::Crc32));
let ssse3: IsaScan = scan_x86_64(b"\x66\x0f\x38\x00\xc0");
let hs: IsaHit = match ssse3.hits.get(0).copied().ok_or(NotFound {}) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
assert!(matches!(hs.kind, IsaKind::Ssse3));
let palignr: IsaScan = scan_x86_64(b"\x66\x0f\x3a\x0f\xc0\x08");
let hpal: IsaHit = match palignr.hits.get(0).copied().ok_or(NotFound {}) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
assert!(matches!(hpal.kind, IsaKind::Ssse3));
let ptest: IsaScan = scan_x86_64(b"\x66\x0f\x38\x17\xc0");
let hpt: IsaHit = match ptest.hits.get(0).copied().ok_or(NotFound {}) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
assert!(matches!(hpt.kind, IsaKind::Sse41));
let roundps: IsaScan = scan_x86_64(b"\x66\x0f\x3a\x08\xc0\x01");
let hr: IsaHit = match roundps.hits.get(0).copied().ok_or(NotFound {}) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
assert!(matches!(hr.kind, IsaKind::Sse41));
let pcmpgtq: IsaScan = scan_x86_64(b"\x66\x0f\x38\x37\xc0");
let hq: IsaHit = match pcmpgtq.hits.get(0).copied().ok_or(NotFound {}) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
assert!(matches!(hq.kind, IsaKind::Sse42));
let pcmpistri: IsaScan = scan_x86_64(b"\x66\x0f\x3a\x63\xc0\x01");
let hpi: IsaHit = match pcmpistri.hits.get(0).copied().ok_or(NotFound {}) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
assert!(matches!(hpi.kind, IsaKind::Sse42));
// Legacy AES-NI, PCLMULQDQ and SHA-NI report their own non-baseline variants.
let aes: IsaScan = scan_x86_64(b"\x66\x0f\x38\xdc\xc0");
let ha: IsaHit = match aes.hits.get(0).copied().ok_or(NotFound {}) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
assert!(matches!(ha.kind, IsaKind::Aes));
let pclmul: IsaScan = scan_x86_64(b"\x66\x0f\x3a\x44\xc0\x00");
let hpcl: IsaHit = match pclmul.hits.get(0).copied().ok_or(NotFound {}) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
assert!(matches!(hpcl.kind, IsaKind::Pclmul));
let sha: IsaScan = scan_x86_64(b"\x0f\x38\xc8\xc0");
let hsha: IsaHit = match sha.hits.get(0).copied().ok_or(NotFound {}) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
assert!(matches!(hsha.kind, IsaKind::Sha));
assert!(!is_baseline_compatible(&popcnt));
Ok(())
});
}

/// Whether `code` decodes as one SSE3 instruction for `opcode` at offset 0 and fails baseline.
pub(crate) fn sse3_hit_matches(code: &[u8], opcode: u32) -> bool {
let scan: IsaScan = scan_x86_64(code);
if scan.instructions != 1 || scan.undecodable != 0 || scan.hits.len() != 1 || is_baseline_compatible(&scan) {
return false;
}
let hit: IsaHit = scan.hits[0];
hit.at == 0 && matches!(hit.kind, IsaKind::Sse3) && hit.opcode == opcode
}

/// Whether `code` decodes as one baseline instruction with zero ISA hits.
pub(crate) fn baseline_single_passes(code: &[u8]) -> bool {
let scan: IsaScan = scan_x86_64(code);
scan.instructions == 1 && scan.undecodable == 0 && scan.hits.is_empty() && is_baseline_compatible(&scan)
}

/// Prefix-dependent SSE3 opcodes in the plain 0F map yield one SSE3 hit and fail the baseline
/// check, while baseline SSE/SSE2 siblings sharing 0F 12 and 0F 16 remain clean.
#[test]
fn x86_scanner_classifies_prefix_dependent_sse3_two_byte_opcodes() {
rt::testing::check(|| {
// HADDPS xmm0, xmm0 (F2 0F 7C C0).
let haddps: IsaScan = scan_x86_64(b"\xf2\x0f\x7c\xc0");
assert_eq!(haddps.instructions, 1);
assert_eq!(haddps.undecodable, 0);
assert_eq!(haddps.hits.len() as u64, 1);
assert!(!is_baseline_compatible(&haddps));
assert!(!uses_vex(&haddps));
assert!(!uses_bmi_or_fma(&haddps));
let hh: IsaHit = match haddps.hits.get(0).copied().ok_or(NotFound {}) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
assert!(hh.at == 0 && matches!(hh.kind, IsaKind::Sse3) && hh.opcode == 0x7C);
// All remaining prefix-dependent SSE3 encodings in the 0F map, plus REX and F2/F3 over 66.
assert!(sse3_hit_matches(b"\x66\x0f\x7c\xc0", 0x7C));
assert!(sse3_hit_matches(b"\x66\x0f\x7d\xc0", 0x7D));
assert!(sse3_hit_matches(b"\xf2\x0f\x7d\xc0", 0x7D));
assert!(sse3_hit_matches(b"\x66\x0f\xd0\xc0", 0xD0));
assert!(sse3_hit_matches(b"\xf2\x0f\xd0\xc0", 0xD0));
assert!(sse3_hit_matches(b"\xf3\x0f\x12\xc0", 0x12));
assert!(sse3_hit_matches(b"\xf2\x0f\x12\xc0", 0x12));
assert!(sse3_hit_matches(b"\xf3\x0f\x16\xc0", 0x16));
assert!(sse3_hit_matches(b"\xf2\x0f\xf0\x00", 0xF0));
assert!(sse3_hit_matches(b"\xf2\x45\x0f\x7c\xc8", 0x7C));
assert!(sse3_hit_matches(b"\x66\xf2\x0f\x7c\xc0", 0x7C));
assert!(sse3_hit_matches(b"\xf3\x66\x0f\x12\xc0", 0x12));
// Embedded between baseline instructions: push rbp; haddps xmm0, xmm0; ret.
let mixed: IsaScan = scan_x86_64(b"\x55\xf2\x0f\x7c\xc0\xc3");
assert!(mixed.instructions == 3 && mixed.undecodable == 0 && mixed.hits.len() == 1);
assert!(!is_baseline_compatible(&mixed));
let hm: IsaHit = match mixed.hits.get(0).copied().ok_or(NotFound {}) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
assert!(hm.at == 1 && matches!(hm.kind, IsaKind::Sse3) && hm.opcode == 0x7C);
// Baseline SSE/SSE2 encodings on 0F 12 and 0F 16 stay clean.
assert!(baseline_single_passes(b"\x0f\x12\x00"));
assert!(baseline_single_passes(b"\x0f\x12\xc0"));
assert!(baseline_single_passes(b"\x66\x0f\x12\x00"));
assert!(baseline_single_passes(b"\x0f\x16\x00"));
assert!(baseline_single_passes(b"\x0f\x16\xc0"));
assert!(baseline_single_passes(b"\x66\x0f\x16\x00"));
// Non-SSE3/reserved prefixes on 0F 16/7C/7D/D0/F0 (including F3 overriding 66) do not report SSE3.
assert_eq!(scan_x86_64(b"\xf2\x0f\x16\xc0").hits.len() as u64, 0);
assert_eq!(scan_x86_64(b"\x0f\x7c\xc0").hits.len() as u64, 0);
assert_eq!(scan_x86_64(b"\xf3\x0f\x7c\xc0").hits.len() as u64, 0);
assert_eq!(scan_x86_64(b"\x66\xf3\x0f\x7c\xc0").hits.len() as u64, 0);
assert_eq!(scan_x86_64(b"\x66\x0f\xf0\x00").hits.len() as u64, 0);
assert_eq!(scan_x86_64(b"\xf3\x0f\xf0\x00").hits.len() as u64, 0);
// Truncated HADDPS (missing ModRM) is undecodable with no hit.
assert_eq!(decode_instruction(b"\xf2\x0f\x7c", 0).len, 0);
let trunc: IsaScan = scan_x86_64(b"\xf2\x0f\x7c");
assert!(trunc.instructions == 0 && trunc.undecodable == 3 && trunc.hits.is_empty());
assert!(!is_baseline_compatible(&trunc));
Ok(())
});
}

/// SSE4a `EXTRQ`/`INSERTQ` on `66`/`F2 0F 78` carry two `imm8` operands, `66`/`F2 0F 79` are
/// register-only without immediates, and both report `LegacyExt` while `NP` (`VMREAD`/`VMWRITE`)
/// stays 0-immediate and `F3` or prefixed memory ModRM forms are undecodable.
#[test]
fn x86_scanner_decodes_sse4a_extrq_and_insertq_lengths_and_flags_legacyext() {
rt::testing::check(|| {
// 66 0F 78 C0 04 02 = extrq $2, $4, %xmm0 (6 bytes).
let extrq_immediate = decode_instruction(b"\x66\x0f\x78\xc0\x04\x02", 0);
assert_eq!(extrq_immediate.len, 6);
assert!(matches!(extrq_immediate.kind, Some(IsaKind::LegacyExt)));
assert_eq!(extrq_immediate.opcode, 0x78);
// F2 0F 78 C1 04 02 = insertq $2, $4, %xmm1, %xmm0 (6 bytes); F2 overrides 66.
let insertq_immediate = decode_instruction(b"\xf2\x0f\x78\xc1\x04\x02", 0);
assert_eq!(insertq_immediate.len, 6);
assert!(matches!(insertq_immediate.kind, Some(IsaKind::LegacyExt)));
assert_eq!(insertq_immediate.opcode, 0x78);
let insertq_66_f2 = decode_instruction(b"\x66\xf2\x0f\x78\xc1\x04\x02", 0);
assert_eq!(insertq_66_f2.len, 7);
assert!(matches!(insertq_66_f2.kind, Some(IsaKind::LegacyExt)));
// Register-only 0F 79 forms take no immediates.
let extrq_register = decode_instruction(b"\x66\x0f\x79\xc1", 0);
assert_eq!(extrq_register.len, 4);
assert!(matches!(extrq_register.kind, Some(IsaKind::LegacyExt)));
assert_eq!(extrq_register.opcode, 0x79);
let insertq_register = decode_instruction(b"\xf2\x0f\x79\xc1", 0);
assert_eq!(insertq_register.len, 4);
assert!(matches!(insertq_register.kind, Some(IsaKind::LegacyExt)));
assert_eq!(insertq_register.opcode, 0x79);
// Trailing imm8 bytes must not be decoded as a separate VEX opcode or swallow a following ret.
let with_vex_immediate = scan_x86_64(b"\x66\x0f\x78\xc0\xc5\xf8\xc3");
assert_eq!(with_vex_immediate.instructions, 2);
assert_eq!(with_vex_immediate.undecodable, 0);
assert_eq!(with_vex_immediate.hits.len() as u64, 1);
assert!(matches!(with_vex_immediate.hits[0].kind, IsaKind::LegacyExt));
assert!(!is_baseline_compatible(&with_vex_immediate));
// Truncated EXTRQ/INSERTQ (missing one or both imm8 bytes) are undecodable and not baseline.
assert_eq!(decode_instruction(b"\x66\x0f\x78\xc0", 0).len, 0);
assert_eq!(decode_instruction(b"\x66\x0f\x78\xc0\x04", 0).len, 0);
assert_eq!(decode_instruction(b"\xf2\x0f\x78\xc1\x04", 0).len, 0);
let truncated_extrq = scan_x86_64(b"\x66\x0f\x78\xc0");
assert_eq!(truncated_extrq.undecodable, 1);
assert!(!is_baseline_compatible(&truncated_extrq));
let truncated_insertq = scan_x86_64(b"\xf2\x0f\x78\xc1\x04");
assert_eq!(truncated_insertq.undecodable, 2);
assert!(!is_baseline_compatible(&truncated_insertq));
// NP (VMREAD/VMWRITE) stays 0-immediate; F3 and prefixed memory ModRM forms are undecodable.
let vmread = decode_instruction(b"\x0f\x78\xc0", 0);
assert_eq!(vmread.len, 3);
assert!(matches!(vmread.kind, None));
let vmwrite = decode_instruction(b"\x0f\x79\xc0", 0);
assert_eq!(vmwrite.len, 3);
assert!(matches!(vmwrite.kind, None));
let f3_override = decode_instruction(b"\x66\xf3\x0f\x78\xc0", 0);
assert_eq!(f3_override.len, 0);
assert!(matches!(f3_override.kind, None));
let memory_form = decode_instruction(b"\x66\x0f\x78\x00\x04\x02", 0);
assert_eq!(memory_form.len, 0);
assert!(matches!(memory_form.kind, None));
let memory_form_79 = decode_instruction(b"\x66\x0f\x79\x00", 0);
assert_eq!(memory_form_79.len, 0);
assert!(matches!(memory_form_79.kind, None));
Ok(())
});
}

/// PE RVAs use virtual_size (falling back to raw size only when it is zero), so a section's
/// raw extent can never shadow the import directory, and the header fast path stops at the
/// lowest section RVA.
#[test]
fn pe_maps_rvas_through_virtual_size_and_clamps_the_header_fast_path() {
rt::testing::check(|| {
let mut bytes: Vec<u8> = pe_fixture("KERNEL32.dll");
// .text is at 0x148: a small virtual extent next to .idata and a much larger raw extent.
set_u32_le(&mut bytes, 0x148 + 8, 0x10);
set_u32_le(&mut bytes, 0x148 + 12, 0x1F00);
set_u32_le(&mut bytes, 0x148 + 16, 0x200);
let file: PeFile = pe_ok(&bytes)?;
assert!(rva_to_offset(&file, 0x2000) == Some(0x400));
let sec: PeSection = match section_for_rva(&file, 0x2000) { Some(v) => v, None => (return Err(TestError::Bad.into())) };
assert_eq!(&*sec.name(), ".idata");
let imports: Vec<PeImport> = parse_imports(&bytes, &file);
assert_eq!(imports.len() as u64, 1);
// .idata at 0x170: virtual size 0x10 cuts off the raw tail at RVA 0x2080.
let mut short: Vec<u8> = pe_fixture("KERNEL32.dll");
set_u32_le(&mut short, 0x170 + 8, 0x10);
let short_file: PeFile = pe_ok(&short)?;
assert!(rva_to_offset(&short_file, 0x2008) == Some(0x408));
assert!(matches!(rva_to_offset(&short_file, 0x2080), None));
// A section at RVA 0x100 shadows the file-header fast path above it.
let mut low: Vec<u8> = pe_fixture("KERNEL32.dll");
set_u32_le(&mut low, 0x148 + 12, 0x100);
let low_file: PeFile = pe_ok(&low)?;
assert!(rva_to_offset(&low_file, 0x80) == Some(0x80));
assert!(matches!(rva_to_offset(&low_file, 0x180), None));
assert!(rva_to_offset(&low_file, 0x100) == Some(0x200));
// A header path that names a byte past the image buffer is refused.
let mut huge_headers: Vec<u8> = pe_fixture("KERNEL32.dll");
set_u32_le(&mut huge_headers, 0x58 + 60, 0x1000);
let huge_file: PeFile = pe_ok(&huge_headers)?;
assert!(rva_to_offset(&huge_file, 0x100) == Some(0x100));
assert!(matches!(rva_to_offset(&huge_file, 0x800), None));
Ok(())
});
}

/// The checksum length fold wraps instead of trapping, and an impossible checksum offset is
/// safely ignored rather than overflowing checksum_offset + 4.
#[test]
fn pe_checksum_wraps_the_length_fold_and_ignores_an_overflowing_offset() {
rt::testing::check(|| {
assert_eq!(checksum_finalize(0xFFFF, 0xFFFF_FFFF), 0xFFFE);
assert_eq!(pe_checksum(b"\x01\x02", 0xFFFF_FFFF_FFFF_FFFF), 0x0203);
assert_eq!(pe_checksum(b"", 0xFFFF_FFFF_FFFF_FFFF), 0);
Ok(())
});
}

/// PE32+ validation demands the full 112-byte optional header and a section table that fits.
#[test]
fn pe32_validation_requires_a_full_optional_header_and_section_table() {
rt::testing::check(|| {
let bytes: Vec<u8> = pe_fixture("KERNEL32.dll");
let mut opt_size_two: Vec<u8> = rt::clone_vec(&bytes);
set_u16_le(&mut opt_size_two, 0x44 + 16, 2);
assert!(!matches!(validate_pe32_plus(&opt_size_two), PeValidation::Valid(..)));
let mut opt_size_96: Vec<u8> = rt::clone_vec(&bytes);
set_u16_le(&mut opt_size_96, 0x44 + 16, 96);
assert!(!matches!(validate_pe32_plus(&opt_size_96), PeValidation::Valid(..)));
let cut = &(&bytes)[..0x160];
assert!(!matches!(validate_pe32_plus(cut), PeValidation::Valid(..)));
// The optional header's full 240 bytes only hold 16 data directories.
let mut rva_99: Vec<u8> = rt::clone_vec(&bytes);
set_u32_le(&mut rva_99, 0x58 + 108, 99);
assert!(!matches!(validate_pe32_plus(&rva_99), PeValidation::Valid(..)));
Ok(())
});
}

/// A nonzero import_size under one 20-byte descriptor refuses immediately, and a truncated
/// descriptor in the buffer stops the walk without reading past it.
#[test]
fn pe_import_walk_rejects_a_short_import_size_and_a_truncated_descriptor() {
rt::testing::check(|| {
let bytes: Vec<u8> = pe_fixture("KERNEL32.dll");
let mut zero_size: Vec<u8> = rt::clone_vec(&bytes);
set_u32_le(&mut zero_size, 0xD4, 0);
let zero_file: PeFile = pe_ok(&zero_size)?;
assert_eq!(parse_imports(&zero_size, &zero_file).len() as u64, 1);
let mut tiny_size: Vec<u8> = rt::clone_vec(&bytes);
set_u32_le(&mut tiny_size, 0xD4, 4);
let tiny_file: PeFile = pe_ok(&tiny_size)?;
assert_eq!(parse_imports(&tiny_size, &tiny_file).len() as u64, 0);
let cut = &(&bytes)[..0x405];
let cut_file: PeFile = pe_ok(cut)?;
assert_eq!(parse_imports(cut, &cut_file).len() as u64, 0);
Ok(())
});
}

/// read_cstr advances past the terminator and refuses an unterminated name without moving the
/// cursor.
#[test]
fn cursor_cstr_consumes_the_terminator_and_refuses_an_unterminated_name() {
rt::testing::check(|| {
let mut c = rt::Reader::new(b"ab\0cd");
assert!(read_cstr(&mut c, 4) == Some(Str::lit("ab")));
assert_eq!(c.pos(), 3);
assert!(c.u8() == Some(99));
let mut full = rt::Reader::new(b"abc\0");
assert!(read_cstr(&mut full, 4) == Some(Str::lit("abc")));
assert_eq!(full.pos(), 4);
assert!(full.is_empty());
let mut unterminated = rt::Reader::new(b"abcdef");
assert!(matches!(read_cstr(&mut unterminated, 3), None));
assert_eq!(unterminated.pos(), 0);
let mut missing = rt::Reader::new(b"abc");
assert!(matches!(read_cstr(&mut missing, 3), None));
assert_eq!(missing.pos(), 0);
let mut terminated = rt::Reader::new(b"abc\0tail");
assert!(read_cstr(&mut terminated, 10) == Some(Str::lit("abc")));
assert_eq!(terminated.pos(), 4);
Ok(())
});
}

/// A NUL byte sitting exactly at `stop` (`c.at + max`) lies outside the bounded window and must be
/// refused without moving the cursor, including at non-zero offsets, `max == 0`, and `u64.MAX`.
#[test]
fn cursor_cstr_refuses_a_nul_terminator_at_the_max_boundary() {
rt::testing::check(|| {
let mut exact = rt::Reader::new(b"abc\0");
assert!(matches!(read_cstr(&mut exact, 3), None));
assert_eq!(exact.pos(), 0);
assert!(read_cstr(&mut exact, 4) == Some(Str::lit("abc")));
assert_eq!(exact.pos(), 4);
let mut zero = rt::Reader::new(b"\0");
assert!(matches!(read_cstr(&mut zero, 0), None));
assert_eq!(zero.pos(), 0);
assert!(read_cstr(&mut zero, 1) == Some(Str::new()));
assert_eq!(zero.pos(), 1);
let mut shifted = rt::Reader::new(b"xyabc\0z");
assert!(matches!(shifted.seek(2), Some(())));
assert!(matches!(read_cstr(&mut shifted, 3), None));
assert_eq!(shifted.pos(), 2);
assert!(read_cstr(&mut shifted, 4) == Some(Str::lit("abc")));
assert_eq!(shifted.pos(), 6);
let mut huge = rt::Reader::new(b"ab\0c");
assert!(read_cstr(&mut huge, u64::MAX) == Some(Str::lit("ab")));
assert_eq!(huge.pos(), 3);
let mut huge_missing = rt::Reader::new(b"ab");
assert!(matches!(read_cstr(&mut huge_missing, u64::MAX), None));
assert_eq!(huge_missing.pos(), 0);
Ok(())
});
}

/// A rewritten version_r naming GLIBC_ABI_DT_RELR keeps it in `versions` but out of `max`, and a
/// truncated Vernaux chain or one that terminates before vn_cnt answers None.
#[test]
fn elf64_refuses_non_numeric_glibc_versions_and_incomplete_version_r_chains() {
rt::testing::check(|| {
assert!(matches!(parse_version("2.34"), Some(_)));
assert!(matches!(parse_version("2.2.5"), Some(_)));
assert!(matches!(parse_version("ABI_DT_RELR"), None));
assert!(matches!(parse_version("PRIVATE"), None));
assert!(matches!(parse_version("2..3"), None));
assert!(matches!(parse_version("2.34a"), None));
assert!(matches!(parse_version(".2"), None));
assert!(matches!(parse_version("2."), None));
assert!(matches!(parse_version("999999999999999999999"), None));
assert!(matches!(parse_version(""), None));
assert!(matches!(compare_versions("2.34.0.1", "2.34"), Some(Ordering::Greater)));
assert!(matches!(compare_versions("2.34", "2.34.0.1"), Some(Ordering::Less)));
assert!(matches!(compare_versions("2.34", "2.34.0"), Some(Ordering::Equal)));
assert!(matches!(compare_versions("GLIBC_PRIVATE", "2.34"), None));
let mut named: Vec<u8> = elf_fixture(false);
patch_text(&mut named, 0x220, "GLIBC_ABI_DT_RELR\0");
set_u32_le(&mut named, 0x2A8, 0x20);
let named_file: Elf64File = elf_ok(&named)?;
let needs: GlibcNeeds = match glibc_needs(&named, &named_file) { Some(v) => v, None => (return Err(TestError::Bad.into())) };
assert_eq!(needs.versions.len() as u64, 2);
let second: Str = needs.versions.get(1).cloned().ok_or(NotFound {}).unwrap_or_default();
assert_eq!(&*second, "ABI_DT_RELR");
assert_eq!(&*needs.max, "2.34");
let mut truncated: Vec<u8> = elf_fixture(false);
set_u64_le(&mut truncated, 0x4C0 + 32, 0x18);
let truncated_file: Elf64File = elf_ok(&truncated)?;
assert!(matches!(glibc_needs(&truncated, &truncated_file), None));
let mut early: Vec<u8> = elf_fixture(false);
set_u16_le(&mut early, 0x282, 3);
let early_file: Elf64File = elf_ok(&early)?;
assert!(matches!(glibc_needs(&early, &early_file), None));
let mut bad_next: Vec<u8> = elf_fixture(false);
set_u32_le(&mut bad_next, 0x29C, 0xFFFF_FFFF);
let bad_next_file: Elf64File = elf_ok(&bad_next)?;
assert!(matches!(glibc_needs(&bad_next, &bad_next_file), None));
// A .gnu.version_r smaller than one Verneed header is refused on the first iteration.
let mut tiny: Vec<u8> = elf_fixture(false);
set_u64_le(&mut tiny, 0x4C0 + 32, 0x8);
let tiny_file: Elf64File = elf_ok(&tiny)?;
assert!(matches!(glibc_needs(&tiny, &tiny_file), None));
// A second Verneed whose 16-byte header is cut off by the section size is refused.
let mut cut_second: Vec<u8> = elf_two_verneed_fixture();
set_u64_le(&mut cut_second, 0x4C0 + 32, 0x28);
let cut_second_file: Elf64File = elf_ok(&cut_second)?;
assert!(matches!(glibc_needs(&cut_second, &cut_second_file), None));
// A Vernaux whose vna_name points outside the linked string table is not silently skipped.
let mut unnamed: Vec<u8> = elf_fixture(false);
set_u32_le(&mut unnamed, 0x298, 0xFFFF);
let unnamed_file: Elf64File = elf_ok(&unnamed)?;
assert!(matches!(glibc_needs(&unnamed, &unnamed_file), None));
Ok(())
});
}

/// Thin BSD #1/N members advance over the inline name and its pad, /N past the string table is
/// refused, and trailing garbage, overrunning entries and >100,000 members all answer None.
#[test]
fn ar_enforces_thin_bsd_name_stride_long_offsets_and_strict_trailing_bytes() {
rt::testing::check(|| {
let mut bsd: Vec<u8> = Vec::new();
push_text(&mut bsd, "!<thin>");
bsd.push(10);
push_ar_header(&mut bsd, "#1/9", 9);
bsd.extend_from_slice(b"odd.o\0xxx");
bsd.push(0);
push_ar_header(&mut bsd, "next.o/", 0);
let bsd_bytes: Vec<u8> = bsd;
let parsed: ArArchive = match parse_ar(&bsd_bytes) { Some(v) => v, None => (return Err(TestError::Bad.into())) };
assert!(parsed.thin);
assert_eq!(parsed.members.len() as u64, 2);
let m0: ArMember = match parsed.members.get(0).cloned().ok_or(NotFound {}) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
let m1: ArMember = match parsed.members.get(1).cloned().ok_or(NotFound {}) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
assert_eq!(&*m0.name, "odd.o");
assert_eq!(&*m1.name, "next.o");
let mut bad: Vec<u8> = Vec::new();
push_text(&mut bad, "!<arch>");
bad.push(10);
push_ar_header(&mut bad, "//", 4);
bad.extend_from_slice(b"a.o\0");
push_ar_header(&mut bad, "/9999", 0);
assert!(matches!(parse_ar(&bad), None));
let mut no_table: Vec<u8> = Vec::new();
push_text(&mut no_table, "!<arch>");
no_table.push(10);
push_ar_header(&mut no_table, "/5", 0);
assert!(matches!(parse_ar(&no_table), None));
let mut ok: Vec<u8> = Vec::new();
push_text(&mut ok, "!<arch>");
ok.push(10);
push_ar_header(&mut ok, "x.o/", 0);
ok.push(10);
assert!(matches!(parse_ar(&ok), Some(_)));
let mut garbage: Vec<u8> = Vec::new();
push_text(&mut garbage, "!<arch>");
garbage.push(10);
push_ar_header(&mut garbage, "x.o/", 0);
garbage.push(120);
assert!(matches!(parse_ar(&garbage), None));
let mut partial: Vec<u8> = Vec::new();
push_text(&mut partial, "!<arch>");
partial.push(10);
push_ar_header(&mut partial, "x.o/", 0);
partial.extend_from_slice(b"0123456789");
assert!(matches!(parse_ar(&partial), None));
let mut overrun: Vec<u8> = Vec::new();
push_text(&mut overrun, "!<arch>");
overrun.push(10);
push_ar_header(&mut overrun, "x.o/", 1);
overrun.extend_from_slice(b"z");
assert!(matches!(parse_ar(&overrun), None));
let mut many: Vec<u8> = Vec::with_capacity((8 + 60 * 100_001) as usize);
push_text(&mut many, "!<arch>");
many.push(10);
let empty_header: Vec<u8> = ar_header("x.o/", 0);
let mut i: u64 = 0;
while i < 100_001 {
many.extend_from_slice(&empty_header);
i += 1;
}
assert!(matches!(parse_ar(&many), None));
Ok(())
});
}

/// Fat headers need eight bytes, a truncated slice table is rejected, and a slice may not point
/// into its own table or past the buffer.
#[test]
fn macho64_refuses_truncated_fat_headers_and_slices_inside_the_table() {
rt::testing::check(|| {
assert!(matches!(fat_header(b"\xca\xfe\xba\xbe"), None));
assert!(matches!(fat_header(b"\xca\xfe\xba\xbe\x00\x00\x00"), None));
let mut s: Vec<u8> = Vec::with_capacity(8);
push_zeros(&mut s, 8);
let _ = patch_u32_be(&mut s, 0, FAT_MAGIC);
let _ = patch_u32_be(&mut s, 4, 2);
let eight: Vec<u8> = s;
assert!(matches!(fat_header(&eight), Some(_)));
assert_eq!(fat_slices(&eight).len() as u64, 0);
assert!(matches!(pick_slice(&eight, 0), None));
let mut t: Vec<u8> = Vec::with_capacity(0x80);
push_zeros(&mut t, 0x80);
let _ = patch_u32_be(&mut t, 0, FAT_MAGIC);
let _ = patch_u32_be(&mut t, 4, 1);
let _ = patch_u32_be(&mut t, 8, CPU_TYPE_X86_64);
let _ = patch_u32_be(&mut t, 12, 0);
let _ = patch_u32_be(&mut t, 16, 8);
let _ = patch_u32_be(&mut t, 20, 4);
let _ = patch_u32_be(&mut t, 24, 12);
let inside: Vec<u8> = t;
assert_eq!(fat_slices(&inside).len() as u64, 1);
assert!(matches!(pick_slice(&inside, 0), None));
let mut past: Vec<u8> = rt::clone_vec(&inside);
set_u32_be(&mut past, 16, 0x1000);
assert!(matches!(pick_slice(&past, 0), None));
Ok(())
});
}

/// A dylib load command whose name offset points inside its fixed header or outside its
/// cmdsize rejects the whole image instead of being silently skipped.
#[test]
fn macho64_refuses_a_malformed_lc_load_dylib_name_range() {
rt::testing::check(|| {
let dylib_at: u64 = 32 + 152 + 72;
let mut below: Vec<u8> = macho_fixture(0xAA, true);
set_u32_le(&mut below, dylib_at + 8, 8);
assert!(matches!(parse_macho64(&below), None));
let mut at_end: Vec<u8> = macho_fixture(0xAA, true);
set_u32_le(&mut at_end, dylib_at + 8, 56);
assert!(matches!(parse_macho64(&at_end), None));
let mut huge: Vec<u8> = macho_fixture(0xAA, true);
set_u32_le(&mut huge, dylib_at + 8, 0xFFFF_FFFF);
assert!(matches!(parse_macho64(&huge), None));
Ok(())
});
}

/// The CodeDirectory identifier and hash table must sit past the fixed header, and this write
/// format carries no special slots.
#[test]
fn codesign_refuses_codedirectory_offsets_inside_the_fixed_header_or_special_slots() {
rt::testing::check(|| {
let image: Vec<u8> = macho_fixture(0xAB, true);
let signed: SignedImage = match sign_adhoc(image, "com.example.tool") { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
let cd: u64 = 0x480 + CS_SUPERBLOB_HEADER_LEN;
let mut ident_zero: Vec<u8> = rt::clone_vec(&signed.image);
set_u32_be(&mut ident_zero, cd + CS_CD_IDENT_OFFSET_OFF, 0);
assert!(verify_refusal(&ident_zero) == Some(VerifyError::BadDirectory));
let mut ident_below: Vec<u8> = rt::clone_vec(&signed.image);
set_u32_be(&mut ident_below, cd + CS_CD_IDENT_OFFSET_OFF, 87);
assert!(verify_refusal(&ident_below) == Some(VerifyError::BadDirectory));
let mut special: Vec<u8> = rt::clone_vec(&signed.image);
set_u32_be(&mut special, cd + CS_CD_N_SPECIAL_SLOTS_OFF, 1);
assert!(verify_refusal(&special) == Some(VerifyError::BadDirectory));
let mut hash_inside: Vec<u8> = rt::clone_vec(&signed.image);
set_u32_be(&mut hash_inside, cd + CS_CD_HASH_OFFSET_OFF, 0);
assert!(verify_refusal(&hash_inside) == Some(VerifyError::BadDirectory));
let mut hash_below: Vec<u8> = rt::clone_vec(&signed.image);
set_u32_be(&mut hash_below, cd + CS_CD_HASH_OFFSET_OFF, 87);
assert!(verify_refusal(&hash_below) == Some(VerifyError::BadDirectory));
Ok(())
});
}

/// ELF align helpers saturate at u64.MAX instead of overflowing.
#[test]
fn elf64_align4_and_align8_saturate_near_u64_max() {
rt::testing::check(|| {
assert_eq!(align4(0xFFFF_FFFF_FFFF_FFFF), 0xFFFF_FFFF_FFFF_FFFF);
assert_eq!(align4(0xFFFF_FFFF_FFFF_FFFF - 1), 0xFFFF_FFFF_FFFF_FFFF);
assert_eq!(align4(0xFFFF_FFFF_FFFF_FFFF - 2), 0xFFFF_FFFF_FFFF_FFFF);
assert_eq!(align4(0xFFFF_FFFF_FFFF_FFFF - 3), 0xFFFF_FFFF_FFFF_FFFF - 3);
assert_eq!(align4(5), 8);
assert_eq!(align8(0xFFFF_FFFF_FFFF_FFFF), 0xFFFF_FFFF_FFFF_FFFF);
assert_eq!(align8(0xFFFF_FFFF_FFFF_FFFF - 3), 0xFFFF_FFFF_FFFF_FFFF);
assert_eq!(align8(0xFFFF_FFFF_FFFF_FFFF - 7), 0xFFFF_FFFF_FFFF_FFFF - 7);
assert_eq!(align8(9), 16);
Ok(())
});
}

/// Single-byte 0x98 (CWDE/CDQE), 0x99 (CDQ/CQO), 0x6C..0x6F (INS/OUTS), 0xD7 (XLAT), and
/// 67-prefixed moffs32 (0xA0..0xA3) must stay synchronized so a following VEX/AVX opcode is caught.
#[test]
fn x86_scanner_stays_synced_across_cwde_cdq_ins_outs_xlat_and_67_moffs32_before_vex() {
rt::testing::check(|| {
// cwde; vpxor xmm0, xmm0, xmm0
let cwde_vex: &[u8] = b"\x98\xc5\xf9\xef\xc0";
let s1: IsaScan = scan_x86_64(cwde_vex);
assert_eq!(s1.instructions, 2);
assert_eq!(s1.undecodable, 0);
assert_eq!(s1.hits.len() as u64, 1);
let h1: IsaHit = match s1.hits.get(0).copied().ok_or(NotFound {}) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
assert!(h1.at == 1 && matches!(h1.kind, IsaKind::Vex));
// cqo (48 99); insb (6c); insd (6d); outsb (6e); outsd (6f); xlatb (d7); vzeroupper (c5 f8 77)
let one_bytes_vex: &[u8] = b"\x48\x99\x6c\x6d\x6e\x6f\xd7\xc5\xf8\x77";
let s2: IsaScan = scan_x86_64(one_bytes_vex);
assert_eq!(s2.instructions, 7);
assert_eq!(s2.undecodable, 0);
assert_eq!(s2.hits.len() as u64, 1);
let h2: IsaHit = match s2.hits.get(0).copied().ok_or(NotFound {}) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
assert!(h2.at == 7 && matches!(h2.kind, IsaKind::Vex));
// 67 A0 <moffs32> (6 bytes total) followed immediately by vpxor xmm0, xmm0, xmm0
let moffs32_vex: &[u8] = b"\x67\xa0\x11\x22\x33\x44\xc5\xf9\xef\xc0";
let s3: IsaScan = scan_x86_64(moffs32_vex);
assert_eq!(s3.instructions, 2);
assert_eq!(s3.undecodable, 0);
assert_eq!(s3.hits.len() as u64, 1);
let h3: IsaHit = match s3.hits.get(0).copied().ok_or(NotFound {}) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
assert!(h3.at == 6 && matches!(h3.kind, IsaKind::Vex));
// Unprefixed A1 <moffs64> (9 bytes total) followed by vzeroupper
let moffs64_vex: &[u8] = b"\xa1\x11\x22\x33\x44\x55\x66\x77\x88\xc5\xf8\x77";
let s4: IsaScan = scan_x86_64(moffs64_vex);
assert_eq!(s4.instructions, 2);
assert_eq!(s4.undecodable, 0);
assert_eq!(s4.hits.len() as u64, 1);
let h4: IsaHit = match s4.hits.get(0).copied().ok_or(NotFound {}) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
assert!(h4.at == 9 && matches!(h4.kind, IsaKind::Vex));
Ok(())
});
}

/// Writes one 16-byte `nlist_64` entry into `s` at `at`.
pub(crate) fn put_nlist64(s: &mut Vec<u8>, at: u64, strx: u32, n_type: u8, n_sect: u8, n_value: u64) {
let _ = patch_u32_le(s, at + NLIST64_STRX_OFF, strx);
let _ = patch_u8(s, at + NLIST64_TYPE_OFF, n_type);
let _ = patch_u8(s, at + 5, n_sect);
let _ = patch_u64_le(s, at + 8, n_value);
}

/// Writes one `dylib_command` (24-byte header plus NUL-terminated `name`, padded to `size`).
pub(crate) fn put_dylib(s: &mut Vec<u8>, at: u64, cmd: u32, size: u32, name: &str) {
put_cmd(s, at, cmd, size);
let _ = patch_u32_le(s, at + 8, 24);
let _ = patch_u32_le(s, at + 12, 2);
let _ = patch_u32_le(s, at + 16, 0x0001_0000);
let _ = patch_u32_le(s, at + 20, 0x0001_0000);
patch_text(s, at + 24, name);
}

/// Minimal Mach-O 64 dylib with `n_id` `LC_ID_DYLIB` commands and one `LC_LOAD_DYLIB`.
pub(crate) fn dylib_id_fixture(n_id: u32, id_name: &str) -> Vec<u8> {
let cmd_size: u64 = 56;
let ncmds: u32 = n_id + 1;
let cmds: u64 = ncmds as u64 * cmd_size;
let mut s: Vec<u8> = Vec::with_capacity(0x200);
push_zeros(&mut s, 0x200);
let _ = patch_u32_le(&mut s, 0, MH_MAGIC_64);
let _ = patch_u32_le(&mut s, 4, CPU_TYPE_ARM64);
let _ = patch_u32_le(&mut s, MH_FILETYPE_OFF, MH_DYLIB);
let _ = patch_u32_le(&mut s, MH_NCMDS_OFF, ncmds);
let _ = patch_u32_le(&mut s, MH_SIZEOFCMDS_OFF, cmds as u32);
let mut at: u64 = MACH_HEADER_LEN;
let mut i: u32 = 0;
while i < n_id {
put_dylib(&mut s, at, LC_ID_DYLIB, cmd_size as u32, id_name);
at += cmd_size;
i += 1;
}
put_dylib(&mut s, at, LC_LOAD_DYLIB, cmd_size as u32, "/usr/lib/libSystem.B.dylib");
s
}

/// Minimal Mach-O 64 image with a single `LC_SYMTAB` holding mixed symbol-table entries.
pub(crate) fn symtab_fixture() -> Vec<u8> {
let symoff: u64 = 0x100;
let nsyms: u32 = 7;
let stroff: u64 = 0x180;
let strsize: u32 = 0x40;
let mut s: Vec<u8> = Vec::with_capacity(0x1C0);
push_zeros(&mut s, 0x1C0);
let _ = patch_u32_le(&mut s, 0, MH_MAGIC_64);
let _ = patch_u32_le(&mut s, 4, CPU_TYPE_ARM64);
let _ = patch_u32_le(&mut s, MH_FILETYPE_OFF, MH_DYLIB);
let _ = patch_u32_le(&mut s, MH_NCMDS_OFF, 1);
let _ = patch_u32_le(&mut s, MH_SIZEOFCMDS_OFF, 24);
put_cmd(&mut s, MACH_HEADER_LEN, LC_SYMTAB, 24);
let _ = patch_u32_le(&mut s, MACH_HEADER_LEN + 8, symoff as u32);
let _ = patch_u32_le(&mut s, MACH_HEADER_LEN + 12, nsyms);
let _ = patch_u32_le(&mut s, MACH_HEADER_LEN + 16, stroff as u32);
let _ = patch_u32_le(&mut s, MACH_HEADER_LEN + 20, strsize);
// String table begins with a leading NUL at offset 0.
patch_text(&mut s, stroff + 1, "_alpha");
patch_text(&mut s, stroff + 8, "_abs_sym");
patch_text(&mut s, stroff + 17, "_undef");
patch_text(&mut s, stroff + 24, "_local");
patch_text(&mut s, stroff + 31, "_hidden");
patch_text(&mut s, stroff + 39, "_stab");
patch_text(&mut s, stroff + 45, "_beta");
put_nlist64(&mut s, symoff + 0 * NLIST64_LEN, 1, 0x0F, 1, 0x1000);
put_nlist64(&mut s, symoff + 1 * NLIST64_LEN, 8, 0x03, 0, 0x42);
put_nlist64(&mut s, symoff + 2 * NLIST64_LEN, 17, 0x01, 0, 0);
put_nlist64(&mut s, symoff + 3 * NLIST64_LEN, 24, 0x0E, 1, 0x1010);
put_nlist64(&mut s, symoff + 4 * NLIST64_LEN, 31, 0x1E, 1, 0x1020);
put_nlist64(&mut s, symoff + 5 * NLIST64_LEN, 39, 0x65, 0, 0);
put_nlist64(&mut s, symoff + 6 * NLIST64_LEN, 45, 0x0F, 1, 0x1030);
s
}

/// Refreshes page 0's SHA-256 digest in a 1-page signed `macho_fixture` after editing its header.
pub(crate) fn refresh_fixture_page0(image: &mut Vec<u8>, dataoff: u64, slot_off: u64) {
let digest: [u8; 32] = rt::crypto::sha256(&image[..dataoff as usize]);
let mut i: u64 = 0;
while i < 32 {
set_u8(image, slot_off + i, digest[i as usize]);
i += 1;
}
}

/// Apple `ld` 8-byte-pads `LC_CODE_SIGNATURE.datasize` with trailing NUL bytes while keeping
/// `CS_SuperBlob.length` unpadded. Verify trailing NUL padding passes, non-NUL bytes and
/// out-of-range `sb_len` fail, and the CodeDirectory cannot reach past `sb_len`.
#[test]
fn codesign_accepts_trailing_nul_padding_and_rejects_non_nul_or_invalid_superblob_lengths() {
rt::testing::check(|| {
let ident: Str = Str::lit("libblood_rt_dev.dylib");
let base: Vec<u8> = macho_fixture(0x55, true);
let signed: SignedImage = match sign_adhoc(base, &ident) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
let dataoff: u64 = signed.signature.dataoff;
let sb_len: u64 = signed.signature.datasize;
let pad: u64 = 6;
let linkedit_cmd: u64 = 32 + 152;
let sig_cmd: u64 = 32 + 152 + 72 + 56 + 24 + 24 + 24 + 24 + 80;
let cd: u64 = dataoff + CS_SUPERBLOB_HEADER_LEN;
let slot: u64 = cd + CS_CD_HEADER_LEN + ident.len() as u64 + 1;
let mut padded: Vec<u8> = rt::clone_vec(&signed.image);
let mut k: u64 = 0;
while k < pad {
padded.push(0);
k += 1;
}
let datasize: u64 = sb_len + pad;
set_u32_le(&mut padded, sig_cmd + LINKEDIT_DATA_DATASIZE_OFF, datasize as u32);
let linkedit_size: u64 = dataoff + datasize - 0x400;
set_u64_le(&mut padded, linkedit_cmd + SEGMENT64_FILESIZE_OFF, linkedit_size);
refresh_fixture_page0(&mut padded, dataoff, slot);
let verified: VerifiedSignature = match verify_adhoc(&padded) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
assert_eq!(verified.dataoff, dataoff);
assert_eq!(verified.datasize, datasize);
assert_eq!(&*verified.identifier, &*ident);
// Non-NUL byte anywhere inside the trailing padding must fail with BadBlob.
let mut bad_first: Vec<u8> = rt::clone_vec(&padded);
set_u8(&mut bad_first, dataoff + sb_len, 0x01);
assert!(verify_refusal(&bad_first) == Some(VerifyError::BadBlob));
let mut bad_last: Vec<u8> = rt::clone_vec(&padded);
set_u8(&mut bad_last, dataoff + datasize - 1, 0xFF);
assert!(verify_refusal(&bad_last) == Some(VerifyError::BadBlob));
// `sb_len > datasize` and `sb_len < CS_SUPERBLOB_HEADER_LEN` must fail with BadBlob.
let mut too_long: Vec<u8> = rt::clone_vec(&padded);
set_u32_be(&mut too_long, dataoff + CS_SB_LENGTH_OFF, (datasize + 1) as u32);
assert!(verify_refusal(&too_long) == Some(VerifyError::BadBlob));
let mut unpadded_long: Vec<u8> = rt::clone_vec(&signed.image);
set_u32_be(&mut unpadded_long, dataoff + CS_SB_LENGTH_OFF, (sb_len + 1) as u32);
assert!(verify_refusal(&unpadded_long) == Some(VerifyError::BadBlob));
let mut too_short: Vec<u8> = rt::clone_vec(&padded);
set_u32_be(&mut too_short, dataoff + CS_SB_LENGTH_OFF, (CS_SUPERBLOB_HEADER_LEN - 1) as u32);
assert!(verify_refusal(&too_short) == Some(VerifyError::BadBlob));
let mut zero_len: Vec<u8> = rt::clone_vec(&padded);
set_u32_be(&mut zero_len, dataoff + CS_SB_LENGTH_OFF, 0);
assert!(verify_refusal(&zero_len) == Some(VerifyError::BadBlob));
// A CodeDirectory that claims bytes past `sb_len` into the NUL padding must fail as Truncated.
let mut cd_spill: Vec<u8> = rt::clone_vec(&padded);
let cd_len: u64 = sb_len - CS_SUPERBLOB_HEADER_LEN;
set_u32_be(&mut cd_spill, cd + CS_CD_LENGTH_OFF, (cd_len + 2) as u32);
assert!(verify_refusal(&cd_spill) == Some(VerifyError::Truncated));
// Truncating the image inside the declared trailing padding must fail as Truncated.
assert!(verify_refusal(&(&padded)[..padded.len() - 1]) == Some(VerifyError::Truncated));
Ok(())
});
}

/// `install_name` returns the sole `LC_ID_DYLIB` path, ignoring `LC_LOAD_DYLIB`, and returns
/// `.None` when `LC_ID_DYLIB` is missing or duplicated.
#[test]
fn macho64_install_name_requires_exactly_one_lc_id_dylib() {
rt::testing::check(|| {
let want: Str = Str::lit("@rpath/libblood_rt_dev.dylib");
let none_bytes: Vec<u8> = dylib_id_fixture(0, &want);
let none_file: Mach64File = macho_ok(&none_bytes)?;
assert!(matches!(install_name(&none_file), None));
assert_eq!(linked_dylibs(&none_file).len() as u64, 1);
let one_bytes: Vec<u8> = dylib_id_fixture(1, &want);
let one_file: Mach64File = macho_ok(&one_bytes)?;
assert!(install_name(&one_file) == Some(want.clone()));
assert_eq!(linked_dylibs(&one_file).len() as u64, 1);
let two_bytes: Vec<u8> = dylib_id_fixture(2, &want);
let two_file: Mach64File = macho_ok(&two_bytes)?;
assert!(matches!(install_name(&two_file), None));
Ok(())
});
}

/// `defined_external_symbols` keeps defined external entries in table order, skips undefined,
/// local, private-external and debug entries, respects `slice_offset`, and rejects missing or
/// out-of-bounds/unterminated tables.
#[test]
fn macho64_defined_external_symbols_filters_entries_and_rejects_malformed_tables() {
rt::testing::check(|| {
let base: Vec<u8> = symtab_fixture();
let file: Mach64File = macho_ok(&base)?;
let syms: Vec<Str> = match defined_external_symbols(&base, &file) { Some(v) => v, None => (return Err(TestError::Bad.into())) };
assert!(syms == vec![Str::lit("_alpha"), Str::lit("_abs_sym"), Str::lit("_beta")]);
// `N_PEXT | N_EXT | N_SECT` (0x1F) is also excluded as private-external.
let mut pext_ext: Vec<u8> = rt::clone_vec(&base);
set_u8(&mut pext_ext, 0x100 + NLIST64_TYPE_OFF, 0x1F);
let pext_file: Mach64File = macho_ok(&pext_ext)?;
assert!(defined_external_symbols(&pext_ext, &pext_file) == Some(vec![Str::lit("_abs_sym"), Str::lit("_beta")]));
// Non-zero slice offset (e.g. a FAT slice) reads relative to `slice_offset`.
let mut wrapped: Vec<u8> = Vec::with_capacity(0x20 + base.len());
push_zeros(&mut wrapped, 0x20);
wrapped.extend_from_slice(&base);
let wrapped_vec: Vec<u8> = wrapped;
let slice_file: Mach64File = match parse_macho64_at(&wrapped_vec, 0x20, base.len() as u64) { Some(v) => v, None => (return Err(TestError::Bad.into())) };
assert!(defined_external_symbols(&wrapped_vec, &slice_file) == Some(vec![Str::lit("_alpha"), Str::lit("_abs_sym"), Str::lit("_beta")]));
// Passing a buffer shorter than `file.slice_size` fails safely.
assert!(matches!(defined_external_symbols(&(&base)[..base.len() - 1], &file), None));
// Missing `LC_SYMTAB` answers `.None`.
let no_sym_bytes: Vec<u8> = dylib_id_fixture(1, "@rpath/x.dylib");
let no_sym_file: Mach64File = macho_ok(&no_sym_bytes)?;
assert!(matches!(defined_external_symbols(&no_sym_bytes, &no_sym_file), None));
// Empty `LC_SYMTAB` (`nsyms == 0`) with valid offsets answers `.Some([])`.
let mut empty: Vec<u8> = rt::clone_vec(&base);
set_u32_le(&mut empty, MACH_HEADER_LEN + 12, 0);
let empty_file: Mach64File = macho_ok(&empty)?;
assert!(defined_external_symbols(&empty, &empty_file) == Some(Vec::new()));
// `symoff` past end (even with `nsyms == 0`), `nsyms` overflow, and `stroff`/`strsize` OOB.
let mut bad_symoff: Vec<u8> = rt::clone_vec(&empty);
set_u32_le(&mut bad_symoff, MACH_HEADER_LEN + 8, (base.len() as u64 + 1) as u32);
assert!(matches!(defined_external_symbols(&bad_symoff, &macho_ok(&bad_symoff)?), None));
let mut huge_nsyms: Vec<u8> = rt::clone_vec(&base);
set_u32_le(&mut huge_nsyms, MACH_HEADER_LEN + 12, 0xFFFF_FFFF);
assert!(matches!(defined_external_symbols(&huge_nsyms, &macho_ok(&huge_nsyms)?), None));
let mut wrap_sym: Vec<u8> = rt::clone_vec(&base);
set_u32_le(&mut wrap_sym, MACH_HEADER_LEN + 8, 0xFFFF_FFF0);
assert!(matches!(defined_external_symbols(&wrap_sym, &macho_ok(&wrap_sym)?), None));
let mut trunc_sym: Vec<u8> = rt::clone_vec(&base);
set_u32_le(&mut trunc_sym, MACH_HEADER_LEN + 12, 13);
assert!(matches!(defined_external_symbols(&trunc_sym, &macho_ok(&trunc_sym)?), None));
let mut bad_stroff: Vec<u8> = rt::clone_vec(&base);
set_u32_le(&mut bad_stroff, MACH_HEADER_LEN + 16, (base.len() as u64 + 1) as u32);
assert!(matches!(defined_external_symbols(&bad_stroff, &macho_ok(&bad_stroff)?), None));
let mut huge_strsize: Vec<u8> = rt::clone_vec(&base);
set_u32_le(&mut huge_strsize, MACH_HEADER_LEN + 20, 0xFFFF_FFFF);
assert!(matches!(defined_external_symbols(&huge_strsize, &macho_ok(&huge_strsize)?), None));
let mut trunc_str: Vec<u8> = rt::clone_vec(&base);
set_u32_le(&mut trunc_str, MACH_HEADER_LEN + 20, 0x41);
assert!(matches!(defined_external_symbols(&trunc_str, &macho_ok(&trunc_str)?), None));
// `n_strx >= strsize` on a kept entry fails.
let mut eq_strx: Vec<u8> = rt::clone_vec(&base);
set_u32_le(&mut eq_strx, 0x100 + NLIST64_STRX_OFF, 0x40);
assert!(matches!(defined_external_symbols(&eq_strx, &macho_ok(&eq_strx)?), None));
let mut oob_strx: Vec<u8> = rt::clone_vec(&base);
set_u32_le(&mut oob_strx, 0x100 + NLIST64_STRX_OFF, 0x99);
assert!(matches!(defined_external_symbols(&oob_strx, &macho_ok(&oob_strx)?), None));
// Unterminated string inside the string table fails.
let mut unterminated: Vec<u8> = rt::clone_vec(&base);
set_u32_le(&mut unterminated, MACH_HEADER_LEN + 20, 7);
set_u32_le(&mut unterminated, MACH_HEADER_LEN + 12, 1);
assert!(matches!(defined_external_symbols(&unterminated, &macho_ok(&unterminated)?), None));
Ok(())
});
}

/// `defined_external_symbols` accepts only `N_ABS`, `N_INDR`, and `N_SECT` tags, excluding
/// `N_PBUD`, reserved tags (`0x04`, `0x06`, `0x08`), `N_UNDF` (including common symbols with
/// non-zero `n_value`), `N_PEXT`, and `N_STAB`.
#[test]
fn macho64_defined_external_symbols_keeps_only_n_abs_n_indr_n_sect() {
rt::testing::check(|| {
let symoff: u64 = 0x100;
let stroff: u64 = 0x200;
let mut s: Vec<u8> = Vec::with_capacity(0x300);
push_zeros(&mut s, 0x300);
let _ = patch_u32_le(&mut s, 0, MH_MAGIC_64);
let _ = patch_u32_le(&mut s, 4, CPU_TYPE_ARM64);
let _ = patch_u32_le(&mut s, MH_FILETYPE_OFF, MH_DYLIB);
let _ = patch_u32_le(&mut s, MH_NCMDS_OFF, 1);
let _ = patch_u32_le(&mut s, MH_SIZEOFCMDS_OFF, 24);
put_cmd(&mut s, MACH_HEADER_LEN, LC_SYMTAB, 24);
let _ = patch_u32_le(&mut s, MACH_HEADER_LEN + 8, symoff as u32);
let _ = patch_u32_le(&mut s, MACH_HEADER_LEN + 12, 10);
let _ = patch_u32_le(&mut s, MACH_HEADER_LEN + 16, stroff as u32);
let _ = patch_u32_le(&mut s, MACH_HEADER_LEN + 20, 0x100);
let names: [Str; 10] = [Str::lit("_abs"), Str::lit("_indr"), Str::lit("_sect"), Str::lit("_common"), Str::lit("_pbud"), Str::lit("_r04"), Str::lit("_r06"), Str::lit("_r08"), Str::lit("_pext"), Str::lit("_stab")];
let tags: [u8; 10] = [N_ABS | N_EXT, N_INDR | N_EXT, N_SECT | N_EXT, N_UNDF | N_EXT, N_PBUD | N_EXT, 0x04 | N_EXT, 0x06 | N_EXT, 0x08 | N_EXT, N_PEXT | N_SECT | N_EXT, 0x20 | N_SECT | N_EXT];
let vals: [u64; 10] = [1, 1, 0x1000, 16, 0, 0, 0, 0, 0x1000, 0];
let mut str_cur: u64 = 1;
let mut i: u64 = 0;
while i < 10 {
patch_text(&mut s, stroff + str_cur, &names[i as usize]);
put_nlist64(&mut s, symoff + i * NLIST64_LEN, str_cur as u32, tags[i as usize], 1, vals[i as usize]);
str_cur += names[i as usize].len() as u64 + 1;
i += 1;
}
let img: Vec<u8> = s;
let file: Mach64File = macho_ok(&img)?;
assert!(defined_external_symbols(&img, &file) == Some(vec![Str::lit("_abs"), Str::lit("_indr"), Str::lit("_sect")]));
Ok(())
});
}

pub(crate) fn export_trie_fixture(cmd: u32, cmd_size: u32, trie: &[u8], declared_size: u32) -> Vec<u8> {
let total: u64 = 0x100 + trie.len() as u64 + 0x20;
let mut s: Vec<u8> = Vec::with_capacity(total as usize);
push_zeros(&mut s, total);
let _ = patch_u32_le(&mut s, 0, MH_MAGIC_64);
let _ = patch_u32_le(&mut s, 4, CPU_TYPE_ARM64);
let _ = patch_u32_le(&mut s, MH_FILETYPE_OFF, MH_DYLIB);
let _ = patch_u32_le(&mut s, MH_NCMDS_OFF, 1);
let _ = patch_u32_le(&mut s, MH_SIZEOFCMDS_OFF, cmd_size);
put_cmd(&mut s, MACH_HEADER_LEN, cmd, cmd_size);
if cmd == LC_DYLD_EXPORTS_TRIE {
let _ = patch_u32_le(&mut s, MACH_HEADER_LEN + LINKEDIT_DATA_DATAOFF_OFF, 0x100);
let _ = patch_u32_le(&mut s, MACH_HEADER_LEN + LINKEDIT_DATA_DATASIZE_OFF, declared_size);
} else {
let _ = patch_u32_le(&mut s, MACH_HEADER_LEN + DYLD_INFO_EXPORT_OFF, 0x100);
let _ = patch_u32_le(&mut s, MACH_HEADER_LEN + DYLD_INFO_EXPORT_SIZE_OFF, declared_size);
}
let _ = patch_bytes(&mut s, 0x100, trie);
s
}

pub(crate) fn sample_export_trie() -> Vec<u8> {
let mut t: Vec<u8> = Vec::new();
t.push(0);
t.push(1);
t.extend_from_slice(b"_\0");
t.push(5);
t.push(0);
t.push(3);
t.extend_from_slice(b"a\0");
t.push(16);
t.extend_from_slice(b"b\0");
t.push(20);
t.extend_from_slice(b"c\0");
t.push(25);
t.push(2);
t.push(0x00);
t.push(0x40);
t.push(0);
t.push(3);
t.push(0x08);
t.push(0x01);
t.push(0x00);
t.push(0);
t.push(3);
t.push(0x10);
t.push(0x10);
t.push(0x20);
t.push(0);
push_zeros(&mut t, 6);
t
}

/// `dyld_exported_symbols` decodes `LC_DYLD_EXPORTS_TRIE`, `LC_DYLD_INFO`, and
/// `LC_DYLD_INFO_ONLY`, allows a coexisting zero-size export range, respects `slice_offset`, and
/// fails closed with `.None` on cyclic, truncated, or malformed tries.
#[test]
fn macho64_dyld_exported_symbols_walks_valid_tries_and_rejects_malformed_ones() {
rt::testing::check(|| {
let trie: Vec<u8> = sample_export_trie();
let want: Vec<Str> = vec![Str::lit("_a"), Str::lit("_b"), Str::lit("_c")];
let t_img: Vec<u8> = export_trie_fixture(LC_DYLD_EXPORTS_TRIE, 16, &trie, trie.len() as u64 as u32);
assert!(dyld_exported_symbols(&t_img, &macho_ok(&t_img)?) == Some(rt::clone_vec(&want)));
let i_img: Vec<u8> = export_trie_fixture(LC_DYLD_INFO, 48, &trie, trie.len() as u64 as u32);
assert!(dyld_exported_symbols(&i_img, &macho_ok(&i_img)?) == Some(rt::clone_vec(&want)));
let io_img: Vec<u8> = export_trie_fixture(LC_DYLD_INFO_ONLY, 48, &trie, trie.len() as u64 as u32);
assert!(dyld_exported_symbols(&io_img, &macho_ok(&io_img)?) == Some(rt::clone_vec(&want)));
let mut wrapped: Vec<u8> = Vec::new();
push_zeros(&mut wrapped, 0x20);
wrapped.extend_from_slice(&t_img);
let wv: Vec<u8> = wrapped;
let wf: Mach64File = match parse_macho64_at(&wv, 0x20, t_img.len() as u64) { Some(v) => v, None => (return Err(TestError::Bad.into())) };
assert!(dyld_exported_symbols(&wv, &wf) == Some(rt::clone_vec(&want)));
let plain: Vec<u8> = symtab_fixture();
assert!(dyld_exported_symbols(&plain, &macho_ok(&plain)?) == Some(Vec::new()));
let empty: Vec<u8> = export_trie_fixture(LC_DYLD_EXPORTS_TRIE, 16, b"", 0);
assert!(dyld_exported_symbols(&empty, &macho_ok(&empty)?) == Some(Vec::new()));
let mut oob_empty: Vec<u8> = rt::clone_vec(&empty);
set_u32_le(&mut oob_empty, MACH_HEADER_LEN + LINKEDIT_DATA_DATAOFF_OFF, (empty.len() as u64 + 1) as u32);
assert!(matches!(dyld_exported_symbols(&oob_empty, &macho_ok(&oob_empty)?), None));
let mut both_ok: Vec<u8> = Vec::with_capacity(0x180);
push_zeros(&mut both_ok, 0x180);
let _ = patch_u32_le(&mut both_ok, 0, MH_MAGIC_64);
let _ = patch_u32_le(&mut both_ok, 4, CPU_TYPE_ARM64);
let _ = patch_u32_le(&mut both_ok, MH_FILETYPE_OFF, MH_DYLIB);
let _ = patch_u32_le(&mut both_ok, MH_NCMDS_OFF, 2);
let _ = patch_u32_le(&mut both_ok, MH_SIZEOFCMDS_OFF, 64);
put_cmd(&mut both_ok, MACH_HEADER_LEN, LC_DYLD_INFO_ONLY, 48);
put_cmd(&mut both_ok, MACH_HEADER_LEN + 48, LC_DYLD_EXPORTS_TRIE, 16);
let _ = patch_u32_le(&mut both_ok, MACH_HEADER_LEN + 48 + LINKEDIT_DATA_DATAOFF_OFF, 0x100);
let _ = patch_u32_le(&mut both_ok, MACH_HEADER_LEN + 48 + LINKEDIT_DATA_DATASIZE_OFF, trie.len() as u64 as u32);
let _ = patch_bytes(&mut both_ok, 0x100, &trie);
let both_ok_v: Vec<u8> = both_ok;
assert!(dyld_exported_symbols(&both_ok_v, &macho_ok(&both_ok_v)?) == Some(want));
let mut both_bad: Vec<u8> = rt::clone_vec(&both_ok_v);
set_u32_le(&mut both_bad, MACH_HEADER_LEN + DYLD_INFO_EXPORT_OFF, 0x100);
set_u32_le(&mut both_bad, MACH_HEADER_LEN + DYLD_INFO_EXPORT_SIZE_OFF, trie.len() as u64 as u32);
assert!(matches!(parse_macho64(&both_bad), None));
let bad_tries: Vec<Vec<u8>> = vec![vec![0, 1, 97, 0, 0], vec![0, 1, 97, 0, 5, 0, 1, 98, 0, 0], vec![0], vec![0, 1, 97], vec![0, 1, 97, 0, 0x80], vec![0, 1, 97, 0, 99], vec![5, 0, 0], vec![1, 0, 0], vec![3, 0, 1, 2, 0]];
for bt in bad_tries.iter() {
let img: Vec<u8> = export_trie_fixture(LC_DYLD_EXPORTS_TRIE, 16, bt, bt.len() as u64 as u32);
assert!(matches!(dyld_exported_symbols(&img, &macho_ok(&img)?), None));
}
let mut deep: Vec<u8> = Vec::new();
let mut d: u64 = 0;
while d < 130 {
deep.push(0);
deep.push(1);
deep.push(97);
deep.push(0);
{ let v = deep.len() as u64 + (if deep.len() as u64 + 1 < 128 {
1
} else {
2
}); push_uleb128(&mut deep, v) };
d += 1;
}
deep.push(2);
deep.push(0);
deep.push(0x10);
deep.push(0);
let deep_v = deep;
let deep_img = export_trie_fixture(LC_DYLD_EXPORTS_TRIE, 16, &deep_v, deep_v.len() as u64 as u32);
let deep_syms = match dyld_exported_symbols(&deep_img, &macho_ok(&deep_img)?) { Some(v) => v, None => return Err(TestError::Bad.into()) };
assert_eq!(deep_syms.len() as u64, 1);
assert_eq!(deep_syms[0].len() as u64, 130);
Ok(())
});
}

/// `parse_macho64` rejects duplicate singleton load commands (`LC_SYMTAB`, `LC_CODE_SIGNATURE`,
/// `LC_DYLD_EXPORTS_TRIE`, `LC_DYLD_INFO`/`LC_DYLD_INFO_ONLY`), duplicate `__LINKEDIT` segments,
/// and undersized `LC_DYLD_EXPORTS_TRIE`/`LC_DYLD_INFO*` commands.
#[test]
fn macho64_parse_rejects_duplicate_singleton_commands_and_linkedit() {
rt::testing::check(|| {
let dup_pairs: Vec<(u32, u32, u32, u32)> = vec![(LC_SYMTAB, 24, LC_SYMTAB, 24), (LC_CODE_SIGNATURE, 16, LC_CODE_SIGNATURE, 16), (LC_DYLD_EXPORTS_TRIE, 16, LC_DYLD_EXPORTS_TRIE, 16), (LC_DYLD_INFO, 48, LC_DYLD_INFO, 48), (LC_DYLD_INFO_ONLY, 48, LC_DYLD_INFO_ONLY, 48), (LC_DYLD_INFO, 48, LC_DYLD_INFO_ONLY, 48)];
for &p in dup_pairs.iter() {
let mut s: Vec<u8> = Vec::with_capacity(0x100);
push_zeros(&mut s, 0x100);
let _ = patch_u32_le(&mut s, 0, MH_MAGIC_64);
let _ = patch_u32_le(&mut s, 4, CPU_TYPE_ARM64);
let _ = patch_u32_le(&mut s, MH_FILETYPE_OFF, MH_DYLIB);
let _ = patch_u32_le(&mut s, MH_NCMDS_OFF, 2);
let _ = patch_u32_le(&mut s, MH_SIZEOFCMDS_OFF, p.1 + p.3);
put_cmd(&mut s, MACH_HEADER_LEN, p.0, p.1);
put_cmd(&mut s, MACH_HEADER_LEN + p.1 as u64, p.2, p.3);
let img: Vec<u8> = s;
assert!(matches!(parse_macho64(&img), None));
}
let mut le: Vec<u8> = Vec::with_capacity(0x180);
push_zeros(&mut le, 0x180);
let _ = patch_u32_le(&mut le, 0, MH_MAGIC_64);
let _ = patch_u32_le(&mut le, 4, CPU_TYPE_ARM64);
let _ = patch_u32_le(&mut le, MH_FILETYPE_OFF, MH_DYLIB);
let _ = patch_u32_le(&mut le, MH_NCMDS_OFF, 2);
let _ = patch_u32_le(&mut le, MH_SIZEOFCMDS_OFF, 144);
put_segment(&mut le, MACH_HEADER_LEN, "__LINKEDIT", 0x4000, 0x4000, 0x100, 0x40, 0, 0);
put_segment(&mut le, MACH_HEADER_LEN + 72, "__LINKEDIT", 0x8000, 0x4000, 0x140, 0x40, 0, 0);
assert!(matches!(parse_macho64(&le), None));
let short_cases: Vec<(u32, u32)> = vec![(LC_DYLD_EXPORTS_TRIE, 12), (LC_DYLD_INFO, 44), (LC_DYLD_INFO_ONLY, 44)];
for &sc in short_cases.iter() {
let mut s: Vec<u8> = Vec::with_capacity(0x80);
push_zeros(&mut s, 0x80);
let _ = patch_u32_le(&mut s, 0, MH_MAGIC_64);
let _ = patch_u32_le(&mut s, 4, CPU_TYPE_ARM64);
let _ = patch_u32_le(&mut s, MH_FILETYPE_OFF, MH_DYLIB);
let _ = patch_u32_le(&mut s, MH_NCMDS_OFF, 1);
let _ = patch_u32_le(&mut s, MH_SIZEOFCMDS_OFF, sc.1);
put_cmd(&mut s, MACH_HEADER_LEN, sc.0, sc.1);
assert!(matches!(parse_macho64(&s), None));
}
Ok(())
});
}

pub(crate) fn custom_signed_macho(filetype: u32, dataoff: u64, version: u32, hdr_len: u64, page_shift: u8, pre_cd_pad: u64, post_cd_pad: u64, pre_ident_pad: u64, post_ident_pad: u64, post_hash_pad: u64, ident: &[u8], team_off: u32, pre_encrypt_off: u32, exec_flags: u64) -> Vec<u8> {
let page_bytes: u64 = 1u64 << page_shift as u64;
let n_code: u64 = (dataoff - 1) / page_bytes + 1;
let cd_off: u64 = CS_SUPERBLOB_HEADER_LEN + pre_cd_pad;
let ident_offset: u64 = hdr_len + pre_ident_pad;
let hash_offset: u64 = ident_offset + ident.len() as u64 + post_ident_pad;
let cd_len: u64 = hash_offset + n_code * CS_HASH_SIZE as u64 + post_hash_pad;
let sb_len: u64 = cd_off + cd_len + post_cd_pad;
let cmds: u64 = 72 + 72 + 16;
let linkedit_off: u64 = 0x200;
let mut img: Vec<u8> = Vec::with_capacity((dataoff + sb_len) as usize);
push_zeros(&mut img, dataoff + sb_len);
let _ = patch_u32_le(&mut img, 0, MH_MAGIC_64);
let _ = patch_u32_le(&mut img, 4, CPU_TYPE_ARM64);
let _ = patch_u32_le(&mut img, MH_FILETYPE_OFF, filetype);
let _ = patch_u32_le(&mut img, MH_NCMDS_OFF, 3);
let _ = patch_u32_le(&mut img, MH_SIZEOFCMDS_OFF, cmds as u32);
put_segment(&mut img, MACH_HEADER_LEN, "__TEXT", 0, 0x4000, 0, linkedit_off, 0, 0);
put_segment(&mut img, MACH_HEADER_LEN + 72, "__LINKEDIT", 0x4000, 0x4000, linkedit_off, dataoff + sb_len - linkedit_off, 0, 0);
let sig_cmd: u64 = MACH_HEADER_LEN + 144;
put_cmd(&mut img, sig_cmd, LC_CODE_SIGNATURE, 16);
let _ = patch_u32_le(&mut img, sig_cmd + LINKEDIT_DATA_DATAOFF_OFF, dataoff as u32);
let _ = patch_u32_le(&mut img, sig_cmd + LINKEDIT_DATA_DATASIZE_OFF, sb_len as u32);
let _ = patch_u32_be(&mut img, dataoff + CS_SB_MAGIC_OFF, CS_SUPERBLOB_MAGIC);
let _ = patch_u32_be(&mut img, dataoff + CS_SB_LENGTH_OFF, sb_len as u32);
let _ = patch_u32_be(&mut img, dataoff + CS_SB_COUNT_OFF, 1);
let _ = patch_u32_be(&mut img, dataoff + CS_SB_INDEX_TYPE_OFF, CS_SLOT_CODEDIRECTORY);
let _ = patch_u32_be(&mut img, dataoff + CS_SB_INDEX_OFFSET_OFF, cd_off as u32);
let cd: u64 = dataoff + cd_off;
let _ = patch_u32_be(&mut img, cd + CS_CD_MAGIC_OFF, CS_CODEDIRECTORY_MAGIC);
let _ = patch_u32_be(&mut img, cd + CS_CD_LENGTH_OFF, cd_len as u32);
let _ = patch_u32_be(&mut img, cd + CS_CD_VERSION_OFF, version);
let _ = patch_u32_be(&mut img, cd + CS_CD_FLAGS_OFF, CS_ADHOC);
let _ = patch_u32_be(&mut img, cd + CS_CD_HASH_OFFSET_OFF, hash_offset as u32);
let _ = patch_u32_be(&mut img, cd + CS_CD_IDENT_OFFSET_OFF, ident_offset as u32);
let _ = patch_u32_be(&mut img, cd + CS_CD_N_CODE_SLOTS_OFF, n_code as u32);
let _ = patch_u32_be(&mut img, cd + CS_CD_CODE_LIMIT_OFF, dataoff as u32);
let _ = patch_u8(&mut img, cd + CS_CD_HASH_SIZE_OFF, CS_HASH_SIZE);
let _ = patch_u8(&mut img, cd + CS_CD_HASH_TYPE_OFF, CS_HASHTYPE_SHA256);
let _ = patch_u8(&mut img, cd + CS_CD_PAGE_SIZE_OFF, page_shift);
let _ = patch_u32_be(&mut img, cd + CS_CD_TEAM_OFFSET_OFF, team_off);
let _ = patch_u64_be(&mut img, cd + CS_CD_EXEC_SEG_FLAGS_OFF, exec_flags);
if hdr_len >= CS_CD_HEADER_LEN_RUNTIME {
let _ = patch_u32_be(&mut img, cd + 88, 0x000F_0000);
let _ = patch_u32_be(&mut img, cd + CS_CD_PRE_ENCRYPT_OFFSET_OFF, pre_encrypt_off);
}
let _ = patch_bytes(&mut img, cd + ident_offset, ident);
let mut out: Vec<u8> = img;
let mut p: u64 = 0;
while p < n_code {
let start: u64 = p * page_bytes;
let stop: u64 = if start + page_bytes > dataoff {
dataoff
} else {
start + page_bytes
};
let digest: [u8; 32] = rt::crypto::sha256(&(&out)[start as usize..stop as usize]);
let slot: u64 = cd + hash_offset + p * CS_HASH_SIZE as u64;
let mut j: u64 = 0;
while j < 32 {
set_u8(&mut out, slot + j, digest[j as usize]);
j += 1;
}
p += 1;
}
out
}

/// `verify_adhoc` and `read_code_directory` enforce zero slack bytes across every gap, `cd_off`,
/// `teamOffset`, `ident_offset < hash_offset`, NUL-terminated identifier, `__LINKEDIT` placement,
/// `CS_EXECSEG_MAIN_BINARY == 0` on `MH_DYLIB`, and `verify_adhoc` accepts v0x20500 and 16 KiB
/// pages while `read_code_directory` stays 4 KiB v0x20400.
#[test]
fn codesign_enforces_slack_zeroing_directory_invariants_placement_and_v0x20500_16kib() {
rt::testing::check(|| {
let dataoff: u64 = 0x400;
let padded: Vec<u8> = custom_signed_macho(MH_DYLIB, dataoff, CS_CODEDIRECTORY_VERSION, CS_CD_HEADER_LEN, CS_PAGE_SHIFT, 4, 4, 4, 4, 4, b"id\0", 0, 0, 0);
let v: VerifiedSignature = match verify_adhoc(&padded) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
assert_eq!(&*v.identifier, "id");
let mut bad_pre_cd: Vec<u8> = rt::clone_vec(&padded);
set_u8(&mut bad_pre_cd, dataoff + CS_SUPERBLOB_HEADER_LEN, 1);
assert!(verify_refusal(&bad_pre_cd) == Some(VerifyError::BadBlob));
let mut bad_post_cd: Vec<u8> = rt::clone_vec(&padded);
set_u8(&mut bad_post_cd, padded.len() as u64 - 1, 1);
assert!(verify_refusal(&bad_post_cd) == Some(VerifyError::BadBlob));
let cd: u64 = dataoff + CS_SUPERBLOB_HEADER_LEN + 4;
let mut bad_pre_id: Vec<u8> = rt::clone_vec(&padded);
set_u8(&mut bad_pre_id, cd + CS_CD_HEADER_LEN, 1);
assert!(verify_refusal(&bad_pre_id) == Some(VerifyError::BadDirectory));
let mut bad_post_id: Vec<u8> = rt::clone_vec(&padded);
set_u8(&mut bad_post_id, cd + CS_CD_HEADER_LEN + 4 + 3, 1);
assert!(verify_refusal(&bad_post_id) == Some(VerifyError::BadDirectory));
let mut bad_post_hash: Vec<u8> = rt::clone_vec(&padded);
set_u8(&mut bad_post_hash, cd + CS_CD_HEADER_LEN + 4 + 3 + 4 + 32, 1);
assert!(verify_refusal(&bad_post_hash) == Some(VerifyError::BadDirectory));
let mut overlap: Vec<u8> = rt::clone_vec(&padded);
set_u32_be(&mut overlap, dataoff + CS_SB_INDEX_OFFSET_OFF, 12);
assert!(verify_refusal(&overlap) == Some(VerifyError::BadBlob));
let with_team: Vec<u8> = custom_signed_macho(MH_DYLIB, dataoff, CS_CODEDIRECTORY_VERSION, CS_CD_HEADER_LEN, CS_PAGE_SHIFT, 0, 0, 0, 0, 0, b"id\0", 88, 0, 0);
assert!(verify_refusal(&with_team) == Some(VerifyError::BadDirectory));
let no_nul: Vec<u8> = custom_signed_macho(MH_DYLIB, dataoff, CS_CODEDIRECTORY_VERSION, CS_CD_HEADER_LEN, CS_PAGE_SHIFT, 0, 0, 0, 0, 0, b"idx", 0, 0, 0);
assert!(verify_refusal(&no_nul) == Some(VerifyError::BadDirectory));
let mut id_at_hash: Vec<u8> = custom_signed_macho(MH_DYLIB, dataoff, CS_CODEDIRECTORY_VERSION, CS_CD_HEADER_LEN, CS_PAGE_SHIFT, 0, 0, 0, 0, 0, b"id\0", 0, 0, 0);
set_u32_be(&mut id_at_hash, dataoff + CS_SUPERBLOB_HEADER_LEN + CS_CD_IDENT_OFFSET_OFF, (CS_CD_HEADER_LEN + 3) as u32);
assert!(verify_refusal(&id_at_hash) == Some(VerifyError::BadDirectory));
let dylib_main: Vec<u8> = custom_signed_macho(MH_DYLIB, dataoff, CS_CODEDIRECTORY_VERSION, CS_CD_HEADER_LEN, CS_PAGE_SHIFT, 0, 0, 0, 0, 0, b"id\0", 0, 0, CS_EXECSEG_MAIN_BINARY);
assert!(verify_refusal(&dylib_main) == Some(VerifyError::BadDirectory));
let unaligned: Vec<u8> = custom_signed_macho(MH_DYLIB, 0x404, CS_CODEDIRECTORY_VERSION, CS_CD_HEADER_LEN, CS_PAGE_SHIFT, 0, 0, 0, 0, 0, b"id\0", 0, 0, 0);
assert!(verify_refusal(&unaligned) == Some(VerifyError::BadCodeLimit));
let mut in_cmds: Vec<u8> = custom_signed_macho(MH_DYLIB, dataoff, CS_CODEDIRECTORY_VERSION, CS_CD_HEADER_LEN, CS_PAGE_SHIFT, 0, 0, 0, 0, 0, b"id\0", 0, 0, 0);
set_u64_le(&mut in_cmds, MACH_HEADER_LEN + 72 + SEGMENT64_FILEOFF_OFF, 0);
set_u64_le(&mut in_cmds, MACH_HEADER_LEN + 72 + SEGMENT64_FILESIZE_OFF, 0x180);
set_u32_le(&mut in_cmds, MACH_HEADER_LEN + 144 + LINKEDIT_DATA_DATAOFF_OFF, 0x80);
set_u32_le(&mut in_cmds, MACH_HEADER_LEN + 144 + LINKEDIT_DATA_DATASIZE_OFF, 0x100);
assert!(verify_refusal(&in_cmds) == Some(VerifyError::BadCodeLimit));
let mut before_le: Vec<u8> = custom_signed_macho(MH_DYLIB, dataoff, CS_CODEDIRECTORY_VERSION, CS_CD_HEADER_LEN, CS_PAGE_SHIFT, 0, 0, 0, 0, 0, b"id\0", 0, 0, 0);
set_u64_le(&mut before_le, MACH_HEADER_LEN + 72 + SEGMENT64_FILEOFF_OFF, 0x410);
{ let at = MACH_HEADER_LEN + 72 + SEGMENT64_FILESIZE_OFF; let x = before_le.len() as u64 - 0x410; set_u64_le(&mut before_le, at, x) };
assert!(verify_refusal(&before_le) == Some(VerifyError::BadCodeLimit));
let mut short_le: Vec<u8> = custom_signed_macho(MH_DYLIB, dataoff, CS_CODEDIRECTORY_VERSION, CS_CD_HEADER_LEN, CS_PAGE_SHIFT, 0, 0, 0, 0, 0, b"id\0", 0, 0, 0);
{ let at = MACH_HEADER_LEN + 72 + SEGMENT64_FILESIZE_OFF; let x = short_le.len() as u64 - 0x200 + 8; set_u64_le(&mut short_le, at, x) };
assert!(verify_refusal(&short_le) == Some(VerifyError::BadCodeLimit));
let v5_16k: Vec<u8> = custom_signed_macho(MH_DYLIB, 0x2000, CS_CD_VERSION_RUNTIME, CS_CD_HEADER_LEN_RUNTIME, CS_PAGE_SHIFT_16K, 0, 0, 0, 0, 0, b"id\0", 0, 0, 0);
let vv: VerifiedSignature = match verify_adhoc(&v5_16k) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
assert!(vv.pages == 1 && vv.identifier == "id");
let v5_file: Mach64File = macho_ok(&v5_16k)?;
let v5_parts: SignatureParts = match signature_parts(&v5_file) { Some(v) => v, None => (return Err(TestError::Bad.into())) };
assert!(matches!(read_dir_refusal(&v5_16k, v5_parts), Some(_)));
let v5_pre: Vec<u8> = custom_signed_macho(MH_DYLIB, dataoff, CS_CD_VERSION_RUNTIME, CS_CD_HEADER_LEN_RUNTIME, CS_PAGE_SHIFT, 0, 0, 0, 0, 0, b"id\0", 0, 96, 0);
assert!(verify_refusal(&v5_pre) == Some(VerifyError::BadDirectory));
let mut v5_short: Vec<u8> = custom_signed_macho(MH_DYLIB, dataoff, CS_CD_VERSION_RUNTIME, CS_CD_HEADER_LEN, CS_PAGE_SHIFT, 0, 0, 0, 0, 0, b"id\0", 0, 0, 0);
set_u32_be(&mut v5_short, dataoff + CS_SUPERBLOB_HEADER_LEN + CS_CD_LENGTH_OFF, 92);
set_u32_be(&mut v5_short, dataoff + CS_SB_LENGTH_OFF, (CS_SUPERBLOB_HEADER_LEN + 92) as u32);
set_u32_le(&mut v5_short, MACH_HEADER_LEN + 144 + LINKEDIT_DATA_DATASIZE_OFF, (CS_SUPERBLOB_HEADER_LEN + 92) as u32);
set_u64_le(&mut v5_short, MACH_HEADER_LEN + 72 + SEGMENT64_FILESIZE_OFF, dataoff + CS_SUPERBLOB_HEADER_LEN + 92 - 0x200);
assert!(verify_refusal(&v5_short) == Some(VerifyError::Truncated));
Ok(())
});
}

pub(crate) fn broom_export_trie(prefix_len: u64, branches: u64, leaves_per_branch: u64) -> Vec<u8> {
// 2-level strict tree: root (0) -> long prefix edge -> hub -> branches (1-byte edge) -> leaves (1-byte edge, terminal).
let h_est: u64 = 3 + prefix_len + 1;
let mut hub: u64 = 3 + prefix_len + uleb_len(h_est);
if hub != 3 + prefix_len + uleb_len(hub) {
hub = 3 + prefix_len + uleb_len(hub);
}
let mut t: Vec<u8> = Vec::new();
t.push(0);
t.push(1);
let mut p: u64 = 0;
while p < prefix_len {
t.push(97);
p += 1;
}
t.push(0);
push_uleb128(&mut t, hub);
// Pad with zeros if hub_off shifted (should already match exact offset).
while (t.len() as u64) < hub {
t.push(0);
}
// Hub has `branches` children, each edge is 1 byte + NUL + 3-byte padded ULEB128 offset (fixed width).
let leaf_node_len: u64 = 4;
let branch_hdr_len: u64 = 2 + leaves_per_branch * 5;
let branches_start: u64 = hub + 2 + branches * 5;
let leaves_start: u64 = branches_start + branches * branch_hdr_len;
t.push(0);
t.push(branches as u8);
let mut b: u64 = 0;
while b < branches {
t.push((65 + b) as u8);
t.push(0);
push_uleb128_3(&mut t, branches_start + b * branch_hdr_len);
b += 1;
}
let mut b2: u64 = 0;
while b2 < branches {
t.push(0);
t.push(leaves_per_branch as u8);
let mut l: u64 = 0;
while l < leaves_per_branch {
t.push((1 + l) as u8);
t.push(0);
push_uleb128_3(&mut t, leaves_start + (b2 * leaves_per_branch + l) * leaf_node_len);
l += 1;
}
b2 += 1;
}
let total_leaves: u64 = branches * leaves_per_branch;
let mut li: u64 = 0;
while li < total_leaves {
t.push(2);
t.push(0x00);
t.push(0x10);
t.push(0);
li += 1;
}
t
}

pub(crate) fn uleb_len(v: u64) -> u64 {
let mut x: u64 = v;
let mut n: u64 = 1;
while x >= 128 {
x >>= 7;
n += 1;
}
n
}

pub(crate) fn push_uleb128_3(s: &mut Vec<u8>, v: u64) {
s.push(((v & 0x7F) | 0x80) as u8);
s.push((((v >> 7) & 0x7F) | 0x80) as u8);
s.push(((v >> 14) & 0x7F) as u8);
}

pub(crate) fn export_pair_fixture(cmd1: u32, off1: u32, sz1: u32, cmd2: u32, off2: u32, sz2: u32, trie: &[u8]) -> Vec<u8> {
let len1: u32 = if cmd1 == LC_DYLD_EXPORTS_TRIE {
16
} else {
48
};
let len2: u32 = if cmd2 == LC_DYLD_EXPORTS_TRIE {
16
} else {
48
};
let mut s: Vec<u8> = Vec::with_capacity(0x180);
push_zeros(&mut s, 0x180);
let _ = patch_u32_le(&mut s, 0, MH_MAGIC_64);
let _ = patch_u32_le(&mut s, 4, CPU_TYPE_ARM64);
let _ = patch_u32_le(&mut s, MH_FILETYPE_OFF, MH_DYLIB);
let _ = patch_u32_le(&mut s, MH_NCMDS_OFF, 2);
let _ = patch_u32_le(&mut s, MH_SIZEOFCMDS_OFF, len1 + len2);
let at1: u64 = MACH_HEADER_LEN;
let at2: u64 = MACH_HEADER_LEN + len1 as u64;
put_cmd(&mut s, at1, cmd1, len1);
put_cmd(&mut s, at2, cmd2, len2);
let o1: u64 = if cmd1 == LC_DYLD_EXPORTS_TRIE {
LINKEDIT_DATA_DATAOFF_OFF
} else {
DYLD_INFO_EXPORT_OFF
};
let s1: u64 = if cmd1 == LC_DYLD_EXPORTS_TRIE {
LINKEDIT_DATA_DATASIZE_OFF
} else {
DYLD_INFO_EXPORT_SIZE_OFF
};
let o2: u64 = if cmd2 == LC_DYLD_EXPORTS_TRIE {
LINKEDIT_DATA_DATAOFF_OFF
} else {
DYLD_INFO_EXPORT_OFF
};
let s2: u64 = if cmd2 == LC_DYLD_EXPORTS_TRIE {
LINKEDIT_DATA_DATASIZE_OFF
} else {
DYLD_INFO_EXPORT_SIZE_OFF
};
let _ = patch_u32_le(&mut s, at1 + o1, off1);
let _ = patch_u32_le(&mut s, at1 + s1, sz1);
let _ = patch_u32_le(&mut s, at2 + o2, off2);
let _ = patch_u32_le(&mut s, at2 + s2, sz2);
let _ = patch_bytes(&mut s, 0x100, trie);
s
}

pub(crate) fn sub_cmd_fixture(cmd: u32, cmdsize: u32, name_off: u32, payload: &[u8]) -> Vec<u8> {
let mut s: Vec<u8> = Vec::with_capacity(0x100);
push_zeros(&mut s, 0x100);
let _ = patch_u32_le(&mut s, 0, MH_MAGIC_64);
let _ = patch_u32_le(&mut s, 4, CPU_TYPE_ARM64);
let _ = patch_u32_le(&mut s, MH_FILETYPE_OFF, MH_DYLIB);
let _ = patch_u32_le(&mut s, MH_NCMDS_OFF, 1);
let _ = patch_u32_le(&mut s, MH_SIZEOFCMDS_OFF, cmdsize);
put_cmd(&mut s, MACH_HEADER_LEN, cmd, cmdsize);
if cmdsize >= 12 {
let _ = patch_u32_le(&mut s, MACH_HEADER_LEN + 8, name_off);
}
if !payload.is_empty() && (name_off as u64 + payload.len() as u64) <= cmdsize as u64 {
let _ = patch_bytes(&mut s, MACH_HEADER_LEN + name_off as u64, payload);
}
s
}

/// `dyld_exported_symbols` rejects shared DAG nodes (preventing exponential re-walks), enforces
/// the cumulative output-byte cap on strict trees, validates terminal flags, uses the range
/// stored during `parse_macho64_at`, and rejects zero-size `LC_DYLD_EXPORTS_TRIE` coexistence.
#[test]
fn macho64_export_trie_rejects_dags_output_amplification_bad_flags_and_zero_size_coexistence() {
rt::testing::check(|| {
// 1. Minimal diamond DAG: two edges from root point to the same terminal node at offset 8.
let diamond: [u8; 12] = [0, 2, 97, 0, 8, 98, 0, 8, 2, 0, 0x10, 0];
let d_img: Vec<u8> = export_trie_fixture(LC_DYLD_EXPORTS_TRIE, 16, &diamond, 12);
assert!(matches!(dyld_exported_symbols(&d_img, &macho_ok(&d_img)?), None));
// 2. 20-level diamond DAG (would revisit 2^20 paths without global visited tracking).
let mut dag2: Vec<u8> = Vec::new();
let mut lv: u64 = 0;
while lv < 20 {
let base: u64 = lv * 10;
let next: u64 = base + 10;
dag2.push(0);
dag2.push(2);
dag2.push(97);
dag2.push(0);
dag2.push(((next & 0x7F) | 0x80) as u8);
dag2.push(((next >> 7) & 0x7F) as u8);
dag2.push(98);
dag2.push(0);
dag2.push(((next & 0x7F) | 0x80) as u8);
dag2.push(((next >> 7) & 0x7F) as u8);
lv += 1;
}
dag2.push(2);
dag2.push(0);
dag2.push(0x10);
dag2.push(0);
let dag_v: Vec<u8> = dag2;
let dag_img: Vec<u8> = export_trie_fixture(LC_DYLD_EXPORTS_TRIE, 16, &dag_v, dag_v.len() as u64 as u32);
assert!(matches!(dyld_exported_symbols(&dag_img, &macho_ok(&dag_img)?), None));
// 3. Cumulative output-byte cap (4 MiB): 5 * 204 = 1020 leaves * 4098 B = 4,179,960 B passes;
//    5 * 205 = 1025 leaves * 4098 B = 4,200,450 B fails closed.
let ok_broom: Vec<u8> = broom_export_trie(4096, 5, 204);
let ok_b_img: Vec<u8> = export_trie_fixture(LC_DYLD_EXPORTS_TRIE, 16, &ok_broom, ok_broom.len() as u64 as u32);
let ok_syms: Vec<Str> = match dyld_exported_symbols(&ok_b_img, &macho_ok(&ok_b_img)?) { Some(v) => v, None => (return Err(TestError::Bad.into())) };
assert_eq!(ok_syms.len() as u64, 1020);
let big_broom: Vec<u8> = broom_export_trie(4096, 5, 205);
let big_b_img: Vec<u8> = export_trie_fixture(LC_DYLD_EXPORTS_TRIE, 16, &big_broom, big_broom.len() as u64 as u32);
assert!(matches!(dyld_exported_symbols(&big_b_img, &macho_ok(&big_b_img)?), None));
// 4. Single-walk export_trie storage: range lives on Mach64File and is not re-read from header.
let sample: Vec<u8> = sample_export_trie();
let slen: u32 = sample.len() as u64 as u32;
let s_img: Vec<u8> = export_trie_fixture(LC_DYLD_EXPORTS_TRIE, 16, &sample, slen);
let s_file: Mach64File = macho_ok(&s_img)?;
assert!(s_file.export_trie == Some((0x100, slen)));
let mut mutated: Vec<u8> = rt::clone_vec(&s_img);
set_u32_le(&mut mutated, MACH_HEADER_LEN + LC_CMD_OFF, 0);
set_u32_le(&mut mutated, MACH_HEADER_LEN + LINKEDIT_DATA_DATASIZE_OFF, 0);
assert!(dyld_exported_symbols(&mutated, &s_file) == Some(vec![Str::lit("_a"), Str::lit("_b"), Str::lit("_c")]));
// 5. Zero-size LC_DYLD_EXPORTS_TRIE coexistence is rejected in both orders (whether LC_DYLD_INFO*
//    is zero or non-zero); non-zero LC_DYLD_EXPORTS_TRIE + zero-size in-bounds LC_DYLD_INFO* works.
let rev_ok: Vec<u8> = export_pair_fixture(LC_DYLD_EXPORTS_TRIE, 0x100, slen, LC_DYLD_INFO_ONLY, 0, 0, &sample);
assert!(dyld_exported_symbols(&rev_ok, &macho_ok(&rev_ok)?) == Some(vec![Str::lit("_a"), Str::lit("_b"), Str::lit("_c")]));
let oob_co: Vec<u8> = export_pair_fixture(LC_DYLD_INFO_ONLY, 0xFFFF, 0, LC_DYLD_EXPORTS_TRIE, 0x100, slen, &sample);
assert!(matches!(parse_macho64(&oob_co), None));
let bad_pairs: Vec<(u32, u32, u32, u32, u32, u32)> = vec![(LC_DYLD_INFO_ONLY, 0x100, slen, LC_DYLD_EXPORTS_TRIE, 0, 0), (LC_DYLD_EXPORTS_TRIE, 0, 0, LC_DYLD_INFO_ONLY, 0x100, slen), (LC_DYLD_INFO, 0x100, slen, LC_DYLD_EXPORTS_TRIE, 0, 0), (LC_DYLD_EXPORTS_TRIE, 0, 0, LC_DYLD_INFO, 0x100, slen), (LC_DYLD_INFO_ONLY, 0, 0, LC_DYLD_EXPORTS_TRIE, 0, 0), (LC_DYLD_EXPORTS_TRIE, 0, 0, LC_DYLD_INFO_ONLY, 0, 0)];
for &bp in bad_pairs.iter() {
let img: Vec<u8> = export_pair_fixture(bp.0, bp.1, bp.2, bp.3, bp.4, bp.5, &sample);
assert!(matches!(parse_macho64(&img), None));
}
let mut info_oob_empty: Vec<u8> = export_trie_fixture(LC_DYLD_INFO_ONLY, 48, b"", 0);
{ let at = MACH_HEADER_LEN + DYLD_INFO_EXPORT_OFF; let x = (info_oob_empty.len() as u64 + 1) as u32; set_u32_le(&mut info_oob_empty, at, x) };
assert!(matches!(dyld_exported_symbols(&info_oob_empty, &macho_ok(&info_oob_empty)?), None));
// 6. Terminal flag validation: unknown bits, reserved kind 0x03, bad STATIC_RESOLVER payloads,
//    and REEXPORT with STUB_AND_RESOLVER or STATIC_RESOLVER fail.
let bad_flag_tries: Vec<Vec<u8>> = vec![vec![0, 1, 97, 0, 5, 2, 0x40, 0x10, 0], vec![0, 1, 97, 0, 5, 3, 0x40, 0x10, 0x20, 0], vec![0, 1, 97, 0, 5, 3, 0x80, 0x01, 0x10, 0], vec![0, 1, 97, 0, 5, 2, 0x03, 0x10, 0], vec![0, 1, 97, 0, 5, 2, 0x07, 0x10, 0], vec![0, 1, 97, 0, 5, 3, 0x18, 0x01, 0x00, 0], vec![0, 1, 97, 0, 5, 3, 0x18, 0x10, 0x20, 0], vec![0, 1, 97, 0, 5, 3, 0x1C, 0x01, 0x00, 0], vec![0, 1, 97, 0, 5, 1, 0x20, 0], vec![0, 1, 97, 0, 5, 2, 0x20, 0x80, 0], vec![0, 1, 97, 0, 5, 3, 0x20, 0x10, 0x20, 0], vec![0, 1, 97, 0, 5, 2, 0x30, 0x10, 0], vec![0, 1, 97, 0, 5, 3, 0x28, 0x01, 0x00, 0], vec![0, 1, 97, 0, 5, 2, 0x28, 0x10, 0]];
for bf in bad_flag_tries.iter() {
let img: Vec<u8> = export_trie_fixture(LC_DYLD_EXPORTS_TRIE, 16, bf, bf.len() as u64 as u32);
assert!(matches!(dyld_exported_symbols(&img, &macho_ok(&img)?), None));
}
let good_flag_tries: Vec<Vec<u8>> = vec![vec![0, 1, 97, 0, 5, 2, 0x01, 0x10, 0], vec![0, 1, 97, 0, 5, 2, 0x02, 0x10, 0], vec![0, 1, 97, 0, 5, 2, 0x04, 0x10, 0], vec![0, 1, 97, 0, 5, 2, 0x05, 0x10, 0], vec![0, 1, 97, 0, 5, 3, 0x0C, 0x01, 0x00, 0], vec![0, 1, 97, 0, 5, 3, 0x14, 0x10, 0x20, 0], vec![0, 1, 97, 0, 5, 2, 0x20, 0x10, 0], vec![0, 1, 97, 0, 5, 3, 0x30, 0x10, 0x20, 0]];
for gf in good_flag_tries.iter() {
let img: Vec<u8> = export_trie_fixture(LC_DYLD_EXPORTS_TRIE, 16, gf, gf.len() as u64 as u32);
assert!(dyld_exported_symbols(&img, &macho_ok(&img)?) == Some(vec![Str::lit("a")]));
}
Ok(())
});
}

/// `defined_external_symbols` treats `n_strx == 0` as `""` regardless of `strtab[0]` or empty
/// string tables, and `parse_macho64` validates `LC_SUB_UMBRELLA`/`LC_SUB_LIBRARY` `lc_str` bounds.
#[test]
fn macho64_handles_n_strx_zero_and_validates_lc_sub_library_and_lc_sub_umbrella() {
rt::testing::check(|| {
let base: Vec<u8> = symtab_fixture();
let mut zero_nul: Vec<u8> = rt::clone_vec(&base);
set_u32_le(&mut zero_nul, 0x100 + NLIST64_STRX_OFF, 0);
assert!(defined_external_symbols(&zero_nul, &macho_ok(&zero_nul)?) == Some(vec![Str::new(), Str::lit("_abs_sym"), Str::lit("_beta")]));
// Non-NUL byte at `strtab[0]` must not be read when `n_strx == 0`.
let mut zero_nonnul: Vec<u8> = rt::clone_vec(&zero_nul);
set_u8(&mut zero_nonnul, 0x180, 0x58);
assert!(defined_external_symbols(&zero_nonnul, &macho_ok(&zero_nonnul)?) == Some(vec![Str::new(), Str::lit("_abs_sym"), Str::lit("_beta")]));
// Empty string table with a single kept `n_strx == 0` entry yields `[""]`.
let mut zero_empty_str: Vec<u8> = rt::clone_vec(&zero_nul);
set_u32_le(&mut zero_empty_str, MACH_HEADER_LEN + 12, 1);
set_u32_le(&mut zero_empty_str, MACH_HEADER_LEN + 20, 0);
assert!(defined_external_symbols(&zero_empty_str, &macho_ok(&zero_empty_str)?) == Some(vec![Str::new()]));
// `n_strx == 0` on a skipped `N_STAB` or local symbol remains ignored.
let mut zero_stab: Vec<u8> = rt::clone_vec(&base);
set_u32_le(&mut zero_stab, 0x100 + 3 * NLIST64_LEN + NLIST64_STRX_OFF, 0);
set_u32_le(&mut zero_stab, 0x100 + 5 * NLIST64_LEN + NLIST64_STRX_OFF, 0);
assert!(defined_external_symbols(&zero_stab, &macho_ok(&zero_stab)?) == Some(vec![Str::lit("_alpha"), Str::lit("_abs_sym"), Str::lit("_beta")]));
// Valid LC_SUB_UMBRELLA and LC_SUB_LIBRARY parse cleanly and do not pollute `linked_dylibs`.
let cmds: [u32; 2] = [LC_SUB_UMBRELLA, LC_SUB_LIBRARY];
let mut ci: u64 = 0;
while ci < 2 {
let cmd: u32 = cmds[ci as usize];
let ok: Vec<u8> = sub_cmd_fixture(cmd, 24, 12, b"libobjc\0");
let f: Mach64File = macho_ok(&ok)?;
assert_eq!(linked_dylibs(&f).len() as u64, 0);
let s_short: Vec<u8> = sub_cmd_fixture(cmd, 8, 0, b"");
assert!(matches!(parse_macho64(&s_short), None));
let s_hdr_only: Vec<u8> = sub_cmd_fixture(cmd, 12, 12, b"");
assert!(matches!(parse_macho64(&s_hdr_only), None));
let s_below: Vec<u8> = sub_cmd_fixture(cmd, 16, 8, b"");
assert!(matches!(parse_macho64(&s_below), None));
let s_at_end: Vec<u8> = sub_cmd_fixture(cmd, 16, 16, b"");
assert!(matches!(parse_macho64(&s_at_end), None));
let s_huge: Vec<u8> = sub_cmd_fixture(cmd, 16, 0xFFFF_FFFF, b"");
assert!(matches!(parse_macho64(&s_huge), None));
let s_unterm: Vec<u8> = sub_cmd_fixture(cmd, 16, 12, b"abcd");
assert!(matches!(parse_macho64(&s_unterm), None));
ci += 1;
}
Ok(())
});
}

/// `decode_code_directory` rejects non-zero reserved `spare2` and `spare3` fields on both v0x20400
/// (`verify_adhoc` and `read_code_directory`) and v0x20500 CodeDirectories.
#[test]
fn codesign_rejects_non_zero_spare2_and_spare3_fields() {
rt::testing::check(|| {
let dataoff: u64 = 0x400;
let cd: u64 = dataoff + CS_SUPERBLOB_HEADER_LEN;
let v4: Vec<u8> = custom_signed_macho(MH_DYLIB, dataoff, CS_CODEDIRECTORY_VERSION, CS_CD_HEADER_LEN, CS_PAGE_SHIFT, 0, 0, 0, 0, 0, b"id\0", 0, 0, 0);
let v4_parts: SignatureParts = match signature_parts(&macho_ok(&v4)?) { Some(v) => v, None => (return Err(TestError::Bad.into())) };
let mut s2: Vec<u8> = rt::clone_vec(&v4);
set_u32_be(&mut s2, cd + CS_CD_SPARE2_OFF, 1);
assert!(verify_refusal(&s2) == Some(VerifyError::BadDirectory));
assert!(read_dir_refusal(&s2, v4_parts) == Some(CodeDirectoryError::BadDirectory));
let mut s3: Vec<u8> = rt::clone_vec(&v4);
set_u32_be(&mut s3, cd + CS_CD_SPARE3_OFF, 1);
assert!(verify_refusal(&s3) == Some(VerifyError::BadDirectory));
assert!(read_dir_refusal(&s3, v4_parts) == Some(CodeDirectoryError::BadDirectory));
let v5: Vec<u8> = custom_signed_macho(MH_DYLIB, dataoff, CS_CD_VERSION_RUNTIME, CS_CD_HEADER_LEN_RUNTIME, CS_PAGE_SHIFT, 0, 0, 0, 0, 0, b"id\0", 0, 0, 0);
let mut v5_s2: Vec<u8> = rt::clone_vec(&v5);
set_u32_be(&mut v5_s2, cd + CS_CD_SPARE2_OFF, 0xDEAD_BEEF);
assert!(verify_refusal(&v5_s2) == Some(VerifyError::BadDirectory));
let mut v5_s3: Vec<u8> = rt::clone_vec(&v5);
set_u32_be(&mut v5_s3, cd + CS_CD_SPARE3_OFF, 0xDEAD_BEEF);
assert!(verify_refusal(&v5_s3) == Some(VerifyError::BadDirectory));
Ok(())
});
}

/// VEX `0F 38 F0` is not a BMI2 opcode; `RORX` is in the `0F 3A` map (`C4 E3 7B F0 /r ib`).
#[test]
fn x86_scanner_classifies_vex_0f_38_f0_as_vex_not_bmi2_while_keeping_rorx_as_bmi2() {
rt::testing::check(|| {
let vex_38_f0: &[u8] = b"\xc4\xe2\x7b\xf0\xc1";
let s1: IsaScan = scan_x86_64(vex_38_f0);
assert!(s1.instructions == 1 && s1.undecodable == 0 && s1.hits.len() == 1);
let h1: IsaHit = match s1.hits.get(0).copied().ok_or(NotFound {}) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
assert!(matches!(h1.kind, IsaKind::Vex));
assert!(uses_vex(&s1) && !uses_bmi_or_fma(&s1));
let vex_38_f0_np: &[u8] = b"\xc4\xe2\x78\xf0\xc1";
let s2: IsaScan = scan_x86_64(vex_38_f0_np);
assert!(s2.instructions == 1 && s2.undecodable == 0 && s2.hits.len() == 1);
let h2: IsaHit = match s2.hits.get(0).copied().ok_or(NotFound {}) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
assert!(matches!(h2.kind, IsaKind::Vex));
assert!(!uses_bmi_or_fma(&s2));
let rorx: &[u8] = b"\xc4\xe3\x7b\xf0\xc1\x05";
let s3: IsaScan = scan_x86_64(rorx);
assert!(s3.instructions == 1 && s3.undecodable == 0 && s3.hits.len() == 1);
let h3: IsaHit = match s3.hits.get(0).copied().ok_or(NotFound {}) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
assert!(matches!(h3.kind, IsaKind::Bmi2));
assert!(uses_bmi_or_fma(&s3));
let bzhi: &[u8] = b"\xc4\xe2\x78\xf5\xc1";
let s4: IsaScan = scan_x86_64(bzhi);
let h4: IsaHit = match s4.hits.get(0).copied().ok_or(NotFound {}) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
assert!(matches!(h4.kind, IsaKind::Bmi2));
Ok(())
});
}

#[test]
fn strip_glibc_removes_only_a_single_leading_glibc_prefix() {
rt::testing::check(|| {
assert_eq!(&*strip_glibc("GLIBC_2.34"), "2.34");
assert_eq!(&*strip_glibc("GLIBC_GLIBC_2.34"), "GLIBC_2.34");
assert_eq!(&*strip_glibc("OTHER_GLIBC_2.34"), "OTHER_GLIBC_2.34");
Ok(())
});
}

/// `LC_LOAD_DYLIB` and sibling dylib load commands must NUL-terminate their name strictly inside
/// `cmdsize` (a NUL belonging to the following load command does not count).
#[test]
fn macho64_refuses_an_unterminated_lc_load_dylib_name_inside_cmdsize() {
rt::testing::check(|| {
let dylib_at: u64 = 32 + 152 + 72;
let mut no_nul: Vec<u8> = macho_fixture(0xAA, true);
let mut i: u64 = 24;
while i < 56 {
set_u8(&mut no_nul, dylib_at + i, b'a');
i += 1;
}
assert!(matches!(parse_macho64(&no_nul), None));
// Place a NUL at `dylib_at + cmdsize` (low byte of the next unknown command header) to ensure
// the terminator check stops strictly before `at + cmdsize`.
let mut outside_nul: Vec<u8> = rt::clone_vec(&no_nul);
set_u32_le(&mut outside_nul, dylib_at + 56, 0x0000_0100);
assert!(matches!(parse_macho64(&outside_nul), None));
// A NUL at the very last byte of `cmdsize` is accepted.
let mut exact_nul: Vec<u8> = rt::clone_vec(&outside_nul);
set_u8(&mut exact_nul, dylib_at + 55, 0);
let parsed = match parse_macho64(&exact_nul) { Some(v) => v, None => (return Err(TestError::Bad.into())) };
assert_eq!(parsed.dylibs.len() as u64, 1);
assert_eq!(parsed.dylibs[0].name_len, 31);
Ok(())
});
}

/// VEX `0F 38 F7` selects BMI1 `BEXTR` only for `pp == 0` and BMI2 `SHLX`/`SARX`/`SHRX` for
/// `pp == 1..3`; FMA3 excludes `A0..A5`/`B0..B5` (including AVX-IFMA `B4`/`B5`) and requires
/// `pp == 1`; legacy `0F 3A F0` is `LegacyExt`, not BMI2 `RORX`.
#[test]
fn x86_scanner_honors_vex_pp_for_bmi_fma_rejects_fma3_gaps_and_marks_legacy_0f_3a_f0_legacyext() {
rt::testing::check(|| {
let shlx: IsaScan = scan_x86_64(b"\xc4\xe2\xf9\xf7\xc1");
assert!(shlx.hits.len() == 1 && matches!(shlx.hits[0].kind, IsaKind::Bmi2));
let sarx: IsaScan = scan_x86_64(b"\xc4\xe2\xfa\xf7\xc1");
assert!(sarx.hits.len() == 1 && matches!(sarx.hits[0].kind, IsaKind::Bmi2));
let shrx: IsaScan = scan_x86_64(b"\xc4\xe2\xfb\xf7\xc1");
assert!(shrx.hits.len() == 1 && matches!(shrx.hits[0].kind, IsaKind::Bmi2));
let bextr: IsaScan = scan_x86_64(b"\xc4\xe2\xf8\xf7\xc1");
assert!(bextr.hits.len() == 1 && matches!(bextr.hits[0].kind, IsaKind::Bmi1));
// Other BMI2/BMI1 prefix encodings.
assert!(matches!(scan_x86_64(b"\xc4\xe2\x7a\xf5\xc1").hits[0].kind, IsaKind::Bmi2)); // pext (pp=2)
assert!(matches!(scan_x86_64(b"\xc4\xe2\x7b\xf5\xc1").hits[0].kind, IsaKind::Bmi2)); // pdep (pp=3)
assert!(matches!(scan_x86_64(b"\xc4\xe2\x79\xf5\xc1").hits[0].kind, IsaKind::Vex)); // pp=1 not BMI2
assert!(matches!(scan_x86_64(b"\xc4\xe2\xf8\xf6\xc1").hits[0].kind, IsaKind::Vex)); // mulx needs pp=3
assert!(matches!(scan_x86_64(b"\xc4\xe2\x79\xf2\xc1").hits[0].kind, IsaKind::Vex)); // andn needs pp=0
assert!(matches!(scan_x86_64(b"\xc4\xe3\x79\xf0\xc1\x05").hits[0].kind, IsaKind::Vex)); // rorx needs pp=3
// FMA3 boundaries (`pp == 1`) vs non-FMA3 gaps (`A0..A5`, `B0..B5` incl. AVX-IFMA `B4`/`B5`).
let fma_ok: [u8; 6] = [0x96, 0x9F, 0xA6, 0xAF, 0xB6, 0xBF];
for &op in fma_ok.iter() {
let buf: [u8; 5] = [0xC4, 0xE2, 0xF1, op, 0xC1];
assert!(matches!(scan_x86_64(&buf).hits[0].kind, IsaKind::Fma));
}
let fma_gap: [u8; 6] = [0xA0, 0xA5, 0xB0, 0xB4, 0xB5, 0x95];
for &op in fma_gap.iter() {
let buf: [u8; 5] = [0xC4, 0xE2, 0xF1, op, 0xC1];
assert!(matches!(scan_x86_64(&buf).hits[0].kind, IsaKind::Vex));
}
// Non-66 prefix on an FMA3 opcode is plain VEX.
for &pp in [0u8, 2u8, 3u8].iter() {
let buf: [u8; 5] = [0xC4, 0xE2, 0xF0 | pp, 0x98, 0xC1];
assert!(matches!(scan_x86_64(&buf).hits[0].kind, IsaKind::Vex));
}
// Legacy 0F 3A F0 is never BMI2 RORX.
assert!(matches!(scan_x86_64(b"\x0f\x3a\xf0\xc0\x05").hits[0].kind, IsaKind::LegacyExt));
assert!(matches!(scan_x86_64(b"\xf2\x0f\x3a\xf0\xc0\x05").hits[0].kind, IsaKind::LegacyExt));
assert!(matches!(scan_x86_64(b"\xf3\x0f\x3a\xf0\xc0\x05").hits[0].kind, IsaKind::LegacyExt));
Ok(())
});
}

pub(crate) fn push_ar_hdr(out: &mut Vec<u8>, name: &str, size: u64) {
let start = out.len() as u64;
rt::push_bytes(out, name.as_bytes());
while out.len() as u64 - start < 48 {
rt::push_byte(out, b' ');
}
let sz_s = rt::text(&[&size]);
rt::push_bytes(out, sz_s.as_bytes());
while out.len() as u64 - start < 58 {
rt::push_byte(out, b' ');
}
rt::push_byte(out, 96);
rt::push_byte(out, 10);
}

#[test]
fn parse_ar_rejects_oversized_gnu_long_name_and_cumulative_aliased_long_name_overflow() {
rt::testing::check(|| {
let mut over: Vec<u8> = Vec::with_capacity(4300);
rt::push_bytes(&mut over, "!<arch>\n".as_bytes());
push_ar_hdr(&mut over, "//", 4098);
for _ in 0u64..4097 {
rt::push_byte(&mut over, b'a');
}
rt::push_byte(&mut over, b'\n');
push_ar_hdr(&mut over, "/0", 0);
assert!(matches!(parse_ar(&over), None));
let mut alias: Vec<u8> = Vec::with_capacity(70_000);
rt::push_bytes(&mut alias, "!<arch>\n".as_bytes());
push_ar_hdr(&mut alias, "//", 4097);
for _ in 0u64..4096 {
rt::push_byte(&mut alias, b'b');
}
rt::push_byte(&mut alias, b'\n');
rt::push_byte(&mut alias, b'\n'); // pad odd member size 4097
for _ in 0u64..1026 {
push_ar_hdr(&mut alias, "/0", 0);
}
assert!(matches!(parse_ar(&alias), None));
Ok(())
});
}

#[test]
fn dynamic_info_enforces_dt_strsz_name_length_and_dt_needed_entry_cap() {
rt::testing::check(|| {
let mut s: Vec<u8> = Vec::with_capacity(4300);
// 64-byte dummy space, PT_DYNAMIC at 64 (4 entries = 64 bytes), strtab at 128
push_zeros(&mut s, 128);
s.extend_from_slice(b"libc.so.6");
s.push(0);
for _ in 0u64..4100 {
s.push(b'z');
}
s.push(0);
let _ = patch_u64_le(&mut s, 64, 5); // DT_STRTAB
let _ = patch_u64_le(&mut s, 72, 128);
let _ = patch_u64_le(&mut s, 80, 10); // DT_STRSZ
let _ = patch_u64_le(&mut s, 88, 10); // only covers "libc.so.6\0"
let _ = patch_u64_le(&mut s, 96, 1); // DT_NEEDED
let _ = patch_u64_le(&mut s, 104, 10); // offset past DT_STRSZ
let _ = patch_u64_le(&mut s, 112, 0); // DT_NULL
let raw = s;
let ph_load = Phdr { p_type: 1, p_flags: 4, p_offset: 0, p_vaddr: 0, p_paddr: 0, p_filesz: raw.len() as u64, p_memsz: raw.len() as u64, p_align: 8 };
let ph_dyn = Phdr { p_type: 2, p_flags: 4, p_offset: 64, p_vaddr: 64, p_paddr: 64, p_filesz: 64, p_memsz: 64, p_align: 8 };
let eh = Ehdr { e_type: 2, e_machine: 62, e_version: 1, e_entry: 0, e_phoff: 0, e_shoff: 0, e_flags: 0, e_ehsize: 64, e_phentsize: 56, e_phnum: 2, e_shentsize: 64, e_shnum: 0, e_shstrndx: 0 };
let f = Elf64File { ehdr: eh, phdrs: vec![ph_load, ph_dyn], shdrs: Vec::new() };
assert!(matches!(dynamic_info(&raw, &f), None));
Ok(())
});
}

#[test]
fn defined_external_symbols_accepts_long_names_and_rejects_cumulative_alias_overflow() {
rt::testing::check(|| {
// 1 nlist_64 (16B) at offset 0 + 4099B strtab (NUL + 4097 's' + NUL) at offset 16
let mut b: Vec<u8> = Vec::with_capacity(4200);
rt::push_bytes(&mut b, &1u32.to_le_bytes()); // n_strx = 1
rt::push_byte(&mut b, 0x0F); // N_EXT | N_SECT
rt::push_byte(&mut b, 1);
rt::push_bytes(&mut b, &0u16.to_le_bytes());
rt::push_bytes(&mut b, &0u64.to_le_bytes());
rt::push_byte(&mut b, 0);
for _ in 0u64..4097 {
rt::push_byte(&mut b, b's');
}
rt::push_byte(&mut b, 0);
let base_img = macho_fixture(0, false);
let mut f: Mach64File = macho_ok(&base_img)?;
f.slice_offset = 0;
f.slice_size = b.len() as u64;
f.symtab = Some(Symtab { symoff: 0, nsyms: 1, stroff: 16, strsize: 4099 });
let long_syms = match defined_external_symbols(&b, &f) { Some(v) => v, None => return Err(TestError::Bad.into()) };
assert_eq!(long_syms.len() as u64, 1);
assert_eq!(long_syms[0].len() as u64, 4097);
// 1025 aliased entries pointing to a 4096-byte symbol (> 4 MiB total)
let mut a: Vec<u8> = Vec::with_capacity(21_000);
for _ in 0u64..1025 {
rt::push_bytes(&mut a, &1u32.to_le_bytes());
rt::push_byte(&mut a, 0x0F);
rt::push_byte(&mut a, 1);
rt::push_bytes(&mut a, &0u16.to_le_bytes());
rt::push_bytes(&mut a, &0u64.to_le_bytes());
}
let stroff = a.len() as u64 as u32;
rt::push_byte(&mut a, 0);
for _ in 0u64..4096 {
rt::push_byte(&mut a, b'm');
}
rt::push_byte(&mut a, 0);
f.slice_size = a.len() as u64;
f.symtab = Some(Symtab { symoff: 0, nsyms: 1025, stroff, strsize: 4098 });
assert!(matches!(defined_external_symbols(&a, &f), None));
Ok(())
});
}

pub(crate) fn trie_exports(trie: &[u8]) -> Option<Vec<Str>> {
let img = export_trie_fixture(LC_DYLD_EXPORTS_TRIE, 16, trie, trie.len() as u64 as u32);
let file = parse_macho64(&img)?;
dyld_exported_symbols(&img, &file)
}

#[test]
fn macho64_exports_handle_large_valid_tables_while_enforcing_scaled_output_budgets() {
rt::testing::check(|| {
let mut f = macho_ok(&macho_fixture(0, false))?;
f.slice_offset = 0;
// 500 distinct 9,000-byte names (4.5 MB > 4 MiB floor) in LC_SYMTAB.
let mut s: Vec<u8> = Vec::with_capacity(4_510_000);
for i in 0..500u64 {
{ let at = reserve_zeros(&mut s, 16); put_nlist64(&mut s, at, (1 + i * 9001) as u32, 0x0F, 1, 0) };
}
let pad: Vec<u8> = vec![b's'; 8998];
s.push(0);
for i in 0..500u64 {
s.extend_from_slice(&pad);
s.push((97 + i / 26) as u8);
s.push((97 + i % 26) as u8);
s.push(0);
}
f.slice_size = s.len() as u64;
f.symtab = Some(Symtab { symoff: 0, nsyms: 500, stroff: 8000, strsize: 4_500_501 });
let syms = match defined_external_symbols(&s, &f) { Some(v) => v, None => return Err(TestError::Bad.into()) };
assert_eq!(syms.len() as u64, 500);
assert_eq!(syms[0].len() as u64, 9000);
assert!(syms[0] != syms[499]);
// Scaled symtab cap: 4 aliases of 1.5 MiB (6 MiB) pass; 5 (7.5 MiB > 4 * 1.5 MiB) fail.
let one_len: u64 = 1_572_864;
let mut al: Vec<u8> = Vec::with_capacity((one_len + 128) as usize);
for _ in 0..5u64 {
{ let at = reserve_zeros(&mut al, 16); put_nlist64(&mut al, at, 1, 0x0F, 1, 0) };
}
al.push(0);
al.extend_from_slice(&vec![b'x'; one_len as usize]);
al.push(0);
f.slice_size = al.len() as u64;
f.symtab = Some(Symtab { symoff: 0, nsyms: 4, stroff: 80, strsize: (one_len + 2) as u32 });
assert_eq!(defined_external_symbols(&al, &f).unwrap_or_else(|| Vec::new()).len() as u64, 4);
f.symtab = Some(Symtab { symoff: 0, nsyms: 5, stroff: 80, strsize: (one_len + 2) as u32 });
assert!(matches!(defined_external_symbols(&al, &f), None));
// Strict export trie: 66,608 nodes (> 65,536) and 66,000 * 67 = 4,422,000 B (> 4 MiB).
let mut t: Vec<u8> = Vec::with_capacity(600_000);
t.push(0);
t.push(1);
t.extend_from_slice(&vec![b'p'; 64]);
t.push(0);
push_uleb128_3(&mut t, 70);
t.push(0);
t.push(6);
for g in 0..6u64 {
t.push((1 + g) as u8);
t.push(0);
push_uleb128_3(&mut t, 102 + g * 502);
}
for g in 0..6u64 {
t.push(0);
t.push(100);
for b in 0..100u64 {
t.push((1 + b) as u8);
t.push(0);
push_uleb128_3(&mut t, 3_114 + (g * 100 + b) * 552);
}
}
for br in 0..600u64 {
t.push(0);
t.push(110);
for l in 0..110u64 {
t.push((1 + l) as u8);
t.push(0);
push_uleb128_3(&mut t, 334_314 + (br * 110 + l) * 4);
}
}
for _ in 0..66_000u64 {
t.push(2);
t.push(0);
t.push(0x10);
t.push(0);
}
let tsyms = match trie_exports(&t) { Some(v) => v, None => return Err(TestError::Bad.into()) };
assert_eq!(tsyms.len() as u64, 66_000);
assert_eq!(tsyms[0].len() as u64, 67);
// Scaled trie cap (~300 KB * 16 = ~4.8 MB): 15 leaves (4.5 MB) pass, 17 (5.1 MB) fail.
assert_eq!(trie_exports(&broom_export_trie(300_000, 1, 15)).unwrap_or_else(|| Vec::new()).len() as u64, 15);
assert!(matches!(trie_exports(&broom_export_trie(300_000, 1, 17)), None));
// Invalid UTF-8 charges decoded length (400 * 4096 * 3 > 4 MiB); overscanning fails.
let mut bad_u = broom_export_trie(4096, 2, 200);
for k in 2..4098u64 {
bad_u[k as usize] = 0xFF;
}
assert!(matches!(trie_exports(&bad_u), None));
let overscan: [u8; 20] = [0, 2, 97, 0, 8, 98, 0, 11, 10, 8, 1, 7, 8, 1, 99, 99, 99, 99, 0, 0];
assert!(matches!(trie_exports(&overscan), None));
Ok(())
});
}

#[test]
fn macho64_dyld_exported_symbols_accepts_empty_label_edges_and_rejects_empty_edge_cycles() {
rt::testing::check(|| {
// 0: "_foo" -> 8; 8: "" -> 17, "bar" -> 28; 17: "" -> 21;
// 21: term(0x00, 0x10), "x" -> 32; 28: term(0x00, 0x20); 32: term(0x10, 0x10, 0x20).
let shared: [u8; 37] = [0, 1, b'_', b'f', b'o', b'o', 0, 8, 0, 2, 0, 17, b'b', b'a', b'r', 0, 28, 0, 1, 0, 21, 2, 0x00, 0x10, 1, b'x', 0, 32, 2, 0x00, 0x20, 0, 3, 0x10, 0x10, 0x20, 0];
assert!(trie_exports(&shared) == Some(vec![Str::lit("_foo"), Str::lit("_foox"), Str::lit("_foobar")]));
// Root empty-label edge into a non-terminal leaf and into a terminal leaf.
assert!(trie_exports(&[0, 1, 0, 4, 0, 0]) == Some(Vec::new()));
assert!(trie_exports(&[0, 1, 0, 4, 2, 0x00, 0x10, 0]) == Some(vec![Str::new()]));
// Self-loop, 2-node cycle, shared DAG target, truncated offset, and bad terminal flags.
let bad: Vec<Vec<u8>> = vec![vec![0, 1, 0, 0], vec![0, 1, 0, 4, 0, 1, 0, 0], vec![0, 2, 0, 6, 0, 6, 0, 0], vec![0, 1, 0], vec![0, 1, 0, 4, 2, 0x18, 0x10, 0]];
for bt in bad.iter() {
assert!(matches!(trie_exports(bt), None));
}
Ok(())
});
}

#[test]
fn vex_evex_0x77_requires_modrm_outside_vex_map_1_pp_0_and_lc_build_version_checks_ntools() {
rt::testing::check(|| {
assert_eq!(decode_instruction(b"\xc5\xf8\x77", 0).len, 3);
assert_eq!(decode_instruction(b"\xc4\xe1\x78\x77", 0).len, 4);
assert_eq!(decode_instruction(b"\x62\xf2\x75\x48\x77\xc2", 0).len, 6);
assert_eq!(decode_instruction(b"\x62\xf2\x75\x48\x77", 0).len, 0);
assert_eq!(decode_instruction(b"\xc5\xf9\x77", 0).len, 0);
assert_eq!(decode_instruction(b"\xc4\xe2\x78\x77", 0).len, 0);
// Minimal 56-byte Mach-O 64 with LC_BUILD_VERSION cmdsize=24 and ntools=1 (needs 32 bytes).
let mut b: [u8; 56] = [0u8; 56];
b[0] = 0xCF;
b[1] = 0xFA;
b[2] = 0xED;
b[3] = 0xFE;
b[4] = 0x0C;
b[7] = 0x01;
b[12] = 2;
b[16] = 1;
b[20] = 24;
b[32] = 0x32;
b[36] = 24;
b[40] = 1;
b[52] = 1;
assert!(matches!(parse_macho64(&b), None));
Ok(())
});
}

#[test]
fn plan_adhoc_accepts_dual_export_streaming_prefix() {
rt::testing::check(|| {
let mut img: Vec<u8> = vec![0; 4096];
set_u32_le(&mut img, 0, 0xfeed_facf);
set_u32_le(&mut img, 4, 0x0100_000c);
set_u32_le(&mut img, 12, 2);
set_u32_le(&mut img, 16, 4);
set_u32_le(&mut img, 20, 152);
set_u32_le(&mut img, 32, 0x19);
set_u32_le(&mut img, 36, 72);
let nm: &[u8] = b"__LINKEDIT";
for k in 0..nm.len() as u64 {
img[(40 + k) as usize] = nm[k as usize];
}
set_u32_le(&mut img, 64, 4096);
set_u32_le(&mut img, 72, 512);
set_u32_le(&mut img, 80, 3584);
set_u32_le(&mut img, 104, 0x1d);
set_u32_le(&mut img, 108, 16);
set_u32_le(&mut img, 112, 2048);
set_u32_le(&mut img, 116, 2048);
set_u32_le(&mut img, 120, 0x8000_0033);
set_u32_le(&mut img, 124, 16);
set_u32_le(&mut img, 128, 512);
set_u32_le(&mut img, 132, 16);
set_u32_le(&mut img, 136, 0x8000_0022);
set_u32_le(&mut img, 140, 48);
set_u32_le(&mut img, 176, 1024);
let full = match plan_adhoc(&img, 4096, "test") { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
let pref = match plan_adhoc(&(&img)[..512], 4096, "test") { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
assert!(pref.sig_off == full.sig_off && pref.identifier == "test");
Ok(())
});
}
