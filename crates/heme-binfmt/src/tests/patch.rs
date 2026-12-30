//! `pkg/binfmt/patch_tests.blood`.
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
use crate::tests_pe_rva::*;
#[allow(unused_imports)]
use crate::tests_x86_isa_scan::*;

/// A 0x340-byte ELF64 `ET_EXEC`: one executable `PT_LOAD` (`0x0..0x180`) holding `.text` at
/// `0x100`, one writable `PT_LOAD` (`0x200..0x340`), a `.symtab` naming `answer` at `0x100`, and
/// the `.strtab`/`.shstrtab` tables the readers walk. `.text` is 0x40 bytes so a window can sit
/// inside the segment but outside the section.
pub fn patch_elf_fixture() -> Vec<u8> {
let mut s: Vec<u8> = Vec::with_capacity(0x340);
push_zeros(&mut s, 0x340);
let _ = patch_bytes(&mut s, 0, b"\x7fELF\x02\x01\x01\x00");
let _ = patch_u16_le(&mut s, 16, ET_EXEC);
let _ = patch_u16_le(&mut s, 18, EM_X86_64);
let _ = patch_u32_le(&mut s, 20, 1);
let _ = patch_u64_le(&mut s, 24, 0x100);
let _ = patch_u64_le(&mut s, 32, 0x40);
let _ = patch_u64_le(&mut s, 40, 0x200);
let _ = patch_u16_le(&mut s, 52, 64);
let _ = patch_u16_le(&mut s, 54, 56);
let _ = patch_u16_le(&mut s, 56, 2);
let _ = patch_u16_le(&mut s, 58, 64);
let _ = patch_u16_le(&mut s, 60, 5);
let _ = patch_u16_le(&mut s, 62, 4);
put_phdr(&mut s, 0x40, PT_LOAD, 5, 0, 0, 0x180, 0x180, 0x1000);
put_phdr(&mut s, 0x78, PT_LOAD, 6, 0x1C8, 0x1C8, 0x38, 0x38, 0x1000);
// `mov eax, 42; ret`: the six bytes a caller patches to `mov eax, 99; ret`.
let _ = patch_bytes(&mut s, 0x100, b"\xb8\x2a\x00\x00\x00\xc3");
// `.symtab`: one global function `answer` at 0x100, 0x40 bytes long.
let _ = patch_u32_le(&mut s, 0x180, 1);
let _ = patch_u8(&mut s, 0x184, 0x12);
let _ = patch_u16_le(&mut s, 0x186, 1);
let _ = patch_u64_le(&mut s, 0x188, 0x100);
let _ = patch_u64_le(&mut s, 0x190, 0x40);
let _ = patch_bytes(&mut s, 0x198, b"\x00answer\x00");
let _ = patch_bytes(&mut s, 0x1A1, b"\x00.text\x00.symtab\x00.strtab\x00.shstrtab\x00");
pe_section(&mut s, 0x240, 1, 1, 0x6, 0x100, 0x100, 0x40, 0, 0, 16, 0);
pe_section(&mut s, 0x280, 7, 2, 0, 0, 0x180, 24, 3, 1, 8, 24);
pe_section(&mut s, 0x2C0, 15, 3, 0, 0, 0x198, 9, 0, 0, 1, 0);
pe_section(&mut s, 0x300, 23, 3, 0, 0, 0x1A1, 33, 0, 0, 1, 0);
s
}

/// Writes one 64-byte `Elf64_Shdr`.
pub fn pe_section(s: &mut Vec<u8>, at: u64, name: u32, sh_type: u32, flags: u64, addr: u64, offset: u64, size: u64, link: u32, info: u32, align: u64, entsize: u64) {
let _ = patch_u32_le(s, at, name);
let _ = patch_u32_le(s, at + 4, sh_type);
let _ = patch_u64_le(s, at + 8, flags);
let _ = patch_u64_le(s, at + 16, addr);
let _ = patch_u64_le(s, at + 24, offset);
let _ = patch_u64_le(s, at + 32, size);
let _ = patch_u32_le(s, at + 40, link);
let _ = patch_u32_le(s, at + 44, info);
let _ = patch_u64_le(s, at + 48, align);
let _ = patch_u64_le(s, at + 56, entsize);
}

/// Writes one `segment_command_64` and its sections' commands.
pub fn pm_segment(s: &mut Vec<u8>, at: u64, name: &str, vmaddr: u64, vmsize: u64, fileoff: u64, filesize: u64, nsects: u32) {
put_cmd(s, at, LC_SEGMENT_64, (72 + nsects as u64 * 80) as u32);
pm_set_bytes(s, at + 8, name);
let _ = patch_u64_le(s, at + 24, vmaddr);
let _ = patch_u64_le(s, at + 32, vmsize);
let _ = patch_u64_le(s, at + 40, fileoff);
let _ = patch_u64_le(s, at + 48, filesize);
let _ = patch_u32_le(s, at + 56, 7);
let _ = patch_u32_le(s, at + 60, 5);
let _ = patch_u32_le(s, at + 64, nsects);
}

/// Writes one 80-byte `section_64`.
pub fn pm_section(s: &mut Vec<u8>, at: u64, sectname: &str, segname: &str, addr: u64, size: u64, offset: u32, flags: u32) {
pm_set_bytes(s, at, sectname);
pm_set_bytes(s, at + 16, segname);
let _ = patch_u64_le(s, at + 32, addr);
let _ = patch_u64_le(s, at + 40, size);
let _ = patch_u32_le(s, at + 48, offset);
let _ = patch_u32_le(s, at + 52, 4);
let _ = patch_u32_le(s, at + 64, flags);
}

/// Overwrites `text` into a sink at `at` (a fixed-width NUL-padded name).
pub fn pm_set_bytes(s: &mut Vec<u8>, at: u64, text: &str) {
let bytes: Vec<u8> = text.as_bytes().to_vec();
assert!(patch_bytes(s, at, &bytes));
}

/// Overwrites one byte of an owned fixture.
pub fn pm_set_u8(v: &mut Vec<u8>, at: u64, x: u8) {
assert!(at < v.len() as u64);
v[at as usize] = x;
}

/// Overwrites a little-endian `u32` of an owned fixture.
pub fn pm_set_u32_le(v: &mut Vec<u8>, at: u64, x: u32) {
pm_set_u8(v, at, x as u8);
pm_set_u8(v, at + 1, (x >> 8) as u8);
pm_set_u8(v, at + 2, (x >> 16) as u8);
pm_set_u8(v, at + 3, (x >> 24) as u8);
}

/// Overwrites a little-endian `u16` of an owned fixture.
pub fn pm_set_u16_le(v: &mut Vec<u8>, at: u64, x: u16) {
pm_set_u8(v, at, x as u8);
pm_set_u8(v, at + 1, (x >> 8) as u8);
}

/// Overwrites a little-endian `u64` of an owned fixture.
pub fn pm_set_u64_le(v: &mut Vec<u8>, at: u64, x: u64) {
pm_set_u8(v, at, x as u8);
pm_set_u8(v, at + 1, (x >> 8) as u8);
pm_set_u8(v, at + 2, (x >> 16) as u8);
pm_set_u8(v, at + 3, (x >> 24) as u8);
pm_set_u8(v, at + 4, (x >> 32) as u8);
pm_set_u8(v, at + 5, (x >> 40) as u8);
pm_set_u8(v, at + 6, (x >> 48) as u8);
pm_set_u8(v, at + 7, (x >> 56) as u8);
}

/// Overwrites a big-endian `u32` of an owned fixture.
pub fn pm_set_u32_be(v: &mut Vec<u8>, at: u64, x: u32) {
pm_set_u8(v, at, (x >> 24) as u8);
pm_set_u8(v, at + 1, (x >> 16) as u8);
pm_set_u8(v, at + 2, (x >> 8) as u8);
pm_set_u8(v, at + 3, x as u8);
}

/// Overwrites a big-endian `u64` of an owned fixture.
pub fn pm_set_u64_be(v: &mut Vec<u8>, at: u64, x: u64) {
pm_set_u8(v, at, (x >> 56) as u8);
pm_set_u8(v, at + 1, (x >> 48) as u8);
pm_set_u8(v, at + 2, (x >> 40) as u8);
pm_set_u8(v, at + 3, (x >> 32) as u8);
pm_set_u8(v, at + 4, (x >> 24) as u8);
pm_set_u8(v, at + 5, (x >> 16) as u8);
pm_set_u8(v, at + 6, (x >> 8) as u8);
pm_set_u8(v, at + 7, x as u8);
}

/// A Mach-O 64 executable: `__TEXT` `0x0..0x5000` with `__TEXT,__text` covering the 4 KiB pages 3
/// and 4 (`0x3000..0x5000`), `__LINKEDIT` starting at `0x5000`, and (unless `with_signature` is
/// false) an `LC_CODE_SIGNATURE` placeholder at `0x6000..0x6010` that `sign_adhoc` replaces. Six
/// code pages precede `0x6000`, so page 3 is a real interval rather than page 0.
pub fn patch_macho_fixture(with_signature: bool) -> Vec<u8> {
let total: u64 = if with_signature {
0x6010
} else {
0x6000
};
let mut s: Vec<u8> = Vec::with_capacity(total as usize);
push_zeros(&mut s, total);
let _ = patch_u32_le(&mut s, 0, MH_MAGIC_64);
let _ = patch_u32_le(&mut s, 4, CPU_TYPE_ARM64);
let _ = patch_u32_le(&mut s, 12, MH_EXECUTE);
let sig_cmd: u64 = 456;
let ncmds: u32 = if with_signature {
9
} else {
8
};
let cmds: u64 = if with_signature {
sig_cmd + 16
} else {
sig_cmd
};
let _ = patch_u32_le(&mut s, 16, ncmds);
let _ = patch_u32_le(&mut s, 20, cmds as u32);
let _ = patch_u32_le(&mut s, 24, 0x0020_0085);
let mut at: u64 = 32;
pm_segment(&mut s, at, "__TEXT", 0x1_0000_0000, 0x8000, 0, 0x5000, 1);
pm_section(&mut s, at + 72, "__text", "__TEXT", 0x1_0000_3000, 0x2000, 0x3000, 0x8000_0400);
at += 152;
pm_segment(&mut s, at, "__LINKEDIT", 0x1_0000_8000, 0x4000, 0x5000, total - 0x5000, 0);
at += 72;
put_cmd(&mut s, at, LC_LOAD_DYLIB, 56);
let _ = patch_u32_le(&mut s, at + 8, 24);
let _ = patch_u32_le(&mut s, at + 16, 0x0001_0000);
let _ = patch_u32_le(&mut s, at + 20, 0x0001_0000);
pm_set_bytes(&mut s, at + 24, "/usr/lib/libSystem.B.dylib");
at += 56;
put_cmd(&mut s, at, LC_BUILD_VERSION, 24);
let _ = patch_u32_le(&mut s, at + 8, PLATFORM_MACOS);
let _ = patch_u32_le(&mut s, at + 12, 0x000F_0000);
let _ = patch_u32_le(&mut s, at + 16, 0x000F_0000);
at += 24;
put_cmd(&mut s, at, LC_UUID, 24);
let mut k: u64 = 0;
while k < 16 {
let _ = patch_u8(&mut s, at + 8 + k, 0xAB);
k += 1;
}
at += 24;
put_cmd(&mut s, at, LC_MAIN, 24);
let _ = patch_u64_le(&mut s, at + 8, 0x3000);
at += 24;
put_cmd(&mut s, at, LC_SYMTAB, 24);
let _ = patch_u32_le(&mut s, at + 8, 0x5000);
let _ = patch_u32_le(&mut s, at + 16, 0x5000);
at += 24;
put_cmd(&mut s, at, LC_DYSYMTAB, 80);
at += 80;
if with_signature {
put_cmd(&mut s, at, LC_CODE_SIGNATURE, 16);
let _ = patch_u32_le(&mut s, at + 8, 0x6000);
let _ = patch_u32_le(&mut s, at + 12, 16);
let _ = patch_u32_be(&mut s, 0x6000, CS_SUPERBLOB_MAGIC);
at += 16;
}
let _ = at;
s
}

/// Parses the ELF fixture or fails the test.
pub fn patch_elf_parsed(bytes: &[u8]) -> Result<Elf64File, TestError> {
Ok(match parse_elf64(bytes) { Some(v) => v, None => (return Err(TestError::Bad)) })
}

/// Parses the Mach-O fixture or fails the test.
pub fn patch_macho_parsed(bytes: &[u8]) -> Result<Mach64File, TestError> {
Ok(match parse_macho64(bytes) { Some(v) => v, None => (return Err(TestError::Bad)) })
}

/// The receipt of a successful patch, or a test failure.
pub(crate) fn patch_ok<T>(got: Result<T, PatchError>) -> Result<T, TestError> {
match got {
Ok(receipt) => Ok(receipt),
Err(_) => Err(TestError::Bad),
}
}

/// Asserts a patch is refused with exactly `want`.
pub(crate) fn expect_patch_err<T>(got: &Result<T, PatchError>, want: PatchError) {
match got {
Ok(_) => { assert!(false); },
Err(err) => { assert!(*err == want); },
}
}

/// The signing parts of a thin image, derived from the one parse every caller shares.
pub(crate) fn pm_parts(image: &[u8]) -> Result<SignatureParts, TestError> {
let file: Mach64File = match parse_macho64(image) { Some(v) => v, None => (return Err(TestError::Bad)) };
Ok(match signature_parts(&file) { Some(v) => v, None => (return Err(TestError::Bad)) })
}

/// The ad-hoc directory a signed fixture carries, or a test failure.
pub(crate) fn pm_dir(image: &[u8], parts: SignatureParts) -> Result<CodeDirectoryRef, TestError> {
Ok(match read_code_directory(image, parts) { Ok(v) => v, Err(_) => (return Err(TestError::Bad)) })
}

/// Whether the one decoder refuses the directory those bytes describe.
pub(crate) fn read_code_directory_errors(image: &[u8], parts: SignatureParts) -> bool {
let refused: Option<CodeDirectoryError> = match 'try_2: {
let _ = match read_code_directory(image, parts) { Ok(v) => v, Err(e) => break 'try_2 Err(e) };
Ok(None)
} { Ok(v) => v, Err(e) => Some(e), };
matches!(refused, Some(_))
}

/// The six `CodeDirectory` slot bytes for pages `first..first + count` of a signed fixture.
pub fn pm_slots(image: &[u8], dir: CodeDirectoryRef, first: u64, count: u64) -> Vec<u8> {
let start: u64 = dir.file_off + dir.hash_offset + first * CS_HASH_SIZE as u64;
let stop: u64 = start + count * CS_HASH_SIZE as u64;
(&image[start as usize..stop as usize]).to_vec()
}

// ---------------------------------------------------------------------------------------------
// patch.blood (ELF64)
// ---------------------------------------------------------------------------------------------
/// A six-byte `mov eax, 42; ret` becomes `mov eax, 99; ret` in place, and both header tables are
/// byte-identical afterwards: a code patch moves no structural byte.
#[test]
fn patch_elf64_rewrites_code_inside_text_and_leaves_both_header_tables_intact() {
rt::testing::check(|| {
let mut image: Vec<u8> = patch_elf_fixture();
assert_eq!(image.len() as u64, 0x340);
let file: Elf64File = patch_elf_parsed(&image)?;
let ph_end: u64 = file.ehdr.e_phoff + file.ehdr.e_phnum as u64 * 56;
let ph_before: [u8; 32] = rt::crypto::sha256(&(&image)[file.ehdr.e_phoff as usize..ph_end as usize]);
let sh_before: [u8; 32] = rt::crypto::sha256(&(&image)[0x200..0x340]);
let receipt: ElfPatchReceipt = patch_ok(patch_elf64_image(&mut image, &patch_plan_checked(0x100, b"\xb8\x2a\x00\x00\x00\xc3", b"\xb8\x63\x00\x00\x00\xc3")))?;
assert_eq!(receipt.file_offset, 0x100);
assert_eq!(receipt.len, 6);
assert_eq!(receipt.segment_offset, 0);
assert_eq!(receipt.segment_filesz, 0x180);
assert_eq!(receipt.pages_touched, 1);
assert!(&(&image)[0x100..0x106] == b"\xb8\x63\x00\x00\x00\xc3");
assert!(&rt::crypto::sha256(&(&image)[file.ehdr.e_phoff as usize..ph_end as usize]) == &ph_before);
assert!(&rt::crypto::sha256(&(&image)[0x200..0x340]) == &sh_before);
let _ = patch_elf_parsed(&image)?;
Ok(())
});
}

/// A plan with no pre-image overwrites blindly, and a pre-image that names different bytes is a
/// refusal that leaves the image exactly as it was.
#[test]
fn patch_elf64_refuses_a_stale_pre_image_and_writes_nothing_on_a_refusal() {
rt::testing::check(|| {
let mut image: Vec<u8> = patch_elf_fixture();
expect_patch_err(&patch_elf64_image(&mut image, &patch_plan_checked(0x100, b"\x00\x00", b"\x01\x02")), PatchError::PreimageMismatch(0x100));
assert_eq!((&image)[0x100], 0xB8);
let receipt: ElfPatchReceipt = patch_ok(patch_elf64_image(&mut image, &patch_plan(0x102, b"\x7f\x7f")))?;
assert!(&(&image)[0x100..0x106] == b"\xb8\x2a\x7f\x7f\x00\xc3");
assert_eq!(receipt.len, 2);
Ok(())
});
}

/// Every window outside executable `.text` refuses with the fact that failed: past EOF, inside the
/// program header table, inside the writable segment, inside the executable segment but past
/// `.text`, a non-ELF image and a non-executable ELF type.
#[test]
fn patch_elf64_refuses_every_window_that_is_not_executable_text() {
rt::testing::check(|| {
let mut image: Vec<u8> = patch_elf_fixture();
match patch_elf64_image(&mut image, &patch_plan(0x340, b"\x00")) {
Err(PatchError::OutOfBounds { .. }) => { assert!(true); },
Err(_) => { assert!(false); },
Ok(_) => { assert!(false); },
}
expect_patch_err(&patch_elf64_image(&mut image, &patch_plan(0x40, b"\x00\x00\x00\x00")), PatchError::OverlapsHeaderTable(0x40));
expect_patch_err(&patch_elf64_image(&mut image, &patch_plan(0x1D0, b"\x00")), PatchError::OutsideExecutableSegment(0x1D0));
expect_patch_err(&patch_elf64_image(&mut image, &patch_plan(0x145, b"\x00")), PatchError::OutsideTextSection(0x145));
expect_patch_err(&patch_elf64_image(&mut image, &patch_plan(0x13E, b"\x00\x00\x00")), PatchError::OutsideTextSection(0x13E));
expect_patch_err(&patch_elf64_image(&mut image, &patch_plan(0x100, b"")), PatchError::EmptyPatch);
expect_patch_err(&patch_elf64_image(&mut image, &patch_plan_checked(0x100, b"\x00", b"\x01\x02")), PatchError::LengthMismatch { old_len: 1, new_len: 2 });
let mut junk: Vec<u8> = b"not a 64-bit little-endian ELF image".to_vec();
expect_patch_err(&patch_elf64_image(&mut junk, &patch_plan(0, b"\x00")), PatchError::NotElf64);
let mut relocatable: Vec<u8> = patch_elf_fixture();
pm_set_u32_le(&mut relocatable, 16, 1);
expect_patch_err(&patch_elf64_image(&mut relocatable, &patch_plan(0x100, b"\x90")), PatchError::UnsupportedElf);
Ok(())
});
}

/// `.symtab` names `answer` at its virtual address, and the reader translates that address to the
/// file offset a patch writes; a name no table holds answers `None`.
#[test]
fn patch_elf64_finds_a_function_by_name_through_symtab() {
rt::testing::check(|| {
let image: Vec<u8> = patch_elf_fixture();
let file: Elf64File = patch_elf_parsed(&image)?;
let answer: Elf64SymbolAt = match elf64_find_symbol(&image, &file, "answer") { Some(v) => v, None => (return Err(TestError::Bad.into())) };
assert_eq!(answer.vaddr, 0x100);
assert_eq!(answer.file_offset, 0x100);
assert_eq!(answer.size, 0x40);
assert!(matches!(elf64_find_symbol(&image, &file, "missing"), None));
let mangled: Elf64SymbolAt = match elf64_find_mangled_symbol(&image, &file, "answ") { Some(v) => v, None => (return Err(TestError::Bad.into())) };
assert_eq!(mangled.vaddr, 0x100);
assert!(matches!(elf64_find_mangled_symbol(&image, &file, "nowhere"), None));
let patch_point: Elf64SymbolAt = match elf64_find_symbol(&image, &file, "answer") { Some(v) => v, None => (return Err(TestError::Bad.into())) };
let mut patched: Vec<u8> = rt::clone_vec(&image);
let _ = patch_ok(patch_elf64_image(&mut patched, &patch_plan_checked(patch_point.file_offset, b"\xb8\x2a\x00\x00\x00\xc3", b"\xb8\x63\x00\x00\x00\xc3")))?;
assert!(&(&patched)[0x100..0x102] == b"\xb8\x63");
Ok(())
});
}

// ---------------------------------------------------------------------------------------------
// patch.blood (Mach-O 64 and the incremental CodeDirectory)
// ---------------------------------------------------------------------------------------------
/// One 4-byte edit inside page 3 re-hashes exactly slot 3: the other five slots are untouched,
/// the verifier accepts the image, and a byte flipped behind the directory's back is caught first,
/// so the test proves the re-hash is what restored validity.
#[test]
fn patch_macho64_rehashes_exactly_the_one_dirty_page_and_keeps_the_image_valid() {
rt::testing::check(|| {
let signed: SignedImage = match sign_adhoc(patch_macho_fixture(true), "com.example.tool") { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
let parts: SignatureParts = pm_parts(&signed.image)?;
let dir: CodeDirectoryRef = pm_dir(&signed.image, parts)?;
let slots_before: Vec<u8> = pm_slots(&signed.image, dir, 0, dir.n_code);
let mut stale: Vec<u8> = rt::clone_vec(&signed.image);
pm_set_u8(&mut stale, 0x3010, 0xFF);
let caught: Option<VerifyError> = match 'try_3: {
let _ = match verify_adhoc(&stale) { Ok(v) => v, Err(e) => break 'try_3 Err(e) };
Ok(None)
} { Ok(v) => v, Err(e) => Some(e), };
assert!(caught == Some(VerifyError::BadHash(3)));
let image_len: u64 = signed.image.len() as u64;
let mut image: Vec<u8> = signed.image;
let receipt: MachPatchReceipt = patch_ok(patch_macho64_image(&mut image, &patch_plan_checked(0x3010, b"\x00\x00\x00\x00", b"\x01\x02\x03\x04")))?;
assert_eq!(receipt.file_offset, 0x3010);
assert_eq!(receipt.len, 4);
assert_eq!(receipt.section_offset, 0x3000);
assert_eq!(receipt.first_page, 3);
assert_eq!(receipt.pages_rehashed, 1);
assert_eq!(receipt.first_slot_offset, dir.file_off + dir.hash_offset + 3 * 32);
assert_eq!(receipt.image_len, image_len);
assert!(&(&image)[0x3010..0x3014] == b"\x01\x02\x03\x04");
let slots_after: Vec<u8> = pm_slots(&image, dir, 0, dir.n_code);
assert!(&(&slots_after)[..96] == &(&slots_before)[..96]);
assert!(&(&slots_after)[128..192] == &(&slots_before)[128..192]);
assert!(!(&(&slots_after)[96..128] == &(&slots_before)[96..128]));
let verified: VerifiedSignature = match verify_adhoc(&image) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
assert_eq!(verified.pages, 6);
assert_eq!(verified.code_limit, 0x6000);
Ok(())
});
}

/// The incremental update is not an approximation: a full `sign_adhoc` pass over the patched
/// image produces a byte-identical image, `LC_CODE_SIGNATURE` blob included, while the same pass
/// over the unpatched image produces a different blob — so the equality is not vacuous.
#[test]
fn patch_macho64_verify_cd_parity() {
rt::testing::check(|| {
let original: SignedImage = match sign_adhoc(patch_macho_fixture(true), "com.example.incremental") { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
let pristine_sig: Vec<u8> = code_signature_bytes(&original.image).unwrap_or_else(|| b"").to_vec();
let mut image: Vec<u8> = original.image;
let _receipt: MachPatchReceipt = patch_ok(patch_macho64_image(&mut image, &patch_plan_checked(0x3010, b"\x00\x00\x00\x00", b"\xde\xad\xbe\xef")))?;
let incremental_sig: Vec<u8> = code_signature_bytes(&image).unwrap_or_else(|| b"").to_vec();
let incremental_image: Vec<u8> = rt::clone_vec(&image);
assert!(!incremental_sig.is_empty());
assert!(!(&incremental_sig == &pristine_sig));
let fresh: SignedImage = match sign_adhoc(image, "com.example.incremental") { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
let full_sig = code_signature_bytes(&fresh.image).unwrap_or_else(|| b"");
assert!(full_sig == &incremental_sig);
assert!(&fresh.image == &incremental_image);
let verified: VerifiedSignature = match verify_adhoc(&fresh.image) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
assert_eq!(verified.pages, 6);
Ok(())
});
}

/// A window straddling the 0x4000 boundary dirties two pages, and both slots are recomputed:
/// `pages_rehashed` counts work, not files.
#[test]
fn patch_macho64_rehashes_both_pages_a_straddling_window_dirties() {
rt::testing::check(|| {
let signed: SignedImage = match sign_adhoc(patch_macho_fixture(true), "com.example.tool") { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
let mut image: Vec<u8> = signed.image;
let receipt: MachPatchReceipt = patch_ok(patch_macho64_image(&mut image, &patch_plan_checked(0x3FFE, b"\x00\x00\x00\x00", b"\x11\x22\x33\x44")))?;
assert_eq!(receipt.first_page, 3);
assert_eq!(receipt.pages_rehashed, 2);
assert!(&(&image)[0x3FFE..0x4002] == b"\x11\x22\x33\x44");
let _ = match verify_adhoc(&image) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
Ok(())
});
}

/// Every refusal names the fact: an unsigned image, a window outside `__text` on either side, a
/// stale pre-image, a window past EOF, an empty replacement, a mismatched pre-image, a universal
/// container and a non-Mach-O buffer.
#[test]
fn patch_macho64_refuses_unsigned_untexted_and_mismatched_windows() {
rt::testing::check(|| {
let unsigned: Vec<u8> = patch_macho_fixture(false);
let mut bare: Vec<u8> = unsigned;
expect_patch_err(&patch_macho64_image(&mut bare, &patch_plan(0x3010, b"\x00\x00\x00\x00")), PatchError::NoCodeSignature);
let signed: SignedImage = match sign_adhoc(patch_macho_fixture(true), "com.example.tool") { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
let mut image: Vec<u8> = signed.image;
expect_patch_err(&patch_macho64_image(&mut image, &patch_plan(0x2900, b"\x00")), PatchError::OutsideMachText(0x2900));
expect_patch_err(&patch_macho64_image(&mut image, &patch_plan(0x4FFE, b"\x00\x00\x00\x00")), PatchError::OutsideMachText(0x4FFE));
expect_patch_err(&patch_macho64_image(&mut image, &patch_plan_checked(0x3010, b"\xAA\xBB", b"\xCC\xDD")), PatchError::PreimageMismatch(0x3010));
let end: u64 = image.len() as u64;
expect_patch_err(&patch_macho64_image(&mut image, &patch_plan(end - 2, b"\x00\x00\x00\x00")), PatchError::OutOfBounds { at: end - 2, len: 4, image_len: end });
expect_patch_err(&patch_macho64_image(&mut image, &patch_plan(0x3010, b"")), PatchError::EmptyPatch);
expect_patch_err(&patch_macho64_image(&mut image, &patch_plan_checked(0x3010, b"\x00\x00", b"\x01\x02\x03")), PatchError::LengthMismatch { old_len: 2, new_len: 3 });
assert_eq!((&image)[0x3010], 0);
let mut universal: Vec<u8> = patch_macho_fixture(true);
pm_set_u8(&mut universal, 0, 0xCA);
pm_set_u8(&mut universal, 1, 0xFE);
pm_set_u8(&mut universal, 2, 0xBA);
pm_set_u8(&mut universal, 3, 0xBE);
expect_patch_err(&patch_macho64_image(&mut universal, &patch_plan(0x3010, b"\x00")), PatchError::FatUnsupported);
let mut junk: Vec<u8> = b"not a Mach-O 64 image".to_vec();
expect_patch_err(&patch_macho64_image(&mut junk, &patch_plan(0, b"\x00")), PatchError::NotMachO64);
assert!(matches!(code_signature_bytes(&junk), None));
Ok(())
});
}

/// A directory that is not exactly one ad-hoc SHA-256 4 KiB `CS_CodeDirectory` is refused before
/// any byte is written, so a re-hash can never target a slot that is not there.
#[test]
fn patch_macho64_refuses_a_mutated_codedirectory() {
rt::testing::check(|| {
let signed: SignedImage = match sign_adhoc(patch_macho_fixture(true), "com.example.tool") { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
let parts: SignatureParts = pm_parts(&signed.image)?;
let dir: CodeDirectoryRef = pm_dir(&signed.image, parts)?;
let mut image: Vec<u8> = rt::clone_vec(&signed.image);
// The version word is big-endian `0x00020400`; changing its last byte leaves a version this
// writer never produced, so the incremental updater must refuse rather than guess.
pm_set_u8(&mut image, dir.file_off + 11, 0x01);
expect_patch_err(&patch_macho64_image(&mut image, &patch_plan(0x3010, b"\x00\x00\x00\x00")), PatchError::BadCodeDirectory);
let mut page_size: Vec<u8> = rt::clone_vec(&signed.image);
pm_set_u8(&mut page_size, dir.file_off + 39, 14);
expect_patch_err(&patch_macho64_image(&mut page_size, &patch_plan(0x3010, b"\x00\x00\x00\x00")), PatchError::BadCodeDirectory);
let reread: CodeDirectoryRef = match read_code_directory(&signed.image, parts) { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
assert!(reread == dir);
Ok(())
});
}

// ---------------------------------------------------------------------------------------------
// Hardening: fixed header guards, untrusted offsets and CodeDirectory strictness
// ---------------------------------------------------------------------------------------------
/// A stripped ELF names no section table, so nothing but the fixed 64-byte header guard stands
/// between a plan and the image's own `Elf64_Ehdr`: the window is refused and not one byte moves.
/// A section-table size the reader does not understand would empty `shdrs` and skip the `.text`
/// check, so it is refused as unsupported instead of silently widening what a patch may touch.
#[test]
fn patch_elf64_refuses_the_fixed_header_and_a_malformed_section_header_size() {
rt::testing::check(|| {
let mut stripped: Vec<u8> = patch_elf_fixture();
pm_set_u64_le(&mut stripped, 40, 0);
pm_set_u16_le(&mut stripped, 58, 0);
pm_set_u16_le(&mut stripped, 60, 0);
let before: Vec<u8> = rt::clone_vec(&stripped);
expect_patch_err(&patch_elf64_image(&mut stripped, &patch_plan(0x8, b"\xAA\xAA\xAA\xAA\xAA\xAA\xAA\xAA")), PatchError::OverlapsHeaderTable(0));
assert!(&stripped == &before);
assert_eq!((&stripped)[0x8], 0);
let mut broken: Vec<u8> = patch_elf_fixture();
pm_set_u16_le(&mut broken, 58, 32);
expect_patch_err(&patch_elf64_image(&mut broken, &patch_plan(0x145, b"\x90")), PatchError::NotElf64);
assert_eq!((&broken)[0x145], 0);
Ok(())
});
}

/// An unreadable, `SHT_NOBITS`, unterminated, or out-of-range `.shstrtab` must fail closed
/// instead of hiding `.text` and letting a patch write outside it.
#[test]
fn patch_elf64_refuses_malformed_shstrtab_instead_of_skipping_the_text_check() {
rt::testing::check(|| {
let mut oob: Vec<u8> = patch_elf_fixture();
pm_set_u64_le(&mut oob, 0x320, 0x9000);
expect_patch_err(&patch_elf64_image(&mut oob, &patch_plan(0x145, b"\x90")), PatchError::UnsupportedElf);
assert_eq!((&oob)[0x145], 0);
let mut nobits: Vec<u8> = patch_elf_fixture();
pm_set_u32_le(&mut nobits, 0x304, SHT_NOBITS);
expect_patch_err(&patch_elf64_image(&mut nobits, &patch_plan(0x145, b"\x90")), PatchError::UnsupportedElf);
assert_eq!((&nobits)[0x145], 0);
let mut cut: Vec<u8> = patch_elf_fixture();
pm_set_u64_le(&mut cut, 0x320, 6);
expect_patch_err(&patch_elf64_image(&mut cut, &patch_plan(0x145, b"\x90")), PatchError::UnsupportedElf);
assert_eq!((&cut)[0x145], 0);
let mut bad_name: Vec<u8> = patch_elf_fixture();
pm_set_u32_le(&mut bad_name, 0x240, 33);
expect_patch_err(&patch_elf64_image(&mut bad_name, &patch_plan(0x145, b"\x90")), PatchError::UnsupportedElf);
assert_eq!((&bad_name)[0x145], 0);
let mut bad_ndx: Vec<u8> = patch_elf_fixture();
pm_set_u16_le(&mut bad_ndx, 62, 5);
expect_patch_err(&patch_elf64_image(&mut bad_ndx, &patch_plan(0x145, b"\x90")), PatchError::UnsupportedElf);
assert_eq!((&bad_ndx)[0x145], 0);
// Valid `.shstrtab` with `.text` renamed to `.code` (no `.text` section) still patches.
let mut no_text: Vec<u8> = patch_elf_fixture();
let code: &[u8] = b"code";
let mut i: u64 = 0;
while i < 4 {
pm_set_u8(&mut no_text, 0x1A3 + i, code[i as usize]);
i += 1;
}
assert!(matches!(patch_elf64_image(&mut no_text, &patch_plan(0x145, b"\x90")), Ok(_)));
assert_eq!((&no_text)[0x145], 0x90);
Ok(())
});
}

/// A SuperBlob whose `cd_off` points past its own length is refused as a bad directory: the
/// subtraction that sizes the CodeDirectory span can never wrap, so untrusted bytes answer `Err`
/// rather than trapping the process.
#[test]
fn patch_macho64_refuses_an_untrusted_codedirectory_offset_without_trapping() {
rt::testing::check(|| {
let signed: SignedImage = match sign_adhoc(patch_macho_fixture(true), "com.example.tool") { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
let parts: SignatureParts = pm_parts(&signed.image)?;
let mut image: Vec<u8> = signed.image;
pm_set_u32_be(&mut image, parts.dataoff + 16, 0xFFFF_FFFF);
expect_patch_err(&patch_macho64_image(&mut image, &patch_plan(0x3010, b"\x00\x00\x00\x00")), PatchError::BadCodeDirectory);
assert_eq!((&image)[0x3010], 0);
Ok(())
});
}

/// An incremental re-hash can keep only one ad-hoc CodeDirectory honest: a second blob (a CMS
/// signature or an alternate directory) would go stale, and `scatterOffset`/`codeLimit64` move
/// the slot or the covered range the updater assumes. Each is refused before a byte is written.
#[test]
fn patch_macho64_refuses_a_multi_blob_or_extended_codedirectory() {
rt::testing::check(|| {
let signed: SignedImage = match sign_adhoc(patch_macho_fixture(true), "com.example.tool") { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
let parts: SignatureParts = pm_parts(&signed.image)?;
let dir: CodeDirectoryRef = pm_dir(&signed.image, parts)?;
let mut two_blobs: Vec<u8> = rt::clone_vec(&signed.image);
pm_set_u32_be(&mut two_blobs, parts.dataoff + 8, 2);
assert!(read_code_directory_errors(&two_blobs, parts));
expect_patch_err(&patch_macho64_image(&mut two_blobs, &patch_plan(0x3010, b"\x00\x00\x00\x00")), PatchError::BadCodeDirectory);
assert_eq!((&two_blobs)[0x3010], 0);
let mut scattered: Vec<u8> = rt::clone_vec(&signed.image);
pm_set_u32_be(&mut scattered, dir.file_off + 44, 1);
assert!(read_code_directory_errors(&scattered, parts));
expect_patch_err(&patch_macho64_image(&mut scattered, &patch_plan(0x3010, b"\x00\x00\x00\x00")), PatchError::BadCodeDirectory);
assert_eq!((&scattered)[0x3010], 0);
let mut limit64: Vec<u8> = rt::clone_vec(&signed.image);
pm_set_u64_be(&mut limit64, dir.file_off + 56, 1);
assert!(read_code_directory_errors(&limit64, parts));
expect_patch_err(&patch_macho64_image(&mut limit64, &patch_plan(0x3010, b"\x00\x00\x00\x00")), PatchError::BadCodeDirectory);
assert_eq!((&limit64)[0x3010], 0);
Ok(())
});
}

#[test]
fn patch_preimage_ok_and_macho_text_window_reject_inverted_end_at_without_trapping() {
rt::testing::check(|| {
assert!(!patch_preimage_ok(b"0123456789abcdef", 8, 4, b"a"));
let signed: SignedImage = match sign_adhoc(patch_macho_fixture(true), "com.example.tool") { Ok(v) => v, Err(_) => (return Err(TestError::Bad.into())) };
let view = &signed.image[..];
let file: Mach64File = match parse_macho64(view) { Some(v) => v, None => (return Err(TestError::Bad.into())) };
let parts: SignatureParts = pm_parts(view)?;
let sec: Section64 = match section_by_name(&file, "__TEXT", "__text") { Some(v) => v, None => (return Err(TestError::Bad.into())) };
let sec_off: u64 = sec.offset as u64;
assert!(matches!(macho_text_window(&file, sec_off + 8, sec_off + 4, parts), Err(PatchError::OutsideMachText(..))));
Ok(())
});
}
