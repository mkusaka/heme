//! ELF64 little-endian headers, including the extended section and program header counts.
use super::{cstr, span, u16_le, u32_le, u64_le};

pub const MAGIC: u32 = 0x464C_457F;
pub const CLASS64: u8 = 2;
pub const DATA_2LSB: u8 = 1;
const VERSION_CURRENT: u8 = 1;
pub const ET_DYN: u16 = 3;
pub const EM_X86_64: u16 = 62;
pub const EM_AARCH64: u16 = 183;
pub const PT_DYNAMIC: u32 = 2;
pub const PT_INTERP: u32 = 3;
pub const SHT_PROGBITS: u32 = 1;
pub const SHT_SYMTAB: u32 = 2;
pub const SHT_DYNAMIC: u32 = 6;
pub const SHT_NOBITS: u32 = 8;
pub const SHT_DYNSYM: u32 = 11;
pub const DT_NEEDED: u64 = 1;
/// The real index lives in section 0.
const SHN_XINDEX: u16 = 0xFFFF;

#[derive(Clone, Copy, Debug)]
pub struct Ehdr {
    pub e_type: u16,
    pub e_machine: u16,
    pub e_entry: u64,
    pub e_phoff: u64,
    pub e_shoff: u64,
    pub e_phentsize: u16,
    pub e_phnum: u16,
    pub e_shentsize: u16,
    /// Resolved through section 0 when the header field cannot hold it.
    pub e_shnum: u64,
    /// Resolved through section 0 likewise.
    pub e_shstrndx: u64,
}

#[derive(Clone, Copy, Debug)]
pub struct Phdr {
    pub p_type: u32,
    pub p_flags: u32,
    pub p_offset: u64,
    pub p_vaddr: u64,
    pub p_filesz: u64,
    pub p_memsz: u64,
}

#[derive(Clone, Copy, Debug)]
pub struct Shdr {
    pub sh_name: u32,
    pub sh_type: u32,
    pub sh_flags: u64,
    pub sh_addr: u64,
    pub sh_offset: u64,
    pub sh_size: u64,
    pub sh_link: u32,
    pub sh_info: u32,
}

#[derive(Debug)]
pub struct File {
    pub ehdr: Ehdr,
    pub phdrs: Vec<Phdr>,
    pub shdrs: Vec<Shdr>,
}

fn read_shdr(b: &[u8], at: u64) -> Option<Shdr> {
    let e = span(b, at, 64)?;
    Some(Shdr {
        sh_name: u32_le(e, 0)?,
        sh_type: u32_le(e, 4)?,
        sh_flags: u64_le(e, 8)?,
        sh_addr: u64_le(e, 16)?,
        sh_offset: u64_le(e, 24)?,
        sh_size: u64_le(e, 32)?,
        sh_link: u32_le(e, 40)?,
        sh_info: u32_le(e, 44)?,
    })
}

fn read_phdr(b: &[u8], at: u64) -> Option<Phdr> {
    let e = span(b, at, 56)?;
    Some(Phdr {
        p_type: u32_le(e, 0)?,
        p_flags: u32_le(e, 4)?,
        p_offset: u64_le(e, 8)?,
        p_vaddr: u64_le(e, 16)?,
        p_filesz: u64_le(e, 32)?,
        p_memsz: u64_le(e, 40)?,
    })
}

/// Reads the header and both tables. `None` for another format or a table outside the file.
pub fn parse(b: &[u8]) -> Option<File> {
    if b.len() < 64
        || u32_le(b, 0)? != MAGIC
        || (b[4], b[5], b[6]) != (CLASS64, DATA_2LSB, VERSION_CURRENT)
    {
        return None;
    }
    let len = b.len() as u64;
    let mut ehdr = Ehdr {
        e_type: u16_le(b, 16)?,
        e_machine: u16_le(b, 18)?,
        e_entry: u64_le(b, 24)?,
        e_phoff: u64_le(b, 32)?,
        e_shoff: u64_le(b, 40)?,
        e_phentsize: u16_le(b, 54)?,
        e_phnum: u16_le(b, 56)?,
        e_shentsize: u16_le(b, 58)?,
        e_shnum: u16_le(b, 60)?.into(),
        e_shstrndx: u16_le(b, 62)?.into(),
    };
    if (ehdr.e_shnum > 0 && ehdr.e_shoff == 0) || (ehdr.e_phnum > 0 && ehdr.e_phoff == 0) {
        return None;
    }
    let mut shdrs: Vec<Shdr> = vec![];
    if ehdr.e_shoff != 0 {
        let size = u64::from(ehdr.e_shentsize);
        if size < 64 {
            return None;
        }
        let room = len.checked_sub(ehdr.e_shoff)? / size;
        if ehdr.e_shnum.max(1) > room {
            return None;
        }
        if ehdr.e_shnum == 0 {
            // Too many sections for 16 bits: section 0 holds the count.
            ehdr.e_shnum = read_shdr(b, ehdr.e_shoff)?.sh_size;
            if ehdr.e_shnum == 0 || ehdr.e_shnum > room {
                return None;
            }
        }
        shdrs = (0..ehdr.e_shnum)
            .map(|i| read_shdr(b, ehdr.e_shoff + i * size))
            .collect::<Option<_>>()?;
        if ehdr.e_shstrndx == u64::from(SHN_XINDEX) {
            ehdr.e_shstrndx = shdrs[0].sh_link.into();
        }
    }
    let mut phdrs = vec![];
    if ehdr.e_phoff != 0 {
        let size = u64::from(ehdr.e_phentsize);
        let count = if ehdr.e_phnum == SHN_XINDEX {
            shdrs.first()?.sh_info.into()
        } else {
            u64::from(ehdr.e_phnum)
        };
        if size < 56 {
            return None;
        }
        let room = len.checked_sub(ehdr.e_phoff)? / size;
        if room == 0 || count > room {
            return None;
        }
        phdrs = (0..count)
            .map(|i| read_phdr(b, ehdr.e_phoff + i * size))
            .collect::<Option<_>>()?;
    }
    Some(File { ehdr, phdrs, shdrs })
}

impl File {
    /// The name of section `index`, through the section-header string table.
    pub fn section_name(&self, b: &[u8], index: usize) -> Option<String> {
        let sh = self.shdrs.get(index)?;
        let table = match self.ehdr.e_shstrndx {
            0 => return None,
            i => self.shdrs.get(usize::try_from(i).ok()?)?,
        };
        let left = table.sh_size.checked_sub(sh.sh_name.into())?;
        if left == 0 {
            return None;
        }
        cstr(b, table.sh_offset.checked_add(sh.sh_name.into())?, left)
    }

    /// The contents of section `index`; `None` when it has none in the file.
    pub fn section_bytes<'a>(&self, b: &'a [u8], index: usize) -> Option<&'a [u8]> {
        let sh = self.shdrs.get(index)?;
        if sh.sh_type == SHT_NOBITS {
            return None;
        }
        span(b, sh.sh_offset, sh.sh_size)
    }

    pub fn find_phdr(&self, p_type: u32) -> Option<&Phdr> {
        self.phdrs.iter().find(|p| p.p_type == p_type)
    }
}
