//! Size and linkage of ELF64, Mach-O 64 and PE32+ images, read without external tools.
//! Every offset comes from an untrusted file, so all reads are bounds checked.
use crate::types::BinaryMeta;

fn bytes_at<const N: usize>(b: &[u8], at: u64) -> Option<[u8; N]> {
    let at = usize::try_from(at).ok()?;
    b.get(at..at.checked_add(N)?)?.try_into().ok()
}
fn u16_at(b: &[u8], at: u64) -> Option<u16> {
    bytes_at(b, at).map(u16::from_le_bytes)
}
fn u32_at(b: &[u8], at: u64) -> Option<u32> {
    bytes_at(b, at).map(u32::from_le_bytes)
}
fn u64_at(b: &[u8], at: u64) -> Option<u64> {
    bytes_at(b, at).map(u64::from_le_bytes)
}
fn span(b: &[u8], at: u64, len: u64) -> Option<&[u8]> {
    let (s, e) = (at, at.checked_add(len)?);
    b.get(usize::try_from(s).ok()?..usize::try_from(e).ok()?)
}
fn until_nul(b: &[u8]) -> String {
    let end = b.iter().position(|c| *c == 0).unwrap_or(b.len());
    String::from_utf8_lossy(&b[..end]).into_owned()
}
/// The string at `base + delta` inside a table of `len` bytes; empty when out of range.
fn table_str(b: &[u8], base: u64, len: u64, delta: u64) -> String {
    let get = || {
        let at = base.checked_add(delta)?;
        let cap = len
            .checked_sub(delta)?
            .min((b.len() as u64).checked_sub(at)?);
        span(b, at, cap)
    };
    get().map(until_nul).unwrap_or_default()
}
fn push_unique(v: &mut Vec<String>, s: String) {
    if !s.is_empty() && !v.contains(&s) {
        v.push(s);
    }
}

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
    drop: u64,
    has_symbols: bool,
}

impl Sizes {
    fn meta(
        self,
        path: &str,
        format: &str,
        arch: &str,
        len: u64,
        linkage: &str,
        needed: Vec<String>,
    ) -> BinaryMeta {
        BinaryMeta {
            stripped_bytes: if len > self.drop {
                len - self.drop
            } else {
                len
            },
            text_bytes: self.text,
            debug_bytes: self.debug.min(len),
            is_stripped: !self.has_symbols,
            needed_libs: needed,
            ..header_only(path, format, arch, len, linkage)
        }
    }
}

struct Shdr {
    name: u32,
    kind: u32,
    flags: u64,
    offset: u64,
    size: u64,
    link: u32,
    info: u32,
}

fn elf_arch(machine: u16) -> &'static str {
    match machine {
        62 => "x86_64",
        183 => "aarch64",
        243 => "riscv64",
        _ => "unknown",
    }
}

fn elf64(path: &str, b: &[u8]) -> Option<BinaryMeta> {
    const PROGBITS: u32 = 1;
    const SYMTAB: u32 = 2;
    const DYNAMIC: u32 = 6;
    const NOBITS: u32 = 8;
    const DYNSYM: u32 = 11;
    let len = b.len() as u64;
    if b[6] != 1 {
        return None;
    }
    let (phoff, shoff) = (u64_at(b, 32)?, u64_at(b, 40)?);
    let (phsize, phnum) = (u64::from(u16_at(b, 54)?), u16_at(b, 56)?);
    let (shsize, shnum) = (u64::from(u16_at(b, 58)?), u64::from(u16_at(b, 60)?));
    if (shnum > 0 && shoff == 0) || (phnum > 0 && phoff == 0) {
        return None;
    }
    let shdr = |i: u64| {
        let at = shoff + i * shsize;
        Some(Shdr {
            name: u32_at(b, at)?,
            kind: u32_at(b, at + 4)?,
            flags: u64_at(b, at + 8)?,
            offset: u64_at(b, at + 24)?,
            size: u64_at(b, at + 32)?,
            link: u32_at(b, at + 40)?,
            info: u32_at(b, at + 44)?,
        })
    };
    let mut sections = vec![];
    if shoff != 0 {
        if shsize < 64 {
            return None;
        }
        let room = len.checked_sub(shoff)? / shsize;
        // Zero sections means the real count sits in section 0 (extended numbering).
        let count = match shnum {
            0 if room > 0 => shdr(0)?.size,
            n => n,
        };
        if count == 0 || count > room {
            return None;
        }
        sections = (0..count).map(shdr).collect::<Option<Vec<_>>>()?;
    }
    let mut shstrndx = u64::from(u16_at(b, 62)?);
    if shstrndx == 0xffff {
        shstrndx = sections.first().map_or(shstrndx, |s| u64::from(s.link));
    }
    let (mut interp, mut dynamic) = (false, false);
    if phoff != 0 {
        let count = if phnum == 0xffff {
            u64::from(sections.first()?.info)
        } else {
            u64::from(phnum)
        };
        if phsize < 56 || phoff.checked_add(phsize)? > len || count > (len - phoff) / phsize {
            return None;
        }
        for i in 0..count {
            match u32_at(b, phoff + i * phsize)? {
                3 => interp = true,
                2 => dynamic = true,
                _ => {}
            }
        }
    }
    let names = (shstrndx != 0)
        .then(|| sections.get(shstrndx as usize))
        .flatten();
    let mut z = Sizes::default();
    let mut needed = vec![];
    for s in &sections {
        let name = names.map_or(String::new(), |t| {
            table_str(b, t.offset, t.size, u64::from(s.name))
        });
        if s.kind == PROGBITS && s.flags & 6 == 6 && s.size <= len {
            z.text += s.size;
        } else if s.kind != NOBITS && s.flags & 2 == 0 && s.size <= len {
            let sym = s.kind == SYMTAB || name == ".symtab";
            let dbg = !sym
                && s.kind != DYNSYM
                && (name.starts_with(".debug_") || name.starts_with(".zdebug_"));
            if sym || dbg || name == ".strtab" || name == ".comment" {
                z.drop += s.size;
                z.has_symbols |= sym || dbg;
                z.debug += if dbg { s.size } else { 0 };
            }
        }
        if s.kind != DYNAMIC {
            continue;
        }
        if let (Some(strs), Some(table)) =
            (sections.get(s.link as usize), span(b, s.offset, s.size))
        {
            dynamic = true;
            for e in table.as_chunks::<16>().0 {
                match (u64_at(e, 0)?, u64_at(e, 8)?) {
                    (0, _) => break,
                    (1, off) => push_unique(&mut needed, table_str(b, strs.offset, strs.size, off)),
                    _ => {}
                }
            }
        }
    }
    let linkage = if interp || !needed.is_empty() {
        "dynamic"
    } else if u16_at(b, 16)? == 3 && dynamic {
        "static-pie"
    } else {
        "static"
    };
    Some(z.meta(
        path,
        "ELF64",
        elf_arch(u16_at(b, 18)?),
        len,
        linkage,
        needed,
    ))
}

fn macho_arch(cpu: u32) -> &'static str {
    match cpu {
        0x0100_000c => "aarch64",
        0x0100_0007 => "x86_64",
        _ => "unknown",
    }
}

fn macho64(path: &str, b: &[u8]) -> Option<BinaryMeta> {
    let len = b.len() as u64;
    let (ncmds, size) = (u32_at(b, 16)?, u64::from(u32_at(b, 20)?));
    let cmds = span(b, 32, size)?;
    let mut z = Sizes::default();
    let mut needed = vec![];
    let mut dylinker = false;
    let mut seen_symtab = false;
    let mut at = 0u64;
    for _ in 0..ncmds {
        let (cmd, csize) = (u32_at(cmds, at)?, u64::from(u32_at(cmds, at + 4)?));
        if csize < 8 || csize % 4 != 0 {
            return None;
        }
        let c = span(cmds, at, csize)?;
        at += csize;
        match cmd {
            // LC_SEGMENT_64
            0x19 => {
                let nsects = u64::from(u32_at(c, 64)?);
                if csize < 72 || nsects > (csize - 72) / 80 {
                    return None;
                }
                let filesize = u64_at(c, 48)?;
                if until_nul(&c[8..24]) == "__DWARF" {
                    z.has_symbols = true;
                    if filesize <= len {
                        z.drop = z.drop.saturating_add(filesize).min(len);
                        z.debug = z.debug.saturating_add(filesize).min(len);
                    }
                }
                for s in c[72..].as_chunks::<80>().0.iter().take(nsects as usize) {
                    let sz = u64_at(s, 40)?;
                    let named =
                        until_nul(&s[..16]) == "__text" && until_nul(&s[16..32]) == "__TEXT";
                    if named && sz <= len {
                        z.text += sz;
                    }
                }
            }
            // LC_SYMTAB
            0x02 => {
                if csize < 24 || seen_symtab {
                    return None;
                }
                seen_symtab = true;
                let (n, strs) = (u64::from(u32_at(c, 12)?), u64::from(u32_at(c, 20)?));
                z.has_symbols |= n > 0;
                if strs <= len && n <= (len - strs) / 16 {
                    z.drop = z.drop.saturating_add(n * 16 + strs).min(len);
                }
            }
            // LC_LOAD_DYLIB, LC_LOAD_WEAK_DYLIB, LC_REEXPORT_DYLIB, and the two not listed as needed
            // (LC_ID_DYLIB, LC_LOAD_UPWARD_DYLIB), whose shape is still validated.
            0x0c | 0x8000_0018 | 0x8000_001f | 0x0d | 0x8000_0023 => {
                let off = u64::from(u32_at(c, 8)?);
                if csize < 24 || off < 24 || off >= csize || !c[off as usize..].contains(&0) {
                    return None;
                }
                if cmd != 0x0d && cmd != 0x8000_0023 {
                    let name = until_nul(&c[off as usize..]);
                    push_unique(&mut needed, crate::binary::basename(&name).into());
                }
            }
            // LC_LOAD_DYLINKER
            0x0e => dylinker = true,
            _ => {}
        }
    }
    if at != size {
        return None;
    }
    let linkage = if dylinker || !needed.is_empty() {
        "dynamic"
    } else {
        "static"
    };
    Some(z.meta(
        path,
        "Mach-O 64",
        macho_arch(u32_at(b, 4)?),
        len,
        linkage,
        needed,
    ))
}

fn pe_arch(machine: u16) -> &'static str {
    match machine {
        0x8664 => "x86_64",
        0xaa64 => "aarch64",
        _ => "unknown",
    }
}

struct PeSection {
    name: String,
    vsize: u32,
    va: u32,
    raw_size: u32,
    raw_ptr: u32,
    flags: u32,
}

struct Pe<'a> {
    b: &'a [u8],
    sections: Vec<PeSection>,
    header_limit: u64,
}

impl Pe<'_> {
    fn offset(&self, rva: u32) -> Option<u64> {
        let r = u64::from(rva);
        if r < self.header_limit {
            return Some(r);
        }
        let s = self.sections.iter().find(|s| {
            let size = if s.vsize != 0 { s.vsize } else { s.raw_size };
            rva >= s.va && rva - s.va < size
        })?;
        let delta = rva - s.va;
        let off = u64::from(s.raw_ptr) + u64::from(delta);
        (delta < s.raw_size && off < self.b.len() as u64).then_some(off)
    }

    /// Collects DLL names from an import (or delay-import) descriptor table.
    fn dlls(&self, rva: u32, size: u32, stride: u64, name_at: u64, out: &mut Vec<String>) {
        let Some(base) = self.offset(rva).filter(|_| rva != 0) else {
            return;
        };
        let end = (base + u64::from(size)).min(self.b.len() as u64);
        let field = |at| u32_at(self.b, at).unwrap_or(0);
        let import = stride == 20;
        for cur in (0..4096).map(|i| base + i * stride) {
            if cur + stride > end {
                return;
            }
            let name = field(cur + name_at);
            if name == 0 && (!import || field(cur) == 0 && field(cur + 16) == 0) {
                return;
            }
            if let Some(off) = self.offset(name).filter(|_| name != 0) {
                push_unique(out, table_str(self.b, off, 260, 0));
            }
        }
    }
}

fn pe(path: &str, b: &[u8]) -> Option<BinaryMeta> {
    let len = b.len() as u64;
    if u16_at(b, 0)? != 0x5a4d {
        return None;
    }
    let pe = u64::from(u32_at(b, 0x3c)?);
    if u32_at(b, pe)? != 0x4550 {
        return None;
    }
    let opt = pe + 24;
    let opt_size = u64::from(u16_at(b, pe + 20)?);
    let plus = match u16_at(b, opt)? {
        0x20b => true,
        0x10b => false,
        _ => return None,
    };
    let fixed = if plus { 112 } else { 96 };
    if opt_size < fixed || span(b, opt, opt_size).is_none() {
        return None;
    }
    let dirs = u64::from(u32_at(b, opt + fixed - 4)?);
    let nsec = u64::from(u16_at(b, pe + 6)?);
    let table = opt + opt_size;
    if dirs > (opt_size - fixed) / 8 || nsec > (len - table) / 40 {
        return None;
    }
    if !plus {
        return Some(header_only(path, "other", "unknown", len, "unknown"));
    }
    let mut z = Sizes::default();
    // COFF symbols, followed by their string table.
    let (sym, nsym) = (
        u64::from(u32_at(b, pe + 12)?),
        u64::from(u32_at(b, pe + 16)?),
    );
    let mut strings = (0, 0);
    if sym > 0 && nsym > 0 && span(b, sym, nsym * 18).is_some() {
        z.has_symbols = true;
        z.drop += nsym * 18;
        let at = sym + nsym * 18;
        let size = u64::from(u32_at(b, at).unwrap_or(0));
        if size >= 4 && span(b, at, size).is_some() {
            z.drop += size;
            strings = (at, size);
        }
    }
    let mut header_limit = u64::from(u32_at(b, opt + 60)?).min(len);
    let mut sections = vec![];
    for at in (0..nsec).map(|i| table + i * 40) {
        let raw = until_nul(span(b, at, 8)?);
        let long = raw
            .strip_prefix('/')
            .filter(|d| !d.is_empty() && d.bytes().all(|c| c.is_ascii_digit()))
            .and_then(|d| d.parse().ok())
            .map(|d| table_str(b, strings.0, strings.1, d))
            .filter(|s| !s.is_empty());
        let s = PeSection {
            name: long.unwrap_or(raw),
            vsize: u32_at(b, at + 8)?,
            va: u32_at(b, at + 12)?,
            raw_size: u32_at(b, at + 16)?,
            raw_ptr: u32_at(b, at + 20)?,
            flags: u32_at(b, at + 36)?,
        };
        header_limit = header_limit.min(u64::from(s.va));
        sections.push(s);
    }
    let mut idata = (0, 0);
    for s in &sections {
        let (raw, v) = (u64::from(s.raw_size), u64::from(s.vsize));
        let code = s.flags & 0x2000_0020 == 0x2000_0020 || s.name == ".text";
        let debug = [".debug", ".zdebug"].iter().any(|p| s.name.starts_with(p));
        if s.flags & 0x80 == 0 && raw > 0 && code {
            let size = if v > 0 && v <= raw { v } else { raw };
            z.text += if size <= len { size } else { 0 };
        } else if debug || s.name == ".pdb" {
            z.has_symbols = true;
            if raw <= len {
                z.drop += raw;
                z.debug += raw;
            }
        }
        if s.name == ".idata" && idata.0 == 0 {
            idata = (s.va, if s.vsize > 0 { s.vsize } else { s.raw_size });
        }
    }
    if z.text == 0 {
        let size = u64::from(u32_at(b, opt + 4)?);
        z.text = if size <= len { size } else { 0 };
    }
    let dir = |i: u64| {
        let at = opt + fixed + i * 8;
        if dirs > i {
            (u32_at(b, at).unwrap_or(0), u32_at(b, at + 4).unwrap_or(0))
        } else {
            (0, 0)
        }
    };
    let mut import = dir(1);
    if import.0 == 0 && idata.0 > 0 {
        import = idata;
    }
    let img = Pe {
        b,
        sections,
        header_limit,
    };
    let mut needed = vec![];
    img.dlls(import.0, import.1, 20, 12, &mut needed);
    let delay = dir(13);
    img.dlls(delay.0, delay.1, 32, 4, &mut needed);
    let linkage = if !needed.is_empty() || import.0 != 0 {
        "dynamic"
    } else {
        "static"
    };
    Some(z.meta(
        path,
        "PE32+",
        pe_arch(u16_at(b, pe + 4)?),
        len,
        linkage,
        needed,
    ))
}

/// The COFF machine of an image whose PE32+ headers are recognizable but malformed.
fn broken_pe_machine(b: &[u8]) -> Option<u16> {
    if b.len() < 64 || u16_at(b, 0)? != 0x5a4d {
        return None;
    }
    let pe = u64::from(u32_at(b, 0x3c)?);
    let opt_size = u64::from(u16_at(b, pe + 20)?);
    let ok = u32_at(b, pe)? == 0x4550
        && opt_size >= 2
        && span(b, pe + 24, opt_size).is_some()
        && u16_at(b, pe + 24)? == 0x20b;
    ok.then(|| u16_at(b, pe + 4)).flatten()
}

pub fn inspect(path: &str, b: &[u8]) -> BinaryMeta {
    let len = b.len() as u64;
    if len >= 64 && b.starts_with(b"\x7fELF\x02\x01") {
        return elf64(path, b).unwrap_or_else(|| {
            header_only(
                path,
                "ELF64",
                elf_arch(u16_at(b, 18).unwrap_or(0)),
                len,
                "unknown",
            )
        });
    }
    if len >= 32 && u32_at(b, 0) == Some(0xfeed_facf) {
        return macho64(path, b).unwrap_or_else(|| {
            let arch = macho_arch(u32_at(b, 4).unwrap_or(0));
            header_only(path, "Mach-O 64", arch, len, "unknown")
        });
    }
    if let Some(m) = pe(path, b) {
        return m;
    }
    if let Some(machine) = broken_pe_machine(b) {
        return header_only(path, "PE32+", pe_arch(machine), len, "unknown");
    }
    if let Some(rest) = b.strip_prefix(b"#!") {
        let line = rest.split(|c| matches!(c, b'\n' | b'\r')).next().unwrap();
        let interp = String::from_utf8_lossy(line).trim().to_string();
        return BinaryMeta {
            text_bytes: len,
            needed_libs: if interp.is_empty() {
                vec![]
            } else {
                vec![interp]
            },
            ..header_only(path, "script", "noarch", len, "script")
        };
    }
    header_only(path, "other", "unknown", len, "unknown")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put(b: &mut Vec<u8>, at: usize, v: &[u8]) {
        if b.len() < at + v.len() {
            b.resize(at + v.len(), 0);
        }
        b[at..at + v.len()].copy_from_slice(v);
    }

    /// An ELF64 with .text (0x100 bytes), .debug_info, .symtab, .dynamic and its string table.
    fn elf(needed: bool) -> Vec<u8> {
        let mut b = vec![];
        put(&mut b, 0, b"\x7fELF\x02\x01\x01");
        put(&mut b, 16, &3u16.to_le_bytes());
        put(&mut b, 18, &62u16.to_le_bytes());
        put(&mut b, 40, &0x400u64.to_le_bytes());
        put(&mut b, 58, &64u16.to_le_bytes());
        put(&mut b, 60, &7u16.to_le_bytes());
        put(&mut b, 62, &6u16.to_le_bytes());
        put(&mut b, 0x200, b"\0libc.so.6\0");
        let tag = u64::from(needed);
        put(&mut b, 0x220, &tag.to_le_bytes());
        put(&mut b, 0x228, &1u64.to_le_bytes());
        put(&mut b, 0x230, &[0; 16]);
        let names = b"\0.text\0.debug_info\0.symtab\0.dynamic\0";
        put(&mut b, 0x300, names);
        let mut sh =
            |i: usize, name: u32, kind: u32, flags: u64, off: u64, size: u64, link: u32| {
                let at = 0x400 + i * 64;
                put(&mut b, at, &name.to_le_bytes());
                put(&mut b, at + 4, &kind.to_le_bytes());
                put(&mut b, at + 8, &flags.to_le_bytes());
                put(&mut b, at + 24, &off.to_le_bytes());
                put(&mut b, at + 32, &size.to_le_bytes());
                put(&mut b, at + 40, &link.to_le_bytes());
                put(&mut b, at + 60, &[0; 4]);
            };
        sh(1, 1, 1, 6, 0x100, 0x100, 0);
        sh(2, 7, 1, 0, 0x200, 0x10, 0);
        sh(3, 19, 2, 0, 0x210, 0x8, 0);
        sh(4, 27, 6, 2, 0x220, 0x20, 5);
        sh(5, 0, 3, 2, 0x200, 11, 0);
        sh(6, 0, 3, 0, 0x300, names.len() as u64, 0);
        b
    }

    #[test]
    fn elf_sizes_and_linkage() {
        let m = inspect("x", &elf(true));
        assert_eq!((m.format.as_str(), m.arch.as_str()), ("ELF64", "x86_64"));
        assert_eq!((m.text_bytes, m.debug_bytes), (0x100, 0x10));
        assert_eq!(m.stripped_bytes, m.file_bytes - 0x18);
        assert!(!m.is_stripped && m.linkage == "dynamic");
        assert_eq!(m.needed_libs, ["libc.so.6"]);
        assert_eq!(inspect("x", &elf(false)).linkage, "static-pie");
    }

    #[test]
    fn truncated_images_report_unknown_linkage() {
        let m = inspect("x", &elf(true)[..0x300]);
        assert_eq!(
            (m.format.as_str(), m.linkage.as_str()),
            ("ELF64", "unknown")
        );
        let mut b = vec![0u8; 40];
        put(&mut b, 0, &0xfeed_facfu32.to_le_bytes());
        put(&mut b, 4, &0x0100_000cu32.to_le_bytes());
        put(&mut b, 20, &999u32.to_le_bytes());
        let m = inspect("x", &b);
        assert_eq!(
            (m.arch.as_str(), m.linkage.as_str()),
            ("aarch64", "unknown")
        );
    }

    #[test]
    fn scripts_and_plain_files() {
        let m = inspect("s", b"#! /bin/sh -e\necho\n");
        assert_eq!((m.linkage.as_str(), m.arch.as_str()), ("script", "noarch"));
        assert_eq!(m.needed_libs, ["/bin/sh -e"]);
        assert_eq!(inspect("s", b"hello").format, "other");
        assert_eq!(inspect("s", b"").format, "other");
    }

    /// Any prefix or single-byte corruption must be answered, never panic.
    #[test]
    fn corrupted_images_never_panic() {
        let mut seeds = vec![elf(true)];
        seeds.push(std::fs::read(std::env::current_exe().unwrap()).unwrap()[..8192].to_vec());
        let mut p = vec![0u8; 0x400];
        put(&mut p, 0, b"MZ");
        put(&mut p, 0x3c, &0x40u32.to_le_bytes());
        put(&mut p, 0x40, b"PE\0\0\x64\x86\x01");
        put(&mut p, 0x54, &0xf0u16.to_le_bytes());
        put(&mut p, 0x58, &0x20bu16.to_le_bytes());
        put(&mut p, 0x58 + 108, &16u32.to_le_bytes());
        put(&mut p, 0x148, b".text\0\0\0\x10\0\0\0\0\x10\0\0\x20");
        assert_eq!(inspect("p", &p).format, "PE32+");
        seeds.push(p);
        let mut rng = crate::rng::Rng::seeded(11);
        for s in seeds {
            for n in (0..s.len()).step_by(7) {
                inspect("x", &s[..n]);
            }
            for _ in 0..20_000 {
                let mut m = s.clone();
                for _ in 0..3 {
                    let at = rng.below(m.len().min(0x600) as u64) as usize;
                    m[at] = [0, 0xff, 0x7f, rng.next() as u8][rng.below(4) as usize];
                }
                inspect("x", &m);
            }
        }
    }
}
