//! `pkg/binfmt/elf64_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_binfmt_audit::*;
#[allow(unused_imports)]
use crate::tests_binfmt::*;
#[allow(unused_imports)]
use crate::tests_dwarf_line::*;
#[allow(unused_imports)]
use crate::tests_patch_miss::*;
#[allow(unused_imports)]
use crate::tests_patch::*;
#[allow(unused_imports)]
use crate::tests_pe_rva::*;
#[allow(unused_imports)]
use crate::tests_x86_isa_scan::*;

/// `dynamic_info` refuses any unresolvable `DT_NEEDED` entry instead of returning a partial list,
/// while still accepting a dynamic table with no `DT_NEEDED` and no `DT_STRTAB`.
#[test]
fn elf64_dynamic_info_fails_closed_on_any_unresolvable_dt_needed() {
rt::testing::check(|| {
// Missing DT_STRTAB while DT_NEEDED is present.
let mut no_strtab: Vec<u8> = elf_fixture(false);
set_u64_le(&mut no_strtab, 0x190, 0);
set_u64_le(&mut no_strtab, 0x198, 0);
let no_strtab_file: Elf64File = elf_ok(&no_strtab)?;
assert!(matches!(dynamic_info(&no_strtab, &no_strtab_file), None));
// Missing DT_STRTAB with zero DT_NEEDED entries still succeeds.
let mut empty_dyn: Vec<u8> = elf_fixture(false);
set_u64_le(&mut empty_dyn, 0x180, 0);
set_u64_le(&mut empty_dyn, 0x188, 0);
let empty_file: Elf64File = elf_ok(&empty_dyn)?;
let empty_info: DynamicInfo = match dynamic_info(&empty_dyn, &empty_file) { Some(v) => v, None => (return Err(TestError::Bad.into())) };
assert_eq!(empty_info.needed.len() as u64, 0);
// Unmapped DT_STRTAB vaddr while DT_NEEDED is present.
let mut unmapped: Vec<u8> = elf_fixture(false);
set_u64_le(&mut unmapped, 0x198, 0x9000_0000);
let unmapped_file: Elf64File = elf_ok(&unmapped)?;
assert!(matches!(dynamic_info(&unmapped, &unmapped_file), None));
// DT_NEEDED offset landing at and past bytes.len (strtab starts at 0x200, image is 0x600 bytes,
// DT_STRSZ widened to 0x400 so the string table ends at the image end).
let mut at_end: Vec<u8> = elf_fixture(false);
set_u64_le(&mut at_end, 0x1A8, 0x400);
set_u64_le(&mut at_end, 0x188, 0x400);
let at_end_file: Elf64File = elf_ok(&at_end)?;
assert!(matches!(dynamic_info(&at_end, &at_end_file), None));
let mut past_end: Vec<u8> = elf_fixture(false);
set_u64_le(&mut past_end, 0x1A8, 0x400);
set_u64_le(&mut past_end, 0x188, 0x401);
let past_end_file: Elf64File = elf_ok(&past_end)?;
assert!(matches!(dynamic_info(&past_end, &past_end_file), None));
// A valid first DT_NEEDED followed by an overflowing second entry still returns None.
let mut second_bad: Vec<u8> = elf_fixture(false);
set_u64_le(&mut second_bad, 0x1B0, DT_NEEDED as u64);
set_u64_le(&mut second_bad, 0x1B8, 0xFFFF_FFFF_FFFF_FF00);
set_u64_le(&mut second_bad, 0x1C0, 0);
let second_file: Elf64File = elf_ok(&second_bad)?;
assert!(matches!(dynamic_info(&second_bad, &second_file), None));
Ok(())
});
}

/// `x86_isa_needed` distinguishes genuinely absent property notes from truncated or overflowing
/// note and property headers without changing the public `Option` return types.
#[test]
fn elf64_x86_isa_needed_returns_none_on_malformed_property_notes_and_some_false_when_absent() {
rt::testing::check(|| {
// No PT_NOTE and no SHT_NOTE: absent.
let mut no_notes: Vec<u8> = elf_fixture(false);
set_u32_le(&mut no_notes, 232, 0);
set_u32_le(&mut no_notes, 0x500 + 4, 0);
let no_notes_file: Elf64File = elf_ok(&no_notes)?;
let absent: X86IsaNote = match x86_isa_needed(&no_notes, &no_notes_file) { Some(v) => v, None => (return Err(TestError::Bad.into())) };
assert!(!absent.present && absent.needed == 0);
// Truncated note header (< 12 bytes) in PT_NOTE.
let mut short_hdr: Vec<u8> = elf_fixture(false);
set_u64_le(&mut short_hdr, 232 + 32, 8);
let short_file: Elf64File = elf_ok(&short_hdr)?;
assert!(matches!(x86_isa_needed(&short_hdr, &short_file), None));
// namesz past note blob.
let mut bad_namesz: Vec<u8> = elf_fixture(false);
set_u32_le(&mut bad_namesz, 0x2C0, 0x0100);
let bad_namesz_file: Elf64File = elf_ok(&bad_namesz)?;
assert!(matches!(x86_isa_needed(&bad_namesz, &bad_namesz_file), None));
// Aligned desc_off past note blob (namesz = 1 in a 13-byte blob pads to offset 16).
let mut bad_align: Vec<u8> = elf_fixture(false);
set_u64_le(&mut bad_align, 232 + 32, 13);
set_u32_le(&mut bad_align, 0x2C0, 1);
set_u32_le(&mut bad_align, 0x2C4, 0);
let bad_align_file: Elf64File = elf_ok(&bad_align)?;
assert!(matches!(x86_isa_needed(&bad_align, &bad_align_file), None));
// descsz past note blob.
let mut bad_descsz: Vec<u8> = elf_fixture(false);
set_u32_le(&mut bad_descsz, 0x2C4, 0xFFFF);
let bad_descsz_file: Elf64File = elf_ok(&bad_descsz)?;
assert!(matches!(x86_isa_needed(&bad_descsz, &bad_descsz_file), None));
// Truncated property header inside desc (4 bytes instead of >= 8).
let mut short_prop: Vec<u8> = elf_fixture(false);
set_u64_le(&mut short_prop, 232 + 32, 20);
set_u32_le(&mut short_prop, 0x2C4, 4);
let short_prop_file: Elf64File = elf_ok(&short_prop)?;
assert!(matches!(x86_isa_needed(&short_prop, &short_prop_file), None));
// pr_datasz past desc.
let mut bad_pr_sz: Vec<u8> = elf_fixture(false);
set_u32_le(&mut bad_pr_sz, 0x2D4, 0x100);
let bad_pr_file: Elf64File = elf_ok(&bad_pr_sz)?;
assert!(matches!(x86_isa_needed(&bad_pr_sz, &bad_pr_file), None));
// GNU_PROPERTY_X86_ISA_1_NEEDED with pr_datasz < 4.
let mut tiny_isa: Vec<u8> = elf_fixture(false);
set_u32_le(&mut tiny_isa, 0x2D4, 2);
let tiny_isa_file: Elf64File = elf_ok(&tiny_isa)?;
assert!(matches!(x86_isa_needed(&tiny_isa, &tiny_isa_file), None));
// Valid non-property PT_NOTE followed by malformed SHT_NOTE still fails closed.
let mut bad_sec: Vec<u8> = elf_fixture(false);
set_u32_le(&mut bad_sec, 232 + 8, 0x360);
set_u64_le(&mut bad_sec, 232 + 32, 24);
set_u32_le(&mut bad_sec, 0x360, 4);
set_u32_le(&mut bad_sec, 0x364, 8);
set_u32_le(&mut bad_sec, 0x368, 3);
patch_text(&mut bad_sec, 0x36C, "GNU\0");
set_u32_le(&mut bad_sec, 0x2C4, 0xFFFF);
let bad_sec_file: Elf64File = elf_ok(&bad_sec)?;
assert!(matches!(x86_isa_needed(&bad_sec, &bad_sec_file), None));
// Public scan helpers preserve Option semantics (Some on match, None on absent/malformed).
let good: Vec<u8> = elf_fixture(false);
assert!(matches!(scan_property_notes(&(&good)[0x2C0..0x2E0]), Some(_)));
assert!(matches!(scan_property_notes(&(&bad_sec)[0x360..0x378]), None));
assert!(matches!(scan_property_notes(&(&bad_descsz)[0x2C0..0x2E0]), None));
assert!(matches!(scan_properties(&(&good)[0x2D0..0x2E0]), Some(_)));
assert!(matches!(scan_properties(&(&bad_pr_sz)[0x2D0..0x2E0]), None));
Ok(())
});
}

#[test]
fn elf64_ignores_shn_undef_shstrndx_and_non_gnu_property_note_owners() {
rt::testing::check(|| {
// e_shstrndx == 0 (SHN_UNDEF) with extended section count stored in shdrs[0].sh_size must
// not treat section 0 / file header bytes as a string table.
let mut img: Vec<u8> = elf_fixture(false);
let f: Elf64File = elf_ok(&img)?;
let mut eh: Ehdr = f.ehdr;
eh.e_shstrndx = 0;
let mut sh0: Shdr = f.shdrs[0];
sh0.sh_offset = 0;
sh0.sh_size = 64;
let mut sh1: Shdr = f.shdrs[1];
sh1.sh_name = 10;
// Place a NUL-terminated string in the unused e_ident padding bytes so find_section would match.
img[10] = b'x';
img[11] = 0;
let synthetic: Elf64File = Elf64File { ehdr: eh, phdrs: f.phdrs, shdrs: vec![sh0, sh1] };
assert!(matches!(section_name(&img, &synthetic, 1), None));
assert!(matches!(find_section(&img, &synthetic, "x"), None));
// A note owned by "GNUx\0" (5 bytes) must not match NT_GNU_PROPERTY_TYPE_0 owner "GNU\0".
let vendor: Vec<u8> = elf_fixture(false);
let mut blob: Vec<u8> = Vec::new();
blob.push(5);
blob.push(0);
blob.push(0);
blob.push(0);
blob.push(16);
blob.push(0);
blob.push(0);
blob.push(0);
blob.push(5);
blob.push(0);
blob.push(0);
blob.push(0);
blob.push(b'G');
blob.push(b'N');
blob.push(b'U');
blob.push(b'x');
blob.push(0);
blob.push(0);
blob.push(0);
blob.push(0);
for k in 0u64..16 {
blob.push(vendor[(0x2D0 + k) as usize]);
}
assert!(matches!(scan_property_notes(&blob), None));
// A 4-byte owner "GNUx" without trailing NUL must also not match.
let mut no_nul: Vec<u8> = Vec::new();
for k in 0u64..0x20 {
no_nul.push(vendor[(0x2C0 + k) as usize]);
}
no_nul[15] = b'x';
assert!(matches!(scan_property_notes(&no_nul), None));
Ok(())
});
}

#[test]
fn elf64_section_bytes_returns_none_for_sht_nobits_and_scan_property_notes_checked_honors_align8() {
rt::testing::check(|| {
let img: Vec<u8> = elf_fixture(false);
// Mark section 1 as SHT_NOBITS (8); section_bytes must return None instead of file bytes.
let file0: Elf64File = elf_ok(&img)?;
assert!(file0.shdrs.len() > 1);
assert!(matches!(section_bytes(&img, &file0, 1), Some(_)));
let mut file_bss: Elf64File = file0;
file_bss.shdrs[1].sh_type = 8;
file_bss.shdrs[1].sh_size = 16;
assert!(matches!(section_bytes(&img, &file_bss, 1), None));
// 8-byte aligned note (namesz=4 "GNU\0", descsz=4, kind=999) + 4 bytes trailing pad = 24 bytes,
// followed by a valid NT_GNU_PROPERTY_TYPE_0 note with GNU_PROPERTY_X86_ISA_1_NEEDED = 3.
let mut notes: Vec<u8> = Vec::<u8>::with_capacity(56);
// Note 1: header (12) + "GNU\0" (4) + 4B desc (4) + 4B align8 pad (4) = 24
notes.extend_from_slice(&[4, 0, 0, 0, 4, 0, 0, 0, 0xe7, 3, 0, 0]);
notes.extend_from_slice(&[b'G', b'N', b'U', 0, 1, 2, 3, 4, 0, 0, 0, 0]);
// Note 2: header (12) + "GNU\0" (4) + property (pr_type=0xc0008002, pr_datasz=4, val=3, pad=4) = 32
notes.extend_from_slice(&[4, 0, 0, 0, 16, 0, 0, 0, 5, 0, 0, 0]);
notes.extend_from_slice(&[b'G', b'N', b'U', 0]);
notes.extend_from_slice(&[0x02, 0x80, 0x00, 0xc0, 4, 0, 0, 0, 3, 0, 0, 0, 0, 0, 0, 0]);
match scan_property_notes_checked(&notes, true) {
NoteScan::Found(note) => { assert!(note.present && note.needed == 3); },
_ => { assert!(false); },
}
// Under 4-byte alignment the 4-byte trailing pad misaligns note 2 and fails as Malformed.
assert!(matches!(scan_property_notes_checked(&notes, false), NoteScan::Malformed));
Ok(())
});
}

#[test]
fn elf64_glibc_needs_rejects_sh_link_0_and_x86_isa_needed_enforces_cumulative_note_budget_across_headers() {
rt::testing::check(|| {
let base_img: Vec<u8> = elf_fixture(false);
let file: Elf64File = elf_ok(&base_img)?;
// Build a synthetic image containing a minimal SHT_GNU_VERNEED entry at offset 64 whose vna_name
// points to "GLIBC_2.34\0" at offset 16 (inside shdrs[0] SHT_NULL extended-shnum range).
let mut buf: Vec<u8> = vec![0; 128];
let tag: &[u8] = b"GLIBC_2.34\0";
for i in 0u64..tag.len() as u64 {
buf[(16 + i) as usize] = tag[i as usize];
}
// Verneed at 64: vn_version=1, vn_cnt=1, vn_file=0, vn_aux=16, vn_next=0
buf[64] = 1;
buf[66] = 1;
buf[72] = 16;
// Vernaux at 80: vna_hash=0, vna_flags=0, vna_other=2, vna_name=16, vna_next=0
buf[86] = 2;
buf[88] = 16;
let mut f_vn: Elf64File = file.clone();
f_vn.shdrs[0].sh_offset = 0;
f_vn.shdrs[0].sh_size = 64;
f_vn.shdrs.push(Shdr { sh_name: 0, sh_type: SHT_GNU_VERNEED, sh_flags: 0, sh_addr: 0, sh_offset: 64, sh_size: 32, sh_link: 0, sh_info: 1, sh_addralign: 4, sh_entsize: 0 });
assert!(matches!(glibc_needs(&buf, &f_vn), None));
// Build a single 12-byte dummy note (namesz=0, descsz=0, kind=999) repeated 513 times (6156 B).
let mut blob: Vec<u8> = Vec::<u8>::with_capacity((513 * 12) as usize);
for _ in 0u64..513 {
blob.extend_from_slice(&[0, 0, 0, 0, 0, 0, 0, 0, 0xe7, 3, 0, 0]);
}
let mut f_notes: Elf64File = file;
f_notes.phdrs.clear();
f_notes.shdrs.clear();
let ph = Phdr { p_type: PT_NOTE, p_flags: 4, p_offset: 0, p_vaddr: 0, p_paddr: 0, p_filesz: blob.len() as u64, p_memsz: blob.len() as u64, p_align: 4 };
f_notes.phdrs.push(ph);
// Single 513-note header fits under 1024 -> absent.
assert!(matches!(x86_isa_needed(&blob, &f_notes), Some(n) if !n.present));
// Two aliasing headers total 1026 notes > 1024 cumulative budget -> None (malformed).
f_notes.phdrs.push(ph);
assert!(matches!(x86_isa_needed(&blob, &f_notes), None));
Ok(())
});
}

#[test]
fn elf64_dynamic_info_enforces_pt_dynamic_pt_load_dt_null_and_dt_strsz_guards() {
rt::testing::check(|| {
// Exactly one PT_DYNAMIC program header.
let mut dup_dynamic: Vec<u8> = elf_fixture(false);
set_u32_le(&mut dup_dynamic, 232, PT_DYNAMIC);
let dup_dynamic_file: Elf64File = elf_ok(&dup_dynamic)?;
assert!(matches!(dynamic_info(&dup_dynamic, &dup_dynamic_file), None));
// PT_DYNAMIC p_memsz must cover p_filesz.
let mut short_memsz: Vec<u8> = elf_fixture(false);
set_u64_le(&mut short_memsz, 176 + 40, 80);
let short_memsz_file: Elf64File = elf_ok(&short_memsz)?;
assert!(matches!(dynamic_info(&short_memsz, &short_memsz_file), None));
// PT_DYNAMIC p_vaddr must map through a PT_LOAD to its p_offset.
let mut unmapped: Vec<u8> = elf_fixture(false);
set_u64_le(&mut unmapped, 176 + 16, 0x9000_0000);
let unmapped_file: Elf64File = elf_ok(&unmapped)?;
assert!(matches!(dynamic_info(&unmapped, &unmapped_file), None));
let mut wrong_offset: Vec<u8> = elf_fixture(false);
set_u64_le(&mut wrong_offset, 176 + 16, 0x400190);
let wrong_offset_file: Elf64File = elf_ok(&wrong_offset)?;
assert!(matches!(dynamic_info(&wrong_offset, &wrong_offset_file), None));
// The table must reach DT_NULL within p_filesz.
let mut no_null: Vec<u8> = elf_fixture(false);
set_u64_le(&mut no_null, 0x1D0, 0x7FFF);
let no_null_file: Elf64File = elf_ok(&no_null)?;
assert!(matches!(dynamic_info(&no_null, &no_null_file), None));
// DT_NEEDED requires DT_STRSZ.
let mut no_strsz: Vec<u8> = elf_fixture(false);
set_u64_le(&mut no_strsz, 0x1A0, 0x7FFF);
let no_strsz_file: Elf64File = elf_ok(&no_strsz)?;
assert!(matches!(dynamic_info(&no_strsz, &no_strsz_file), None));
// DT_STRTAB, DT_STRSZ, and DT_SONAME must each appear at most once.
let mut dup_strtab: Vec<u8> = elf_fixture(false);
set_u64_le(&mut dup_strtab, 0x1B0, DT_STRTAB as u64);
set_u64_le(&mut dup_strtab, 0x1B8, 0x400200);
let dup_strtab_file: Elf64File = elf_ok(&dup_strtab)?;
assert!(matches!(dynamic_info(&dup_strtab, &dup_strtab_file), None));
let mut dup_strsz: Vec<u8> = elf_fixture(false);
set_u64_le(&mut dup_strsz, 0x1B0, DT_STRSZ as u64);
set_u64_le(&mut dup_strsz, 0x1B8, 0x40);
let dup_strsz_file: Elf64File = elf_ok(&dup_strsz)?;
assert!(matches!(dynamic_info(&dup_strsz, &dup_strsz_file), None));
let mut dup_soname: Vec<u8> = elf_fixture(false);
set_u64_le(&mut dup_soname, 0x1B0, DT_SONAME as u64);
set_u64_le(&mut dup_soname, 0x1B8, 1);
set_u64_le(&mut dup_soname, 0x1C0, DT_SONAME as u64);
set_u64_le(&mut dup_soname, 0x1C8, 1);
let dup_soname_file: Elf64File = elf_ok(&dup_soname)?;
assert!(matches!(dynamic_info(&dup_soname, &dup_soname_file), None));
// DT_STRSZ spilling past the covering PT_LOAD p_filesz is rejected. Appending 16 zero bytes
// raises bytes.len to 0x610, so bytes.len > strtab_off + 0x401: rejection must come from
// PT_LOAD p_filesz (0x600), not the image byte count.
let mut spilled: Vec<u8> = elf_fixture(false);
let mut k: u64 = 0;
while k < 16 {
spilled.push(0);
k += 1;
}
set_u64_le(&mut spilled, 0x1A8, 0x400);
let spilled_file: Elf64File = elf_ok(&spilled)?;
assert!(matches!(dynamic_info(&spilled, &spilled_file), Some(_)));
set_u64_le(&mut spilled, 0x1A8, 0x401);
assert!(matches!(dynamic_info(&spilled, &spilled_file), None));
// A valid DT_SONAME alongside DT_NEEDED and DT_RELR/DT_RELRSZ decodes every fact.
let mut with_soname: Vec<u8> = elf_fixture(false);
set_u64_le(&mut with_soname, 0x1D0, DT_SONAME as u64);
set_u64_le(&mut with_soname, 0x1D8, 0x20);
set_u64_le(&mut with_soname, 0x1E0, 0);
set_u64_le(&mut with_soname, 176 + 32, 112);
set_u64_le(&mut with_soname, 176 + 40, 112);
patch_text(&mut with_soname, 0x220, "libfixture.so\0");
let with_soname_file: Elf64File = elf_ok(&with_soname)?;
let info: DynamicInfo = match dynamic_info(&with_soname, &with_soname_file) { Some(v) => v, None => (return Err(TestError::Bad.into())) };
match &info.soname {
Some(soname) => { assert_eq!(AsRef::<str>::as_ref(&soname), "libfixture.so"); },
None => { assert!(false); },
}
assert_eq!(info.needed.len() as u64, 1);
assert_eq!(&*info.needed.get(0).cloned().ok_or(NotFound {}).unwrap_or_default(), "libc.so.6");
assert!(info.has_relr);
assert_eq!(info.relr_size, 8);
Ok(())
});
}

/// `interp` rejects out-of-bounds `p_filesz` and unterminated `PT_INTERP` payloads instead of
/// clamping to EOF or returning an unterminated slice.
#[test]
fn elf64_interp_requires_in_bounds_p_filesz_and_trailing_nul() {
rt::testing::check(|| {
let ok: Vec<u8> = elf_fixture(false);
let ok_file: Elf64File = elf_ok(&ok)?;
assert!(interp(&ok, &ok_file) == Some(Str::lit("/lib64/ld-linux-x86-64.so.2")));
// Exact length including trailing NUL (27 + 1) succeeds; 27 (unterminated) returns None.
let mut exact: Vec<u8> = elf_fixture(false);
set_u64_le(&mut exact, 120 + 32, 28);
assert!(interp(&exact, &elf_ok(&exact)?) == Some(Str::lit("/lib64/ld-linux-x86-64.so.2")));
set_u64_le(&mut exact, 120 + 32, 27);
assert!(matches!(interp(&exact, &elf_ok(&exact)?), None));
// p_filesz extending past EOF returns None even though a NUL precedes EOF.
let mut oob: Vec<u8> = elf_fixture(false);
set_u64_le(&mut oob, 120 + 32, 0x9000);
assert!(matches!(interp(&oob, &elf_ok(&oob)?), None));
Ok(())
});
}

/// Multiple `GNU_PROPERTY_X86_ISA_1_NEEDED` properties and notes are OR-ed together, and a later
/// malformed note or property still fails closed instead of being hidden by an earlier match.
#[test]
fn elf64_x86_isa_needed_ors_multiple_entries_and_rejects_trailing_malformed_notes() {
rt::testing::check(|| {
// Two properties inside one NT_GNU_PROPERTY_TYPE_0 descriptor (V2 then V3).
let mut desc: Vec<u8> = Vec::new();
let mut k: u64 = 0;
while k < 32 {
desc.push(0);
k += 1;
}
set_u32_le(&mut desc, 0, GNU_PROPERTY_X86_ISA_1_NEEDED);
set_u32_le(&mut desc, 4, 4);
set_u32_le(&mut desc, 8, X86_ISA_1_V2);
set_u32_le(&mut desc, 16, GNU_PROPERTY_X86_ISA_1_NEEDED);
set_u32_le(&mut desc, 20, 4);
set_u32_le(&mut desc, 24, X86_ISA_1_V3);
let both_prop: X86IsaNote = match scan_properties(&desc) { Some(v) => v, None => (return Err(TestError::Bad.into())) };
assert!(both_prop.present && both_prop.needed == (X86_ISA_1_V2 | X86_ISA_1_V3));
// Truncated second property after a valid first one fails closed.
assert!(matches!(scan_properties(&(&desc)[..20]), None));
// Two notes in one blob (V2 then V4).
let base: Vec<u8> = elf_fixture(false);
let mut notes: Vec<u8> = Vec::new();
for &b in (&(&base)[0x2C0..0x2E0]).iter() {
notes.push(b);
}
for &b in (&(&base)[0x2C0..0x2E0]).iter() {
notes.push(b);
}
set_u32_le(&mut notes, 0x18, X86_ISA_1_V2);
set_u32_le(&mut notes, 0x38, X86_ISA_1_V4);
let both_note: X86IsaNote = match scan_property_notes(&notes) { Some(v) => v, None => (return Err(TestError::Bad.into())) };
assert!(both_note.present && both_note.needed == (X86_ISA_1_V2 | X86_ISA_1_V4));
assert!(matches!(scan_property_notes(&(&notes)[..0x28]), None));
// PT_NOTE (V2 at 0x360) plus SHT_NOTE (V3 at 0x2C0) OR together; malformed SHT_NOTE fails closed.
let mut img: Vec<u8> = elf_fixture(false);
let mut i: u64 = 0;
while i < 0x20 {
img[(0x360 + i) as usize] = img[(0x2C0 + i) as usize];
i += 1;
}
set_u32_le(&mut img, 0x360 + 0x18, X86_ISA_1_V2);
set_u64_le(&mut img, 232 + 8, 0x360);
set_u64_le(&mut img, 232 + 32, 0x20);
let combined: X86IsaNote = match x86_isa_needed(&img, &elf_ok(&img)?) { Some(v) => v, None => (return Err(TestError::Bad.into())) };
assert!(combined.present && combined.needed == (X86_ISA_1_V2 | X86_ISA_1_V3));
set_u32_le(&mut img, 0x2C4, 0xFFFF);
assert!(matches!(x86_isa_needed(&img, &elf_ok(&img)?), None));
Ok(())
});
}

/// `glibc_needs` validates the linked string table against the image and requires every
/// `vna_name` to be a bounded NUL-terminated UTF-8 string inside it.
#[test]
fn elf64_glibc_needs_fails_closed_on_truncated_or_out_of_bounds_string_tables() {
rt::testing::check(|| {
let mut ok: Vec<u8> = elf_fixture(false);
set_u16_le(&mut ok, 0x282, 1);
patch_text(&mut ok, 0x20B, "GLIBC_2.39\0");
let ok_file: Elf64File = elf_ok(&ok)?;
let needs: GlibcNeeds = match glibc_needs(&ok, &ok_file) { Some(v) => v, None => (return Err(TestError::Bad.into())) };
assert_eq!(&*needs.max, "2.39");
let base: Vec<u8> = elf_fixture(false);
// `sh_size` cut mid-`GLIBC_2.39` would decode as truncated "GLIBC_2.3".
let mut cut: Vec<u8> = rt::clone_vec(&base);
set_u16_le(&mut cut, 0x282, 1);
patch_text(&mut cut, 0x20B, "GLIBC_2.39\0");
set_u64_le(&mut cut, 0x480 + 32, 20);
assert!(matches!(glibc_needs(&cut, &elf_ok(&cut)?), None));
// `GLIBC_ABI_DT_RELR` running to `sh_size` without a trailing NUL.
let mut abi: Vec<u8> = rt::clone_vec(&base);
patch_text(&mut abi, 0x220, "GLIBC_ABI_DT_RELR\0");
set_u32_le(&mut abi, 0x2A8, 32);
set_u64_le(&mut abi, 0x480 + 32, 49);
assert!(matches!(glibc_needs(&abi, &elf_ok(&abi)?), None));
// String table past EOF, overflowing offset + size, and `SHT_NOBITS` are refused.
let mut oob: Vec<u8> = rt::clone_vec(&base);
set_u64_le(&mut oob, 0x480 + 32, 0x500);
assert!(matches!(glibc_needs(&oob, &elf_ok(&oob)?), None));
let mut ovf: Vec<u8> = rt::clone_vec(&base);
set_u64_le(&mut ovf, 0x480 + 24, 0xFFFF_FFFF_FFFF_FF00);
set_u64_le(&mut ovf, 0x480 + 32, 0x200);
assert!(matches!(glibc_needs(&ovf, &elf_ok(&ovf)?), None));
let mut nobits: Vec<u8> = rt::clone_vec(&base);
set_u32_le(&mut nobits, 0x480 + 4, 8);
assert!(matches!(glibc_needs(&nobits, &elf_ok(&nobits)?), None));
// `vna_name` at `sh_size`, and a string table based exactly at EOF (`name_at == bytes.len()`).
let mut at_size: Vec<u8> = rt::clone_vec(&base);
set_u32_le(&mut at_size, 0x298, 0x40);
assert!(matches!(glibc_needs(&at_size, &elf_ok(&at_size)?), None));
let mut at_eof: Vec<u8> = rt::clone_vec(&base);
set_u16_le(&mut at_eof, 0x282, 1);
set_u32_le(&mut at_eof, 0x298, 0);
set_u64_le(&mut at_eof, 0x480 + 24, 0x600);
set_u64_le(&mut at_eof, 0x480 + 32, 0x20);
assert!(matches!(glibc_needs(&at_eof, &elf_ok(&at_eof)?), None));
// A non-UTF-8 byte in `vna_name` fails closed in strict UTF-8.
let mut bad_utf8: Vec<u8> = rt::clone_vec(&base);
set_u16_le(&mut bad_utf8, 0x282, 1);
set_u8(&mut bad_utf8, 0x20B + 6, 0xFF);
assert!(matches!(glibc_needs(&bad_utf8, &elf_ok(&bad_utf8)?), None));
Ok(())
});
}

/// `section_name` and `find_section` share the same in-bounds, NUL-terminated `shstrtab` rules.
#[test]
fn elf64_section_names_reject_out_of_bounds_sht_nobits_and_unterminated_tables() {
rt::testing::check(|| {
let ok: Vec<u8> = elf_fixture(false);
let ok_file: Elf64File = elf_ok(&ok)?;
assert!(section_name(&ok, &ok_file, 1) == Some(Str::lit(".text")));
assert!(find_section(&ok, &ok_file, ".text") == Some(1));
assert!(section_name(&ok, &ok_file, 7) == Some(Str::lit(".shstrtab")));
assert!(find_section(&ok, &ok_file, ".shstrtab") == Some(7));
let base: Vec<u8> = elf_fixture(false);
let shstr_sz: u64 = ok_file.shdrs[7].sh_size;
// Non-UTF-8 bytes decode lossily in both helpers.
let mut lossy: Vec<u8> = rt::clone_vec(&base);
set_u8(&mut lossy, 0x380 + ok_file.shdrs[1].sh_name as u64, 0xFF);
assert!(section_name(&lossy, &elf_ok(&lossy)?, 1) == Some(Str::lit("\u{FFFD}text")));
assert!(find_section(&lossy, &elf_ok(&lossy)?, "\u{FFFD}text") == Some(1));
// Cut the final NUL off `.shstrtab` so section 7's name runs to the table end.
let mut cut: Vec<u8> = rt::clone_vec(&base);
set_u64_le(&mut cut, 0x5C0 + 32, shstr_sz - 1);
assert!(matches!(section_name(&cut, &elf_ok(&cut)?, 7), None));
assert!(matches!(find_section(&cut, &elf_ok(&cut)?, ".shstrtab"), None));
set_u8(&mut cut, 0x380 + ok_file.shdrs[7].sh_name as u64, 0xFF);
assert!(matches!(find_section(&cut, &elf_ok(&cut)?, "\u{FFFD}shstrtab"), None));
// `shstrtab` extending past EOF, and a `SHT_NOBITS` string table.
let mut oob: Vec<u8> = rt::clone_vec(&base);
set_u64_le(&mut oob, 0x5C0 + 32, 0x9000);
assert!(matches!(section_name(&oob, &elf_ok(&oob)?, 1), None));
assert!(matches!(find_section(&oob, &elf_ok(&oob)?, ".text"), None));
let mut nobits: Vec<u8> = rt::clone_vec(&base);
set_u32_le(&mut nobits, 0x5C0 + 4, 8);
assert!(matches!(section_name(&nobits, &elf_ok(&nobits)?, 1), None));
assert!(matches!(find_section(&nobits, &elf_ok(&nobits)?, ".text"), None));
// `sh_name` equal to the string table size.
let mut at_size: Vec<u8> = rt::clone_vec(&base);
set_u32_le(&mut at_size, 0x440, shstr_sz as u32);
assert!(matches!(section_name(&at_size, &elf_ok(&at_size)?, 1), None));
assert!(matches!(find_section(&at_size, &elf_ok(&at_size)?, ".text"), None));
Ok(())
});
}

#[test]
fn elf64_exports_dynamic_symbols_checks_bloom_binding_visibility_shndx_versym_and_dup_tags() {
rt::testing::check(|| {
// Minimal 512-byte single-PT_LOAD image: strtab@0x00, symtab@0x20 (2 syms), versym@0x50,
// gnu_hash@0x60 (1 bucket, symoffset=1, bloom_size=1, shift=6), dynamic@0x100 (7 entries).
let mut buf: Vec<u8> = vec![0; 512];
buf[1] = b'f';
buf[2] = b'o';
buf[3] = b'o'; // "\0foo\0"
let h: u32 = 193491849; // gnu_hash("foo") = ((5381*33+'f')*33+'o')*33+'o'
// sym[1] at 0x38: st_name=1, STB_GLOBAL|STT_FUNC (0x12), STV_DEFAULT (0), st_shndx=1
set_u32_le(&mut buf, 0x38, 1);
buf[0x3c] = 0x12;
buf[0x3d] = 0;
buf[0x3e] = 1;
buf[0x52] = 2; // versym[1] = 2 (default named version)
set_u32_le(&mut buf, 0x60, 1);
set_u32_le(&mut buf, 0x64, 1);
set_u32_le(&mut buf, 0x68, 1);
set_u32_le(&mut buf, 0x6c, 6);
let mask = (1u64 << (h as u64 & 63)) | (1u64 << ((h >> 6u32) as u64 & 63));
set_u64_le(&mut buf, 0x70, mask);
set_u32_le(&mut buf, 0x78, 1);
set_u32_le(&mut buf, 0x7c, h | 1);
let entries: Vec<(i64, u64)> = vec![(DT_STRTAB, 0x00), (DT_STRSZ, 5), (DT_SYMTAB, 0x20), (DT_SYMENT, 24), (DT_GNU_HASH, 0x60), (DT_VERSYM, 0x50), (0, 0)];
for i in 0u64..entries.len() as u64 {
set_u64_le(&mut buf, 0x100 + i * 16, entries[i as usize].0 as u64);
set_u64_le(&mut buf, 0x108 + i * 16, entries[i as usize].1);
}
let base_img = elf_fixture(false);
let mut f = elf_ok(&base_img)?;
f.shdrs.clear();
f.phdrs = vec![Phdr { p_type: PT_LOAD, p_flags: 4, p_offset: 0, p_vaddr: 0, p_paddr: 0, p_filesz: 512, p_memsz: 512, p_align: 0x1000 }, Phdr { p_type: PT_DYNAMIC, p_flags: 4, p_offset: 0x100, p_vaddr: 0x100, p_paddr: 0x100, p_filesz: 128, p_memsz: 128, p_align: 8 }];
assert!(exports_dynamic_symbols(&buf, &f, &[]) == Some(true));
assert!(exports_dynamic_symbols(&buf, &f, &[Str::lit("foo")]) == Some(true));
assert!(exports_dynamic_symbols(&buf, &f, &[Str::lit("foo"), Str::lit("bar")]) == Some(false));
// Bloom miss, STB_LOCAL, STV_HIDDEN, SHN_UNDEF, VERSYM_HIDDEN -> Some(false); bad shift -> None.
set_u64_le(&mut buf, 0x70, 0);
assert!(exports_dynamic_symbols(&buf, &f, &[Str::lit("foo")]) == Some(false));
set_u64_le(&mut buf, 0x70, mask);
for &(off, val, want) in [(0x6cu64, 32u8, None), (0x64, 2, None), (0x140, 4, None), (0x3c, 0x02, Some(false)), (0x3d, 2, Some(false)), (0x3e, 0, Some(false)), (0x53, 0x80, Some(false))].iter() {
let prev = buf[off as usize];
buf[off as usize] = val;
assert!(exports_dynamic_symbols(&buf, &f, &[Str::lit("foo")]) == want);
buf[off as usize] = prev;
}
// Duplicate DT_SYMTAB returns None (even for []) while preserving dynamic_info's contract.
set_u64_le(&mut buf, 0x160, DT_SYMTAB as u64);
set_u64_le(&mut buf, 0x168, 0x20);
assert!(matches!(exports_dynamic_symbols(&buf, &f, &[]), None));
assert!(matches!(dynamic_info(&buf, &f), Some(_)));
Ok(())
});
}
