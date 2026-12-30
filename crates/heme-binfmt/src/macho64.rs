//! `pkg/binfmt/macho64.blood`.
use crate::*;

/// `MH_MAGIC_64` as a little-endian word (`cf fa ed fe` on disk).
pub const MH_MAGIC_64: u32 = 0xFEED_FACF;

/// `FAT_MAGIC` as read big-endian (`ca fe ba be` on disk).
pub const FAT_MAGIC: u32 = 0xCAFE_BABE;

/// `FAT_MAGIC_64` as read big-endian.
pub const FAT_MAGIC_64: u32 = 0xCAFE_BABF;

/// `FAT_CIGAM`: the same universal header as [[FAT_MAGIC]], stored in the other byte order.
pub const FAT_CIGAM: u32 = 0xBEBA_FECA;

/// `FAT_CIGAM_64`: the same universal header as [[FAT_MAGIC_64]], stored in the other byte order.
pub const FAT_CIGAM_64: u32 = 0xBFBA_FECA;

/// `MH_OBJECT`: a relocatable object.
pub const MH_OBJECT: u32 = 1;

/// `MH_EXECUTE`: an executable.
pub const MH_EXECUTE: u32 = 2;

/// `MH_DYLIB`: a dynamic library.
pub const MH_DYLIB: u32 = 6;

/// `CPU_TYPE_X86_64`.
pub const CPU_TYPE_X86_64: u32 = 0x0100_0007;

/// `CPU_TYPE_ARM64`.
pub const CPU_TYPE_ARM64: u32 = 0x0100_000C;

/// `LC_SEGMENT_64`.
pub const LC_SEGMENT_64: u32 = 0x19;

/// `LC_SYMTAB`.
pub const LC_SYMTAB: u32 = 0x02;

/// `LC_DYSYMTAB`.
pub const LC_DYSYMTAB: u32 = 0x0B;

/// `LC_LOAD_DYLIB`.
pub const LC_LOAD_DYLIB: u32 = 0x0C;

/// `LC_ID_DYLIB`.
pub const LC_ID_DYLIB: u32 = 0x0D;

/// `LC_SUB_UMBRELLA` (`sub_umbrella_command`).
pub const LC_SUB_UMBRELLA: u32 = 0x13;

/// `LC_SUB_LIBRARY` (`sub_library_command`).
pub const LC_SUB_LIBRARY: u32 = 0x15;

/// `LC_LOAD_WEAK_DYLIB` (`LC_REQ_DYLD | 0x18`).
pub const LC_LOAD_WEAK_DYLIB: u32 = 0x8000_0018;

/// `LC_REEXPORT_DYLIB` (`LC_REQ_DYLD | 0x1F`).
pub const LC_REEXPORT_DYLIB: u32 = 0x8000_001F;

/// `LC_LOAD_UPWARD_DYLIB` (`LC_REQ_DYLD | 0x23`).
pub const LC_LOAD_UPWARD_DYLIB: u32 = 0x8000_0023;

/// `LC_LAZY_LOAD_DYLIB` (`0x20`, `dylib_command`).
pub(crate) const LC_LAZY_LOAD_DYLIB: u32 = 0x20;

/// `LC_UUID`.
pub const LC_UUID: u32 = 0x1B;

/// `LC_CODE_SIGNATURE`.
pub const LC_CODE_SIGNATURE: u32 = 0x1D;

/// `LC_DYLD_INFO`.
pub const LC_DYLD_INFO: u32 = 0x22;

/// `LC_DYLD_INFO_ONLY` (`LC_REQ_DYLD | 0x22`).
pub const LC_DYLD_INFO_ONLY: u32 = 0x8000_0022;

/// `LC_MAIN` (`LC_REQ_DYLD | 0x28`).
pub const LC_MAIN: u32 = 0x8000_0028;

/// `LC_BUILD_VERSION`.
pub const LC_BUILD_VERSION: u32 = 0x32;

/// `LC_DYLD_EXPORTS_TRIE` (`LC_REQ_DYLD | 0x33`).
pub const LC_DYLD_EXPORTS_TRIE: u32 = 0x8000_0033;

/// `LC_DYLD_CHAINED_FIXUPS` (`LC_REQ_DYLD | 0x34`).
pub const LC_DYLD_CHAINED_FIXUPS: u32 = 0x8000_0034;

/// `PLATFORM_MACOS`.
pub const PLATFORM_MACOS: u32 = 1;

/// `PLATFORM_IOSSIMULATOR`.
pub const PLATFORM_IOSSIMULATOR: u32 = 7;

/// The fixed 32-byte `mach_header_64`.
pub const MACH_HEADER_LEN: u64 = 32;

/// `filetype` in the header.
pub const MH_FILETYPE_OFF: u64 = 12;

/// `ncmds` in the header.
pub const MH_NCMDS_OFF: u64 = 16;

/// `sizeofcmds` in the header.
pub const MH_SIZEOFCMDS_OFF: u64 = 20;

/// Every `load_command` begins with its `cmd` and `cmdsize`.
pub const LC_CMD_OFF: u64 = 0;

pub const LC_CMDSIZE_OFF: u64 = 4;

/// A `load_command`'s payload begins after its 8-byte header.
pub const LC_PAYLOAD_OFF: u64 = 8;

/// `segment_command_64` fields, as offsets from the command.
pub const SEGMENT64_SEGNAME_OFF: u64 = 8;

pub const SEGMENT64_VMADDR_OFF: u64 = 24;

pub const SEGMENT64_VMSIZE_OFF: u64 = 32;

pub const SEGMENT64_FILEOFF_OFF: u64 = 40;

pub const SEGMENT64_FILESIZE_OFF: u64 = 48;

pub const SEGMENT64_MAXPROT_OFF: u64 = 56;

pub const SEGMENT64_INITPROT_OFF: u64 = 60;

pub const SEGMENT64_NSECTS_OFF: u64 = 64;

pub const SEGMENT64_FLAGS_OFF: u64 = 68;

/// `section_64` fields, as offsets from the section.
pub const SECTION64_SECTNAME_OFF: u64 = 0;

pub const SECTION64_SEGNAME_OFF: u64 = 16;

pub const SECTION64_ADDR_OFF: u64 = 32;

pub const SECTION64_SIZE_OFF: u64 = 40;

pub const SECTION64_OFFSET_OFF: u64 = 48;

pub const SECTION64_ALIGN_OFF: u64 = 52;

pub const SECTION64_RELOFF_OFF: u64 = 56;

pub const SECTION64_NRELOC_OFF: u64 = 60;

pub const SECTION64_FLAGS_OFF: u64 = 64;

/// The fixed `section_64` size.
pub const SECTION64_LEN: u64 = 80;

/// `linkedit_data_command` (`LC_CODE_SIGNATURE`, `LC_DYLD_EXPORTS_TRIE`,
/// `LC_DYLD_CHAINED_FIXUPS`) fields.
pub const LINKEDIT_DATA_DATAOFF_OFF: u64 = 8;

pub const LINKEDIT_DATA_DATASIZE_OFF: u64 = 12;

/// The fixed `dyld_info_command` size and export-trie field offsets.
pub const DYLD_INFO_LEN: u64 = 48;

pub const DYLD_INFO_EXPORT_OFF: u64 = 40;

pub const DYLD_INFO_EXPORT_SIZE_OFF: u64 = 44;

/// The fixed `nlist_64` symbol-table entry size and field offsets.
pub const NLIST64_LEN: u64 = 16;

pub const NLIST64_STRX_OFF: u64 = 0;

pub const NLIST64_TYPE_OFF: u64 = 4;

/// `nlist_64.n_type` bitmasks and type tags (`<mach-o/nlist.h>`).
pub const N_EXT: u8 = 0x01;

pub const N_TYPE: u8 = 0x0E;

pub const N_PEXT: u8 = 0x10;

pub const N_STAB: u8 = 0xE0;

pub const N_UNDF: u8 = 0x00;

pub const N_ABS: u8 = 0x02;

pub const N_INDR: u8 = 0x0A;

pub const N_PBUD: u8 = 0x0C;

pub const N_SECT: u8 = 0x0E;

/// Supported `EXPORT_SYMBOL_FLAGS_*` masks and bits (`<mach-o/loader.h>`).
pub(crate) const EXPORT_SYMBOL_FLAGS_KIND_MASK: u64 = 0x03;

pub(crate) const EXPORT_SYMBOL_FLAGS_KIND_RESERVED: u64 = 0x03;

pub(crate) const EXPORT_SYMBOL_FLAGS_WEAK_DEFINITION: u64 = 0x04;

pub(crate) const EXPORT_SYMBOL_FLAGS_REEXPORT: u64 = 0x08;

pub(crate) const EXPORT_SYMBOL_FLAGS_STUB_AND_RESOLVER: u64 = 0x10;

pub(crate) const EXPORT_SYMBOL_FLAGS_STATIC_RESOLVER: u64 = 0x20;

pub(crate) const EXPORT_SYMBOL_FLAGS_KNOWN_MASK: u64 = EXPORT_SYMBOL_FLAGS_KIND_MASK | EXPORT_SYMBOL_FLAGS_WEAK_DEFINITION | EXPORT_SYMBOL_FLAGS_REEXPORT | EXPORT_SYMBOL_FLAGS_STUB_AND_RESOLVER | EXPORT_SYMBOL_FLAGS_STATIC_RESOLVER;

/// Floor and per-table multipliers for cumulative exported symbol bytes in
/// [[defined_external_symbols]] and [[dyld_exported_symbols]]. Small tables keep the 4 MiB ceiling
/// against aliasing and prefix-amplification bombs, while large valid libraries scale linearly with
/// their string table or export trie size.
pub(crate) const SYMBOL_OUTPUT_FLOOR_BYTES: u64 = 4 * 1024 * 1024;

pub(crate) const SYMTAB_OUTPUT_FACTOR: u64 = 4;

pub(crate) const EXPORT_TRIE_OUTPUT_FACTOR: u64 = 16;

pub(crate) fn symbol_output_budget(table_len: u64, factor: u64) -> u64 {
SYMBOL_OUTPUT_FLOOR_BYTES.max(table_len.saturating_mul(factor))
}

/// The 32-byte `mach_header_64`.
#[derive(Clone, Copy, Debug)]
pub struct MachHeader {
pub magic: u32,
pub cputype: u32,
pub cpusubtype: u32,
pub filetype: u32,
pub ncmds: u32,
pub sizeofcmds: u32,
pub flags: u32,
pub reserved: u32,
}

/// One `LC_SEGMENT_64` command.
#[derive(Clone, Copy, Debug)]
pub struct Segment64 {
pub command_offset: u64,
pub segname: [u8; 16],
pub vmaddr: u64,
pub vmsize: u64,
pub fileoff: u64,
pub filesize: u64,
pub maxprot: u32,
pub initprot: u32,
pub nsects: u32,
pub flags: u32,
}

/// One `section_64` inside a segment command.
#[derive(Clone, Copy, Debug)]
pub struct Section64 {
pub sectname: [u8; 16],
pub segname: [u8; 16],
pub addr: u64,
pub size: u64,
pub offset: u32,
pub align: u32,
pub reloff: u32,
pub nreloc: u32,
pub flags: u32,
}

/// One dylib load command: `LC_LOAD_DYLIB`, its weak variant, a re-export, an upward link, or
/// the image's own install name.
#[derive(Clone, Copy, Debug)]
pub struct Dylib {
pub cmd: u32,
pub name_off: u32,
pub name_len: u32,
pub current_version: u32,
pub compatibility_version: u32,
}

/// One `LC_BUILD_VERSION` command.
#[derive(Clone, Copy, Debug)]
pub struct BuildVersion {
pub platform: u32,
pub minos: u32,
pub sdk: u32,
pub ntools: u32,
}

/// The `LC_SYMTAB` fields.
#[derive(Clone, Copy, Debug)]
pub struct Symtab {
pub symoff: u32,
pub nsyms: u32,
pub stroff: u32,
pub strsize: u32,
}

/// The `LC_DYSYMTAB` fields a strip or a signing pass must update.
#[derive(Clone, Copy, Debug)]
pub struct Dysymtab {
pub ilocalsym: u32,
pub nlocalsym: u32,
pub iextdefsym: u32,
pub nextdefsym: u32,
pub iundefsym: u32,
pub nundefsym: u32,
pub tocoff: u32,
pub ntoc: u32,
pub modtaboff: u32,
pub nmodtab: u32,
pub extrefsymoff: u32,
pub nextrefsyms: u32,
pub indirectsymoff: u32,
pub nindirectsyms: u32,
pub extreloff: u32,
pub nextrel: u32,
pub locreloff: u32,
pub nlocrel: u32,
}

/// A linkedit data range named by `LC_CODE_SIGNATURE` or `LC_DYLD_CHAINED_FIXUPS`, and the
/// load command that carries it. The command offset is what a writer patches, so the reader owns
/// it instead of every writer walking the load commands again.
#[derive(Clone, Copy, Debug)]
pub struct LinkeditData {
pub command_offset: u64,
pub dataoff: u32,
pub datasize: u32,
}

/// One 32-bit universal-binary slice.
#[derive(Clone, Copy, Debug)]
pub struct FatSlice {
pub cputype: u32,
pub cpusubtype: u32,
pub offset: u64,
pub size: u64,
pub align: u32,
}

/// The load-command region a header declares: `count` commands from `first` to `end`, the bound
/// the header's own `sizeofcmds` set. Every walk reads this one region, so no walk re-derives the
/// bound (or fails to) and there is no `0` offset standing in for "no region".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LoadCommands {
pub first: u64,
pub end: u64,
pub count: u32,
}
rt::shown_piece!(LoadCommands);
impl std::fmt::Display for LoadCommands {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "LoadCommands {{ first: {}, end: {}, count: {} }}", self.first, self.end, self.count)
}
}

/// A cursor over a [[LoadCommands]] region: one command per [[LoadCommandCursor.next]], advancing
/// only on success.
#[derive(Clone, Copy, Debug)]
pub struct LoadCommandCursor {
pub bounds: LoadCommands,
pub at: u64,
pub seen: u32,
}

/// One `load_command` header: its `cmd`, the file offset of that header, and its `cmdsize`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LoadCommand {
pub cmd: u32,
pub at: u64,
pub size: u32,
}
rt::shown_piece!(LoadCommand);
impl std::fmt::Display for LoadCommand {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "LoadCommand {{ cmd: {}, at: {}, size: {} }}", self.cmd, self.at, self.size)
}
}

/// One decoded Mach-O 64 image.
#[derive(Clone, Debug)]
pub struct Mach64File {
pub header: MachHeader,
pub slice_offset: u64,
pub slice_size: u64,
pub segments: Vec<Segment64>,
pub sections: Vec<Section64>,
pub dylibs: Vec<Dylib>,
pub dylib_names: Vec<u8>,
pub build: Option<BuildVersion>,
pub uuid: Option<[u8; 16]>,
/// Offset of the `LC_UUID` command whose 16-byte payload the compare ignores.
pub uuid_command: Option<u64>,
pub entryoff: Option<u64>,
pub symtab: Option<Symtab>,
pub dysymtab: Option<Dysymtab>,
pub code_signature: Option<LinkeditData>,
pub chained_fixups: Option<LinkeditData>,
/// Export-trie slice-relative `(dataoff, datasize)` recorded from `LC_DYLD_EXPORTS_TRIE` or
/// `LC_DYLD_INFO`/`LC_DYLD_INFO_ONLY` during [[parse_macho64_at]].
pub export_trie: Option<(u32, u32)>,
}

/// A byte range a reproducible compare ignores, and why.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoiseReason {
Uuid,
CodeSignature,
}
rt::shown_piece!(NoiseReason);
impl std::fmt::Display for NoiseReason {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
NoiseReason::Uuid => f.write_str("NoiseReason.Uuid"),
NoiseReason::CodeSignature => f.write_str("NoiseReason.CodeSignature"),
}
}
}

/// One half-open noise range, `[start, end)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NoiseRange {
pub start: u64,
pub end: u64,
pub reason: NoiseReason,
}
rt::shown_piece!(NoiseRange);
impl std::fmt::Display for NoiseRange {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "NoiseRange {{ start: {}, end: {}, reason: {} }}", self.start, self.end, self.reason)
}
}

/// Reads a fixed-width NUL-padded Mach-O name (`segname`, `sectname`).
pub fn macho_name(raw: &[u8]) -> Str {
let end: u64 = rt::bytes::find_byte(raw, 0, raw.len() as u64, 0);
rt::text::from_utf8_lossy(&raw[..end as usize])
}

/// Copies sixteen name bytes into a fixed array.
#[inline]
pub fn fixed16(raw: &[u8]) -> [u8; 16] {
let mut out: [u8; 16] = [0u8; 16];
if raw.len() >= 16 {
store_u64_le(&mut out, 0, load_u64_le(raw, 0));
store_u64_le(&mut out, 8, load_u64_le(raw, 8));
} else {
let mut i: u64 = 0;
while i < raw.len() as u64 {
out[i as usize] = raw[i as usize];
i += 1;
}
}
out
}

impl Segment64 {
/// A segment's NUL-trimmed name.
pub fn name(self) -> Str {
macho_name(&self.segname)
}
}

impl Section64 {
/// A section's NUL-trimmed name.
pub fn name(self) -> Str {
macho_name(&self.sectname)
}
}

impl Section64 {
/// Whether a section is executable (`S_ATTR_PURE_INSTRUCTIONS`).
pub fn executable(self) -> bool {
(self.flags & 0x8000_0000) != 0
}
}

impl Section64 {
/// A section's NUL-trimmed segment name.
pub fn segment_name(self) -> Str {
macho_name(&self.segname)
}
}

/// What a Mach-O file's leading magic word names. One classification answers every caller, so no
/// site spells the ordering rule that decides a universal container before a thin image.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MachMagic {
/// `MH_MAGIC_64`: one thin 64-bit image this reader parses.
Thin64,
/// `FAT_MAGIC`, `FAT_CIGAM`, `FAT_MAGIC_64` or `FAT_CIGAM_64`: a universal container.
Universal,
/// Neither: not an image this reader reads.
Other,
}
rt::shown_piece!(MachMagic);
impl std::fmt::Display for MachMagic {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
MachMagic::Thin64 => f.write_str("MachMagic.Thin64"),
MachMagic::Universal => f.write_str("MachMagic.Universal"),
MachMagic::Other => f.write_str("MachMagic.Other"),
}
}
}

/// A universal header: how many slice entries follow it, how wide one entry is, and whether its
/// fields are byte-swapped (`FAT_CIGAM*`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FatHeader {
pub slots: u32,
pub wide: bool,
pub swapped: bool,
}
rt::shown_piece!(FatHeader);
impl std::fmt::Display for FatHeader {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "FatHeader {{ slots: {}, wide: {}, swapped: {} }}", self.slots, self.wide, self.swapped)
}
}

/// What the first four bytes of `bytes` name. The universal forms are classified before
/// `MH_MAGIC_64`, which is what keeps `FatUnsupported` reachable in the signer and verifier.
pub fn mach_magic(bytes: &[u8]) -> MachMagic {
if matches!(fat_header(bytes), Some(_)) {
return MachMagic::Universal;
}
if u32_le(bytes, 0).unwrap_or(0) == MH_MAGIC_64 {
return MachMagic::Thin64;
}
MachMagic::Other
}

/// The universal header `bytes` starts with, or `.None` for a thin image. Both byte orders are
/// read, so a `FAT_CIGAM*` container is a universal container rather than a thin image whose
/// magic is broken.
pub fn fat_header(bytes: &[u8]) -> Option<FatHeader> {
if bytes.len() < 8 {
return None;
}
let be: u32 = u32_be(bytes, 0).unwrap_or(0);
let swapped: bool = be == FAT_CIGAM || be == FAT_CIGAM_64;
let magic: u32 = if swapped {
u32_le(bytes, 0).unwrap_or(0)
} else {
be
};
let wide: bool = magic == FAT_MAGIC_64;
if !wide && magic != FAT_MAGIC {
return None;
}
Some(FatHeader { slots: fat_u32(bytes, 4, swapped), wide, swapped })
}

/// One 32-bit universal header field, in the byte order its magic names.
pub(crate) fn fat_u32(bytes: &[u8], at: u64, swapped: bool) -> u32 {
if swapped {
return u32_le(bytes, at).unwrap_or(0);
}
u32_be(bytes, at).unwrap_or(0)
}

impl FatHeader {
/// The byte width of one universal slice entry: 32 for `FAT_MAGIC_64`, 20 for `FAT_MAGIC`.
pub(crate) fn stride(self) -> u64 {
if self.wide {
32
} else {
20
}
}
}

/// One universal slice word: 64-bit in a [[FAT_MAGIC_64]] table, 32-bit in a [[FAT_MAGIC]] one.
pub(crate) fn fat_word(bytes: &[u8], at: u64, header: FatHeader) -> u64 {
if !header.wide {
return fat_u32(bytes, at, header.swapped) as u64;
}
if header.swapped {
return u64_le(bytes, at).unwrap_or(0);
}
u64_be(bytes, at).unwrap_or(0)
}

/// Every universal slice in `bytes` (an empty list for a thin image). The one [[fat_header]]
/// decode answers the count, the entry stride and the byte order, so the 32-bit and 64-bit forms
/// share one loop instead of two near-identical ones.
pub fn fat_slices(bytes: &[u8]) -> Vec<FatSlice> {
let mut out: Vec<FatSlice> = Vec::new();
let header: FatHeader = match fat_header(bytes) { Some(v) => v, None => (return out) };
let stride: u64 = header.stride();
if header.slots as u64 > (bytes.len() as u64 - 8) / stride {
return out;
}
let count: u64 = if (header.slots as u64) < 1024 {
header.slots as u64
} else {
1024
};
for i in 0..count {
let at: u64 = 8 + i * stride;
let size_at: u64 = at + (if header.wide {
16
} else {
12
});
let align_at: u64 = at + (if header.wide {
24
} else {
16
});
out.push(FatSlice { cputype: fat_u32(bytes, at, header.swapped), cpusubtype: fat_u32(bytes, at + 4, header.swapped), offset: fat_word(bytes, at + 8, header), size: fat_word(bytes, size_at, header), align: fat_u32(bytes, align_at, header.swapped) });
}
out
}

/// Picks the slice whose `cputype` is `want`, or the first slice when `want` is absent. A thin
/// image answers its whole extent.
pub fn pick_slice(bytes: &[u8], want: u32) -> Option<(u64, u64)> {
let slices: Vec<FatSlice> = fat_slices(bytes);
if slices.is_empty() {
if matches!(mach_magic(bytes), MachMagic::Universal) {
return None;
}
return Some((0, bytes.len() as u64));
}
let header: FatHeader = match fat_header(bytes) { Some(v) => v, None => (return None) };
let table_end: u64 = 8 + header.slots as u64 * header.stride();
for j in 0..slices.len() as u64 {
let s: FatSlice = slices[j as usize];
if s.offset < table_end || s.offset > bytes.len() as u64 || s.size > bytes.len() as u64 - s.offset {
return None;
}
}
for j in 0..slices.len() as u64 {
let s: FatSlice = slices[j as usize];
if want == 0 || s.cputype == want {
return Some((s.offset, s.size));
}
}
None
}

/// The load-command region a header declares inside the slice `[off, off + size)`, or `.None`
/// when `sizeofcmds` runs past the slice.
pub(crate) fn load_commands_at(off: u64, size: u64, header: MachHeader) -> Option<LoadCommands> {
let commands: u64 = header.sizeofcmds as u64;
if size < MACH_HEADER_LEN || commands > size - MACH_HEADER_LEN {
return None;
}
let first: u64 = checked_add(off, MACH_HEADER_LEN)?;
let end: u64 = checked_add(first, commands)?;
Some(LoadCommands { first, end, count: header.ncmds })
}

/// The load-command region of a parsed image.
pub fn load_commands(file: &Mach64File) -> Option<LoadCommands> {
load_commands_at(file.slice_offset, file.slice_size, file.header)
}

impl LoadCommands {
/// A cursor at the region's first command.
pub fn cursor(self) -> LoadCommandCursor {
LoadCommandCursor { bounds: self, at: self.first, seen: 0 }
}
}

impl LoadCommandCursor {
/// Whether every command the header declared has been read.
pub fn done(self) -> bool {
self.seen >= self.bounds.count
}
}

impl LoadCommandCursor {
/// Whether the commands consumed exactly the declared region. Trailing or missing bytes answer
/// false, which is how an image whose `ncmds` and `sizeofcmds` disagree is refused.
pub fn exhausted(self) -> bool {
self.done() && self.at == self.bounds.end
}
}

impl LoadCommandCursor {
/// Reads the next load command, or answers `.None` when the region is malformed: fewer bytes than
/// `ncmds`, a `cmdsize` under its own 8-byte header or not a multiple of four, or a command that
/// runs past the region. A refusal leaves the cursor where it was.
pub fn next(&mut self, bytes: &[u8]) -> Option<LoadCommand> {
if self.done() {
return None;
}
let at: u64 = self.at;
if at > self.bounds.end || self.bounds.end - at < LC_PAYLOAD_OFF {
return None;
}
let cmd: u32 = u32_le(bytes, at + LC_CMD_OFF)?;
let size: u32 = u32_le(bytes, at + LC_CMDSIZE_OFF)?;
if size < 8 || size % 4 != 0 {
return None;
}
if size as u64 > self.bounds.end - at {
return None;
}
self.at = at + size as u64;
self.seen += 1;
Some(LoadCommand { cmd, at, size })
}
}

/// Parses the first (or only) Mach-O 64 slice.
pub fn parse_macho64(bytes: &[u8]) -> Option<Mach64File> {
let (off, size): (u64, u64) = pick_slice(bytes, 0)?;
parse_macho64_at(bytes, off, size)
}

/// Parses the Mach-O 64 image in `bytes[off .. off + size]`.
pub fn parse_macho64_at(bytes: &[u8], off: u64, size: u64) -> Option<Mach64File> {
parse_macho64_bounded(bytes, off, size, size)
}

pub(crate) fn parse_macho64_bounded(bytes: &[u8], off: u64, size: u64, image_size: u64) -> Option<Mach64File> {
if off > bytes.len() as u64 || size > bytes.len() as u64 - off || size < MACH_HEADER_LEN {
return None;
}
if u32_le(bytes, off)? != MH_MAGIC_64 {
return None;
}
let header: MachHeader = MachHeader { magic: MH_MAGIC_64, cputype: u32_le(bytes, off + 4)?, cpusubtype: u32_le(bytes, off + 8)?, filetype: u32_le(bytes, off + MH_FILETYPE_OFF)?, ncmds: u32_le(bytes, off + MH_NCMDS_OFF)?, sizeofcmds: u32_le(bytes, off + MH_SIZEOFCMDS_OFF)?, flags: u32_le(bytes, off + 24)?, reserved: u32_le(bytes, off + 28)? };
let bounds: LoadCommands = load_commands_at(off, size, header)?;
let mut cmds: LoadCommandCursor = bounds.cursor();
let mut segments: Vec<Segment64> = Vec::new();
let mut sections: Vec<Section64> = Vec::new();
let mut dylibs: Vec<Dylib> = Vec::new();
let mut dylib_names: Vec<u8> = Vec::new();
let mut build: Option<BuildVersion> = None;
let mut uuid: Option<[u8; 16]> = None;
let mut uuid_command: Option<u64> = None;
let mut entryoff: Option<u64> = None;
let mut symtab: Option<Symtab> = None;
let mut dysymtab: Option<Dysymtab> = None;
let mut code_signature: Option<LinkeditData> = None;
let mut chained_fixups: Option<LinkeditData> = None;
let mut seen_linkedit: bool = false;
let mut seen_exports_trie: Option<(u32, u32)> = None;
let mut seen_dyld_info: Option<(u32, u32)> = None;
while !cmds.done() {
let lc: LoadCommand = cmds.next(bytes)?;
let at: u64 = lc.at;
let cmd: u32 = lc.cmd;
let cmdsize: u32 = lc.size;
let body: u64 = at + LC_PAYLOAD_OFF;
if cmd == LC_SEGMENT_64 {
if cmdsize < 72 {
return None;
}
let segname: [u8; 16] = fixed16(span(bytes, at + SEGMENT64_SEGNAME_OFF, 16)?);
if rt::bytes::eq(&segname[..10], b"__LINKEDIT") && segname[10] == 0 {
if seen_linkedit {
return None;
}
seen_linkedit = true;
}
let nsects: u32 = load_u32_le(bytes, at + SEGMENT64_NSECTS_OFF);
if nsects as u64 > (cmdsize as u64 - 72) / SECTION64_LEN {
return None;
}
segments.push(Segment64 { command_offset: at, segname, vmaddr: load_u64_le(bytes, at + SEGMENT64_VMADDR_OFF), vmsize: load_u64_le(bytes, at + SEGMENT64_VMSIZE_OFF), fileoff: load_u64_le(bytes, at + SEGMENT64_FILEOFF_OFF), filesize: load_u64_le(bytes, at + SEGMENT64_FILESIZE_OFF), maxprot: load_u32_le(bytes, at + SEGMENT64_MAXPROT_OFF), initprot: load_u32_le(bytes, at + SEGMENT64_INITPROT_OFF), nsects, flags: load_u32_le(bytes, at + SEGMENT64_FLAGS_OFF) });
buf_reserve(&mut sections, nsects as u64);
let mut sat: u64 = body + 64;
let mut s: u32 = 0;
while s < nsects {
sections.push(Section64 { sectname: fixed16(&bytes[sat as usize..(sat + 16) as usize]), segname: fixed16(&bytes[(sat + 16) as usize..(sat + 32) as usize]), addr: load_u64_le(bytes, sat + SECTION64_ADDR_OFF), size: load_u64_le(bytes, sat + SECTION64_SIZE_OFF), offset: load_u32_le(bytes, sat + SECTION64_OFFSET_OFF), align: load_u32_le(bytes, sat + SECTION64_ALIGN_OFF), reloff: load_u32_le(bytes, sat + SECTION64_RELOFF_OFF), nreloc: load_u32_le(bytes, sat + SECTION64_NRELOC_OFF), flags: load_u32_le(bytes, sat + SECTION64_FLAGS_OFF) });
sat += SECTION64_LEN;
s += 1;
}
} else if cmd == LC_SYMTAB {
if cmdsize < 24 || matches!(symtab, Some(_)) {
return None;
}
symtab = Some(Symtab { symoff: u32_le(bytes, at + 8)?, nsyms: u32_le(bytes, at + 12)?, stroff: u32_le(bytes, at + 16)?, strsize: u32_le(bytes, at + 20)? });
} else if cmd == LC_DYSYMTAB {
if cmdsize < 80 || matches!(dysymtab, Some(_)) {
return None;
}
dysymtab = Some(Dysymtab { ilocalsym: u32_le(bytes, at + 8)?, nlocalsym: u32_le(bytes, at + 12)?, iextdefsym: u32_le(bytes, at + 16)?, nextdefsym: u32_le(bytes, at + 20)?, iundefsym: u32_le(bytes, at + 24)?, nundefsym: u32_le(bytes, at + 28)?, tocoff: u32_le(bytes, at + 32)?, ntoc: u32_le(bytes, at + 36)?, modtaboff: u32_le(bytes, at + 40)?, nmodtab: u32_le(bytes, at + 44)?, extrefsymoff: u32_le(bytes, at + 48)?, nextrefsyms: u32_le(bytes, at + 52)?, indirectsymoff: u32_le(bytes, at + 56)?, nindirectsyms: u32_le(bytes, at + 60)?, extreloff: u32_le(bytes, at + 64)?, nextrel: u32_le(bytes, at + 68)?, locreloff: u32_le(bytes, at + 72)?, nlocrel: u32_le(bytes, at + 76)? });
} else if cmd == LC_LOAD_DYLIB || cmd == LC_ID_DYLIB || cmd == LC_LOAD_WEAK_DYLIB || cmd == LC_REEXPORT_DYLIB || cmd == LC_LOAD_UPWARD_DYLIB || cmd == LC_LAZY_LOAD_DYLIB {
if cmdsize < 24 {
return None;
}
let name_off: u64 = u32_le(bytes, at + 8)? as u64;
if name_off < 24 || name_off >= cmdsize as u64 {
return None;
}
let cmd_end: u64 = at + cmdsize as u64;
let name_end: u64 = rt::bytes::find_byte(bytes, at + name_off, cmd_end, 0);
if name_end >= cmd_end {
return None;
}
let raw_nm = &bytes[(at + name_off) as usize..name_end as usize];
let slab_off: u64 = dylib_names.len() as u64;
if rt::bytes::is_ascii(raw_nm) || rt::bytes::is_valid_utf8(raw_nm) {
dylib_names.extend_from_slice(raw_nm);
} else {
rt::push_bytes(&mut dylib_names, rt::text::from_utf8_lossy(raw_nm).as_bytes());
}
let slab_len: u64 = dylib_names.len() as u64 - slab_off;
dylibs.push(Dylib {
cmd,
name_off: slab_off as u32,
name_len: slab_len as u32,
// dylib_command: name.offset at +8, then timestamp at +12, then the two
// packed versions. Reading +12 as a version reports 1970 as 0.0.0.
current_version: u32_le(bytes, at + 16)?,
compatibility_version: u32_le(bytes, at + 20)?
});
} else if cmd == LC_SUB_UMBRELLA || cmd == LC_SUB_LIBRARY {
if cmdsize < 12 {
return None;
}
let name_off: u64 = u32_le(bytes, at + 8)? as u64;
if name_off < 12 || name_off >= cmdsize as u64 {
return None;
}
let name_end: u64 = rt::bytes::find_byte(bytes, at + name_off, at + cmdsize as u64, 0);
if name_end >= at + cmdsize as u64 {
return None;
}
} else if cmd == LC_BUILD_VERSION {
if cmdsize < 24 {
return None;
}
let ntools: u32 = u32_le(bytes, at + 20)?;
if ntools as u64 > (cmdsize as u64 - 24) / 8 {
return None;
}
build = Some(BuildVersion { platform: u32_le(bytes, at + 8)?, minos: u32_le(bytes, at + 12)?, sdk: u32_le(bytes, at + 16)?, ntools });
} else if cmd == LC_UUID {
if cmdsize < 24 || matches!(uuid, Some(_)) {
return None;
}
let raw = span(bytes, at + LC_PAYLOAD_OFF, 16)?;
let mut id: [u8; 16] = [0u8; 16];
let mut i: u64 = 0;
while i < 16 {
id[i as usize] = raw[i as usize];
i += 1;
}
uuid = Some(id);
uuid_command = Some(at);
} else if cmd == LC_MAIN {
if cmdsize < 24 || matches!(entryoff, Some(_)) {
return None;
}
entryoff = Some(u64_le(bytes, at + LC_PAYLOAD_OFF)?);
} else if cmd == LC_CODE_SIGNATURE {
if cmdsize < 16 || matches!(code_signature, Some(_)) {
return None;
}
code_signature = Some(LinkeditData { command_offset: at, dataoff: u32_le(bytes, at + LINKEDIT_DATA_DATAOFF_OFF)?, datasize: u32_le(bytes, at + LINKEDIT_DATA_DATASIZE_OFF)? });
} else if cmd == LC_DYLD_EXPORTS_TRIE {
if cmdsize < 16 || matches!(seen_exports_trie, Some(_)) {
return None;
}
let trie_off: u32 = u32_le(bytes, at + LINKEDIT_DATA_DATAOFF_OFF)?;
let trie_size: u32 = u32_le(bytes, at + LINKEDIT_DATA_DATASIZE_OFF)?;
// Reject duplicate non-zero export ranges and any zero-size `LC_DYLD_EXPORTS_TRIE`
// coexisting with `LC_DYLD_INFO*` (avoids falling back across disagreeing commands).
if let Some(inf) = seen_dyld_info && (trie_size == 0 || inf.1 != 0) {
return None;
}
seen_exports_trie = Some((trie_off, trie_size));
} else if cmd == LC_DYLD_INFO || cmd == LC_DYLD_INFO_ONLY {
if (cmdsize as u64) < DYLD_INFO_LEN || matches!(seen_dyld_info, Some(_)) {
return None;
}
let export_off: u32 = u32_le(bytes, at + DYLD_INFO_EXPORT_OFF)?;
let export_size: u32 = u32_le(bytes, at + DYLD_INFO_EXPORT_SIZE_OFF)?;
if let Some(t) = seen_exports_trie && (t.1 == 0 || export_size != 0) {
return None;
}
seen_dyld_info = Some((export_off, export_size));
} else if cmd == LC_DYLD_CHAINED_FIXUPS {
if cmdsize < 16 || matches!(chained_fixups, Some(_)) {
return None;
}
chained_fixups = Some(LinkeditData { command_offset: at, dataoff: u32_le(bytes, at + LINKEDIT_DATA_DATAOFF_OFF)?, datasize: u32_le(bytes, at + LINKEDIT_DATA_DATASIZE_OFF)? });
}
}
if !cmds.exhausted() {
return None;
}
let export_trie: Option<(u32, u32)> = match (seen_exports_trie, seen_dyld_info) {
(Some(t), Some(inf)) => {
if inf.0 as u64 > image_size {
return None;
}
Some(t)
},
(Some(t), None) => Some(t),
(None, Some(inf)) => Some(inf),
(None, None) => None,
};
Some(Mach64File { header, slice_offset: off, slice_size: size, segments, sections, dylibs, dylib_names, build, uuid, uuid_command, entryoff, symtab, dysymtab, code_signature, chained_fixups, export_trie })
}

/// Writes a `linkedit_data_command`'s `dataoff` and `datasize` at the command the parse recorded,
/// so a signer never re-walks the load commands it just parsed.
pub fn patch_linkedit_data(bytes: &mut Bytes, command_offset: u64, dataoff: u32, datasize: u32) {
store_u32_le(bytes, command_offset + LINKEDIT_DATA_DATAOFF_OFF, dataoff);
store_u32_le(bytes, command_offset + LINKEDIT_DATA_DATASIZE_OFF, datasize);
}

/// Writes an `LC_SEGMENT_64`'s `filesize` and `vmsize`: the two sizes appending a signature grows.
pub fn patch_segment64_sizes(bytes: &mut Bytes, command_offset: u64, filesize: u64, vmsize: u64) {
store_u64_le(bytes, command_offset + SEGMENT64_FILESIZE_OFF, filesize);
store_u64_le(bytes, command_offset + SEGMENT64_VMSIZE_OFF, vmsize);
}

/// The first segment named `name` (`"__TEXT"`, `"__LINKEDIT"`).
pub fn segment_by_name(file: &Mach64File, name: &str) -> Option<Segment64> {
let mut i: u64 = 0;
while i < file.segments.len() as u64 {
let seg: Segment64 = file.segments[i as usize];
if seg.name() == *name {
return Some(seg);
}
i += 1;
}
None
}

/// The first section whose `segname` and `sectname` both match.
pub fn section_by_name(file: &Mach64File, segname: &str, sectname: &str) -> Option<Section64> {
let mut i: u64 = 0;
while i < file.sections.len() as u64 {
let s: Section64 = file.sections[i as usize];
if s.segment_name() == *segname && s.name() == *sectname {
return Some(s);
}
i += 1;
}
None
}

/// Every library the image links, excluding its own `LC_ID_DYLIB` install name.
pub fn linked_dylibs(file: &Mach64File) -> Vec<Str> {
let mut out: Vec<Str> = Vec::new();
let mut i: u64 = 0;
while i < file.dylibs.len() as u64 {
let d: Dylib = file.dylibs[i as usize];
if d.cmd != LC_ID_DYLIB {
out.push(dylib_name(file, d));
}
i += 1;
}
out
}

/// The image's unique `LC_ID_DYLIB` install name, or `.None` when absent or duplicated.
pub fn install_name(file: &Mach64File) -> Option<Str> {
let mut found: Option<Dylib> = None;
let mut i: u64 = 0;
while i < file.dylibs.len() as u64 {
let d: Dylib = file.dylibs[i as usize];
if d.cmd == LC_ID_DYLIB {
if matches!(found, Some(_)) {
return None;
}
found = Some(d);
}
i += 1;
}
let dylib: Dylib = found?;
Some(dylib_name(file, dylib))
}

/// Every `MH_DYLIB`-style exported (defined external) symbol name in `LC_SYMTAB`, in table order.
/// Keeps only `N_ABS`, `N_INDR`, and `N_SECT` entries with `N_EXT` set and both `N_STAB` and
/// `N_PEXT` clear; excludes debug (`N_STAB`), private-external (`N_PEXT`), local (`!N_EXT`),
/// undefined (`N_UNDF`, including `MH_OBJECT` common symbols with non-zero `n_value`),
/// prebound-undefined (`N_PBUD`), and reserved `N_TYPE` tags (`0x04`, `0x06`, `0x08`). Per
/// `<mach-o/nlist.h>`, `n_strx == 0` yields `""` without reading `strtab[0]`. Answers `.None` when
/// `LC_SYMTAB` is absent, either table overflows or leaves the parsed slice, a kept entry's
/// non-zero string offset is out of range or lacks a NUL terminator inside the string table, or
/// cumulative decoded symbol bytes exceed the bounded string-table output budget (at least 4 MiB,
/// scaling linearly with `strsize`).
pub fn defined_external_symbols(bytes: &[u8], file: &Mach64File) -> Option<Vec<Str>> {
let slice = span(bytes, file.slice_offset, file.slice_size)?;
let symtab: Symtab = file.symtab?;
let symoff: u64 = symtab.symoff as u64;
let nsyms: u64 = symtab.nsyms as u64;
if nsyms > slice.len() as u64 / NLIST64_LEN {
return None;
}
let syms = span(slice, symoff, nsyms * NLIST64_LEN)?;
let strtab = span(slice, symtab.stroff as u64, symtab.strsize as u64)?;
let mut out: Vec<Str> = Vec::new();
let mut cur = rt::Reader::new(strtab);
let out_budget = symbol_output_budget(strtab.len() as u64, SYMTAB_OUTPUT_FACTOR);
let mut total_bytes: u64 = 0;
let mut i: u64 = 0;
while i < nsyms {
let entry: u64 = i * NLIST64_LEN;
let n_type: u8 = syms[(entry + NLIST64_TYPE_OFF) as usize];
let tag: u8 = n_type & N_TYPE;
if (n_type & N_STAB) == 0 && (n_type & N_EXT) != 0 && (n_type & N_PEXT) == 0 && (tag == N_ABS || tag == N_INDR || tag == N_SECT) {
let strx: u64 = u32_le(syms, entry + NLIST64_STRX_OFF)? as u64;
if strx == 0 {
out.push(Str::new());
} else {
if strx >= strtab.len() as u64 || matches!(cur.seek(strx), None) {
return None;
}
let avail = strtab.len() as u64 - strx;
let rem = out_budget - total_bytes;
let cap = if rem < avail {
rem + 1
} else {
avail
};
let sym = read_cstr(&mut cur, cap)?;
if sym.len() as u64 > rem {
return None;
}
total_bytes += sym.len() as u64;
out.push(sym);
}
}
i += 1;
}
Some(out)
}

/// Every symbol name in `LC_DYLD_EXPORTS_TRIE` or `LC_DYLD_INFO`/`LC_DYLD_INFO_ONLY` (in DFS
/// order), or an empty list when neither command carries a non-zero export trie. Reads the range
/// recorded during [[parse_macho64_at]] without re-walking load commands, and answers `.None` on
/// out-of-range offsets, malformed or truncated entries, unknown/conflicting terminal flags,
/// cycles, shared DAG nodes, tries whose cumulative scanned terminal and edge bytes exceed the
/// trie size, or tries exceeding the cumulative decoded output-byte budget (at least 4 MiB, scaling
/// linearly with the trie size).
pub fn dyld_exported_symbols(bytes: &[u8], file: &Mach64File) -> Option<Vec<Str>> {
let slice = span(bytes, file.slice_offset, file.slice_size)?;
let trie = match file.export_trie {
Some(range) => span(slice, range.0 as u64, range.1 as u64)?,
None => &slice[..0],
};
if trie.is_empty() {
return Some(Vec::new());
}
let mut out: Vec<Str> = if trie.len() >= 256 {
Vec::with_capacity((trie.len() as u64 / 16).min(4096) as usize)
} else {
Vec::new()
};
let out_budget = symbol_output_budget(trie.len() as u64, EXPORT_TRIE_OUTPUT_FACTOR);
if !walk_export_trie(trie, out_budget, &mut out) {
return None;
}
Some(out)
}

#[inline(always)]
pub(crate) fn valid_export_terminal(term: &[u8]) -> bool {
let mut cur = rt::Reader::new(term);
let flags: u64 = match read_uleb128(&mut cur) { Some(v) => v, None => (return false) };
if (flags & (0xFFFF_FFFF_FFFF_FFFF - EXPORT_SYMBOL_FLAGS_KNOWN_MASK)) != 0 {
return false;
}
if (flags & EXPORT_SYMBOL_FLAGS_KIND_MASK) == EXPORT_SYMBOL_FLAGS_KIND_RESERVED {
return false;
}
let is_reexport: bool = (flags & EXPORT_SYMBOL_FLAGS_REEXPORT) != 0;
let is_stub_and_resolver: bool = (flags & EXPORT_SYMBOL_FLAGS_STUB_AND_RESOLVER) != 0;
if is_reexport && is_stub_and_resolver {
return false;
}
// A re-export cannot carry a static resolver.
if is_reexport && (flags & EXPORT_SYMBOL_FLAGS_STATIC_RESOLVER) != 0 {
return false;
}
if is_reexport {
let _: u64 = match read_uleb128(&mut cur) { Some(v) => v, None => (return false) };
let rem_at: u64 = cur.pos();
return rem_at < term.len() as u64 && rt::bytes::find_byte(term, rem_at, term.len() as u64, 0) == term.len() as u64 - 1;
}
let _: u64 = match read_uleb128(&mut cur) { Some(v) => v, None => (return false) };
if is_stub_and_resolver {
let _: u64 = match read_uleb128(&mut cur) { Some(v) => v, None => (return false) };
}
cur.is_empty()
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct ExportTrieFrame {
pub(crate) cursor: u64,
pub(crate) remaining: u8,
pub(crate) saved_prefix: u64,
}

pub(crate) fn walk_export_trie(trie: &[u8], out_budget: u64, out: &mut Vec<Str>) -> bool {
// A Mach-O export trie is a strict prefix tree: marking each visited node offset in a bitset
// rejects cycles and shared DAG nodes in O(1) and bounds total visits to `trie.len()`. Walking
// iteratively avoids call-stack limits on deep valid tries.
let mut seen_bits: Vec<u8> = vec![0u8; (((trie.len() as u64 - 1) >> 3) + 1) as usize];
let mut prefix: Vec<u8> = Vec::with_capacity(256);
let mut stack: Vec<ExportTrieFrame> = Vec::new();
let mut out_bytes: u64 = 0;
let mut scanned: u64 = 0;
let mut next_off: u64 = 0;
loop {
if next_off >= trie.len() as u64 {
return false;
}
let bi = next_off >> 3;
let mask = 1u8 << (next_off & 7) as u8;
let cur_b = seen_bits[bi as usize];
if (cur_b & mask) != 0 {
return false;
}
seen_bits[bi as usize] = cur_b | mask;
let mut cur = rt::Reader::new(trie);
let _ = cur.seek(next_off);
let terminal_size = match read_uleb128(&mut cur) { Some(v) => v, None => return false };
if terminal_size > 0 {
if terminal_size > trie.len() as u64 - scanned {
return false;
}
scanned += terminal_size;
let term_bytes = match span(trie, cur.pos(), terminal_size) { Some(v) => v, None => return false };
if !valid_export_terminal(term_bytes) {
return false;
}
let _ = cur.skip(terminal_size);
let rem_out = out_budget - out_bytes;
if prefix.len() as u64 > rem_out {
return false;
}
let sym = rt::text::from_utf8_lossy(&prefix);
if sym.len() as u64 > rem_out {
return false;
}
out_bytes += sym.len() as u64;
out.push(sym);
}
let child_count = match cur.u8() { Some(v) => v, None => return false };
if child_count > 0 {
stack.push(ExportTrieFrame { cursor: cur.pos(), remaining: child_count, saved_prefix: prefix.len() as u64 });
}
if stack.is_empty() {
return true;
}
let last = stack.len() as u64 - 1;
let frame = stack[last as usize];
prefix.truncate(frame.saved_prefix as usize);
let avail = trie.len() as u64 - frame.cursor;
let rem_scan = trie.len() as u64 - scanned;
let stop = if rem_scan < avail {
frame.cursor + rem_scan
} else {
trie.len() as u64
};
let edge_end = rt::bytes::find_byte(trie, frame.cursor, stop, 0);
if edge_end >= stop {
return false;
}
let edge_len = edge_end - frame.cursor;
scanned += edge_len + 1;
// Apple ld can emit empty-label edges; seen_bits and scanned still bound cycles and work.
if matches!(cur.seek(edge_end + 1), None) {
return false;
}
let child_off = match read_uleb128(&mut cur) { Some(v) => v, None => return false };
if child_off >= trie.len() as u64 || edge_len > trie.len() as u64 - frame.saved_prefix {
return false;
}
if frame.remaining == 1 {
stack.truncate(last as usize);
} else {
stack[last as usize] = ExportTrieFrame { cursor: cur.pos(), remaining: frame.remaining - 1, saved_prefix: frame.saved_prefix };
}
prefix.extend_from_slice(&trie[frame.cursor as usize..edge_end as usize]);
next_off = child_off;
}
}

/// The name of one dylib command, read from the name slab.
pub fn dylib_name(file: &Mach64File, d: Dylib) -> Str {
let off: u64 = d.name_off as u64;
let len: u64 = d.name_len as u64;
if off > file.dylib_names.len() as u64 || len > file.dylib_names.len() as u64 - off {
return Str::new();
}
rt::text::from_utf8_lossy(&(&file.dylib_names)[off as usize..(off + len) as usize])
}

/// Every linked library that is not `/usr/lib/libSystem.B.dylib`, so an empty list is the point of
/// the macOS release gate.
pub fn non_system_dylibs(file: &Mach64File) -> Vec<Str> {
let mut out: Vec<Str> = Vec::new();
let mut i: u64 = 0;
while i < file.dylibs.len() as u64 {
let d: Dylib = file.dylibs[i as usize];
let name: Str = dylib_name(file, d);
if d.cmd != LC_ID_DYLIB && name != "/usr/lib/libSystem.B.dylib" {
out.push(name);
}
i += 1;
}
out
}

/// A packed `xxxx.yy.zz` version's three components.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Version {
pub major: u64,
pub minor: u64,
pub patch: u64,
}
rt::shown_piece!(Version);
impl std::fmt::Display for Version {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "Version {{ major: {}, minor: {}, patch: {} }}", self.major, self.minor, self.patch)
}
}

/// Splits a Mach-O packed version word into its components.
pub fn decode_version(v: u32) -> Version {
Version { major: (v >> 16) as u64, minor: ((v >> 8) & 0xFF) as u64, patch: (v & 0xFF) as u64 }
}

/// Whether the image declares macOS 15.0 or newer (the floor `link_exec` emits).
pub fn builds_for_macos_15(file: &Mach64File) -> bool {
match file.build {
Some(b) => b.platform == PLATFORM_MACOS && b.minos >= 0x000F_0000,
None => false,
}
}

/// The noise ranges a byte-for-byte compare of two links of one source must ignore: the 16-byte
/// `LC_UUID` payload and the whole `LC_CODE_SIGNATURE` blob.
pub fn noise_ranges(bytes: &[u8], file: &Mach64File) -> Vec<NoiseRange> {
// Both ranges come from the parse: the UUID command offset and the linkedit data range it
// recorded. No second load-command walk can disagree with what the reader saw.
let mut out: Vec<NoiseRange> = Vec::new();
if let Some(at) = file.uuid_command {
if let Some(start) = checked_add(at, LC_PAYLOAD_OFF) {
if start <= bytes.len() as u64 && 16 <= bytes.len() as u64 - start {
out.push(NoiseRange { start, end: start + 16, reason: NoiseReason::Uuid });
}
}
}
if let Some(sig) = file.code_signature {
// Linkedit offsets are relative to the slice, so check `file.slice_size` before mapping
// to `slice_offset + dataoff` so a malformed FAT slice cannot spill into another slice.
let dataoff: u64 = sig.dataoff as u64;
let datasize: u64 = sig.datasize as u64;
if dataoff <= file.slice_size && datasize <= file.slice_size - dataoff {
if let Some(start) = checked_add(file.slice_offset, dataoff) {
if start <= bytes.len() as u64 && datasize <= bytes.len() as u64 - start && datasize > 0 {
out.push(NoiseRange { start, end: start + datasize, reason: NoiseReason::CodeSignature });
}
}
}
}
out
}

/// Answers a copy of `image` with every [[NoiseRange]] zeroed, so two links compare equal.
pub fn stabilize_image(image: &Vec<u8>, file: &Mach64File) -> Vec<u8> {
let ranges: Vec<NoiseRange> = noise_ranges(image, file);
let mut out: Vec<u8> = rt::clone_vec(image);
let view = &mut out[..];
let mut i: u64 = 0;
while i < ranges.len() as u64 {
let r: NoiseRange = ranges[i as usize];
let mut at: u64 = r.start;
while at < r.end && at < view.len() as u64 {
view[at as usize] = 0;
at += 1;
}
i += 1;
}
out
}
