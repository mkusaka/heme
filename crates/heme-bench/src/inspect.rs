//! Size and linkage of ELF64, Mach-O 64, PE32+ and `#!` files, read without external tools.
use crate::binary::basename;
use crate::binfmt::{cstr, elf64, macho64, parse_decimal, pe, span, u16_le, u32_le, u64_le};
use crate::types::BinaryMeta;

const SHF_ALLOC: u64 = 2;
const SHF_ALLOC_EXEC: u64 = 6;
const SCN_CNT_CODE: u32 = 0x20;
const SCN_CNT_UNINIT: u32 = 0x80;
const DIR_DELAY_IMPORT: u64 = 13;
const MAX_IMPORT_DESCS: usize = 4096;
const MAX_DLL_NAME: u64 = 260;

/// The string `delta` bytes into a table of `len` bytes at `base`; empty when out of range.
fn table_str(b: &[u8], base: u64, len: u64, delta: u64) -> String {
    if delta >= len {
        return String::new();
    }
    base.checked_add(delta)
        .and_then(|at| cstr(b, at, len - delta))
        .unwrap_or_default()
}

fn push_unique(v: &mut Vec<String>, s: String) {
    if !s.is_empty() && !v.contains(&s) {
        v.push(s);
    }
}

/// A record with only what the header tells.
pub fn header_only(path: &str, format: &str, arch: &str, len: u64, linkage: &str) -> BinaryMeta {
    BinaryMeta {
        path: path.into(),
        format: format.into(),
        arch: arch.into(),
        file_bytes: len,
        stripped_bytes: len,
        is_stripped: true,
        linkage: linkage.into(),
        ..Default::default()
    }
}

/// Running totals while walking sections.
#[derive(Default)]
struct Sizes {
    text: u64,
    debug: u64,
    /// Bytes that `strip` would remove.
    drop: u64,
    has_symbols: bool,
}

fn add_capped(total: &mut u64, add: u64, cap: u64) {
    *total = total.saturating_add(add).min(cap);
}

impl Sizes {
    fn meta(self, head: BinaryMeta, needed_libs: Vec<String>) -> BinaryMeta {
        let len = head.file_bytes;
        BinaryMeta {
            stripped_bytes: if len > self.drop {
                len - self.drop
            } else {
                len
            },
            text_bytes: self.text,
            debug_bytes: self.debug,
            is_stripped: !self.has_symbols,
            needed_libs,
            ..head
        }
    }
}

fn elf_arch(machine: u16) -> &'static str {
    match machine {
        elf64::EM_X86_64 => "x86_64",
        elf64::EM_AARCH64 => "aarch64",
        243 => "riscv64",
        _ => "unknown",
    }
}

fn macho_arch(cpu: u32) -> &'static str {
    match cpu {
        macho64::CPU_TYPE_ARM64 => "aarch64",
        macho64::CPU_TYPE_X86_64 => "x86_64",
        _ => "unknown",
    }
}

fn pe_arch(machine: u16) -> &'static str {
    match machine {
        pe::MACHINE_AMD64 => "x86_64",
        pe::MACHINE_ARM64 => "aarch64",
        _ => "unknown",
    }
}

fn elf64_meta(path: &str, b: &[u8], f: &elf64::File) -> BinaryMeta {
    let len = b.len() as u64;
    let mut dynamic = f.find_phdr(elf64::PT_DYNAMIC).is_some();
    let mut z = Sizes::default();
    let mut needed = vec![];
    for (i, sh) in f.shdrs.iter().enumerate() {
        let (kind, size) = (sh.sh_type, sh.sh_size);
        let name = f.section_name(b, i).unwrap_or_default();
        let is_text = kind == elf64::SHT_PROGBITS && sh.sh_flags & SHF_ALLOC_EXEC == SHF_ALLOC_EXEC;
        if is_text && size <= len {
            z.text = z.text.saturating_add(size);
        } else if kind != elf64::SHT_NOBITS && sh.sh_flags & SHF_ALLOC == 0 && size <= len {
            let sym = kind == elf64::SHT_SYMTAB || name == ".symtab";
            let dbg = !sym
                && kind != elf64::SHT_DYNSYM
                && (name.starts_with(".debug_") || name.starts_with(".zdebug_"));
            if sym || dbg || name == ".strtab" || name == ".comment" {
                z.drop = z.drop.saturating_add(size);
                z.has_symbols |= sym || dbg;
                if dbg {
                    add_capped(&mut z.debug, size, len);
                }
            }
        }
        // Read through the section table, which also covers a header-only PT_DYNAMIC.
        let strings = f.shdrs.get(sh.sh_link as usize);
        if let (elf64::SHT_DYNAMIC, Some(st), Some(table)) = (kind, strings, f.section_bytes(b, i))
        {
            dynamic = true;
            for e in table.as_chunks::<16>().0 {
                let word = |at| u64_le(e, at).unwrap_or(0);
                match word(0) {
                    0 => break,
                    elf64::DT_NEEDED => {
                        let s = table_str(b, st.sh_offset, st.sh_size, word(8));
                        push_unique(&mut needed, s);
                    }
                    _ => {}
                }
            }
        }
    }
    let linkage = if f.find_phdr(elf64::PT_INTERP).is_some() || !needed.is_empty() {
        "dynamic"
    } else if f.ehdr.e_type == elf64::ET_DYN && dynamic {
        "static-pie"
    } else {
        "static"
    };
    let arch = elf_arch(f.ehdr.e_machine);
    z.meta(header_only(path, "ELF64", arch, len, linkage), needed)
}

fn macho64_meta(path: &str, b: &[u8], f: &macho64::File) -> BinaryMeta {
    let len = b.len() as u64;
    let mut z = Sizes::default();
    for s in f.segments.iter().filter(|s| s.name() == "__DWARF") {
        z.has_symbols = true;
        if s.filesize <= len {
            add_capped(&mut z.drop, s.filesize, len);
            add_capped(&mut z.debug, s.filesize, len);
        }
    }
    for s in &f.sections {
        if s.size <= len && s.name() == "__text" && s.segment_name() == "__TEXT" {
            z.text = z.text.saturating_add(s.size);
        }
    }
    if let Some(s) = &f.symtab {
        let (n, strs) = (u64::from(s.nsyms), u64::from(s.strsize));
        z.has_symbols |= n > 0;
        if strs <= len && n <= (len - strs) / 16 {
            add_capped(&mut z.drop, n * 16 + strs, len);
        }
    }
    let mut needed = vec![];
    for d in &f.dylibs {
        if let macho64::LC_LOAD_DYLIB | macho64::LC_LOAD_WEAK_DYLIB | macho64::LC_REEXPORT_DYLIB =
            d.cmd
        {
            push_unique(&mut needed, basename(&d.name).into());
        }
    }
    let has_dylinker = || {
        let mut c = f.load_commands()?.cursor();
        while let Some(lc) = c.next(b) {
            if lc.cmd == macho64::LC_LOAD_DYLINKER {
                return Some(());
            }
        }
        None
    };
    let linkage = if !needed.is_empty() || has_dylinker().is_some() {
        "dynamic"
    } else {
        "static"
    };
    let arch = macho_arch(f.header.cputype);
    z.meta(header_only(path, "Mach-O 64", arch, len, linkage), needed)
}

/// A section's name, following `/123` into the COFF string table.
fn pe_section_name(b: &[u8], s: &pe::Section, strings: (u64, u64)) -> String {
    let raw = s.name();
    raw.strip_prefix('/')
        .and_then(parse_decimal)
        .map(|delta| table_str(b, strings.0, strings.1, delta))
        .filter(|n| !n.is_empty())
        .unwrap_or(raw)
}

/// An import table: a directory of fixed-size descriptors, each naming one DLL.
struct Imports {
    rva: u32,
    size: u32,
    stride: u64,
    name_at: u64,
    /// Whether only an all-zero descriptor ends the table, rather than one without a name.
    thunks: bool,
}

fn pe_collect_dlls(b: &[u8], f: &pe::File, t: &Imports, needed: &mut Vec<String>) {
    let Some(base) = f.rva_to_offset(t.rva).filter(|_| t.rva != 0) else {
        return;
    };
    let limit = (base + u64::from(t.size)).min(b.len() as u64);
    let field = |at| u32_le(b, at).unwrap_or(0);
    let mut cur = base;
    for _ in 0..MAX_IMPORT_DESCS {
        if limit - cur < t.stride {
            return;
        }
        let name = field(cur + t.name_at);
        if name == 0 && (!t.thunks || (field(cur) == 0 && field(cur + 16) == 0)) {
            return;
        }
        if let Some(at) = f.rva_to_offset(name).filter(|_| name != 0) {
            push_unique(needed, cstr(b, at, MAX_DLL_NAME).unwrap_or_default());
        }
        cur += t.stride;
    }
}

fn pe64_meta(path: &str, b: &[u8], f: &pe::File) -> BinaryMeta {
    let len = b.len() as u64;
    let h = &f.header;
    let mut z = Sizes::default();
    // COFF symbols of 18 bytes, followed by their string table.
    let mut strings = (0, 0);
    let (sym, n) = (
        u64::from(h.pointer_to_symbol_table),
        u64::from(h.number_of_symbols),
    );
    if sym > 0 && n > 0 && span(b, sym, n * 18).is_some() {
        z.has_symbols = true;
        z.drop += n * 18;
        let at = sym + n * 18;
        let size = u64::from(u32_le(b, at).unwrap_or(0));
        if size >= 4 && span(b, at, size).is_some() {
            strings = (at, size);
            z.drop += size;
        }
    }
    let mut idata = (0, 0);
    for s in &f.sections {
        let name = pe_section_name(b, s, strings);
        let (vsize, raw) = (u64::from(s.virtual_size), u64::from(s.size_of_raw_data));
        let code = s.executable() && s.characteristics & SCN_CNT_CODE != 0;
        let uninit = s.characteristics & SCN_CNT_UNINIT != 0;
        if !uninit && raw > 0 && (code || name == ".text") {
            let size = if vsize > 0 && vsize <= raw {
                vsize
            } else {
                raw
            };
            if size <= len {
                z.text += size;
            }
        } else if name.starts_with(".debug") || name.starts_with(".zdebug") || name == ".pdb" {
            z.has_symbols = true;
            if raw <= len {
                z.drop += raw;
                add_capped(&mut z.debug, raw, len);
            }
        }
        if name == ".idata" && idata.0 == 0 {
            let size = if s.virtual_size > 0 {
                s.virtual_size
            } else {
                s.size_of_raw_data
            };
            idata = (s.virtual_address, size);
        }
    }
    if z.text == 0 {
        // SizeOfCode, 4 bytes into the optional header.
        let code = u64::from(u32_le(b, h.dirs_offset - 108).unwrap_or(0));
        if code <= len {
            z.text = code;
        }
    }
    let (rva, size) = if f.import_rva == 0 && idata.0 > 0 {
        idata
    } else {
        (f.import_rva, f.import_size)
    };
    let mut needed = vec![];
    let imports = Imports {
        rva,
        size,
        stride: 20,
        name_at: 12,
        thunks: true,
    };
    pe_collect_dlls(b, f, &imports, &mut needed);
    if u64::from(h.number_of_rva_and_sizes) > DIR_DELAY_IMPORT {
        let at = h.dirs_offset + DIR_DELAY_IMPORT * 8;
        let delayed = Imports {
            rva: u32_le(b, at).unwrap_or(0),
            size: u32_le(b, at + 4).unwrap_or(0),
            stride: 32,
            name_at: 4,
            thunks: false,
        };
        pe_collect_dlls(b, f, &delayed, &mut needed);
    }
    let linkage = if needed.is_empty() && rva == 0 {
        "static"
    } else {
        "dynamic"
    };
    let head = header_only(path, "PE32+", pe_arch(h.machine), len, linkage);
    z.meta(head, needed)
}

/// The machine of a PE32+ file whose headers are recognizable but whose tables are not intact.
fn broken_pe64(b: &[u8]) -> Option<u16> {
    let pe = pe::pe_offset(b).filter(|_| b.len() >= 64)?;
    let size = u16_le(b, pe + 20)?;
    let intact = u32_le(b, pe)? == pe::SIGNATURE
        && size >= 2
        && span(b, pe + 24, size.into()).is_some()
        && u16_le(b, pe + 24)? == pe::PE32_PLUS_MAGIC;
    intact.then(|| u16_le(b, pe + 4)).flatten()
}

fn shebang(path: &str, b: &[u8]) -> BinaryMeta {
    let len = b.len() as u64;
    let line = b[2..].split(|c| *c == b'\n' || *c == b'\r').next();
    let interp = String::from_utf8_lossy(line.unwrap_or_default());
    let mut libs = vec![];
    push_unique(&mut libs, interp.trim_ascii().into());
    BinaryMeta {
        text_bytes: len,
        needed_libs: libs,
        ..header_only(path, "script", "noarch", len, "script")
    }
}

/// Describes raw file contents. A damaged image keeps the format and architecture of its header but
/// reports `unknown` linkage, so it never passes for a static binary.
pub fn inspect(path: &str, b: &[u8]) -> BinaryMeta {
    let len = b.len() as u64;
    let magic = u32_le(b, 0);
    if len >= 64
        && magic == Some(elf64::MAGIC)
        && (b[4], b[5]) == (elf64::CLASS64, elf64::DATA_2LSB)
    {
        return match elf64::parse(b) {
            Some(f) => elf64_meta(path, b, &f),
            None => {
                let arch = elf_arch(u16_le(b, 18).unwrap_or(0));
                header_only(path, "ELF64", arch, len, "unknown")
            }
        };
    }
    if len >= macho64::HEADER_LEN && magic == Some(macho64::MAGIC_64) {
        return match macho64::parse_at(b, 0, len) {
            Some(f) => macho64_meta(path, b, &f),
            None => {
                let arch = macho_arch(u32_le(b, 4).unwrap_or(0));
                header_only(path, "Mach-O 64", arch, len, "unknown")
            }
        };
    }
    match pe::parse(b) {
        Some(f) if f.header.pe32_plus => return pe64_meta(path, b, &f),
        Some(_) => return header_only(path, "other", "unknown", len, "unknown"),
        None => {}
    }
    if let Some(machine) = broken_pe64(b) {
        return header_only(path, "PE32+", pe_arch(machine), len, "unknown");
    }
    if b.starts_with(b"#!") {
        return shebang(path, b);
    }
    header_only(path, "other", "unknown", len, "unknown")
}
