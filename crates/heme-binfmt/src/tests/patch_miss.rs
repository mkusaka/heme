//! `pkg/binfmt/patch_miss_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_binfmt_audit::*;
#[allow(unused_imports)]
use crate::tests_binfmt::*;
#[allow(unused_imports)]
use crate::tests_dwarf_line::*;
#[allow(unused_imports)]
use crate::tests_elf64::*;
#[allow(unused_imports)]
use crate::tests_patch::*;
#[allow(unused_imports)]
use crate::tests_pe_rva::*;
#[allow(unused_imports)]
use crate::tests_x86_isa_scan::*;

pub(crate) const PMISS_OBJ: u8 = 0x11;

pub(crate) const PMISS_FUNC: u8 = 0x12;

/// One synthetic ELF64 image paired with its parsed section table.
#[derive(Clone, Debug)]
pub(crate) struct PmissFixture {
pub(crate) bytes: Vec<u8>,
pub(crate) file: Elf64File,
}

/// Appends one defined 24-byte `Elf64_Sym` (`st_shndx = 1`).
pub(crate) fn pmiss_sym(syms: &mut ByteSink, name_off: u32, info: u8, value: u64, size: u64) {
syms.push_u32_le(name_off);
syms.push_u8(info);
syms.push_u8(0);
syms.push_u16_le(1);
syms.push_u64_le(value);
syms.push_u64_le(size);
}

/// Builds a minimal ELF64 header with `shnum` sections.
pub(crate) fn pmiss_ehdr(shnum: u64) -> Ehdr {
Ehdr { e_type: ET_EXEC, e_machine: EM_X86_64, e_version: 1, e_entry: 0, e_phoff: 0, e_shoff: 0, e_flags: 0, e_ehsize: 64, e_phentsize: 56, e_phnum: 0, e_shentsize: 64, e_shnum: shnum, e_shstrndx: 0 }
}

/// Wraps one `.strtab` and one `.symtab` into an image with `lead_pad` leading `pad_byte` bytes
/// before `.strtab` and a 64-byte trailing `pad_byte` guard after it.
pub(crate) fn pmiss_fixture_padded(st: &[u8], syms: &[u8], pad_byte: u8, lead_pad: u64) -> PmissFixture {
let mut img: ByteSink = ByteSink::new();
repeat_byte(&mut img, pad_byte, lead_pad);
let st_off: u64 = img.len();
img.push_bytes(st);
repeat_byte(&mut img, pad_byte, 64);
let sym_off: u64 = img.len();
img.push_bytes(syms);
let z: Shdr = Shdr { sh_name: 0, sh_type: 0, sh_flags: 0, sh_addr: 0, sh_offset: 0, sh_size: 0, sh_link: 0, sh_info: 0, sh_addralign: 0, sh_entsize: 0 };
let s_str: Shdr = Shdr { sh_name: 0, sh_type: 3, sh_flags: 0, sh_addr: 0, sh_offset: st_off, sh_size: st.len() as u64, sh_link: 0, sh_info: 0, sh_addralign: 1, sh_entsize: 0 };
let s_sym: Shdr = Shdr { sh_name: 0, sh_type: SHT_SYMTAB, sh_flags: 0, sh_addr: 0, sh_offset: sym_off, sh_size: syms.len() as u64, sh_link: 1, sh_info: 0, sh_addralign: 8, sh_entsize: 24 };
let file: Elf64File = Elf64File { ehdr: pmiss_ehdr(3), phdrs: Vec::new(), shdrs: vec![z, s_str, s_sym] };
PmissFixture { bytes: img.into_vec(), file }
}

/// Wraps one `.strtab` and one `.symtab` into an image with 64-byte `pad_byte` guards around the
/// string table (so `st_off == 64`).
pub(crate) fn pmiss_fixture(st: &[u8], syms: &[u8], pad_byte: u8) -> PmissFixture {
pmiss_fixture_padded(st, syms, pad_byte, 64)
}

/// Wraps a `.symtab` (linked to `st1`) followed by a `.dynsym` (linked to `st2`) with `pad_byte`
/// guards around each section.
pub(crate) fn pmiss_two_tables(st1: &[u8], syms1: &[u8], st2: &[u8], syms2: &[u8], pad_byte: u8) -> PmissFixture {
let mut img: ByteSink = ByteSink::new();
repeat_byte(&mut img, pad_byte, 64);
let st1_off: u64 = img.len();
img.push_bytes(st1);
repeat_byte(&mut img, pad_byte, 64);
let sym1_off: u64 = img.len();
img.push_bytes(syms1);
repeat_byte(&mut img, pad_byte, 64);
let st2_off: u64 = img.len();
img.push_bytes(st2);
repeat_byte(&mut img, pad_byte, 64);
let sym2_off: u64 = img.len();
img.push_bytes(syms2);
let z: Shdr = Shdr { sh_name: 0, sh_type: 0, sh_flags: 0, sh_addr: 0, sh_offset: 0, sh_size: 0, sh_link: 0, sh_info: 0, sh_addralign: 0, sh_entsize: 0 };
let s_str1: Shdr = Shdr { sh_name: 0, sh_type: 3, sh_flags: 0, sh_addr: 0, sh_offset: st1_off, sh_size: st1.len() as u64, sh_link: 0, sh_info: 0, sh_addralign: 1, sh_entsize: 0 };
let s_sym1: Shdr = Shdr { sh_name: 0, sh_type: SHT_SYMTAB, sh_flags: 0, sh_addr: 0, sh_offset: sym1_off, sh_size: syms1.len() as u64, sh_link: 1, sh_info: 0, sh_addralign: 8, sh_entsize: 24 };
let s_str2: Shdr = Shdr { sh_name: 0, sh_type: 3, sh_flags: 0, sh_addr: 0, sh_offset: st2_off, sh_size: st2.len() as u64, sh_link: 0, sh_info: 0, sh_addralign: 1, sh_entsize: 0 };
let s_sym2: Shdr = Shdr { sh_name: 0, sh_type: SHT_DYNSYM, sh_flags: 0, sh_addr: 0, sh_offset: sym2_off, sh_size: syms2.len() as u64, sh_link: 3, sh_info: 0, sh_addralign: 8, sh_entsize: 24 };
let file: Elf64File = Elf64File { ehdr: pmiss_ehdr(5), phdrs: Vec::new(), shdrs: vec![z, s_str1, s_sym1, s_str2, s_sym2] };
PmissFixture { bytes: img.into_vec(), file }
}

/// A segmented string table exceeding `64 * 128` bytes with two long miss runs, one unique match
/// (`"uniq"`), and two separate `"dup"` matches.
#[derive(Clone, Debug)]
pub(crate) struct PmissSegmented {
pub(crate) st: Vec<u8>,
pub(crate) seg1: u32,
pub(crate) seg2: u32,
pub(crate) uniq_off: u32,
pub(crate) seg3: u32,
pub(crate) dup1_off: u32,
pub(crate) dup2_off: u32,
}

pub(crate) fn pmiss_build_segmented() -> PmissSegmented {
let mut st: ByteSink = ByteSink::new();
repeat_byte(&mut st, 0x61, 4000);
st.push_u8(0);
let seg1: u32 = st.len() as u32;
repeat_byte(&mut st, 0x62, 4000);
st.push_u8(0);
let seg2: u32 = st.len() as u32;
repeat_byte(&mut st, 0x63, 1500);
let uniq_off: u32 = st.len() as u32;
st.push_bytes(b"uniq");
repeat_byte(&mut st, 0x63, 500);
st.push_u8(0);
let seg3: u32 = st.len() as u32;
repeat_byte(&mut st, 0x64, 500);
let dup1_off: u32 = st.len() as u32;
st.push_bytes(b"dup");
repeat_byte(&mut st, 0x64, 500);
st.push_u8(0);
let dup2_off: u32 = st.len() as u32;
st.push_bytes(b"dup");
repeat_byte(&mut st, 0x65, 500);
st.push_u8(0);
PmissSegmented { st: st.into_vec(), seg1, seg2, uniq_off, seg3, dup1_off, dup2_off }
}

#[test]
fn elf64_symbol_matching_skips_long_nul_free_strtab_misses_across_threshold_and_orders() {
rt::testing::check(|| {
// Exact threshold boundary: count = 64, 64 * 128 = 8192 (upfront prescan) vs 8193 (unindexed).
let mut st_eq: ByteSink = ByteSink::new();
repeat_byte(&mut st_eq, 0x61, 8192);
let mut st_over: ByteSink = ByteSink::new();
repeat_byte(&mut st_over, 0x61, 8193);
let mut st_nul0: ByteSink = ByteSink::new();
st_nul0.push_u8(0);
repeat_byte(&mut st_nul0, 0x61, 8192);
let mut syms_zero: ByteSink = ByteSink::new();
let mut syms_one: ByteSink = ByteSink::new();
let mut syms_asc: ByteSink = ByteSink::new();
let mut syms_desc: ByteSink = ByteSink::new();
let mut syms_jump: ByteSink = ByteSink::new();
let mut k: u64 = 0;
while k < 64 {
let v: u64 = 0x1000 + k;
pmiss_sym(&mut syms_zero, 0, PMISS_FUNC, v, 8);
pmiss_sym(&mut syms_one, 1, PMISS_FUNC, v, 8);
pmiss_sym(&mut syms_asc, (k + 1) as u32, PMISS_FUNC, v, 8);
pmiss_sym(&mut syms_desc, (64 - k) as u32, PMISS_FUNC, v, 8);
let joff: u32 = if k == 0 {
4000
} else {
(k - 1) as u32
};
pmiss_sym(&mut syms_jump, joff, PMISS_FUNC, v, 8);
k += 1;
}
// Pad with 'z' (0x7A) so any read past [st_off, st_end) would produce a false hit.
let fx_eq: PmissFixture = pmiss_fixture(st_eq.view(), syms_zero.view(), 0x7A);
assert!(matches!(elf64_symbol_vaddr_matching(&fx_eq.bytes, &fx_eq.file, "z", false), None));
let fx_zero: PmissFixture = pmiss_fixture(st_over.view(), syms_zero.view(), 0x7A);
assert!(matches!(elf64_symbol_vaddr_matching(&fx_zero.bytes, &fx_zero.file, "z", false), None));
assert!(matches!(elf64_symbol_vaddr_matching(&fx_zero.bytes, &fx_zero.file, "zz", false), None));
let fx_one: PmissFixture = pmiss_fixture(st_nul0.view(), syms_one.view(), 0x7A);
assert!(matches!(elf64_symbol_vaddr_matching(&fx_one.bytes, &fx_one.file, "z", false), None));
let fx_asc: PmissFixture = pmiss_fixture(st_nul0.view(), syms_asc.view(), 0x7A);
assert!(matches!(elf64_symbol_vaddr_matching(&fx_asc.bytes, &fx_asc.file, "z", false), None));
let fx_desc: PmissFixture = pmiss_fixture(st_nul0.view(), syms_desc.view(), 0x7A);
assert!(matches!(elf64_symbol_vaddr_matching(&fx_desc.bytes, &fx_desc.file, "z", false), None));
assert!(matches!(elf64_symbol_vaddr_matching(&fx_desc.bytes, &fx_desc.file, "aaaaz", false), None));
let fx_jump: PmissFixture = pmiss_fixture(st_over.view(), syms_jump.view(), 0x7A);
assert!(matches!(elf64_symbol_vaddr_matching(&fx_jump.bytes, &fx_jump.file, "z", false), None));
Ok(())
});
}

#[test]
fn elf64_symbol_matching_handles_st_off_zero_without_confusing_empty_hot_window() {
rt::testing::check(|| {
let mut st_long: ByteSink = ByteSink::new();
repeat_byte(&mut st_long, 0x61, 9000);
// Direct miss at pos == st_off == 0 covers [0, st_end) and sets skip_tab.
let mut syms_direct: ByteSink = ByteSink::new();
pmiss_sym(&mut syms_direct, 0, PMISS_FUNC, 0x1000, 4);
pmiss_sym(&mut syms_direct, 100, PMISS_FUNC, 0x1001, 4);
let fx_direct: PmissFixture = pmiss_fixture_padded(st_long.view(), syms_direct.view(), 0x7A, 0);
assert!(matches!(elf64_symbol_vaddr_matching(&fx_direct.bytes, &fx_direct.file, "z", false), None));
// Extending a cached suffix backward to pos == st_off == 0 also closes the full table.
let mut syms_ext: ByteSink = ByteSink::new();
pmiss_sym(&mut syms_ext, 4000, PMISS_FUNC, 0x1010, 4);
pmiss_sym(&mut syms_ext, 0, PMISS_FUNC, 0x1011, 4);
pmiss_sym(&mut syms_ext, 200, PMISS_FUNC, 0x1012, 4);
let fx_ext: PmissFixture = pmiss_fixture_padded(st_long.view(), syms_ext.view(), 0x7A, 0);
assert!(matches!(elf64_symbol_vaddr_matching(&fx_ext.bytes, &fx_ext.file, "z", false), None));
// Leading NUL at offset 0 followed by a hit at offset 1 when st_off == 0.
let mut st_nul0: ByteSink = ByteSink::new();
st_nul0.push_u8(0);
st_nul0.push_bytes(b"ok");
repeat_byte(&mut st_nul0, 0x61, 9000);
let mut syms_nul0: ByteSink = ByteSink::new();
pmiss_sym(&mut syms_nul0, 0, PMISS_FUNC, 0x1018, 4);
pmiss_sym(&mut syms_nul0, 1, PMISS_FUNC, 0x1019, 2);
let fx_nul0: PmissFixture = pmiss_fixture_padded(st_nul0.view(), syms_nul0.view(), 0x7A, 0);
assert!(elf64_symbol_vaddr_matching(&fx_nul0.bytes, &fx_nul0.file, "ok", false) == Some((0x1019, 2)));
// Two-segment alternating misses starting at st_off == 0 followed by a straddling hit.
let mut st_seg: ByteSink = ByteSink::new();
repeat_byte(&mut st_seg, 0x61, 4000);
st_seg.push_u8(0);
let s1: u32 = st_seg.len() as u32;
repeat_byte(&mut st_seg, 0x62, 100);
let hit_off: u32 = st_seg.len() as u32;
st_seg.push_bytes(b"hit");
repeat_byte(&mut st_seg, 0x62, 4000);
st_seg.push_u8(0);
let mut syms_seg: ByteSink = ByteSink::new();
pmiss_sym(&mut syms_seg, 10, PMISS_FUNC, 0x1020, 4);
pmiss_sym(&mut syms_seg, hit_off + 1, PMISS_FUNC, 0x1021, 4);
pmiss_sym(&mut syms_seg, 0, PMISS_FUNC, 0x1022, 4);
pmiss_sym(&mut syms_seg, hit_off, PMISS_FUNC, 0x2000, 8);
pmiss_sym(&mut syms_seg, s1, PMISS_FUNC, 0x2001, 8);
let fx_seg: PmissFixture = pmiss_fixture_padded(st_seg.view(), syms_seg.view(), 0x7A, 0);
assert!(elf64_symbol_vaddr_matching(&fx_seg.bytes, &fx_seg.file, "hit", false) == Some((0x2000, 8)));
assert!(matches!(elf64_symbol_vaddr_matching(&fx_seg.bytes, &fx_seg.file, "z", false), None));
Ok(())
});
}

#[test]
fn elf64_symbol_matching_finds_tail_and_straddling_matches_after_cached_suffix_misses() {
rt::testing::check(|| {
// Match at the very tail of a NUL-free strtab: earlier symbols cache [8197, 8200), then 8196 matches.
let mut st_tail: ByteSink = ByteSink::new();
repeat_byte(&mut st_tail, 0x61, 8196);
st_tail.push_bytes(b"need");
let mut syms_tail: ByteSink = ByteSink::new();
let mut k: u64 = 0;
while k < 63 {
let off: u32 = (8197 + (k % 3)) as u32;
pmiss_sym(&mut syms_tail, off, PMISS_FUNC, 0x1000 + k, 4);
k += 1;
}
pmiss_sym(&mut syms_tail, 8196, PMISS_FUNC, 0x2000, 4);
let fx_tail: PmissFixture = pmiss_fixture(st_tail.view(), syms_tail.view(), 0x79);
assert!(elf64_symbol_vaddr_matching(&fx_tail.bytes, &fx_tail.file, "need", false) == Some((0x2000, 4)));
assert!(matches!(elf64_symbol_vaddr_matching(&fx_tail.bytes, &fx_tail.file, "needy", false), None));
// Match in the middle straddling miss_lo when miss_hi - miss_lo > nb.len - 1.
let mut st_mid: ByteSink = ByteSink::new();
repeat_byte(&mut st_mid, 0x61, 4500);
st_mid.push_bytes(b"need");
repeat_byte(&mut st_mid, 0x61, 4500);
let mut syms_mid: ByteSink = ByteSink::new();
pmiss_sym(&mut syms_mid, 4501, PMISS_FUNC, 0x1000, 8);
let mut m: u64 = 1;
while m < 62 {
pmiss_sym(&mut syms_mid, (5000 + m) as u32, PMISS_FUNC, 0x1000 + m, 8);
m += 1;
}
pmiss_sym(&mut syms_mid, 4500, PMISS_FUNC, 0x3000, 8);
pmiss_sym(&mut syms_mid, 100, PMISS_FUNC, 0x3001, 8);
let fx_mid: PmissFixture = pmiss_fixture(st_mid.view(), syms_mid.view(), 0x61);
assert!(elf64_symbol_vaddr_matching(&fx_mid.bytes, &fx_mid.file, "need", false) == Some((0x3000, 8)));
assert!(elf64_symbol_vaddr_matching(&fx_mid.bytes, &fx_mid.file, "aneed", false) == Some((0x3001, 8)));
// NUL separating pos from cached miss_lo must terminate the earlier name cleanly.
let mut st_nul: ByteSink = ByteSink::new();
st_nul.push_bytes(b"ab");
st_nul.push_u8(0);
repeat_byte(&mut st_nul, 0x62, 9000);
let mut syms_nul: ByteSink = ByteSink::new();
let mut n: u64 = 0;
while n < 63 {
pmiss_sym(&mut syms_nul, 3, PMISS_FUNC, 0x1000 + n, 2);
n += 1;
}
pmiss_sym(&mut syms_nul, 0, PMISS_FUNC, 0x4000, 2);
let fx_nul: PmissFixture = pmiss_fixture(st_nul.view(), syms_nul.view(), 0x62);
assert!(elf64_symbol_vaddr_matching(&fx_nul.bytes, &fx_nul.file, "ab", false) == Some((0x4000, 2)));
assert!(matches!(elf64_symbol_vaddr_matching(&fx_nul.bytes, &fx_nul.file, "abb", false), None));
Ok(())
});
}

#[test]
fn elf64_symbol_matching_handles_empty_needle_exact_mode_and_truncated_strtab() {
rt::testing::check(|| {
let mut st: ByteSink = ByteSink::new();
st.push_u8(0);
let more_off: u32 = st.len() as u32;
st.push_bytes(b"exact_hit_more");
st.push_u8(0);
let hit_off: u32 = st.len() as u32;
st.push_bytes(b"exact_hit");
st.push_u8(0);
let pad_off: u32 = st.len() as u32;
repeat_byte(&mut st, 0x61, 9000);
let mut syms: ByteSink = ByteSink::new();
pmiss_sym(&mut syms, pad_off, PMISS_FUNC, 0x1000, 1);
pmiss_sym(&mut syms, more_off, PMISS_FUNC, 0x1001, 1);
pmiss_sym(&mut syms, 0, PMISS_OBJ, 0x1002, 1);
pmiss_sym(&mut syms, hit_off, PMISS_OBJ, 0x1003, 1);
pmiss_sym(&mut syms, hit_off, PMISS_FUNC, 0x1004, 1);
let mut k: u64 = 5;
while k < 64 {
pmiss_sym(&mut syms, pad_off, PMISS_FUNC, 0x1000 + k, 1);
k += 1;
}
let fx: PmissFixture = pmiss_fixture(st.view(), syms.view(), 0x7A);
assert!(elf64_symbol_vaddr_matching(&fx.bytes, &fx.file, "", false) == Some((0x1000, 1)));
assert!(elf64_symbol_vaddr_matching(&fx.bytes, &fx.file, "", true) == Some((0x1002, 1)));
assert!(elf64_symbol_vaddr_matching(&fx.bytes, &fx.file, "exact_hit", true) == Some((0x1004, 1)));
assert!(elf64_symbol_vaddr_matching(&fx.bytes, &fx.file, "exact_hit", false) == Some((0x1001, 1)));
assert!(elf64_symbol_vaddr_matching(&fx.bytes, &fx.file, "exact_hit_more", true) == Some((0x1001, 1)));
assert!(matches!(elf64_symbol_vaddr_matching(&fx.bytes, &fx.file, "exact\0hit", false), None));
// Truncated strtab: sh_size = 10000 while only 10 bytes remain at EOF; name_off == st_len matches "".
let mut t_img: ByteSink = ByteSink::new();
let mut t_syms: ByteSink = ByteSink::new();
pmiss_sym(&mut t_syms, 10, PMISS_FUNC, 0x1100, 3);
t_img.push_bytes(t_syms.view());
let t_st_off: u64 = t_img.len();
repeat_byte(&mut t_img, 0x61, 10);
let z: Shdr = Shdr { sh_name: 0, sh_type: 0, sh_flags: 0, sh_addr: 0, sh_offset: 0, sh_size: 0, sh_link: 0, sh_info: 0, sh_addralign: 0, sh_entsize: 0 };
let s_str: Shdr = Shdr { sh_name: 0, sh_type: 3, sh_flags: 0, sh_addr: 0, sh_offset: t_st_off, sh_size: 10000, sh_link: 0, sh_info: 0, sh_addralign: 1, sh_entsize: 0 };
let s_sym: Shdr = Shdr { sh_name: 0, sh_type: SHT_SYMTAB, sh_flags: 0, sh_addr: 0, sh_offset: 0, sh_size: t_syms.len(), sh_link: 1, sh_info: 0, sh_addralign: 8, sh_entsize: 24 };
let t_file: Elf64File = Elf64File { ehdr: pmiss_ehdr(3), phdrs: Vec::new(), shdrs: vec![z, s_str, s_sym] };
assert!(elf64_symbol_vaddr_matching(t_img.view(), &t_file, "", false) == Some((0x1100, 3)));
assert!(elf64_symbol_vaddr_matching(t_img.view(), &t_file, "", true) == Some((0x1100, 3)));
assert!(matches!(elf64_symbol_vaddr_matching(t_img.view(), &t_file, "a", false), None));
Ok(())
});
}

#[test]
fn elf64_symbol_matching_preserves_invalid_utf8_and_fffd_suffix_semantics() {
rt::testing::check(|| {
// Slicing into a valid 4-byte UTF-8 sequence turns a non-matching string into a U+FFFD hit.
let mut st_valid: ByteSink = ByteSink::new();
st_valid.push_bytes(b"\xF0\x9F\x98\x80");
repeat_byte(&mut st_valid, 0x61, 8500);
let mut syms_valid: ByteSink = ByteSink::new();
let mut k: u64 = 0;
while k < 62 {
pmiss_sym(&mut syms_valid, 0, PMISS_FUNC, 0x1000 + k, 4);
k += 1;
}
pmiss_sym(&mut syms_valid, 1, PMISS_FUNC, 0x5000, 4);
pmiss_sym(&mut syms_valid, 0, PMISS_FUNC, 0x5001, 4);
let fx_valid: PmissFixture = pmiss_fixture(st_valid.view(), syms_valid.view(), 0x61);
assert!(elf64_symbol_vaddr_matching(&fx_valid.bytes, &fx_valid.file, "\u{FFFD}", false) == Some((0x5000, 4)));
assert!(matches!(elf64_symbol_vaddr_matching(&fx_valid.bytes, &fx_valid.file, "\u{FFFD}", true), None));
// Lone 0xFF byte: suffix past 0xFF misses U+FFFD, while offset 0 hits.
let mut st_bad: ByteSink = ByteSink::new();
repeat_byte(&mut st_bad, 0x61, 4500);
st_bad.push_u8(0xFF);
repeat_byte(&mut st_bad, 0x61, 4500);
let mut syms_bad: ByteSink = ByteSink::new();
let mut m: u64 = 0;
while m < 62 {
pmiss_sym(&mut syms_bad, 4501, PMISS_FUNC, 0x1000 + m, 8);
m += 1;
}
pmiss_sym(&mut syms_bad, 0, PMISS_FUNC, 0x5100, 8);
pmiss_sym(&mut syms_bad, 4501, PMISS_FUNC, 0x5101, 8);
let fx_bad: PmissFixture = pmiss_fixture(st_bad.view(), syms_bad.view(), 0x61);
assert!(elf64_symbol_vaddr_matching(&fx_bad.bytes, &fx_bad.file, "\u{FFFD}", false) == Some((0x5100, 8)));
assert!(matches!(elf64_symbol_vaddr_matching(&fx_bad.bytes, &fx_bad.file, "z", false), None));
// Multi-byte valid UTF-8 needle straddling miss_lo when !has_fffd.
let mut st_mb: ByteSink = ByteSink::new();
repeat_byte(&mut st_mb, 0x61, 8500);
st_mb.push_bytes(b"\xC3\xA9");
let mut syms_mb: ByteSink = ByteSink::new();
let mut n: u64 = 0;
while n < 63 {
pmiss_sym(&mut syms_mb, 8501, PMISS_FUNC, 0x1000 + n, 2);
n += 1;
}
pmiss_sym(&mut syms_mb, 8500, PMISS_FUNC, 0x5200, 2);
let fx_mb: PmissFixture = pmiss_fixture(st_mb.view(), syms_mb.view(), 0x61);
assert!(elf64_symbol_vaddr_matching(&fx_mb.bytes, &fx_mb.file, "\u{00E9}", false) == Some((0x5200, 2)));
// Invalid 0xFF byte followed by an ASCII hit when !has_fffd.
let mut st_mix: ByteSink = ByteSink::new();
repeat_byte(&mut st_mix, 0x61, 4000);
st_mix.push_u8(0xFF);
repeat_byte(&mut st_mix, 0x61, 4500);
st_mix.push_u8(0x7A);
let mut syms_mix: ByteSink = ByteSink::new();
pmiss_sym(&mut syms_mix, 4000, PMISS_FUNC, 0x5300, 1);
let fx_mix: PmissFixture = pmiss_fixture(st_mix.view(), syms_mix.view(), 0x61);
assert!(elf64_symbol_vaddr_matching(&fx_mix.bytes, &fx_mix.file, "z", false) == Some((0x5300, 1)));
Ok(())
});
}

#[test]
fn elf64_symbol_matching_caches_disjoint_miss_windows_across_alternating_segments() {
rt::testing::check(|| {
let seg: PmissSegmented = pmiss_build_segmented();
// Ascending alternating offsets across seg0 and seg1 (count = 64).
let mut syms_asc: ByteSink = ByteSink::new();
let mut k: u64 = 0;
while k < 40 {
let delta: u32 = (k >> 1u64) as u32;
let off: u32 = if (k & 1) == 0 {
delta
} else {
seg.seg1 + delta
};
pmiss_sym(&mut syms_asc, off, PMISS_FUNC, 0x1000 + k, 4);
k += 1;
}
pmiss_sym(&mut syms_asc, seg.uniq_off + 1, PMISS_FUNC, 0x6001, 4);
pmiss_sym(&mut syms_asc, seg.uniq_off, PMISS_FUNC, 0x6002, 4);
pmiss_sym(&mut syms_asc, seg.seg2, PMISS_FUNC, 0x6003, 4);
pmiss_sym(&mut syms_asc, seg.dup1_off + 1, PMISS_FUNC, 0x6004, 3);
pmiss_sym(&mut syms_asc, seg.seg3, PMISS_FUNC, 0x6005, 3);
pmiss_sym(&mut syms_asc, seg.dup2_off, PMISS_FUNC, 0x6006, 3);
let mut p: u64 = 46;
while p < 64 {
pmiss_sym(&mut syms_asc, 0, PMISS_FUNC, 0x1000 + p, 4);
p += 1;
}
let fx_asc: PmissFixture = pmiss_fixture(&seg.st, syms_asc.view(), 0x7A);
assert!(matches!(elf64_symbol_vaddr_matching(&fx_asc.bytes, &fx_asc.file, "absent", false), None));
assert!(elf64_symbol_vaddr_matching(&fx_asc.bytes, &fx_asc.file, "uniq", false) == Some((0x6002, 4)));
assert!(elf64_symbol_vaddr_matching(&fx_asc.bytes, &fx_asc.file, "dup", false) == Some((0x6005, 3)));
// Descending alternating offsets across seg0 and seg1 (count < 64) exercise in-place left extension.
let mut syms_desc: ByteSink = ByteSink::new();
let mut d: u64 = 0;
while d < 20 {
let delta: u32 = (3900 - (d >> 1u64) * 10) as u32;
let off: u32 = if (d & 1) == 0 {
delta
} else {
seg.seg1 + delta
};
pmiss_sym(&mut syms_desc, off, PMISS_FUNC, 0x1100 + d, 4);
d += 1;
}
pmiss_sym(&mut syms_desc, seg.uniq_off + 1, PMISS_FUNC, 0x6101, 4);
pmiss_sym(&mut syms_desc, seg.uniq_off, PMISS_FUNC, 0x6102, 4);
pmiss_sym(&mut syms_desc, seg.dup1_off + 1, PMISS_FUNC, 0x6103, 3);
pmiss_sym(&mut syms_desc, seg.dup2_off, PMISS_FUNC, 0x6104, 3);
let fx_desc: PmissFixture = pmiss_fixture(&seg.st, syms_desc.view(), 0x7A);
assert!(matches!(elf64_symbol_vaddr_matching(&fx_desc.bytes, &fx_desc.file, "absent", false), None));
assert!(elf64_symbol_vaddr_matching(&fx_desc.bytes, &fx_desc.file, "uniq", false) == Some((0x6102, 4)));
assert!(elf64_symbol_vaddr_matching(&fx_desc.bytes, &fx_desc.file, "dup", false) == Some((0x6104, 3)));
// Immediate hit right after a single long miss (populates only the hot miss window).
let mut syms_imm: ByteSink = ByteSink::new();
pmiss_sym(&mut syms_imm, 0, PMISS_FUNC, 0x6200, 4);
pmiss_sym(&mut syms_imm, seg.uniq_off, PMISS_FUNC, 0x6201, 4);
let fx_imm: PmissFixture = pmiss_fixture(&seg.st, syms_imm.view(), 0x7A);
assert!(elf64_symbol_vaddr_matching(&fx_imm.bytes, &fx_imm.file, "uniq", false) == Some((0x6201, 4)));
// Identical alternating long-segment offsets (count < 64) hit cached miss windows without dropping hits.
let mut syms_rep: ByteSink = ByteSink::new();
let mut r: u64 = 0;
while r < 20 {
let off: u32 = if (r & 1) == 0 {
0
} else {
seg.seg1
};
pmiss_sym(&mut syms_rep, off, PMISS_FUNC, 0x1000 + r, 4);
r += 1;
}
pmiss_sym(&mut syms_rep, seg.seg2, PMISS_FUNC, 0x6300, 4);
let fx_rep: PmissFixture = pmiss_fixture(&seg.st, syms_rep.view(), 0x7A);
assert!(elf64_symbol_vaddr_matching(&fx_rep.bytes, &fx_rep.file, "uniq", false) == Some((0x6300, 4)));
assert!(matches!(elf64_symbol_vaddr_matching(&fx_rep.bytes, &fx_rep.file, "absent", false), None));
Ok(())
});
}

#[test]
fn elf64_symbol_matching_matches_accurately_before_needle_heavy_tails_for_small_counts() {
rt::testing::check(|| {
// `\0B\0C\0A...\0` with a long repeated-needle tail: misses when only B and C are referenced, hits when a tail symbol is added.
let mut st_rep: ByteSink = ByteSink::new();
st_rep.push_u8(0);
let b_off: u32 = st_rep.len() as u32;
repeat_byte(&mut st_rep, 0x62, 4096);
st_rep.push_u8(0);
let c_off: u32 = st_rep.len() as u32;
repeat_byte(&mut st_rep, 0x63, 4096);
st_rep.push_u8(0);
let a_off: u32 = st_rep.len() as u32;
repeat_byte(&mut st_rep, 0x61, 16384);
st_rep.push_u8(0);
let mut syms_rep_miss: ByteSink = ByteSink::new();
let mut syms_rep_hit: ByteSink = ByteSink::new();
let mut k: u64 = 0;
while k < 16 {
let delta: u32 = (k >> 1u64) as u32;
let off: u32 = if (k & 1) == 0 {
b_off + delta
} else {
c_off + delta
};
pmiss_sym(&mut syms_rep_miss, off, PMISS_FUNC, 0x1000 + k, 4);
pmiss_sym(&mut syms_rep_hit, off, PMISS_FUNC, 0x1000 + k, 4);
k += 1;
}
pmiss_sym(&mut syms_rep_hit, a_off + 16382, PMISS_FUNC, 0x7000, 2);
let fx_rep_miss: PmissFixture = pmiss_fixture(st_rep.view(), syms_rep_miss.view(), 0x7A);
assert!(matches!(elf64_symbol_vaddr_matching(&fx_rep_miss.bytes, &fx_rep_miss.file, "a", false), None));
assert!(matches!(elf64_symbol_vaddr_matching(&fx_rep_miss.bytes, &fx_rep_miss.file, "aa", false), None));
let fx_rep_hit: PmissFixture = pmiss_fixture(st_rep.view(), syms_rep_hit.view(), 0x7A);
assert!(elf64_symbol_vaddr_matching(&fx_rep_hit.bytes, &fx_rep_hit.file, "aa", false) == Some((0x7000, 2)));
// `\0B\0C\0` followed by many `a\0` entries (count < 64): misses when only B and C are referenced, hits when the final entry is added.
let mut st_pairs: ByteSink = ByteSink::new();
st_pairs.push_u8(0);
let pb_off: u32 = st_pairs.len() as u32;
repeat_byte(&mut st_pairs, 0x62, 4096);
st_pairs.push_u8(0);
let pc_off: u32 = st_pairs.len() as u32;
repeat_byte(&mut st_pairs, 0x63, 4096);
st_pairs.push_u8(0);
let mut i: u64 = 0;
let mut last_a_off: u32 = 0;
while i < 8192 {
last_a_off = st_pairs.len() as u32;
st_pairs.push_u8(0x61);
st_pairs.push_u8(0);
i += 1;
}
let mut syms_p_miss: ByteSink = ByteSink::new();
let mut syms_p_hit: ByteSink = ByteSink::new();
let mut m: u64 = 0;
while m < 16 {
let delta: u32 = (m >> 1u64) as u32;
let off: u32 = if (m & 1) == 0 {
pb_off + delta
} else {
pc_off + delta
};
pmiss_sym(&mut syms_p_miss, off, PMISS_FUNC, 0x2000 + m, 4);
pmiss_sym(&mut syms_p_hit, off, PMISS_FUNC, 0x2000 + m, 4);
m += 1;
}
pmiss_sym(&mut syms_p_hit, last_a_off, PMISS_FUNC, 0x7100, 1);
let fx_p_miss: PmissFixture = pmiss_fixture(st_pairs.view(), syms_p_miss.view(), 0x7A);
assert!(matches!(elf64_symbol_vaddr_matching(&fx_p_miss.bytes, &fx_p_miss.file, "a", false), None));
let fx_p_hit: PmissFixture = pmiss_fixture(st_pairs.view(), syms_p_hit.view(), 0x7A);
assert!(elf64_symbol_vaddr_matching(&fx_p_hit.bytes, &fx_p_hit.file, "a", false) == Some((0x7100, 1)));
Ok(())
});
}

#[test]
fn elf64_symbol_matching_keeps_second_table_and_fallback_across_skip_tab() {
rt::testing::check(|| {
let mut st_long: ByteSink = ByteSink::new();
repeat_byte(&mut st_long, 0x61, 9000);
let mut syms_long: ByteSink = ByteSink::new();
let mut k: u64 = 0;
while k < 64 {
pmiss_sym(&mut syms_long, 0, PMISS_FUNC, 0x1000 + k, 8);
k += 1;
}
let mut st_hit: ByteSink = ByteSink::new();
st_hit.push_u8(0);
st_hit.push_bytes(b"target_fn");
st_hit.push_u8(0);
let mut syms_fn: ByteSink = ByteSink::new();
pmiss_sym(&mut syms_fn, 1, PMISS_FUNC, 0x7000, 16);
let mut syms_obj: ByteSink = ByteSink::new();
pmiss_sym(&mut syms_obj, 1, PMISS_OBJ, 0x7100, 8);
// Skipping .symtab via skip_tab must still scan .dynsym.
let fx_next: PmissFixture = pmiss_two_tables(st_long.view(), syms_long.view(), st_hit.view(), syms_fn.view(), 0x7A);
assert!(elf64_symbol_vaddr_matching(&fx_next.bytes, &fx_next.file, "target", false) == Some((0x7000, 16)));
// Skipping .dynsym via skip_tab must preserve an earlier STT_OBJECT fallback from .symtab.
let fx_fb: PmissFixture = pmiss_two_tables(st_hit.view(), syms_obj.view(), st_long.view(), syms_long.view(), 0x7A);
assert!(elf64_symbol_vaddr_matching(&fx_fb.bytes, &fx_fb.file, "target", false) == Some((0x7100, 8)));
// STT_FUNC wins over an earlier STT_OBJECT after alternating misses populate miss windows.
let seg: PmissSegmented = pmiss_build_segmented();
let mut syms_pref: ByteSink = ByteSink::new();
pmiss_sym(&mut syms_pref, seg.uniq_off, PMISS_OBJ, 0x7200, 4);
let mut m: u64 = 0;
while m < 20 {
let delta: u32 = (m >> 1u64) as u32;
let off: u32 = if (m & 1) == 0 {
delta
} else {
seg.seg1 + delta
};
pmiss_sym(&mut syms_pref, off, PMISS_FUNC, 0x1000 + m, 4);
m += 1;
}
pmiss_sym(&mut syms_pref, seg.uniq_off, PMISS_FUNC, 0x7300, 12);
let fx_pref: PmissFixture = pmiss_fixture(&seg.st, syms_pref.view(), 0x7A);
assert!(elf64_symbol_vaddr_matching(&fx_pref.bytes, &fx_pref.file, "uniq", false) == Some((0x7300, 12)));
Ok(())
});
}

#[test]
fn elf64_symbol_matching_memoizes_sub_min_seg_misses_and_inserts_out_of_order_windows() {
rt::testing::check(|| {
// st_len = 24594 (>= 24576), so min_seg = st_len >> 8 = 96 (> 64); count < 64 skips prescan.
let mut st_sm: ByteSink = ByteSink::new();
let hot_off: u32 = 0;
repeat_byte(&mut st_sm, 0x61, 24000);
st_sm.push_u8(0);
let sub_off: u32 = st_sm.len() as u32;
repeat_byte(&mut st_sm, 0x62, 80);
st_sm.push_u8(0);
let pad_off: u32 = st_sm.len() as u32;
repeat_byte(&mut st_sm, 0x63, 500);
st_sm.push_u8(0);
let hit_off: u32 = st_sm.len() as u32;
st_sm.push_bytes(b"target_hit");
st_sm.push_u8(0);
let mut syms_sm: ByteSink = ByteSink::new();
pmiss_sym(&mut syms_sm, hot_off, PMISS_FUNC, 0x8000, 4);
// Repeated 80-byte misses (64 <= 80 < 96) populate and hit seen_miss before mw is created.
let mut r: u64 = 0;
while r < 4 {
pmiss_sym(&mut syms_sm, sub_off, PMISS_FUNC, 0x8010 + r, 4);
r += 1;
}
// Second long segment (>= 96) promotes both hot and pad into mw; 79-byte suffix hits seen_miss.
pmiss_sym(&mut syms_sm, pad_off, PMISS_FUNC, 0x8020, 4);
let mut s: u64 = 0;
while s < 4 {
pmiss_sym(&mut syms_sm, sub_off + 1, PMISS_FUNC, 0x8030 + s, 4);
s += 1;
}
pmiss_sym(&mut syms_sm, sub_off, PMISS_FUNC, 0x8040, 4);
pmiss_sym(&mut syms_sm, hit_off, PMISS_FUNC, 0x8100, 10);
let fx_sm: PmissFixture = pmiss_fixture(st_sm.view(), syms_sm.view(), 0x7A);
assert!(elf64_symbol_vaddr_matching(&fx_sm.bytes, &fx_sm.file, "target_hit", false) == Some((0x8100, 10)));
assert!(matches!(elf64_symbol_vaddr_matching(&fx_sm.bytes, &fx_sm.file, "absent", false), None));
// Three disjoint 3000-byte miss segments followed by one matching symbol.
let mut st_ord: ByteSink = ByteSink::new();
let lo_off: u32 = 0;
repeat_byte(&mut st_ord, 0x61, 3000);
st_ord.push_u8(0);
let mid_off: u32 = st_ord.len() as u32;
repeat_byte(&mut st_ord, 0x62, 3000);
st_ord.push_u8(0);
let hi_off: u32 = st_ord.len() as u32;
repeat_byte(&mut st_ord, 0x63, 3000);
st_ord.push_u8(0);
let ord_hit: u32 = st_ord.len() as u32;
st_ord.push_bytes(b"found3");
st_ord.push_u8(0);
// Middle, high, low order inserts low at index 0 (shifting both existing windows).
let mut syms_mhl: ByteSink = ByteSink::new();
pmiss_sym(&mut syms_mhl, mid_off, PMISS_FUNC, 0x8110, 4);
pmiss_sym(&mut syms_mhl, hi_off, PMISS_FUNC, 0x8111, 4);
pmiss_sym(&mut syms_mhl, lo_off, PMISS_FUNC, 0x8112, 4);
pmiss_sym(&mut syms_mhl, mid_off + 10, PMISS_FUNC, 0x8113, 4);
pmiss_sym(&mut syms_mhl, hi_off + 10, PMISS_FUNC, 0x8114, 4);
pmiss_sym(&mut syms_mhl, lo_off + 10, PMISS_FUNC, 0x8115, 4);
pmiss_sym(&mut syms_mhl, ord_hit, PMISS_FUNC, 0x8200, 6);
let fx_mhl: PmissFixture = pmiss_fixture(st_ord.view(), syms_mhl.view(), 0x7A);
assert!(elf64_symbol_vaddr_matching(&fx_mhl.bytes, &fx_mhl.file, "found3", false) == Some((0x8200, 6)));
assert!(matches!(elf64_symbol_vaddr_matching(&fx_mhl.bytes, &fx_mhl.file, "absent", false), None));
// High, low, middle order promotes with pos < miss_lo, then inserts middle at index 1.
let mut syms_hlm: ByteSink = ByteSink::new();
pmiss_sym(&mut syms_hlm, hi_off, PMISS_FUNC, 0x8120, 4);
pmiss_sym(&mut syms_hlm, lo_off, PMISS_FUNC, 0x8121, 4);
pmiss_sym(&mut syms_hlm, mid_off, PMISS_FUNC, 0x8122, 4);
pmiss_sym(&mut syms_hlm, lo_off + 5, PMISS_FUNC, 0x8123, 4);
pmiss_sym(&mut syms_hlm, mid_off + 5, PMISS_FUNC, 0x8124, 4);
pmiss_sym(&mut syms_hlm, hi_off + 5, PMISS_FUNC, 0x8125, 4);
pmiss_sym(&mut syms_hlm, ord_hit, PMISS_FUNC, 0x8300, 6);
let fx_hlm: PmissFixture = pmiss_fixture(st_ord.view(), syms_hlm.view(), 0x7A);
assert!(elf64_symbol_vaddr_matching(&fx_hlm.bytes, &fx_hlm.file, "found3", false) == Some((0x8300, 6)));
assert!(matches!(elf64_symbol_vaddr_matching(&fx_hlm.bytes, &fx_hlm.file, "absent", false), None));
Ok(())
});
}

#[test]
fn prescan_elf64_strtab_handles_overlapping_periodic_matches_in_linear_time() {
rt::testing::check(|| {
let raw: Vec<u8> = vec![b'a'; 65_536];
let nb: Vec<u8> = vec![b'a'; 32_768];
let mut spans: Vec<(u64, u64)> = Vec::new();
let idx: Elf64StrtabIndex = prescan_elf64_strtab(&raw, 0, raw.len() as u64, &nb, false, &mut spans);
assert!(idx.use_spans && spans.len() == 1 && spans[0].0 == 0 && spans[0].1 == 32_768);
// Multi-segment overlapping pattern with partial border ("aba" in "xxababa\0yyabababa\0zzaba").
let s2: &[u8] = b"xxababa\0yyabababa\0zzaba";
let mut sp2: Vec<(u64, u64)> = Vec::new();
let idx2: Elf64StrtabIndex = prescan_elf64_strtab(s2, 0, s2.len() as u64, b"aba", false, &mut sp2);
assert!(idx2.use_spans && sp2.len() == 3);
assert!(sp2[0].0 == 0 && sp2[0].1 == 4);
assert!(sp2[1].0 == 8 && sp2[1].1 == 14);
assert!(sp2[2].0 == 18 && sp2[2].1 == 20);
Ok(())
});
}

pub(crate) fn ps_put_u16(b: &mut Vec<u8>, v: u16) {
b.push((v & 0xff) as u8);
b.push((v >> 8u16) as u8);
}

pub(crate) fn ps_put_u32(b: &mut Vec<u8>, v: u32) {
ps_put_u16(b, (v & 0xffff) as u16);
ps_put_u16(b, (v >> 16u32) as u16);
}

pub(crate) fn ps_put_u64(b: &mut Vec<u8>, v: u64) {
ps_put_u32(b, (v & 0xffff_ffff) as u32);
ps_put_u32(b, (v >> 32u64) as u32);
}

#[test]
fn elf64_symbol_vaddr_matching_escalates_to_prescan_elf64_strtab_once_scanned_bytes_reach_st_len() {
rt::testing::check(|| {
// count = 256, st_len = 40_000 (> 256 * 128 = 32_768) so upfront prescan is skipped.
// Backward-stepping name_off values over all-'a' strtab trigger scanned >= st_len mid-loop.
let sym_cnt: u64 = 256;
let sym_sz: u64 = sym_cnt * 24;
let str_sz: u64 = 40_000;
let sym_off: u64 = 256;
let str_off: u64 = sym_off + sym_sz;
let mut img: Vec<u8> = Vec::<u8>::with_capacity((str_off + str_sz) as usize);
img.extend_from_slice(&[0x7f, b'E', b'L', b'F', 2, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
ps_put_u16(&mut img, 2);
ps_put_u16(&mut img, 62);
ps_put_u32(&mut img, 1);
ps_put_u64(&mut img, 0);
ps_put_u64(&mut img, 0);
ps_put_u64(&mut img, 64);
ps_put_u32(&mut img, 0);
ps_put_u16(&mut img, 64);
ps_put_u16(&mut img, 56);
ps_put_u16(&mut img, 0);
ps_put_u16(&mut img, 64);
ps_put_u16(&mut img, 3);
ps_put_u16(&mut img, 0);
for _ in 0u64..64 {
img.push(0);
}
ps_put_u32(&mut img, 0);
ps_put_u32(&mut img, 2);
ps_put_u64(&mut img, 0);
ps_put_u64(&mut img, 0);
ps_put_u64(&mut img, sym_off);
ps_put_u64(&mut img, sym_sz);
ps_put_u32(&mut img, 2);
ps_put_u32(&mut img, 1);
ps_put_u64(&mut img, 8);
ps_put_u64(&mut img, 24);
ps_put_u32(&mut img, 0);
ps_put_u32(&mut img, 3);
ps_put_u64(&mut img, 0);
ps_put_u64(&mut img, 0);
ps_put_u64(&mut img, str_off);
ps_put_u64(&mut img, str_sz);
ps_put_u32(&mut img, 0);
ps_put_u32(&mut img, 0);
ps_put_u64(&mut img, 1);
ps_put_u64(&mut img, 0);
for i in 0u64..sym_cnt {
let off: u32 = if i == 255 {
100
} else {
(10_000 - i) as u32
};
ps_put_u32(&mut img, off);
img.push(0x12);
img.push(0);
ps_put_u16(&mut img, 1);
ps_put_u64(&mut img, 0x2000 + i);
ps_put_u64(&mut img, 8);
}
for _ in 0u64..str_sz {
img.push(b'a');
}
let v = &img[..];
let file: Elf64File = match parse_elf64(v) { Some(v) => v, None => (return Err(TestError::Bad.into())) };
// Miss needle: escalates to prescan -> skip_tab -> None.
let miss: Str = rt::str_concat(&rt::text::repeat("a", 8_000), "ba");
assert!(matches!(elf64_symbol_vaddr_matching(v, &file, &miss, false), None));
// Helper: set a NUL at str_off + 20_000 so symbols 0..254 (name_off 10_000..9_746) miss and
// escalate at i = 4 (scanned = 44_012 >= 40_000), while symbol 255 sits past the NUL barrier.
let mut img2: Vec<u8> = rt::clone_vec(&img);
img2[(str_off + 20_000) as usize] = 0;
img2[(str_off + 39_000) as usize] = b'Z';
img2[(str_off + 39_001) as usize] = b'Z';
img2[(str_off + 39_002) as usize] = b'Z';
let s255: u64 = sym_off + 255 * 24;
let o_u: u32 = 30_000;
img2[s255 as usize] = (o_u & 0xff) as u8;
img2[(s255 + 1) as usize] = ((o_u >> 8u32) & 0xff) as u8;
let hit_needle: Str = rt::str_concat(&rt::text::repeat("a", 8_000), "ZZZ");
let v2 = &img2[..];
let file2: Elf64File = match parse_elf64(v2) { Some(v) => v, None => (return Err(TestError::Bad.into())) };
assert!(elf64_symbol_vaddr_matching(v2, &file2, &hit_needle, false) == Some((0x2000 + 255, 8)));
// Multi-match span hit after escalation: two NUL-separated segments [20_001..30_000) and [30_001..40_000).
let mut img3: Vec<u8> = rt::clone_vec(&img2);
img3[(str_off + 29_000) as usize] = b'Z';
img3[(str_off + 29_001) as usize] = b'Z';
img3[(str_off + 29_002) as usize] = b'Z';
img3[(str_off + 30_000) as usize] = 0;
let o_m: u32 = 30_500;
img3[s255 as usize] = (o_m & 0xff) as u8;
img3[(s255 + 1) as usize] = ((o_m >> 8u32) & 0xff) as u8;
let v3 = &img3[..];
let file3: Elf64File = match parse_elf64(v3) { Some(v) => v, None => (return Err(TestError::Bad.into())) };
assert!(elf64_symbol_vaddr_matching(v3, &file3, &hit_needle, false) == Some((0x2000 + 255, 8)));
Ok(())
});
}
