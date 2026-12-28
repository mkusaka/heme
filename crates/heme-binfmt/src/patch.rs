//! `pkg/binfmt/patch.blood`.
use crate::*;

/// `PF_X`: the program header segment is executable.
pub const PF_X: u32 = 1;

/// The fixed 64-byte `Elf64_Ehdr` no patch window may touch.
pub const ELF64_EHDR_LEN: u64 = 64;

/// `SHT_SYMTAB`: the linker's full symbol table.
pub const SHT_SYMTAB: u32 = 2;

/// `SHT_DYNSYM`: the dynamic symbol table.
pub const SHT_DYNSYM: u32 = 11;

/// `STT_FUNC`: the symbol names a function or other executable code.
pub const STT_FUNC: u8 = 2;

/// The 4 KiB page a `CodeDirectory` hashes, in bytes: the same page size the directory stores.
pub const PATCH_PAGE_BYTES: u64 = CS_PAGE_BYTES;

/// Maximum number of substring-only miss offsets cached in `seen_miss` per symbol table.
pub(crate) const ELF64_SUBSTR_MISS_CAP: u64 = 4096;

/// One fail-closed byte patch: `new_bytes` replaces the same-length window at `file_offset`, and
/// when `old_bytes` is non-empty the window must currently hold exactly those bytes (an empty
/// pre-image means "overwrite whatever is there").
#[derive(Clone, Debug)]
pub struct PatchPlan {
pub file_offset: u64,
pub old_bytes: Vec<u8>,
pub new_bytes: Vec<u8>,
}

/// A plan that overwrites its window without a pre-image check.
pub fn patch_plan(file_offset: u64, new_bytes: &[u8]) -> PatchPlan {
PatchPlan { file_offset, old_bytes: Vec::new(), new_bytes: new_bytes.to_vec() }
}

/// A plan that refuses unless its window still holds `old_bytes`.
pub fn patch_plan_checked(file_offset: u64, old_bytes: &[u8], new_bytes: &[u8]) -> PatchPlan {
PatchPlan { file_offset, old_bytes: old_bytes.to_vec(), new_bytes: new_bytes.to_vec() }
}

/// Why a patch is refused. Every variant names the fact that failed, so a caller can log the
/// refusal instead of reading a partially patched image.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PatchError {
/// `new_bytes` is empty, so the patch would write nothing.
EmptyPatch,
/// A pre-image was supplied at a different length than its replacement.
LengthMismatch { old_len: u64, new_len: u64 },
/// The window leaves the image.
OutOfBounds { at: u64, len: u64, image_len: u64 },
/// The image is not a little-endian 64-bit ELF.
NotElf64,
/// The ELF is not `ET_EXEC`/`ET_DYN`, has bad fixed sizes, or has an unreadable `.shstrtab`.
UnsupportedElf,
/// No executable `PT_LOAD` holds the whole window.
OutsideExecutableSegment(u64),
/// A `.text` section exists and does not hold the whole window.
OutsideTextSection(u64),
/// The window would overwrite the program- or section-header table.
OverlapsHeaderTable(u64),
/// The window does not currently hold the plan's pre-image.
PreimageMismatch(u64),
/// The program- or section-header table changed across the patch.
HeaderTableChanged(u64),
/// The image is not a thin 64-bit Mach-O.
NotMachO64,
/// A universal binary; patch one slice, never the container.
FatUnsupported,
/// The Mach-O has no `LC_CODE_SIGNATURE`.
NoCodeSignature,
/// The window overlaps the signature blob.
CrossesCodeSignature(u64),
/// The Mach-O has no executable `__TEXT,__text` section.
NoTextSection,
/// The window leaves `__TEXT,__text`.
OutsideMachText(u64),
/// The signature blob is not one ad-hoc SHA-256 4 KiB `CS_CodeDirectory`.
BadCodeDirectory,
/// A dirtied page has no hash slot inside the signature blob.
CodeSlotOutOfRange(u64),
}
rt::shown_piece!(PatchError);
impl std::fmt::Display for PatchError {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
PatchError::EmptyPatch => f.write_str("PatchError.EmptyPatch"),
PatchError::LengthMismatch { old_len: v0, new_len: v1 } => write!(f, "PatchError.LengthMismatch {{ old_len: {}, new_len: {} }}", v0, v1),
PatchError::OutOfBounds { at: v0, len: v1, image_len: v2 } => write!(f, "PatchError.OutOfBounds {{ at: {}, len: {}, image_len: {} }}", v0, v1, v2),
PatchError::NotElf64 => f.write_str("PatchError.NotElf64"),
PatchError::UnsupportedElf => f.write_str("PatchError.UnsupportedElf"),
PatchError::OutsideExecutableSegment(v0) => write!(f, "PatchError.OutsideExecutableSegment {{ at: {} }}", v0),
PatchError::OutsideTextSection(v0) => write!(f, "PatchError.OutsideTextSection {{ at: {} }}", v0),
PatchError::OverlapsHeaderTable(v0) => write!(f, "PatchError.OverlapsHeaderTable {{ at: {} }}", v0),
PatchError::PreimageMismatch(v0) => write!(f, "PatchError.PreimageMismatch {{ at: {} }}", v0),
PatchError::HeaderTableChanged(v0) => write!(f, "PatchError.HeaderTableChanged {{ at: {} }}", v0),
PatchError::NotMachO64 => f.write_str("PatchError.NotMachO64"),
PatchError::FatUnsupported => f.write_str("PatchError.FatUnsupported"),
PatchError::NoCodeSignature => f.write_str("PatchError.NoCodeSignature"),
PatchError::CrossesCodeSignature(v0) => write!(f, "PatchError.CrossesCodeSignature {{ at: {} }}", v0),
PatchError::NoTextSection => f.write_str("PatchError.NoTextSection"),
PatchError::OutsideMachText(v0) => write!(f, "PatchError.OutsideMachText {{ at: {} }}", v0),
PatchError::BadCodeDirectory => f.write_str("PatchError.BadCodeDirectory"),
PatchError::CodeSlotOutOfRange(v0) => write!(f, "PatchError.CodeSlotOutOfRange {{ page: {} }}", v0),
}
}
}

/// What an ELF64 patch proved and wrote.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ElfPatchReceipt {
/// First file offset the patch wrote.
pub file_offset: u64,
/// Number of bytes the patch wrote.
pub len: u64,
/// Virtual address of the executable `PT_LOAD` holding the window.
pub segment_vaddr: u64,
/// File offset of that segment.
pub segment_offset: u64,
/// File size of that segment.
pub segment_filesz: u64,
/// 4 KiB pages the window touches (informational: ELF carries no page hashes).
pub pages_touched: u64,
}
rt::shown_piece!(ElfPatchReceipt);
impl std::fmt::Display for ElfPatchReceipt {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "ElfPatchReceipt {{ file_offset: {}, len: {}, segment_vaddr: {}, segment_offset: {}, segment_filesz: {}, pages_touched: {} }}", self.file_offset, self.len, self.segment_vaddr, self.segment_offset, self.segment_filesz, self.pages_touched)
}
}

/// What a Mach-O patch proved, wrote and re-hashed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MachPatchReceipt {
/// First file offset the patch wrote.
pub file_offset: u64,
/// Number of code bytes the patch wrote.
pub len: u64,
/// Virtual address of `__TEXT,__text`.
pub section_addr: u64,
/// File offset of `__TEXT,__text`.
pub section_offset: u64,
/// First 4 KiB page the patch dirtied.
pub first_page: u64,
/// Number of `CodeDirectory` page hashes recomputed (1 for a one-page edit).
pub pages_rehashed: u64,
/// File offset of the `CS_CodeDirectory` that was updated.
pub directory_offset: u64,
/// File offset of the first re-hashed slot.
pub first_slot_offset: u64,
/// Bytes in the image after the patch (the signature never changes its length).
pub image_len: u64,
}
rt::shown_piece!(MachPatchReceipt);
impl std::fmt::Display for MachPatchReceipt {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "MachPatchReceipt {{ file_offset: {}, len: {}, section_addr: {}, section_offset: {}, first_page: {}, pages_rehashed: {}, directory_offset: {}, first_slot_offset: {}, image_len: {} }}", self.file_offset, self.len, self.section_addr, self.section_offset, self.first_page, self.pages_rehashed, self.directory_offset, self.first_slot_offset, self.image_len)
}
}

/// A function symbol resolved against the image that names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Elf64SymbolAt {
/// Virtual address the symbol names.
pub vaddr: u64,
/// File offset that address translates to through its `PT_LOAD`.
pub file_offset: u64,
/// Byte size the symbol table entry declares.
pub size: u64,
}
rt::shown_piece!(Elf64SymbolAt);
impl std::fmt::Display for Elf64SymbolAt {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "Elf64SymbolAt {{ vaddr: {}, file_offset: {}, size: {} }}", self.vaddr, self.file_offset, self.size)
}
}

/// The plan's window end, refusing an empty patch, a pre-image/replacement length mismatch and a
/// window that leaves `image_len`.
pub fn patch_window_ok(at: u64, old_len: u64, new_len: u64, image_len: u64) -> Result<u64, PatchError> {
if new_len == 0 {
return Err(PatchError::EmptyPatch);
}
if old_len != 0 && old_len != new_len {
return Err(PatchError::LengthMismatch { old_len, new_len });
}
let end: u64 = match checked_add(at, new_len) {
Some(v) => v,
None => return Err(PatchError::OutOfBounds { at, len: new_len, image_len }),
};
if end > image_len {
return Err(PatchError::OutOfBounds { at, len: new_len, image_len });
}
Ok(end)
}

/// Whether `[a, a + a_len)` shares a byte with `[b, b + b_len)`. An empty range shares nothing,
/// and a range whose end would wrap answers "overlap" so an untrusted offset can never fail open.
pub fn ranges_overlap(a: u64, a_len: u64, b: u64, b_len: u64) -> bool {
if a_len == 0 || b_len == 0 {
return false;
}
let a_end: u64 = match checked_add(a, a_len) {
Some(v) => v,
None => return true,
};
let b_end: u64 = match checked_add(b, b_len) {
Some(v) => v,
None => return true,
};
a < b_end && b < a_end
}

/// `start / 4096`, the page index a file offset falls on.
pub fn page_of(at: u64) -> u64 {
at / PATCH_PAGE_BYTES
}

/// The SHA-256 of `bytes[at .. at + len)`, or all zeros when the range is empty or outside.
pub fn region_digest(bytes: &[u8], at: u64, len: u64) -> [u8; 32] {
let mut out: [u8; 32] = [0u8; 32];
if len == 0 || at > bytes.len() as u64 || len > bytes.len() as u64 - at {
return out;
}
rt::crypto::sha256_into(&bytes[at as usize..(at + len) as usize], &mut out);
out
}

/// Whether `bytes[at .. end)` still holds `old`; an empty `old` accepts anything.
pub fn patch_preimage_ok(bytes: &[u8], at: u64, end: u64, old: &[u8]) -> bool {
if old.is_empty() {
return true;
}
if at > bytes.len() as u64 || end > bytes.len() as u64 || end < at || old.len() as u64 != end - at {
return false;
}
rt::bytes::eq(&bytes[at as usize..end as usize], old)
}

/// Overwrites `image[at .. at + new.len)` with `new`; the caller has already proved the window.
pub fn patch_write(image: &mut Vec<u8>, at: u64, new: &[u8]) {
if at >= image.len() as u64 || new.is_empty() {
return;
}
let avail: u64 = image.len() as u64 - at;
let take: u64 = if (new.len() as u64) < avail {
new.len() as u64
} else {
avail
};
let _ = copy_into(&mut image[at as usize..(at + take) as usize], &new[..take as usize]);
}

/// The first `PT_LOAD` that is executable and holds `[at, end)` inside its file bytes.
pub fn find_executable_segment(file: &Elf64File, at: u64, end: u64, image_len: u64) -> Option<Phdr> {
let mut i: u64 = 0;
while i < file.phdrs.len() as u64 {
let ph: Phdr = file.phdrs[i as usize];
if ph.p_type == PT_LOAD && (ph.p_flags & PF_X) != 0 {
let seg_end: Option<u64> = checked_add(ph.p_offset, ph.p_filesz);
if let Some(stop) = seg_end {
if at >= ph.p_offset && end <= stop && stop <= image_len {
return Some(ph);
}
}
}
i += 1;
}
None
}

/// The `(value, size)` of the first defined symbol called `name` in `.symtab` or `.dynsym`.
/// Function symbols win over any other definition that shares the name, so a data label never
/// shadows the code a caller asked for.
pub fn elf64_symbol_vaddr(bytes: &[u8], file: &Elf64File, name: &str) -> Option<(u64, u64)> {
elf64_symbol_vaddr_matching(bytes, file, name, true)
}

/// Result of scanning one ELF64 string table for a non-empty, NUL-free, U+FFFD-free needle.
///
/// `min_pos` is the image-byte offset where the NUL-delimited segment containing the first
/// occurrence of the needle begins (initialized to `st_off` when absent), so no `pos < min_pos`
/// can match. Callers inspect four mutually exclusive priority states:
/// - `skip_tab`: no symbol in the table can match (the needle is absent, or `exact` is true and
///   its sole occurrence is not NUL- or `st_end`-terminated; `unique` is also true in that case).
/// - `!skip_tab && unique`: the needle occurs once; a symbol matches iff `name_off` lies in the
///   inclusive range `[uniq_lo, uniq_hi]`.
/// - `!skip_tab && use_spans`: `!exact` and the needle occurs more than once; sorted disjoint
///   inclusive `(seg_lo, last_match)` image-byte spans were appended to the caller's `match_spans`.
/// - `!skip_tab && !unique && !use_spans`: `exact` is true and the needle occurs more than once;
///   the caller checks each symbol directly while skipping any `pos < min_pos`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Elf64StrtabIndex {
pub(crate) unique: bool,
pub(crate) uniq_lo: u64,
pub(crate) uniq_hi: u64,
pub(crate) min_pos: u64,
pub(crate) skip_tab: bool,
pub(crate) use_spans: bool,
}

/// Returns the last start index of `nb` (`nb.len > 0`) in `bytes[from..end]` in O(end - from)
/// time using KMP, lazily initializing the prefix table `lps` once per caller scan.
/// Returns `from` when `nb` does not appear (callers pass an already-matched start `from`).
pub(crate) fn kmp_last_match(bytes: &[u8], from: u64, end: u64, nb: &[u8], lps: &mut Vec<u64>) -> u64 {
let m: u64 = nb.len() as u64;
if m == 0 || end <= from || end - from < m {
return from;
}
if lps.is_empty() {
*lps = vec![0; m as usize];
let mut len: u64 = 0;
let mut i: u64 = 1;
while i < m {
while len > 0 && nb[i as usize] != nb[len as usize] {
len = lps[(len - 1) as usize];
}
if nb[i as usize] == nb[len as usize] {
len += 1;
}
lps[i as usize] = len;
i += 1;
}
}
let mut last: u64 = from;
let mut j: u64 = 0;
let mut i: u64 = from;
while i < end {
let b: u8 = bytes[i as usize];
while j > 0 && b != nb[j as usize] {
j = lps[(j - 1) as usize];
}
if b == nb[j as usize] {
j += 1;
}
if j == m {
last = i + 1 - m;
j = lps[(j - 1) as usize];
}
i += 1;
}
last
}

/// Scans `bytes[st_off..st_end]` once for `nb` (`nb.len > 0`, NUL-free, U+FFFD-free) and appends
/// sorted disjoint inclusive `(seg_lo, last_match)` image-byte spans to `match_spans` when `exact`
/// is false and `nb` occurs more than once.
/// Precondition: `st_off <= st_end <= bytes.len`.
pub(crate) fn prescan_elf64_strtab(bytes: &[u8], st_off: u64, st_end: u64, nb: &[u8], exact: bool, match_spans: &mut Vec<(u64, u64)>) -> Elf64StrtabIndex {
let mut unique: bool = false;
let mut uniq_lo: u64 = 0;
let mut uniq_hi: u64 = 0;
let mut min_pos: u64 = st_off;
let mut skip_tab: bool = false;
let mut use_spans: bool = false;
let h0: u64 = rt::bytes::find(bytes, st_off, st_end, nb);
if h0 >= st_end {
skip_tab = true;
} else {
let mut lo: u64 = h0;
while lo > st_off && bytes[(lo - 1) as usize] != 0 {
lo -= 1;
}
min_pos = lo;
let h1: u64 = rt::bytes::find(bytes, h0 + 1, st_end, nb);
if h1 >= st_end {
unique = true;
uniq_lo = if exact {
h0 - st_off
} else {
lo - st_off
};
uniq_hi = h0 - st_off;
if exact && (h0 + nb.len() as u64) < st_end && bytes[(h0 + nb.len() as u64) as usize] != 0 {
skip_tab = true;
}
} else if !exact {
use_spans = true;
let mut lps: Vec<u64> = Vec::new();
let mut cur: u64 = h0;
let mut cur_lo: u64 = lo;
loop {
let end: u64 = rt::bytes::find_byte(bytes, cur + nb.len() as u64, st_end, 0);
let last: u64 = if !lps.is_empty() {
kmp_last_match(bytes, cur, end, nb, &mut lps)
} else {
let mut l: u64 = cur;
loop {
let nxt: u64 = rt::bytes::find(bytes, l + 1, end, nb);
if nxt >= end {
break;
}
let overlap: bool = nxt - l < nb.len() as u64;
l = nxt;
if overlap {
l = kmp_last_match(bytes, nxt, end, nb, &mut lps);
break;
}
}
l
};
match_spans.push((cur_lo, last));
if end >= st_end {
break;
}
let next_h: u64 = rt::bytes::find(bytes, end + 1, st_end, nb);
if next_h >= st_end {
break;
}
let mut nlo: u64 = next_h;
while nlo > end + 1 && bytes[(nlo - 1) as usize] != 0 {
nlo -= 1;
}
cur = next_h;
cur_lo = nlo;
}
}
}
Elf64StrtabIndex { unique, uniq_lo, uniq_hi, min_pos, skip_tab, use_spans }
}

/// Whether `pos` lies inside any sorted, disjoint inclusive `(lo, hi)` span.
#[inline]
pub(crate) fn in_elf64_match_spans(spans: &[(u64, u64)], pos: u64) -> bool {
let mut slo: u64 = 0;
let mut shi: u64 = spans.len() as u64;
while slo < shi {
let mid: u64 = slo + ((shi - slo) >> 1u64);
if spans[mid as usize].0 <= pos {
slo = mid + 1;
} else {
shi = mid;
}
}
slo > 0 && pos <= spans[(slo - 1) as usize].1
}

/// First index in sorted `vals` with `vals[i] > key`, or `vals.len` if none.
#[inline]
pub(crate) fn elf64_upper_bound_u64(vals: &[u64], key: u64) -> u64 {
let mut lo: u64 = 0;
let mut hi: u64 = vals.len() as u64;
while lo < hi {
let mid: u64 = lo + ((hi - lo) >> 1u64);
if vals[mid as usize] <= key {
lo = mid + 1;
} else {
hi = mid;
}
}
lo
}

/// Inserts half-open window `[lo, hi)` at `idx` (`idx <= mw_lo.len()`) into the parallel sorted
/// disjoint miss-window lists.
/// Precondition: `mw_lo.len() == mw_hi.len()`.
pub(crate) fn insert_elf64_miss_window(mw_lo: &mut Vec<u64>, mw_hi: &mut Vec<u64>, idx: u64, lo: u64, hi: u64) {
let n: u64 = mw_lo.len() as u64;
mw_lo.push(lo);
mw_hi.push(hi);
let mut j: u64 = n;
while j > idx {
let prev_lo: u64 = mw_lo[(j - 1) as usize];
let prev_hi: u64 = mw_hi[(j - 1) as usize];
mw_lo[j as usize] = prev_lo;
mw_hi[j as usize] = prev_hi;
j -= 1;
}
mw_lo[idx as usize] = lo;
mw_hi[idx as usize] = hi;
}

/// The `(value, size)` of the first defined symbol whose name answers `matches`, where `exact`
/// selects a whole-name comparison and otherwise a substring one (the mangled
/// `blood$pkg.name$hash` spelling a linked image carries).
pub fn elf64_symbol_vaddr_matching(bytes: &[u8], file: &Elf64File, needle: &str, exact: bool) -> Option<(u64, u64)> {
let nb = needle.as_bytes();
if rt::bytes::find_byte(nb, 0, nb.len() as u64, 0) < nb.len() as u64 {
return None;
}
let has_fffd: bool = rt::bytes::find(nb, 0, nb.len() as u64, "\u{FFFD}".as_bytes()) < nb.len() as u64;
let mut fallback: Option<(u64, u64)> = None;
let mut i: u64 = 0;
while i < file.shdrs.len() as u64 {
let sh: Shdr = file.shdrs[i as usize];
if (sh.sh_type == SHT_SYMTAB || sh.sh_type == SHT_DYNSYM) && (sh.sh_link as u64) < file.shdrs.len() as u64 {
let strtab: Shdr = file.shdrs[sh.sh_link as u64 as usize];
let entsize: u64 = if sh.sh_entsize >= 24 {
sh.sh_entsize
} else {
24
};
if let Some(syms) = span(bytes, sh.sh_offset, sh.sh_size) {
let count: u64 = syms.len() as u64 / entsize;
let st_off: u64 = strtab.sh_offset;
let st_sz: u64 = strtab.sh_size;
let st_in: bool = st_off <= bytes.len() as u64;
let st_len: u64 = if st_in {
let av: u64 = bytes.len() as u64 - st_off;
if st_sz < av {
st_sz
} else {
av
}
} else {
0
};
let st_end: u64 = if st_in {
st_off + st_len
} else {
0
};
// Pre-scan strtab when needle is non-empty, NUL-free, and U+FFFD-free.
let mut unique: bool = false;
let mut uniq_lo: u64 = 0;
let mut uniq_hi: u64 = 0;
let mut min_pos: u64 = st_off;
let mut skip_tab: bool = false;
let mut use_spans: bool = false;
let mut match_spans: Vec<(u64, u64)> = Vec::new();
let mut seen_miss: Set<u64> = rt::Set::<u64>::new();
// Single hot verified NUL-free, needle-free half-open suffix `[miss_lo, miss_hi)`
// ending at a NUL byte or `st_end` (empty when `miss_lo == miss_hi`), backed by a
// lazily populated, strictly bounded sorted disjoint list of long miss windows
// (always containing `[miss_lo, miss_hi)` when non-empty).
let mut scanned: u64 = 0;
let mut miss_lo: u64 = 0;
let mut miss_hi: u64 = 0;
let mut mw_lo: Vec<u64> = Vec::new();
let mut mw_hi: Vec<u64> = Vec::new();
let min_seg: u64 = if (st_len >> 8u64) > 64 {
st_len >> 8u64
} else {
64
};
let mw_cap: u64 = if count < 256 {
count
} else {
256
};
if !has_fffd && !nb.is_empty() {
if st_len < nb.len() as u64 {
skip_tab = true;
} else if count >= 64 && st_len <= count.wrapping_mul(128) {
let idx: Elf64StrtabIndex = prescan_elf64_strtab(bytes, st_off, st_end, nb, exact, &mut match_spans);
unique = idx.unique;
uniq_lo = idx.uniq_lo;
uniq_hi = idx.uniq_hi;
min_pos = idx.min_pos;
skip_tab = idx.skip_tab;
use_spans = idx.use_spans;
}
} else if has_fffd && count >= 64 && st_in && rt::bytes::is_ascii(&bytes[st_off as usize..st_end as usize]) {
skip_tab = true;
}
if !skip_tab {
let mut k: u64 = 0;
let mut at: u64 = 0;
while k < count {
let shndx: u16 = load_u16_le(syms, at + 6);
let info: u8 = syms[(at + 4) as usize];
if shndx != 0 && ((info & 0xF) == STT_FUNC || matches!(fallback, None)) {
let value: u64 = load_u64_le(syms, at + 8);
let name_off: u64 = load_u32_le(syms, at) as u64;
if value != 0 && name_off < st_sz {
let hit: bool = if st_in && name_off < st_len {
let pos: u64 = st_off + name_off;
if !has_fffd {
if unique {
name_off >= uniq_lo && name_off <= uniq_hi
} else if nb.is_empty() {
!exact || bytes[pos as usize] == 0
} else if pos < min_pos {
false
} else if exact {
let rem: u64 = st_end - pos;
if nb.len() as u64 > rem || ((nb.len() as u64) < rem && bytes[(pos + nb.len() as u64) as usize] != 0) || bytes[pos as usize] != nb[0] || bytes[(pos + nb.len() as u64 - 1) as usize] != nb[nb.len() - 1] || (count >= 64 && seen_miss.contains(&name_off)) {
false
} else if rt::bytes::eq(&bytes[pos as usize..(pos + nb.len() as u64) as usize], nb) {
true
} else {
if count >= 64 {
let _ = seen_miss.insert(name_off);
}
false
}
} else if use_spans {
in_elf64_match_spans(&match_spans, pos)
} else if pos >= miss_lo && pos < miss_hi {
false
} else if !seen_miss.is_empty() && seen_miss.contains(&name_off) {
false
} else {
let mw_len: u64 = mw_lo.len() as u64;
let mut cached: bool = false;
let mut next_idx: u64 = 0;
let mut has_next: bool = false;
let mut next_lo: u64 = st_end;
let mut next_hi: u64 = st_end;
if mw_len > 0 {
next_idx = elf64_upper_bound_u64(&mw_lo, pos);
if next_idx > 0 && pos < mw_hi[(next_idx - 1) as usize] {
miss_lo = mw_lo[(next_idx - 1) as usize];
miss_hi = mw_hi[(next_idx - 1) as usize];
cached = true;
} else if next_idx < mw_len {
has_next = true;
next_lo = mw_lo[next_idx as usize];
next_hi = mw_hi[next_idx as usize];
}
} else if miss_lo < miss_hi && pos < miss_lo {
has_next = true;
next_lo = miss_lo;
next_hi = miss_hi;
}
if cached {
false
} else {
if scanned >= st_len {
match_spans.clear();
let idx: Elf64StrtabIndex = prescan_elf64_strtab(bytes, st_off, st_end, nb, false, &mut match_spans);
unique = idx.unique;
uniq_lo = idx.uniq_lo;
uniq_hi = idx.uniq_hi;
min_pos = idx.min_pos;
skip_tab = idx.skip_tab;
use_spans = idx.use_spans;
if skip_tab || pos < min_pos {
false
} else if unique {
name_off >= uniq_lo && name_off <= uniq_hi
} else {
in_elf64_match_spans(&match_spans, pos)
}
} else {
let raw_end: u64 = rt::bytes::find_byte(bytes, pos, next_lo, 0);
let hit_next: bool = has_next && raw_end == next_lo;
let end: u64 = if hit_next {
next_hi
} else {
raw_end
};
let find_end: u64 = if hit_next {
let tail: u64 = nb.len() as u64 - 1;
if next_hi - next_lo > tail {
next_lo + tail
} else {
next_hi
}
} else {
end
};
scanned = scanned.saturating_add(raw_end - pos);
let ok: bool = if find_end - pos >= nb.len() as u64 {
scanned = scanned.saturating_add(find_end - pos);
rt::bytes::find(bytes, pos, find_end, nb) < find_end
} else {
false
};
if !ok {
if pos <= st_off && end >= st_end {
skip_tab = true;
} else if hit_next {
if mw_len > 0 {
mw_lo[next_idx as usize] = pos;
}
miss_lo = pos;
miss_hi = end;
} else if end > pos {
let cur_len: u64 = end - pos;
if mw_len > 0 {
if cur_len >= min_seg && mw_len < mw_cap {
insert_elf64_miss_window(&mut mw_lo, &mut mw_hi, next_idx, pos, end);
miss_lo = pos;
miss_hi = end;
} else if cur_len >= 64 && seen_miss.len() < ELF64_SUBSTR_MISS_CAP {
let _ = seen_miss.insert(name_off);
}
} else {
let hot_len: u64 = miss_hi - miss_lo;
if hot_len == 0 {
miss_lo = pos;
miss_hi = end;
} else if cur_len >= min_seg && hot_len >= min_seg && mw_cap >= 2 {
if pos < miss_lo {
mw_lo.push(pos);
mw_hi.push(end);
mw_lo.push(miss_lo);
mw_hi.push(miss_hi);
} else {
mw_lo.push(miss_lo);
mw_hi.push(miss_hi);
mw_lo.push(pos);
mw_hi.push(end);
}
miss_lo = pos;
miss_hi = end;
} else if cur_len > hot_len {
miss_lo = pos;
miss_hi = end;
} else if cur_len >= 64 && seen_miss.len() < ELF64_SUBSTR_MISS_CAP {
let _ = seen_miss.insert(name_off);
}
}
}
}
ok
}
}
}
} else if count >= 64 && seen_miss.contains(&name_off) {
false
} else {
let end: u64 = rt::bytes::find_byte(bytes, pos, st_end, 0);
let found: Str = rt::text::from_utf8_lossy(&bytes[pos as usize..end as usize]);
let ok: bool = if exact {
found == *needle
} else {
found.contains(needle)
};
if !ok && count >= 64 {
let _ = seen_miss.insert(name_off);
}
ok
}
} else if st_in && name_off == st_len {
nb.is_empty()
} else {
false
};
if skip_tab {
break;
}
if hit {
let entry: (u64, u64) = (value, load_u64_le(syms, at + 16));
if (info & 0xF) == STT_FUNC {
return Some(entry);
}
fallback = Some(entry);
}
}
}
k += 1;
at += entsize;
}
}
}
}
i += 1;
}
fallback
}

/// The file coordinates of the defined symbol `name`, or `None` when no symbol table names it or
/// its virtual address falls outside every `PT_LOAD`.
pub fn elf64_find_symbol(bytes: &[u8], file: &Elf64File, name: &str) -> Option<Elf64SymbolAt> {
let found: (u64, u64) = match elf64_symbol_vaddr(bytes, file, name) {
Some(v) => v,
None => return None,
};
let value: u64 = found.0;
let size: u64 = found.1;
match vaddr_to_offset(file, value) {
Some(off) => Some(Elf64SymbolAt { vaddr: value, file_offset: off, size }),
None => None,
}
}

/// The file coordinates of the first defined function whose name contains `needle`, for the
/// mangled `blood$pkg.name$hash` symbols the toolchain's own symbol table uses.
pub fn elf64_find_mangled_symbol(bytes: &[u8], file: &Elf64File, needle: &str) -> Option<Elf64SymbolAt> {
let found: (u64, u64) = match elf64_symbol_vaddr_matching(bytes, file, needle, false) {
Some(v) => v,
None => return None,
};
let value: u64 = found.0;
let size: u64 = found.1;
match vaddr_to_offset(file, value) {
Some(off) => Some(Elf64SymbolAt { vaddr: value, file_offset: off, size }),
None => None,
}
}

/// Patches one window of an ELF64 image in place. The window must sit inside an executable
/// `PT_LOAD` (and inside `.text` when a section table names one), must not touch the 64-byte image
/// header or either header table, and must match the plan's pre-image when one is given.
/// Afterwards both header tables are compared against their pre-patch digests and the whole file is
/// re-parsed, so a patch that moved a structural byte is a refusal rather than a broken binary.
pub fn patch_elf64_image(image: &mut Vec<u8>, plan: &PatchPlan) -> Result<ElfPatchReceipt, PatchError> {
let image_len: u64 = image.len() as u64;
let at: u64 = plan.file_offset;
let old = &plan.old_bytes[..];
let new = &plan.new_bytes[..];
let end: u64 = patch_window_ok(at, old.len() as u64, new.len() as u64, image_len)?;
let file: Elf64File = match parse_elf64(image) {
Some(f) => f,
None => return Err(PatchError::NotElf64),
};
if !(file.ehdr.e_type == ET_EXEC || file.ehdr.e_type == ET_DYN) {
return Err(PatchError::UnsupportedElf);
}
if file.ehdr.e_ehsize != 64 || file.ehdr.e_phentsize != 56 {
return Err(PatchError::UnsupportedElf);
}
// A section-table entry size the reader does not decode would leave `shdrs` empty and skip the
// `.text` proof, so a table that exists must use the fixed 64-byte `Elf64_Shdr`.
if (file.ehdr.e_shoff != 0 || file.ehdr.e_shnum != 0) && file.ehdr.e_shentsize != 64 {
return Err(PatchError::UnsupportedElf);
}
// The image header is not a section, and no plan has business inside its 64 bytes.
if ranges_overlap(at, new.len() as u64, 0, ELF64_EHDR_LEN) {
return Err(PatchError::OverlapsHeaderTable(0));
}
let ph_at: u64 = file.ehdr.e_phoff;
// The parsed table's own length, not `e_phnum`: `SHN_XINDEX` puts the real count elsewhere.
let ph_len: u64 = file.phdrs.len() as u64 * file.ehdr.e_phentsize as u64;
let sh_at: u64 = file.ehdr.e_shoff;
let sh_len: u64 = file.ehdr.e_shnum * file.ehdr.e_shentsize as u64;
if ranges_overlap(at, new.len() as u64, ph_at, ph_len) {
return Err(PatchError::OverlapsHeaderTable(ph_at));
}
if ranges_overlap(at, new.len() as u64, sh_at, sh_len) {
return Err(PatchError::OverlapsHeaderTable(sh_at));
}
let segment: Phdr = match find_executable_segment(&file, at, end, image_len) {
Some(ph) => ph,
None => return Err(PatchError::OutsideExecutableSegment(at)),
};
let text: Option<u64> = find_section(image, &file, ".text");
if let Some(index) = text {
let sh: Shdr = file.shdrs[index as usize];
let sec_end: u64 = match checked_add(sh.sh_offset, sh.sh_size) {
Some(v) => v,
None => return Err(PatchError::OutsideTextSection(at)),
};
if at < sh.sh_offset || end > sec_end {
return Err(PatchError::OutsideTextSection(at));
}
} else if !file.shdrs.is_empty() && file.ehdr.e_shstrndx != 0 {
// An unreadable or unterminated `.shstrtab` must not hide `.text` and skip its proof.
let shstr = match section_bytes(image, &file, file.ehdr.e_shstrndx) {
Some(raw) => raw,
None => return Err(PatchError::UnsupportedElf),
};
if shstr.is_empty() || shstr[shstr.len() - 1] != 0 {
return Err(PatchError::UnsupportedElf);
}
let mut i: u64 = 0;
while i < file.shdrs.len() as u64 {
if file.shdrs[i as usize].sh_name as u64 >= shstr.len() as u64 {
return Err(PatchError::UnsupportedElf);
}
i += 1;
}
}
if !patch_preimage_ok(image, at, end, old) {
return Err(PatchError::PreimageMismatch(at));
}
let ph_before: [u8; 32] = region_digest(image, ph_at, ph_len);
let sh_before: [u8; 32] = region_digest(image, sh_at, sh_len);
patch_write(image, at, new);
if matches!(parse_elf64(image), None) {
return Err(PatchError::HeaderTableChanged(at));
}
if !rt::bytes::eq(&region_digest(image, ph_at, ph_len), &ph_before) {
return Err(PatchError::HeaderTableChanged(ph_at));
}
if !rt::bytes::eq(&region_digest(image, sh_at, sh_len), &sh_before) {
return Err(PatchError::HeaderTableChanged(sh_at));
}
Ok(ElfPatchReceipt { file_offset: at, len: new.len() as u64, segment_vaddr: segment.p_vaddr, segment_offset: segment.p_offset, segment_filesz: segment.p_filesz, pages_touched: page_of(end - 1) - page_of(at) + 1 })
}

/// A thin Mach-O 64 image, refusing a universal container explicitly.
pub fn thin_macho(bytes: &[u8]) -> Result<Mach64File, PatchError> {
match mach_magic(bytes) {
MachMagic::Universal => Err(PatchError::FatUnsupported),
MachMagic::Other => Err(PatchError::NotMachO64),
MachMagic::Thin64 => match parse_macho64(bytes) {
Some(f) => Ok(f),
None => Err(PatchError::NotMachO64),
},
}
}

/// Whether the `[at, end)` window leaves `__TEXT,__text`, never touches `LC_CODE_SIGNATURE`, and
/// never touches the load commands, answering the section it proved.
pub fn macho_text_window(file: &Mach64File, at: u64, end: u64, parts: SignatureParts) -> Result<Section64, PatchError> {
let sec: Section64 = match section_by_name(file, "__TEXT", "__text") {
Some(s) => s,
None => return Err(PatchError::NoTextSection),
};
if !sec.executable() {
return Err(PatchError::NoTextSection);
}
let sec_off: u64 = sec.offset as u64;
let sec_end: u64 = match checked_add(sec_off, sec.size) {
Some(v) => v,
None => return Err(PatchError::NoTextSection),
};
if at < sec_off || end > sec_end || end < at {
return Err(PatchError::OutsideMachText(at));
}
if ranges_overlap(at, end - at, parts.dataoff, parts.datasize) {
return Err(PatchError::CrossesCodeSignature(parts.dataoff));
}
let cmds_end: u64 = match checked_add(32, file.header.sizeofcmds as u64) {
Some(v) => v,
None => return Err(PatchError::NotMachO64),
};
if ranges_overlap(at, end - at, 0, cmds_end) {
return Err(PatchError::OverlapsHeaderTable(at));
}
Ok(sec)
}

/// Patches one window of a signed Mach-O 64 image in place and re-hashes exactly the 4 KiB pages
/// the window dirtied in its existing `CS_CodeDirectory`. The window must sit strictly inside
/// `__TEXT,__text`, must match the plan's pre-image when one is given, and is refused when the
/// signature is missing or is not one ad-hoc SHA-256 4 KiB directory. Load commands are compared
/// against their pre-patch digest afterwards, so a patch can never move the image's structure.
pub fn patch_macho64_image(image: &mut Vec<u8>, plan: &PatchPlan) -> Result<MachPatchReceipt, PatchError> {
let image_len: u64 = image.len() as u64;
let at: u64 = plan.file_offset;
let old = &plan.old_bytes[..];
let new = &plan.new_bytes[..];
let end: u64 = patch_window_ok(at, old.len() as u64, new.len() as u64, image_len)?;
let file: Mach64File = thin_macho(image)?;
let parts: SignatureParts = match signature_parts(&file) {
Some(p) => p,
None => return Err(PatchError::NoCodeSignature),
};
let sig_end: u64 = match checked_add(parts.dataoff, parts.datasize) {
Some(v) => v,
None => return Err(PatchError::NoCodeSignature),
};
if sig_end > image_len {
return Err(PatchError::NoCodeSignature);
}
let sec: Section64 = macho_text_window(&file, at, end, parts)?;
let dir: CodeDirectoryRef = match read_code_directory(image, parts) { Ok(v) => v, Err(_) => (return Err(PatchError::BadCodeDirectory)) };
let first_page: u64 = page_of(at);
let last_page: u64 = page_of(end - 1);
if end > dir.code_limit {
return Err(PatchError::CodeSlotOutOfRange(last_page));
}
let first_slot: u64 = dir.file_off + dir.hash_offset + first_page * CS_HASH_SIZE as u64;
let last_slot_end: u64 = dir.file_off + dir.hash_offset + (last_page + 1) * CS_HASH_SIZE as u64;
if last_slot_end > sig_end {
return Err(PatchError::CodeSlotOutOfRange(last_page));
}
if !patch_preimage_ok(image, at, end, old) {
return Err(PatchError::PreimageMismatch(at));
}
let cmds_before: [u8; 32] = region_digest(image, 0, 32 + file.header.sizeofcmds as u64);
patch_write(image, at, new);
let mut page: u64 = first_page;
while page <= last_page {
let start: u64 = page * PATCH_PAGE_BYTES;
let stop: u64 = if start + PATCH_PAGE_BYTES > dir.code_limit {
dir.code_limit
} else {
start + PATCH_PAGE_BYTES
};
let mut digest: [u8; 32] = [0u8; 32];
rt::crypto::sha256_into(&image[start as usize..stop as usize], &mut digest);
let slot: u64 = dir.file_off + dir.hash_offset + page * CS_HASH_SIZE as u64;
patch_write(image, slot, &digest);
page += 1;
}
if !rt::bytes::eq(&region_digest(image, 0, 32 + file.header.sizeofcmds as u64), &cmds_before) {
return Err(PatchError::HeaderTableChanged(0));
}
Ok(MachPatchReceipt { file_offset: at, len: new.len() as u64, section_addr: sec.addr, section_offset: sec.offset as u64, first_page, pages_rehashed: last_page - first_page + 1, directory_offset: dir.file_off, first_slot_offset: first_slot, image_len })
}

/// The `LC_CODE_SIGNATURE` bytes of a thin Mach-O, or `None` when it is unsigned or truncated.
pub fn code_signature_bytes(bytes: &[u8]) -> Option<&[u8]> {
let file: Mach64File = match thin_macho(bytes) {
Ok(f) => f,
Err(_) => return None,
};
let parts: SignatureParts = signature_parts(&file)?;
span(bytes, parts.dataoff, parts.datasize)
}
