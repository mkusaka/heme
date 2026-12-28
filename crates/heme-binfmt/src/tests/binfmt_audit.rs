//! `pkg/binfmt/binfmt_audit_tests.blood`.
use crate::*;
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
use crate::tests_pe_rva::*;
#[allow(unused_imports)]
use crate::tests_x86_isa_scan::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AuditError {
Bad,
}
rt::shown_piece!(AuditError);
impl std::fmt::Display for AuditError {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
AuditError::Bad => f.write_str("AuditError.Bad"),
}
}
}

pub(crate) fn audit_set_u16_le(v: &mut Vec<u8>, at: u64, x: u16) {
set_at(v, at, (x & 0xFF) as u8).unwrap_or_else(|_| ());
set_at(v, at + 1, (x >> 8u16) as u8).unwrap_or_else(|_| ());
}

pub(crate) fn audit_set_u32_le(v: &mut Vec<u8>, at: u64, x: u32) {
set_at(v, at, (x & 0xFF) as u8).unwrap_or_else(|_| ());
set_at(v, at + 1, ((x >> 8u32) & 0xFF) as u8).unwrap_or_else(|_| ());
set_at(v, at + 2, ((x >> 16u32) & 0xFF) as u8).unwrap_or_else(|_| ());
set_at(v, at + 3, ((x >> 24u32) & 0xFF) as u8).unwrap_or_else(|_| ());
}

pub(crate) fn audit_set_u64_le(v: &mut Vec<u8>, at: u64, x: u64) {
audit_set_u32_le(v, at, (x & 0xFFFF_FFFF) as u32);
audit_set_u32_le(v, at + 4, (x >> 32u64) as u32);
}

pub(crate) fn audit_patch_name(s: &mut ByteSink, at: u64, text: &[u8]) {
let _ = s.patch_bytes(at, text);
}

/// Builds a minimal PE32+ image with one .idata section starting at RVA 0x1000 and file offset 0x200.
pub(crate) fn audit_pe_shell(idata_size: u64, import_size: u32) -> Vec<u8> {
let total: u64 = 0x200 + idata_size;
let mut s: ByteSink = ByteSink::with_capacity(total);
s.zeros(total);
let _ = s.patch_u16_le(0, PE_DOS_MAGIC);
let _ = s.patch_u32_le(0x3C, 0x40);
let _ = s.patch_u32_le(0x40, PE_SIGNATURE);
let coff: u64 = 0x44;
let _ = s.patch_u16_le(coff, PE_MACHINE_AMD64);
let _ = s.patch_u16_le(coff + 2, 1);
let _ = s.patch_u16_le(coff + 16, 240);
let opt: u64 = coff + 20;
let _ = s.patch_u16_le(opt, PE32_PLUS_MAGIC);
let _ = s.patch_u32_le(opt + 32, 0x1000);
let _ = s.patch_u32_le(opt + 36, 0x200);
let _ = s.patch_u32_le(opt + 56, (0x1000 + idata_size) as u32);
let _ = s.patch_u32_le(opt + 60, 0x200);
let _ = s.patch_u32_le(opt + 108, 16);
let dirs: u64 = opt + 112;
let _ = s.patch_u32_le(dirs + 8, 0x1000);
let _ = s.patch_u32_le(dirs + 12, import_size);
let table: u64 = opt + 240;
audit_patch_name(&mut s, table, b".idata");
let _ = s.patch_u32_le(table + 8, idata_size as u32);
let _ = s.patch_u32_le(table + 12, 0x1000);
let _ = s.patch_u32_le(table + 16, idata_size as u32);
let _ = s.patch_u32_le(table + 20, 0x200);
let _ = s.patch_u32_le(table + 36, PE_SCN_MEM_READ);
s.into_vec()
}

pub(crate) fn audit_plan_err(bytes: &[u8], file_size: u64) -> Option<CodeSignError> {
match 'try_1: {
let _ = match plan_adhoc(bytes, file_size, "com.example.audit") { Ok(v) => v, Err(e) => break 'try_1 Err(e) };
Ok(None)
} { Ok(v) => v, Err(e) => Some(e), }
}

/// Minimal Mach-O 64 image with __PAGEZERO, __TEXT (with one __text section), __DATA (with one
/// zerofill __bss section), __LINKEDIT, LC_SYMTAB, LC_DYLD_CHAINED_FIXUPS, LC_DYLD_EXPORTS_TRIE,
/// and LC_CODE_SIGNATURE at 0x500.
pub(crate) fn audit_macho_image() -> Vec<u8> {
let cmds: u64 = 72 + 152 + 152 + 72 + 24 + 16 + 16 + 16;
let mut s: ByteSink = ByteSink::with_capacity(0x600);
s.zeros(0x600);
let _ = s.patch_u32_le(0, MH_MAGIC_64);
let _ = s.patch_u32_le(4, CPU_TYPE_ARM64);
let _ = s.patch_u32_le(MH_FILETYPE_OFF, MH_EXECUTE);
let _ = s.patch_u32_le(MH_NCMDS_OFF, 8);
let _ = s.patch_u32_le(MH_SIZEOFCMDS_OFF, cmds as u32);
let mut at: u64 = MACH_HEADER_LEN;
// 1. __PAGEZERO (filesize 0, huge vmsize).
let _ = s.patch_u32_le(at, LC_SEGMENT_64);
let _ = s.patch_u32_le(at + 4, 72);
audit_patch_name(&mut s, at + SEGMENT64_SEGNAME_OFF, b"__PAGEZERO");
let _ = s.patch_u64_le(at + SEGMENT64_VMSIZE_OFF, 0x1_0000_0000);
at += 72;
// 2. __TEXT [0, 0x300) with __text [0x280, 0x2C0).
let _ = s.patch_u32_le(at, LC_SEGMENT_64);
let _ = s.patch_u32_le(at + 4, 152);
audit_patch_name(&mut s, at + SEGMENT64_SEGNAME_OFF, b"__TEXT");
let _ = s.patch_u64_le(at + SEGMENT64_VMSIZE_OFF, 0x4000);
let _ = s.patch_u64_le(at + SEGMENT64_FILESIZE_OFF, 0x300);
let _ = s.patch_u32_le(at + SEGMENT64_NSECTS_OFF, 1);
audit_patch_name(&mut s, at + 72 + SECTION64_SECTNAME_OFF, b"__text");
audit_patch_name(&mut s, at + 72 + SECTION64_SEGNAME_OFF, b"__TEXT");
let _ = s.patch_u64_le(at + 72 + SECTION64_SIZE_OFF, 0x40);
let _ = s.patch_u32_le(at + 72 + SECTION64_OFFSET_OFF, 0x280);
at += 152;
// 3. __DATA [0x300, 0x380) with S_ZEROFILL __bss (size 0x10000, offset 0).
let _ = s.patch_u32_le(at, LC_SEGMENT_64);
let _ = s.patch_u32_le(at + 4, 152);
audit_patch_name(&mut s, at + SEGMENT64_SEGNAME_OFF, b"__DATA");
let _ = s.patch_u64_le(at + SEGMENT64_FILEOFF_OFF, 0x300);
let _ = s.patch_u64_le(at + SEGMENT64_FILESIZE_OFF, 0x80);
let _ = s.patch_u32_le(at + SEGMENT64_NSECTS_OFF, 1);
audit_patch_name(&mut s, at + 72 + SECTION64_SECTNAME_OFF, b"__bss");
audit_patch_name(&mut s, at + 72 + SECTION64_SEGNAME_OFF, b"__DATA");
let _ = s.patch_u64_le(at + 72 + SECTION64_SIZE_OFF, 0x10000);
let _ = s.patch_u32_le(at + 72 + SECTION64_FLAGS_OFF, 0x01);
at += 152;
// 4. __LINKEDIT [0x400, 0x600).
let _ = s.patch_u32_le(at, LC_SEGMENT_64);
let _ = s.patch_u32_le(at + 4, 72);
audit_patch_name(&mut s, at + SEGMENT64_SEGNAME_OFF, b"__LINKEDIT");
let _ = s.patch_u64_le(at + SEGMENT64_FILEOFF_OFF, 0x400);
let _ = s.patch_u64_le(at + SEGMENT64_FILESIZE_OFF, 0x200);
at += 72;
// 5. LC_SYMTAB: symtab [0x400, 0x420), strtab [0x420, 0x440).
let _ = s.patch_u32_le(at, LC_SYMTAB);
let _ = s.patch_u32_le(at + 4, 24);
let _ = s.patch_u32_le(at + 8, 0x400);
let _ = s.patch_u32_le(at + 12, 2);
let _ = s.patch_u32_le(at + 16, 0x420);
let _ = s.patch_u32_le(at + 20, 0x20);
at += 24;
// 6. LC_DYLD_CHAINED_FIXUPS [0x440, 0x460).
let _ = s.patch_u32_le(at, LC_DYLD_CHAINED_FIXUPS);
let _ = s.patch_u32_le(at + 4, 16);
let _ = s.patch_u32_le(at + LINKEDIT_DATA_DATAOFF_OFF, 0x440);
let _ = s.patch_u32_le(at + LINKEDIT_DATA_DATASIZE_OFF, 0x20);
at += 16;
// 7. LC_DYLD_EXPORTS_TRIE [0x460, 0x480).
let _ = s.patch_u32_le(at, LC_DYLD_EXPORTS_TRIE);
let _ = s.patch_u32_le(at + 4, 16);
let _ = s.patch_u32_le(at + LINKEDIT_DATA_DATAOFF_OFF, 0x460);
let _ = s.patch_u32_le(at + LINKEDIT_DATA_DATASIZE_OFF, 0x20);
at += 16;
// 8. LC_CODE_SIGNATURE [0x500, 0x600).
let _ = s.patch_u32_le(at, LC_CODE_SIGNATURE);
let _ = s.patch_u32_le(at + 4, 16);
let _ = s.patch_u32_le(at + LINKEDIT_DATA_DATAOFF_OFF, 0x500);
let _ = s.patch_u32_le(at + LINKEDIT_DATA_DATASIZE_OFF, 0x100);
s.into_vec()
}

#[test]
fn pe_offset_and_checksum_offset_return_none_on_truncated_dos_headers() {
rt::testing::check(|| {
assert!(matches!(pe_offset(b""), None));
assert!(matches!(pe_offset(b"M"), None));
assert!(matches!(pe_offset(b"MZ"), None));
assert!(matches!(checksum_offset(b"MZ"), None));
let mut short_dos: Vec<u8> = vec![0; 63];
audit_set_u16_le(&mut short_dos, 0, PE_DOS_MAGIC);
assert!(matches!(pe_offset(&short_dos), None));
assert!(matches!(checksum_offset(&short_dos), None));
let mut full_dos: Vec<u8> = vec![0; 64];
audit_set_u16_le(&mut full_dos, 0, PE_DOS_MAGIC);
audit_set_u32_le(&mut full_dos, 0x3C, 0x80);
assert!(pe_offset(&full_dos) == Some(0x80));
assert!(checksum_offset(&full_dos) == Some(0x80 + 88));
Ok(())
});
}

#[test]
fn pe_checksum_excludes_a_trailing_odd_byte_covered_by_the_checksum_field() {
rt::testing::check(|| {
assert_eq!(pe_checksum(b"\x01\x02\x03", 0), 3);
assert_eq!(pe_checksum(b"\x01\x02\x03", 1), 3);
assert_eq!(pe_checksum(b"\x01\x02\x03", 2), 0x0204);
assert_eq!(pe_checksum(b"\x01\x02\x03", 3), 0x0207);
assert_eq!(pe_checksum(b"\x01", 0), 1);
assert_eq!(pe_checksum(b"\x01", 1), 2);
assert_eq!(pe_checksum(b"\x01\x02\x03\x04\x05", 0), 10);
assert_eq!(pe_checksum(b"\x01\x02\x03\x04\x05", 1), 5);
Ok(())
});
}

#[test]
fn parse_imports_enforces_descriptor_total_thunk_and_string_byte_budgets() {
rt::testing::check(|| {
// 1. Descriptor count capped at PE_MAX_IMPORT_DESCRIPTORS even when import_size is larger.
let desc_count: u64 = 4100;
let desc_bytes: u64 = (desc_count + 1) * 20;
let mut img_desc: Vec<u8> = audit_pe_shell(desc_bytes + 64, (desc_count * 20) as u32);
let name_off: u64 = 0x200 + desc_bytes;
set_at(&mut img_desc, name_off, b'a').unwrap_or_else(|_| ());
let name_rva: u32 = (0x1000 + desc_bytes) as u32;
for i in 0u64..desc_count {
audit_set_u32_le(&mut img_desc, 0x200 + i * 20 + 12, name_rva);
}
let f_desc: PeFile = match parse_pe(&img_desc) { Some(v) => v, None => (return Err(AuditError::Bad.into())) };
assert_eq!(parse_imports(&img_desc, &f_desc).len() as u64, PE_MAX_IMPORT_DESCRIPTORS);
// 2. Total ordinal thunks capped at PE_MAX_IMPORT_THUNKS across descriptors aliasing one table.
let per_table: u64 = 10_000;
let alias_descs: u64 = 8;
let thunk_rel: u64 = (alias_descs + 1) * 20;
let thunk_bytes: u64 = (per_table + 1) * 8;
let mut img_ord: Vec<u8> = audit_pe_shell(thunk_rel + thunk_bytes + 16, (alias_descs * 20) as u32);
let dll_rel: u64 = thunk_rel + thunk_bytes;
set_at(&mut img_ord, 0x200 + dll_rel, b'x').unwrap_or_else(|_| ());
for i in 0u64..alias_descs {
audit_set_u32_le(&mut img_ord, 0x200 + i * 20, (0x1000 + thunk_rel) as u32);
audit_set_u32_le(&mut img_ord, 0x200 + i * 20 + 12, (0x1000 + dll_rel) as u32);
}
for j in 0u64..per_table {
audit_set_u64_le(&mut img_ord, 0x200 + thunk_rel + j * 8, 0x8000_0000_0000_0001);
}
let f_ord: PeFile = match parse_pe(&img_ord) { Some(v) => v, None => (return Err(AuditError::Bad.into())) };
let imp_ord: Vec<PeImport> = parse_imports(&img_ord, &f_ord);
let mut total_ord: u64 = 0;
for imp in imp_ord.iter() {
total_ord += imp.ordinals.len() as u64;
}
assert_eq!(total_ord, PE_MAX_IMPORT_THUNKS);
// 3. Separate DLL-name and function-name string budgets each cap at PE_MAX_IMPORT_STRING_BYTES
//    (including invalid UTF-8 expansion).
let named_thunks: u64 = 1600;
let nt_rel: u64 = 40;
let hint_rel: u64 = nt_rel + (named_thunks + 1) * 8;
let raw_name_len: u64 = 4000;
let mut img_str: Vec<u8> = audit_pe_shell(hint_rel + 2 + raw_name_len + 16, 40);
let ndll_rel: u64 = hint_rel + 2 + raw_name_len + 1;
set_at(&mut img_str, 0x200 + ndll_rel, b'z').unwrap_or_else(|_| ());
audit_set_u32_le(&mut img_str, 0x200, (0x1000 + nt_rel) as u32);
audit_set_u32_le(&mut img_str, 0x200 + 12, (0x1000 + ndll_rel) as u32);
let hint_rva: u64 = 0x1000 + hint_rel;
for j in 0u64..named_thunks {
audit_set_u64_le(&mut img_str, 0x200 + nt_rel + j * 8, hint_rva);
}
for k in 0u64..raw_name_len {
set_at(&mut img_str, 0x200 + hint_rel + 2 + k, 0xFF).unwrap_or_else(|_| ());
}
let f_str: PeFile = match parse_pe(&img_str) { Some(v) => v, None => (return Err(AuditError::Bad.into())) };
let imp_str: Vec<PeImport> = parse_imports(&img_str, &f_str);
let mut dll_bytes: u64 = 0;
let mut fn_bytes: u64 = 0;
let mut total_fns: u64 = 0;
for imp in imp_str.iter() {
dll_bytes += imp.dll.len() as u64;
for fn_name in imp.functions.iter() {
fn_bytes += fn_name.len() as u64;
total_fns += 1;
}
}
assert!(dll_bytes <= PE_MAX_IMPORT_STRING_BYTES);
assert!(fn_bytes <= PE_MAX_IMPORT_STRING_BYTES);
assert!(total_fns > 0 && total_fns < named_thunks);
Ok(())
});
}

#[test]
fn read_uleb128_and_read_sleb128_preserve_cursor_offset_on_failure() {
rt::testing::check(|| {
let bad_u: [&[u8]; 4] = [&b""[..], &b"\x80\x80"[..], &b"\x80\x80\x80\x80\x80\x80\x80\x80\x80\x02"[..], &b"\x80\x80\x80\x80\x80\x80\x80\x80\x80\x80\x01"[..]];
for &sample in bad_u.iter() {
let mut c0 = SpanCursor::new(sample);
assert!(matches!(read_uleb128(&mut c0), None) && c0.offset() == 0);
let mut padded: Vec<u8> = vec![0xAA];
padded.extend_from_slice(sample);
let mut c1 = SpanCursor::new(&padded);
assert!(c1.seek(1));
assert!(matches!(read_uleb128(&mut c1), None) && c1.offset() == 1);
}
let bad_s: [&[u8]; 5] = [&b""[..], &b"\x80\x80"[..], &b"\x80\x80\x80\x80\x80\x80\x80\x80\x80\x02"[..], &b"\xff\xff\xff\xff\xff\xff\xff\xff\xff\x03"[..], &b"\x80\x80\x80\x80\x80\x80\x80\x80\x80\x80\x01"[..]];
for &sample in bad_s.iter() {
let mut c0 = SpanCursor::new(sample);
assert!(matches!(read_sleb128(&mut c0), None) && c0.offset() == 0);
let mut padded: Vec<u8> = vec![0xBB];
padded.extend_from_slice(sample);
let mut c1 = SpanCursor::new(&padded);
assert!(c1.seek(1));
assert!(matches!(read_sleb128(&mut c1), None) && c1.offset() == 1);
}
let mut ok_u = SpanCursor::new(b"\x81\x01");
assert!(read_uleb128(&mut ok_u) == Some(129) && ok_u.offset() == 2);
let mut ok_s = SpanCursor::new(b"\xFF\x00");
assert!(read_sleb128(&mut ok_s) == Some(127) && ok_s.offset() == 2);
Ok(())
});
}

#[test]
fn macho64_noise_ranges_and_load_commands_reject_overflowing_offsets_and_short_buffers() {
rt::testing::check(|| {
let base: Vec<u8> = audit_macho_image();
let f1: Mach64File = match parse_macho64(&base) { Some(v) => v, None => (return Err(AuditError::Bad.into())) };
let ov_uuid: Mach64File = Mach64File { uuid_command: Some(u64::MAX), ..f1 };
assert_eq!(noise_ranges(&base, &ov_uuid).len() as u64, 1);
let f2: Mach64File = match parse_macho64(&base) { Some(v) => v, None => (return Err(AuditError::Bad.into())) };
let near_uuid: Mach64File = Mach64File { uuid_command: Some(u64::MAX - 8), code_signature: None, ..f2 };
assert_eq!(noise_ranges(&base, &near_uuid).len() as u64, 0);
let f3: Mach64File = match parse_macho64(&base) { Some(v) => v, None => (return Err(AuditError::Bad.into())) };
let at_uuid: Mach64File = Mach64File { uuid_command: Some(16), code_signature: None, ..f3 };
let short_buf: Vec<u8> = vec![0; (16 + LC_PAYLOAD_OFF + 15) as usize];
assert_eq!(noise_ranges(&short_buf, &at_uuid).len() as u64, 0);
let exact_buf: Vec<u8> = vec![0; (16 + LC_PAYLOAD_OFF + 16) as usize];
let got: Vec<NoiseRange> = noise_ranges(&exact_buf, &at_uuid);
assert!(got.len() == 1 && got[0].start == 24 && got[0].end == 40 && matches!(got[0].reason, NoiseReason::Uuid));
let f4: Mach64File = match parse_macho64(&base) { Some(v) => v, None => (return Err(AuditError::Bad.into())) };
let ov_first: Mach64File = Mach64File { slice_offset: u64::MAX - 1, ..f4 };
assert!(matches!(load_commands(&ov_first), None));
let f5: Mach64File = match parse_macho64(&base) { Some(v) => v, None => (return Err(AuditError::Bad.into())) };
let hdr_small: MachHeader = MachHeader { sizeofcmds: 16, ..f5.header };
let ov_end: Mach64File = Mach64File { header: hdr_small, slice_offset: u64::MAX - MACH_HEADER_LEN, slice_size: MACH_HEADER_LEN + 16, ..f5 };
assert!(matches!(load_commands(&ov_end), None));
Ok(())
});
}

#[test]
fn plan_adhoc_rejects_non_signature_regions_ending_past_sig_off() {
rt::testing::check(|| {
let base: Vec<u8> = audit_macho_image();
let header_end: u64 = MACH_HEADER_LEN + 72 + 152 + 152 + 72 + 24 + 16 + 16 + 16;
assert!(matches!(audit_plan_err(&(&base)[..header_end as usize], base.len() as u64), None));
let text_cmd: u64 = MACH_HEADER_LEN + 72;
let data_cmd: u64 = text_cmd + 152;
let linkedit_cmd: u64 = data_cmd + 152;
let sym_cmd: u64 = linkedit_cmd + 72;
let fix_cmd: u64 = sym_cmd + 24;
let trie_cmd: u64 = fix_cmd + 16;
// Non-__LINKEDIT segment extending past sig_off (0x500).
let mut bad_seg: Vec<u8> = rt::clone_vec(&base);
audit_set_u64_le(&mut bad_seg, data_cmd + SEGMENT64_FILESIZE_OFF, 0x201);
assert!(audit_plan_err(&bad_seg, bad_seg.len() as u64) == Some(CodeSignError::BadSignature));
// Non-__LINKEDIT segment overflowing fileoff + filesize.
let mut ov_seg: Vec<u8> = rt::clone_vec(&base);
audit_set_u64_le(&mut ov_seg, data_cmd + SEGMENT64_FILEOFF_OFF, u64::MAX);
audit_set_u64_le(&mut ov_seg, data_cmd + SEGMENT64_FILESIZE_OFF, 1);
assert!(audit_plan_err(&ov_seg, ov_seg.len() as u64) == Some(CodeSignError::BadSignature));
// File-backed section extending past sig_off.
let mut bad_sec: Vec<u8> = rt::clone_vec(&base);
audit_set_u64_le(&mut bad_sec, text_cmd + 72 + SECTION64_SIZE_OFF, 0x281);
assert!(audit_plan_err(&bad_sec, bad_sec.len() as u64) == Some(CodeSignError::BadSignature));
// LC_SYMTAB symtab and strtab extending past sig_off.
let mut bad_sym: Vec<u8> = rt::clone_vec(&base);
audit_set_u32_le(&mut bad_sym, sym_cmd + 12, 17);
assert!(audit_plan_err(&bad_sym, bad_sym.len() as u64) == Some(CodeSignError::BadSignature));
let mut bad_str: Vec<u8> = rt::clone_vec(&base);
audit_set_u32_le(&mut bad_str, sym_cmd + 20, 0xE1);
assert!(audit_plan_err(&bad_str, bad_str.len() as u64) == Some(CodeSignError::BadSignature));
// LC_DYLD_CHAINED_FIXUPS extending past sig_off.
let mut bad_fix: Vec<u8> = rt::clone_vec(&base);
audit_set_u32_le(&mut bad_fix, fix_cmd + LINKEDIT_DATA_DATASIZE_OFF, 0xC1);
assert!(audit_plan_err(&bad_fix, bad_fix.len() as u64) == Some(CodeSignError::BadSignature));
// LC_DYLD_EXPORTS_TRIE extending past sig_off.
let mut bad_trie: Vec<u8> = rt::clone_vec(&base);
audit_set_u32_le(&mut bad_trie, trie_cmd + LINKEDIT_DATA_DATASIZE_OFF, 0xA1);
assert!(audit_plan_err(&bad_trie, bad_trie.len() as u64) == Some(CodeSignError::BadSignature));
Ok(())
});
}

pub(crate) fn audit_write_bytes(v: &mut Vec<u8>, at: u64, text: &[u8]) {
let mut i: u64 = 0;
while i < text.len() as u64 {
set_at(v, at + i, text[i as usize]).unwrap_or_else(|_| ());
i += 1;
}
}

#[test]
fn pe_function_name_budget_exhaustion_does_not_hide_later_dlls() {
rt::testing::check(|| {
// Two descriptors plus terminator: DLL #1 fills the 4 MiB function-name budget via 1600
// aliased thunks pointing to 4000 bytes of 0xFF (12,000 decoded UTF-8 bytes each).
let named_thunks: u64 = 1600;
let desc_bytes: u64 = 3 * 20;
let nt1_rel: u64 = desc_bytes;
let nt2_rel: u64 = nt1_rel + (named_thunks + 1) * 8;
let hint_rel: u64 = nt2_rel + 2 * 8;
let raw_name_len: u64 = 4000;
let dll1_rel: u64 = hint_rel + 2 + raw_name_len + 1;
let dll2_rel: u64 = dll1_rel + 32;
let mut img: Vec<u8> = audit_pe_shell(dll2_rel + 64, desc_bytes as u32);
audit_set_u32_le(&mut img, 0x200, (0x1000 + nt1_rel) as u32);
audit_set_u32_le(&mut img, 0x200 + 12, (0x1000 + dll1_rel) as u32);
audit_set_u32_le(&mut img, 0x200 + 20, (0x1000 + nt2_rel) as u32);
audit_set_u32_le(&mut img, 0x200 + 32, (0x1000 + dll2_rel) as u32);
let hint_rva: u64 = 0x1000 + hint_rel;
for j in 0u64..named_thunks {
audit_set_u64_le(&mut img, 0x200 + nt1_rel + j * 8, hint_rva);
}
audit_set_u64_le(&mut img, 0x200 + nt2_rel, hint_rva);
for k in 0u64..raw_name_len {
set_at(&mut img, 0x200 + hint_rel + 2 + k, 0xFF).unwrap_or_else(|_| ());
}
audit_write_bytes(&mut img, 0x200 + dll1_rel, b"kernel32.dll");
audit_write_bytes(&mut img, 0x200 + dll2_rel, b"libgcc_s_seh-1.dll");
let file: PeFile = match parse_pe(&img) { Some(v) => v, None => (return Err(AuditError::Bad.into())) };
let imports: Vec<PeImport> = parse_imports(&img, &file);
assert_eq!(imports.len() as u64, 2);
assert_eq!(&*imports[0].dll, "kernel32.dll");
assert_eq!(&*imports[1].dll, "libgcc_s_seh-1.dll");
assert!(!imports[0].functions.is_empty() && (imports[0].functions.len() as u64) < named_thunks);
assert_eq!(imports[1].functions.len() as u64, 0);
let dlls: Vec<Str> = imported_dlls(&img, &file);
assert!(dlls.len() == 2 && dlls[0] == "kernel32.dll" && dlls[1] == "libgcc_s_seh-1.dll");
let checked: Vec<Str> = match try_imported_dlls(&img, &file) { Some(v) => v, None => (return Err(AuditError::Bad.into())) };
assert!(checked.len() == 2 && checked[0] == "kernel32.dll" && checked[1] == "libgcc_s_seh-1.dll");
let bad: Vec<Str> = forbidden_dll_imports(&img, &file);
assert!(bad.len() == 1 && bad[0] == "libgcc_s_seh-1.dll");
Ok(())
});
}

#[test]
fn try_imported_dlls_returns_none_on_dll_name_budget_or_descriptor_cap_exhaustion() {
rt::testing::check(|| {
// 1. Aliased 4095-byte DLL names: 1024 * 4095 = 4,193,280 <= 4 MiB fits; 1025 exceeds 4 MiB.
let name_len: u64 = 4095;
let max_fit: u64 = 1024;
let over_fit: u64 = 1025;
let desc_bytes: u64 = (over_fit + 1) * 20;
let delay_rel = desc_bytes + name_len + 16;
let mut img_fit: Vec<u8> = audit_pe_shell(delay_rel + 64, ((max_fit + 1) * 20) as u32);
let long_rva: u32 = (0x1000 + desc_bytes) as u32;
for k in 0u64..name_len {
set_at(&mut img_fit, 0x200 + desc_bytes + k, b'd').unwrap_or_else(|_| ());
}
for i in 0u64..max_fit {
audit_set_u32_le(&mut img_fit, 0x200 + i * 20 + 12, long_rva);
}
let f_fit: PeFile = match parse_pe(&img_fit) { Some(v) => v, None => (return Err(AuditError::Bad.into())) };
let got_fit: Vec<Str> = match try_imported_dlls(&img_fit, &f_fit) { Some(v) => v, None => (return Err(AuditError::Bad.into())) };
assert_eq!(got_fit.len() as u64, max_fit);
let mut img_over: Vec<u8> = rt::clone_vec(&img_fit);
let import_size_off: u64 = 0x44 + 20 + 112 + 12;
audit_set_u32_le(&mut img_over, import_size_off, ((over_fit + 1) * 20) as u32);
audit_set_u32_le(&mut img_over, 0x200 + max_fit * 20 + 12, long_rva);
let f_over: PeFile = match parse_pe(&img_over) { Some(v) => v, None => (return Err(AuditError::Bad.into())) };
assert!(matches!(try_imported_dlls(&img_over, &f_over), None));
assert_eq!(imported_dlls(&img_over, &f_over).len() as u64, max_fit);
assert_eq!(parse_imports(&img_over, &f_over).len() as u64, max_fit);
// 2. Descriptor count: 4096 non-zero descriptors + 1 zero terminator fit (import_size 0 or 4097 * 20);
//    a non-zero 4097th descriptor fails closed for both import_size > 4096 * 20 and 0.
let over_descs: u64 = PE_MAX_IMPORT_DESCRIPTORS + 1;
let dir_bytes: u64 = (over_descs + 1) * 20;
let cap_delay_rel = dir_bytes + 16;
let mut img_cap: Vec<u8> = audit_pe_shell(cap_delay_rel + 64, 0);
let short_rva: u32 = (0x1000 + dir_bytes) as u32;
set_at(&mut img_cap, 0x200 + dir_bytes, b'a').unwrap_or_else(|_| ());
for i in 0u64..PE_MAX_IMPORT_DESCRIPTORS {
audit_set_u32_le(&mut img_cap, 0x200 + i * 20 + 12, short_rva);
}
let f_exact_zero: PeFile = match parse_pe(&img_cap) { Some(v) => v, None => (return Err(AuditError::Bad.into())) };
let got_exact_zero: Vec<Str> = match try_imported_dlls(&img_cap, &f_exact_zero) { Some(v) => v, None => (return Err(AuditError::Bad.into())) };
assert_eq!(got_exact_zero.len() as u64, PE_MAX_IMPORT_DESCRIPTORS);
// 4096 non-zero descriptors + 1 zero terminator fits when import_size = 4097 * 20.
audit_set_u32_le(&mut img_cap, import_size_off, (over_descs * 20) as u32);
let f_exact_sized: PeFile = match parse_pe(&img_cap) { Some(v) => v, None => (return Err(AuditError::Bad.into())) };
let got_exact_sized: Vec<Str> = match try_imported_dlls(&img_cap, &f_exact_sized) { Some(v) => v, None => (return Err(AuditError::Bad.into())) };
assert_eq!(got_exact_sized.len() as u64, PE_MAX_IMPORT_DESCRIPTORS);
// Non-zero 4097th descriptor at index 4096: rejected when import_size is 0 or 4097 * 20,
// and import_size = 4096 * 20 without a 20-byte zero terminator also fails closed.
audit_set_u32_le(&mut img_cap, 0x200 + PE_MAX_IMPORT_DESCRIPTORS * 20 + 12, short_rva);
audit_set_u32_le(&mut img_cap, import_size_off, 0);
let f_over_zero: PeFile = match parse_pe(&img_cap) { Some(v) => v, None => (return Err(AuditError::Bad.into())) };
assert!(matches!(try_imported_dlls(&img_cap, &f_over_zero), None));
audit_set_u32_le(&mut img_cap, import_size_off, (over_descs * 20) as u32);
let f_over_sized: PeFile = match parse_pe(&img_cap) { Some(v) => v, None => (return Err(AuditError::Bad.into())) };
assert!(matches!(try_imported_dlls(&img_cap, &f_over_sized), None));
audit_set_u32_le(&mut img_cap, import_size_off, (PE_MAX_IMPORT_DESCRIPTORS * 20) as u32);
let f_unterm_sized: PeFile = match parse_pe(&img_cap) { Some(v) => v, None => (return Err(AuditError::Bad.into())) };
assert!(matches!(try_imported_dlls(&img_cap, &f_unterm_sized), None));
// Restore 4096 non-zero descriptors + 1 zero terminator (import_size = 4097 * 20) for step 3.
audit_set_u32_le(&mut img_cap, 0x200 + PE_MAX_IMPORT_DESCRIPTORS * 20 + 12, 0);
audit_set_u32_le(&mut img_cap, import_size_off, (over_descs * 20) as u32);
// 3. Delay-load shares the 4 MiB DLL-name budget and 4096-descriptor cap with eager imports.
let delay_dir_off: u64 = 0x44 + 20 + 112 + 13 * 8;
audit_set_u32_pair(&mut img_fit, delay_dir_off, (0x1000 + delay_rel) as u32, 64);
audit_set_u32_pair(&mut img_fit, 0x200 + delay_rel, 1, long_rva);
let f_delay_over = match parse_pe(&img_fit) { Some(v) => v, None => (return Err(AuditError::Bad.into())) };
assert!(matches!(try_imported_dlls(&img_fit, &f_delay_over), None));
assert_eq!(imported_dlls(&img_fit, &f_delay_over).len() as u64, max_fit);
audit_set_u32_pair(&mut img_cap, delay_dir_off, (0x1000 + cap_delay_rel) as u32, 64);
let f_cap_term = match parse_pe(&img_cap) { Some(v) => v, None => (return Err(AuditError::Bad.into())) };
assert_eq!((match try_imported_dlls(&img_cap, &f_cap_term) { Some(v) => v, None => (return Err(AuditError::Bad.into())) }).len() as u64, PE_MAX_IMPORT_DESCRIPTORS);
audit_set_u32_pair(&mut img_cap, 0x200 + cap_delay_rel, 1, short_rva);
assert!(matches!(try_imported_dlls(&img_cap, &f_cap_term), None));
Ok(())
});
}

pub(crate) fn audit_macho_repeated_cmd(cmd: u32, cmdsize: u32, count: u32) -> Vec<u8> {
let total_cmds: u64 = cmdsize as u64 * count as u64;
let mut buf: Vec<u8> = vec![0; (MACH_HEADER_LEN + total_cmds) as usize];
audit_set_u32_le(&mut buf, 0, MH_MAGIC_64);
audit_set_u32_le(&mut buf, 4, CPU_TYPE_ARM64);
audit_set_u32_le(&mut buf, MH_FILETYPE_OFF, MH_EXECUTE);
audit_set_u32_le(&mut buf, MH_NCMDS_OFF, count);
audit_set_u32_le(&mut buf, MH_SIZEOFCMDS_OFF, total_cmds as u32);
for i in 0u64..count as u64 {
let at: u64 = MACH_HEADER_LEN + i * cmdsize as u64;
audit_set_u32_le(&mut buf, at, cmd);
audit_set_u32_le(&mut buf, at + 4, cmdsize);
}
buf
}

#[test]
fn parse_macho64_at_rejects_duplicate_lc_dysymtab_and_lc_dyld_chained_fixups() {
rt::testing::check(|| {
let one_ds: Vec<u8> = audit_macho_repeated_cmd(LC_DYSYMTAB, 80, 1);
assert!(matches!(parse_macho64_at(&one_ds, 0, one_ds.len() as u64), Some(_)));
let two_ds: Vec<u8> = audit_macho_repeated_cmd(LC_DYSYMTAB, 80, 2);
assert!(matches!(parse_macho64_at(&two_ds, 0, two_ds.len() as u64), None));
let one_fix: Vec<u8> = audit_macho_repeated_cmd(LC_DYLD_CHAINED_FIXUPS, 16, 1);
assert!(matches!(parse_macho64_at(&one_fix, 0, one_fix.len() as u64), Some(_)));
let two_fix: Vec<u8> = audit_macho_repeated_cmd(LC_DYLD_CHAINED_FIXUPS, 16, 2);
assert!(matches!(parse_macho64_at(&two_fix, 0, two_fix.len() as u64), None));
Ok(())
});
}

#[test]
fn plan_adhoc_bounds_section_relocations_and_lc_dysymtab_tables_against_sig_off() {
rt::testing::check(|| {
let base: Vec<u8> = audit_macho_image();
let sig_off: u64 = 0x500;
let text_sec: u64 = MACH_HEADER_LEN + 72 + 72;
let bss_sec: u64 = MACH_HEADER_LEN + 72 + 152 + 72;
// Section64 relocations (8 bytes each) checked on both file-backed and zerofill sections.
let sec_offsets: [u64; 2] = [text_sec, bss_sec];
for &sec_at in sec_offsets.iter() {
let mut ok_rel: Vec<u8> = rt::clone_vec(&base);
audit_set_u32_le(&mut ok_rel, sec_at + SECTION64_RELOFF_OFF, (sig_off - 16) as u32);
audit_set_u32_le(&mut ok_rel, sec_at + SECTION64_NRELOC_OFF, 2);
assert!(matches!(audit_plan_err(&ok_rel, ok_rel.len() as u64), None));
let mut bad_rel: Vec<u8> = rt::clone_vec(&base);
audit_set_u32_le(&mut bad_rel, sec_at + SECTION64_RELOFF_OFF, (sig_off - 15) as u32);
audit_set_u32_le(&mut bad_rel, sec_at + SECTION64_NRELOC_OFF, 2);
assert!(audit_plan_err(&bad_rel, bad_rel.len() as u64) == Some(CodeSignError::BadSignature));
let mut empty_rel: Vec<u8> = rt::clone_vec(&base);
audit_set_u32_le(&mut empty_rel, sec_at + SECTION64_RELOFF_OFF, (sig_off + 0x40) as u32);
audit_set_u32_le(&mut empty_rel, sec_at + SECTION64_NRELOC_OFF, 0);
assert!(matches!(audit_plan_err(&empty_rel, empty_rel.len() as u64), None));
}
// Append LC_DYSYMTAB (80 bytes) at 0x228, still before __text at 0x280.
let old_cmds: u64 = 72 + 152 + 152 + 72 + 24 + 16 + 16 + 16;
let ds_cmd: u64 = MACH_HEADER_LEN + old_cmds;
let mut with_ds: Vec<u8> = rt::clone_vec(&base);
audit_set_u32_le(&mut with_ds, MH_NCMDS_OFF, 9);
audit_set_u32_le(&mut with_ds, MH_SIZEOFCMDS_OFF, (old_cmds + 80) as u32);
audit_set_u32_le(&mut with_ds, ds_cmd, LC_DYSYMTAB);
audit_set_u32_le(&mut with_ds, ds_cmd + 4, 80);
assert!(matches!(audit_plan_err(&with_ds, with_ds.len() as u64), None));
// (offset field, count field, entry count, entry byte size) for all 6 LC_DYSYMTAB tables.
let tables: [(u64, u64, u32, u64); 6] = [(32, 36, 2, 8), (40, 44, 1, 56), (48, 52, 3, 4), (56, 60, 3, 4), (64, 68, 2, 8), (72, 76, 2, 8)];
for &tbl in tables.iter() {
let span_len: u64 = tbl.2 as u64 * tbl.3;
let mut ok_img: Vec<u8> = rt::clone_vec(&with_ds);
audit_set_u32_le(&mut ok_img, ds_cmd + tbl.0, (sig_off - span_len) as u32);
audit_set_u32_le(&mut ok_img, ds_cmd + tbl.1, tbl.2);
assert!(matches!(audit_plan_err(&ok_img, ok_img.len() as u64), None));
let mut bad_img: Vec<u8> = rt::clone_vec(&with_ds);
audit_set_u32_le(&mut bad_img, ds_cmd + tbl.0, (sig_off - span_len + 1) as u32);
audit_set_u32_le(&mut bad_img, ds_cmd + tbl.1, tbl.2);
assert!(audit_plan_err(&bad_img, bad_img.len() as u64) == Some(CodeSignError::BadSignature));
let mut zero_img: Vec<u8> = rt::clone_vec(&with_ds);
audit_set_u32_le(&mut zero_img, ds_cmd + tbl.0, (sig_off + 0x40) as u32);
audit_set_u32_le(&mut zero_img, ds_cmd + tbl.1, 0);
assert!(matches!(audit_plan_err(&zero_img, zero_img.len() as u64), None));
}
Ok(())
});
}

pub(crate) fn audit_pe_checksum_scalar(bytes: &[u8], checksum_offset: u64) -> u32 {
let field_end: u64 = if checksum_offset >= bytes.len() as u64 {
0
} else if bytes.len() as u64 - checksum_offset >= 4 {
checksum_offset + 4
} else {
bytes.len() as u64
};
let mut sum: u64 = 0;
let mut i: u64 = 0;
while i + 1 < bytes.len() as u64 {
let w_end: u64 = i + 2;
if !(checksum_offset < field_end && i < field_end && checksum_offset < w_end) {
sum += bytes[i as usize] as u64 | ((bytes[(i + 1) as usize] as u64) << 8u64);
while sum > 0xFFFF {
sum = (sum & 0xFFFF) + (sum >> 16u64);
}
}
i += 2;
}
if i < bytes.len() as u64 && !(checksum_offset <= i && i < field_end) {
sum += bytes[i as usize] as u64;
while sum > 0xFFFF {
sum = (sum & 0xFFFF) + (sum >> 16u64);
}
}
(sum as u32).wrapping_add(bytes.len() as u64 as u32)
}

#[test]
fn x86_lut_and_scan_x86_64_fast_path_match_decode_instruction_and_truncated_sib() {
rt::testing::check(|| {
assert_eq!(modrm_bytes(&[0x04], 0), 0);
assert_eq!(modrm_bytes(&[0x44], 0), 0);
assert_eq!(modrm_bytes(&[0x84], 0), 0);
assert_eq!(modrm_bytes(&[0xC4], 0), 1);
assert_eq!(modrm_bytes(&[0x04, 0x25], 0), 6);
assert_eq!(modrm_bytes(&[0x04, 0x24], 0), 2);
assert_eq!(modrm_bytes(&[0x44, 0x24], 0), 3);
assert_eq!(modrm_bytes(&[0x84, 0x24], 0), 6);
assert_eq!(decode_instruction(&[0x48, 0x66, 0x05, 1, 2], 0).len, 5);
assert_eq!(decode_instruction(&[0x66, 0x48, 0x05, 1, 2, 3, 4], 0).len, 7);
assert_eq!(decode_instruction(&[0xF6, 0xC0, 0x01], 0).len, 3);
assert_eq!(decode_instruction(&[0xF6, 0xD0], 0).len, 2);
assert_eq!(decode_instruction(&[0x66, 0xF7, 0xC0, 1, 2], 0).len, 5);
assert_eq!(decode_instruction(&[0xF7, 0xC0, 1, 2, 3, 4], 0).len, 6);
// Boundary lengths around 15..17 including 14 prefixes + 1-byte op and 14 prefixes + ModRM.
let mut buf: Vec<u8> = vec![0u8; 20];
let mut i: u64 = 0;
while i < 14 {
buf[i as usize] = 0x66;
i += 1;
}
buf[14] = 0x89;
buf[15] = 0x04;
buf[16] = 0x24;
buf[17] = 0x90;
let sc16: IsaScan = scan_x86_64(&(&buf)[..16]);
let sc17: IsaScan = scan_x86_64(&(&buf)[..17]);
let sc18: IsaScan = scan_x86_64(&(&buf)[..18]);
assert!(sc16.undecodable == 16 && sc16.instructions == 0);
assert!(sc17.undecodable == 2 && sc17.instructions == 1);
assert!(sc18.undecodable == 2 && sc18.instructions == 2);
Ok(())
});
}

#[test]
fn scan_leaks_fast_path_matches_find_strings_on_duplicates_empty_non_printable_and_utf_16le() {
rt::testing::check(|| {
let mut hay: Bytes = Bytes::new();
let mut p: u64 = 0;
while p < 40 {
rt::push_byte(&mut hay, 0);
p += 1;
}
rt::push_bytes(&mut hay, "abc".as_bytes());
rt::push_byte(&mut hay, 0);
rt::push_bytes(&mut hay, "foo_SECRET_foo_bar".as_bytes());
rt::push_byte(&mut hay, 0x01);
rt::push_bytes(&mut hay, &[b'X', b'S', 0, b'E', 0, b'C', 0, b'R', 0, b'E', 0, b'T', 0, 0]);
rt::push_bytes(&mut hay, &[b'a', 0, b'b', 0, b'c', 0, 0]);
while p < 80 {
rt::push_byte(&mut hay, 0xFF);
p += 1;
}
let hv = &hay[..];
let sets: [Vec<Str>; 4] = [Vec::new(), vec![Str::new(), Str::lit("SECRET"), Str::lit("SECRET"), Str::lit("foo")], vec![Str::lit("SECRET"), Str::lit("foo"), Str::lit("abc"), Str::lit("bar"), Str::lit("X"), Str::lit("nonexistent")], vec![Str::lit("\x01"), Str::lit("\x7F"), Str::lit("\x00"), Str::lit("cafe\u{00E9}")]];
for needles in sets.iter() {
let nv = needles;
let got: Vec<LeakFind> = scan_leaks(hv, nv);
let mut exp: Vec<LeakFind> = Vec::new();
for fs in find_strings(hv, 4).iter() {
for nd in nv.iter() {
if fs.text.contains(&**nd) {
exp.push(LeakFind { offset: fs.offset, needle: rt::owned(&nd), utf16: fs.utf16 });
}
}
}
assert!(got == exp);
}
Ok(())
});
}

#[test]
fn pe_checksum_simd_matches_scalar_across_0xff_carries_and_offset_boundaries() {
rt::testing::check(|| {
let mut buf: Vec<u8> = vec![0u8; 515];
let mut i: u64 = 0;
while i < 515 {
buf[i as usize] = 0xFF;
i += 1;
}
let lens: [u64; 10] = [0, 1, 2, 63, 64, 65, 66, 127, 128, 515];
let offs: [u64; 7] = [0, 1, 2, 62, 63, 512, 0xFFFF_FFFF_FFFF_FFFF];
for &l in lens.iter() {
let sl = &(&buf)[..l as usize];
for &o in offs.iter() {
assert_eq!(pe_checksum(sl, o), audit_pe_checksum_scalar(sl, o));
}
}
Ok(())
});
}

#[test]
fn leb128_fast_and_slow_paths_preserve_bounds_and_cursor_on_overflow() {
rt::testing::check(|| {
let uvals: [u64; 6] = [0, 127, 128, 16384, 0x7FFF_FFFF_FFFF_FFFF, 0xFFFF_FFFF_FFFF_FFFF];
for &u in uvals.iter() {
let mut sk: ByteSink = ByteSink::new();
push_uleb128(&mut sk, u);
let mut c = SpanCursor::new(sk.view());
assert!(read_uleb128(&mut c) == Some(u) && c.at_end());
}
let svals: [i64; 7] = [-64, -65, 0, 63, 64, 0x7FFF_FFFF_FFFF_FFFF, -0x7FFF_FFFF_FFFF_FFFF - 1];
for &v in svals.iter() {
let mut sk: ByteSink = ByteSink::new();
push_sleb128(&mut sk, v);
let mut c = SpanCursor::new(sk.view());
assert!(read_sleb128(&mut c) == Some(v) && c.at_end());
}
let bad_u: [u8; 10] = [0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x02];
let mut cu = SpanCursor::new(&bad_u);
assert!(matches!(read_uleb128(&mut cu), None) && cu.offset() == 0);
let bad_s: [u8; 10] = [0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x01];
let mut cs = SpanCursor::new(&bad_s);
assert!(matches!(read_sleb128(&mut cs), None) && cs.offset() == 0);
Ok(())
});
}

#[test]
fn parse_decimal_and_elf64_symbol_vaddr_matching_preserve_overflow_and_utf_8_edge_cases() {
rt::testing::check(|| {
assert!(parse_decimal(b"  18446744073709551615\0") == Some(0xFFFF_FFFF_FFFF_FFFF));
assert!(matches!(parse_decimal(b"18446744073709551616"), None));
assert!(matches!(parse_decimal(b"   \0"), None));
assert!(matches!(parse_decimal(b"12a"), None));
let ef: Elf64File = Elf64File { ehdr: Ehdr { e_type: 2, e_machine: 62, e_version: 1, e_entry: 0, e_phoff: 0, e_shoff: 0, e_flags: 0, e_ehsize: 64, e_phentsize: 56, e_phnum: 0, e_shentsize: 64, e_shnum: 2, e_shstrndx: 0 }, phdrs: Vec::new(), shdrs: Vec::new() };
assert!(matches!(find_section(&[], &ef, ".text"), None));
// Build a 68-symbol ELF64 hitting the count >= 64 strtab pre-scan (unique, prefix, invalid UTF-8, fallback).
let mut st: ByteSink = ByteSink::new();
st.push_u8(0);
let mut syms: ByteSink = ByteSink::new();
syms.zeros(24);
let mut si: u64 = 1;
while si < 68 {
let noff: u32 = st.len() as u32;
let mut info: u8 = 0x11; // STB_GLOBAL | STT_OBJECT
if si == 2 {
st.push_bytes(&[b'a', 0xFF, b'b', 0]);
} else if si == 5 {
st.push_bytes(b"dup_name");
st.push_u8(0);
} else if si == 60 {
st.push_bytes(b"dup_name");
st.push_u8(0);
info = 0x12;
} else if si == 62 {
st.push_bytes(b"prefix_only_sym");
st.push_u8(0);
info = 0x12;
} else if si == 65 {
st.push_bytes(b"unique_fn");
st.push_u8(0);
info = 0x12;
} else {
st.push_bytes(b"sym_x");
st.push_u8(0);
}
syms.push_u32_le(noff);
syms.push_u8(info);
syms.push_u8(0);
syms.push_u16_le(1);
syms.push_u64_le(0x1000 + si);
syms.push_u64_le(8);
si += 1;
}
let st_len: u64 = st.len();
let mut img: ByteSink = ByteSink::new();
img.push_bytes(st.view());
let sym_off: u64 = img.len();
img.push_bytes(syms.view());
let z: Shdr = Shdr { sh_name: 0, sh_type: 0, sh_flags: 0, sh_addr: 0, sh_offset: 0, sh_size: 0, sh_link: 0, sh_info: 0, sh_addralign: 0, sh_entsize: 0 };
let s_str: Shdr = Shdr { sh_name: 0, sh_type: 3, sh_flags: 0, sh_addr: 0, sh_offset: 0, sh_size: st_len, sh_link: 0, sh_info: 0, sh_addralign: 1, sh_entsize: 0 };
let s_sym: Shdr = Shdr { sh_name: 0, sh_type: SHT_SYMTAB, sh_flags: 0, sh_addr: 0, sh_offset: sym_off, sh_size: syms.len(), sh_link: 1, sh_info: 0, sh_addralign: 8, sh_entsize: 24 };
let ef2: Elf64File = Elf64File { ehdr: ef.ehdr, phdrs: Vec::new(), shdrs: vec![z, s_str, s_sym] };
let iv = img.view();
assert!(elf64_symbol_vaddr_matching(iv, &ef2, "unique_fn", true) == Some((0x1000 + 65, 8)));
assert!(matches!(elf64_symbol_vaddr_matching(iv, &ef2, "prefix_only", true), None));
assert!(elf64_symbol_vaddr_matching(iv, &ef2, "prefix_only", false) == Some((0x1000 + 62, 8)));
assert!(elf64_symbol_vaddr_matching(iv, &ef2, "dup_name", true) == Some((0x1000 + 60, 8)));
assert!(elf64_symbol_vaddr_matching(iv, &ef2, "a\u{FFFD}b", true) == Some((0x1000 + 2, 8)));
assert!(matches!(elf64_symbol_vaddr_matching(iv, &ef2, "a\0b", true), None));
assert!(elf64_symbol_vaddr_matching(iv, &ef2, "", false) == Some((0x1000 + 60, 8)));
Ok(())
});
}

pub(crate) fn audit_sign_err(bytes: Vec<u8>, ident: &str) -> Option<CodeSignError> {
match 'try_36: {
let _ = match sign_adhoc(bytes, ident) { Ok(v) => v, Err(e) => break 'try_36 Err(e) };
Ok(None)
} { Ok(v) => v, Err(e) => Some(e), }
}

#[test]
fn plan_adhoc_requires_existing_lc_code_signature_to_end_flush_with_linkedit_and_eof() {
rt::testing::check(|| {
let base: Vec<u8> = audit_macho_image();
let linkedit_cmd: u64 = MACH_HEADER_LEN + 72 + 152 + 152;
let trie_cmd: u64 = linkedit_cmd + 72 + 24 + 16;
let sig_cmd: u64 = trie_cmd + 16;
// Existing signature extends past file_size (both with and without matching __LINKEDIT growth).
let mut past_eof: Vec<u8> = rt::clone_vec(&base);
audit_set_u32_le(&mut past_eof, sig_cmd + LINKEDIT_DATA_DATASIZE_OFF, 0x101);
assert!(audit_plan_err(&past_eof, past_eof.len() as u64) == Some(CodeSignError::BadSignature));
assert!(audit_sign_err(rt::clone_vec(&past_eof), "com.example.audit") == Some(CodeSignError::BadSignature));
let mut past_eof_le: Vec<u8> = rt::clone_vec(&past_eof);
audit_set_u64_le(&mut past_eof_le, linkedit_cmd + SEGMENT64_FILESIZE_OFF, 0x201);
assert!(audit_plan_err(&past_eof_le, past_eof_le.len() as u64) == Some(CodeSignError::BadSignature));
// 32-bit wraparound in dataoff + datasize (0x500 + 0xFFFF_FC00 == 0x100 mod 2^32,
// and 0xFFFF_FFF0 + 0x20 == 0x10 mod 2^32) must not slip under file_size.
let mut wrap_a: Vec<u8> = rt::clone_vec(&base);
audit_set_u32_le(&mut wrap_a, sig_cmd + LINKEDIT_DATA_DATASIZE_OFF, 0xFFFF_FC00);
assert!(audit_plan_err(&wrap_a, wrap_a.len() as u64) == Some(CodeSignError::BadSignature));
let mut wrap_b: Vec<u8> = rt::clone_vec(&base);
audit_set_u32_le(&mut wrap_b, sig_cmd + LINKEDIT_DATA_DATAOFF_OFF, 0xFFFF_FFF0);
audit_set_u32_le(&mut wrap_b, sig_cmd + LINKEDIT_DATA_DATASIZE_OFF, 0x20);
assert!(audit_plan_err(&wrap_b, wrap_b.len() as u64) == Some(CodeSignError::BadSignature));
assert!(audit_plan_err(&wrap_b, 0x1_0000_0010) == Some(CodeSignError::BadSignature));
// 64-bit overflow in __LINKEDIT fileoff + filesize fails as BadSignature rather than wrapping.
let mut ov_le: Vec<u8> = rt::clone_vec(&base);
audit_set_u64_le(&mut ov_le, linkedit_cmd + SEGMENT64_FILESIZE_OFF, u64::MAX - 0x3FF);
assert!(audit_plan_err(&ov_le, ov_le.len() as u64) == Some(CodeSignError::BadSignature));
// Trailing bytes inside __LINKEDIT past LC_CODE_SIGNATURE, trailing bytes past __LINKEDIT, and
// LC_CODE_SIGNATURE extending past __LINKEDIT while matching file_size are all refused.
let mut mid_le: Vec<u8> = rt::clone_vec(&base);
audit_set_u32_le(&mut mid_le, sig_cmd + LINKEDIT_DATA_DATASIZE_OFF, 0x80);
assert!(audit_plan_err(&mid_le, mid_le.len() as u64) == Some(CodeSignError::BadSignature));
assert!(audit_sign_err(mid_le, "com.example.audit") == Some(CodeSignError::BadSignature));
assert!(audit_plan_err(&base, 0x601) == Some(CodeSignError::BadSignature));
let mut short_le: Vec<u8> = rt::clone_vec(&base);
audit_set_u64_le(&mut short_le, linkedit_cmd + SEGMENT64_FILESIZE_OFF, 0x180);
assert!(audit_plan_err(&short_le, short_le.len() as u64) == Some(CodeSignError::BadSignature));
// Unaligned dataoff: accepted when aligned sig_off stays within file_size; rejected when
// aligning pushes past EOF, starts before __LINKEDIT, or overlaps an earlier region.
let mut unaligned_ok: Vec<u8> = rt::clone_vec(&base);
audit_set_u32_le(&mut unaligned_ok, sig_cmd + LINKEDIT_DATA_DATAOFF_OFF, 0x504);
audit_set_u32_le(&mut unaligned_ok, sig_cmd + LINKEDIT_DATA_DATASIZE_OFF, 0xFC);
let uplan: AdhocSignPlan = match plan_adhoc(&unaligned_ok, 0x600, "com.example.audit") { Ok(v) => v, Err(_) => (return Err(AuditError::Bad.into())) };
assert_eq!(uplan.sig_off, 0x510);
let mut unaligned_eof: Vec<u8> = rt::clone_vec(&base);
audit_set_u64_le(&mut unaligned_eof, linkedit_cmd + SEGMENT64_FILESIZE_OFF, 0x108);
audit_set_u32_le(&mut unaligned_eof, sig_cmd + LINKEDIT_DATA_DATAOFF_OFF, 0x504);
audit_set_u32_le(&mut unaligned_eof, sig_cmd + LINKEDIT_DATA_DATASIZE_OFF, 4);
assert!(audit_plan_err(&(&unaligned_eof)[..0x508], 0x508) == Some(CodeSignError::BadSignature));
let mut unaligned_le: Vec<u8> = rt::clone_vec(&base);
audit_set_u64_le(&mut unaligned_le, linkedit_cmd + SEGMENT64_FILEOFF_OFF, 0x500);
audit_set_u64_le(&mut unaligned_le, linkedit_cmd + SEGMENT64_FILESIZE_OFF, 0x100);
audit_set_u32_le(&mut unaligned_le, sig_cmd + LINKEDIT_DATA_DATAOFF_OFF, 0x4FC);
audit_set_u32_le(&mut unaligned_le, sig_cmd + LINKEDIT_DATA_DATASIZE_OFF, 0x104);
assert!(audit_plan_err(&unaligned_le, unaligned_le.len() as u64) == Some(CodeSignError::BadSignature));
let mut unaligned_overlap: Vec<u8> = rt::clone_vec(&base);
audit_set_u32_le(&mut unaligned_overlap, trie_cmd + LINKEDIT_DATA_DATASIZE_OFF, 0x9D);
audit_set_u32_le(&mut unaligned_overlap, sig_cmd + LINKEDIT_DATA_DATAOFF_OFF, 0x4FC);
audit_set_u32_le(&mut unaligned_overlap, sig_cmd + LINKEDIT_DATA_DATASIZE_OFF, 0x104);
assert!(audit_plan_err(&unaligned_overlap, unaligned_overlap.len() as u64) == Some(CodeSignError::BadSignature));
// Empty placeholder datasize == 0 succeeds only when flush with EOF and __LINKEDIT.
let mut empty_eof: Vec<u8> = rt::clone_vec(&base);
audit_set_u32_le(&mut empty_eof, sig_cmd + LINKEDIT_DATA_DATAOFF_OFF, 0x600);
audit_set_u32_le(&mut empty_eof, sig_cmd + LINKEDIT_DATA_DATASIZE_OFF, 0);
let eplan: AdhocSignPlan = match plan_adhoc(&empty_eof, 0x600, "com.example.audit") { Ok(v) => v, Err(_) => (return Err(AuditError::Bad.into())) };
assert_eq!(eplan.sig_off, 0x600);
let mut empty_mid: Vec<u8> = rt::clone_vec(&base);
audit_set_u32_le(&mut empty_mid, sig_cmd + LINKEDIT_DATA_DATASIZE_OFF, 0);
assert!(audit_plan_err(&empty_mid, empty_mid.len() as u64) == Some(CodeSignError::BadSignature));
// Valid initial sign and re-sign (longer and shorter identifiers) round-trip cleanly.
let signed1: SignedImage = match sign_adhoc(base, "com.example.first") { Ok(v) => v, Err(_) => (return Err(AuditError::Bad.into())) };
let v1: VerifiedSignature = match verify_adhoc(&signed1.image) { Ok(v) => v, Err(_) => (return Err(AuditError::Bad.into())) };
assert!(v1.identifier == "com.example.first" && v1.dataoff == 0x500);
let signed2: SignedImage = match sign_adhoc(signed1.image, "com.example.much-longer-resign-ident") { Ok(v) => v, Err(_) => (return Err(AuditError::Bad.into())) };
let v2: VerifiedSignature = match verify_adhoc(&signed2.image) { Ok(v) => v, Err(_) => (return Err(AuditError::Bad.into())) };
assert!(v2.identifier == "com.example.much-longer-resign-ident" && v2.dataoff == 0x500);
let signed3: SignedImage = match sign_adhoc(signed2.image, "x") { Ok(v) => v, Err(_) => (return Err(AuditError::Bad.into())) };
let v3: VerifiedSignature = match verify_adhoc(&signed3.image) { Ok(v) => v, Err(_) => (return Err(AuditError::Bad.into())) };
assert!(v3.identifier == "x" && v3.dataoff == 0x500);
Ok(())
});
}

#[test]
fn plan_adhoc_bounds_extra_linkedit_data_commands_and_lc_dyld_info_tables_against_dataoff() {
rt::testing::check(|| {
let base: Vec<u8> = audit_macho_image();
let old_cmds: u64 = 72 + 152 + 152 + 72 + 24 + 16 + 16 + 16;
let extra_at: u64 = MACH_HEADER_LEN + old_cmds;
let sig_off: u64 = 0x500;
let data_cmds: [u32; 6] = [0x1E, 0x26, 0x29, 0x2B, 0x2E, 0x36];
for &cmd in data_cmds.iter() {
let mut ok_img: Vec<u8> = rt::clone_vec(&base);
audit_set_u32_le(&mut ok_img, MH_NCMDS_OFF, 9);
audit_set_u32_le(&mut ok_img, MH_SIZEOFCMDS_OFF, (old_cmds + 16) as u32);
audit_set_u32_le(&mut ok_img, extra_at, cmd);
audit_set_u32_le(&mut ok_img, extra_at + 4, 16);
audit_set_u32_le(&mut ok_img, extra_at + LINKEDIT_DATA_DATAOFF_OFF, (sig_off - 0x20) as u32);
audit_set_u32_le(&mut ok_img, extra_at + LINKEDIT_DATA_DATASIZE_OFF, 0x20);
assert!(matches!(audit_plan_err(&ok_img, ok_img.len() as u64), None));
let mut bad_img: Vec<u8> = rt::clone_vec(&ok_img);
audit_set_u32_le(&mut bad_img, extra_at + LINKEDIT_DATA_DATASIZE_OFF, 0x21);
assert!(audit_plan_err(&bad_img, bad_img.len() as u64) == Some(CodeSignError::BadSignature));
let mut zero_img: Vec<u8> = rt::clone_vec(&ok_img);
audit_set_u32_le(&mut zero_img, extra_at + LINKEDIT_DATA_DATAOFF_OFF, 0x580);
audit_set_u32_le(&mut zero_img, extra_at + LINKEDIT_DATA_DATASIZE_OFF, 0);
assert!(matches!(audit_plan_err(&zero_img, zero_img.len() as u64), None));
let mut short_cmd: Vec<u8> = rt::clone_vec(&base);
audit_set_u32_le(&mut short_cmd, MH_NCMDS_OFF, 9);
audit_set_u32_le(&mut short_cmd, MH_SIZEOFCMDS_OFF, (old_cmds + 12) as u32);
audit_set_u32_le(&mut short_cmd, extra_at, cmd);
audit_set_u32_le(&mut short_cmd, extra_at + 4, 12);
assert!(audit_plan_err(&short_cmd, short_cmd.len() as u64) == Some(CodeSignError::BadSignature));
}
// LC_DYLD_INFO_ONLY non-export tables (rebase, bind, weak_bind, lazy_bind); keep export (0, 0)
// so coexistence with LC_DYLD_EXPORTS_TRIE in audit_macho_image remains valid.
let mut with_info: Vec<u8> = rt::clone_vec(&base);
audit_set_u32_le(&mut with_info, MH_NCMDS_OFF, 9);
audit_set_u32_le(&mut with_info, MH_SIZEOFCMDS_OFF, (old_cmds + DYLD_INFO_LEN) as u32);
audit_set_u32_le(&mut with_info, extra_at, LC_DYLD_INFO_ONLY);
audit_set_u32_le(&mut with_info, extra_at + 4, DYLD_INFO_LEN as u32);
assert!(matches!(audit_plan_err(&with_info, with_info.len() as u64), None));
for idx in 0u64..4 {
let field: u64 = extra_at + LC_PAYLOAD_OFF + idx * 8;
let mut ok_tbl: Vec<u8> = rt::clone_vec(&with_info);
audit_set_u32_le(&mut ok_tbl, field, (sig_off - 0x10) as u32);
audit_set_u32_le(&mut ok_tbl, field + 4, 0x10);
assert!(matches!(audit_plan_err(&ok_tbl, ok_tbl.len() as u64), None));
let mut bad_tbl: Vec<u8> = rt::clone_vec(&with_info);
audit_set_u32_le(&mut bad_tbl, field, (sig_off - 0x10) as u32);
audit_set_u32_le(&mut bad_tbl, field + 4, 0x11);
assert!(audit_plan_err(&bad_tbl, bad_tbl.len() as u64) == Some(CodeSignError::BadSignature));
let mut zero_tbl: Vec<u8> = rt::clone_vec(&with_info);
audit_set_u32_le(&mut zero_tbl, field, 0x580);
audit_set_u32_le(&mut zero_tbl, field + 4, 0);
assert!(matches!(audit_plan_err(&zero_tbl, zero_tbl.len() as u64), None));
}
Ok(())
});
}

pub(crate) fn audit_macho_cmds(cmds: &[(u32, u32, u32)]) -> Vec<u8> {
let mut total_cmds: u64 = 0;
for &c in cmds.iter() {
total_cmds += c.1 as u64;
}
let mut s: ByteSink = ByteSink::with_capacity(MACH_HEADER_LEN + total_cmds);
s.zeros(MACH_HEADER_LEN + total_cmds);
let _ = s.patch_u32_le(0, MH_MAGIC_64);
let _ = s.patch_u32_le(4, CPU_TYPE_ARM64);
let _ = s.patch_u32_le(MH_FILETYPE_OFF, MH_EXECUTE);
let _ = s.patch_u32_le(MH_NCMDS_OFF, cmds.len() as u64 as u32);
let _ = s.patch_u32_le(MH_SIZEOFCMDS_OFF, total_cmds as u32);
let mut at: u64 = MACH_HEADER_LEN;
for &c in cmds.iter() {
let _ = s.patch_u32_le(at, c.0);
let _ = s.patch_u32_le(at + 4, c.1);
let _ = s.patch_u32_le(at + LC_PAYLOAD_OFF, c.2);
at += c.1 as u64;
}
s.into_vec()
}

#[test]
fn macho64_rejects_duplicate_lc_uuid_and_lc_main_while_allowing_multiple_lc_build_version() {
rt::testing::check(|| {
assert!(matches!(parse_macho64(&audit_macho_cmds(&[(LC_UUID, 24, 1)])), Some(_)));
assert!(matches!(parse_macho64(&audit_macho_cmds(&[(LC_UUID, 24, 1), (LC_UUID, 24, 2)])), None));
assert!(matches!(parse_macho64(&audit_macho_cmds(&[(LC_MAIN, 24, 0x300)])), Some(_)));
assert!(matches!(parse_macho64(&audit_macho_cmds(&[(LC_MAIN, 24, 0x300), (LC_MAIN, 24, 0x400)])), None));
assert!(matches!(parse_macho64(&audit_macho_cmds(&[(LC_UUID, 24, 1), (LC_MAIN, 24, 0x300)])), Some(_)));
// Zippered macOS binaries carry one LC_BUILD_VERSION per platform (macOS=1, Mac Catalyst=6).
let zippered: Vec<u8> = audit_macho_cmds(&[(LC_BUILD_VERSION, 24, PLATFORM_MACOS), (LC_BUILD_VERSION, 24, 6)]);
assert!(matches!(parse_macho64(&zippered), Some(_)));
Ok(())
});
}

#[test]
fn macho64_noise_ranges_and_stabilize_image_clamp_lc_code_signature_to_slice_size() {
rt::testing::check(|| {
let slice_at: u64 = 0x1000;
let slice_len: u64 = 0x500;
let neighbor_len: u64 = 0x100;
let inner: Vec<u8> = macho_fixture(0x99, true);
assert_eq!(inner.len() as u64, slice_len);
let sig_cmd: u64 = 32 + 152 + 72 + 56 + 24 + 24 + 24 + 24 + 80;
// exact fit within slice
// spills 1 byte into neighbor slice
// starts at neighbor slice boundary
// starts strictly past slice_size
let cases: [(u32, u32, bool); 4] = [(0x480, 0x80, true), (0x480, 0x81, false), (0x500, 0x40, false), (0x501, 0x10, false)];
for &c in cases.iter() {
let mut s: ByteSink = ByteSink::with_capacity(slice_at + slice_len + neighbor_len);
s.zeros(slice_at);
let _ = s.patch_u32_be(0, FAT_MAGIC);
let _ = s.patch_u32_be(4, 1);
let _ = s.patch_u32_be(8, CPU_TYPE_ARM64);
let _ = s.patch_u32_be(16, slice_at as u32);
let _ = s.patch_u32_be(20, slice_len as u32);
let _ = s.patch_u32_be(24, 12);
let mut patch_inner: Vec<u8> = rt::clone_vec(&inner);
audit_set_u32_le(&mut patch_inner, sig_cmd + LINKEDIT_DATA_DATAOFF_OFF, c.0);
audit_set_u32_le(&mut patch_inner, sig_cmd + LINKEDIT_DATA_DATASIZE_OFF, c.1);
audit_set_u32_le(&mut patch_inner, 0x480, 0x7777_7777);
s.push_bytes(&patch_inner);
let neighbor: Vec<u8> = vec![0x5A; neighbor_len as usize];
s.push_bytes(&neighbor);
let fat: Vec<u8> = s.into_vec();
let file: Mach64File = match parse_macho64_at(&fat, slice_at, slice_len) { Some(v) => v, None => (return Err(AuditError::Bad.into())) };
let ranges: Vec<NoiseRange> = noise_ranges(&fat, &file);
let stable: Vec<u8> = stabilize_image(&fat, &file);
if c.2 {
assert_eq!(ranges.len() as u64, 2);
assert!(matches!(ranges[1].reason, NoiseReason::CodeSignature));
assert!(ranges[1].start == slice_at + 0x480 && ranges[1].end == slice_at + 0x500);
assert_eq!((&stable)[(slice_at + 0x480) as usize], 0);
} else {
assert!(ranges.len() == 1 && matches!(ranges[0].reason, NoiseReason::Uuid));
assert_eq!((&stable)[(slice_at + 0x480) as usize], 0x77);
}
assert_eq!((&stable)[(slice_at + slice_len) as usize], 0x5A);
assert_eq!((&stable)[(slice_at + slice_len + neighbor_len - 1) as usize], 0x5A);
}
Ok(())
});
}

#[test]
fn x86_scanner_decodes_3dnow_0f_0f_with_imm8_and_classifies_legacyext() {
rt::testing::check(|| {
let pfadd: Instr = decode_instruction(b"\x0f\x0f\xc1\x9e", 0);
assert!(pfadd.len == 4 && matches!(pfadd.kind, Some(IsaKind::LegacyExt)) && pfadd.opcode == 0x0F);
let no_imm: Instr = decode_instruction(b"\x0f\x0f\xc1", 0);
assert!(no_imm.len == 0 && matches!(no_imm.kind, None));
let no_modrm: Instr = decode_instruction(b"\x0f\x0f", 0);
assert!(no_modrm.len == 0 && matches!(no_modrm.kind, None));
let sib_disp8: Instr = decode_instruction(b"\x0f\x0f\x44\x24\x08\x9e", 0);
assert!(sib_disp8.len == 6 && matches!(sib_disp8.kind, Some(IsaKind::LegacyExt)));
let with_ret: IsaScan = scan_x86_64(b"\x0f\x0f\xc1\x9e\xc3");
assert!(with_ret.instructions == 2 && with_ret.undecodable == 0 && with_ret.hits.len() == 1);
// Trailing imm8 == 0xB8 must not be decoded as `mov eax, imm32` swallowing the next BMI2 pdep.
let before_pdep: IsaScan = scan_x86_64(b"\x0f\x0f\xc1\xb8\xc4\xe2\x7b\xf5\xc1");
assert!(before_pdep.instructions == 2 && before_pdep.undecodable == 0 && before_pdep.hits.len() == 2);
assert!(before_pdep.hits[0].at == 0 && matches!(before_pdep.hits[0].kind, IsaKind::LegacyExt));
assert!(before_pdep.hits[1].at == 4 && matches!(before_pdep.hits[1].kind, IsaKind::Bmi2));
Ok(())
});
}

#[test]
fn parse_imports_treats_zero_name_rva_and_zero_hint_rva_as_absent_instead_of_reading_mz_header() {
rt::testing::check(|| {
// 1 descriptor + 1 null terminator + 2 PE32+ thunks (non-zero reserved bit 32 with hint_rva=0, then 0 terminator).
let mut img: Vec<u8> = audit_pe_shell(128, 20);
// Put a non-zero NUL-terminated string at file offset 2 (bytes[0..2] = "MZ") so hint_rva=0 -> name_at=0, str_at=2 would yield "HI".
set_at(&mut img, 2, b'H').unwrap_or_else(|_| ());
set_at(&mut img, 3, b'I').unwrap_or_else(|_| ());
set_at(&mut img, 4, 0).unwrap_or_else(|_| ());
let thunk_rel: u64 = 48;
// Descriptor: OriginalFirstThunk = 0x1000 + thunk_rel, Name RVA = 0.
audit_set_u32_le(&mut img, 0x200, (0x1000 + thunk_rel) as u32);
audit_set_u32_le(&mut img, 0x200 + 12, 0);
// Non-ordinal PE32+ thunk with nonzero bit 32 and low 31 bits (hint_rva) == 0.
audit_set_u64_le(&mut img, 0x200 + thunk_rel, 0x0000_0001_0000_0000);
let f: PeFile = match parse_pe(&img) { Some(v) => v, None => (return Err(AuditError::Bad.into())) };
let imps: Vec<PeImport> = parse_imports(&img, &f);
assert_eq!(imps.len() as u64, 1);
assert_eq!(&*imps[0].dll, "");
assert_eq!(imps[0].functions.len() as u64, 0);
Ok(())
});
}

#[test]
fn parse_imports_stops_at_section_raw_data_end_instead_of_reading_trailing_file_bytes_as_descriptors() {
rt::testing::check(|| {
let mut img: Vec<u8> = audit_pe_shell(128, 40);
// Descriptor 0 at 0x200: non-zero OriginalFirstThunk, Name RVA = 0.
audit_set_u32_le(&mut img, 0x200, 0x1040);
// Non-zero bytes at 0x214 (immediately past a 20-byte raw section) mimicking a second descriptor.
audit_set_u32_le(&mut img, 0x214, 0x1050);
let mut f: PeFile = match parse_pe(&img) { Some(v) => v, None => (return Err(AuditError::Bad.into())) };
// Restrict section 0 raw data to 20 bytes while keeping virtual_size >= 40 (descriptor 1 sits in virtual tail).
f.sections[0].size_of_raw_data = 20;
f.sections[0].virtual_size = 64;
let imps: Vec<PeImport> = parse_imports(&img, &f.clone());
assert_eq!(imps.len() as u64, 1);
// A descriptor straddling the raw-data boundary (bytes 20..30 raw, 30..40 virtual) is also ignored.
f.sections[0].size_of_raw_data = 30;
assert_eq!(parse_imports(&img, &f).len() as u64, 1);
Ok(())
});
}

#[test]
fn parse_imports_rejects_descriptor_straddling_adjacent_sections_in_both_sorted_and_reversed_order() {
rt::testing::check(|| {
let mut img: Vec<u8> = audit_pe_shell(0x2000, 20);
// Descriptor at RVA 0x1ff8 -> raw offset 0x200 + 0xff8 = 0x11f8 (8 bytes in sec A, 12 in sec B).
audit_set_u32_le(&mut img, 0x11f8, 0x1040);
let mut f: PeFile = match parse_pe(&img) { Some(v) => v, None => (return Err(AuditError::Bad.into())) };
f.import_rva = 0x1ff8;
f.import_size = 20;
let mut s_a: PeSection = f.sections[0];
s_a.virtual_address = 0x1000;
s_a.virtual_size = 0x1000;
s_a.pointer_to_raw_data = 0x200;
s_a.size_of_raw_data = 0x1000;
let mut s_b: PeSection = s_a;
s_b.virtual_address = 0x2000;
s_b.virtual_size = 0x1000;
s_b.pointer_to_raw_data = 0x1200;
s_b.size_of_raw_data = 0x1000;
let mut f_sorted: PeFile = f.clone();
f_sorted.sections = vec![s_a, s_b];
assert_eq!(parse_imports(&img, &f_sorted).len() as u64, 0);
assert!(matches!(try_imported_dlls(&img, &f_sorted), None));
let mut f_rev: PeFile = f;
f_rev.sections = vec![s_b, s_a];
assert_eq!(parse_imports(&img, &f_rev).len() as u64, 0);
assert!(matches!(try_imported_dlls(&img, &f_rev), None));
Ok(())
});
}

#[test]
fn parse_imports_ignores_an_earlier_zero_length_section_inside_the_descriptor_rva_range() {
rt::testing::check(|| {
let mut img: Vec<u8> = audit_pe_shell(128, 40);
audit_set_u32_le(&mut img, 0x200, 0x1040);
let mut f: PeFile = match parse_pe(&img) { Some(v) => v, None => (return Err(AuditError::Bad.into())) };
let s_real: PeSection = f.sections[0];
let mut s_empty: PeSection = s_real;
s_empty.virtual_address = 0x1008;
s_empty.virtual_size = 0;
s_empty.size_of_raw_data = 0;
f.sections = vec![s_empty, s_real];
assert_eq!(parse_imports(&img, &f).len() as u64, 1);
Ok(())
});
}

pub(crate) fn audit_set_u32_pair(v: &mut Vec<u8>, at: u64, lo: u32, hi: u32) {
audit_set_u32_le(v, at, lo);
audit_set_u32_le(v, at + 4, hi);
}

#[test]
fn pe_delay_load_dlls_are_reported_on_pe32_and_pe32_and_malformed_tables_fail_closed() {
rt::testing::check(|| {
let dirs: u64 = 0x44 + 20 + 112;
let mut img = audit_pe_shell(0x200, 0);
audit_set_u32_le(&mut img, dirs + 8, 0); // no eager imports; delay-load only at RVA 0x1000
audit_write_bytes(&mut img, 0x300, b"zlib1.dll");
audit_write_bytes(&mut img, 0x320, b"KERNEL32.dll");
for k in 0x1F0u64..0x200 {
set_at(&mut img, 0x200 + k, b'A').unwrap_or_else(|_| ());
}
img.push(0); // trailing NUL past section raw data must not terminate 0x11F0
audit_set_u32_pair(&mut img, 0x200, 1, 0x1100);
audit_set_u32_pair(&mut img, 0x220, 1, 0x1120);
// exact, zero-padded, and sentinel-bounded
for &sz in [96u32, 128, 0].iter() {
audit_set_u32_pair(&mut img, dirs + 13 * 8, 0x1000, sz);
let f = match parse_pe(&img) { Some(v) => v, None => (return Err(AuditError::Bad.into())) };
let dlls = match try_imported_dlls(&img, &f) { Some(v) => v, None => (return Err(AuditError::Bad.into())) };
assert_eq!(dlls.len() as u64, 2);
assert_eq!(&*dlls[0], "zlib1.dll");
assert_eq!(&*dlls[1], "KERNEL32.dll");
let bad = forbidden_dll_imports(&img, &f);
assert_eq!(bad.len() as u64, 1);
assert_eq!(&*bad[0], "zlib1.dll");
}
audit_set_u32_le(&mut img, dirs - 4, 13); // slot 13 ignored when NumberOfRvaAndSizes <= 13
let f13 = match parse_pe(&img) { Some(v) => v, None => (return Err(AuditError::Bad.into())) };
assert_eq!((match try_imported_dlls(&img, &f13) { Some(v) => v, None => (return Err(AuditError::Bad.into())) }).len() as u64, 0);
audit_set_u32_le(&mut img, dirs - 4, 14);
let f14 = match parse_pe(&img) { Some(v) => v, None => (return Err(AuditError::Bad.into())) };
assert_eq!((match try_imported_dlls(&img, &f14) { Some(v) => v, None => (return Err(AuditError::Bad.into())) }).len() as u64, 2);
let bad_rows: [(u32, u32, u32, u32); 17] = [(0, 64, 1, 0x1100), (0x1000, 31, 1, 0x1100), (0x1000, 32, 1, 0x1100), (0x1000, 80, 1, 0x1100), (0x1000, 97, 1, 0x1100), (0x1000, 0x400, 1, 0x1100), (0x1000, 96, 0, 0), (0x9999_0000, 96, 1, 0x1100), (0xFFFF_FFF0, 96, 1, 0x1100), (0x11F0, 0, 1, 0x1100), (0x1000, 96, 0, 0x1100), (0x1000, 96, 3, 0x1100), (0x1000, 96, 1, 0), (0x1000, 96, 1, 0x1140), (0x1000, 96, 1, 0x9999_0000), (0x1000, 96, 1, 0x11F0), (0x1000, 4098 * 32, 1, 0x1100)];
for &row in bad_rows.iter() {
let mut case_img = rt::clone_vec(&img);
audit_set_u32_pair(&mut case_img, dirs + 13 * 8, row.0, row.1);
audit_set_u32_pair(&mut case_img, 0x200, row.2, row.3);
let fc = match parse_pe(&case_img) { Some(v) => v, None => (return Err(AuditError::Bad.into())) };
assert!(matches!(try_imported_dlls(&case_img, &fc), None));
}
assert!(matches!(try_imported_dlls(&(&img)[..(dirs + 13 * 8 + 4) as usize], &f14), None));
let mut f_ovf = f14.clone();
f_ovf.header.dirs_offset = u64::MAX - 4;
assert!(matches!(try_imported_dlls(&img, &f_ovf), None));
// PE32 eager + RVA delay-load, then grAttrs == 0 (mapped RVA & VC6 VA) and (rva=0, size=64).
let mut pe32 = pe32_fixture("KERNEL32.dll");
let d32: u64 = 0x44 + 20 + 96 + 13 * 8;
audit_write_bytes(&mut pe32, 0x580, b"zlib1.dll");
audit_set_u32_pair(&mut pe32, 0x500, 1, 0x2180);
audit_set_u32_pair(&mut pe32, d32, 0x2100, 64);
let f32 = match parse_pe(&pe32) { Some(v) => v, None => (return Err(AuditError::Bad.into())) };
let dlls32 = match try_imported_dlls(&pe32, &f32) { Some(v) => v, None => (return Err(AuditError::Bad.into())) };
assert_eq!(dlls32.len() as u64, 2);
assert_eq!(&*dlls32[0], "KERNEL32.dll");
assert_eq!(&*dlls32[1], "zlib1.dll");
assert_eq!(forbidden_dll_imports(&pe32, &f32).len() as u64, 1);
for &raw_name in [0x2180u32, 0x0040_2180].iter() {
audit_set_u32_pair(&mut pe32, 0x500, 0, raw_name);
assert!(matches!(try_imported_dlls(&pe32, &f32), None));
}
audit_set_u32_pair(&mut pe32, d32, 0, 64);
assert!(matches!(try_imported_dlls(&pe32, &f32), None));
for &name in ["vcruntime140\\zlib1.dll", "vcruntime140/zlib1.dll", "api-ms-win-crt-:x"].iter() {
assert!(matches!(classify_dll(name), DllKind::Unlisted));
}
Ok(())
});
}

#[test]
fn pe_delay_load_enforces_the_descriptor_cap_and_section_edge_on_zero_filled_tables() {
rt::testing::check(|| {
let dirs: u64 = 0x44 + 20 + 112;
let mut big = audit_pe_shell(4098 * 32, 0);
audit_set_u32_le(&mut big, dirs + 8, 0);
audit_set_u32_pair(&mut big, dirs + 13 * 8, 0x1000, 4097 * 32);
let f_big = match parse_pe(&big) { Some(v) => v, None => (return Err(AuditError::Bad.into())) };
assert!(matches!(try_imported_dlls(&big, &f_big), Some(big_dlls) if big_dlls.is_empty()));
audit_set_u32_pair(&mut big, dirs + 13 * 8, 0x1000, 4098 * 32);
let f_over = match parse_pe(&big) { Some(v) => v, None => (return Err(AuditError::Bad.into())) };
assert!(matches!(try_imported_dlls(&big, &f_over), None));
let mut small = audit_pe_shell(64, 0);
audit_set_u32_le(&mut small, dirs + 8, 0);
audit_set_u32_pair(&mut small, dirs + 13 * 8, 0x1000, 64);
let f_small = match parse_pe(&small) { Some(v) => v, None => (return Err(AuditError::Bad.into())) };
assert!(matches!(try_imported_dlls(&small, &f_small), Some(small_dlls) if small_dlls.is_empty()));
audit_set_u32_pair(&mut small, dirs + 13 * 8, 0x1000, 96);
let f_past = match parse_pe(&small) { Some(v) => v, None => (return Err(AuditError::Bad.into())) };
assert!(matches!(try_imported_dlls(&small, &f_past), None));
Ok(())
});
}

#[test]
fn macho64_records_lc_lazy_load_dylib_and_pe_classify_dll_requires_dll_suffix() {
rt::testing::check(|| {
// LC_LAZY_LOAD_DYLIB (0x20) must be decoded into linked_dylibs and non_system_dylibs.
let cmd_size: u32 = 56;
let mut s: ByteSink = ByteSink::with_capacity(0x100);
s.zeros(0x100);
let _ = s.patch_u32_le(0, MH_MAGIC_64);
let _ = s.patch_u32_le(4, CPU_TYPE_ARM64);
let _ = s.patch_u32_le(MH_FILETYPE_OFF, MH_EXECUTE);
let _ = s.patch_u32_le(MH_NCMDS_OFF, 2);
let _ = s.patch_u32_le(MH_SIZEOFCMDS_OFF, cmd_size * 2);
put_dylib(&mut s, MACH_HEADER_LEN, LC_LOAD_DYLIB, cmd_size, "/usr/lib/libSystem.B.dylib");
put_dylib(&mut s, MACH_HEADER_LEN + cmd_size as u64, 0x20, cmd_size, "/opt/homebrew/lib/libz.dylib");
let raw: Vec<u8> = s.into_vec();
let mf: Mach64File = match parse_macho64(&raw) { Some(v) => v, None => (return Err(AuditError::Bad.into())) };
assert_eq!(linked_dylibs(&mf).len() as u64, 2);
let bad: Vec<Str> = non_system_dylibs(&mf);
assert!(bad.len() == 1 && bad[0] == "/opt/homebrew/lib/libz.dylib");
// vcruntime140* and api-ms-win-{crt,core}-* require a .dll suffix.
for &ok in ["vcruntime140.dll", "VCRUNTIME140_1.DLL", "api-ms-win-crt-runtime-l1-1-0.dll", "api-ms-win-core-synch-l1-2-0.dll"].iter() {
assert!(matches!(classify_dll(ok), DllKind::System));
}
for &bad_name in ["vcruntime140", "vcruntime140_1", "vcruntime140.exe", "vcruntime140.dll.bak", "api-ms-win-crt-heap", "api-ms-win-core-file.sys"].iter() {
assert!(matches!(classify_dll(bad_name), DllKind::Unlisted));
}
Ok(())
});
}

#[test]
fn try_imported_dlls_fails_closed_on_truncated_unmapped_unterminated_or_bad_name_eager_descriptors() {
rt::testing::check(|| {
let mut img: Vec<u8> = audit_pe_shell(0x200, 0);
// Write one valid descriptor at RVA 0x1000 (offset 0x200) naming "KERNEL32.dll" at RVA 0x1100 (offset 0x300),
// followed by a 20-byte all-zero terminator at offset 0x214.
audit_set_u32_le(&mut img, 0x200 + 12, 0x1100);
let dll_name: Str = Str::lit("KERNEL32.dll");
for bi in 0u64..dll_name.len() as u64 {
set_at(&mut img, 0x300 + bi, dll_name.as_bytes()[bi as usize]).unwrap_or_else(|_| ());
}
let f_ok: PeFile = match parse_pe(&img) { Some(v) => v, None => (return Err(AuditError::Bad.into())) };
let ok_dlls: Vec<Str> = match try_imported_dlls(&img, &f_ok.clone()) { Some(v) => v, None => (return Err(AuditError::Bad.into())) };
assert!(ok_dlls.len() == 1 && ok_dlls[0] == "KERNEL32.dll");
// 1. Truncated descriptor (19 bytes at EOF).
assert!(matches!(try_imported_dlls(&(&img)[..0x213], &f_ok.clone()), None));
// 2. Unmapped import_rva.
let mut f_unmapped: PeFile = f_ok.clone();
f_unmapped.import_rva = 0x9999_0000;
f_unmapped.import_size = 40;
assert!(matches!(try_imported_dlls(&img, &f_unmapped), None));
// 3. 0 < import_size < 20, and import_rva == 0 with non-zero import_size.
let mut f_tiny: PeFile = f_ok.clone();
f_tiny.import_rva = 0x1000;
f_tiny.import_size = 19;
assert!(matches!(try_imported_dlls(&img, &f_tiny), None));
let mut f_zero_rva_sz: PeFile = f_ok.clone();
f_zero_rva_sz.import_rva = 0;
f_zero_rva_sz.import_size = 40;
assert!(matches!(try_imported_dlls(&img, &f_zero_rva_sz), None));
// 4. Zero, unmapped, empty, or non-NUL-terminated DLL name RVA.
let mut img_zero_name = rt::clone_vec(&img);
audit_set_u32_le(&mut img_zero_name, 0x200, 0x1080);
audit_set_u32_le(&mut img_zero_name, 0x200 + 12, 0);
assert!(matches!(try_imported_dlls(&img_zero_name, &f_ok.clone()), None));
let mut img_bad_name = rt::clone_vec(&img);
audit_set_u32_le(&mut img_bad_name, 0x200 + 12, 0x9999_0000);
assert!(matches!(try_imported_dlls(&img_bad_name, &f_ok.clone()), None));
let mut img_empty_name = rt::clone_vec(&img);
set_at(&mut img_empty_name, 0x300, 0).unwrap_or_else(|_| ());
assert!(matches!(try_imported_dlls(&img_empty_name, &f_ok.clone()), None));
let mut img_nonul = rt::clone_vec(&img);
audit_set_u32_le(&mut img_nonul, 0x200 + 12, 0x11F0);
for k in 0x3F0u64..0x400 {
set_at(&mut img_nonul, k, b'A').unwrap_or_else(|_| ());
}
assert!(matches!(try_imported_dlls(&img_nonul, &f_ok.clone()), None));
// 5. Overlapping earlier-listed non-empty section starting 8 bytes into the eager descriptor.
let s_main: PeSection = f_ok.sections[0];
let mut s_over: PeSection = s_main;
s_over.virtual_address = 0x1008;
s_over.virtual_size = 0x40;
s_over.size_of_raw_data = 0x40;
let mut f_overlap: PeFile = f_ok;
f_overlap.sections = vec![s_over, s_main];
assert!(matches!(try_imported_dlls(&img, &f_overlap), None));
Ok(())
});
}
