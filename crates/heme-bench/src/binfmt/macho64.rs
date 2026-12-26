//! Thin Mach-O 64 little-endian images. Load commands are walked by one cursor, bounded by the
//! header's own `sizeofcmds`; a malformed command refuses the whole image.
use super::{span, u32_le, u64_le, until_nul};

pub const MAGIC_64: u32 = 0xFEED_FACF;
pub const CPU_TYPE_X86_64: u32 = 0x0100_0007;
pub const CPU_TYPE_ARM64: u32 = 0x0100_000C;
pub const HEADER_LEN: u64 = 32;
const SECTION_LEN: u64 = 80;
const DYLD_INFO_LEN: u32 = 48;

pub const LC_SEGMENT_64: u32 = 0x19;
pub const LC_SYMTAB: u32 = 0x02;
pub const LC_DYSYMTAB: u32 = 0x0B;
pub const LC_LOAD_DYLIB: u32 = 0x0C;
pub const LC_ID_DYLIB: u32 = 0x0D;
pub const LC_LOAD_DYLINKER: u32 = 0x0E;
pub const LC_SUB_UMBRELLA: u32 = 0x13;
pub const LC_SUB_LIBRARY: u32 = 0x15;
pub const LC_UUID: u32 = 0x1B;
pub const LC_CODE_SIGNATURE: u32 = 0x1D;
pub const LC_DYLD_INFO: u32 = 0x22;
pub const LC_BUILD_VERSION: u32 = 0x32;
pub const LC_LOAD_WEAK_DYLIB: u32 = 0x8000_0018;
pub const LC_REEXPORT_DYLIB: u32 = 0x8000_001F;
pub const LC_DYLD_INFO_ONLY: u32 = 0x8000_0022;
pub const LC_LOAD_UPWARD_DYLIB: u32 = 0x8000_0023;
pub const LC_MAIN: u32 = 0x8000_0028;
pub const LC_DYLD_EXPORTS_TRIE: u32 = 0x8000_0033;
pub const LC_DYLD_CHAINED_FIXUPS: u32 = 0x8000_0034;

#[derive(Clone, Copy, Debug)]
pub struct Header {
    pub cputype: u32,
    pub filetype: u32,
    pub ncmds: u32,
    pub sizeofcmds: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct Segment {
    pub command_offset: u64,
    pub segname: [u8; 16],
    pub vmaddr: u64,
    pub vmsize: u64,
    pub fileoff: u64,
    pub filesize: u64,
    pub nsects: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct Section {
    pub sectname: [u8; 16],
    pub segname: [u8; 16],
    pub addr: u64,
    pub size: u64,
    pub offset: u32,
    pub flags: u32,
}

#[derive(Clone, Debug)]
pub struct Dylib {
    pub cmd: u32,
    pub name: String,
    pub current_version: u32,
    pub compatibility_version: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct BuildVersion {
    pub platform: u32,
    pub minos: u32,
    pub sdk: u32,
    pub ntools: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct Symtab {
    pub symoff: u32,
    pub nsyms: u32,
    pub stroff: u32,
    pub strsize: u32,
}

/// A linkedit range and the load command that names it.
#[derive(Clone, Copy, Debug)]
pub struct LinkeditData {
    pub command_offset: u64,
    pub dataoff: u32,
    pub datasize: u32,
}

/// The region that a header declares for its load commands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LoadCommands {
    pub first: u64,
    pub end: u64,
    pub count: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct Cursor {
    bounds: LoadCommands,
    pub at: u64,
    pub seen: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LoadCommand {
    pub cmd: u32,
    pub at: u64,
    pub size: u32,
}

#[derive(Debug)]
pub struct File {
    pub header: Header,
    pub slice_offset: u64,
    pub slice_size: u64,
    pub segments: Vec<Segment>,
    pub sections: Vec<Section>,
    pub dylibs: Vec<Dylib>,
    pub build: Option<BuildVersion>,
    pub uuid: Option<[u8; 16]>,
    pub entryoff: Option<u64>,
    pub symtab: Option<Symtab>,
    pub code_signature: Option<LinkeditData>,
    pub chained_fixups: Option<LinkeditData>,
    /// `(dataoff, datasize)`.
    pub export_trie: Option<(u32, u32)>,
}

impl Segment {
    pub fn name(&self) -> String {
        until_nul(&self.segname)
    }
}
impl Section {
    pub fn name(&self) -> String {
        until_nul(&self.sectname)
    }
    pub fn segment_name(&self) -> String {
        until_nul(&self.segname)
    }
}

/// `None` when the declared commands run past the slice.
pub fn load_commands_at(off: u64, size: u64, h: &Header) -> Option<LoadCommands> {
    let commands = u64::from(h.sizeofcmds);
    if commands > size.checked_sub(HEADER_LEN)? {
        return None;
    }
    let first = off.checked_add(HEADER_LEN)?;
    Some(LoadCommands {
        first,
        end: first.checked_add(commands)?,
        count: h.ncmds,
    })
}

impl LoadCommands {
    pub fn cursor(self) -> Cursor {
        Cursor {
            bounds: self,
            at: self.first,
            seen: 0,
        }
    }
}

impl Cursor {
    pub fn done(&self) -> bool {
        self.seen >= self.bounds.count
    }
    /// Whether the commands filled the declared region exactly.
    pub fn exhausted(&self) -> bool {
        self.done() && self.at == self.bounds.end
    }
    /// The next command. A malformed one answers `None` and leaves the cursor where it was.
    pub fn next(&mut self, b: &[u8]) -> Option<LoadCommand> {
        let left = self.bounds.end.checked_sub(self.at)?;
        if self.done() || left < 8 {
            return None;
        }
        let (cmd, size) = (u32_le(b, self.at)?, u32_le(b, self.at + 4)?);
        if size < 8 || !size.is_multiple_of(4) || u64::from(size) > left {
            return None;
        }
        let at = self.at;
        self.at += u64::from(size);
        self.seen += 1;
        Some(LoadCommand { cmd, at, size })
    }
}

/// The NUL-terminated string that `lc` stores at the offset in its first field. `head` is the size
/// of the command's fixed part.
fn command_str(b: &[u8], lc: LoadCommand, head: u32) -> Option<&[u8]> {
    let off = u32_le(b, lc.at + 8)?;
    if lc.size < head || off < head || off >= lc.size {
        return None;
    }
    let s = span(b, lc.at + u64::from(off), u64::from(lc.size - off))?;
    Some(&s[..s.iter().position(|c| *c == 0)?])
}

fn segment(b: &[u8], lc: LoadCommand, out: &mut Vec<Section>) -> Option<Segment> {
    let c = span(b, lc.at, lc.size.into())?;
    if c.len() < 72 {
        return None;
    }
    let nsects = u32_le(c, 64)?;
    if u64::from(nsects) > (u64::from(lc.size) - 72) / SECTION_LEN {
        return None;
    }
    for i in 0..u64::from(nsects) {
        let s = span(c, 72 + i * SECTION_LEN, SECTION_LEN)?;
        out.push(Section {
            sectname: *s.first_chunk()?,
            segname: *s[16..].first_chunk()?,
            addr: u64_le(s, 32)?,
            size: u64_le(s, 40)?,
            offset: u32_le(s, 48)?,
            flags: u32_le(s, 64)?,
        });
    }
    Some(Segment {
        command_offset: lc.at,
        segname: *c[8..].first_chunk()?,
        vmaddr: u64_le(c, 24)?,
        vmsize: u64_le(c, 32)?,
        fileoff: u64_le(c, 40)?,
        filesize: u64_le(c, 48)?,
        nsects,
    })
}

/// Parses the image in `b[off..off + size]`. Commands that may appear once refuse a duplicate.
pub fn parse_at(b: &[u8], off: u64, size: u64) -> Option<File> {
    span(b, off, size).filter(|s| s.len() as u64 >= HEADER_LEN)?;
    if u32_le(b, off)? != MAGIC_64 {
        return None;
    }
    let header = Header {
        cputype: u32_le(b, off + 4)?,
        filetype: u32_le(b, off + 12)?,
        ncmds: u32_le(b, off + 16)?,
        sizeofcmds: u32_le(b, off + 20)?,
    };
    let mut f = File {
        header,
        slice_offset: off,
        slice_size: size,
        segments: vec![],
        sections: vec![],
        dylibs: vec![],
        build: None,
        uuid: None,
        entryoff: None,
        symtab: None,
        code_signature: None,
        chained_fixups: None,
        export_trie: None,
    };
    let (mut linkedit, mut dysymtab) = (false, false);
    let mut trie: Option<(u32, u32)> = None;
    let mut info: Option<(u32, u32)> = None;
    let mut cmds = load_commands_at(off, size, &header)?.cursor();
    while !cmds.done() {
        let lc = cmds.next(b)?;
        let field = |o: u64| u32_le(b, lc.at + o);
        // A fixed part shorter than the command's fields, or a second copy of a unique command.
        let refuse = |head: u32, seen: bool| (lc.size >= head && !seen).then_some(());
        let data = || {
            Some(LinkeditData {
                command_offset: lc.at,
                dataoff: field(8)?,
                datasize: field(12)?,
            })
        };
        match lc.cmd {
            LC_SEGMENT_64 => {
                let s = segment(b, lc, &mut f.sections)?;
                if s.segname.starts_with(b"__LINKEDIT\0") {
                    refuse(72, linkedit)?;
                    linkedit = true;
                }
                f.segments.push(s);
            }
            LC_SYMTAB => {
                refuse(24, f.symtab.is_some())?;
                f.symtab = Some(Symtab {
                    symoff: field(8)?,
                    nsyms: field(12)?,
                    stroff: field(16)?,
                    strsize: field(20)?,
                });
            }
            LC_DYSYMTAB => {
                refuse(80, dysymtab)?;
                dysymtab = true;
            }
            LC_LOAD_DYLIB | LC_ID_DYLIB | LC_LOAD_WEAK_DYLIB | LC_REEXPORT_DYLIB
            | LC_LOAD_UPWARD_DYLIB => {
                let name = command_str(b, lc, 24)?;
                f.dylibs.push(Dylib {
                    cmd: lc.cmd,
                    name: String::from_utf8_lossy(name).into_owned(),
                    current_version: field(16)?,
                    compatibility_version: field(20)?,
                });
            }
            LC_SUB_UMBRELLA | LC_SUB_LIBRARY => {
                command_str(b, lc, 12)?;
            }
            LC_BUILD_VERSION => {
                refuse(24, false)?;
                let ntools = field(20)?;
                if ntools > (lc.size - 24) / 8 {
                    return None;
                }
                f.build = Some(BuildVersion {
                    platform: field(8)?,
                    minos: field(12)?,
                    sdk: field(16)?,
                    ntools,
                });
            }
            LC_UUID => {
                refuse(24, f.uuid.is_some())?;
                f.uuid = Some(*span(b, lc.at + 8, 16)?.first_chunk()?);
            }
            LC_MAIN => {
                refuse(24, f.entryoff.is_some())?;
                f.entryoff = Some(u64_le(b, lc.at + 8)?);
            }
            LC_CODE_SIGNATURE => {
                refuse(16, f.code_signature.is_some())?;
                f.code_signature = Some(data()?);
            }
            LC_DYLD_CHAINED_FIXUPS => {
                refuse(16, f.chained_fixups.is_some())?;
                f.chained_fixups = Some(data()?);
            }
            // The two ways to name an export trie must not disagree.
            LC_DYLD_EXPORTS_TRIE => {
                refuse(16, trie.is_some())?;
                let t = (field(8)?, field(12)?);
                if info.is_some_and(|i| t.1 == 0 || i.1 != 0) {
                    return None;
                }
                trie = Some(t);
            }
            LC_DYLD_INFO | LC_DYLD_INFO_ONLY => {
                refuse(DYLD_INFO_LEN, info.is_some())?;
                let i = (field(40)?, field(44)?);
                if trie.is_some_and(|t| t.1 == 0 || i.1 != 0) {
                    return None;
                }
                info = Some(i);
            }
            _ => {}
        }
    }
    if !cmds.exhausted() {
        return None;
    }
    if let (Some(_), Some(i)) = (trie, info)
        && u64::from(i.0) > size
    {
        return None;
    }
    f.export_trie = trie.or(info);
    Some(f)
}

impl File {
    pub fn load_commands(&self) -> Option<LoadCommands> {
        load_commands_at(self.slice_offset, self.slice_size, &self.header)
    }
}
