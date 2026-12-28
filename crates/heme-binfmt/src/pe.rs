//! `pkg/binfmt/pe.blood`.
use crate::*;

/// `MZ` as a little-endian word.
pub const PE_DOS_MAGIC: u16 = 0x5A4D;

/// `PE\0\0` as a little-endian word.
pub const PE_SIGNATURE: u32 = 0x0000_4550;

/// PE32 optional-header magic.
pub const PE32_MAGIC: u16 = 0x010B;

/// PE32+ optional-header magic.
pub const PE32_PLUS_MAGIC: u16 = 0x020B;

/// COFF `Machine` for x86-64.
pub const PE_MACHINE_AMD64: u16 = 0x8664;

/// COFF `Machine` for ARM64.
pub const PE_MACHINE_ARM64: u16 = 0xAA64;

/// `IMAGE_DIRECTORY_ENTRY_EXPORT`.
pub const PE_DIR_EXPORT: u64 = 0;

/// `IMAGE_DIRECTORY_ENTRY_IMPORT`.
pub const PE_DIR_IMPORT: u64 = 1;

/// `IMAGE_SCN_MEM_EXECUTE`.
pub const PE_SCN_MEM_EXECUTE: u32 = 0x2000_0000;

/// `IMAGE_SCN_MEM_READ`.
pub const PE_SCN_MEM_READ: u32 = 0x4000_0000;

pub(crate) const PE_OPTIONAL_OFFSET: u64 = 4 + 20;

pub(crate) const PE_CHECKSUM_FIELD: u64 = 64;

pub(crate) const PE_SECTION_ENTRY: u64 = 40;

/// The `IMAGE_FILE_MACHINE` plus optional-header facts the gate checks.
#[derive(Clone, Copy, Debug)]
pub struct PeHeader {
pub machine: u16,
pub number_of_sections: u16,
pub time_date_stamp: u32,
pub pointer_to_symbol_table: u32,
pub number_of_symbols: u32,
pub size_of_optional_header: u16,
pub characteristics: u16,
pub magic: u16,
pub pe32_plus: bool,
pub address_of_entry_point: u32,
pub image_base: u64,
pub section_alignment: u32,
pub file_alignment: u32,
pub size_of_image: u32,
pub size_of_headers: u32,
pub checksum: u32,
pub subsystem: u16,
pub dll_characteristics: u16,
pub number_of_rva_and_sizes: u32,
pub dirs_offset: u64,
}

/// One 40-byte section-table entry.
#[derive(Clone, Copy, Debug)]
pub struct PeSection {
pub name: [u8; 8],
pub virtual_size: u32,
pub virtual_address: u32,
pub size_of_raw_data: u32,
pub pointer_to_raw_data: u32,
pub pointer_to_relocations: u32,
pub pointer_to_linenumbers: u32,
pub number_of_relocations: u16,
pub number_of_linenumbers: u16,
pub characteristics: u32,
}

/// One decoded PE image: its header, sections and the data directories the gate reads.
#[derive(Clone, Debug)]
pub struct PeFile {
pub header: PeHeader,
pub sections: Vec<PeSection>,
pub import_rva: u32,
pub import_size: u32,
pub export_rva: u32,
pub export_size: u32,
/// The length of the image buffer the file was parsed from.
pub file_len: u64,
/// The exclusive end of the header-mapping fast path: the minimum of SizeOfHeaders, the
/// lowest section RVA, and the image buffer's own length.
pub header_limit: u64,
}

/// One imported DLL and the symbols the image takes from it.
#[derive(Clone, Debug)]
pub struct PeImport {
pub dll: Str,
pub functions: Vec<Str>,
pub ordinals: Vec<u16>,
}

/// A header verdict, with the reason a shipping build would be refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PeValidation {
Valid(u16),
Invalid(Str),
}
rt::shown_piece!(PeValidation);
impl std::fmt::Display for PeValidation {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
PeValidation::Valid(v0) => write!(f, "PeValidation.Valid {{ machine: {} }}", v0),
PeValidation::Invalid(v0) => write!(f, "PeValidation.Invalid {{ reason: {} }}", v0),
}
}
}

/// How a PE import's DLL name fares against the release gate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DllKind {
System,
Forbidden,
Unlisted,
}
rt::shown_piece!(DllKind);
impl std::fmt::Display for DllKind {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
DllKind::System => f.write_str("DllKind.System"),
DllKind::Forbidden => f.write_str("DllKind.Forbidden"),
DllKind::Unlisted => f.write_str("DllKind.Unlisted"),
}
}
}

impl PeSection {
/// A section's NUL-trimmed eight-byte name.
pub fn name(self) -> Str {
let end: u64 = rt::bytes::find_byte(&self.name, 0, 8, 0);
rt::text::from_utf8_lossy(&self.name[..end as usize])
}
}

impl PeSection {
/// Whether section `sec` is executable.
pub fn executable(self) -> bool {
(self.characteristics & PE_SCN_MEM_EXECUTE) != 0
}
}

impl PeSection {
/// Whether section `sec` is readable.
pub fn readable(self) -> bool {
(self.characteristics & PE_SCN_MEM_READ) != 0
}
}

/// Reads the `e_lfanew` pointer of a DOS header, or `None` without an `MZ` signature or a full
/// `e_lfanew` field.
pub fn pe_offset(bytes: &[u8]) -> Option<u64> {
if u16_le(bytes, 0).unwrap_or(0) != PE_DOS_MAGIC {
return None;
}
Some(u32_le(bytes, 0x3C)? as u64)
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum PeHeaderMode {
Image,
Gate,
}

pub(crate) fn decode_pe_header(bytes: &[u8], pe_off: u64, mode: PeHeaderMode) -> Result<PeHeader, Str> {
if u32_le(bytes, pe_off).unwrap_or(0) != PE_SIGNATURE {
return Err(Str::lit("no PE signature at e_lfanew"));
}
let coff: u64 = pe_off + 4;
let machine: u16 = u16_le(bytes, coff).unwrap_or(0);
if matches!(mode, PeHeaderMode::Gate) && machine != PE_MACHINE_AMD64 && machine != PE_MACHINE_ARM64 {
return Err(Str::lit("COFF machine is not 0x8664 (x86-64) or 0xaa64 (ARM64)"));
}
let number_of_sections: u16 = u16_le(bytes, coff + 2).unwrap_or(0);
let size_of_optional_header: u16 = u16_le(bytes, coff + 16).unwrap_or(0);
let opt: u64 = pe_off + PE_OPTIONAL_OFFSET;
let size_of_optional_header_u64: u64 = size_of_optional_header as u64;
let magic: u16 = u16_le(bytes, opt).unwrap_or(0);
let plus: bool = magic == PE32_PLUS_MAGIC;
let fixed_opt_min: u64 = if plus {
112
} else {
96
};
if matches!(mode, PeHeaderMode::Gate) && (size_of_optional_header_u64 < 112 || opt > bytes.len() as u64 || size_of_optional_header_u64 > bytes.len() as u64 - opt) {
return Err(Str::lit("missing or truncated PE Optional Header"));
}
if matches!(mode, PeHeaderMode::Gate) && !plus {
return Err(Str::lit("optional-header magic is not 0x20b (PE32+)"));
}
if matches!(mode, PeHeaderMode::Image) && ((magic != PE32_MAGIC && !plus) || size_of_optional_header_u64 < fixed_opt_min || opt > bytes.len() as u64 || size_of_optional_header_u64 > bytes.len() as u64 - opt) {
return Err(Str::lit("missing or truncated PE Optional Header"));
}
let number_of_rva_and_sizes: u32 = u32_le(bytes, opt + fixed_opt_min - 4).unwrap_or(0);
if number_of_rva_and_sizes as u64 > (size_of_optional_header_u64 - fixed_opt_min) / 8 {
return Err(Str::lit("NumberOfRvaAndSizes exceeds the optional header's data directories"));
}
let table: u64 = opt + size_of_optional_header_u64;
if number_of_sections as u64 > (bytes.len() as u64 - table) / PE_SECTION_ENTRY {
return Err(Str::lit("section table is truncated"));
}
Ok(PeHeader { machine, number_of_sections, time_date_stamp: u32_le(bytes, coff + 4).unwrap_or(0), pointer_to_symbol_table: u32_le(bytes, coff + 8).unwrap_or(0), number_of_symbols: u32_le(bytes, coff + 12).unwrap_or(0), size_of_optional_header, characteristics: u16_le(bytes, coff + 18).unwrap_or(0), magic, pe32_plus: plus, address_of_entry_point: u32_le(bytes, opt + 16).unwrap_or(0), image_base: if plus {
u64_le(bytes, opt + 24).unwrap_or(0)
} else {
u32_le(bytes, opt + 28).unwrap_or(0) as u64
}, section_alignment: u32_le(bytes, opt + 32).unwrap_or(0), file_alignment: u32_le(bytes, opt + 36).unwrap_or(0), size_of_image: u32_le(bytes, opt + 56).unwrap_or(0), size_of_headers: u32_le(bytes, opt + 60).unwrap_or(0), checksum: u32_le(bytes, opt + PE_CHECKSUM_FIELD).unwrap_or(0), subsystem: u16_le(bytes, opt + 68).unwrap_or(0), dll_characteristics: u16_le(bytes, opt + 70).unwrap_or(0), number_of_rva_and_sizes, dirs_offset: opt + fixed_opt_min })
}

/// Parses a PE32 or PE32+ image: DOS stub pointer, `PE\0\0`, COFF header, optional header, section
/// table and the import/export data directories.
pub fn parse_pe(bytes: &[u8]) -> Option<PeFile> {
let pe_off: u64 = pe_offset(bytes)?;
let header: PeHeader = match decode_pe_header(bytes, pe_off, PeHeaderMode::Image) {
Ok(header) => header,
Err(_) => return None,
};
let nsecs: u64 = header.number_of_sections as u64;
let mut sections: Vec<PeSection> = Vec::with_capacity(nsecs as usize);
let table: u64 = pe_off + PE_OPTIONAL_OFFSET + header.size_of_optional_header as u64;
let mut header_limit: u64 = if (header.size_of_headers as u64) < bytes.len() as u64 {
header.size_of_headers as u64
} else {
bytes.len() as u64
};
let mut i: u64 = 0;
while i < nsecs {
let at: u64 = table + i * PE_SECTION_ENTRY;
let va_u32: u32 = load_u32_le(bytes, at + 12);
let va: u64 = va_u32 as u64;
if va < header_limit {
header_limit = va;
}
let mut nm: [u8; 8] = [0u8; 8];
store_u64_le(&mut nm, 0, load_u64_le(bytes, at));
sections.push(PeSection { name: nm, virtual_size: load_u32_le(bytes, at + 8), virtual_address: va_u32, size_of_raw_data: load_u32_le(bytes, at + 16), pointer_to_raw_data: load_u32_le(bytes, at + 20), pointer_to_relocations: load_u32_le(bytes, at + 24), pointer_to_linenumbers: load_u32_le(bytes, at + 28), number_of_relocations: load_u16_le(bytes, at + 32), number_of_linenumbers: load_u16_le(bytes, at + 34), characteristics: load_u32_le(bytes, at + 36) });
i += 1;
}
let mut import_rva: u32 = 0;
let mut import_size: u32 = 0;
let mut export_rva: u32 = 0;
let mut export_size: u32 = 0;
if header.number_of_rva_and_sizes as u64 > PE_DIR_IMPORT {
import_rva = u32_le(bytes, header.dirs_offset + PE_DIR_IMPORT * 8).unwrap_or(0);
import_size = u32_le(bytes, header.dirs_offset + PE_DIR_IMPORT * 8 + 4).unwrap_or(0);
}
if header.number_of_rva_and_sizes as u64 > PE_DIR_EXPORT {
export_rva = u32_le(bytes, header.dirs_offset + PE_DIR_EXPORT * 8).unwrap_or(0);
export_size = u32_le(bytes, header.dirs_offset + PE_DIR_EXPORT * 8 + 4).unwrap_or(0);
}
Some(PeFile { header, sections, import_rva, import_size, export_rva, export_size, file_len: bytes.len() as u64, header_limit })
}

/// Copies eight section-name bytes into a fixed array.
pub fn fixed8(raw: &[u8]) -> [u8; 8] {
let mut out: [u8; 8] = [0u8; 8];
let mut i: u64 = 0;
while i < 8 && i < raw.len() as u64 {
out[i as usize] = raw[i as usize];
i += 1;
}
out
}

/// Translates an RVA to a file offset through the header area or the section that holds it,
/// answering `None` for an RVA in a section's virtual-only tail, outside every section, or whose
/// mapped byte lies past the image buffer.
pub fn rva_to_offset(file: &PeFile, rva: u32) -> Option<u64> {
let r: u64 = rva as u64;
// The header fast path applies only below the lowest section's RVA and the buffer's end, so
// a section mapped low in the image is never shadowed by file-header bytes.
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

/// The section that holds `rva`.
pub fn section_for_rva(file: &PeFile, rva: u32) -> Option<PeSection> {
let r: u64 = rva as u64;
let mut i: u64 = 0;
while i < file.sections.len() as u64 {
let sec: PeSection = file.sections[i as usize];
let va: u64 = sec.virtual_address as u64;
let vlen: u64 = if sec.virtual_size != 0 {
sec.virtual_size as u64
} else {
sec.size_of_raw_data as u64
};
if r >= va && r - va < vlen {
return Some(sec);
}
i += 1;
}
None
}

/// Validates the Windows gate: `MZ`, `PE\0\0`, PE32+ `0x020B`, and machine `0x8664` or `0xAA64`.
pub fn validate_pe32_plus(bytes: &[u8]) -> PeValidation {
match pe_offset(bytes) {
None => PeValidation::Invalid(Str::lit("missing MZ/PE signature or truncated header")),
Some(off) => match decode_pe_header(bytes, off, PeHeaderMode::Gate) {
Ok(header) => PeValidation::Valid(header.machine),
Err(reason) => PeValidation::Invalid(reason),
},
}
}

pub(crate) fn is_forbidden_runtime_dll_lower(lower: &str) -> bool {
let b = lower.as_bytes();
if b.len() < 4 {
return false;
}
match b[0] {
b'l' => lower.starts_with("libgcc") || lower.starts_with("libstdc") || lower.starts_with("libwinpthread") || lower.starts_with("libssp") || lower.starts_with("libc++"),
b'm' => lower.starts_with("msys") || lower.starts_with("mingwm"),
b'z' => lower.starts_with("zlib1"),
b'c' => lower.starts_with("cygwin"),
_ => false,
}
}

/// Whether `name` is a non-Windows runtime DLL the gate refuses (lowercased prefix match).
pub fn is_forbidden_runtime_dll(name: &str) -> bool {
is_forbidden_runtime_dll_lower(&rt::text::lower(name))
}

/// Classifies an import against the documented Windows allowlist.
pub fn classify_dll(name: &str) -> DllKind {
let lower: Str = rt::text::lower(name);
if is_forbidden_runtime_dll_lower(&lower) {
return DllKind::Forbidden;
}
let sys: bool = match lower.len() as u64 {
9 => lower == "ntdll.dll",
10 => lower == "bcrypt.dll" || lower == "ws2_32.dll",
11 => lower == "userenv.dll" || lower == "shell32.dll" || lower == "sechost.dll",
12 => lower == "kernel32.dll" || lower == "advapi32.dll" || lower == "ucrtbase.dll" || lower == "vcruntime140",
14 => lower == "kernelbase.dll" || lower.starts_with("vcruntime140"),
_ => if lower.len() >= 12 {
lower.starts_with("vcruntime140") || lower.starts_with("api-ms-win-crt-") || lower.starts_with("api-ms-win-core-")
} else {
false
},
};
if sys {
return DllKind::System;
}
DllKind::Unlisted
}

/// Exclusive upper bound of every `u32` RVA (`2^32`).
pub(crate) const PE_RVA_LIMIT: u64 = 0x1_0000_0000;

/// Section counts at or below this threshold stay on the zero-allocation linear scan.
pub(crate) const PE_RVA_INDEX_THRESHOLD: u64 = 8;

#[inline]
pub(crate) fn pe_section_vlen(sec: PeSection) -> u64 {
if sec.virtual_size != 0 {
sec.virtual_size as u64
} else {
sec.size_of_raw_data as u64
}
}

#[inline]
pub(crate) fn pe_section_clamped_end(sec: PeSection) -> u64 {
let end: u64 = sec.virtual_address as u64 + pe_section_vlen(sec);
if end > PE_RVA_LIMIT {
PE_RVA_LIMIT
} else {
end
}
}

/// One strictly disjoint, raw-backed virtual sub-interval of the winning section covering it.
/// `raw` is pre-shifted by `lo - sec.virtual_address` and `mapped` is clamped to the remaining
/// raw bytes inside `[lo, hi)`, so lookups test `r - va < mapped` and return `raw + (r - va)`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct PeRvaSpan {
pub(crate) va: u64,
pub(crate) mapped: u64,
pub(crate) raw: u64,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct PeSectionEntry {
pub(crate) va: u64,
pub(crate) end: u64,
pub(crate) idx: u64,
}

#[inline]
pub(crate) fn pe_rva_span_slice(sec: PeSection, lo: u64, hi: u64) -> PeRvaSpan {
let skip: u64 = lo - sec.virtual_address as u64;
let rlen: u64 = sec.size_of_raw_data as u64;
let sub_rlen: u64 = if rlen > skip {
rlen - skip
} else {
0
};
let sub_vlen: u64 = hi - lo;
let mapped: u64 = if sub_vlen < sub_rlen {
sub_vlen
} else {
sub_rlen
};
PeRvaSpan { va: lo, mapped, raw: sec.pointer_to_raw_data as u64 + skip }
}

#[inline]
pub(crate) fn pe_push_span_if_mapped(sec: PeSection, lo: u64, hi: u64, out: &mut Vec<PeRvaSpan>) {
let span: PeRvaSpan = pe_rva_span_slice(sec, lo, hi);
if span.mapped > 0 {
out.push(span);
}
}

/// True when non-empty sections are strictly ordered and disjoint by virtual address (already true
/// for standard linkers), allowing a 1-slot section cache with zero allocation.
pub(crate) fn pe_sections_sorted_disjoint(sections: &[PeSection]) -> bool {
let mut have_prev: bool = false;
let mut prev_end: u64 = 0;
for i in 0u64..sections.len() as u64 {
let sec: PeSection = sections[i as usize];
let vlen: u64 = pe_section_vlen(sec);
if vlen == 0 {
continue;
}
let va: u64 = sec.virtual_address as u64;
if have_prev && prev_end > va {
return false;
}
prev_end = va + vlen;
have_prev = true;
}
true
}

/// Discards expired sections (`end <= lo`) from the min-heap of original section-table indices and
/// returns the lowest still-active index covering `lo`, if any.
pub(crate) fn pe_sweep_winner(sections: &[PeSection], active: &mut BinaryHeap<Reverse<u64>>, lo: u64) -> Option<u64> {
loop {
let top: u64 = match active.peek_view() {
Some(r) => r.value,
None => return None,
};
if pe_section_clamped_end(sections[top as usize]) <= lo {
let _ = active.pop();
} else {
return Some(top);
}
}
}

/// Flattens overlapping non-empty sections (sorted by `va` ascending) into at most `2 * m - 1`
/// strictly disjoint, sorted spans via a sweep line over their endpoints. Virtual-only sections
/// and tails stay in the active set so earlier entries shadow later ones identically to
/// `section_for_rva`, and adjacent elementary intervals with the same winner coalesce before
/// zero-raw spans are omitted.
pub(crate) fn flatten_pe_sections(sections: &[PeSection], entries: &[PeSectionEntry]) -> Vec<PeRvaSpan> {
let m: u64 = entries.len() as u64;
if m == 0 {
return Vec::new();
}
let mut coords: Vec<u64> = Vec::with_capacity((m * 2) as usize);
for i in 0u64..m {
coords.push(entries[i as usize].va);
coords.push(entries[i as usize].end);
}
rt::vec_::sort_u64(&mut coords);
let mut active: BinaryHeap<Reverse<u64>> = rt::BinaryHeap::with_capacity(m);
let mut out: Vec<PeRvaSpan> = Vec::with_capacity(m as usize);
let mut ei: u64 = 0;
let mut run_valid: bool = false;
let mut run_idx: u64 = 0;
let mut run_lo: u64 = 0;
let mut run_end: u64 = 0;
let last_coord: u64 = coords.len() as u64 - 1;
for ci in 0u64..last_coord {
let lo: u64 = coords[ci as usize];
let hi: u64 = coords[(ci + 1) as usize];
if hi == lo {
continue;
}
while ei < m && entries[ei as usize].va <= lo {
active.push(rt::Reverse::new(entries[ei as usize].idx));
ei += 1;
}
if let Some(winner_idx) = pe_sweep_winner(sections, &mut active, lo) {
if run_valid && run_idx == winner_idx && run_end == lo {
run_end = hi;
} else {
if run_valid {
pe_push_span_if_mapped(sections[run_idx as usize], run_lo, run_end, &mut out);
}
run_valid = true;
run_idx = winner_idx;
run_lo = lo;
run_end = hi;
}
}
}
if run_valid {
pe_push_span_if_mapped(sections[run_idx as usize], run_lo, run_end, &mut out);
}
out
}

/// Builds the strictly disjoint, VA-sorted lookup spans used for `O(log S)` RVA translation once a
/// file has more than `PE_RVA_INDEX_THRESHOLD` sections. Disjoint tables bypass the sweep line.
pub(crate) fn build_sorted_pe_sections(file: &PeFile) -> Vec<PeRvaSpan> {
let sections = &file.sections[..];
let n: u64 = sections.len() as u64;
if n <= PE_RVA_INDEX_THRESHOLD {
return Vec::new();
}
if pe_sections_sorted_disjoint(sections) {
let mut out: Vec<PeRvaSpan> = Vec::with_capacity(n as usize);
for i in 0u64..n {
let sec: PeSection = sections[i as usize];
if pe_section_vlen(sec) == 0 {
continue;
}
pe_push_span_if_mapped(sec, sec.virtual_address as u64, pe_section_clamped_end(sec), &mut out);
}
return out;
}
let mut entries: Vec<PeSectionEntry> = Vec::with_capacity(n as usize);
for i in 0u64..n {
let sec: PeSection = sections[i as usize];
if pe_section_vlen(sec) == 0 {
continue;
}
entries.push(PeSectionEntry { va: sec.virtual_address as u64, end: pe_section_clamped_end(sec), idx: i });
}
let m: u64 = entries.len() as u64;
if m == 0 {
return Vec::new();
}
rt::sure(rt::vec_::sort_by(&mut entries, |&a, &b| -> Result<_, std::convert::Infallible> { Ok(a.va.cmp(&b.va).then(a.idx.cmp(&b.idx))) }));
let mut has_overlap: bool = false;
for i in 1u64..m {
if entries[(i - 1) as usize].end > entries[i as usize].va {
has_overlap = true;
break;
}
}
if !has_overlap {
let mut out: Vec<PeRvaSpan> = Vec::with_capacity(m as usize);
for i in 0u64..m {
let e: PeSectionEntry = entries[i as usize];
pe_push_span_if_mapped(sections[e.idx as usize], e.va, e.end, &mut out);
}
return out;
}
flatten_pe_sections(sections, &entries)
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum PeRvaMode {
LinearOverlap,
LinearDisjoint,
Indexed,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct PeRvaSlot {
pub(crate) va: u64,
pub(crate) limit: u64,
pub(crate) raw: u64,
pub(crate) mode: PeRvaMode,
}

pub(crate) fn make_pe_rva_slot(file: &PeFile) -> PeRvaSlot {
let mode: PeRvaMode = if file.sections.len() as u64 > PE_RVA_INDEX_THRESHOLD {
PeRvaMode::Indexed
} else if pe_sections_sorted_disjoint(&file.sections) {
PeRvaMode::LinearDisjoint
} else {
PeRvaMode::LinearOverlap
};
PeRvaSlot { va: 0, limit: 0, raw: 0, mode }
}

#[inline]
pub(crate) fn rva_to_offset_cached(file: &PeFile, sorted: &[PeRvaSpan], slot: &mut PeRvaSlot, rva: u32) -> Option<u64> {
let r: u64 = rva as u64;
if r < file.header_limit && r < file.file_len {
return Some(r);
}
if r >= slot.va && r - slot.va < slot.limit {
return Some(slot.raw + (r - slot.va));
}
let is_indexed: bool = matches!(slot.mode, PeRvaMode::Indexed);
let span: PeRvaSpan = if is_indexed {
let mut lo: u64 = 0;
let mut hi: u64 = sorted.len() as u64;
while lo < hi {
let mid: u64 = lo + (hi - lo) / 2;
if sorted[mid as usize].va <= r {
lo = mid + 1;
} else {
hi = mid;
}
}
if lo == 0 {
return None;
}
sorted[(lo - 1) as usize]
} else {
let sec: PeSection = section_for_rva(file, rva)?;
pe_rva_span_slice(sec, sec.virtual_address as u64, pe_section_clamped_end(sec))
};
let delta: u64 = r - span.va;
if delta >= span.mapped {
return None;
}
let off: u64 = checked_add(span.raw, delta)?;
if off >= file.file_len {
return None;
}
let cacheable: bool = !matches!(slot.mode, PeRvaMode::LinearOverlap);
if cacheable && span.raw <= file.file_len {
let avail: u64 = file.file_len - span.raw;
slot.va = span.va;
slot.raw = span.raw;
slot.limit = if span.mapped < avail {
span.mapped
} else {
avail
};
}
Some(off)
}

pub(crate) const PE_MAX_IMPORT_DESCRIPTORS: u64 = 4096;

pub(crate) const PE_MAX_IMPORT_THUNKS: u64 = 65_536;

pub(crate) const PE_MAX_IMPORT_STRING_BYTES: u64 = 4 * 1024 * 1024;

pub(crate) const PE_MAX_IMPORT_NAME_BYTES: u64 = 4096;

/// Reads a NUL-terminated import name capped at `PE_MAX_IMPORT_NAME_BYTES` without exceeding
/// `remaining` decoded UTF-8 bytes. Sets `exhausted` and returns `None` when the budget is full,
/// or returns `None` when `at` is past the end of `bytes`.
pub(crate) fn read_import_name(bytes: &[u8], at: u64, remaining: u64, exhausted: &mut bool) -> Option<Str> {
if at > bytes.len() as u64 {
return None;
}
let avail: u64 = bytes.len() as u64 - at;
let cap: u64 = if PE_MAX_IMPORT_NAME_BYTES > avail {
avail
} else {
PE_MAX_IMPORT_NAME_BYTES
};
let end: u64 = rt::bytes::find_byte(bytes, at, at + cap, 0);
let raw_len: u64 = end - at;
if raw_len > remaining {
*exhausted = true;
return None;
}
if raw_len == 0 {
return Some(Str::new());
}
let decoded: Str = rt::text::from_utf8_lossy(&bytes[at as usize..end as usize]);
if decoded.len() as u64 > remaining {
*exhausted = true;
return None;
}
Some(decoded)
}

/// Resolves the import directory file offset and descriptor cap (at most
/// `PE_MAX_IMPORT_DESCRIPTORS`), or `None` when absent, unmapped, or shorter than one 20-byte entry.
pub(crate) fn import_dir_limit(file: &PeFile) -> Option<u64> {
if file.import_rva == 0 {
return None;
}
if file.import_size != 0 && file.import_size < 20 {
return None;
}
let _: u64 = rva_to_offset(file, file.import_rva)?;
let mut max: u64 = PE_MAX_IMPORT_DESCRIPTORS;
if file.import_size != 0 {
let from_size: u64 = file.import_size as u64 / 20;
if from_size < max {
max = from_size;
}
}
Some(max)
}

/// Reads the 20-byte import descriptor at RVA `import_rva + index * 20` and returns `(ilt, name_rva, iat)`
/// when all 20 bytes map contiguously within a single section or header, fit in `bytes`, and are not
/// the all-zero terminator.
pub(crate) fn read_import_descriptor(bytes: &[u8], file: &PeFile, sorted: &[PeRvaSpan], slot: &mut PeRvaSlot, import_rva: u32, index: u64) -> Option<(u32, u32, u32)> {
let byte_off: u64 = index * 20;
let rva_u64: u64 = checked_add(import_rva as u64, byte_off)?;
if rva_u64 > 0xFFFF_FFEC {
return None;
}
let rva: u32 = rva_u64 as u32;
let at: u64 = rva_to_offset_cached(file, sorted, slot, rva)?;
if rva_u64 < file.header_limit {
if file.header_limit - rva_u64 < 20 {
return None;
}
} else if rva_u64 >= slot.va && rva_u64 - slot.va < slot.limit && !matches!(slot.mode, PeRvaMode::LinearOverlap) {
if slot.limit - (rva_u64 - slot.va) < 20 {
return None;
}
} else {
// Unsorted/overlapping-section mode: require all 20 bytes [rva, rva + 20) to fall inside
// the single winning section's raw data with no earlier section overlapping, matching the
// single-span check used in sorted and indexed modes.
let end_rva: u64 = rva_u64 + 20;
let mut matched: bool = false;
for si in 0u64..file.sections.len() as u64 {
let sec: PeSection = file.sections[si as usize];
let sva: u64 = sec.virtual_address as u64;
let send: u64 = pe_section_clamped_end(sec);
if rva_u64 >= sva && rva_u64 < send {
let delta: u64 = rva_u64 - sva;
let rlen: u64 = sec.size_of_raw_data as u64;
if send - rva_u64 < 20 || rlen <= delta || rlen - delta < 20 {
return None;
}
matched = true;
break;
}
if send <= sva {
continue;
}
if sva < end_rva && send > rva_u64 {
return None;
}
}
if !matched {
return None;
}
}
if at > bytes.len() as u64 || bytes.len() as u64 - at < 20 {
return None;
}
let ilt: u32 = load_u32_le(bytes, at);
let stamp: u32 = load_u32_le(bytes, at + 4);
let chain: u32 = load_u32_le(bytes, at + 8);
let name_rva: u32 = load_u32_le(bytes, at + 12);
let iat: u32 = load_u32_le(bytes, at + 16);
if ilt == 0 && stamp == 0 && chain == 0 && name_rva == 0 && iat == 0 {
return None;
}
Some((ilt, name_rva, iat))
}

/// Cursor over a PE import directory, sharing its cached section lookup and DLL-name byte budget
/// between `parse_imports` and `scan_imported_dlls`.
#[derive(Clone, Debug)]
pub(crate) struct PeImportCursor {
pub(crate) import_rva: u32,
pub(crate) max: u64,
pub(crate) index: u64,
pub(crate) sorted_secs: Vec<PeRvaSpan>,
pub(crate) rva_slot: PeRvaSlot,
pub(crate) dll_string_bytes: u64,
}

/// Outcome of advancing a `PeImportCursor` by one descriptor.
#[derive(Clone, Debug)]
pub(crate) enum PeImportStep {
Entry { dll_name: Str, thunk_rva: u32 },
Done,
BudgetFull,
}

/// Initializes a cursor over `file`'s import directory, or `None` when absent, unmapped, or
/// shorter than one 20-byte descriptor.
pub(crate) fn open_import_cursor(file: &PeFile) -> Option<PeImportCursor> {
let max: u64 = import_dir_limit(file)?;
let sorted_secs: Vec<PeRvaSpan> = build_sorted_pe_sections(file);
let rva_slot: PeRvaSlot = make_pe_rva_slot(file);
Some(PeImportCursor { import_rva: file.import_rva, max, index: 0, sorted_secs, rva_slot, dll_string_bytes: 0 })
}

/// Reads the next non-zero import descriptor and decodes its DLL name within
/// `PE_MAX_IMPORT_STRING_BYTES`.
#[inline]
pub(crate) fn next_import_descriptor(bytes: &[u8], file: &PeFile, cursor: &mut PeImportCursor) -> PeImportStep {
if cursor.index >= cursor.max {
return PeImportStep::Done;
}
let desc: (u32, u32, u32) = match { let import_rva = cursor.import_rva; let index = cursor.index; read_import_descriptor(bytes, file, &cursor.sorted_secs, &mut cursor.rva_slot, import_rva, index) } {
Some(d) => d,
None => return PeImportStep::Done,
};
let mut dll_name: Str = Str::new();
if desc.1 != 0 && let Some(off) = rva_to_offset_cached(file, &cursor.sorted_secs, &mut cursor.rva_slot, desc.1) {
let mut exhausted: bool = false;
if let Some(name) = read_import_name(bytes, off, PE_MAX_IMPORT_STRING_BYTES - cursor.dll_string_bytes, &mut exhausted) {
cursor.dll_string_bytes += name.len() as u64;
dll_name = name;
}
if exhausted {
return PeImportStep::BudgetFull;
}
}
let thunk_rva: u32 = if desc.0 != 0 {
desc.0
} else {
desc.2
};
cursor.index += 1;
PeImportStep::Entry { dll_name, thunk_rva }
}

/// Every imported DLL name and its symbols, in descriptor order, matching `llvm-readobj
/// --coff-imports`. Bounded to at most 4096 descriptors, 65,536 decoded thunks total, 4 MiB of
/// decoded DLL-name bytes, and a separate 4 MiB of decoded function-name bytes so aliased tables
/// cannot trigger unbounded allocation. Exhausting the function-name budget stops decoding further
/// thunks while continuing to enumerate subsequent DLL descriptors; exhausting the DLL-name budget
/// stops the descriptor walk and returns a partial result. Callers that need fail-closed DLL
/// enumeration must use [[try_imported_dlls]].
pub fn parse_imports(bytes: &[u8], file: &PeFile) -> Vec<PeImport> {
let mut out: Vec<PeImport> = Vec::new();
let mut cursor: PeImportCursor = match open_import_cursor(file) {
Some(c) => c,
None => return out,
};
let mut total_thunks: u64 = 0;
let mut fn_string_bytes: u64 = 0;
let mut fn_budget_full: bool = false;
loop {
let (dll_name, thunk_rva) = match next_import_descriptor(bytes, file, &mut cursor) {
PeImportStep::Entry { dll_name, thunk_rva } => (dll_name, thunk_rva),
PeImportStep::Done => break,
PeImportStep::BudgetFull => break,
};
let mut functions: Vec<Str> = Vec::new();
let mut ordinals: Vec<u16> = Vec::new();
if thunk_rva != 0 && total_thunks < PE_MAX_IMPORT_THUNKS && !fn_budget_full {
// A PE32 thunk is four bytes with bit 31 as the ordinal flag; PE32+ widens it to
// eight bytes and moves the flag to bit 63. One stride for both decodes every PE32
// import as a 64-bit value straddling two entries.
let wide: bool = file.header.pe32_plus;
let stride: u64 = if wide {
8
} else {
4
};
let mut j: u64 = 0;
while total_thunks < PE_MAX_IMPORT_THUNKS {
let rva: u32 = match checked_add(thunk_rva as u64, j * stride) {
Some(v) => if v > 0xFFFF_FFFF {
break;
} else {
v as u32
},
None => break,
};
let entry_off: Option<u64> = rva_to_offset_cached(file, &cursor.sorted_secs, &mut cursor.rva_slot, rva);
if matches!(entry_off, None) {
break;
}
let off: u64 = entry_off.unwrap_or(0);
let thunk: u64 = if wide {
u64_le(bytes, off).unwrap_or(0)
} else {
u32_le(bytes, off).unwrap_or(0) as u64
};
if thunk == 0 {
break;
}
total_thunks += 1;
let by_ordinal: bool = if wide {
(thunk & 0x8000_0000_0000_0000) != 0
} else {
(thunk & 0x8000_0000) != 0
};
if by_ordinal {
ordinals.push((thunk & 0xFFFF) as u16);
} else {
let hint_rva: u32 = (thunk & 0x7FFF_FFFF) as u32;
if hint_rva != 0 && let Some(name_at) = rva_to_offset_cached(file, &cursor.sorted_secs, &mut cursor.rva_slot, hint_rva) {
if let Some(str_at) = checked_add(name_at, 2) {
if let Some(fn_name) = read_import_name(bytes, str_at, PE_MAX_IMPORT_STRING_BYTES - fn_string_bytes, &mut fn_budget_full) {
fn_string_bytes += fn_name.len() as u64;
functions.push(fn_name);
}
if fn_budget_full {
break;
}
}
}
}
j += 1;
}
}
out.push(PeImport { dll: dll_name, functions, ordinals });
}
out
}

/// Walks only the import descriptors (without decoding thunks or function names) and returns the
/// decoded DLL names in descriptor order together with `complete`. `complete` is `false` when the
/// `PE_MAX_IMPORT_STRING_BYTES` DLL-name budget is exhausted or a non-zero descriptor sits at
/// index `PE_MAX_IMPORT_DESCRIPTORS` within the import directory.
pub(crate) fn scan_imported_dlls(bytes: &[u8], file: &PeFile) -> (Vec<Str>, bool) {
let mut out: Vec<Str> = Vec::new();
let mut cursor: PeImportCursor = match open_import_cursor(file) {
Some(c) => c,
None => return (out, true),
};
loop {
match next_import_descriptor(bytes, file, &mut cursor) {
PeImportStep::Entry { dll_name, thunk_rva: _ } => out.push(dll_name),
PeImportStep::Done => break,
PeImportStep::BudgetFull => return (out, false),
}
}
let has_more_slots: bool = file.import_size == 0 || file.import_size as u64 / 20 > PE_MAX_IMPORT_DESCRIPTORS;
if cursor.index == PE_MAX_IMPORT_DESCRIPTORS && has_more_slots && matches!({ let import_rva = cursor.import_rva; read_import_descriptor(bytes, file, &cursor.sorted_secs, &mut cursor.rva_slot, import_rva, PE_MAX_IMPORT_DESCRIPTORS) }, Some(_)) {
return (out, false);
}
(out, true)
}

/// Every imported DLL name in descriptor order, or `None` when the descriptor cap or the
/// `PE_MAX_IMPORT_STRING_BYTES` DLL-name budget is exhausted. Does not decode thunk tables or
/// function names; call [[parse_imports]] when symbol names are required.
pub fn try_imported_dlls(bytes: &[u8], file: &PeFile) -> Option<Vec<Str>> {
match scan_imported_dlls(bytes, file) {
(dlls, true) => Some(dlls),
(_, false) => None,
}
}

/// Every imported DLL name in descriptor order. Returns the prefix decoded before exhaustion when
/// the descriptor cap or DLL-name budget is exceeded; use [[try_imported_dlls]] to fail closed.
pub fn imported_dlls(bytes: &[u8], file: &PeFile) -> Vec<Str> {
scan_imported_dlls(bytes, file).0
}

/// Every imported DLL the Windows gate refuses (MinGW/MSYS/libgcc/libstdc++ and friends).
/// Calls [[imported_dlls]]; use [[try_imported_dlls]] when budget exhaustion must fail closed.
pub fn forbidden_dll_imports(bytes: &[u8], file: &PeFile) -> Vec<Str> {
let dlls: Vec<Str> = imported_dlls(bytes, file);
let mut out: Vec<Str> = Vec::new();
for dll in dlls.iter() {
if is_forbidden_runtime_dll(dll) {
out.push(rt::owned(&dll));
}
}
out
}

/// The PE optional-header checksum: the sum of every little-endian 16-bit word, the checksum field
/// counted as zero, folded to 16 bits and added to the file length.
#[inline]
pub(crate) fn pe_fold16(s_in: u64) -> u64 {
let mut s: u64 = s_in;
while s > 0xFFFF {
s = (s & 0xFFFF) + (s >> 16u64);
}
s
}

/// Accumulates little-endian 16-bit words over even-aligned `[lo, hi)` in 64-bit chunks
/// (`2^64 == 1 mod 0xFFFF`), tracking wrap carries so no overflow is lost.
pub(crate) fn pe_sum_even_range(bytes: &[u8], lo: u64, hi: u64) -> u64 {
if lo >= hi || hi > bytes.len() as u64 {
return 0;
}
let mut sum: u64 = 0;
let mut carry: u64 = 0;
let mut at: u64 = lo;
if hi.wrapping_sub(at) >= 64 {
let mask = U32x8::splat(0xFFFF);
let zero = U32x8::splat(0);
// Each u32 lane adds at most 0xFFFF per 64-byte step, so 65,536 steps (4 MiB) never wrap.
while hi.wrapping_sub(at) >= 64 {
let chunk_rem: u64 = hi.wrapping_sub(at) & u64::MAX.wrapping_sub(63);
let take: u64 = if chunk_rem > 4_194_304 {
4_194_304
} else {
chunk_rem
};
let chunk = &bytes[at as usize..at.wrapping_add(take) as usize];
let mut a0 = zero;
let mut a1 = zero;
let mut a2 = zero;
let mut a3 = zero;
let mut j: u64 = 0;
while (chunk.len() as u64).wrapping_sub(j) >= 64 {
let v0 = U32x8::load_bytes(chunk, j as usize);
let v1 = U32x8::load_bytes(chunk, j.wrapping_add(32) as usize);
a0 = a0 + (v0 & mask);
a1 = a1 + (v0 >> U32x8::splat(16u32));
a2 = a2 + (v1 & mask);
a3 = a3 + (v1 >> U32x8::splat(16u32));
j = j.wrapping_add(64);
}
at = at.wrapping_add(take);
let t0: [u32; 8] = a0.to_array();
let t1: [u32; 8] = a1.to_array();
let t2: [u32; 8] = a2.to_array();
let t3: [u32; 8] = a3.to_array();
let mut lane: u64 = 0;
while lane < 8 {
let part: u64 = (t0[lane as usize] as u64).wrapping_add(t1[lane as usize] as u64).wrapping_add(t2[lane as usize] as u64).wrapping_add(t3[lane as usize] as u64);
let next: u64 = sum.wrapping_add(part);
if next < sum {
carry = carry.wrapping_add(1);
}
sum = next;
lane = lane.wrapping_add(1);
}
}
}
while hi.wrapping_sub(at) >= 8 {
let w: u64 = load_u64_le(bytes, at);
let next: u64 = sum.wrapping_add(w);
if next < sum {
carry = carry.wrapping_add(1);
}
sum = next;
at = at.wrapping_add(8);
}
sum = pe_fold16(pe_fold16(sum).wrapping_add(pe_fold16(carry)));
if hi.wrapping_sub(at) >= 4 {
sum = sum.wrapping_add(load_u32_le(bytes, at) as u64);
at = at.wrapping_add(4);
}
if hi.wrapping_sub(at) >= 2 {
sum = sum.wrapping_add(bytes[at as usize] as u64 | ((bytes[at.wrapping_add(1) as usize] as u64) << 8u64));
}
pe_fold16(sum)
}

pub fn pe_checksum(bytes: &[u8], checksum_offset: u64) -> u32 {
let mut sum: u64 = 0;
// Clamping the end first keeps an arbitrary u64 offset from overflowing checksum_offset + 4.
let field_end: u64 = if checksum_offset >= bytes.len() as u64 {
0
} else if bytes.len() as u64 - checksum_offset >= 4 {
checksum_offset + 4
} else {
bytes.len() as u64
};
let even_len: u64 = bytes.len() as u64 & (u64::MAX - 1);
if checksum_offset < field_end {
// First even-aligned 16-bit word overlapping [checksum_offset, field_end).
let skip_lo: u64 = checksum_offset & (u64::MAX - 1);
let skip_hi_raw: u64 = if field_end < even_len {
(field_end + 1) & (u64::MAX - 1)
} else {
even_len
};
let skip_hi: u64 = if skip_hi_raw > even_len {
even_len
} else {
skip_hi_raw
};
sum = pe_sum_even_range(bytes, 0, skip_lo);
sum = pe_fold16(sum) + pe_sum_even_range(bytes, skip_hi, even_len);
} else {
sum = pe_sum_even_range(bytes, 0, even_len);
}
if even_len < bytes.len() as u64 && !(checksum_offset <= even_len && even_len < field_end) {
sum += bytes[even_len as usize] as u64;
}
let folded: u32 = pe_fold16(sum) as u32;
checksum_finalize(folded, bytes.len() as u64 as u32)
}

/// Adds the file length to the folded sum as a wrapping 32-bit value.
pub fn checksum_finalize(folded: u32, length: u32) -> u32 {
folded.wrapping_add(length)
}

/// The offset of the optional header's `CheckSum` field in `bytes`.
pub fn checksum_offset(bytes: &[u8]) -> Option<u64> {
let pe_off: u64 = pe_offset(bytes)?;
Some(pe_off + PE_OPTIONAL_OFFSET + PE_CHECKSUM_FIELD)
}

/// Whether the stored checksum equals the recomputed one.
pub fn checksum_matches(bytes: &[u8], file: &PeFile) -> bool {
let off: Option<u64> = checksum_offset(bytes);
match off {
Some(at) => pe_checksum(bytes, at) == file.header.checksum,
None => false,
}
}
