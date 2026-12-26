//! PE32 and PE32+ headers, the section table, and address translation.
use super::{span, u16_le, u32_le, u64_le, until_nul};

const DOS_MAGIC: u16 = 0x5A4D;
pub const SIGNATURE: u32 = 0x0000_4550;
const PE32_MAGIC: u16 = 0x010B;
pub const PE32_PLUS_MAGIC: u16 = 0x020B;
pub const MACHINE_AMD64: u16 = 0x8664;
pub const MACHINE_ARM64: u16 = 0xAA64;
const DIR_EXPORT: u64 = 0;
const DIR_IMPORT: u64 = 1;
const SCN_MEM_EXECUTE: u32 = 0x2000_0000;
const OPTIONAL_OFFSET: u64 = 24;
const SECTION_ENTRY: u64 = 40;

#[derive(Clone, Copy, Debug)]
pub struct Header {
    pub machine: u16,
    pub number_of_sections: u16,
    pub pointer_to_symbol_table: u32,
    pub number_of_symbols: u32,
    pub size_of_optional_header: u16,
    pub pe32_plus: bool,
    pub address_of_entry_point: u32,
    pub image_base: u64,
    pub size_of_headers: u32,
    pub checksum: u32,
    pub subsystem: u16,
    pub number_of_rva_and_sizes: u32,
    /// Where the data directories start.
    pub dirs_offset: u64,
}

#[derive(Clone, Copy, Debug)]
pub struct Section {
    pub name: [u8; 8],
    pub virtual_size: u32,
    pub virtual_address: u32,
    pub size_of_raw_data: u32,
    pub pointer_to_raw_data: u32,
    pub characteristics: u32,
}

#[derive(Debug)]
pub struct File {
    pub header: Header,
    pub sections: Vec<Section>,
    pub import_rva: u32,
    pub import_size: u32,
    pub export_rva: u32,
    pub export_size: u32,
    pub file_len: u64,
    /// Addresses below this map straight to the same file offset: the headers, cut at the lowest
    /// section and at the end of the file.
    pub header_limit: u64,
}

impl Section {
    pub fn name(&self) -> String {
        until_nul(&self.name)
    }
    pub fn executable(&self) -> bool {
        self.characteristics & SCN_MEM_EXECUTE != 0
    }
}

/// The `e_lfanew` pointer of a DOS header.
pub fn pe_offset(b: &[u8]) -> Option<u64> {
    if u16_le(b, 0)? != DOS_MAGIC {
        return None;
    }
    u32_le(b, 0x3C).map(u64::from)
}

fn decode_header(b: &[u8], pe: u64) -> Option<Header> {
    if u32_le(b, pe)? != SIGNATURE {
        return None;
    }
    let coff = pe + 4;
    let opt = pe + OPTIONAL_OFFSET;
    let opt_size = u16_le(b, coff + 16)?;
    let plus = match u16_le(b, opt)? {
        PE32_PLUS_MAGIC => true,
        PE32_MAGIC => false,
        _ => return None,
    };
    let fixed = if plus { 112 } else { 96 };
    if u64::from(opt_size) < fixed || span(b, opt, opt_size.into()).is_none() {
        return None;
    }
    let dirs = u32_le(b, opt + fixed - 4)?;
    if u64::from(dirs) > (u64::from(opt_size) - fixed) / 8 {
        return None;
    }
    let sections = u16_le(b, coff + 2)?;
    let table = opt + u64::from(opt_size);
    if u64::from(sections) > (b.len() as u64 - table) / SECTION_ENTRY {
        return None;
    }
    Some(Header {
        machine: u16_le(b, coff)?,
        number_of_sections: sections,
        pointer_to_symbol_table: u32_le(b, coff + 8)?,
        number_of_symbols: u32_le(b, coff + 12)?,
        size_of_optional_header: opt_size,
        pe32_plus: plus,
        address_of_entry_point: u32_le(b, opt + 16)?,
        image_base: if plus {
            u64_le(b, opt + 24)?
        } else {
            u32_le(b, opt + 28)?.into()
        },
        size_of_headers: u32_le(b, opt + 60)?,
        checksum: u32_le(b, opt + 64)?,
        subsystem: u16_le(b, opt + 68)?,
        number_of_rva_and_sizes: dirs,
        dirs_offset: opt + fixed,
    })
}

pub fn parse(b: &[u8]) -> Option<File> {
    let pe = pe_offset(b)?;
    let header = decode_header(b, pe)?;
    let table = pe + OPTIONAL_OFFSET + u64::from(header.size_of_optional_header);
    let mut header_limit = u64::from(header.size_of_headers).min(b.len() as u64);
    let mut sections = Vec::with_capacity(header.number_of_sections.into());
    for i in 0..u64::from(header.number_of_sections) {
        let e = span(b, table + i * SECTION_ENTRY, SECTION_ENTRY)?;
        let virtual_address = u32_le(e, 12)?;
        header_limit = header_limit.min(virtual_address.into());
        sections.push(Section {
            name: *e.first_chunk()?,
            virtual_size: u32_le(e, 8)?,
            virtual_address,
            size_of_raw_data: u32_le(e, 16)?,
            pointer_to_raw_data: u32_le(e, 20)?,
            characteristics: u32_le(e, 36)?,
        });
    }
    let dir = |i: u64| {
        if u64::from(header.number_of_rva_and_sizes) <= i {
            return (0, 0);
        }
        let word = |at| u32_le(b, header.dirs_offset + i * 8 + at).unwrap_or(0);
        (word(0), word(4))
    };
    let ((import_rva, import_size), (export_rva, export_size)) = (dir(DIR_IMPORT), dir(DIR_EXPORT));
    Some(File {
        header,
        sections,
        import_rva,
        import_size,
        export_rva,
        export_size,
        file_len: b.len() as u64,
        header_limit,
    })
}

impl File {
    /// The first section that holds `rva`.
    pub fn section_for_rva(&self, rva: u32) -> Option<&Section> {
        self.sections.iter().find(|s| {
            let len = match s.virtual_size {
                0 => s.size_of_raw_data,
                v => v,
            };
            rva.checked_sub(s.virtual_address).is_some_and(|d| d < len)
        })
    }

    /// The file offset of `rva`; `None` when no byte of the file backs it.
    pub fn rva_to_offset(&self, rva: u32) -> Option<u64> {
        if u64::from(rva) < self.header_limit {
            return Some(rva.into());
        }
        let s = self.section_for_rva(rva)?;
        let delta = rva - s.virtual_address;
        let off = u64::from(s.pointer_to_raw_data) + u64::from(delta);
        (delta < s.size_of_raw_data && off < self.file_len).then_some(off)
    }
}
