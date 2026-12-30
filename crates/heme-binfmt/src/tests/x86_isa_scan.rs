//! `pkg/binfmt/x86_isa_scan_tests.blood`.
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
use crate::tests_patch::*;
#[allow(unused_imports)]
use crate::tests_pe_rva::*;

/// Padded helper for `scan_x86_64` fast-path (`>= 17` bytes) classification of a single hit at 0.
pub(crate) fn scan_padded_hit(prefix: &[u8], want_kind: IsaKind, want_op: u32) -> bool {
let mut buf: Vec<u8> = Vec::new();
for &b in prefix.iter() {
buf.push(b);
}
for _ in 0u64..16 {
buf.push(0x90);
}
let scan = scan_x86_64(&buf);
if scan.instructions != 17 || scan.undecodable != 0 || scan.hits.len() != 1 {
return false;
}
if is_baseline_compatible(&scan) {
return false;
}
scan.hits[0].at == 0 && scan.hits[0].kind == want_kind && scan.hits[0].opcode == want_op
}

#[test]
fn x86_scanner_rejects_xop_fisttp_and_one_byte_opcodes_invalid_in_64_bit_mode() {
rt::testing::check(|| {
// XOP maps 8 (imm8), 9 (no imm), and 10 (imm32) decode as LegacyExt, incl. SIB and RXB=0.
let xop_cases: [(&[u8], u64, u32); 5] = [(&b"\x8f\xe8\x78\xc2\xc9\x0c"[..], 6, 0xC2), (&b"\x8f\xe8\x78\xc2\x4c\x24\x08\x0c"[..], 8, 0xC2), (&b"\x8f\x08\x78\xc2\xc9\x0c"[..], 6, 0xC2), (&b"\x8f\xe9\x78\x82\xc1"[..], 5, 0x82), (&b"\x8f\xea\xf8\x10\xc0\x11\x22\x33\x44"[..], 9, 0x10)];
for &(bytes, want_len, want_op) in xop_cases.iter() {
let ins = decode_instruction(bytes, 0);
assert_eq!(ins.len, want_len);
assert!(matches!(ins.kind, Some(IsaKind::LegacyExt)));
assert_eq!(ins.opcode, want_op);
assert!(scan_padded_hit(bytes, IsaKind::LegacyExt, want_op));
}
assert!(!uses_vex(&scan_x86_64(b"\x8f\xe8\x78\xc2\xc9\x0c\xc3")));
// Truncated XOP, reserved maps (11..=31), 0x8F /4, truncated `pop [SIB]`, and truncated x87.
let bad_encodings: [&[u8]; 12] = [&b"\x8f"[..], &b"\x8f\xe8"[..], &b"\x8f\xe8\x78"[..], &b"\x8f\xe8\x78\xc2"[..], &b"\x8f\xe8\x78\xc2\xc9"[..], &b"\x8f\xea\x78\x10\xc0\x11\x22\x33"[..], &b"\x8f\xeb\x78\x10\xc0\x00\x00\x00\x00"[..], &b"\x8f\x20"[..], &b"\x8f\xe0"[..], &b"\x8f\x04"[..], &b"\xdb"[..], &b"\xdd\x4c\x24"[..]];
for &bytes in bad_encodings.iter() {
assert_eq!(decode_instruction(bytes, 0).len, 0);
}
assert!(!is_baseline_compatible(&scan_x86_64(b"\x8f\xeb\x78\x10\xc0\x00\x00\x00\x00")));
assert!(!is_baseline_compatible(&scan_x86_64(b"\x8f\xe0")));
// SSE3 `fisttp` (DB/DD/DF /1 memory ModRM) reports Sse3 on both short and fast paths.
assert!(sse3_hit_matches(b"\xdb\x08", 0xDB));
assert!(sse3_hit_matches(b"\xdd\x4c\x24\xf0", 0xDD));
assert!(scan_padded_hit(b"\xdd\x4c\x24\xf0", IsaKind::Sse3, 0xDD));
assert!(sse3_hit_matches(b"\xdf\x08", 0xDF));
assert!(sse3_hit_matches(b"\x66\xdb\x08", 0xDB));
assert!(sse3_hit_matches(b"\x48\xdd\x08", 0xDD));
// Baseline `0x8F /0` (`pop r/m`) and x87 siblings (incl. `DB C8..CF` `fcmovne`) stay clean.
let clean_encodings: [&[u8]; 14] = [&b"\x8f\xc0"[..], &b"\x8f\x00"[..], &b"\x8f\x04\x24"[..], &b"\x8f\x44\x24\x08"[..], &b"\x66\x8f\xc0"[..], &b"\x41\x8f\xc0"[..], &b"\xdb\xc8"[..], &b"\xdb\xcf"[..], &b"\xdb\x00"[..], &b"\xdd\x00"[..], &b"\xdf\x00"[..], &b"\xdb\xe2"[..], &b"\xdd\x18"[..], &b"\xdf\x18"[..]];
for &bytes in clean_encodings.iter() {
assert!(baseline_single_passes(bytes));
}
// All 20 one-byte opcodes invalid in 64-bit mode (incl. 0xD5 AAD/REX2 and 0xD6 SALC).
let invalid_ops: [u8; 20] = [0x06, 0x07, 0x0E, 0x16, 0x17, 0x1E, 0x1F, 0x27, 0x2F, 0x37, 0x3F, 0x60, 0x61, 0x82, 0x9A, 0xCE, 0xD4, 0xD5, 0xD6, 0xEA];
for &op in invalid_ops.iter() {
let buf: [u8; 18] = [op, 0xC0, 0x90, 0x90, 0x90, 0x90, 0x90, 0x90, 0x90, 0x90, 0x90, 0x90, 0x90, 0x90, 0x90, 0x90, 0x90, 0x90];
assert_eq!(decode_instruction(&buf, 0).len, 0);
let scan = scan_x86_64(&buf);
assert_eq!(scan.undecodable, 1);
assert!(!is_baseline_compatible(&scan));
}
// Invalid `0x06` must not swallow a following VEX prefix; prefixed invalid bytes fail closed.
let bad_then_vex = scan_x86_64(b"\x06\xc5\xf9\xef\xc0\xc3\x90\x90");
assert_eq!(bad_then_vex.undecodable, 1);
assert_eq!(bad_then_vex.instructions, 4);
assert_eq!(bad_then_vex.hits.len() as u64, 1);
assert_eq!(bad_then_vex.hits[0].at, 1);
assert!(matches!(bad_then_vex.hits[0].kind, IsaKind::Vex));
assert!(!is_baseline_compatible(&bad_then_vex));
let prefixed_bad = scan_x86_64(b"\x66\x06");
assert_eq!(prefixed_bad.undecodable, 2);
assert!(!is_baseline_compatible(&prefixed_bad));
Ok(())
});
}

#[test]
fn scan_x86_64_splits_legacy_aes_pclmul_sha_and_adx_with_exact_mandatory_prefixes() {
rt::testing::check(|| {
// AES-NI: 66 0F 38 DB..DF and 66 0F 3A DF (only 66).
for &op in [0xDBu8, 0xDC, 0xDD, 0xDE, 0xDF].iter() {
let code: [u8; 5] = [0x66, 0x0F, 0x38, op, 0xC1];
assert!(scan_padded_hit(&code, IsaKind::Aes, op as u32));
assert!(!is_baseline_compatible(&scan_x86_64(&code)));
}
assert!(scan_padded_hit(b"\x66\x0f\x3a\xdf\xc1\x01", IsaKind::Aes, 0xDF));
// PCLMULQDQ: 66 0F 3A 44 (only 66).
assert!(scan_padded_hit(b"\x66\x0f\x3a\x44\xc1\x00", IsaKind::Pclmul, 0x44));
// SHA-NI: 0F 38 C8..CD and 0F 3A CC (no mandatory prefix).
for &op in [0xC8u8, 0xC9, 0xCA, 0xCB, 0xCC, 0xCD].iter() {
let code: [u8; 4] = [0x0F, 0x38, op, 0xC1];
assert!(scan_padded_hit(&code, IsaKind::Sha, op as u32));
assert!(!is_baseline_compatible(&scan_x86_64(&code)));
}
assert!(scan_padded_hit(b"\x0f\x3a\xcc\xc1\x00", IsaKind::Sha, 0xCC));
// ADX: adcx (66 0F 38 F6) and adox (F3 0F 38 F6; F3 overrides 66 and earlier F2).
assert!(scan_padded_hit(b"\x66\x0f\x38\xf6\xc1", IsaKind::Adx, 0xF6));
assert!(scan_padded_hit(b"\xf3\x0f\x38\xf6\xc1", IsaKind::Adx, 0xF6));
assert!(scan_padded_hit(b"\x66\xf3\x0f\x38\xf6\xc1", IsaKind::Adx, 0xf6));
assert!(scan_padded_hit(b"\xf3\x66\x0f\x38\xf6\xc1", IsaKind::Adx, 0xf6));
assert!(scan_padded_hit(b"\xf2\xf3\x0f\x38\xf6\xc1", IsaKind::Adx, 0xf6));
// VEX-encoded vaesenc / vpclmulqdq stay Vex.
assert!(scan_padded_hit(b"\xc4\xe2\x79\xdc\xc1", IsaKind::Vex, 0xDC));
assert!(scan_padded_hit(b"\xc4\xe3\x79\x44\xc1\x00", IsaKind::Vex, 0x44));
// Wrong-prefix and unclassified 0F 38 / 0F 3A encodings stay LegacyExt.
assert!(scan_padded_hit(b"\x0f\x38\xdc\xc1", IsaKind::LegacyExt, 0xDC));
assert!(scan_padded_hit(b"\x66\xf2\x0f\x38\xdc\xc1", IsaKind::LegacyExt, 0xDC));
assert!(scan_padded_hit(b"\x66\xf3\x0f\x3a\x44\xc1\x00", IsaKind::LegacyExt, 0x44));
assert!(scan_padded_hit(b"\x66\x0f\x38\xc8\xc1", IsaKind::LegacyExt, 0xC8));
assert!(scan_padded_hit(b"\xf2\x0f\x3a\xcc\xc1\x00", IsaKind::LegacyExt, 0xCC));
assert!(scan_padded_hit(b"\x0f\x38\xf6\xc1", IsaKind::LegacyExt, 0xF6));
assert!(scan_padded_hit(b"\xf2\x0f\x38\xf6\xc1", IsaKind::LegacyExt, 0xF6));
assert!(scan_padded_hit(b"\x66\xf2\x0f\x38\xf6\xc1", IsaKind::LegacyExt, 0xf6));
assert!(scan_padded_hit(b"\xf3\xf2\x0f\x38\xf6\xc1", IsaKind::LegacyExt, 0xf6));
assert!(scan_padded_hit(b"\x0f\x38\x00\xc1", IsaKind::LegacyExt, 0x00)); // MMX pshufb
assert!(scan_padded_hit(b"\x66\x0f\x38\x80\xc1", IsaKind::LegacyExt, 0x80)); // invept
// Combined 66+F2 / 66+F3 override 66 and must not classify as SSSE3, SSE4.1, or SSE4.2.
for &rep in [0xF2u8, 0xF3u8].iter() {
for &op in [0x00u8, 0x1Cu8, 0x17u8, 0x37u8].iter() {
let code38: [u8; 6] = [0x66, rep, 0x0F, 0x38, op, 0xC1];
assert!(scan_padded_hit(&code38, IsaKind::LegacyExt, op as u32));
}
for &op in [0x0Fu8, 0x08u8, 0x60u8].iter() {
let code3a: [u8; 7] = [0x66, rep, 0x0F, 0x3A, op, 0xC1, 0x00];
assert!(scan_padded_hit(&code3a, IsaKind::LegacyExt, op as u32));
}
}
Ok(())
});
}

#[test]
fn x86_scanner_resolves_last_wins_f2_f3_mandatory_prefix_precedence() {
rt::testing::check(|| {
// 0F 38 F0/F1: F3 -> LegacyExt, F2 -> Crc32, last of F2/F3 wins (even across REX).
// 0F 38 / 0F 3A: F2/F3 before 66 still overrides 66.
// Plain 0F SSE3, SSE4a, and POPCNT/TZCNT/LZCNT.
let hit_cases: [(&[u8], IsaKind, u32); 24] = [(&b"\xf3\x0f\x38\xf0\x00"[..], IsaKind::LegacyExt, 0xf0), (&b"\xf3\x0f\x38\xf1\x00"[..], IsaKind::LegacyExt, 0xf1), (&b"\x66\xf3\x0f\x38\xf0\x00"[..], IsaKind::LegacyExt, 0xf0), (&b"\xf3\x66\x0f\x38\xf1\x00"[..], IsaKind::LegacyExt, 0xf1), (&b"\xf2\xf3\x0f\x38\xf0\xc0"[..], IsaKind::LegacyExt, 0xf0), (&b"\xf2\xf3\x0f\x38\xf1\x00"[..], IsaKind::LegacyExt, 0xf1), (&b"\xf2\x48\xf3\x0f\x38\xf0\xc0"[..], IsaKind::LegacyExt, 0xf0), (&b"\xf3\xf2\x0f\x38\xf0\xc0"[..], IsaKind::Crc32, 0xf0), (&b"\xf3\xf2\x0f\x38\xf1\x00"[..], IsaKind::Crc32, 0xf1), (&b"\xf3\x48\xf2\x0f\x38\xf0\xc0"[..], IsaKind::Crc32, 0xf0), (&b"\x66\xf2\x0f\x38\xf1\xc0"[..], IsaKind::Crc32, 0xf1), (&b"\xf3\x66\x0f\x38\x00\xc1"[..], IsaKind::LegacyExt, 0x00), (&b"\xf2\x66\x0f\x38\xdc\xc1"[..], IsaKind::LegacyExt, 0xdc), (&b"\xf3\x66\x0f\x3a\x44\xc1\x00"[..], IsaKind::LegacyExt, 0x44), (&b"\xf3\xf2\x0f\x7c\xc0"[..], IsaKind::Sse3, 0x7c), (&b"\xf2\xf3\x0f\x16\xc0"[..], IsaKind::Sse3, 0x16), (&b"\xf3\xf2\x0f\xf0\x00"[..], IsaKind::Sse3, 0xf0), (&b"\xf2\xf3\x0f\xb8\xc0"[..], IsaKind::Popcnt, 0xb8), (&b"\x66\xf3\x0f\xb8\xc0"[..], IsaKind::Popcnt, 0xb8), (&b"\xf2\xf3\x0f\xbc\xc0"[..], IsaKind::Tzcnt, 0xbc), (&b"\x66\xf3\x0f\xbc\xc0"[..], IsaKind::Tzcnt, 0xbc), (&b"\xf2\xf3\x0f\xbd\xc0"[..], IsaKind::Lzcnt, 0xbd), (&b"\x66\xf3\x0f\xbd\xc0"[..], IsaKind::Lzcnt, 0xbd), (&b"\xf3\xf2\x0f\x79\xc0"[..], IsaKind::LegacyExt, 0x79)];
for &(bytes, want_kind, want_op) in hit_cases.iter() {
let ins = decode_instruction(bytes, 0);
assert_eq!(ins.len, bytes.len() as u64);
assert!(ins.kind == Some(want_kind));
assert_eq!(ins.opcode, want_op);
assert!(scan_padded_hit(bytes, want_kind, want_op));
}
// Plain 0F BSF/BSR stay baseline when the effective repeat prefix is F2.
let baseline_cases: [&[u8]; 2] = [&b"\xf3\xf2\x0f\xbc\xc0"[..], &b"\xf3\xf2\x0f\xbd\xc0"[..]];
for &bytes in baseline_cases.iter() {
let ins = decode_instruction(bytes, 0);
assert_eq!(ins.len, bytes.len() as u64);
assert!(matches!(ins.kind, None));
let mut buf: Vec<u8> = Vec::new();
for &b in bytes.iter() {
buf.push(b);
}
for _ in 0u64..16 {
buf.push(0x90);
}
let scan = scan_x86_64(&buf);
assert_eq!(scan.instructions, 17);
assert_eq!(scan.undecodable, 0);
assert_eq!(scan.hits.len() as u64, 0);
assert!(is_baseline_compatible(&scan));
}
// Reserved plain 0F mandatory-prefix and prefixed SSE4a memory forms fail closed.
let invalid_cases: [&[u8]; 23] = [&b"\x0f\xb8\xc0"[..], &b"\x66\x0f\xb8\xc0"[..], &b"\xf2\x0f\xb8\xc0"[..], &b"\xf3\xf2\x0f\xb8\xc0"[..], &b"\xf2\x0f\x16\xc0"[..], &b"\xf3\xf2\x0f\x16\xc0"[..], &b"\x0f\x7c\xc0"[..], &b"\xf3\x0f\x7c\xc0"[..], &b"\xf2\xf3\x0f\x7c\xc0"[..], &b"\xf3\x66\x0f\x7c\xc0"[..], &b"\x0f\x7d\xc0"[..], &b"\xf2\xf3\x0f\x7d\xc0"[..], &b"\x0f\xd0\xc0"[..], &b"\xf2\xf3\x0f\xd0\xc0"[..], &b"\x0f\xf0\x00"[..], &b"\x66\x0f\xf0\x00"[..], &b"\xf3\x0f\xf0\x00"[..], &b"\xf2\xf3\x0f\xf0\x00"[..], &b"\xf3\x0f\x78\xc0"[..], &b"\xf2\xf3\x0f\x78\xc0\x01\x02"[..], &b"\xf2\xf3\x0f\x79\xc0"[..], &b"\xf2\x0f\x78\x00"[..], &b"\xf2\x0f\x79\x00"[..]];
for &bytes in invalid_cases.iter() {
let ins = decode_instruction(bytes, 0);
assert_eq!(ins.len, 0);
assert!(matches!(ins.kind, None));
let mut buf: Vec<u8> = Vec::new();
for &b in bytes.iter() {
buf.push(b);
}
for _ in 0u64..16 {
buf.push(0x90);
}
let scan = scan_x86_64(&buf);
assert!(scan.undecodable > 0);
assert!(!is_baseline_compatible(&scan));
}
assert_eq!(scan_x86_64(b"\xf3\xf2\x0f\xb8\xc0").hits.len() as u64, 0);
assert_eq!(scan_x86_64(b"\xf2\xf3\x0f\x78\xc0\x01\x02").hits.len() as u64, 0);
// SSE4a 0F 78: effective F2 keeps both imm8 bytes and flags LegacyExt.
let s4a_f2 = decode_instruction(b"\xf3\xf2\x0f\x78\xc0\x01\x02", 0);
assert_eq!(s4a_f2.len, 7);
assert!(matches!(s4a_f2.kind, Some(IsaKind::LegacyExt)));
assert!(scan_padded_hit(b"\xf3\xf2\x0f\x78\xc0\x01\x02", IsaKind::LegacyExt, 0x78));
// A legacy prefix after REX.W still clears REX.W on the scan_x86_64 fast path (imm16, len 6).
let rex_cleared: [&[u8]; 3] = [&b"\xf3\x48\x66\xb8\x01\x02\x90\x90\x90\x90\x90\x90\x90\x90\x90\x90\x90\x90"[..], &b"\x66\x48\xf3\xb8\x01\x02\x90\x90\x90\x90\x90\x90\x90\x90\x90\x90\x90\x90"[..], &b"\x66\x48\xf2\xb8\x01\x02\x90\x90\x90\x90\x90\x90\x90\x90\x90\x90\x90\x90"[..]];
for &mov_buf in rex_cleared.iter() {
assert_eq!(decode_instruction(mov_buf, 0).len, 6);
let mov_scan = scan_x86_64(mov_buf);
assert_eq!(mov_scan.instructions, 13);
assert_eq!(mov_scan.undecodable, 0);
}
Ok(())
});
}

#[test]
fn x86_scanner_rejects_register_form_modrm_on_memory_only_opcodes() {
rt::testing::check(|| {
// Plain 0F tag 4 memory-only opcodes (LDDQU, MOVLPD, MOVHPD) fail closed at mod == 3.
let bad_plain: [&[u8]; 4] = [&b"\xf2\x0f\xf0\xc0"[..], &b"\xf3\xf2\x0f\xf0\xc0"[..], &b"\x66\x0f\x12\xc0"[..], &b"\x66\x0f\x16\xc0"[..]];
for &bytes in bad_plain.iter() {
let ins = decode_instruction(bytes, 0);
assert_eq!(ins.len, 0);
assert!(matches!(ins.kind, None));
let mut buf: Vec<u8> = Vec::new();
for &b in bytes.iter() {
buf.push(b);
}
for _ in 0u64..16 {
buf.push(0x90);
}
let scan = scan_x86_64(&buf);
assert!(scan.undecodable > 0);
assert!(!is_baseline_compatible(&scan));
}
assert_eq!(scan_x86_64(b"\xf2\x0f\xf0\xc0").hits.len() as u64, 0);
// 0F 38 memory-only opcodes report LegacyExt at mod == 3 and keep their kind on memory forms.
let hit_cases: [(&[u8], IsaKind, u32); 14] = [(&b"\x0f\x38\xf0\xc0"[..], IsaKind::LegacyExt, 0xf0), (&b"\x0f\x38\xf1\xc0"[..], IsaKind::LegacyExt, 0xf1), (&b"\x66\x0f\x38\xf0\xc0"[..], IsaKind::LegacyExt, 0xf0), (&b"\x66\x0f\x38\xf1\xc0"[..], IsaKind::LegacyExt, 0xf1), (&b"\x48\x0f\x38\xf0\xc0"[..], IsaKind::LegacyExt, 0xf0), (&b"\x66\x0f\x38\x2a\xc0"[..], IsaKind::LegacyExt, 0x2a), (&b"\x66\x0f\x38\x2a\x00"[..], IsaKind::Sse41, 0x2a), (&b"\x66\x0f\x38\x2a\xbf\x00\x00\x00\x00"[..], IsaKind::Sse41, 0x2a), (&b"\x0f\x38\xf0\x00"[..], IsaKind::Movbe, 0xf0), (&b"\x0f\x38\xf1\x00"[..], IsaKind::Movbe, 0xf1), (&b"\x66\x0f\x38\xf0\x00"[..], IsaKind::Movbe, 0xf0), (&b"\x66\x0f\x38\xf1\x00"[..], IsaKind::Movbe, 0xf1), (&b"\x0f\x38\xf0\xbf\x00\x00\x00\x00"[..], IsaKind::Movbe, 0xf0), (&b"\xf2\x0f\xf0\xbf\x00\x00\x00\x00"[..], IsaKind::Sse3, 0xf0)];
for &(bytes, want_kind, want_op) in hit_cases.iter() {
let ins = decode_instruction(bytes, 0);
assert_eq!(ins.len, bytes.len() as u64);
assert!(ins.kind == Some(want_kind));
assert_eq!(ins.opcode, want_op);
assert!(scan_padded_hit(bytes, want_kind, want_op));
}
// Highest memory-form ModRM byte (0xbf, mod == 2, disp32) stays baseline for MOVLPD/MOVHPD.
let baseline_mem: [&[u8]; 2] = [&b"\x66\x0f\x12\xbf\x00\x00\x00\x00"[..], &b"\x66\x0f\x16\xbf\x00\x00\x00\x00"[..]];
for &bytes in baseline_mem.iter() {
let ins = decode_instruction(bytes, 0);
assert_eq!(ins.len, 8);
assert!(matches!(ins.kind, None));
assert!(baseline_single_passes(bytes));
}
// 15-vs-16-byte prefixed escape boundary on a 17-byte buffer (12x 0x66 + F3 0F B8 C0 + 0x90).
let overlong: [u8; 17] = [0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0xf3, 0x0f, 0xb8, 0xc0, 0x90];
assert_eq!(decode_instruction(&overlong, 0).len, 0);
let scan = scan_x86_64(&overlong);
assert_eq!(scan.undecodable, 1);
assert_eq!(scan.instructions, 2);
assert_eq!(scan.hits.len() as u64, 1);
assert_eq!(scan.hits[0].at, 1);
assert!(matches!(scan.hits[0].kind, IsaKind::Popcnt));
let exact = &overlong[1..16];
let exact_ins = decode_instruction(exact, 0);
assert_eq!(exact_ins.len, 15);
assert!(matches!(exact_ins.kind, Some(IsaKind::Popcnt)));
assert!(scan_padded_hit(exact, IsaKind::Popcnt, 0xb8));
Ok(())
});
}
