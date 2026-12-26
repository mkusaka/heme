//! The tests of Blood's `pkg/binfmt` that exercise the readers ported here, one for one. A test
//! that also covers a writer, scanner or signer keeps only the assertions about these readers;
//! docs/tools/hbench.md lists them.
use super::elf64::*;
use super::macho64::{self, *};
use super::*;

fn set(b: &mut [u8], at: usize, v: &[u8]) {
    b[at..at + v.len()].copy_from_slice(v);
}
fn set16(b: &mut [u8], at: usize, v: u16) {
    set(b, at, &v.to_le_bytes());
}
fn set32(b: &mut [u8], at: usize, v: u32) {
    set(b, at, &v.to_le_bytes());
}
fn set64(b: &mut [u8], at: usize, v: u64) {
    set(b, at, &v.to_le_bytes());
}
fn with(b: &[u8], change: impl FnOnce(&mut [u8])) -> Vec<u8> {
    let mut b = b.to_vec();
    change(&mut b);
    b
}

/// An image with a program header table, a dynamic table and eight sections. `extended` moves the
/// section count and the string table index into section 0.
fn elf_fixture(extended: bool) -> Vec<u8> {
    let mut b = vec![0u8; 0x600];
    set(&mut b, 0, b"\x7fELF\x02\x01\x01");
    set16(&mut b, 16, ET_DYN);
    set16(&mut b, 18, EM_X86_64);
    set32(&mut b, 20, 1);
    set64(&mut b, 24, 0x40_0140);
    set64(&mut b, 32, 64);
    set64(&mut b, 40, 0x400);
    for (at, v) in [(52, 64), (54, 56), (56, 4), (58, 64)] {
        set16(&mut b, at, v);
    }
    set16(&mut b, 60, if extended { 0 } else { 8 });
    set16(&mut b, 62, if extended { 0xFFFF } else { 7 });
    // type, flags, offset, size
    for (i, (kind, flags, off, size)) in [
        (1, 5, 0, 0x600),
        (PT_INTERP, 4, 0x120, 29),
        (PT_DYNAMIC, 6, 0x180, 96),
        (4, 4, 0x2C0, 32),
    ]
    .into_iter()
    .enumerate()
    {
        let at = 64 + i * 56;
        set32(&mut b, at, kind);
        set32(&mut b, at + 4, flags);
        set64(&mut b, at + 8, off);
        set64(&mut b, at + 16, 0x40_0000 + off);
        set64(&mut b, at + 32, size);
        set64(&mut b, at + 40, size);
    }
    set(&mut b, 0x120, b"/lib64/ld-linux-x86-64.so.2");
    set(&mut b, 0x200, b"\0libc.so.6\0GLIBC_2.34\0GLIBC_2.2.5\0");
    let mut names = vec![0u8];
    let mut name = |s: &str| {
        let at = names.len() as u32;
        names.extend(s.as_bytes());
        names.push(0);
        at
    };
    // type, flags, offset, size, link
    let sections = [
        (name(".text"), 1, 6, 0x140, 0x40, 0),
        (name(".dynstr"), 3, 2, 0x200, 0x40, 0),
        (name(".gnu.version_r"), 0x6FFF_FFFE, 2, 0x280, 0x30, 2),
        (name(".note.gnu.property"), 7, 2, 0x2C0, 0x20, 0),
        (
            name(".llvm.dependent_libraries"),
            0x6FFF_4C04,
            0,
            0x300,
            20,
            0,
        ),
        (name(".dynamic"), SHT_DYNAMIC, 2, 0x180, 0x60, 2),
        (name(".shstrtab"), 3, 0, 0x380, 0, 0),
    ];
    set(&mut b, 0x380, &names);
    if extended {
        set64(&mut b, 0x400 + 32, 8);
        set32(&mut b, 0x400 + 40, 7);
        set32(&mut b, 0x400 + 44, 4);
    }
    for (i, (name, kind, flags, off, size, link)) in sections.into_iter().enumerate() {
        let at = 0x440 + i * 64;
        set32(&mut b, at, name);
        set32(&mut b, at + 4, kind);
        set64(&mut b, at + 8, flags);
        set64(&mut b, at + 24, off);
        set64(&mut b, at + 32, size);
        set32(&mut b, at + 40, link);
    }
    set64(&mut b, 0x5C0 + 32, names.len() as u64);
    b
}

/// `count` empty section headers, counted through section 0.
fn elf_wide_section_fixture(count: usize) -> Vec<u8> {
    let mut b = vec![0u8; 64 + count * 64];
    set(&mut b, 0, b"\x7fELF\x02\x01\x01");
    set64(&mut b, 40, 64);
    set16(&mut b, 54, 56);
    set16(&mut b, 58, 64);
    set64(&mut b, 64 + 32, count as u64);
    b
}

#[test]
fn endian_reads_every_width_and_refuses_a_short_buffer() {
    let b = [1, 2, 3, 4, 5, 6, 7, 8];
    assert_eq!(u16_le(&b, 0), Some(0x0201));
    assert_eq!(u32_le(&b, 0), Some(0x0403_0201));
    assert_eq!(u64_le(&b, 0), Some(0x0807_0605_0403_0201));
    assert_eq!(u16_le(&b, 7), None);
    assert_eq!(u32_le(&b, 5), None);
    assert_eq!(u64_le(&b, 1), None);
    assert_eq!(u16_le(&b, 8), None);
    assert_eq!(span(&b, 6, 2), Some(&[7, 8][..]));
    assert_eq!(span(&b, 7, 2), None);
    assert_eq!(cstr(b"ab\0cd", 0, 5).as_deref(), Some("ab"));
}

#[test]
fn elf64_reads_its_header_program_headers_sections_and_interpreter() {
    let b = elf_fixture(false);
    let f = elf64::parse(&b).unwrap();
    assert_eq!((f.ehdr.e_type, f.ehdr.e_machine), (ET_DYN, EM_X86_64));
    assert_eq!((f.ehdr.e_shnum, f.ehdr.e_shstrndx), (8, 7));
    assert_eq!((f.phdrs.len(), f.shdrs.len()), (4, 8));
    let i = f.find_phdr(PT_INTERP).unwrap();
    assert_eq!(
        cstr(&b, i.p_offset, i.p_filesz).as_deref(),
        Some("/lib64/ld-linux-x86-64.so.2")
    );
    assert_eq!(f.section_name(&b, 1).as_deref(), Some(".text"));
    assert_eq!(f.section_name(&b, 3).as_deref(), Some(".gnu.version_r"));
    assert_eq!(f.section_name(&b, 6).as_deref(), Some(".dynamic"));
    assert_eq!(f.section_bytes(&b, 1), Some(&b[0x140..0x180]));
    assert!(f.find_phdr(PT_DYNAMIC).is_some());
}

#[test]
fn elf64_honours_extended_section_count_and_shn_xindex() {
    let b = elf_fixture(true);
    let f = elf64::parse(&b).unwrap();
    assert_eq!(
        (f.ehdr.e_shnum, f.shdrs.len(), f.ehdr.e_shstrndx),
        (8, 8, 7)
    );
    assert_eq!(
        f.section_name(&b, 5).as_deref(),
        Some(".llvm.dependent_libraries")
    );
}

#[test]
fn elf64_keeps_a_section_count_wider_than_u16_and_never_aliases_e_shnum_to_sh_info() {
    let b = elf_wide_section_fixture(65_537);
    let f = elf64::parse(&b).unwrap();
    assert_eq!((f.ehdr.e_shnum, f.shdrs.len()), (65_537, 65_537));
    // 0xFFFF sections are 0xFFFF sections; section 0's sh_info has nothing to do with them.
    let b = with(&b, |b| {
        set16(b, 60, 0xFFFF);
        set32(b, 64 + 44, 3);
    });
    let f = elf64::parse(&b).unwrap();
    assert_eq!((f.ehdr.e_shnum, f.shdrs.len()), (65_535, 65_535));
    let b = with(&elf_fixture(true), |b| set32(b, 0x400 + 40, 0x1_0007));
    let f = elf64::parse(&b).unwrap();
    assert_eq!(f.ehdr.e_shstrndx, 0x1_0007);
    assert_eq!(f.section_name(&b, 1), None);
}

#[test]
fn elf64_refuses_a_wrong_magic_and_every_truncated_prefix() {
    assert!(elf64::parse(b"not an elf").is_none());
    let b = elf_fixture(false);
    for cut in [0, 1, 4, 16, 63, 64, 100, 0x400, 0x480] {
        assert!(elf64::parse(&b[..cut]).is_none(), "{cut}");
    }
}

#[test]
fn elf64_refuses_overflowing_header_fields() {
    let b = elf_fixture(false);
    let refused = |b: Vec<u8>| assert!(elf64::parse(&b).is_none());
    refused(with(&b, |b| set64(b, 40, u64::MAX)));
    refused(with(&b, |b| {
        set16(b, 60, 0xFFFF);
        set64(b, 40, 0x5F0);
    }));
    refused(with(&b, |b| set64(b, 32, 0xFFFF_FFFF_FFFF_FFF0)));
}

#[test]
fn elf64_refuses_offsets_that_overflow_a_64_bit_addition() {
    // The section-name string table sits at the top of the address space.
    let at = 0x400 + 7 * 64 + 24;
    let b = with(&elf_fixture(false), |b| set64(b, at, u64::MAX));
    let f = elf64::parse(&b).unwrap();
    assert_eq!(f.section_name(&b, 1), None);
}

#[test]
fn elf64_rejects_zero_offsets_with_nonzero_count_and_undersized_entry_sizes() {
    let b = elf_fixture(false);
    assert!(elf64::parse(&b).is_some());
    let refused = |b: Vec<u8>| assert!(elf64::parse(&b).is_none());
    refused(with(&b, |b| set64(b, 32, 0)));
    refused(with(&b, |b| set64(b, 40, 0)));
    refused(with(&b, |b| set16(b, 54, 48)));
    refused(with(&b, |b| set16(b, 58, 48)));
}

#[test]
fn elf64_ignores_shn_undef_shstrndx() {
    // String table 0 means none, even if section 0 happens to cover readable bytes.
    let b = with(&elf_fixture(false), |b| set(b, 10, b"x\0"));
    let mut f = elf64::parse(&b).unwrap();
    f.ehdr.e_shstrndx = 0;
    (f.shdrs[0].sh_offset, f.shdrs[0].sh_size) = (0, 64);
    f.shdrs[1].sh_name = 10;
    f.shdrs.truncate(2);
    assert_eq!(f.section_name(&b, 1), None);
}

#[test]
fn elf64_section_bytes_returns_none_for_sht_nobits() {
    let b = elf_fixture(false);
    let mut f = elf64::parse(&b).unwrap();
    assert!(f.section_bytes(&b, 1).is_some());
    (f.shdrs[1].sh_type, f.shdrs[1].sh_size) = (SHT_NOBITS, 16);
    assert_eq!(f.section_bytes(&b, 1), None);
}

fn macho(b: &[u8]) -> Option<macho64::File> {
    macho64::parse_at(b, 0, b.len() as u64)
}

/// A thin arm64 image of `len` bytes that declares `ncmds` commands in `size` bytes.
fn macho_header(len: usize, ncmds: u32, size: u32) -> Vec<u8> {
    let mut b = vec![0u8; len];
    for (at, v) in [
        (0, MAGIC_64),
        (4, CPU_TYPE_ARM64),
        (12, 2),
        (16, ncmds),
        (20, size),
    ] {
        set32(&mut b, at, v);
    }
    b
}

/// An image with nothing but these commands: `(cmd, size, first field)`.
fn macho_cmds(cmds: &[(u32, u32, u32)]) -> Vec<u8> {
    let total: u32 = cmds.iter().map(|c| c.1).sum();
    let mut b = macho_header(32 + total as usize, cmds.len() as u32, total);
    let mut at = 32;
    for (cmd, size, field) in cmds {
        set32(&mut b, at, *cmd);
        set32(&mut b, at + 4, *size);
        if *size >= 12 {
            set32(&mut b, at + 8, *field);
        }
        at += *size as usize;
    }
    b
}

fn put_segment(b: &mut [u8], at: usize, name: &[u8], addr: u64, off: u64, size: u64, nsects: u32) {
    set32(b, at, LC_SEGMENT_64);
    set32(b, at + 4, 72 + nsects * 80);
    set(b, at + 8, name);
    for (o, v) in [(24, addr), (32, 0x4000), (40, off), (48, size)] {
        set64(b, at + o, v);
    }
    set32(b, at + 64, nsects);
}

/// Offset of `LC_LOAD_DYLIB` in `macho_fixture`.
const DYLIB_AT: usize = 32 + 152 + 72;

/// An executable with nine commands, the last one `LC_CODE_SIGNATURE`.
fn macho_fixture(uuid: u8) -> Vec<u8> {
    let mut b = macho_header(0x500, 9, 472);
    put_segment(&mut b, 32, b"__TEXT", 0x1_0000_0000, 0, 0x400, 1);
    set(&mut b, 104, b"__text");
    set(&mut b, 120, b"__TEXT");
    set64(&mut b, 136, 0x1_0000_0300);
    set64(&mut b, 144, 0x40);
    set32(&mut b, 152, 0x300);
    set32(&mut b, 168, 0x8000_0400);
    put_segment(&mut b, 184, b"__LINKEDIT", 0x1_0000_4000, 0x400, 0x100, 0);
    let mut at = DYLIB_AT;
    // Command, size, and the fields after the command header.
    #[rustfmt::skip]
    let rest: [(u32, u32, &[u32]); 7] = [
        (LC_LOAD_DYLIB, 56, &[24, 0x0102_0304, 0x0001_0000, 0x0001_0000]),
        (LC_BUILD_VERSION, 24, &[1, 0x000F_0000, 0x000F_0000, 0]),
        (LC_UUID, 24, &[u32::from_le_bytes([uuid; 4]); 4]),
        (LC_MAIN, 24, &[0x300, 0, 0, 0]),
        (LC_SYMTAB, 24, &[0x400, 2, 0x420, 0x20]),
        (LC_DYSYMTAB, 80, &[0, 1]),
        (LC_CODE_SIGNATURE, 16, &[0x480, 0x80]),
    ];
    for (cmd, size, fields) in rest {
        set32(&mut b, at, cmd);
        set32(&mut b, at + 4, size);
        for (i, v) in fields.iter().enumerate() {
            set32(&mut b, at + 8 + i * 4, *v);
        }
        at += size as usize;
    }
    set(&mut b, DYLIB_AT + 24, b"/usr/lib/libSystem.B.dylib");
    b
}

#[test]
fn macho64_reads_segments_dylibs_build_version_uuid_and_signature() {
    let f = macho(&macho_fixture(0xAA)).unwrap();
    assert_eq!((f.header.cputype, f.header.filetype), (CPU_TYPE_ARM64, 2));
    assert_eq!(f.header.ncmds, 9);
    assert_eq!((f.segments.len(), f.sections.len()), (2, 1));
    let s = &f.segments[0];
    assert_eq!((s.name().as_str(), s.vmaddr), ("__TEXT", 0x1_0000_0000));
    let s = &f.sections[0];
    assert_eq!(
        (s.name(), s.segment_name()),
        ("__text".into(), "__TEXT".into())
    );
    // S_ATTR_PURE_INSTRUCTIONS.
    assert!(s.size == 0x40 && s.flags & 0x8000_0000 != 0);
    assert_eq!(f.dylibs.len(), 1);
    let d = &f.dylibs[0];
    assert_eq!(d.name, "/usr/lib/libSystem.B.dylib");
    // The timestamp between the name offset and the versions is not a version.
    assert_eq!(
        (d.current_version, d.compatibility_version),
        (0x0001_0000, 0x0001_0000)
    );
    let v = f.build.unwrap();
    assert_eq!((v.platform, v.minos >> 16), (1, 15));
    assert_eq!(f.uuid.unwrap()[0], 0xAA);
    assert_eq!(f.entryoff, Some(0x300));
    let sig = f.code_signature.unwrap();
    assert_eq!((sig.dataoff, sig.datasize), (0x480, 0x80));
    assert!(f.chained_fixups.is_none() && f.symtab.is_some());
}

#[test]
fn macho64_walks_every_load_command_through_one_bounded_region() {
    let b = macho_fixture(0xAD);
    let bounds = macho(&b).unwrap().load_commands().unwrap();
    let want = LoadCommands {
        first: 32,
        end: 32 + 472,
        count: 9,
    };
    assert_eq!(bounds, want);
    let mut c = bounds.cursor();
    let cmd = |cmd, at, size| LoadCommand { cmd, at, size };
    assert_eq!(c.next(&b), Some(cmd(LC_SEGMENT_64, 32, 152)));
    let mut last = c.next(&b).unwrap();
    assert_eq!(last.at, 184);
    let mut seen = 2;
    while !c.done() {
        last = c.next(&b).unwrap();
        assert!(last.size >= 8 && last.size.is_multiple_of(4));
        seen += 1;
    }
    assert_eq!((seen, last), (9, cmd(LC_CODE_SIGNATURE, 488, 16)));
    assert!(c.exhausted() && c.next(&b).is_none());
}

#[test]
fn macho64_refuses_a_load_command_whose_cmdsize_is_not_a_multiple_of_four() {
    let mut b = macho_header(0x80, 1, 24);
    set32(&mut b, 32, 0x60);
    set32(&mut b, 36, 24);
    assert!(macho(&b).is_some());
    set32(&mut b, 20, 26);
    set32(&mut b, 36, 26);
    assert!(macho(&b).is_none());
}

#[test]
fn macho64_rejects_a_build_version_command_too_short_for_its_fields() {
    let b = macho_cmds(&[(LC_BUILD_VERSION, 16, 1), (LC_UUID, 24, 0)]);
    assert!(macho(&b).is_none());
}

#[test]
fn macho64_refuses_a_wrong_magic_and_every_truncated_prefix() {
    assert!(macho(b"not macho").is_none());
    let b = macho_fixture(0xAA);
    for cut in [0, 1, 4, 31, 32, 64, 300, 0x1F7] {
        assert!(macho(&b[..cut]).is_none(), "{cut}");
    }
    // The headers alone still parse.
    assert!(macho(&b[..0x400]).is_some());
    assert!(macho(&with(&b, |b| set32(b, 16, u32::MAX))).is_none());
    assert!(macho(&with(&b, |b| set32(b, 20, u32::MAX))).is_none());
}

#[test]
fn macho64_rejects_undersized_known_load_commands_and_ncmds_sizeofcmds_mismatch() {
    assert!(macho(&macho_header(0x80, 0, 72)).is_none());
    let mut b = macho_header(0x80, 1, 40);
    set32(&mut b, 32, LC_UUID);
    set32(&mut b, 36, 24);
    assert!(macho(&b).is_none());
    for (cmd, size) in [
        (LC_SEGMENT_64, 64),
        (LC_SYMTAB, 16),
        (LC_DYSYMTAB, 40),
        (LC_LOAD_DYLIB, 16),
        (LC_UUID, 16),
        (LC_MAIN, 16),
        (LC_CODE_SIGNATURE, 12),
        (LC_DYLD_CHAINED_FIXUPS, 12),
    ] {
        assert!(macho(&macho_cmds(&[(cmd, size, 0)])).is_none(), "{cmd:#x}");
    }
}

#[test]
fn macho64_refuses_a_malformed_lc_load_dylib_name_range() {
    let b = macho_fixture(0xAA);
    for off in [8, 56, u32::MAX] {
        assert!(macho(&with(&b, |b| set32(b, DYLIB_AT + 8, off))).is_none());
    }
}

#[test]
fn macho64_parse_rejects_duplicate_singleton_commands_and_linkedit() {
    for (a, b, size) in [
        (LC_SYMTAB, LC_SYMTAB, 24),
        (LC_CODE_SIGNATURE, LC_CODE_SIGNATURE, 16),
        (LC_DYLD_EXPORTS_TRIE, LC_DYLD_EXPORTS_TRIE, 16),
        (LC_DYLD_INFO, LC_DYLD_INFO, 48),
        (LC_DYLD_INFO_ONLY, LC_DYLD_INFO_ONLY, 48),
        (LC_DYLD_INFO, LC_DYLD_INFO_ONLY, 48),
    ] {
        let img = macho_cmds(&[(a, size, 0), (b, size, 0)]);
        assert!(macho(&img).is_none(), "{a:#x} {b:#x}");
    }
    let mut b = macho_header(0x180, 2, 144);
    put_segment(&mut b, 32, b"__LINKEDIT", 0x4000, 0x100, 0x40, 0);
    put_segment(&mut b, 104, b"__LINKEDIT", 0x8000, 0x140, 0x40, 0);
    assert!(macho(&b).is_none());
    for (cmd, size) in [
        (LC_DYLD_EXPORTS_TRIE, 12),
        (LC_DYLD_INFO, 44),
        (LC_DYLD_INFO_ONLY, 44),
    ] {
        assert!(macho(&macho_cmds(&[(cmd, size, 0)])).is_none());
    }
}

#[test]
fn macho64_validates_lc_sub_library_and_lc_sub_umbrella() {
    for cmd in [LC_SUB_UMBRELLA, LC_SUB_LIBRARY] {
        let image = |size: u32, off: u32, text: &[u8]| {
            let mut b = macho_cmds(&[(cmd, size, off)]);
            let end = b.len().min(44 + text.len());
            if !text.is_empty() {
                b[44..end].copy_from_slice(text);
            }
            macho(&b)
        };
        assert!(image(24, 12, b"libobjc\0").unwrap().dylibs.is_empty());
        for (size, off, text) in [
            (8, 0, &b""[..]),
            (12, 12, b""),
            (16, 8, b""),
            (16, 16, b""),
            (16, u32::MAX, b""),
            (16, 12, b"abcd"),
        ] {
            assert!(image(size, off, text).is_none(), "{size} {off}");
        }
    }
}

#[test]
fn macho64_refuses_an_unterminated_lc_load_dylib_name_inside_cmdsize() {
    let mut b = with(&macho_fixture(0xAA), |b| {
        b[DYLIB_AT + 24..DYLIB_AT + 56].fill(b'a');
    });
    assert!(macho(&b).is_none());
    // The NUL at the start of the next command does not terminate this one.
    set32(&mut b, DYLIB_AT + 56, 0x100);
    assert!(macho(&b).is_none());
    b[DYLIB_AT + 55] = 0;
    let f = macho(&b).unwrap();
    assert_eq!((f.dylibs.len(), f.dylibs[0].name.len()), (1, 31));
}

#[test]
fn lc_build_version_checks_ntools() {
    let mut b = macho_cmds(&[(LC_BUILD_VERSION, 24, 1)]);
    assert!(macho(&b).is_some());
    set32(&mut b, 52, 1);
    assert!(macho(&b).is_none());
}

#[test]
fn macho64_load_commands_reject_overflowing_offsets() {
    let b = macho_fixture(0xAA);
    let mut f = macho(&b).unwrap();
    f.slice_offset = u64::MAX - 1;
    assert_eq!(f.load_commands(), None);
    f.header.sizeofcmds = 16;
    (f.slice_offset, f.slice_size) = (u64::MAX - HEADER_LEN, HEADER_LEN + 16);
    assert_eq!(f.load_commands(), None);
}

#[test]
fn parse_macho64_at_rejects_duplicate_lc_dysymtab_and_lc_dyld_chained_fixups() {
    for c in [(LC_DYSYMTAB, 80, 0), (LC_DYLD_CHAINED_FIXUPS, 16, 0)] {
        assert!(macho(&macho_cmds(&[c])).is_some());
        assert!(macho(&macho_cmds(&[c, c])).is_none());
    }
}

#[test]
fn macho64_rejects_duplicate_lc_uuid_and_lc_main_while_allowing_multiple_lc_build_version() {
    let uuid = |v| (LC_UUID, 24, v);
    let main = |v| (LC_MAIN, 24, v);
    assert!(macho(&macho_cmds(&[uuid(1)])).is_some());
    assert!(macho(&macho_cmds(&[uuid(1), uuid(2)])).is_none());
    assert!(macho(&macho_cmds(&[main(0x300)])).is_some());
    assert!(macho(&macho_cmds(&[main(0x300), main(0x400)])).is_none());
    assert!(macho(&macho_cmds(&[uuid(1), main(0x300)])).is_some());
    // One per platform, as in zippered macOS binaries.
    let builds = [(LC_BUILD_VERSION, 24, 1), (LC_BUILD_VERSION, 24, 6)];
    assert!(macho(&macho_cmds(&builds)).is_some());
}

/// File offsets in `pe_fixture`.
const OPT: usize = 0x58;
const TEXT: usize = 0x148;
const IDATA: usize = 0x170;

/// `plus` selects PE32+ with `.text` and `.idata`; otherwise a PE32 image with `.idata` only.
fn pe_fixture(plus: bool) -> Vec<u8> {
    let mut b = vec![0u8; 0x600];
    set(&mut b, 0, b"MZ");
    set32(&mut b, 0x3C, 0x40);
    set(&mut b, 0x40, b"PE\0\0");
    set16(&mut b, 0x44, pe::MACHINE_AMD64);
    set16(&mut b, 0x46, if plus { 2 } else { 1 });
    set16(&mut b, 0x54, if plus { 240 } else { 224 });
    set16(&mut b, OPT, if plus { 0x020B } else { 0x010B });
    for (at, v) in [
        (16, 0x1000),
        (32, 0x1000),
        (36, 0x200),
        (56, 0x3000),
        (60, 0x200),
    ] {
        set32(&mut b, OPT + at, v);
    }
    let dirs = if plus {
        set64(&mut b, OPT + 24, 0x1_4000_0000);
        OPT + 112
    } else {
        set32(&mut b, OPT + 28, 0x0040_0000);
        OPT + 96
    };
    set32(&mut b, dirs - 4, 16);
    set32(&mut b, dirs + 8, 0x2000);
    set32(&mut b, dirs + 12, 40);
    let mut section = |at: usize, name: &[u8], f: [u32; 5]| {
        set(&mut b, at, name);
        for (o, v) in [8, 12, 16, 20, 36].into_iter().zip(f) {
            set32(&mut b, at + o, v);
        }
    };
    let idata = [0x200, 0x2000, 0x200, 0x400, 0x4000_0040];
    if plus {
        section(TEXT, b".text", [0x10, 0x1000, 0x200, 0x200, 0x6000_0020]);
        section(IDATA, b".idata", idata);
    } else {
        section(OPT + 224, b".idata", idata);
    }
    b
}

#[test]
fn pe_reads_pe32_plus_headers_sections_and_rva_to_offset() {
    let f = pe::parse(&pe_fixture(true)).unwrap();
    let h = &f.header;
    assert!(h.machine == pe::MACHINE_AMD64 && h.pe32_plus);
    assert_eq!((h.image_base, h.number_of_sections), (0x1_4000_0000, 2));
    let [text, idata] = &f.sections[..] else {
        panic!("two sections")
    };
    assert_eq!(
        (text.name().as_str(), idata.name().as_str()),
        (".text", ".idata")
    );
    assert!(text.executable() && !idata.executable());
    for (rva, off) in [
        (0x1000, Some(0x200)),
        (0x1008, Some(0x208)),
        (0x1010, None),
        (0x2000, Some(0x400)),
        (0x2500, None),
        (0x9000, None),
    ] {
        assert_eq!(f.rva_to_offset(rva), off, "{rva:#x}");
    }
}

#[test]
fn pe_refuses_truncation_and_overflow() {
    let b = pe_fixture(true);
    for cut in [0, 1, 2, 0x3C, 0x40, 0x100, 0x197] {
        assert!(pe::parse(&b[..cut]).is_none(), "{cut}");
    }
    // Complete headers without the section contents.
    let f = pe::parse(&b[..0x200]).unwrap();
    assert_eq!(f.rva_to_offset(0x2000), None);
    assert!(pe::parse(&with(&b, |b| set32(b, 0x3C, u32::MAX))).is_none());
    assert!(pe::parse(&with(&b, |b| set16(b, 0x46, 0xFFFF))).is_none());
}

#[test]
fn pe32_plus_rejects_undersized_optional_header_and_overflowing_number_of_rva_and_sizes() {
    let b = pe_fixture(true);
    assert!(pe::parse(&b).is_some());
    let at = pe::pe_offset(&b).unwrap() as usize;
    let refused = |b: Vec<u8>| assert!(pe::parse(&b).is_none());
    refused(with(&b, |b| set16(b, at + 20, 96)));
    refused(with(&b, |b| set32(b, at + 24 + 108, 17)));
    refused(with(&b, |b| set32(b, at + 24 + 108, u32::MAX)));
    let b = pe_fixture(false);
    assert!(pe::parse(&b).is_some());
    refused(with(&b, |b| set16(b, at + 20, 80)));
}

#[test]
fn pe_maps_rvas_through_virtual_size_and_clamps_the_header_fast_path() {
    let b = pe_fixture(true);
    let changed = |fields: &[(usize, u32)]| {
        let b = with(&b, |b| fields.iter().for_each(|(at, v)| set32(b, *at, *v)));
        pe::parse(&b).unwrap()
    };
    // A long raw size next to .idata must not shadow it.
    let f = changed(&[(TEXT + 8, 0x10), (TEXT + 12, 0x1F00), (TEXT + 16, 0x200)]);
    assert_eq!(f.rva_to_offset(0x2000), Some(0x400));
    assert_eq!(f.section_for_rva(0x2000).unwrap().name(), ".idata");
    let f = changed(&[(IDATA + 8, 0x10)]);
    assert_eq!(f.rva_to_offset(0x2008), Some(0x408));
    assert_eq!(f.rva_to_offset(0x2080), None);
    // A section mapped below the end of the headers wins over them.
    let f = changed(&[(TEXT + 12, 0x100)]);
    assert_eq!(f.rva_to_offset(0x80), Some(0x80));
    assert_eq!(f.rva_to_offset(0x180), None);
    assert_eq!(f.rva_to_offset(0x100), Some(0x200));
    let f = changed(&[(OPT + 60, 0x1000)]);
    assert_eq!(f.rva_to_offset(0x100), Some(0x100));
    assert_eq!(f.rva_to_offset(0x800), None);
}

#[test]
fn pe_offset_returns_none_on_truncated_dos_headers() {
    for short in [&b""[..], b"M", b"MZ"] {
        assert_eq!(pe::pe_offset(short), None);
    }
    let mut b = vec![0u8; 64];
    set(&mut b, 0, b"MZ");
    assert_eq!(pe::pe_offset(&b[..63]), None);
    set32(&mut b, 0x3C, 0x80);
    assert_eq!(pe::pe_offset(&b), Some(0x80));
}

#[test]
fn fuzz_every_parser_over_truncation_and_single_byte_corruption() {
    let parse: [fn(&[u8]) -> bool; 3] = [
        |b| elf64::parse(b).is_some(),
        |b| macho(b).is_some(),
        |b| pe::parse(b).is_some(),
    ];
    let images = [elf_fixture(false), macho_fixture(0x77), pe_fixture(true)];
    for (parse, image) in parse.into_iter().zip(images) {
        assert!(parse(&image));
        for cut in [0, 1, 2, 3, 8, 16, 32, 56, 64, 128, 0x200, 0x400] {
            parse(&image[..cut]);
        }
        for at in (0..0x400).step_by(97) {
            parse(&with(&image, |b| b[at] = 0xA5));
        }
    }
}

/// Not from upstream: denser corruption of the same images, through the whole inspector.
#[test]
fn corrupted_images_never_panic_the_inspector() {
    let mut rng = crate::rng::Rng::seeded(11);
    for image in [elf_fixture(false), macho_fixture(1), pe_fixture(true)] {
        for n in (0..image.len()).step_by(7) {
            crate::inspect::inspect("x", &image[..n]);
        }
        for _ in 0..20_000 {
            let mut b = image.clone();
            for _ in 0..3 {
                let at = rng.below(b.len() as u64) as usize;
                b[at] = [0, 0xff, 0x7f, rng.next() as u8][rng.below(4) as usize];
            }
            crate::inspect::inspect("x", &b);
        }
    }
}

#[test]
fn parse_decimal_preserves_overflow_edge_cases() {
    assert_eq!(parse_decimal("18446744073709551615"), Some(u64::MAX));
    for bad in ["18446744073709551616", "", "12a", "+1"] {
        assert_eq!(parse_decimal(bad), None, "{bad}");
    }
}
