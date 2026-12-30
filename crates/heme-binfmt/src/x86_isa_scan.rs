//! `pkg/binfmt/x86_isa_scan.blood`.
use crate::*;

/// The ISA feature a flagged instruction requires.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IsaKind {
/// Any of AVX/AVX2/AVX-512 encoded with a two- or three-byte VEX prefix.
Vex,
/// AVX-512's four-byte EVEX prefix.
Evex,
/// BMI1 (`andn`, `bextr`, `blsi`, `blsmsk`, `blsr`, `tzcnt`).
Bmi1,
/// BMI2 (`bzhi`, `mulx`, `pdep`, `pext`, `rorx`, `sarx`, `shlx`, `shrx`).
Bmi2,
/// FMA3.
Fma,
/// TZCNT (F3 0F BC).
Tzcnt,
/// LZCNT (F3 0F BD).
Lzcnt,
/// POPCNT (F3 0F B8).
Popcnt,
/// MOVBE ([66] 0F 38 F0/F1).
Movbe,
/// CRC32 (F2 0F 38 F0/F1).
Crc32,
/// SSE3: prefix-dependent 0F opcodes (`movsldup`, `movddup`, `movshdup`, `haddpd`, `haddps`,
/// `hsubpd`, `hsubps`, `addsubpd`, `addsubps`, `lddqu`) and x87 `fisttp` (`DB`/`DD`/`DF /1`
/// with a memory ModRM operand).
Sse3,
/// SSSE3: the 66-prefixed horizontal-add, shuffle and sign opcodes of the 0F 38/0F 3A maps.
Ssse3,
/// SSE4.1: `ptest`, `round*`, `blend*`, `pmovsx`/`pmovzx`, `pmin`/`pmax`, `pmuldq`,
/// `pmulld` and `phminposuw`.
Sse41,
/// SSE4.2: `pcmpgtq` and the `pcmpestri`/`pcmpestrm`/`pcmpistri`/`pcmpistrm` opcodes.
Sse42,
/// Legacy-encoded AES-NI (`66 0F 38 DB..DF`, `66 0F 3A DF`); VEX `vaes*` stays [[IsaKind.Vex]].
Aes,
/// Legacy-encoded PCLMULQDQ (`66 0F 3A 44`); VEX `vpclmulqdq` stays [[IsaKind.Vex]].
Pclmul,
/// Legacy-encoded SHA-NI (`0F 38 C8..CD`, `0F 3A CC`, no mandatory prefix).
Sha,
/// Legacy-encoded ADX (`adcx` `66 0F 38 F6`, `adox` `F3 0F 38 F6`).
Adx,
/// Any other 0F 38/0F 3A opcode not classified above (MMX SSSE3, wrong-prefix encodings,
/// invalid register-form encodings of memory-only 0F 38 opcodes, and the remaining legacy-map
/// extensions), 3DNow! (`0F 0F /r ib`), SSE4a `EXTRQ`/`INSERTQ` (`66`/`F2 0F 78`/`79`), or AMD
/// XOP (`8F` maps 8 to 10), none of which is baseline.
LegacyExt,
}
rt::shown_piece!(IsaKind);
impl std::fmt::Display for IsaKind {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
IsaKind::Vex => f.write_str("IsaKind.Vex"),
IsaKind::Evex => f.write_str("IsaKind.Evex"),
IsaKind::Bmi1 => f.write_str("IsaKind.Bmi1"),
IsaKind::Bmi2 => f.write_str("IsaKind.Bmi2"),
IsaKind::Fma => f.write_str("IsaKind.Fma"),
IsaKind::Tzcnt => f.write_str("IsaKind.Tzcnt"),
IsaKind::Lzcnt => f.write_str("IsaKind.Lzcnt"),
IsaKind::Popcnt => f.write_str("IsaKind.Popcnt"),
IsaKind::Movbe => f.write_str("IsaKind.Movbe"),
IsaKind::Crc32 => f.write_str("IsaKind.Crc32"),
IsaKind::Sse3 => f.write_str("IsaKind.Sse3"),
IsaKind::Ssse3 => f.write_str("IsaKind.Ssse3"),
IsaKind::Sse41 => f.write_str("IsaKind.Sse41"),
IsaKind::Sse42 => f.write_str("IsaKind.Sse42"),
IsaKind::Aes => f.write_str("IsaKind.Aes"),
IsaKind::Pclmul => f.write_str("IsaKind.Pclmul"),
IsaKind::Sha => f.write_str("IsaKind.Sha"),
IsaKind::Adx => f.write_str("IsaKind.Adx"),
IsaKind::LegacyExt => f.write_str("IsaKind.LegacyExt"),
}
}
}

/// One flagged instruction: where it starts and what it needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IsaHit {
pub at: u64,
pub kind: IsaKind,
pub opcode: u32,
}
rt::shown_piece!(IsaHit);
impl std::fmt::Display for IsaHit {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "IsaHit {{ at: {}, kind: {}, opcode: {} }}", self.at, self.kind, self.opcode)
}
}

/// The whole scan: every hit, how many instructions were decoded, and how many bytes could not be.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IsaScan {
pub hits: Vec<IsaHit>,
pub instructions: u64,
pub undecodable: u64,
}
rt::shown_piece!(IsaScan);
impl std::fmt::Display for IsaScan {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "IsaScan {{ hits: {}, instructions: {}, undecodable: {} }}", rt::Shown(&self.hits), self.instructions, self.undecodable)
}
}

/// One printable string found in a binary.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FoundString {
pub offset: u64,
pub text: Str,
pub utf16: bool,
}
rt::shown_piece!(FoundString);
impl std::fmt::Display for FoundString {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "FoundString {{ offset: {}, text: {}, utf16: {} }}", self.offset, self.text, self.utf16)
}
}

/// One private-reference needle found inside a printable string.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LeakFind {
pub offset: u64,
pub needle: Str,
pub utf16: bool,
}
rt::shown_piece!(LeakFind);
impl std::fmt::Display for LeakFind {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "LeakFind {{ offset: {}, needle: {}, utf16: {} }}", self.offset, self.needle, self.utf16)
}
}

/// The decoded shape of one instruction.
#[derive(Clone, Copy, Debug)]
pub struct Instr {
pub len: u64,
pub kind: Option<IsaKind>,
pub opcode: u32,
}

// Bit flags: 1=other legacy, 2=66, 4=F2, 8=F3, 16=67, 32=REX, 64=REX.W.
// After `step_prefix_flags`, bits 4 (F2) and 8 (F3) are mutually exclusive (last wins).
pub(crate) const X86_PREFIX_LUT: [u8; 256] = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 1, 0, 32, 32, 32, 32, 32, 32, 32, 32, 96, 96, 96, 96, 96, 96, 96, 96, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 2, 16, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 4, 8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];

// 0=invalid in baseline 64-bit mode, 1..5=fixed len, 6=op16?3:5, 7=addr32?5:9,
// 8=rexw?9:(op16?3:5), 9=ModRM, 10=ModRM+1, 11=ModRM+(op16?2:4), 12=0xF6, 13=0xF7, 14=0x0F,
// 15=0xC5, 16=0xC4, 17=0x62, 18=0x8F (POP r/m or XOP), 19=0xDB/0xDD/0xDF (x87 / FISTTP).
pub(crate) const X86_OP1_LUT: [u8; 256] = [9, 9, 9, 9, 2, 6, 0, 0, 9, 9, 9, 9, 2, 6, 0, 14, 9, 9, 9, 9, 2, 6, 0, 0, 9, 9, 9, 9, 2, 6, 0, 0, 9, 9, 9, 9, 2, 6, 9, 0, 9, 9, 9, 9, 2, 6, 9, 0, 9, 9, 9, 9, 2, 6, 9, 0, 9, 9, 9, 9, 2, 6, 9, 0, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 0, 0, 17, 9, 9, 9, 9, 9, 6, 11, 2, 10, 1, 1, 1, 1, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 10, 11, 0, 10, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 18, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 0, 1, 1, 1, 1, 1, 7, 7, 7, 7, 1, 1, 1, 1, 2, 6, 1, 1, 1, 1, 1, 1, 2, 2, 2, 2, 2, 2, 2, 2, 8, 8, 8, 8, 8, 8, 8, 8, 10, 10, 3, 1, 16, 15, 10, 11, 4, 1, 3, 1, 1, 2, 0, 1, 9, 9, 9, 9, 0, 0, 0, 1, 9, 9, 9, 19, 9, 19, 9, 19, 2, 2, 2, 2, 2, 2, 2, 2, 5, 5, 0, 2, 1, 1, 1, 1, 9, 1, 9, 9, 1, 1, 12, 13, 1, 1, 1, 1, 1, 1, 9, 9];

// 0=ModRM, 1=ModRM+1, 2=len 2, 3=len 6, 4=SSE3 ModRM, 5=0x38/0x3A, 6=0xB8/0xBC/0xBD, 7=0x78/0x79 (SSE4a).
pub(crate) const X86_OP2_LUT: [u8; 256] = [0, 0, 0, 0, 0, 2, 2, 2, 2, 2, 0, 2, 0, 0, 2, 1, 0, 0, 4, 0, 0, 0, 4, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 2, 2, 2, 2, 2, 0, 2, 5, 0, 5, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 0, 0, 0, 2, 7, 7, 0, 0, 4, 4, 0, 0, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 2, 2, 0, 1, 0, 0, 0, 2, 2, 2, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 6, 0, 1, 0, 6, 6, 0, 0, 0, 0, 1, 0, 1, 1, 1, 0, 2, 2, 2, 2, 2, 2, 2, 2, 4, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 4, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];

/// Whether `b` is a legacy prefix the decoder accepts before an opcode.
#[inline]
pub fn is_legacy_prefix(b: u8) -> bool {
(X86_PREFIX_LUT[b as u64 as usize] & 0x1F) != 0
}

/// Whether `b` is a REX prefix (0x40..0x4F).
#[inline]
pub fn is_rex(b: u8) -> bool {
b >= 0x40 && b <= 0x4F
}

/// Architectural maximum length of a valid x86-64 instruction (Intel SDM Vol. 2A §2.3.11).
pub(crate) const X86_MAX_INSTR_LEN: u64 = 15;

/// Whether `b` is any prefix byte consumed before an opcode (legacy or REX).
#[inline]
pub(crate) fn is_prefix_byte(b: u8) -> bool {
X86_PREFIX_LUT[b as u64 as usize] != 0
}

/// Folds one `X86_PREFIX_LUT` entry into `pflags`: any prefix clears `REX.W` (only a REX
/// immediately before the opcode widens the operand), and `F2`/`F3` replace each other so the
/// last repeat prefix wins while preserving `66` and `67`.
#[inline]
pub(crate) fn step_prefix_flags(pflags: u8, pf: u8) -> u8 {
let add: u8 = if (pf & 32) != 0 {
pf & 64
} else {
pf
};
let keep: u8 = if (add & 0x0c) != 0 {
0xb3
} else {
0xbf
};
(pflags & keep) | add
}

/// Effective mandatory prefix for legacy `0F`, `0F 38`, and `0F 3A` opcodes.
/// `F2` and `F3` override `66` regardless of order, and the last of `F2`/`F3` wins.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MandatoryPrefix {
Bare,
Prefix66,
PrefixF2,
PrefixF3,
}

/// Resolves the effective mandatory prefix from `pflags` produced by [[step_prefix_flags]]
/// (where `F2` and `F3` are mutually exclusive).
pub(crate) fn mandatory_prefix(pflags: u8) -> MandatoryPrefix {
if (pflags & 4) != 0 {
MandatoryPrefix::PrefixF2
} else if (pflags & 8) != 0 {
MandatoryPrefix::PrefixF3
} else if (pflags & 2) != 0 {
MandatoryPrefix::Prefix66
} else {
MandatoryPrefix::Bare
}
}

/// Rejects encodings whose total length exceeds x86-64's 15-byte architectural maximum or the
/// bytes left in the buffer: a truncated trailing instruction is undecodable, never an
/// instruction that points past the end of the text.
#[inline(always)]
pub(crate) fn cap_x86_len(ins: Instr, rem: u64) -> Instr {
if ins.len > X86_MAX_INSTR_LEN || ins.len > rem {
Instr { len: 0, kind: None, opcode: ins.opcode }
} else {
ins
}
}

/// Decodes `0x8F`: `ModRM.reg == 0` is baseline `pop r/m`, map `8`..`10` is AMD XOP (`imm8`,
/// no immediate, or `imm32`, flagged `LegacyExt`), and other second bytes (`reg == 4` or reserved
/// XOP maps `11`..`31`) are undefined opcodes.
pub(crate) fn decode_escape_8f(code: &[u8], p: u64, prefix: u64, rem: u64) -> Instr {
if p + 1 >= code.len() as u64 {
return Instr { len: 0, kind: None, opcode: 0x8F };
}
let b1 = code[(p + 1) as usize];
let map = b1 & 0x1F;
if map < 8 {
if (b1 & 0x38) != 0 {
return Instr { len: 0, kind: None, opcode: 0x8F };
}
let m = modrm_bytes(code, p + 1);
if m == 0 {
return Instr { len: 0, kind: None, opcode: 0x8F };
}
return cap_x86_len(Instr { len: prefix + 1 + m, kind: None, opcode: 0x8F }, rem);
}
if map > 10 || p + 3 >= code.len() as u64 {
return Instr { len: 0, kind: None, opcode: 0x8F };
}
let opcode = code[(p + 3) as usize];
let m = modrm_bytes(code, p + 4);
if m == 0 {
return Instr { len: 0, kind: None, opcode: opcode as u32 };
}
let imm: u64 = if map == 8 {
1
} else if map == 10 {
4
} else {
0
};
let ins = Instr { len: prefix + 4 + m + imm, kind: Some(IsaKind::LegacyExt), opcode: opcode as u32 };
cap_x86_len(ins, rem)
}

/// Decodes x87 escapes `DB`, `DD`, and `DF`, flagging memory-operand `/1` encodings (`fisttp`,
/// SSE3) while keeping register forms such as `DB C8..CF` (`fcmovne`) and other `/reg` arms clean.
pub(crate) fn decode_x87_escape(code: &[u8], p: u64, prefix: u64, rem: u64) -> Instr {
let op = code[p as usize];
let m = modrm_bytes(code, p + 1);
if m == 0 {
return Instr { len: 0, kind: None, opcode: op as u32 };
}
let modrm = code[(p + 1) as usize];
let kind: Option<IsaKind> = if modrm < 0xC0 && ((modrm >> 3) & 7) == 1 {
Some(IsaKind::Sse3)
} else {
None
};
cap_x86_len(Instr { len: prefix + 1 + m, kind, opcode: op as u32 }, rem)
}

#[cold]
pub(crate) fn decode_escape(code: &[u8], p: u64, prefix: u64, rem: u64, tag: u8, pflags: u8) -> Instr {
if tag == 18 {
return decode_escape_8f(code, p, prefix, rem);
}
if tag == 19 {
return decode_x87_escape(code, p, prefix, rem);
}
if tag == 14 {
let ins: Instr = decode_two_byte(code, p, mandatory_prefix(pflags));
return cap_x86_len(Instr { len: if ins.len == 0 {
0
} else {
ins.len + prefix
}, kind: ins.kind, opcode: ins.opcode }, rem);
}
if tag == 15 {
if p + 2 >= code.len() as u64 {
return Instr { len: 0, kind: None, opcode: 0xC5 };
}
let opcode: u8 = code[(p + 2) as usize];
let pp: u8 = code[(p + 1) as usize] & 0x03;
let no_modrm: bool = opcode == 0x77 && pp == 0;
let (extra, kind) = vex_body(code, p + 3, opcode, 1, pp, false);
if extra == 0 && !no_modrm {
return Instr { len: 0, kind: None, opcode: opcode as u32 };
}
return cap_x86_len(Instr { len: prefix + 3 + extra, kind, opcode: opcode as u32 }, rem);
}
if tag == 16 {
if p + 3 >= code.len() as u64 {
return Instr { len: 0, kind: None, opcode: 0xC4 };
}
let opcode: u8 = code[(p + 3) as usize];
let mmmmm: u8 = code[(p + 1) as usize] & 0x1F;
let pp: u8 = code[(p + 2) as usize] & 0x03;
let no_modrm: bool = opcode == 0x77 && mmmmm == 1 && pp == 0;
let (extra, kind) = vex_body(code, p + 4, opcode, mmmmm, pp, false);
if extra == 0 && !no_modrm {
return Instr { len: 0, kind: None, opcode: opcode as u32 };
}
return cap_x86_len(Instr { len: prefix + 4 + extra, kind, opcode: opcode as u32 }, rem);
}
if p + 4 >= code.len() as u64 {
return Instr { len: 0, kind: None, opcode: 0x62 };
}
let opcode: u8 = code[(p + 4) as usize];
let (extra, body_kind) = vex_body(code, p + 5, opcode, code[(p + 1) as usize] & 0x03, code[(p + 2) as usize] & 0x03, true);
if extra == 0 {
return Instr { len: 0, kind: None, opcode: opcode as u32 };
}
let kind: Option<IsaKind> = if matches!(body_kind, Some(_)) {
Some(IsaKind::Evex)
} else {
None
};
cap_x86_len(Instr { len: prefix + 5 + extra, kind, opcode: opcode as u32 }, rem)
}

/// Consumes legacy and REX prefixes starting at `at` up to `limit`, returning `(p, pflags, op)`.
/// When `p < limit`, `op` is the first non-prefix byte at `code[p]`.
#[inline]
pub(crate) fn scan_prefixes(code: &[u8], at: u64, limit: u64) -> (u64, u8, u8) {
let mut p: u64 = at;
let mut pflags: u8 = 0;
let mut op: u8 = 0;
while p < limit {
op = code[p as usize];
let pf: u8 = X86_PREFIX_LUT[op as u64 as usize];
if pf == 0 {
break;
}
pflags = step_prefix_flags(pflags, pf);
p = p.wrapping_add(1);
}
(p, pflags, op)
}

/// Body length (opcode, ModRM/SIB/displacement, and immediate) for one-byte tags `1..=13`, or `0`
/// when a required ModRM or SIB byte is truncated.
#[inline]
pub(crate) fn op1_body_len(code: &[u8], p: u64, tag: u8, pflags: u8) -> u64 {
let op16: bool = (pflags & 66) == 2;
if tag >= 9 {
let m: u64 = modrm_bytes(code, p.wrapping_add(1));
if m == 0 {
return 0;
}
let imm: u64 = if tag == 9 {
0
} else if tag == 10 {
1
} else if tag == 11 {
if op16 {
2
} else {
4
}
} else if ((code[p.wrapping_add(1) as usize] >> 3u8) & 7) <= 1 {
if tag == 12 {
1
} else if op16 {
2
} else {
4
}
} else {
0
};
1u64.wrapping_add(m).wrapping_add(imm)
} else if tag <= 5 {
tag as u64
} else if tag == 8 {
if (pflags & 64) != 0 {
9
} else if op16 {
3
} else {
5
}
} else if tag == 6 {
if op16 {
3
} else {
5
}
} else {
if (pflags & 16) != 0 {
5
} else {
9
}
}
}

/// Decodes the length and feature of the instruction at `at`, answering `len = 0` on truncation,
/// encodings over x86-64's 15-byte maximum length, or rejected invalid or reserved encodings
/// (invalid 64-bit one-byte opcodes, reserved `0x8f` forms, and reserved prefix or ModRM forms on
/// prefix-gated plain `0F` opcodes).
#[inline(always)]
pub fn decode_instruction(code: &[u8], at: u64) -> Instr {
if at >= code.len() as u64 {
return Instr { len: 0, kind: None, opcode: 0 };
}
let rem: u64 = (code.len() as u64).wrapping_sub(at);
let prefix_limit: u64 = if rem < X86_MAX_INSTR_LEN {
code.len() as u64
} else {
at.wrapping_add(X86_MAX_INSTR_LEN)
};
let (p, pflags, op) = scan_prefixes(code, at, prefix_limit);
if p >= prefix_limit {
return Instr { len: 0, kind: None, opcode: 0 };
}
let prefix: u64 = p.wrapping_sub(at);
let tag: u8 = X86_OP1_LUT[op as u64 as usize];
if tag == 0 {
return Instr { len: 0, kind: None, opcode: op as u32 };
}
if tag >= 14 {
return decode_escape(code, p, prefix, rem, tag, pflags);
}
let body: u64 = op1_body_len(code, p, tag, pflags);
let tot: u64 = if body == 0 {
0
} else {
prefix.wrapping_add(body)
};
let out_len: u64 = if tot > X86_MAX_INSTR_LEN || tot > rem {
0
} else {
tot
};
Instr { len: out_len, kind: None, opcode: op as u32 }
}

/// The ModRM/SIB/displacement and immediate bytes after a VEX/EVEX opcode, and the feature it uses.
/// `mmmmm` selects the opcode map (`1` = `0F`, `2` = `0F 38`, `3` = `0F 3A`) for both VEX and EVEX.
pub(crate) fn vex_body(code: &[u8], at: u64, opcode: u8, mmmmm: u8, pp: u8, is_evex: bool) -> (u64, Option<IsaKind>) {
let no_modrm: bool = !is_evex && mmmmm == 1 && pp == 0 && opcode == 0x77;
let modrm: u64 = if no_modrm {
0
} else {
modrm_bytes(code, at)
};
if !no_modrm && modrm == 0 {
return (0, None);
}
// Immediate widths are keyed by opcode map: `0F 3A` (3) always takes `imm8`, `0F 38` (2) has
// no immediate operands (e.g. `0F 38 BA` is `VFMSUB231PS/PD`), and `0F` (1) takes `imm8` only
// on the opcodes listed below.
let mut imm: u64 = 0;
if mmmmm == 3 {
imm = 1;
} else if mmmmm == 1 {
if opcode == 0x70 || opcode == 0x71 || opcode == 0x72 || opcode == 0x73 || opcode == 0xC2 || opcode == 0xC4 || opcode == 0xC5 || opcode == 0xC6 || opcode == 0xBA {
imm = 1;
}
}
let kind: Option<IsaKind> = classify_vex(opcode, mmmmm, pp);
(modrm + imm, kind)
}

/// The feature a VEX/EVEX instruction needs, from its map, mandatory prefix `pp`, and opcode.
pub(crate) fn classify_vex(opcode: u8, mmmmm: u8, pp: u8) -> Option<IsaKind> {
if mmmmm == 2 {
if is_bmi2_opcode(opcode, pp) {
return Some(IsaKind::Bmi2);
}
if is_bmi1_opcode(opcode, pp) {
return Some(IsaKind::Bmi1);
}
if pp == 1 && is_fma_opcode(opcode) {
return Some(IsaKind::Fma);
}
}
// RORX is the only BMI2 instruction in the VEX 0F 3A map (mandatory F2 prefix, pp == 3).
if mmmmm == 3 && opcode == 0xF0 && pp == 3 {
return Some(IsaKind::Bmi2);
}
Some(IsaKind::Vex)
}

/// `0F 38 F5/F6/F7` BMI2 opcodes (`bzhi`/`pext`/`pdep`, `mulx`, and `shlx`/`sarx`/`shrx` with
/// `pp != 0`); `rorx` lives in `F2 0F 3A F0`.
pub(crate) fn is_bmi2_opcode(op: u8, pp: u8) -> bool {
(op == 0xF5 && pp != 1) || (op == 0xF6 && pp == 3) || (op == 0xF7 && pp != 0)
}

/// FMA3's `66 0F 38` opcode rows (`96..9F`, `A6..AF`, `B6..BF`), excluding `A0..A5`/`B0..B5`.
pub(crate) fn is_fma_opcode(op: u8) -> bool {
op >= 0x96 && op <= 0xBF && (op & 0x0F) >= 0x06
}

/// `NP 0F 38 F2/F3/F7` BMI1 opcodes (`andn`, `blsi`, `blsmsk`, `blsr`, `bextr`).
pub(crate) fn is_bmi1_opcode(op: u8, pp: u8) -> bool {
pp == 0 && (op == 0xF2 || op == 0xF3 || op == 0xF7)
}

// Indexed by `((m >> 3) & 0x18) | (m & 7)`; 0 marks `mode == 0 && rm == 4` (SIB + optional disp32).
pub(crate) const X86_MODRM_LUT: [u8; 32] = [1, 1, 1, 1, 0, 5, 1, 1, 2, 2, 2, 2, 3, 2, 2, 2, 5, 5, 5, 5, 6, 5, 5, 5, 1, 1, 1, 1, 1, 1, 1, 1];

/// The bytes a ModRM byte implies: itself, a SIB byte, and the displacement.
#[inline(always)]
pub fn modrm_bytes(code: &[u8], at: u64) -> u64 {
if at >= code.len() as u64 {
return 0;
}
let m: u8 = code[at as usize];
let v: u8 = X86_MODRM_LUT[(((m >> 3u8) & 0x18) | (m & 7)) as u64 as usize];
if v != 0 {
if (m & 7) == 4 && m < 0xC0 && at.wrapping_add(1) >= code.len() as u64 {
return 0;
}
return v as u64;
}
if at.wrapping_add(1) >= code.len() as u64 {
return 0;
}
if (code[at.wrapping_add(1) as usize] & 7) == 5 {
6
} else {
2
}
}

/// The 0F map: 0F 38, 0F 3A, and the plain two-byte opcodes.
/// Reserved mandatory-prefix or ModRM forms on prefix-gated plain 0F opcodes (including
/// register-form `LDDQU`, `MOVLPD`, and `MOVHPD`) return `len: 0`.
pub(crate) fn decode_two_byte(code: &[u8], p: u64, mp: MandatoryPrefix) -> Instr {
if p + 1 >= code.len() as u64 {
return Instr { len: 0, kind: None, opcode: 0 };
}
let op: u8 = code[(p + 1) as usize];
let tag: u8 = X86_OP2_LUT[op as u64 as usize];
if tag == 2 {
return Instr { len: 2, kind: None, opcode: op as u32 };
}
if tag == 3 {
return Instr { len: 6, kind: None, opcode: op as u32 };
}
if tag == 5 {
if p + 2 >= code.len() as u64 {
return Instr { len: 0, kind: None, opcode: op as u32 };
}
let op3: u8 = code[(p + 2) as usize];
let m: u64 = modrm_bytes(code, p + 3);
if m == 0 {
return Instr { len: 0, kind: None, opcode: op3 as u32 };
}
let imm: u64 = if op == 0x3a {
1
} else {
0
};
let kind: Option<IsaKind> = Some(classify_legacy_map(op, op3, mp, code[(p + 3) as usize]));
return Instr { len: 3 + m + imm, kind, opcode: op3 as u32 };
}
let bad = Instr { len: 0, kind: None, opcode: op as u32 };
let m: u64 = modrm_bytes(code, p + 2);
if m == 0 {
return bad;
}
let modrm = code[(p + 2) as usize];
let is_mem = modrm < 0xc0;
// Register-only (`mod == 3`) `66`/`F2 0F 78` and `0F 79` are SSE4a `EXTRQ`/`INSERTQ`;
// `0F 78` takes two `imm8` bytes. `NP` is `VMREAD`/`VMWRITE`; `F3` and prefixed mem are `#UD`.
let sse4a = tag == 7 && !is_mem && (matches!(mp, MandatoryPrefix::Prefix66) || matches!(mp, MandatoryPrefix::PrefixF2));
let kind: Option<IsaKind> = match tag {
6 => if matches!(mp, MandatoryPrefix::PrefixF3) {
if op == 0xbc {
Some(IsaKind::Tzcnt)
} else if op == 0xbd {
Some(IsaKind::Lzcnt)
} else {
Some(IsaKind::Popcnt)
}
} else if op == 0xb8 {
return bad;
} else {
None
},
4 => if is_sse3_two_byte(op, mp, modrm) {
Some(IsaKind::Sse3)
} else if (op == 0x12 || op == 0x16) && (matches!(mp, MandatoryPrefix::Bare) || (matches!(mp, MandatoryPrefix::Prefix66) && is_mem)) {
None
} else {
return bad;
},
7 => if sse4a {
Some(IsaKind::LegacyExt)
} else if matches!(mp, MandatoryPrefix::Bare) {
None
} else {
return bad;
},
_ => if op == 0x0f {
Some(IsaKind::LegacyExt)
} else {
None
},
};
let immediate = if tag == 1 {
1
} else if sse4a && op == 0x78 {
2
} else {
0
};
Instr { len: 2 + m + immediate, kind, opcode: op as u32 }
}

/// Whether `op` in the plain 0F map with `mp` and `modrm` is a prefix-dependent SSE3 opcode
/// (`MOVSLDUP`/`MOVDDUP` F3/F2 0F 12, `MOVSHDUP` F3 0F 16, `HADDPD`/`HADDPS` 66/F2 0F 7C,
/// `HSUBPD`/`HSUBPS` 66/F2 0F 7D, `ADDSUBPD`/`ADDSUBPS` 66/F2 0F D0, and memory-only `LDDQU`
/// F2 0F F0 with `mod != 3`). `mp` already applies `F2`/`F3` overriding `66` and last-wins
/// `F2`/`F3` precedence.
pub(crate) fn is_sse3_two_byte(op: u8, mp: MandatoryPrefix, modrm: u8) -> bool {
match op {
0x12 => matches!(mp, MandatoryPrefix::PrefixF2) || matches!(mp, MandatoryPrefix::PrefixF3),
0x16 => matches!(mp, MandatoryPrefix::PrefixF3),
0x7c | 0x7d | 0xd0 => matches!(mp, MandatoryPrefix::Prefix66) || matches!(mp, MandatoryPrefix::PrefixF2),
0xf0 => matches!(mp, MandatoryPrefix::PrefixF2) && modrm < 0xc0,
_ => false,
}
}

/// Whether `op3` in the 66-prefixed 0F 38 map is one of SSE4.1's opcodes.
pub(crate) fn is_sse41_38(op3: u8) -> bool {
op3 == 0x10 || op3 == 0x14 || op3 == 0x15 || op3 == 0x17 || (op3 >= 0x20 && op3 <= 0x25) || (op3 >= 0x28 && op3 <= 0x2B) || (op3 >= 0x30 && op3 <= 0x35) || (op3 >= 0x38 && op3 <= 0x41)
}

/// Whether `op3` in the 66-prefixed 0F 3A map is one of SSE4.1's opcodes.
pub(crate) fn is_sse41_3a(op3: u8) -> bool {
(op3 >= 0x08 && op3 <= 0x0E) || (op3 >= 0x14 && op3 <= 0x17) || (op3 >= 0x20 && op3 <= 0x22) || (op3 >= 0x40 && op3 <= 0x42)
}

/// The feature a legacy 0F 38 or 0F 3A opcode needs. `mp` already resolves `F2`/`F3` overriding
/// `66` and last-wins `F2`/`F3` order. Memory-only MOVBE (`[66] 0F 38 F0/F1`) and CRC32
/// (`F2 [66] 0F 38 F0/F1`) share F0/F1, while `F3 0F 38 F0/F1` and register-form (`mod == 3`)
/// MOVBE or SSE4.1 MOVNTDQA (`66 0F 38 2A`) are reported as [[IsaKind.LegacyExt]]. SSSE3, SSE4.1,
/// SSE4.2, AES-NI, PCLMULQDQ, SHA-NI and ADX require exact mandatory prefixes, and every opcode
/// this cannot name individually is reported as [[IsaKind.LegacyExt]].
pub(crate) fn classify_legacy_map(map: u8, op3: u8, mp: MandatoryPrefix, modrm: u8) -> IsaKind {
if map == 0x38 {
let is_mem = modrm < 0xc0;
if op3 == 0xf0 || op3 == 0xf1 {
return match mp {
MandatoryPrefix::PrefixF2 => IsaKind::Crc32,
MandatoryPrefix::Bare | MandatoryPrefix::Prefix66 => if is_mem {
IsaKind::Movbe
} else {
IsaKind::LegacyExt
},
MandatoryPrefix::PrefixF3 => IsaKind::LegacyExt,
};
}
if op3 == 0xf6 && (matches!(mp, MandatoryPrefix::Prefix66) || matches!(mp, MandatoryPrefix::PrefixF3)) {
return IsaKind::Adx;
}
return match mp {
MandatoryPrefix::Prefix66 => {
if op3 >= 0xdb && op3 <= 0xdf {
IsaKind::Aes
} else if op3 <= 0x0b || (op3 >= 0x1c && op3 <= 0x1e) {
IsaKind::Ssse3
} else if op3 == 0x37 {
IsaKind::Sse42
} else if is_sse41_38(op3) && (op3 != 0x2a || is_mem) {
IsaKind::Sse41
} else {
IsaKind::LegacyExt
}
},
MandatoryPrefix::Bare => if op3 >= 0xc8 && op3 <= 0xcd {
IsaKind::Sha
} else {
IsaKind::LegacyExt
},
MandatoryPrefix::PrefixF2 | MandatoryPrefix::PrefixF3 => IsaKind::LegacyExt,
};
}
match mp {
MandatoryPrefix::Prefix66 => {
if op3 == 0x44 {
IsaKind::Pclmul
} else if op3 == 0xdf {
IsaKind::Aes
} else if op3 == 0x0f {
IsaKind::Ssse3
} else if op3 >= 0x60 && op3 <= 0x63 {
IsaKind::Sse42
} else if is_sse41_3a(op3) {
IsaKind::Sse41
} else {
IsaKind::LegacyExt
}
},
MandatoryPrefix::Bare => if op3 == 0xcc {
IsaKind::Sha
} else {
IsaKind::LegacyExt
},
MandatoryPrefix::PrefixF2 | MandatoryPrefix::PrefixF3 => IsaKind::LegacyExt,
}
}

/// Scans `code` instruction by instruction.
pub fn scan_x86_64(code: &[u8]) -> IsaScan {
let mut hits: Vec<IsaHit> = Vec::new();
let mut instructions: u64 = 0;
let mut undecodable: u64 = 0;
let n: u64 = code.len() as u64;
let mut at: u64 = 0;
while at < n {
let ins: Instr = if n.wrapping_sub(at) >= 17 {
let plim: u64 = at.wrapping_add(X86_MAX_INSTR_LEN);
let (p, pflags, op) = scan_prefixes(code, at, plim);
if p >= plim {
Instr { len: 0, kind: None, opcode: 0 }
} else {
let tag: u8 = X86_OP1_LUT[op as u64 as usize];
if tag != 0 && tag < 14 {
let tot: u64 = p.wrapping_sub(at).wrapping_add(op1_body_len(code, p, tag, pflags));
if tot <= X86_MAX_INSTR_LEN {
instructions = instructions.wrapping_add(1);
at = at.wrapping_add(tot);
continue;
}
Instr { len: 0, kind: None, opcode: op as u32 }
} else if tag >= 14 {
decode_escape(code, p, p.wrapping_sub(at), n.wrapping_sub(at), tag, pflags)
} else {
Instr { len: 0, kind: None, opcode: op as u32 }
}
}
} else {
decode_instruction(code, at)
};
if ins.len == 0 {
if is_prefix_byte(code[at as usize]) {
// Skip an unbroken prefix run in one linear pass: if it reaches EOF every byte is
// undecodable; otherwise retain the trailing (X86_MAX_INSTR_LEN - 1) prefix bytes
// so a following opcode (e.g. F3 0F BC tzcnt) keeps its prefixes.
let mut end: u64 = at.wrapping_add(1);
while end < code.len() as u64 && is_prefix_byte(code[end as usize]) {
end = end.wrapping_add(1);
}
let run: u64 = end.wrapping_sub(at);
if end == code.len() as u64 {
undecodable = undecodable.wrapping_add(run);
at = end;
continue;
}
if run >= X86_MAX_INSTR_LEN {
let skip: u64 = run.wrapping_sub(X86_MAX_INSTR_LEN.wrapping_sub(1));
undecodable = undecodable.wrapping_add(skip);
at = at.wrapping_add(skip);
continue;
}
}
undecodable = undecodable.wrapping_add(1);
at = at.wrapping_add(1);
continue;
}
if let Some(kind) = ins.kind {
hits.push(IsaHit { at, kind, opcode: ins.opcode });
}
instructions = instructions.wrapping_add(1);
at = at.wrapping_add(ins.len);
}
IsaScan { hits, instructions, undecodable }
}

/// Returns `true` only when `scan` reports no above-baseline (post-SSE2) instructions and no
/// undecodable bytes.
pub fn is_baseline_compatible(scan: &IsaScan) -> bool {
scan.hits.is_empty() && scan.undecodable == 0
}

/// Whether the text uses any VEX or EVEX encoding (AVX/AVX2/AVX-512).
pub fn uses_vex(scan: &IsaScan) -> bool {
let mut i: u64 = 0;
while i < scan.hits.len() as u64 {
let h: IsaHit = scan.hits[i as usize];
if matches!(h.kind, IsaKind::Vex) || matches!(h.kind, IsaKind::Evex) {
return true;
}
i += 1;
}
false
}

/// Whether the text uses BMI1, BMI2, FMA, TZCNT or LZCNT.
pub fn uses_bmi_or_fma(scan: &IsaScan) -> bool {
let mut i: u64 = 0;
while i < scan.hits.len() as u64 {
let h: IsaHit = scan.hits[i as usize];
if matches!(h.kind, IsaKind::Bmi1) || matches!(h.kind, IsaKind::Bmi2) || matches!(h.kind, IsaKind::Fma) || matches!(h.kind, IsaKind::Tzcnt) || matches!(h.kind, IsaKind::Lzcnt) {
return true;
}
i += 1;
}
false
}

/// Whether `b` is printable ASCII.
#[inline]
pub fn is_printable(b: u8) -> bool {
b >= 0x20 && b <= 0x7E
}

/// Every printable ASCII run of at least `min_len` bytes.
pub fn find_ascii_strings(bytes: &[u8], min_len: u64) -> Vec<FoundString> {
let mut out: Vec<FoundString> = Vec::new();
let n: u64 = bytes.len() as u64;
let lo = U8x32::splat(0x20);
let span_hi = U8x32::splat(0x5E);
let has32: bool = n >= 32;
let lim32: u64 = if has32 {
n - 32
} else {
0
};
let mut at: u64 = 0;
while at < n {
if has32 {
while at <= lim32 {
let v = U8x32::load(bytes, at as usize);
let ok: u32 = (v - lo).le(span_hi).bitmask();
if ok != 0 {
at += (ok as u64).trailing_zeros() as u64;
break;
}
at += 32;
}
}
while at < n && !is_printable(bytes[at as usize]) {
at += 1;
}
if at >= n {
break;
}
let start: u64 = at;
if has32 {
while at <= lim32 {
let v = U8x32::load(bytes, at as usize);
let bad: u32 = (v - lo).gt(span_hi).bitmask();
if bad != 0 {
at += (bad as u64).trailing_zeros() as u64;
break;
}
at += 32;
}
}
while at < n && is_printable(bytes[at as usize]) {
at += 1;
}
if at - start >= min_len {
out.push(FoundString { offset: start, text: rt::text::from_utf8_lossy(&bytes[start as usize..at as usize]), utf16: false });
}
}
out
}

/// Every UTF-16LE ASCII run of at least `min_len` characters (printable byte followed by `0`).
pub fn find_utf16_strings(bytes: &[u8], min_len: u64) -> Vec<FoundString> {
let mut out: Vec<FoundString> = Vec::new();
let n: u64 = bytes.len() as u64;
let lo = U8x32::splat(0x20);
let span_hi = U8x32::splat(0x5E);
let zero = U8x32::splat(0);
let has32: bool = n >= 33;
let lim32: u64 = if has32 {
n - 33
} else {
0
};
let mut at: u64 = 0;
while at + 1 < n {
if has32 {
while at <= lim32 {
let v0 = U8x32::load(bytes, at as usize);
let v1 = U8x32::load(bytes, (at + 1) as usize);
let ok: u32 = ((v0 - lo).le(span_hi) & v1.eq(zero)).bitmask();
if ok != 0 {
at += (ok as u64).trailing_zeros() as u64;
break;
}
at += 32;
}
if at + 1 >= n {
break;
}
}
if !is_printable(bytes[at as usize]) || bytes[(at + 1) as usize] != 0 {
at += 1;
continue;
}
let start: u64 = at;
if has32 {
while at <= lim32 {
let v0 = U8x32::load(bytes, at as usize);
let v1 = U8x32::load(bytes, (at + 1) as usize);
let bad_even: u32 = ((v0 - lo).gt(span_hi) | (!v1.eq(zero))).bitmask() & 0x5555_5555;
if bad_even != 0 {
at += (bad_even as u64).trailing_zeros() as u64;
break;
}
at += 32;
}
}
while at + 1 < n && is_printable(bytes[at as usize]) && bytes[(at + 1) as usize] == 0 {
at += 2;
}
let chars: u64 = (at - start) >> 1u64;
if chars >= min_len {
let mut text: Vec<u8> = Vec::with_capacity(chars as usize);
let mut k: u64 = start;
while at - k >= 8 {
let w: u64 = load_u64_le(bytes, k);
let packed: u32 = ((w & 0xff) | ((w >> 8u64) & 0xff00) | ((w >> 16u64) & 0xff_0000) | ((w >> 24u64) & 0xff00_0000)) as u32;
rt::push_bytes(&mut text, &packed.to_le_bytes());
k += 8;
}
while k < at {
rt::push_byte(&mut text, bytes[k as usize]);
k += 2;
}
out.push(FoundString { offset: start, text: rt::vec_::into_str_lossy(text), utf16: true });
}
}
out
}

/// Every printable string, ASCII and UTF-16LE, of at least `min_len` characters.
pub fn find_strings(bytes: &[u8], min_len: u64) -> Vec<FoundString> {
let mut out: Vec<FoundString> = find_ascii_strings(bytes, min_len);
let wide: Vec<FoundString> = find_utf16_strings(bytes, min_len);
rt::append_move(&mut out, wide);
out
}

pub(crate) fn append_sorted_leaks(out: &mut Vec<LeakFind>, hits: &mut Vec<(u64, u64)>, needles: &[Str], utf16: bool) {
if hits.len() > 1 {
let mut sorted: bool = true;
let mut i: u64 = 1;
while i < hits.len() as u64 {
let a: (u64, u64) = hits[(i - 1) as usize];
let b: (u64, u64) = hits[i as usize];
if a.0 > b.0 || (a.0 == b.0 && a.1 > b.1) {
sorted = false;
break;
}
i += 1;
}
if !sorted {
rt::sure(rt::vec_::sort_by(hits, |&a, &b| -> Result<_, std::convert::Infallible> { if a.0 != b.0 {
Ok(a.0.cmp(&b.0))
} else {
Ok(a.1.cmp(&b.1))
} }));
}
}
let mut j: u64 = 0;
while j < hits.len() as u64 {
let h: (u64, u64) = hits[j as usize];
out.push(LeakFind { offset: h.0, needle: needles[h.1 as usize].clone(), utf16 });
j += 1;
}
}

/// Finds every `needle` inside the printable strings of `bytes`.
pub fn scan_leaks(bytes: &[u8], needles: &[Str]) -> Vec<LeakFind> {
let mut out: Vec<LeakFind> = Vec::new();
let n: u64 = bytes.len() as u64;
if needles.is_empty() || n < 4 {
return out;
}
let mut valid: Vec<u64> = Vec::with_capacity(needles.len());
let mut has_empty: bool = false;
let mut ni: u64 = 0;
while ni < needles.len() as u64 {
let nb = needles[ni as usize].as_bytes();
if nb.is_empty() {
has_empty = true;
valid.push(ni);
} else {
let mut ok: bool = true;
let mut k: u64 = 0;
while k < nb.len() as u64 {
if !is_printable(nb[k as usize]) {
ok = false;
break;
}
k += 1;
}
if ok {
valid.push(ni);
}
}
ni += 1;
}
if valid.is_empty() {
return out;
}
if !has_empty && valid.len() <= 64 && n >= 64 {
let mut ahits: Vec<(u64, u64)> = Vec::new();
let mut uhits: Vec<(u64, u64)> = Vec::new();
let mut wbuf: Vec<u8> = Vec::new();
let mut vi: u64 = 0;
while vi < valid.len() as u64 {
let idx: u64 = valid[vi as usize];
let nb = needles[idx as usize].as_bytes();
let mut pos: u64 = 0;
while pos < n {
let hit: u64 = rt::bytes::find(bytes, pos, n, nb);
if hit >= n {
break;
}
let mut start: u64 = hit;
while start > pos && is_printable(bytes[(start - 1) as usize]) {
start -= 1;
}
let mut end: u64 = hit + nb.len() as u64;
while end < n && is_printable(bytes[end as usize]) {
end += 1;
}
if end - start >= 4 {
ahits.push((start, idx));
}
pos = end;
}
if nb.len() as u64 * 2 <= n {
wbuf.clear();
let mut k: u64 = 0;
while k < nb.len() as u64 {
wbuf.push(nb[k as usize]);
wbuf.push(0);
k += 1;
}
let wv = &wbuf[..];
let mut upos: u64 = 0;
while upos < n {
let hit: u64 = rt::bytes::find(bytes, upos, n, wv);
if hit >= n {
break;
}
let mut start: u64 = hit;
while start >= 2 && is_printable(bytes[(start - 2) as usize]) && bytes[(start - 1) as usize] == 0 {
start -= 2;
}
let mut end: u64 = hit + wv.len() as u64;
while end + 1 < n && is_printable(bytes[end as usize]) && bytes[(end + 1) as usize] == 0 {
end += 2;
}
if end - start >= 8 {
uhits.push((start, idx));
}
upos = end;
}
}
vi += 1;
}
append_sorted_leaks(&mut out, &mut ahits, needles, false);
append_sorted_leaks(&mut out, &mut uhits, needles, true);
return out;
}
let found: Vec<FoundString> = find_strings(bytes, 4);
for s in found.iter() {
for &idx in valid.iter() {
if s.text.contains(&*needles[idx as usize]) {
out.push(LeakFind { offset: s.offset, needle: needles[idx as usize].clone(), utf16: s.utf16 });
}
}
}
out
}
