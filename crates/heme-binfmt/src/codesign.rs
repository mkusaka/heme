//! `pkg/binfmt/codesign.blood`.
use crate::*;

/// `CSMAGIC_EMBEDDED_SIGNATURE`.
pub const CS_SUPERBLOB_MAGIC: u32 = 0xFADE_0CC0;

/// `CSMAGIC_CODEDIRECTORY`.
pub const CS_CODEDIRECTORY_MAGIC: u32 = 0xFADE_0C02;

/// `CS_ADHOC`.
pub const CS_ADHOC: u32 = 0x0002;

/// `CS_LINKER_SIGNED`: marks a linker-produced ad-hoc signature so Apple `strip` re-signs it.
pub const CS_LINKER_SIGNED: u32 = 0x0002_0000;

/// `CS_HASHTYPE_SHA256`.
pub const CS_HASHTYPE_SHA256: u8 = 2;

/// The CodeDirectory version this writer emits.
pub const CS_CODEDIRECTORY_VERSION: u32 = 0x0002_0400;

/// `CS_SUPPORTSRUNTIME` CodeDirectory version (adds `runtime` and `preEncryptOffset`).
pub const CS_CD_VERSION_RUNTIME: u32 = 0x0002_0500;

/// `CSSLOT_CODEDIRECTORY`.
pub const CS_SLOT_CODEDIRECTORY: u32 = 0;

/// `CS_EXECSEG_MAIN_BINARY`.
pub const CS_EXECSEG_MAIN_BINARY: u64 = 0x1;

/// The page size exponent Apple uses (2^12 = 4 KiB).
pub const CS_PAGE_SHIFT: u8 = 12;

/// The 16 KiB page size exponent (`2^14`) Apple uses on larger-page images.
pub const CS_PAGE_SHIFT_16K: u8 = 14;

/// The page size in bytes; every page hash covers exactly this many bytes (the last page may be
/// shorter). Derived from the exponent the directory stores, so the two cannot disagree.
pub const CS_PAGE_BYTES: u64 = 1u64 << CS_PAGE_SHIFT;

/// The SHA-256 digest width in bytes.
pub const CS_HASH_SIZE: u8 = 32;

/// The fixed CodeDirectory v0x20400 header length.
pub const CS_CD_HEADER_LEN: u64 = 88;

/// The fixed CodeDirectory v0x20500 header length (`runtime` + `preEncryptOffset`).
pub const CS_CD_HEADER_LEN_RUNTIME: u64 = 96;

/// The SuperBlob header (12 bytes) plus one index entry (8 bytes).
pub const CS_SUPERBLOB_HEADER_LEN: u64 = 20;

/// Required file-offset alignment of an embedded `LC_CODE_SIGNATURE` blob in bytes.
pub const CS_SIGNATURE_ALIGN: u64 = 16;

/// Alignment used when rounding `__LINKEDIT.vmsize` up for an embedded signature (16 KiB).
pub const CS_LINKEDIT_VM_ALIGN: u64 = 0x4000;

// The one layout table for the `CS_SuperBlob` index and the v0x20400 `CS_CodeDirectory`.
// The encoder reserves the header and patches fields at these offsets; the decoder reads the same
// offsets. Neither may spell a field position by hand.
pub const CS_SB_MAGIC_OFF: u64 = 0;

pub const CS_SB_LENGTH_OFF: u64 = 4;

pub const CS_SB_COUNT_OFF: u64 = 8;

pub const CS_SB_INDEX_TYPE_OFF: u64 = 12;

pub const CS_SB_INDEX_OFFSET_OFF: u64 = 16;

pub const CS_CD_MAGIC_OFF: u64 = 0;

pub const CS_CD_LENGTH_OFF: u64 = 4;

pub const CS_CD_VERSION_OFF: u64 = 8;

pub const CS_CD_FLAGS_OFF: u64 = 12;

pub const CS_CD_HASH_OFFSET_OFF: u64 = 16;

pub const CS_CD_IDENT_OFFSET_OFF: u64 = 20;

pub const CS_CD_N_SPECIAL_SLOTS_OFF: u64 = 24;

pub const CS_CD_N_CODE_SLOTS_OFF: u64 = 28;

pub const CS_CD_CODE_LIMIT_OFF: u64 = 32;

pub const CS_CD_HASH_SIZE_OFF: u64 = 36;

pub const CS_CD_HASH_TYPE_OFF: u64 = 37;

pub const CS_CD_PLATFORM_OFF: u64 = 38;

pub const CS_CD_PAGE_SIZE_OFF: u64 = 39;

pub const CS_CD_SPARE2_OFF: u64 = 40;

pub const CS_CD_SCATTER_OFFSET_OFF: u64 = 44;

pub const CS_CD_TEAM_OFFSET_OFF: u64 = 48;

pub const CS_CD_SPARE3_OFF: u64 = 52;

pub const CS_CD_CODE_LIMIT64_OFF: u64 = 56;

pub const CS_CD_EXEC_SEG_BASE_OFF: u64 = 64;

pub const CS_CD_EXEC_SEG_LIMIT_OFF: u64 = 72;

pub const CS_CD_EXEC_SEG_FLAGS_OFF: u64 = 80;

pub const CS_CD_PRE_ENCRYPT_OFFSET_OFF: u64 = 92;

/// Why a Mach-O image cannot be signed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CodeSignError {
/// No `MH_MAGIC_64` at offset 0.
NotMachO,
/// A universal binary; sign each slice, not the container.
FatUnsupported,
/// The image has no `LC_CODE_SIGNATURE` command to replace.
NoCodeSignature,
/// The image has no `__LINKEDIT` segment.
NoLinkedit,
/// The signature command's range is outside the image, it is not the last region, or the
/// signing identifier cannot be encoded (for example, it contains an embedded NUL byte).
BadSignature,
/// The image is too short to hold its own header.
TooShort,
}
rt::shown_piece!(CodeSignError);
impl std::fmt::Display for CodeSignError {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
CodeSignError::NotMachO => f.write_str("CodeSignError.NotMachO"),
CodeSignError::FatUnsupported => f.write_str("CodeSignError.FatUnsupported"),
CodeSignError::NoCodeSignature => f.write_str("CodeSignError.NoCodeSignature"),
CodeSignError::NoLinkedit => f.write_str("CodeSignError.NoLinkedit"),
CodeSignError::BadSignature => f.write_str("CodeSignError.BadSignature"),
CodeSignError::TooShort => f.write_str("CodeSignError.TooShort"),
}
}
}

/// Why a signature does not verify.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VerifyError {
/// No `MH_MAGIC_64` at offset 0.
NotMachO,
/// A universal binary; verify a slice.
FatUnsupported,
/// The image has no `LC_CODE_SIGNATURE` command.
NoSignature,
/// The SuperBlob magic, length or index is wrong.
BadBlob,
/// The CodeDirectory's own magic, length or hash offset is wrong.
BadDirectory,
/// A CodeDirectory version this verifier does not implement.
UnsupportedVersion(u32),
/// The directory is not ad-hoc.
NotAdhoc,
/// The directory does not use SHA-256 or a supported page size (4 KiB or 16 KiB).
BadHashType,
/// The directory covers a different region than the signature command names, or the signature
/// placement/alignment in `__LINKEDIT` is invalid.
BadCodeLimit,
/// Page `page` does not hash to its stored digest.
BadHash(u64),
/// The image or one of its structures is truncated.
Truncated,
}
rt::shown_piece!(VerifyError);
impl std::fmt::Display for VerifyError {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
VerifyError::NotMachO => f.write_str("VerifyError.NotMachO"),
VerifyError::FatUnsupported => f.write_str("VerifyError.FatUnsupported"),
VerifyError::NoSignature => f.write_str("VerifyError.NoSignature"),
VerifyError::BadBlob => f.write_str("VerifyError.BadBlob"),
VerifyError::BadDirectory => f.write_str("VerifyError.BadDirectory"),
VerifyError::UnsupportedVersion(v0) => write!(f, "VerifyError.UnsupportedVersion {{ version: {} }}", v0),
VerifyError::NotAdhoc => f.write_str("VerifyError.NotAdhoc"),
VerifyError::BadHashType => f.write_str("VerifyError.BadHashType"),
VerifyError::BadCodeLimit => f.write_str("VerifyError.BadCodeLimit"),
VerifyError::BadHash(v0) => write!(f, "VerifyError.BadHash {{ page: {} }}", v0),
VerifyError::Truncated => f.write_str("VerifyError.Truncated"),
}
}
}

/// A written signature's coordinates.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CodeSignature {
pub dataoff: u64,
pub datasize: u64,
pub pages: u64,
pub identifier: Str,
}
rt::shown_piece!(CodeSignature);
impl std::fmt::Display for CodeSignature {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "CodeSignature {{ dataoff: {}, datasize: {}, pages: {}, identifier: {} }}", self.dataoff, self.datasize, self.pages, self.identifier)
}
}

/// The image and the signature written into it.
#[derive(Clone, Debug)]
pub struct SignedImage {
pub image: Vec<u8>,
pub signature: CodeSignature,
}

/// What a verified signature proves.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerifiedSignature {
pub dataoff: u64,
pub datasize: u64,
pub pages: u64,
pub code_limit: u64,
pub identifier: Str,
}
rt::shown_piece!(VerifiedSignature);
impl std::fmt::Display for VerifiedSignature {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "VerifiedSignature {{ dataoff: {}, datasize: {}, pages: {}, code_limit: {}, identifier: {} }}", self.dataoff, self.datasize, self.pages, self.code_limit, self.identifier)
}
}

/// The load commands a signer must rewrite and the ranges they name. Built only from a parsed
/// [[Mach64File]], so a segment the image lacks is `.None` here rather than a zero offset standing
/// in for its absence.
#[derive(Clone, Copy, Debug)]
pub struct SignatureParts {
pub signature_cmd: u64,
pub linkedit_cmd: u64,
pub dataoff: u64,
pub datasize: u64,
/// `__TEXT`, whose file range the directory records as its exec segment.
pub text: Option<Segment64>,
pub linkedit_fileoff: u64,
}

impl SignatureParts {
/// The `execSegBase`/`execSegLimit` pair a CodeDirectory records: `__TEXT`'s file range, or the
/// zero pair the format itself uses for an image with no `__TEXT`.
pub fn exec_range(self) -> (u64, u64) {
match self.text {
Some(text) => (text.fileoff, text.filesize),
None => (0, 0),
}
}
}

/// The `CS_CodeDirectory` and its page-hash slots, located through the one layout table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CodeDirectoryRef {
/// File offset of the `CS_CodeDirectory` structure itself.
pub file_off: u64,
/// Offset of slot 0 from `file_off`: page `p` hashes into `file_off + hash_offset + 32 * p`.
pub hash_offset: u64,
/// Offset of the identifier string from `file_off`.
pub ident_offset: u64,
/// The directory's own declared length.
pub cd_len: u64,
/// Number of code slots the directory holds.
pub n_code: u64,
/// Bytes of the image the slots cover (`LC_CODE_SIGNATURE.dataoff`).
pub code_limit: u64,
}
rt::shown_piece!(CodeDirectoryRef);
impl std::fmt::Display for CodeDirectoryRef {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "CodeDirectoryRef {{ file_off: {}, hash_offset: {}, ident_offset: {}, cd_len: {}, n_code: {}, code_limit: {} }}", self.file_off, self.hash_offset, self.ident_offset, self.cd_len, self.n_code, self.code_limit)
}
}

/// Every way a `CS_SuperBlob`/`CS_CodeDirectory` can be wrong. One decoder answers these, and both
/// the verifier and the incremental patcher map them, so neither re-reads the layout by hand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CodeDirectoryError {
/// The SuperBlob magic, length or index is wrong.
BadBlob,
/// The CodeDirectory's own magic, length, offsets or reserved words are wrong.
BadDirectory,
/// A CodeDirectory version this writer does not implement.
UnsupportedVersion(u32),
/// The directory is not ad-hoc.
NotAdhoc,
/// The directory does not use SHA-256 or 4 KiB pages.
BadHashType,
/// The directory covers a different region than the signature command names.
BadCodeLimit,
/// The image or one of its structures is truncated.
Truncated,
}
rt::shown_piece!(CodeDirectoryError);
impl std::fmt::Display for CodeDirectoryError {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
CodeDirectoryError::BadBlob => f.write_str("CodeDirectoryError.BadBlob"),
CodeDirectoryError::BadDirectory => f.write_str("CodeDirectoryError.BadDirectory"),
CodeDirectoryError::UnsupportedVersion(v0) => write!(f, "CodeDirectoryError.UnsupportedVersion {{ version: {} }}", v0),
CodeDirectoryError::NotAdhoc => f.write_str("CodeDirectoryError.NotAdhoc"),
CodeDirectoryError::BadHashType => f.write_str("CodeDirectoryError.BadHashType"),
CodeDirectoryError::BadCodeLimit => f.write_str("CodeDirectoryError.BadCodeLimit"),
CodeDirectoryError::Truncated => f.write_str("CodeDirectoryError.Truncated"),
}
}
}

/// The bytes patched into a CodeDirectory header.
#[derive(Clone, Debug)]
pub struct DirHeader {
pub hash_offset: u64,
pub ident_offset: u64,
pub ident: Str,
pub n_code: u64,
pub code_limit: u64,
pub exec_base: u64,
pub exec_limit: u64,
pub exec_flags: u64,
}

/// Validated coordinates, sizes, and NUL-free signing identifier for an ad-hoc signature,
/// computed once from a Mach-O header prefix and total file length so in-memory and streaming
/// signers share every bound, alignment, `execSegFlags` choice, identifier, and size.
/// `identifier` is `priv` so plans are constructed only by [[plan_adhoc]] and cannot drift from
/// `hash_offset` or `cd_len`.
#[derive(Clone, Debug)]
pub struct AdhocSignPlan {
pub parts: SignatureParts,
pub(crate) identifier: Str,
pub sig_off: u64,
pub hash_offset: u64,
pub pages: u64,
pub cd_len: u64,
pub blob_len: u64,
pub exec_flags: u64,
pub linkedit_filesize: u64,
pub linkedit_vmsize: u64,
pub final_size: u64,
}

/// Number of `CS_PAGE_BYTES` pages required to cover `code_limit` bytes without overflowing.
pub fn code_page_count(code_limit: u64) -> u64 {
if code_limit == 0 {
0
} else {
(code_limit - 1) / CS_PAGE_BYTES + 1
}
}

/// Rounds `v` up to the next multiple of `align` (a power of two).
pub fn align_up(v: u64, align: u64) -> u64 {
if align == 0 {
return v;
}
let mask: u64 = align - 1;
if v > 0xFFFF_FFFF_FFFF_FFFF - mask {
return v;
}
(v + mask) & (0xFFFF_FFFF_FFFF_FFFF - mask)
}

/// The signing commands and ranges of an already-parsed image. The load-command walk happened
/// once in [[parse_macho64_at]]; this reads its result, so there is no second iterator to drift.
pub fn signature_parts(file: &Mach64File) -> Option<SignatureParts> {
let signature: LinkeditData = file.code_signature?;
let linkedit: Segment64 = segment_by_name(file, "__LINKEDIT")?;
Some(SignatureParts { signature_cmd: signature.command_offset, linkedit_cmd: linkedit.command_offset, dataoff: signature.dataoff as u64, datasize: signature.datasize as u64, text: segment_by_name(file, "__TEXT"), linkedit_fileoff: linkedit.fileoff })
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct DecodedCodeDirectory {
pub(crate) dir: CodeDirectoryRef,
pub(crate) page_shift: u8,
pub(crate) exec_seg_flags: u64,
}

pub(crate) fn all_zero(bytes: &[u8]) -> bool {
let n: u64 = bytes.len() as u64;
let mut i: u64 = 0;
if n >= 32 {
let z = U8x32::splat(0);
let lim: u64 = n - 32;
while i <= lim {
if (!U8x32::load(bytes, i as usize).eq(z)).any() {
return false;
}
i += 32;
}
}
while i < n {
if bytes[i as usize] != 0 {
return false;
}
i += 1;
}
true
}

pub(crate) fn decode_code_directory(bytes: &[u8], parts: SignatureParts, allow_extended: bool) -> Result<DecodedCodeDirectory, CodeDirectoryError> {
let dataoff: u64 = parts.dataoff;
let datasize: u64 = parts.datasize;
if dataoff > bytes.len() as u64 || datasize > bytes.len() as u64 - dataoff || datasize < CS_SUPERBLOB_HEADER_LEN {
return Err(CodeDirectoryError::Truncated);
}
let raw_blob = match span(bytes, dataoff, datasize) { Some(v) => v, None => (return Err(CodeDirectoryError::Truncated)) };
if u32_be(raw_blob, CS_SB_MAGIC_OFF).unwrap_or(0) != CS_SUPERBLOB_MAGIC {
return Err(CodeDirectoryError::BadBlob);
}
let sb_len: u64 = u32_be(raw_blob, CS_SB_LENGTH_OFF).unwrap_or(0) as u64;
if sb_len < CS_SUPERBLOB_HEADER_LEN || sb_len > datasize {
return Err(CodeDirectoryError::BadBlob);
}
// Apple `ld` 8-byte-pads `LC_CODE_SIGNATURE.datasize` with NUL bytes while keeping
// `CS_SuperBlob.length` unpadded. Reject any non-zero trailing byte and narrow the slice to
// `sb_len` so the CodeDirectory cannot extend into the padding.
if !all_zero(&raw_blob[sb_len as usize..datasize as usize]) {
return Err(CodeDirectoryError::BadBlob);
}
let blob = match span(bytes, dataoff, sb_len) { Some(v) => v, None => (return Err(CodeDirectoryError::Truncated)) };
// Exactly one blob: a second CodeDirectory or a CMS signature would go stale the moment a page
// hash is rewritten, and the patch path must not keep a blob it cannot keep honest.
if u32_be(blob, CS_SB_COUNT_OFF).unwrap_or(0) != 1 {
return Err(CodeDirectoryError::BadBlob);
}
if u32_be(blob, CS_SB_INDEX_TYPE_OFF).unwrap_or(0xFF) != CS_SLOT_CODEDIRECTORY {
return Err(CodeDirectoryError::BadBlob);
}
let cd_off: u64 = u32_be(blob, CS_SB_INDEX_OFFSET_OFF).unwrap_or(0) as u64;
if cd_off < CS_SUPERBLOB_HEADER_LEN {
return Err(CodeDirectoryError::BadBlob);
}
if cd_off > blob.len() as u64 {
return Err(CodeDirectoryError::Truncated);
}
if !all_zero(&blob[CS_SUPERBLOB_HEADER_LEN as usize..cd_off as usize]) {
return Err(CodeDirectoryError::BadBlob);
}
let cd_avail = match span(blob, cd_off, blob.len() as u64 - cd_off) { Some(v) => v, None => (return Err(CodeDirectoryError::Truncated)) };
if (cd_avail.len() as u64) < CS_CD_HEADER_LEN {
return Err(CodeDirectoryError::Truncated);
}
if u32_be(cd_avail, CS_CD_MAGIC_OFF).unwrap_or(0) != CS_CODEDIRECTORY_MAGIC {
return Err(CodeDirectoryError::BadDirectory);
}
let cd_len: u64 = u32_be(cd_avail, CS_CD_LENGTH_OFF).unwrap_or(0) as u64;
if cd_len > cd_avail.len() as u64 || cd_len < CS_CD_HEADER_LEN {
return Err(CodeDirectoryError::Truncated);
}
if !all_zero(&blob[(cd_off + cd_len) as usize..blob.len()]) {
return Err(CodeDirectoryError::BadBlob);
}
let cd = &cd_avail[..cd_len as usize];
let version: u32 = u32_be(cd, CS_CD_VERSION_OFF).unwrap_or(0);
let min_hdr: u64 = if version == CS_CODEDIRECTORY_VERSION {
CS_CD_HEADER_LEN
} else if allow_extended && version == CS_CD_VERSION_RUNTIME {
CS_CD_HEADER_LEN_RUNTIME
} else {
return Err(CodeDirectoryError::UnsupportedVersion(version));
};
if cd_len < min_hdr {
return Err(CodeDirectoryError::Truncated);
}
let flags: u32 = u32_be(cd, CS_CD_FLAGS_OFF).unwrap_or(0);
if (flags & CS_ADHOC) == 0 {
return Err(CodeDirectoryError::NotAdhoc);
}
let hash_offset: u64 = u32_be(cd, CS_CD_HASH_OFFSET_OFF).unwrap_or(0) as u64;
let ident_offset: u64 = u32_be(cd, CS_CD_IDENT_OFFSET_OFF).unwrap_or(0) as u64;
let n_special_slots: u64 = u32_be(cd, CS_CD_N_SPECIAL_SLOTS_OFF).unwrap_or(0) as u64;
let n_code: u64 = u32_be(cd, CS_CD_N_CODE_SLOTS_OFF).unwrap_or(0) as u64;
let code_limit: u64 = u32_be(cd, CS_CD_CODE_LIMIT_OFF).unwrap_or(0) as u64;
let page_shift: u8 = cd[CS_CD_PAGE_SIZE_OFF as usize];
let page_ok: bool = page_shift == CS_PAGE_SHIFT || (allow_extended && page_shift == CS_PAGE_SHIFT_16K);
if cd[CS_CD_HASH_SIZE_OFF as usize] != CS_HASH_SIZE || cd[CS_CD_HASH_TYPE_OFF as usize] != CS_HASHTYPE_SHA256 || !page_ok {
return Err(CodeDirectoryError::BadHashType);
}
// Reserved fields must be zero per XNU `CS_CodeDirectory`, and unsupported extension
// offsets/fields are rejected (ad-hoc signatures carry no team ID).
if u32_be(cd, CS_CD_SPARE2_OFF).unwrap_or(1) != 0 {
return Err(CodeDirectoryError::BadDirectory);
}
if u32_be(cd, CS_CD_SPARE3_OFF).unwrap_or(1) != 0 {
return Err(CodeDirectoryError::BadDirectory);
}
if u32_be(cd, CS_CD_SCATTER_OFFSET_OFF).unwrap_or(1) != 0 {
return Err(CodeDirectoryError::BadDirectory);
}
if u32_be(cd, CS_CD_TEAM_OFFSET_OFF).unwrap_or(1) != 0 {
return Err(CodeDirectoryError::BadDirectory);
}
if u64_be(cd, CS_CD_CODE_LIMIT64_OFF).unwrap_or(1) != 0 {
return Err(CodeDirectoryError::BadDirectory);
}
if version == CS_CD_VERSION_RUNTIME && u32_be(cd, CS_CD_PRE_ENCRYPT_OFFSET_OFF).unwrap_or(1) != 0 {
return Err(CodeDirectoryError::BadDirectory);
}
if code_limit != dataoff {
return Err(CodeDirectoryError::BadCodeLimit);
}
let page_bytes: u64 = 1u64 << page_shift as u64;
let expected: u64 = if code_limit == 0 {
0
} else {
(code_limit - 1) / page_bytes + 1
};
if n_code != expected {
return Err(CodeDirectoryError::BadCodeLimit);
}
if n_special_slots != 0 {
return Err(CodeDirectoryError::BadDirectory);
}
if hash_offset < min_hdr || hash_offset > cd_len {
return Err(CodeDirectoryError::BadDirectory);
}
if ident_offset < min_hdr || ident_offset >= hash_offset {
return Err(CodeDirectoryError::BadDirectory);
}
let ident_end: u64 = rt::bytes::find_byte(cd, ident_offset, hash_offset, 0);
if ident_end >= hash_offset {
return Err(CodeDirectoryError::BadDirectory);
}
if !all_zero(&cd[min_hdr as usize..ident_offset as usize]) || !all_zero(&cd[(ident_end + 1) as usize..hash_offset as usize]) {
return Err(CodeDirectoryError::BadDirectory);
}
let hash_size: u64 = CS_HASH_SIZE as u64;
if n_code > (cd_len - hash_offset) / hash_size {
return Err(CodeDirectoryError::BadDirectory);
}
if !all_zero(&cd[(hash_offset + n_code * hash_size) as usize..cd_len as usize]) {
return Err(CodeDirectoryError::BadDirectory);
}
let exec_seg_flags: u64 = match u64_be(cd, CS_CD_EXEC_SEG_FLAGS_OFF) { Some(v) => v, None => (return Err(CodeDirectoryError::Truncated)) };
Ok(DecodedCodeDirectory { dir: CodeDirectoryRef { file_off: dataoff + cd_off, hash_offset, ident_offset, cd_len, n_code, code_limit }, page_shift, exec_seg_flags })
}

/// Decodes the one ad-hoc SHA-256 4 KiB v0x20400 `CS_CodeDirectory` a SuperBlob may hold, using
/// the [[CS_CD_MAGIC_OFF]] layout table the encoder writes. Stays strict to 4 KiB v0x20400 for
/// the incremental patcher, and rejects non-zero slack bytes, overlapping offsets, non-zero
/// `spare2`/`spare3` or `teamOffset`, and unterminated identifiers.
pub fn read_code_directory(bytes: &[u8], parts: SignatureParts) -> Result<CodeDirectoryRef, CodeDirectoryError> {
match decode_code_directory(bytes, parts, false) {
Ok(decoded) => Ok(decoded.dir),
Err(e) => Err(e),
}
}

/// Returns `true` when `[offset, offset + size)` fits in `u64` and ends at or before `limit`
/// (empty ranges occupy no file bytes).
pub(crate) fn range_within(offset: u64, size: u64, limit: u64) -> bool {
if size == 0 {
return true;
}
match checked_add(offset, size) {
Some(end) => end <= limit,
None => false,
}
}

/// Returns `true` when a Mach-O section carries file-backed bytes (excluding zerofill types).
pub(crate) fn section_has_file_bytes(sec: Section64) -> bool {
let kind: u32 = sec.flags & 0xFF;
sec.size > 0 && kind != 0x01 && kind != 0x0C && kind != 0x12
}

/// Returns `true` when every parsed non-`__LINKEDIT` segment, file-backed section, section
/// relocation table, and tracked `__LINKEDIT` table ends at or before `limit`.
pub(crate) fn regions_end_before(file: &Mach64File, linkedit_cmd: u64, limit: u64) -> bool {
for &seg in file.segments.iter() {
if seg.command_offset != linkedit_cmd && !range_within(seg.fileoff, seg.filesize, limit) {
return false;
}
}
for &sec in file.sections.iter() {
if section_has_file_bytes(sec) && !range_within(sec.offset as u64, sec.size, limit) {
return false;
}
if !range_within(sec.reloff as u64, sec.nreloc as u64 * 8, limit) {
return false;
}
}
if let Some(sym) = file.symtab {
if !range_within(sym.symoff as u64, sym.nsyms as u64 * 16, limit) || !range_within(sym.stroff as u64, sym.strsize as u64, limit) {
return false;
}
}
if let Some(ds) = file.dysymtab {
// Mach-O 64 entry sizes: dylib_table_of_contents = 8, dylib_module_64 = 56,
// dylib_reference = 4, indirect symbol index = 4, relocation_info = 8.
if !range_within(ds.tocoff as u64, ds.ntoc as u64 * 8, limit) || !range_within(ds.modtaboff as u64, ds.nmodtab as u64 * 56, limit) || !range_within(ds.extrefsymoff as u64, ds.nextrefsyms as u64 * 4, limit) || !range_within(ds.indirectsymoff as u64, ds.nindirectsyms as u64 * 4, limit) || !range_within(ds.extreloff as u64, ds.nextrel as u64 * 8, limit) || !range_within(ds.locreloff as u64, ds.nlocrel as u64 * 8, limit) {
return false;
}
}
if let Some(fix) = file.chained_fixups {
if !range_within(fix.dataoff as u64, fix.datasize as u64, limit) {
return false;
}
}
if let Some(trie) = file.export_trie {
if !range_within(trie.0 as u64, trie.1 as u64, limit) {
return false;
}
}
true
}

pub(crate) const LC_SEGMENT_SPLIT_INFO: u32 = 0x1E;

pub(crate) const LC_FUNCTION_STARTS: u32 = 0x26;

pub(crate) const LC_DATA_IN_CODE: u32 = 0x29;

pub(crate) const LC_DYLIB_CODE_SIGN_DRS: u32 = 0x2B;

pub(crate) const LC_LINKER_OPTIMIZATION_HINT: u32 = 0x2E;

pub(crate) const LC_ATOM_INFO: u32 = 0x36;

/// Returns `true` when every `linkedit_data_command` not stored on [[Mach64File]] and every
/// `LC_DYLD_INFO`/`LC_DYLD_INFO_ONLY` table ends at or before `limit`.
pub(crate) fn linkedit_cmds_end_before(header: &[u8], bounds: LoadCommands, limit: u64) -> bool {
let mut cursor: LoadCommandCursor = bounds.cursor();
while !cursor.done() {
let lc: LoadCommand = match cursor.next(header) {
Some(c) => c,
None => return false,
};
if lc.cmd == LC_SEGMENT_SPLIT_INFO || lc.cmd == LC_FUNCTION_STARTS || lc.cmd == LC_DATA_IN_CODE || lc.cmd == LC_DYLIB_CODE_SIGN_DRS || lc.cmd == LC_LINKER_OPTIMIZATION_HINT || lc.cmd == LC_ATOM_INFO {
if lc.size < 16 {
return false;
}
let off: u64 = (match u32_le(header, lc.at + LINKEDIT_DATA_DATAOFF_OFF) { Some(v) => v, None => (return false) }) as u64;
let sz: u64 = (match u32_le(header, lc.at + LINKEDIT_DATA_DATASIZE_OFF) { Some(v) => v, None => (return false) }) as u64;
if !range_within(off, sz, limit) {
return false;
}
} else if lc.cmd == LC_DYLD_INFO || lc.cmd == LC_DYLD_INFO_ONLY {
if (lc.size as u64) < DYLD_INFO_LEN {
return false;
}
let mut i: u64 = 0;
while i < 5 {
let base: u64 = lc.at + LC_PAYLOAD_OFF + i * 8;
let off: u64 = (match u32_le(header, base) { Some(v) => v, None => (return false) }) as u64;
let sz: u64 = (match u32_le(header, base + 4) { Some(v) => v, None => (return false) }) as u64;
if !range_within(off, sz, limit) {
return false;
}
i += 1;
}
}
}
true
}

/// Validates `header` (the full image, or a prefix starting at offset 0 that covers `mach_header_64`
/// and every load command) against `file_size` and computes the canonical ad-hoc signing plan for
/// `identifier`. Requires the existing `LC_CODE_SIGNATURE` to sit inside `__LINKEDIT` and past the
/// load commands, end flush with both `__LINKEDIT` and `file_size`, and follow every other
/// file-backed region; rejects violations or any `identifier` containing a NUL byte with
/// [[CodeSignError.BadSignature]].
pub fn plan_adhoc(header: &[u8], file_size: u64, identifier: &str) -> Result<AdhocSignPlan, CodeSignError> {
if (header.len() as u64) < MACH_HEADER_LEN {
return Err(CodeSignError::TooShort);
}
// One classifier decides the magic for the signer and the verifier: every universal spelling
// (`FAT_MAGIC`, `FAT_CIGAM` and their 64-bit forms) is refused as FatUnsupported before a thin
// comparison could report NotMachO.
match mach_magic(header) {
MachMagic::Thin64 => {},
MachMagic::Universal => return Err(CodeSignError::FatUnsupported),
MachMagic::Other => return Err(CodeSignError::NotMachO),
}
let file: Mach64File = match parse_macho64_bounded(header, 0, header.len() as u64, file_size) { Some(v) => v, None => (return Err(CodeSignError::TooShort)) };
// The header's bounded region says where the load commands end, so the signature can never
// point inside bytes the signer patches after truncating the image.
let bounds: LoadCommands = match load_commands(&file) { Some(v) => v, None => (return Err(CodeSignError::TooShort)) };
if matches!(file.code_signature, None) {
return Err(CodeSignError::NoCodeSignature);
}
let linkedit: Segment64 = match segment_by_name(&file, "__LINKEDIT") { Some(v) => v, None => (return Err(CodeSignError::NoLinkedit)) };
let parts: SignatureParts = match signature_parts(&file) { Some(v) => v, None => (return Err(CodeSignError::NoLinkedit)) };
// The image is truncated to `sig_off` and its load commands are patched afterwards, so the
// existing signature must sit inside `__LINKEDIT` and past the load commands.
if parts.dataoff < linkedit.fileoff || parts.dataoff < bounds.end {
return Err(CodeSignError::BadSignature);
}
let sig_end: u64 = match checked_add(parts.dataoff, parts.datasize) { Some(v) => v, None => (return Err(CodeSignError::BadSignature)) };
let linkedit_end: u64 = match checked_add(linkedit.fileoff, linkedit.filesize) { Some(v) => v, None => (return Err(CodeSignError::BadSignature)) };
// The existing signature must stay within the image and end flush with both `__LINKEDIT` and
// EOF so truncating the image to `sig_off` cannot drop trailing bytes.
if sig_end != file_size || sig_end != linkedit_end {
return Err(CodeSignError::BadSignature);
}
let sig_off: u64 = align_up(parts.dataoff, CS_SIGNATURE_ALIGN);
if sig_off > file_size {
return Err(CodeSignError::BadSignature);
}
// Every other file-backed region must end at or before `parts.dataoff` (and thus `sig_off`) so
// the existing signature is last and truncating to `sig_off` cannot clip live segments,
// sections, or `__LINKEDIT` tables.
if !regions_end_before(&file, parts.linkedit_cmd, parts.dataoff) || !linkedit_cmds_end_before(header, bounds, parts.dataoff) {
return Err(CodeSignError::BadSignature);
}
// `CS_CodeDirectory` stores `identifier` as a NUL-terminated string, so an embedded NUL would
// truncate it on read-back or leave non-zero slack bytes that `decode_code_directory` refuses.
if rt::bytes::find_byte(identifier.as_bytes(), 0, identifier.len() as u64, 0) < identifier.len() as u64 {
return Err(CodeSignError::BadSignature);
}
let ident_len: u64 = match checked_add(identifier.len() as u64, 1) { Some(v) => v, None => (return Err(CodeSignError::BadSignature)) };
let hash_offset: u64 = match checked_add(CS_CD_HEADER_LEN, ident_len) { Some(v) => v, None => (return Err(CodeSignError::BadSignature)) };
let pages: u64 = code_page_count(sig_off);
let cd_len: u64 = match checked_add(hash_offset, pages * CS_HASH_SIZE as u64) { Some(v) => v, None => (return Err(CodeSignError::BadSignature)) };
let blob_len: u64 = match checked_add(CS_SUPERBLOB_HEADER_LEN, cd_len) { Some(v) => v, None => (return Err(CodeSignError::BadSignature)) };
if blob_len > 0xFFFF_FFFF {
return Err(CodeSignError::BadSignature);
}
if sig_off > 0xFFFF_FFFF - blob_len {
return Err(CodeSignError::BadSignature);
}
let exec_flags: u64 = if file.header.filetype == MH_EXECUTE {
CS_EXECSEG_MAIN_BINARY
} else {
0
};
let final_size: u64 = sig_off + blob_len;
let linkedit_filesize: u64 = final_size - parts.linkedit_fileoff;
Ok(AdhocSignPlan { parts, identifier: rt::owned(&identifier), sig_off, hash_offset, pages, cd_len, blob_len, exec_flags, linkedit_filesize, linkedit_vmsize: align_up(linkedit_filesize, CS_LINKEDIT_VM_ALIGN), final_size })
}

impl AdhocSignPlan {
/// Patches `LC_CODE_SIGNATURE` and `__LINKEDIT.{filesize,vmsize}` in `bytes` (which starts at file
/// offset 0 and covers the load commands) before page 0 is hashed, because the directory covers
/// those very bytes.
pub fn patch_header(&self, bytes: &mut Bytes) {
patch_linkedit_data(bytes, self.parts.signature_cmd, self.sig_off as u32, self.blob_len as u32);
// The final segment covers the signature blob itself, so its size is known before page 0 is
// hashed: `blob_len` depends only on the identifier length and the page count.
patch_segment64_sizes(bytes, self.parts.linkedit_cmd, self.linkedit_filesize, self.linkedit_vmsize);
}
}

impl AdhocSignPlan {
/// Allocates and encodes the `CS_CodeDirectory` header and NUL-terminated identifier stored in
/// `plan`, ready for [[push_page_hashes]] to append all `plan.pages` SHA-256 digests.
pub fn start_code_directory(&self) -> Vec<u8> {
let (exec_base, exec_limit): (u64, u64) = self.parts.exec_range();
let header: DirHeader = DirHeader { hash_offset: self.hash_offset, ident_offset: CS_CD_HEADER_LEN, ident: self.identifier.clone(), n_code: self.pages, code_limit: self.sig_off, exec_base, exec_limit, exec_flags: self.exec_flags };
encode_code_directory(&header, self.cd_len)
}
}

/// Appends one SHA-256 digest per `CS_PAGE_BYTES` slice of `bytes` to `cd`. Streaming callers may
/// invoke this across consecutive chunks as long as every chunk before the final one has a length
/// divisible by `CS_PAGE_BYTES`.
pub fn push_page_hashes(cd: &mut Vec<u8>, bytes: &[u8]) {
let mut pos: u64 = 0;
while pos < bytes.len() as u64 {
let stop: u64 = if bytes.len() as u64 - pos > CS_PAGE_BYTES {
pos + CS_PAGE_BYTES
} else {
bytes.len() as u64
};
let digest: [u8; 32] = rt::crypto::sha256(&bytes[pos as usize..stop as usize]);
cd.extend_from_slice(&digest);
pos = stop;
}
}

/// Encodes the `CS_SuperBlob` header and single `CSSLOT_CODEDIRECTORY` index entry for a blob of
/// `blob_len` bytes, patching every field at its [[CS_SB_MAGIC_OFF]] layout-table offset.
pub fn encode_superblob_header(blob_len: u64) -> Vec<u8> {
let mut sb: Vec<u8> = Vec::with_capacity(CS_SUPERBLOB_HEADER_LEN as usize);
let at: u64 = reserve_zeros(&mut sb, CS_SUPERBLOB_HEADER_LEN);
let _ = patch_u32_be(&mut sb, at + CS_SB_MAGIC_OFF, CS_SUPERBLOB_MAGIC);
let _ = patch_u32_be(&mut sb, at + CS_SB_LENGTH_OFF, blob_len as u32);
let _ = patch_u32_be(&mut sb, at + CS_SB_COUNT_OFF, 1);
let _ = patch_u32_be(&mut sb, at + CS_SB_INDEX_TYPE_OFF, CS_SLOT_CODEDIRECTORY);
let _ = patch_u32_be(&mut sb, at + CS_SB_INDEX_OFFSET_OFF, CS_SUPERBLOB_HEADER_LEN as u32);
sb
}

/// Signs `image` with a linker-signed ad-hoc signature (`CS_ADHOC | CS_LINKER_SIGNED`),
/// replacing any existing signature and answering the new image and its signature coordinates.
pub fn sign_adhoc(image: Vec<u8>, identifier: &str) -> Result<SignedImage, CodeSignError> {
let mut bytes: Bytes = image;
let plan: AdhocSignPlan = plan_adhoc(&bytes, bytes.len() as u64, identifier)?;
// The directory must describe the final file, so every field the hashes cover is written first.
bytes.truncate(plan.sig_off as usize);
plan.patch_header(&mut bytes);
let mut cd: Vec<u8> = plan.start_code_directory();
push_page_hashes(&mut cd, &bytes);
if cd.len() as u64 != plan.cd_len {
return Err(CodeSignError::BadSignature);
}
let sb: Vec<u8> = encode_superblob_header(plan.blob_len);
rt::push_bytes(&mut bytes, &sb);
rt::push_bytes(&mut bytes, &cd);
Ok(SignedImage { image: bytes, signature: CodeSignature { dataoff: plan.sig_off, datasize: plan.blob_len, pages: plan.pages, identifier: rt::owned(&identifier) } })
}

/// Builds the linker-signed (`CS_ADHOC | CS_LINKER_SIGNED`) `CS_CodeDirectory` header and
/// identifier; page hashes follow it. Every field is patched at its [[CS_CD_MAGIC_OFF]] offset,
/// the same table [[read_code_directory]] decodes, so the encoder's push order is not a second,
/// silently drifting statement of the layout.
pub fn encode_code_directory(header: &DirHeader, cd_len: u64) -> Vec<u8> {
let mut cd: Vec<u8> = Vec::with_capacity(cd_len as usize);
let at: u64 = reserve_zeros(&mut cd, CS_CD_HEADER_LEN);
let _ = patch_u32_be(&mut cd, at + CS_CD_MAGIC_OFF, CS_CODEDIRECTORY_MAGIC);
let _ = patch_u32_be(&mut cd, at + CS_CD_LENGTH_OFF, cd_len as u32);
let _ = patch_u32_be(&mut cd, at + CS_CD_VERSION_OFF, CS_CODEDIRECTORY_VERSION);
let _ = patch_u32_be(&mut cd, at + CS_CD_FLAGS_OFF, CS_ADHOC | CS_LINKER_SIGNED);
let _ = patch_u32_be(&mut cd, at + CS_CD_HASH_OFFSET_OFF, header.hash_offset as u32);
let _ = patch_u32_be(&mut cd, at + CS_CD_IDENT_OFFSET_OFF, header.ident_offset as u32);
let _ = patch_u32_be(&mut cd, at + CS_CD_N_SPECIAL_SLOTS_OFF, 0);
let _ = patch_u32_be(&mut cd, at + CS_CD_N_CODE_SLOTS_OFF, header.n_code as u32);
let _ = patch_u32_be(&mut cd, at + CS_CD_CODE_LIMIT_OFF, header.code_limit as u32);
let _ = patch_u8(&mut cd, at + CS_CD_HASH_SIZE_OFF, CS_HASH_SIZE);
let _ = patch_u8(&mut cd, at + CS_CD_HASH_TYPE_OFF, CS_HASHTYPE_SHA256);
let _ = patch_u8(&mut cd, at + CS_CD_PLATFORM_OFF, 0);
let _ = patch_u8(&mut cd, at + CS_CD_PAGE_SIZE_OFF, CS_PAGE_SHIFT);
let _ = patch_u32_be(&mut cd, at + CS_CD_SPARE2_OFF, 0);
let _ = patch_u32_be(&mut cd, at + CS_CD_SCATTER_OFFSET_OFF, 0);
let _ = patch_u32_be(&mut cd, at + CS_CD_TEAM_OFFSET_OFF, 0);
let _ = patch_u32_be(&mut cd, at + CS_CD_SPARE3_OFF, 0);
let _ = patch_u64_be(&mut cd, at + CS_CD_CODE_LIMIT64_OFF, 0);
let _ = patch_u64_be(&mut cd, at + CS_CD_EXEC_SEG_BASE_OFF, header.exec_base);
let _ = patch_u64_be(&mut cd, at + CS_CD_EXEC_SEG_LIMIT_OFF, header.exec_limit);
let _ = patch_u64_be(&mut cd, at + CS_CD_EXEC_SEG_FLAGS_OFF, header.exec_flags);
cd.extend_from_slice(&identifier_bytes(&header.ident));
cd.push(0);
cd
}

/// The identifier's UTF-8 bytes.
pub fn identifier_bytes(identifier: &str) -> Vec<u8> {
identifier.as_bytes().to_vec()
}

/// Verifies a single-slot ad-hoc signature (v0x20400, or v0x20500 with zero `preEncryptOffset`;
/// 4 KiB or 16 KiB SHA-256 pages) by recomputing every page hash. Requires `LC_CODE_SIGNATURE` to
/// be 16-byte aligned past the load commands and flush with the end of `__LINKEDIT`, all slack
/// bytes to be zero, `ident` to be NUL-terminated before `hash_offset`, and
/// `CS_EXECSEG_MAIN_BINARY` to be clear on `MH_DYLIB`.
pub fn verify_adhoc(bytes: &[u8]) -> Result<VerifiedSignature, VerifyError> {
if (bytes.len() as u64) < MACH_HEADER_LEN {
return Err(VerifyError::Truncated);
}
// The same classifier the signer uses refuses every universal spelling before a thin
// comparison, so FatUnsupported stays reachable and the two sides cannot disagree.
match mach_magic(bytes) {
MachMagic::Thin64 => {},
MachMagic::Universal => return Err(VerifyError::FatUnsupported),
MachMagic::Other => return Err(VerifyError::NotMachO),
}
let file: Mach64File = match parse_macho64(bytes) { Some(v) => v, None => (return Err(VerifyError::Truncated)) };
let bounds: LoadCommands = match load_commands(&file) { Some(v) => v, None => (return Err(VerifyError::Truncated)) };
if matches!(file.code_signature, None) {
return Err(VerifyError::NoSignature);
}
let linkedit: Segment64 = match segment_by_name(&file, "__LINKEDIT") { Some(v) => v, None => (return Err(VerifyError::NoSignature)) };
let parts: SignatureParts = match signature_parts(&file) { Some(v) => v, None => (return Err(VerifyError::NoSignature)) };
let sig_end: u64 = match checked_add(parts.dataoff, parts.datasize) { Some(v) => v, None => (return Err(VerifyError::Truncated)) };
if sig_end > bytes.len() as u64 {
return Err(VerifyError::Truncated);
}
let linkedit_end: u64 = match checked_add(linkedit.fileoff, linkedit.filesize) { Some(v) => v, None => (return Err(VerifyError::Truncated)) };
if parts.dataoff < bounds.end || (parts.dataoff % CS_SIGNATURE_ALIGN) != 0 || parts.dataoff < linkedit.fileoff || sig_end != linkedit_end {
return Err(VerifyError::BadCodeLimit);
}
let decoded: DecodedCodeDirectory = match decode_code_directory(bytes, parts, true) {
Ok(d) => d,
Err(e) => return Err(verify_error(e)),
};
let dir: CodeDirectoryRef = decoded.dir;
if file.header.filetype == MH_DYLIB && (decoded.exec_seg_flags & CS_EXECSEG_MAIN_BINARY) != 0 {
return Err(VerifyError::BadDirectory);
}
let ident_at: u64 = dir.file_off + dir.ident_offset;
let ident_limit: u64 = dir.file_off + dir.hash_offset;
let ident_end: u64 = rt::bytes::find_byte(bytes, ident_at, ident_limit, 0);
if ident_end >= ident_limit {
return Err(VerifyError::BadDirectory);
}
let identifier: Str = rt::text::from_utf8_lossy(&bytes[ident_at as usize..ident_end as usize]);
let page_bytes: u64 = 1u64 << decoded.page_shift as u64;
let mut page: u64 = 0;
while page < dir.n_code {
let stored_at: u64 = dir.file_off + dir.hash_offset + page * CS_HASH_SIZE as u64;
let start: u64 = page * page_bytes;
let stop: u64 = if start + page_bytes > dir.code_limit {
dir.code_limit
} else {
start + page_bytes
};
let digest: [u8; 32] = rt::crypto::sha256(&bytes[start as usize..stop as usize]);
if !rt::bytes::eq(&bytes[stored_at as usize..(stored_at + CS_HASH_SIZE as u64) as usize], &digest) {
return Err(VerifyError::BadHash(page));
}
page += 1;
}
Ok(VerifiedSignature { dataoff: parts.dataoff, datasize: parts.datasize, pages: dir.n_code, code_limit: dir.code_limit, identifier })
}

/// Maps the one directory decoder's refusal onto the verifier's vocabulary.
pub(crate) fn verify_error(e: CodeDirectoryError) -> VerifyError {
match e {
CodeDirectoryError::BadBlob => VerifyError::BadBlob,
CodeDirectoryError::BadDirectory => VerifyError::BadDirectory,
CodeDirectoryError::UnsupportedVersion(version) => VerifyError::UnsupportedVersion(version),
CodeDirectoryError::NotAdhoc => VerifyError::NotAdhoc,
CodeDirectoryError::BadHashType => VerifyError::BadHashType,
CodeDirectoryError::BadCodeLimit => VerifyError::BadCodeLimit,
CodeDirectoryError::Truncated => VerifyError::Truncated,
}
}

/// Whether `image` carries a `CS_SuperBlob` at the range `LC_CODE_SIGNATURE` names.
pub fn is_signed(bytes: &[u8]) -> bool {
// A container is not itself signed; each slice is, and the caller names the slice.
if matches!(mach_magic(bytes), MachMagic::Universal) {
return false;
}
let file: Mach64File = match parse_macho64(bytes) {
Some(f) => f,
None => return false,
};
let sig: LinkeditData = match file.code_signature {
Some(s) => s,
None => return false,
};
let dataoff: u64 = sig.dataoff as u64;
let datasize: u64 = sig.datasize as u64;
if dataoff > bytes.len() as u64 || datasize > bytes.len() as u64 - dataoff || datasize < 12 {
return false;
}
u32_be(bytes, dataoff).unwrap_or(0) == CS_SUPERBLOB_MAGIC
}
