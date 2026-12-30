//! `pkg/binfmt/pe_rva_tests.blood`.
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
use crate::tests_patch_miss::*;
#[allow(unused_imports)]
use crate::tests_patch::*;
#[allow(unused_imports)]
use crate::tests_x86_isa_scan::*;

pub(crate) fn pe_rva_test_header(nsecs: u64) -> PeHeader {
PeHeader { machine: PE_MACHINE_AMD64, number_of_sections: nsecs as u16, time_date_stamp: 0, pointer_to_symbol_table: 0, number_of_symbols: 0, size_of_optional_header: 240, characteristics: 0, magic: PE32_PLUS_MAGIC, pe32_plus: true, address_of_entry_point: 0, image_base: 0x1_4000_0000, section_alignment: 0x1000, file_alignment: 0x200, size_of_image: 0, size_of_headers: 0x200, checksum: 0, subsystem: 3, dll_characteristics: 0, number_of_rva_and_sizes: 16, dirs_offset: 0 }
}

pub(crate) fn pe_rva_test_sec(va: u32, vsz: u32, raw: u32, rsz: u32) -> PeSection {
PeSection { name: [0u8; 8], virtual_size: vsz, virtual_address: va, size_of_raw_data: rsz, pointer_to_raw_data: raw, pointer_to_relocations: 0, pointer_to_linenumbers: 0, number_of_relocations: 0, number_of_linenumbers: 0, characteristics: PE_SCN_MEM_READ }
}

pub(crate) fn pe_rva_test_file(sections: Vec<PeSection>, file_len: u64, header_limit: u64, import_rva: u32, import_size: u32) -> PeFile {
let nsecs: u64 = sections.len() as u64;
PeFile { header: pe_rva_test_header(nsecs), sections, import_rva, import_size, export_rva: 0, export_size: 0, file_len, header_limit }
}

/// Brute-force reference directly over `section_for_rva`, mirroring `rva_to_offset`.
pub(crate) fn pe_rva_brute(file: &PeFile, rva: u32) -> Option<u64> {
let r: u64 = rva as u64;
if r < file.header_limit && r < file.file_len {
return Some(r);
}
let sec: PeSection = section_for_rva(file, rva)?;
let delta: u64 = r - sec.virtual_address as u64;
if delta >= sec.size_of_raw_data as u64 {
return None;
}
let off: u64 = checked_add(sec.pointer_to_raw_data as u64, delta)?;
if off >= file.file_len {
return None;
}
Some(off)
}

pub(crate) fn pe_rva_spans_disjoint(spans: &[PeRvaSpan]) -> bool {
for i in 0u64..spans.len() as u64 {
if spans[i as usize].mapped == 0 {
return false;
}
if i > 0 {
let prev: PeRvaSpan = spans[(i - 1) as usize];
if prev.va >= spans[i as usize].va {
return false;
}
if prev.va + prev.mapped > spans[i as usize].va {
return false;
}
}
}
true
}

pub(crate) fn pe_rva_push_probe(probes: &mut Vec<u32>, v: u64) {
if v <= 0xFFFF_FFFF {
probes.push(v as u32);
}
}

pub(crate) fn pe_rva_push_bounds(probes: &mut Vec<u32>, at: u64) {
if at > 0 {
pe_rva_push_probe(probes, at - 1);
}
pe_rva_push_probe(probes, at);
if at < 0xFFFF_FFFF {
pe_rva_push_probe(probes, at + 1);
}
}

pub(crate) fn pe_rva_parity(file: &PeFile, probes: &[u32]) -> bool {
let spans: Vec<PeRvaSpan> = build_sorted_pe_sections(file);
if !pe_rva_spans_disjoint(&spans) {
return false;
}
let mut slot: PeRvaSlot = make_pe_rva_slot(file);
let n: u64 = probes.len() as u64;
// Forward pass (plus immediate repeat to exercise 1-slot cache hits).
for i in 0u64..n {
let rva: u32 = probes[i as usize];
let want: Option<u64> = pe_rva_brute(file, rva);
if rva_to_offset_cached(file, &spans, &mut slot, rva) != want {
return false;
}
if rva_to_offset_cached(file, &spans, &mut slot, rva) != want {
return false;
}
}
// Reverse pass (exercises backward transitions across split sub-intervals).
let mut k: u64 = n;
while k > 0 {
k -= 1;
let rva: u32 = probes[k as usize];
let want: Option<u64> = pe_rva_brute(file, rva);
if rva_to_offset_cached(file, &spans, &mut slot, rva) != want {
return false;
}
}
// Fresh-slot pass (exercises cold cache misses).
for i in 0u64..n {
let rva: u32 = probes[i as usize];
let mut fresh: PeRvaSlot = make_pe_rva_slot(file);
if rva_to_offset_cached(file, &spans, &mut fresh, rva) != pe_rva_brute(file, rva) {
return false;
}
}
true
}

pub(crate) fn pe_rva_random_trial() -> bool {
let n: u64 = rt::testing::Gen::range(10, 24);
let file_len: u64 = 0x2_0000;
let mut secs: Vec<PeSection> = Vec::with_capacity(n as usize);
let mut probes: Vec<u32> = Vec::new();
pe_rva_push_probe(&mut probes, 0);
pe_rva_push_probe(&mut probes, 0xFF);
pe_rva_push_probe(&mut probes, 0x100);
for _ in 0u64..n {
let va: u64 = 0x1000 + rt::testing::Gen::below(64) * 0x100;
let vsz_kind: u64 = rt::testing::Gen::below(6);
let vsz: u64 = if vsz_kind == 0 {
0
} else {
(1 + rt::testing::Gen::below(16)) * 0x100
};
let rsz_kind: u64 = rt::testing::Gen::below(5);
let rsz: u64 = if rsz_kind == 0 {
0
} else {
(1 + rt::testing::Gen::below(16)) * 0x100
};
let raw_kind: u64 = rt::testing::Gen::below(8);
let raw: u64 = if raw_kind == 0 {
file_len + 0x200
} else if raw_kind == 1 {
file_len - 0x180
} else {
0x200 + rt::testing::Gen::below(256) * 0x100
};
secs.push(pe_rva_test_sec(va as u32, vsz as u32, raw as u32, rsz as u32));
let vlen: u64 = if vsz != 0 {
vsz
} else {
rsz
};
pe_rva_push_bounds(&mut probes, va);
pe_rva_push_bounds(&mut probes, va + vlen);
pe_rva_push_bounds(&mut probes, va + rsz);
}
pe_rva_push_probe(&mut probes, 0xFFFF_FFFF);
let file: PeFile = pe_rva_test_file(secs, file_len, 0x100, 0, 0);
let spans: Vec<PeRvaSpan> = build_sorted_pe_sections(&file);
if spans.len() as u64 > 2 * n {
return false;
}
pe_rva_parity(&file, &probes)
}

/// Section counts at `PE_RVA_INDEX_THRESHOLD` stay unindexed (preserving zero-allocation linear
/// lookup), while counts above it build sorted disjoint spans for both sorted and unsorted tables.
#[test]
fn pe_rva_index_handles_threshold_boundary_and_disjoint_sections() {
rt::testing::check(|| {
let mut s8_sorted: Vec<PeSection> = Vec::new();
let mut p8: Vec<u32> = vec![0, 0xFF, 0x100, 0xFFFF_FFFF];
for i in 0u64..8 {
let va: u64 = 0x1000 + i * 0x200;
s8_sorted.push(pe_rva_test_sec(va as u32, 0x100, (0x400 + i * 0x200) as u32, 0x100));
pe_rva_push_bounds(&mut p8, va);
pe_rva_push_bounds(&mut p8, va + 0x100);
}
let f8_sorted: PeFile = pe_rva_test_file(s8_sorted, 0x1_0000, 0x100, 0, 0);
assert_eq!(build_sorted_pe_sections(&f8_sorted).len() as u64, 0);
let is_lin_disjoint: bool = matches!(make_pe_rva_slot(&f8_sorted).mode, PeRvaMode::LinearDisjoint);
assert!(is_lin_disjoint);
assert!(pe_rva_parity(&f8_sorted, &p8));
let mut s8_overlap: Vec<PeSection> = Vec::new();
s8_overlap.push(pe_rva_test_sec(0x1100, 0x100, 0x5000, 0x100));
s8_overlap.push(pe_rva_test_sec(0x1000, 0x300, 0x4000, 0x300));
for i in 0u64..6 {
let va: u64 = 0x2000 + i * 0x200;
s8_overlap.push(pe_rva_test_sec(va as u32, 0x100, (0x6000 + i * 0x200) as u32, 0x100));
}
let f8_overlap: PeFile = pe_rva_test_file(s8_overlap, 0x1_0000, 0x100, 0, 0);
assert_eq!(build_sorted_pe_sections(&f8_overlap).len() as u64, 0);
let is_lin_overlap: bool = matches!(make_pe_rva_slot(&f8_overlap).mode, PeRvaMode::LinearOverlap);
assert!(is_lin_overlap);
assert!(pe_rva_parity(&f8_overlap, &[0x1000, 0x10FF, 0x1100, 0x11FF, 0x1200, 0x12FF, 0x1300]));
// 9 touching/gapped sorted sections cross the threshold and include a `virtual_size == 0` entry.
let mut s9: Vec<PeSection> = Vec::new();
let mut p9: Vec<u32> = vec![0, 0xFF, 0x100, 0xFFFF_FFFF];
for i in 0u64..9 {
let va: u64 = if i < 4 {
0x1000 + i * 0x100
} else {
0x2000 + i * 0x200
};
let vsz: u32 = if i == 2 {
0
} else {
0x100
};
s9.push(pe_rva_test_sec(va as u32, vsz, (0x1000 + i * 0x200) as u32, 0x100));
pe_rva_push_bounds(&mut p9, va);
pe_rva_push_bounds(&mut p9, va + 0x100);
}
let f9: PeFile = pe_rva_test_file(s9, 0x1_0000, 0x100, 0, 0);
assert_eq!(build_sorted_pe_sections(&f9).len() as u64, 9);
let is_indexed9: bool = matches!(make_pe_rva_slot(&f9).mode, PeRvaMode::Indexed);
assert!(is_indexed9);
assert!(pe_rva_parity(&f9, &p9));
// 10 reverse-sorted disjoint sections take the sorted non-sweep path.
let mut s10: Vec<PeSection> = Vec::new();
let mut p10: Vec<u32> = Vec::new();
let mut ri: u64 = 10;
while ri > 0 {
ri -= 1;
let va: u64 = 0x1000 + ri * 0x300;
s10.push(pe_rva_test_sec(va as u32, 0x100, (0x1000 + ri * 0x200) as u32, 0x100));
pe_rva_push_bounds(&mut p10, va);
pe_rva_push_bounds(&mut p10, va + 0x100);
}
let f10: PeFile = pe_rva_test_file(s10, 0x1_0000, 0x100, 0, 0);
assert_eq!(build_sorted_pe_sections(&f10).len() as u64, 10);
assert!(pe_rva_parity(&f10, &p10));
Ok(())
});
}

/// Overlapping sections still produce a non-empty disjoint index, earlier table indices win on
/// every overlap, and the 1-slot RVA cache clamps to the winning sub-interval boundary.
#[test]
fn pe_rva_sweep_flattens_partial_overlaps_with_first_section_precedence() {
rt::testing::check(|| {
let secs: Vec<PeSection> = vec![pe_rva_test_sec(0x1200, 0x400, 0x2_0000, 0x400), pe_rva_test_sec(0x1000, 0x800, 0x1_0000, 0x800), pe_rva_test_sec(0x2000, 0x600, 0x3_0000, 0x600), pe_rva_test_sec(0x2300, 0x600, 0x4_0000, 0x600), pe_rva_test_sec(0x3300, 0x600, 0x5_0000, 0x600), pe_rva_test_sec(0x3000, 0x600, 0x6_0000, 0x600), pe_rva_test_sec(0x4200, 0x100, 0x7_0000, 0x100), pe_rva_test_sec(0x4100, 0x300, 0x8_0000, 0x300), pe_rva_test_sec(0x4000, 0x500, 0x9_0000, 0x500), pe_rva_test_sec(0x5000, 0x100, 0xA_0000, 0x100)];
let file: PeFile = pe_rva_test_file(secs, 0x10_0000, 0x200, 0, 0);
let spans: Vec<PeRvaSpan> = build_sorted_pe_sections(&file);
assert!(!spans.is_empty());
let is_indexed: bool = matches!(make_pe_rva_slot(&file).mode, PeRvaMode::Indexed);
assert!(is_indexed);
// Caching the prefix of section 1 (`[0x1000, 0x1200)`) must stop before section 0 at `0x1200`.
let mut slot: PeRvaSlot = make_pe_rva_slot(&file);
assert!(rva_to_offset_cached(&file, &spans, &mut slot, 0x1000) == Some(0x1_0000));
assert!(slot.va == 0x1000 && slot.limit == 0x200);
assert!(rva_to_offset_cached(&file, &spans, &mut slot, 0x11FF) == Some(0x1_01FF));
assert!(rva_to_offset_cached(&file, &spans, &mut slot, 0x1200) == Some(0x2_0000));
assert!(rva_to_offset_cached(&file, &spans, &mut slot, 0x1600) == Some(0x1_0600));
let gap_after: bool = matches!(rva_to_offset_cached(&file, &spans, &mut slot, 0x1800), None);
assert!(gap_after);
assert!(rva_to_offset_cached(&file, &spans, &mut slot, 0x2300) == Some(0x3_0300));
assert!(rva_to_offset_cached(&file, &spans, &mut slot, 0x2600) == Some(0x4_0300));
assert!(rva_to_offset_cached(&file, &spans, &mut slot, 0x3300) == Some(0x5_0000));
assert!(rva_to_offset_cached(&file, &spans, &mut slot, 0x4300) == Some(0x8_0200));
assert!(rva_to_offset_cached(&file, &spans, &mut slot, 0x4400) == Some(0x9_0400));
let mut probes: Vec<u32> = vec![0, 0x1FF, 0x200, 0x1900, 0x2F00, 0x3F00, 0x4F00, 0x6000];
let cuts: [u64; 18] = [0x1000, 0x1200, 0x1600, 0x1800, 0x2000, 0x2300, 0x2600, 0x2900, 0x3000, 0x3300, 0x3600, 0x3900, 0x4000, 0x4100, 0x4200, 0x4300, 0x4400, 0x4500];
for i in 0u64..18 {
pe_rva_push_bounds(&mut probes, cuts[i as usize]);
}
assert!(pe_rva_parity(&file, &probes));
Ok(())
});
}

/// A giant section enclosing many inner sections coalesces to one span when placed first, and
/// splits into bounded disjoint slices when placed last.
#[test]
fn pe_rva_sweep_handles_giant_enclosing_section_with_many_inner_sections() {
rt::testing::check(|| {
let mut first_secs: Vec<PeSection> = Vec::with_capacity(65);
let mut first_probes: Vec<u32> = vec![0xFFF, 0x1000, 0xF_FFFF, 0x10_0000];
first_secs.push(pe_rva_test_sec(0x1000, 0xF_F000, 0x1_0000, 0xF_F000));
for i in 0u64..64 {
let va: u64 = 0x1000 + i * 0x1000;
first_secs.push(pe_rva_test_sec(va as u32, 0x1400, (0x20_0000 + i * 0x1000) as u32, 0x1400));
pe_rva_push_bounds(&mut first_probes, va);
pe_rva_push_bounds(&mut first_probes, va + 0x1400);
}
let first_file: PeFile = pe_rva_test_file(first_secs, 0x100_0000, 0x100, 0, 0);
let first_spans: Vec<PeRvaSpan> = build_sorted_pe_sections(&first_file);
assert_eq!(first_spans.len() as u64, 1);
assert!(first_spans[0].va == 0x1000 && first_spans[0].mapped == 0xF_F000 && first_spans[0].raw == 0x1_0000);
assert!(pe_rva_parity(&first_file, &first_probes));
let mut last_secs: Vec<PeSection> = Vec::with_capacity(66);
let mut last_probes: Vec<u32> = vec![0xFFF, 0x1000, 0x1800, 0xF_FFFF, 0x10_1000];
for i in 0u64..64 {
let va: u64 = 0x2000 + i * 0x2000;
last_secs.push(pe_rva_test_sec(va as u32, 0x800, (0x20_0000 + i * 0x1000) as u32, 0x800));
pe_rva_push_bounds(&mut last_probes, va);
pe_rva_push_bounds(&mut last_probes, va + 0x800);
pe_rva_push_probe(&mut last_probes, va + 0x1000);
}
// Bridge overlapping sections 0 and 1 so three layers overlap at once.
last_secs.push(pe_rva_test_sec(0x2400, 0x2400, 0x50_0000, 0x2400));
last_secs.push(pe_rva_test_sec(0x1000, 0x10_0000, 0x1_0000, 0x10_0000));
let last_file: PeFile = pe_rva_test_file(last_secs, 0x100_0000, 0x100, 0, 0);
let last_spans: Vec<PeRvaSpan> = build_sorted_pe_sections(&last_file);
assert!(!last_spans.is_empty() && (last_spans.len() as u64) <= 2 * 66 - 1);
let mut slot: PeRvaSlot = make_pe_rva_slot(&last_file);
assert!(rva_to_offset_cached(&last_file, &last_spans, &mut slot, 0x1000) == Some(0x1_0000));
assert!(rva_to_offset_cached(&last_file, &last_spans, &mut slot, 0x2000) == Some(0x20_0000));
assert!(rva_to_offset_cached(&last_file, &last_spans, &mut slot, 0x2800) == Some(0x50_0400));
assert!(rva_to_offset_cached(&last_file, &last_spans, &mut slot, 0x4000) == Some(0x20_1000));
assert!(rva_to_offset_cached(&last_file, &last_spans, &mut slot, 0x4800) == Some(0x1_3800));
assert!(pe_rva_parity(&last_file, &last_probes));
Ok(())
});
}

/// Identical-start ties break by table index, zero-size sections never shadow non-empty ones,
/// and `virtual_size == 0` falls back to `size_of_raw_data`.
#[test]
fn pe_rva_sweep_handles_identical_start_ties_and_zero_size_sections() {
rt::testing::check(|| {
let secs: Vec<PeSection> = vec![pe_rva_test_sec(0x4000, 0, 0x1_0000, 0), pe_rva_test_sec(0x4000, 0x100, 0x2_0000, 0x100), pe_rva_test_sec(0x4000, 0x300, 0x3_0000, 0x300), pe_rva_test_sec(0x4000, 0x300, 0x4_0000, 0x300), pe_rva_test_sec(0x4000, 0x200, 0x5_0000, 0x200), pe_rva_test_sec(0x4000, 0x500, 0x6_0000, 0x500), pe_rva_test_sec(0x4100, 0, 0x7_0000, 0), pe_rva_test_sec(0x5000, 0, 0x8_0000, 0x200), pe_rva_test_sec(0x5000, 0x400, 0x9_0000, 0x400)];
let file: PeFile = pe_rva_test_file(secs, 0x10_0000, 0x100, 0, 0);
let spans: Vec<PeRvaSpan> = build_sorted_pe_sections(&file);
assert_eq!(spans.len() as u64, 5);
let mut slot: PeRvaSlot = make_pe_rva_slot(&file);
assert!(rva_to_offset_cached(&file, &spans, &mut slot, 0x4000) == Some(0x2_0000));
assert!(rva_to_offset_cached(&file, &spans, &mut slot, 0x4100) == Some(0x3_0100));
assert!(rva_to_offset_cached(&file, &spans, &mut slot, 0x4300) == Some(0x6_0300));
let past_ties: bool = matches!(rva_to_offset_cached(&file, &spans, &mut slot, 0x4500), None);
assert!(past_ties);
assert!(rva_to_offset_cached(&file, &spans, &mut slot, 0x5000) == Some(0x8_0000));
assert!(rva_to_offset_cached(&file, &spans, &mut slot, 0x5200) == Some(0x9_0200));
let probes: Vec<u32> = vec![0x3FFF, 0x4000, 0x40FF, 0x4100, 0x42FF, 0x4300, 0x44FF, 0x4500, 0x4FFF, 0x5000, 0x51FF, 0x5200, 0x53FF, 0x5400];
assert!(pe_rva_parity(&file, &probes));
let mut empty_secs: Vec<PeSection> = Vec::new();
for i in 0u64..16 {
empty_secs.push(pe_rva_test_sec((0x1000 + i * 0x100) as u32, 0, 0x200, 0));
}
let empty_file: PeFile = pe_rva_test_file(empty_secs, 0x1000, 0x100, 0, 0);
assert_eq!(build_sorted_pe_sections(&empty_file).len() as u64, 0);
let empty_indexed: bool = matches!(make_pe_rva_slot(&empty_file).mode, PeRvaMode::Indexed);
assert!(empty_indexed);
assert!(pe_rva_parity(&empty_file, &[0, 0x50, 0xFF, 0x100, 0x1000, 0x1500]));
Ok(())
});
}

/// Earlier virtual-only sections, BSS tails, and past-EOF raw windows still shadow later raw-backed
/// sections, and sections extending past `std.u32.MAX` clamp without overflow.
#[test]
fn pe_rva_sweep_preserves_bss_tail_and_eof_shadowing_plus_u32_max_clamping() {
rt::testing::check(|| {
let secs: Vec<PeSection> = vec![pe_rva_test_sec(0x1000, 0x400, 0x1000, 0), pe_rva_test_sec(0x1000, 0x400, 0x1_0000, 0x400), pe_rva_test_sec(0x2000, 0x400, 0x1_2000, 0x100), pe_rva_test_sec(0x2080, 0x480, 0x1_4000, 0x480), pe_rva_test_sec(0x3000, 0x400, 0x2_FF00, 0x400), pe_rva_test_sec(0x3000, 0x500, 0x1_6000, 0x500), pe_rva_test_sec(0x4000, 0x200, 0x9_0000, 0x200), pe_rva_test_sec(0x4000, 0x300, 0x1_8000, 0x300), pe_rva_test_sec(0x6000, 0x100, 0x1_A000, 0x100)];
let file: PeFile = pe_rva_test_file(secs, 0x3_0000, 0x100, 0, 0);
let spans: Vec<PeRvaSpan> = build_sorted_pe_sections(&file);
let mut slot: PeRvaSlot = make_pe_rva_slot(&file);
let bss_shadow: bool = matches!(rva_to_offset_cached(&file, &spans, &mut slot, 0x1100), None);
assert!(bss_shadow);
assert!(rva_to_offset_cached(&file, &spans, &mut slot, 0x20FF) == Some(0x1_20FF));
let tail_shadow: bool = matches!(rva_to_offset_cached(&file, &spans, &mut slot, 0x2100), None);
assert!(tail_shadow);
assert!(rva_to_offset_cached(&file, &spans, &mut slot, 0x2400) == Some(0x1_4380));
assert!(rva_to_offset_cached(&file, &spans, &mut slot, 0x3000) == Some(0x2_FF00));
assert_eq!(slot.limit, 0x100);
let eof_shadow: bool = matches!(rva_to_offset_cached(&file, &spans, &mut slot, 0x3100), None);
assert!(eof_shadow);
assert!(rva_to_offset_cached(&file, &spans, &mut slot, 0x3400) == Some(0x1_6400));
let past_eof_shadow: bool = matches!(rva_to_offset_cached(&file, &spans, &mut slot, 0x4050), None);
assert!(past_eof_shadow);
assert!(rva_to_offset_cached(&file, &spans, &mut slot, 0x4200) == Some(0x1_8200));
let mut probes: Vec<u32> = Vec::new();
let cuts: [u64; 14] = [0x1000, 0x1400, 0x2000, 0x2080, 0x2100, 0x2400, 0x2500, 0x3000, 0x3100, 0x3400, 0x3500, 0x4000, 0x4200, 0x4300];
for i in 0u64..14 {
pe_rva_push_bounds(&mut probes, cuts[i as usize]);
}
assert!(pe_rva_parity(&file, &probes));
// Overlapping all-BSS table flattens to zero spans while staying indexed.
let mut bss_only: Vec<PeSection> = Vec::new();
for i in 0u64..12 {
bss_only.push(pe_rva_test_sec((0x1000 + i * 0x40) as u32, 0x400, 0, 0));
}
let bss_file: PeFile = pe_rva_test_file(bss_only, 0x1_0000, 0x100, 0, 0);
assert_eq!(build_sorted_pe_sections(&bss_file).len() as u64, 0);
let bss_indexed: bool = matches!(make_pe_rva_slot(&bss_file).mode, PeRvaMode::Indexed);
assert!(bss_indexed);
assert!(pe_rva_parity(&bss_file, &[0x50, 0x1000, 0x1200, 0x16FF]));
// Clamping past `std.u32.MAX` and preserving a shifted 64-bit raw offset exceeding `std.u32.MAX`.
let mut hi_secs: Vec<PeSection> = vec![pe_rva_test_sec(0x8000_0000, 0x7FFF_FFF0, 0x2000, 0x7FFF_FFF0), pe_rva_test_sec(0xFFFF_FFF8, 0x100, 0x1000, 0x100), pe_rva_test_sec(0x8000_0000, 0xFFFF_FFFF, 0xFFFF_FFFF, 0xFFFF_FFFF)];
for i in 0u64..7 {
hi_secs.push(pe_rva_test_sec((0x1000 + i * 0x200) as u32, 0x100, 0x3000, 0x100));
}
let hi_file: PeFile = pe_rva_test_file(hi_secs, 0x2_0000_0000, 0x100, 0, 0);
let hi_spans: Vec<PeRvaSpan> = build_sorted_pe_sections(&hi_file);
let mut hi_slot: PeRvaSlot = make_pe_rva_slot(&hi_file);
assert!(rva_to_offset_cached(&hi_file, &hi_spans, &mut hi_slot, 0xFFFF_FFF7) == Some(0x1_7FFF_FFF6));
assert!(rva_to_offset_cached(&hi_file, &hi_spans, &mut hi_slot, 0xFFFF_FFF8) == Some(0x1000));
assert!(rva_to_offset_cached(&hi_file, &hi_spans, &mut hi_slot, 0xFFFF_FFFF) == Some(0x1007));
assert!(pe_rva_parity(&hi_file, &[0x7FFF_FFFF, 0x8000_0000, 0xFFFF_FFEF, 0xFFFF_FFF0, 0xFFFF_FFF7, 0xFFFF_FFF8, 0xFFFF_FFFF]));
Ok(())
});
}

/// Deterministic pseudo-random differential checks against brute-force `section_for_rva`.
#[test]
fn pe_rva_sweep_matches_brute_force_across_deterministic_layouts() {
rt::testing::prop("binfmt.pe rva sweep matches brute force across deterministic layouts", Some(11400714819323198485), 16, || {
assert!(pe_rva_random_trial());
Ok(())
});
}

/// `parse_imports` resolves both an earlier overlapping section and a later section's resumed tail.
#[test]
fn pe_parse_imports_resolves_overlapping_sections_with_first_match_order() {
rt::testing::check(|| {
let mut s: Vec<u8> = Vec::with_capacity(0x500);
push_zeros(&mut s, 0x500);
// Descriptor 0 at raw 0x200: ILT 0x2000, DLL name 0x3020, IAT 0x2000.
let _ = patch_u32_le(&mut s, 0x200, 0x2000);
let _ = patch_u32_le(&mut s, 0x20C, 0x3020);
let _ = patch_u32_le(&mut s, 0x210, 0x2000);
// Descriptor 1 at raw 0x214: no thunks, DLL name 0x3040 (resumed tail of section 4).
let _ = patch_u32_le(&mut s, 0x220, 0x3040);
// Good payloads at raw 0x300..0x360.
let _ = patch_u64_le(&mut s, 0x300, 0x4010);
let _ = patch_bytes(&mut s, 0x320, b"KERNEL32.dll");
let _ = patch_bytes(&mut s, 0x342, b"CreateFileW");
// Decoy at 0x420 (shadowed by section 2) and valid resumed tail at 0x440 (section 4).
let _ = patch_bytes(&mut s, 0x420, b"libgcc_s.dll");
let _ = patch_bytes(&mut s, 0x440, b"ntdll.dll");
let bytes: Vec<u8> = s;
let secs: Vec<PeSection> = vec![pe_rva_test_sec(0x1000, 0x100, 0x200, 0x100), pe_rva_test_sec(0x2000, 0x20, 0x300, 0x20), pe_rva_test_sec(0x3020, 0x20, 0x320, 0x20), pe_rva_test_sec(0x4010, 0x20, 0x340, 0x20), pe_rva_test_sec(0x3000, 0x100, 0x400, 0x100), pe_rva_test_sec(0x2000, 0x100, 0x400, 0x100), pe_rva_test_sec(0x4000, 0x100, 0x400, 0x100), pe_rva_test_sec(0x5000, 0x100, 0x400, 0x100), pe_rva_test_sec(0x5080, 0x100, 0x400, 0x100), pe_rva_test_sec(0x6000, 0x100, 0x400, 0x100)];
let file: PeFile = pe_rva_test_file(secs, 0x500, 0x100, 0x1000, 60);
let imports: Vec<PeImport> = parse_imports(&bytes, &file);
assert_eq!(imports.len() as u64, 2);
let first_ok: bool = match imports.get(0) {
Some(imp) => match imp.functions.get(0) {
Some(fn_name) => imp.dll == "KERNEL32.dll" && imp.functions.len() == 1 && fn_name == "CreateFileW",
None => false,
},
None => false,
};
assert!(first_ok);
let second_ok: bool = match imports.get(1) {
Some(imp) => imp.dll == "ntdll.dll" && imp.functions.is_empty(),
None => false,
};
assert!(second_ok);
Ok(())
});
}
