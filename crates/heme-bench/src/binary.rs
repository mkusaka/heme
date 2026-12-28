//! `apps/bbench/binary.blood`.
use crate::*;

pub(crate) const MAX_BIN_INSPECT_BYTES: u64 = 268_435_456;

// Container constants specific to `bbench`'s size/linkage summary (not exported by `pkg/binfmt`).
pub(crate) const ELF_SHT_PROGBITS: u32 = 1;

pub(crate) const ELF_SHT_DYNAMIC: u32 = 6;

pub(crate) const ELF_SHT_NOBITS: u32 = 8;

pub(crate) const ELF_SHF_ALLOC: u64 = 2;

pub(crate) const ELF_SHF_ALLOC_EXEC: u64 = 6;

pub(crate) const MACHO_LC_LOAD_DYLINKER: u32 = 0x0e;

pub(crate) const PE_SCN_CNT_CODE: u32 = 0x0000_0020;

pub(crate) const PE_SCN_CNT_UNINIT: u32 = 0x0000_0080;

pub(crate) const PE_DIR_DELAY_IMPORT: u64 = 13;

pub(crate) const PE_MAX_IMPORT_DESCS: u64 = 4096;

pub(crate) const PE_MAX_DLL_NAME: u64 = 260;

pub(crate) fn bin_cstr_in(b: &[u8], base: u64, len: u64, delta: u64) -> Str {
if delta >= len {
return Str::new();
}
match heme_binfmt::checked_add(base, delta) {
Some(at) => heme_binfmt::cstr(b, at, len - delta).unwrap_or_default(),
None => Str::new(),
}
}

pub(crate) fn header_meta(path: &str, format: &str, arch: &str, file_bytes: u64, linkage: &str) -> BinaryMeta {
BinaryMeta { path: rt::owned(&path), format: rt::owned(&format), arch: rt::owned(&arch), file_bytes, stripped_bytes: file_bytes, text_bytes: 0, is_stripped: true, linkage: rt::owned(&linkage), needed_libs: Vec::new(), debug_bytes: 0, isa_tool: None, zmm_insns: None, ymm_insns: None, disasm_lines: None, isa_note: None, dep_isa_scanned: None, dep_isa_findings: Vec::new() }
}

pub(crate) fn stripped_size(file_bytes: u64, strip_drop: u64) -> u64 {
if file_bytes > strip_drop {
file_bytes - strip_drop
} else {
file_bytes
}
}

pub(crate) fn add_capped(total: u64, add: u64, cap: u64) -> u64 {
if total >= cap {
return cap;
}
let rem: u64 = cap - total;
total + (if add <= rem {
add
} else {
rem
})
}

pub(crate) fn elf_arch(machine: u16) -> Str {
if machine == heme_binfmt::EM_X86_64 {
Str::lit("x86_64")
} else if machine == heme_binfmt::EM_AARCH64 {
Str::lit("aarch64")
} else if machine == 243 {
Str::lit("riscv64")
} else {
Str::lit("unknown")
}
}

pub(crate) fn macho_arch(cputype: u32) -> Str {
if cputype == heme_binfmt::CPU_TYPE_ARM64 {
Str::lit("aarch64")
} else if cputype == heme_binfmt::CPU_TYPE_X86_64 {
Str::lit("x86_64")
} else {
Str::lit("unknown")
}
}

pub(crate) fn pe_arch(machine: u16) -> Str {
if machine == heme_binfmt::PE_MACHINE_AMD64 {
Str::lit("x86_64")
} else if machine == heme_binfmt::PE_MACHINE_ARM64 {
Str::lit("aarch64")
} else {
Str::lit("unknown")
}
}

pub(crate) fn is_ascii_alpha_byte(b: u8) -> bool {
(b >= b'A' && b <= b'Z') || (b >= b'a' && b <= b'z')
}

/// Whether `p` is an absolute path on `target_os`. On Unix (`!= 2u8`), only leading `/` is
/// absolute; on Windows (`2u8`), leading `/`, `\`, or a rooted drive `C:/` / `C:\` is absolute
/// (excluding drive-relative `C:foo`).
pub(crate) fn is_abs_path_for(p: &str, target_os: u8) -> bool {
if target_os != 2 {
return p.starts_with("/");
}
if p.starts_with("/") || p.starts_with("\\") {
return true;
}
p.len() >= 3 && is_ascii_alpha_byte(p.as_bytes()[0]) && p.as_bytes()[1] == b':' && (p.as_bytes()[2] == b'/' || p.as_bytes()[2] == b'\\')
}

pub(crate) fn basename_of_for(p: &str, target_os: u8) -> Str {
let mut end: u64 = p.len() as u64;
while end > 0 && (p.as_bytes()[(end - 1) as usize] == b'/' || (target_os == 2 && p.as_bytes()[(end - 1) as usize] == b'\\')) {
end -= 1;
}
if end == 0 {
return rt::owned(&p);
}
let mut last_slash: Option<u64> = None;
for i in 0..end {
let ch: u8 = p.as_bytes()[i as usize];
if ch == b'/' || (target_os == 2 && ch == b'\\') {
last_slash = Some(i);
}
}
match last_slash {
Some(idx) => Str::from(&p[(idx + 1) as usize..end as usize]),
None => Str::from(&p[..end as usize]),
}
}

pub(crate) fn basename_of(p: &str) -> Str {
basename_of_for(p, target_os() as u8)
}

pub(crate) fn has_exe_suffix(path: &str) -> bool {
path.len() >= 4 && rt::text::is_char_boundary(path, path.len() as u64 - 4) && (&path[(path.len() as u64 - 4) as usize..path.len()]).eq_ignore_ascii_case(".exe")
}

/// Whether `path` names a Windows batch script (`.bat` or `.cmd`), including trailing-dot/space
/// bypass spellings (CVE-2024-24576 / BatBadBut).
pub(crate) fn is_win_batch_ext(path: &str) -> bool {
let mut end: u64 = path.len() as u64;
while end > 0 && (path.as_bytes()[(end - 1) as usize] == b'.' || path.as_bytes()[(end - 1) as usize] == b' ') {
end -= 1;
}
if end < 4 || !rt::text::is_char_boundary(path, end - 4) {
return false;
}
let tail = &path[(end - 4) as usize..end as usize];
tail.eq_ignore_ascii_case(".bat") || tail.eq_ignore_ascii_case(".cmd")
}

pub(crate) fn push_unique_str(xs: &mut Vec<Str>, item: &str) {
if item.is_empty() {
return;
}
for x in xs.iter() {
if x == item {
return;
}
}
xs.push(rt::owned(&item));
}

pub(crate) fn elf64_meta(path: &str, b: &[u8], file: &heme_binfmt::Elf64File) -> BinaryMeta {
let has_interp: bool = matches!(heme_binfmt::find_phdr(file, heme_binfmt::PT_INTERP), Some(_));
let mut has_dynamic: bool = matches!(heme_binfmt::find_phdr(file, heme_binfmt::PT_DYNAMIC), Some(_));
let mut text_bytes: u64 = 0;
let mut debug_bytes: u64 = 0;
let mut strip_drop: u64 = 0;
let mut has_sym_or_dbg: bool = false;
let mut needed: Vec<Str> = Vec::new();
for i in 0..file.shdrs.len() as u64 {
let sh: heme_binfmt::Shdr = file.shdrs[i as usize];
let ty: u32 = sh.sh_type;
let sz: u64 = sh.sh_size;
let nm: Str = heme_binfmt::section_name(b, file, i).unwrap_or_default();
if ty == ELF_SHT_PROGBITS && (sh.sh_flags & ELF_SHF_ALLOC_EXEC) == ELF_SHF_ALLOC_EXEC && sz <= b.len() as u64 {
text_bytes += sz;
} else if ty != ELF_SHT_NOBITS && (sh.sh_flags & ELF_SHF_ALLOC) == 0 && sz <= b.len() as u64 {
let is_sym: bool = ty == heme_binfmt::SHT_SYMTAB || nm == ".symtab";
let is_dbg: bool = !is_sym && ty != heme_binfmt::SHT_DYNSYM && (nm.starts_with(".debug_") || nm.starts_with(".zdebug_"));
let is_sym_or_dbg: bool = is_sym || is_dbg;
if is_sym_or_dbg || nm == ".strtab" || nm == ".comment" {
strip_drop += sz;
if is_sym_or_dbg {
has_sym_or_dbg = true;
}
if is_dbg {
debug_bytes = add_capped(debug_bytes, sz, b.len() as u64);
}
}
}
// `binfmt.dynamic_info` walks `PT_DYNAMIC` + `PT_LOAD`, whereas `bbench` reads
// `SHT_DYNAMIC` via `sh_link` (covering fixtures with header-only `PT_DYNAMIC`).
let link: u64 = sh.sh_link as u64;
if ty == ELF_SHT_DYNAMIC && link < file.shdrs.len() as u64 {
if let Some(table) = heme_binfmt::section_bytes(b, file, i) {
has_dynamic = true;
let dynstr: heme_binfmt::Shdr = file.shdrs[link as usize];
let mut cur: u64 = 0;
while table.len() as u64 - cur >= 16 {
let d_tag: i64 = heme_binfmt::u64_le(table, cur).unwrap_or(0) as i64;
let d_val: u64 = heme_binfmt::u64_le(table, cur + 8).unwrap_or(0);
if d_tag == 0 {
break;
}
if d_tag == heme_binfmt::DT_NEEDED {
push_unique_str(&mut needed, &bin_cstr_in(b, dynstr.sh_offset, dynstr.sh_size, d_val));
}
cur += 16;
}
}
}
}
let linkage: &str = if has_interp || !needed.is_empty() {
"dynamic"
} else if file.ehdr.e_type == heme_binfmt::ET_DYN && has_dynamic {
"static-pie"
} else {
"static"
};
BinaryMeta { path: rt::owned(&path), format: Str::lit("ELF64"), arch: elf_arch(file.ehdr.e_machine), file_bytes: b.len() as u64, stripped_bytes: stripped_size(b.len() as u64, strip_drop), text_bytes, debug_bytes, is_stripped: !has_sym_or_dbg, linkage: rt::owned(&linkage), needed_libs: needed, isa_tool: None, zmm_insns: None, ymm_insns: None, disasm_lines: None, isa_note: None, dep_isa_scanned: None, dep_isa_findings: Vec::new() }
}

pub(crate) fn inspect_elf64(path: &str, b: &[u8]) -> BinaryMeta {
if let Some(file) = heme_binfmt::parse_elf64(b) {
return elf64_meta(path, b, &file);
}
// Malformed or truncated ELF64: keep format/arch from the header, report `"unknown"` linkage
// rather than misclassifying a truncated dynamic binary as `"static"`.
header_meta(path, "ELF64", &elf_arch(heme_binfmt::u16_le(b, 18).unwrap_or(0)), b.len() as u64, "unknown")
}

pub(crate) fn macho64_meta(path: &str, cmd_bytes: &[u8], file: &heme_binfmt::Mach64File, file_bytes: u64) -> BinaryMeta {
let mut text_bytes: u64 = 0;
let mut debug_bytes: u64 = 0;
let mut strip_drop: u64 = 0;
let mut has_sym_or_dbg: bool = false;
for i in 0..file.segments.len() as u64 {
let seg: heme_binfmt::Segment64 = file.segments[i as usize];
if seg.name() == "__DWARF" {
has_sym_or_dbg = true;
if seg.filesize <= file_bytes {
strip_drop = add_capped(strip_drop, seg.filesize, file_bytes);
debug_bytes = add_capped(debug_bytes, seg.filesize, file_bytes);
}
}
}
let mut needed: Vec<Str> = Vec::new();
for i in 0..file.sections.len() as u64 {
let sec: heme_binfmt::Section64 = file.sections[i as usize];
if sec.name() == "__text" && sec.segment_name() == "__TEXT" && sec.size <= file_bytes {
text_bytes += sec.size;
}
}
if let Some(sym) = file.symtab {
let nsyms: u64 = sym.nsyms as u64;
let strsize: u64 = sym.strsize as u64;
if nsyms > 0 {
has_sym_or_dbg = true;
}
if strsize <= file_bytes && nsyms <= (file_bytes - strsize) / 16 {
let total_sym: u64 = nsyms * 16 + strsize;
strip_drop = add_capped(strip_drop, total_sym, file_bytes);
}
}
for i in 0..file.dylibs.len() as u64 {
let d: heme_binfmt::Dylib = file.dylibs[i as usize];
if d.cmd == heme_binfmt::LC_LOAD_DYLIB || d.cmd == heme_binfmt::LC_LOAD_WEAK_DYLIB || d.cmd == heme_binfmt::LC_REEXPORT_DYLIB {
push_unique_str(&mut needed, &basename_of(&heme_binfmt::dylib_name(file, d)));
}
}
let mut has_dylinker: bool = false;
if needed.is_empty() {
if let Some(bounds) = heme_binfmt::load_commands(file) {
let mut cursor: heme_binfmt::LoadCommandCursor = bounds.cursor();
while !cursor.done() {
let Some(lc) = cursor.next(cmd_bytes) else {
break;
};
if lc.cmd == MACHO_LC_LOAD_DYLINKER {
has_dylinker = true;
break;
}
}
}
}
let linkage: &str = if has_dylinker || !needed.is_empty() {
"dynamic"
} else {
"static"
};
BinaryMeta { path: rt::owned(&path), format: Str::lit("Mach-O 64"), arch: macho_arch(file.header.cputype), file_bytes, stripped_bytes: stripped_size(file_bytes, strip_drop), text_bytes, debug_bytes, is_stripped: !has_sym_or_dbg, linkage: rt::owned(&linkage), needed_libs: needed, isa_tool: None, zmm_insns: None, ymm_insns: None, disasm_lines: None, isa_note: None, dep_isa_scanned: None, dep_isa_findings: Vec::new() }
}

pub(crate) fn inspect_macho64(path: &str, b: &[u8]) -> BinaryMeta {
// Use `parse_macho64_at` (not `parse_macho64`) so universal `FAT_MAGIC` archives stay `"other"`.
if let Some(file) = heme_binfmt::parse_macho64_at(b, 0, b.len() as u64) {
return macho64_meta(path, b, &file, b.len() as u64);
}
// Malformed or truncated thin Mach-O 64: report `"unknown"` linkage instead of `"static"`.
header_meta(path, "Mach-O 64", &macho_arch(heme_binfmt::u32_le(b, 4).unwrap_or(0)), b.len() as u64, "unknown")
}

pub(crate) fn pe_section_name(b: &[u8], sec: heme_binfmt::PeSection, strtab_off: u64, strtab_len: u64) -> Str {
let raw: Str = sec.name();
if raw.len() > 1 && raw.as_bytes()[0] == b'/' && strtab_len > 0 {
if let Some(delta) = heme_binfmt::parse_decimal_view(&raw, 1, raw.len() as u64) {
let resolved: Str = bin_cstr_in(b, strtab_off, strtab_len, delta);
if !resolved.is_empty() {
return resolved;
}
}
}
raw
}

pub(crate) fn pe_collect_dlls(b: &[u8], file: &heme_binfmt::PeFile, rva: u32, dir_sz: u32, stride: u64, name_field: u64, check_thunks: bool, needed: &mut Vec<Str>) {
if rva == 0 {
return;
}
let Some(base) = heme_binfmt::rva_to_offset(file, rva) else {
return;
};
let sz: u64 = dir_sz as u64;
if sz < stride {
return;
}
let limit: u64 = if sz < b.len() as u64 - base {
base + sz
} else {
b.len() as u64
};
let mut cur: u64 = base;
let mut count: u64 = 0;
while count < PE_MAX_IMPORT_DESCS && limit - cur >= stride {
let name_rva: u32 = heme_binfmt::u32_le(b, cur + name_field).unwrap_or(0);
if check_thunks {
let orig_first: u32 = heme_binfmt::u32_le(b, cur).unwrap_or(0);
let first_thunk: u32 = heme_binfmt::u32_le(b, cur + 16).unwrap_or(0);
if orig_first == 0 && name_rva == 0 && first_thunk == 0 {
break;
}
} else if name_rva == 0 {
break;
}
if name_rva > 0 {
if let Some(name_off) = heme_binfmt::rva_to_offset(file, name_rva) {
push_unique_str(needed, &heme_binfmt::cstr(b, name_off, PE_MAX_DLL_NAME).unwrap_or_default());
}
}
cur += stride;
count += 1;
}
}

pub(crate) fn inspect_pe64(path: &str, b: &[u8], file: &heme_binfmt::PeFile) -> BinaryMeta {
let hdr: heme_binfmt::PeHeader = file.header;
let mut text_bytes: u64 = 0;
let mut debug_bytes: u64 = 0;
let mut strip_drop: u64 = 0;
let mut has_sym_or_dbg: bool = false;
let mut strtab_off: u64 = 0;
let mut strtab_len: u64 = 0;
let sym_ptr: u64 = hdr.pointer_to_symbol_table as u64;
let nsyms: u64 = hdr.number_of_symbols as u64;
if sym_ptr > 0 && nsyms > 0 && nsyms <= b.len() as u64 / 18 {
let sym_bytes: u64 = nsyms * 18;
if matches!(heme_binfmt::span(b, sym_ptr, sym_bytes), Some(_)) {
has_sym_or_dbg = true;
let str_base: u64 = sym_ptr + sym_bytes;
let str_sz: u64 = heme_binfmt::u32_le(b, str_base).unwrap_or(0) as u64;
if str_sz >= 4 && matches!(heme_binfmt::span(b, str_base, str_sz), Some(_)) {
strtab_off = str_base;
strtab_len = str_sz;
strip_drop += sym_bytes + str_sz;
} else {
strip_drop += sym_bytes;
}
}
}
let mut idata_rva: u32 = 0;
let mut idata_sz: u32 = 0;
for i in 0..file.sections.len() as u64 {
let sec: heme_binfmt::PeSection = file.sections[i as usize];
let nm: Str = pe_section_name(b, sec, strtab_off, strtab_len);
let vsize: u64 = sec.virtual_size as u64;
let raw_sz: u64 = sec.size_of_raw_data as u64;
let is_uninit: bool = (sec.characteristics & PE_SCN_CNT_UNINIT) != 0;
let is_code: bool = sec.executable() && (sec.characteristics & PE_SCN_CNT_CODE) != 0;
if !is_uninit && raw_sz > 0 && (is_code || nm == ".text") {
let s_sz: u64 = if vsize > 0 && vsize <= raw_sz {
vsize
} else {
raw_sz
};
if s_sz <= b.len() as u64 {
text_bytes += s_sz;
}
} else if nm.starts_with(".debug") || nm.starts_with(".zdebug") || nm == ".pdb" {
has_sym_or_dbg = true;
if raw_sz <= b.len() as u64 {
strip_drop += raw_sz;
debug_bytes = add_capped(debug_bytes, raw_sz, b.len() as u64);
}
}
if nm == ".idata" && idata_rva == 0 {
idata_rva = sec.virtual_address;
idata_sz = if sec.virtual_size > 0 {
sec.virtual_size
} else {
sec.size_of_raw_data
};
}
}
if text_bytes == 0 {
// For PE32+, `dirs_offset` is `opt + 112`; `SizeOfCode` sits at `opt + 4`.
let size_of_code: u64 = heme_binfmt::u32_le(b, hdr.dirs_offset - 108).unwrap_or(0) as u64;
if size_of_code <= b.len() as u64 {
text_bytes = size_of_code;
}
}
let mut import_rva: u32 = file.import_rva;
let mut import_sz: u32 = file.import_size;
if import_rva == 0 && idata_rva > 0 {
import_rva = idata_rva;
import_sz = idata_sz;
}
let mut needed: Vec<Str> = Vec::new();
pe_collect_dlls(b, file, import_rva, import_sz, 20, 12, true, &mut needed);
if hdr.number_of_rva_and_sizes as u64 > PE_DIR_DELAY_IMPORT {
let dd: u64 = hdr.dirs_offset + PE_DIR_DELAY_IMPORT * 8;
let delay_rva: u32 = heme_binfmt::u32_le(b, dd).unwrap_or(0);
let delay_sz: u32 = heme_binfmt::u32_le(b, dd + 4).unwrap_or(0);
pe_collect_dlls(b, file, delay_rva, delay_sz, 32, 4, false, &mut needed);
}
let linkage: &str = if !needed.is_empty() || import_rva != 0 {
"dynamic"
} else {
"static"
};
BinaryMeta { path: rt::owned(&path), format: Str::lit("PE32+"), arch: pe_arch(hdr.machine), file_bytes: b.len() as u64, stripped_bytes: stripped_size(b.len() as u64, strip_drop), text_bytes, debug_bytes, is_stripped: !has_sym_or_dbg, linkage: rt::owned(&linkage), needed_libs: needed, isa_tool: None, zmm_insns: None, ymm_insns: None, disasm_lines: None, isa_note: None, dep_isa_scanned: None, dep_isa_findings: Vec::new() }
}

pub(crate) fn is_pe64_header(b: &[u8]) -> Option<u64> {
if b.len() < 64 {
return None;
}
let pe: u64 = heme_binfmt::pe_offset(b)?;
if heme_binfmt::u32_le(b, pe) != Some(heme_binfmt::PE_SIGNATURE) {
return None;
}
let opt_sz: u64 = heme_binfmt::u16_le(b, pe + 20)? as u64;
let opt: u64 = heme_binfmt::checked_add(pe, 24)?;
if opt_sz < 2 || matches!(heme_binfmt::span(b, opt, opt_sz), None) {
return None;
}
if heme_binfmt::u16_le(b, opt) == Some(heme_binfmt::PE32_PLUS_MAGIC) {
Some(pe)
} else {
None
}
}

pub(crate) fn inspect_shebang(path: &str, b: &[u8]) -> BinaryMeta {
let line_end: u64 = rt::bytes::find_byte2(b, 2, b.len() as u64, b'\n', b'\r');
let interp_raw: Str = Str::from(rt::text::from_utf8_lossy(&b[2..line_end as usize]).trim_ascii());
let mut libs: Vec<Str> = Vec::new();
if !interp_raw.is_empty() {
libs.push(interp_raw);
}
BinaryMeta { path: rt::owned(&path), format: Str::lit("script"), arch: Str::lit("noarch"), file_bytes: b.len() as u64, stripped_bytes: b.len() as u64, text_bytes: b.len() as u64, is_stripped: true, linkage: Str::lit("script"), needed_libs: libs, debug_bytes: 0, isa_tool: None, zmm_insns: None, ymm_insns: None, disasm_lines: None, isa_note: None, dep_isa_scanned: None, dep_isa_findings: Vec::new() }
}

/// Pure parser inspecting raw binary bytes into `BinaryMeta`.
pub(crate) fn inspect_binary_bytes(path: &str, b: &[u8]) -> BinaryMeta {
if b.len() >= 64 && heme_binfmt::u32_le(b, 0) == Some(heme_binfmt::ELF_MAGIC) && b[4] == heme_binfmt::ELF_CLASS64 && b[5] == heme_binfmt::ELF_DATA_2LSB {
inspect_elf64(path, b)
} else if b.len() as u64 >= heme_binfmt::MACH_HEADER_LEN && heme_binfmt::u32_le(b, 0) == Some(heme_binfmt::MH_MAGIC_64) {
inspect_macho64(path, b)
} else if let Some(file) = heme_binfmt::parse_pe(b) {
if file.header.pe32_plus {
inspect_pe64(path, b, &file)
} else {
header_meta(path, "other", "unknown", b.len() as u64, "unknown")
}
} else if let Some(pe) = is_pe64_header(b) {
header_meta(path, "PE32+", &pe_arch(heme_binfmt::u16_le(b, pe + 4).unwrap_or(0)), b.len() as u64, "unknown")
} else if b.len() >= 2 && b[0] == b'#' && b[1] == b'!' {
inspect_shebang(path, b)
} else {
header_meta(path, "other", "unknown", b.len() as u64, "unknown")
}
}

pub(crate) fn join_cwd_for(cwd: &Option<Str>, p: &str, target_os: u8) -> Str {
if is_abs_path_for(p, target_os) {
return rt::owned(&p);
}
match cwd {
Some(d) => if d.ends_with("/") || (target_os == 2 && d.ends_with("\\")) {
rt::text(&[&d, &p])
} else {
rt::text(&[&d, &"/", &p])
},
None => rt::owned(&p),
}
}

/// Whether executable path resolution falls back to the lexical path or rejects unresolvable paths.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CanonPolicy {
Fallback,
Required,
}

/// Canonicalizes `path` via `std.sys.Fs.resolve`, returning `None` on failure (e.g. non-UTF-8 symlink).
pub(crate) fn try_canonicalize_path(path: &str) -> Option<Str> {
rt::sys::fs::resolve(path).ok()
}

/// Canonicalizes `path` via `std.sys.Fs.resolve` when resolvable, preserving `path` otherwise.
pub(crate) fn canonicalize_existing_path(path: &str) -> Str {
try_canonicalize_path(path).unwrap_or_else(|| rt::owned(&path))
}

pub(crate) fn apply_canon_policy(path: &str, policy: CanonPolicy) -> Option<Str> {
match policy {
CanonPolicy::Fallback => Some(canonicalize_existing_path(path)),
CanonPolicy::Required => try_canonicalize_path(path),
}
}

pub(crate) fn is_regular_file(path: &str) -> bool {
match 'try_13: {
let st: Stat = match rt::sys::fs::stat_follow_os(&rt::OsPath::from_str(path)) { Ok(v) => v, Err(e) => break 'try_13 Err(e) };
Ok(matches!(st.kind, FileKind::File))
} { Ok(v) => v, Err(IoError { .. }) => false, }
}

pub(crate) fn probe_regular_binary_for(path: &str, target_os: u8) -> Option<Str> {
if is_regular_file(path) {
return Some(rt::owned(&path));
}
if target_os == 2 && !has_exe_suffix(path) {
let with_exe: Str = rt::text(&[&path, &".exe"]);
if is_regular_file(&with_exe) {
return Some(with_exe);
}
}
None
}

/// Canonicalized path and stat identity captured during bounded binary inspection so disassembly
/// targets the exact same resolved file without re-running `Fs.resolve` or masking replacement.
#[derive(Debug)]
pub(crate) struct BinaryTarget {
pub(crate) scan_path: Str,
pub(crate) file_id: Option<FileId>,
pub(crate) file_len: u64,
pub(crate) modified_ns: i64,
pub(crate) changed_ns: i64,
}

/// Paired metadata and target identity returned by `inspect_command_binary`.
#[derive(Debug)]
pub(crate) struct InspectedBinary {
pub(crate) meta: BinaryMeta,
pub(crate) target: BinaryTarget,
}

pub(crate) fn binary_target_from_stat(scan_path: &str, st: Stat) -> BinaryTarget {
BinaryTarget { scan_path: rt::owned(&scan_path), file_id: st.file_id(), file_len: st.len, modified_ns: st.modified.ns, changed_ns: st.changed.ns }
}

/// Matches two optional file IDs; per `std.sys.Stat.file_id`, two absent identities never prove
/// aliasing and therefore return `false`.
pub(crate) fn file_ids_match(a: Option<FileId>, b: Option<FileId>) -> bool {
match a {
Some(id_a) => match b {
Some(id_b) => id_a == id_b,
None => false,
},
None => false,
}
}

/// Pure identity equality against a captured [[BinaryTarget]] (regular file, equal byte length,
/// non-absent matching `file_id`, `mtime`, and `ctime`). Size eligibility for bounded inspection
/// and disassembly is checked separately at open time and in `verify_scan_target`, so an unchanged
/// `> 256 MiB` file matches while a verified `<= 256 MiB` file that grows past the limit fails
/// `st.len == tgt.file_len`.
pub(crate) fn stat_matches_binary_target(st: Stat, tgt: &BinaryTarget) -> bool {
matches!(st.kind, FileKind::File) && st.len == tgt.file_len && file_ids_match(st.file_id(), tgt.file_id) && st.modified.ns == tgt.modified_ns && st.changed.ns == tgt.changed_ns
}

pub(crate) fn binary_targets_equal(a: &BinaryTarget, b: &BinaryTarget) -> bool {
a.scan_path == b.scan_path && file_ids_match(a.file_id, b.file_id) && a.file_len == b.file_len && a.modified_ns == b.modified_ns && a.changed_ns == b.changed_ns
}

/// Resolves executable `prog` against `cwd` (when `prog` carries a path separator / drive) or
/// `path_env` (for bare names), without falling back to the parent directory when `cwd` is set.
/// On Windows (`2u8`), bare names NEVER search CWD or relative `PATH` entries, blocking CWD
/// hijacking so execution and binary inspection target the exact same file.
pub(crate) fn resolve_program_path_with(prog: &str, cwd: &Option<Str>, path_env: &str, target_os: u8, canon: CanonPolicy) -> Option<Str> {
if prog.is_empty() {
return None;
}
let has_drive: bool = target_os == 2 && prog.len() >= 2 && is_ascii_alpha_byte(prog.as_bytes()[0]) && prog.as_bytes()[1] == b':';
let has_sep: bool = prog.contains("/") || (target_os == 2 && prog.contains("\\")) || has_drive;
if has_sep {
let candidate: Str = join_cwd_for(cwd, prog, target_os);
if target_os == 2 {
if let Some(found) = probe_regular_binary_for(&candidate, 2) {
return apply_canon_policy(&found, canon);
}
} else if is_executable_file(&candidate) {
return apply_canon_policy(&candidate, canon);
}
return None;
}
let empty_seg: EmptyPathSegment = if target_os == 2 {
EmptyPathSegment::Skip
} else {
EmptyPathSegment::CurrentDir
};
resolve_executable_on_path_with(prog, path_env, cwd, target_os, empty_seg, canon)
}

pub(crate) fn resolve_program_path_for(prog: &str, cwd: &Option<Str>, path_env: &str, target_os: u8) -> Option<Str> {
resolve_program_path_with(prog, cwd, path_env, target_os, CanonPolicy::Fallback)
}

pub(crate) fn resolve_command_binary(spec: &CommandSpec, resolved_exec: &Option<Str>, cwd: &Option<Str>, path_env: &str) -> Result<Option<(Str, Str)>, Str> {
let os_tag: u8 = target_os() as u8;
if let Some(explicit) = &spec.bin_override {
if is_regular_file(explicit) {
return Ok(Some((rt::owned(&explicit), canonicalize_existing_path(explicit))));
}
let via_cwd: Str = join_cwd_for(cwd, explicit, os_tag);
if is_regular_file(&via_cwd) {
return Ok(Some((via_cwd.clone(), canonicalize_existing_path(&via_cwd))));
}
return Err(rt::text(&[&"--bin '", &explicit, &"': file not found or is a directory"]));
}
// In POSIX direct mode, reuse the exact path resolved for execution instead of walking PATH a
// second time; an unresolved bare name has no '/' and stays unresolved here. Relative paths
// are probed strictly inside `cwd` when `cwd` is set (never falling back to the parent dir).
if let Some(exec_path) = resolved_exec {
if !exec_path.contains("/") {
return Ok(None);
}
let candidate: Str = join_cwd_for(cwd, exec_path, os_tag);
if is_executable_file(&candidate) {
return Ok(Some((candidate.clone(), canonicalize_existing_path(&candidate))));
}
return Ok(None);
}
let is_shell_cmd: bool = is_shell_invoked_spec(spec);
let Some(prog) = candidate_program_token(spec) else {
return Ok(None);
};
let canon: CanonPolicy = if is_shell_cmd {
CanonPolicy::Required
} else {
CanonPolicy::Fallback
};
match resolve_program_path_with(&prog, cwd, path_env, os_tag, canon) {
Some(resolved) => {
if is_shell_cmd && is_disallowed_shell_target(&resolved) {
return Ok(None);
}
Ok(Some((resolved.clone(), resolved)))
},
None => Ok(None),
}
}

pub(crate) fn inspect_command_binary(spec: &CommandSpec, resolved_exec: &Option<Str>, cwd: &Option<Str>, path_env: &str) -> Result<Option<InspectedBinary>, Str> {
let path_opt: Option<(Str, Str)> = match resolve_command_binary(spec, resolved_exec, cwd, path_env) {
Ok(v) => v,
Err(e) => return Err(e),
};
let Some((path, target_path)) = &path_opt else {
return Ok(None);
};
// Open with ReadNonBlock and stat the descriptor (not lstat) so symlinks, FIFOs/devices, and
// files exceeding MAX_BIN_INSPECT_BYTES are rejected on the opened fd. Keep anchor_fd open
// while calling std.sys.Fs.read_regular_bounded to block inode reuse (ABA), then confirm
// stat_follow_os still matches so the bytes and BinaryTarget refer to the exact same file.
let anchor_fd: Fd = match rt::sys::fs::open(target_path, OpenHow::ReadNonBlock) { Ok(v) => v, Err(IoError { .. }) => return if spec.bin_override.is_some() {
Err(rt::text(&[&"--bin '", &path, &"': unable to open binary"]))
} else {
Ok(None)
}, };
let _anchor_fd_guard = Scoped::new(anchor_fd, rt::sys::fs::close_quiet);
let st0: Stat = match rt::sys::fs::stat_fd(anchor_fd) { Ok(v) => v, Err(IoError { .. }) => return if spec.bin_override.is_some() {
Err(rt::text(&[&"--bin '", &path, &"': unable to stat"]))
} else {
Ok(None)
}, };
if !matches!(st0.kind, FileKind::File) {
return if spec.bin_override.is_some() {
Err(rt::text(&[&"--bin '", &path, &"': not a regular file"]))
} else {
Ok(None)
};
}
if st0.len > MAX_BIN_INSPECT_BYTES {
let tgt: BinaryTarget = binary_target_from_stat(target_path, st0);
return Ok(Some(InspectedBinary { meta: header_meta(path, "large-file", "unknown", st0.len, "unknown"), target: tgt }));
}
let tgt: BinaryTarget = binary_target_from_stat(target_path, st0);
let raw: Bytes = match rt::sys::fs::read_regular_bounded(target_path, MAX_BIN_INSPECT_BYTES) { Ok(v) => v, Err(IoError { kind, .. }) => {
if matches!(kind, IoKind::Invalid) {
let cur_len: Option<u64> = match 'try_14: {
let st_now: Stat = match rt::sys::fs::stat_fd(anchor_fd) { Ok(v) => v, Err(e) => break 'try_14 Err(e) };
Ok(if st_now.len > MAX_BIN_INSPECT_BYTES {
Some(st_now.len)
} else {
None
})
} { Ok(v) => v, Err(IoError { .. }) => None, };
if let Some(sz) = cur_len {
return Ok(Some(InspectedBinary { meta: header_meta(path, "large-file", "unknown", sz, "unknown"), target: BinaryTarget { scan_path: tgt.scan_path.clone(), ..tgt } }));
}
let replaced: bool = match 'try_15: {
let st_path: Stat = match rt::sys::fs::stat_follow_os(&rt::OsPath::from_str(target_path)) { Ok(v) => v, Err(e) => break 'try_15 Err(e) };
Ok(!stat_matches_binary_target(st_path, &tgt))
} { Ok(v) => v, Err(IoError { .. }) => true, };
if replaced {
return Err(rt::text(&[&"'", &path, &"': binary changed during inspection"]));
}
return if spec.bin_override.is_some() {
Err(rt::text(&[&"--bin '", &path, &"': unable to read regular binary within 256 MiB limit"]))
} else {
Ok(None)
};
}
return if spec.bin_override.is_some() {
Err(rt::text(&[&"--bin '", &path, &"': unable to read binary"]))
} else {
Ok(None)
}
}, };
let st1: Stat = match rt::sys::fs::stat_follow_os(&rt::OsPath::from_str(&tgt.scan_path)) { Ok(v) => v, Err(IoError { .. }) => return Err(rt::text(&[&"'", &path, &"': binary changed or vanished during inspection"])), };
if raw.len() as u64 != st0.len || !stat_matches_binary_target(st1, &tgt) {
return Err(rt::text(&[&"'", &path, &"': binary changed during inspection"]));
}
Ok(Some(InspectedBinary { meta: inspect_binary_bytes(path, &raw), target: tgt }))
}
