//! `pkg/ansi/scan_tests.blood`.
use crate::*;

#[test]
fn strip_into_guards_c1_synthesis_across_consecutive_appends_into_one_buffer() {
rt::testing::check(|| {
let mut dst = Bytes::new();
let mut pending: Pending = Pending::None;
strip_into(&[0x41, 0xC2], &mut pending, Strip::All, &mut dst);
strip_into(&[0x1B, 0x5B, 0x33, 0x31, 0x6D, 0x9B, 0x42], &mut pending, Strip::All, &mut dst);
// Expect 'A', U+FFFD (EF BF BD), 0x9B, 'B' — never raw C2 9B.
let v = &dst[..];
assert_eq!(v.len() as u64, 6);
assert!(v[0] == 0x41 && v[1] == 0xEF && v[2] == 0xBF && v[3] == 0xBD && v[4] == 0x9B && v[5] == 0x42);
// Valid UTF-8 split across calls (C2 A9 = U+00A9) is preserved untouched.
let mut ok = Bytes::new();
let mut p2: Pending = Pending::None;
strip_into(&[0xC2], &mut p2, Strip::All, &mut ok);
strip_into(&[0xA9], &mut p2, Strip::All, &mut ok);
assert!((&ok).len() == 2 && (&ok)[0] == 0xC2 && (&ok)[1] == 0xA9);
Ok(())
});
}

#[test]
fn strip_into_pending_carries_osc_and_dcs_apc_strings_and_keeppairs_distinguishes_two_byte_finals() {
rt::testing::check(|| {
let mut dst = Bytes::new();
let mut p: Pending = Pending::None;
strip_into(b"a\x1b]0;title", &mut p, Strip::All, &mut dst);
assert!(matches!(p, Pending::Osc));
strip_into(b" still\x07b", &mut p, Strip::All, &mut dst);
assert!(matches!(p, Pending::None));
assert_eq!(&*rt::text::from_utf8_lossy(&dst), "ab");
dst.clear();
strip_into(b"x\x1bPdcs", &mut p, Strip::All, &mut dst);
assert!(matches!(p, Pending::UntilSt));
strip_into(b"body\x07more\x1b\\y", &mut p, Strip::All, &mut dst);
assert!(matches!(p, Pending::None));
assert_eq!(&*rt::text::from_utf8_lossy(&dst), "xy");
// KeepPairs keeps ESC + single final (ESC 7), drops CSI (ESC [ 31 m), interrupted CSI (ESC [),
// and intermediate sequence (ESC ( B).
let mut kp = Bytes::new();
let mut pk: Pending = Pending::None;
strip_into(b"\x1b7\x1b[31m\x1b(Bhi\x1b[", &mut pk, Strip::KeepPairs, &mut kp);
assert_eq!(&*rt::text::from_utf8_lossy(&kp), "\x1b7hi");
Ok(())
});
}

#[test]
fn find_control_clamps_past_end_bounds_handles_empty_and_reversed_ranges_and_respects_c1_cutoffs() {
rt::testing::check(|| {
let empty: &[u8] = &[];
assert_eq!(find_control(empty, 0, 0), 0);
assert_eq!(find_control(empty, 0, 9), 0);
let c1: &[u8] = &[0x41, 0xC2, 0x9B, 0x42];
// Ending right after the 0xC2 lead excludes the 0x9B trail, so it is not a C1 control in range.
assert_eq!(find_control(c1, 0, 2), 2);
assert_eq!(find_control(c1, 0, 3), 1);
assert_eq!(find_control(c1, 0, 99), 1);
assert_eq!(find_control(c1, 2, 99), 4);
// Empty and reversed ranges return the clamped endpoint.
assert_eq!(find_control(c1, 2, 2), 2);
assert_eq!(find_control(c1, 3, 1), 1);
assert_eq!(find_control(c1, 10, 20), 4);
Ok(())
});
}

#[test]
fn is_control_sequence_end_and_strip_into_handle_c1_boundaries_c1_st_lone_esc_and_same_call_stray_c2() {
rt::testing::check(|| {
let empty: &[u8] = &[];
assert!(!is_control(empty, 0));
assert_eq!(sequence_end(empty, 0), 0);
// Truncated C2 and non-C1 UTF-8 sequences (C2 7F, C2 A0) are not controls; C2 80..9F are.
let lone_c2: &[u8] = &[0xC2];
assert!(!is_control(lone_c2, 0));
assert_eq!(sequence_end(lone_c2, 0), 0);
let lo_out: &[u8] = &[0xC2, 0x7F, 0xC2, 0xA0];
assert!(!is_control(lo_out, 0) && !is_control(lo_out, 2));
let c1_edges: &[u8] = &[0xC2, 0x80, 0xC2, 0x9F];
assert!(is_control(c1_edges, 0) && sequence_end(c1_edges, 0) == 2);
assert!(is_control(c1_edges, 2) && sequence_end(c1_edges, 2) == 4);
assert!(!is_control(c1_edges, 4) && sequence_end(c1_edges, 4) == 4);
// Lone trailing ESC consumes itself without overrunning; interrupted intermediate stops at ESC/UTF-8 lead.
let lone_esc: &[u8] = &[0x41, 0x1B];
assert!(!is_control(lone_esc, 0) && sequence_end(lone_esc, 0) == 0);
assert!(is_control(lone_esc, 1) && sequence_end(lone_esc, 1) == 2);
let double_esc: &[u8] = &[0x1B, 0x28, 0x1B, 0x37];
assert_eq!(sequence_end(double_esc, 0), 2);
assert_eq!(sequence_end(double_esc, 2), 4);
// C1 CSI (C2 9B), C1 OSC (C2 9D) terminated by BEL and by C1 ST (C2 9C), and C1 APC/PM/SOS (C2 9F/9E/98).
let c1_csi: &[u8] = &[0xC2, 0x9B, 0x33, 0x31, 0x6D, 0x5A];
assert_eq!(sequence_end(c1_csi, 0), 5);
let c1_osc_st: &[u8] = &[0xC2, 0x9D, 0x68, 0x69, 0xC2, 0x9C, 0x5A];
assert_eq!(sequence_end(c1_osc_st, 0), 6);
let c1_dcs_st: &[u8] = &[0xC2, 0x90, 0x78, 0xC2, 0x9C, 0x5A];
assert_eq!(sequence_end(c1_dcs_st, 0), 5);
assert_eq!(sequence_end(&[0xC2, 0x9D, 0x68, 0x07, 0x5A], 0), 4);
assert_eq!(sequence_end(&[0xC2, 0x9F, 0x07, 0x78, 0xC2, 0x9C, 0x5A], 0), 6);
assert_eq!(sequence_end(&[0xC2, 0x9E, 0x07, 0x1B, 0x5C, 0x5A], 0), 5);
assert_eq!(sequence_end(&[0xC2, 0x98, 0x07, 0xC2, 0x9C, 0x5A], 0), 5);
assert_eq!(sequence_end(&[0xC2, 0x00], 0), 0);
assert_eq!(sequence_end(&[0x1B], 0xFFFF_FFFF_FFFF_FFFF), 0xFFFF_FFFF_FFFF_FFFF);
// Same-call stray C2 immediately before a removed sequence is replaced with U+FFFD so it cannot pair with 0x9B after removal.
let mut dst = Bytes::new();
let mut p: Pending = Pending::None;
strip_into(&[0x41, 0xC2, 0x1B, 0x5B, 0x31, 0x6D, 0x9B, 0x42], &mut p, Strip::All, &mut dst);
assert!(matches!(p, Pending::None));
let v = &dst[..];
assert_eq!(v.len() as u64, 6);
assert!(v[0] == 0x41 && v[1] == 0xEF && v[2] == 0xBF && v[3] == 0xBD && v[4] == 0x9B && v[5] == 0x42);
// C1 ST closes a pending OSC or UntilSt string on the next call.
dst.clear();
strip_into(b"a\x1bPpay", &mut p, Strip::All, &mut dst);
assert!(matches!(p, Pending::UntilSt));
strip_into(&[0x6C, 0xC2, 0x9C, 0x62], &mut p, Strip::All, &mut dst);
assert!(matches!(p, Pending::None));
assert_eq!(&*rt::text::from_utf8_lossy(&dst), "ab");
// KeepPairs drops lone ESC at EOF.
dst.clear();
strip_into(&[0x6F, 0x6B, 0x1B], &mut p, Strip::KeepPairs, &mut dst);
assert_eq!(&*rt::text::from_utf8_lossy(&dst), "ok");
Ok(())
});
}

pub(crate) fn assert_strip(b: &[u8], mode: Strip, want: &str) {
let mut dst = Bytes::new();
let mut p: Pending = Pending::None;
strip_into(b, &mut p, mode, &mut dst);
assert!(matches!(p, Pending::None));
assert_eq!(&*rt::text::from_utf8_lossy(&dst), AsRef::<str>::as_ref(&want));
}

#[test]
fn strip_into_keeppairs_preserves_incomplete_intermediate_link_closers_without_retaining_esc() {
rt::testing::check(|| {
// Incomplete ESC + ')' at EOF and before non-final bytes (ESC, UTF-8 lead, C0, DEL, LF).
assert_eq!(sequence_end(b"[x](u\x1b)", 5), 7);
assert_strip(b"[x](u\x1b)", Strip::KeepPairs, "[x](u)");
assert_strip(b"[x](u\x1b)\x1b[0mXYZ", Strip::KeepPairs, "[x](u)XYZ");
assert_strip("[x](u\x1b)☃".as_bytes(), Strip::KeepPairs, "[x](u)☃");
assert_strip(b"[x](u\x1b)\x00", Strip::KeepPairs, "[x](u)");
assert_strip(b"[x](u\x1b)\x7f", Strip::KeepPairs, "[x](u)");
assert_strip(b"[x](u\x1b)\x00\x18", Strip::KeepPairs, "[x](u)");
assert_strip(b"[x](u\x1b)\x7f\x18", Strip::KeepPairs, "[x](u)");
assert_strip(b"[x](u\x1b)\n", Strip::KeepPairs, "[x](u)\n");
// Multi-byte incomplete intermediate runs preserve from the first closing link delimiter.
assert_strip(b"[x](u\x1b) ", Strip::KeepPairs, "[x](u) ");
assert_strip(b"[x](u\x1b))", Strip::KeepPairs, "[x](u))");
assert_strip(b"[x](u\x1b )", Strip::KeepPairs, "[x](u)");
assert_strip(b"[x](u\x1b()", Strip::KeepPairs, "[x](u)");
assert_strip(b"[x](u \"t\x1b\")", Strip::KeepPairs, "[x](u \"t\")");
assert_strip(b"[x](u 't\x1b')", Strip::KeepPairs, "[x](u 't')");
assert_strip(b"[x](u (t\x1b))", Strip::KeepPairs, "[x](u (t))");
assert_strip(b"[x](u\x1b\x1b)", Strip::KeepPairs, "[x](u)");
assert_strip(b"a\x1b)\x1b7", Strip::KeepPairs, "a)\x1b7");
// Interrupted non-closer intermediates remain dropped (matching Markdown second-pass safety).
assert_strip(b"b\x1b(\x1b[0mXYZ", Strip::KeepPairs, "bXYZ");
assert_strip(b"b\x1b(", Strip::KeepPairs, "b");
// Complete ESC + intermediate + final sequences remain stripped in KeepPairs; pairs stay intact.
assert_strip(b"a\x1b(Bb", Strip::KeepPairs, "ab");
assert_strip(b"a\x1b)0b", Strip::KeepPairs, "ab");
assert_strip(b"a\x1b)~b", Strip::KeepPairs, "ab");
assert_strip(b"a\x1b\"pb", Strip::KeepPairs, "ab");
assert_strip(b"[x](u\x1b) more", Strip::KeepPairs, "[x](uore");
assert_strip(b"[x](<\x07\x1b>)", Strip::KeepPairs, "[x](<\x07\x1b>)");
// Strip.All still drops incomplete intermediates completely.
assert_strip(b"[x](u\x1b)", Strip::All, "[x](u");
assert_strip(b"[x](u \"t\x1b\")", Strip::All, "[x](u \"t");
// Retaining ')' never lets a stray 0xC2 pair with a trailing 0x9B into a C1 control.
let mut same = Bytes::new();
let mut p1: Pending = Pending::None;
strip_into(&[0xC2, 0x1B, 0x29, 0x9B], &mut p1, Strip::KeepPairs, &mut same);
assert!(matches!(p1, Pending::None));
let sv = &same[..];
assert_eq!(sv.len() as u64, 5);
assert!(sv[0] == 0xEF && sv[1] == 0xBF && sv[2] == 0xBD && sv[3] == 0x29 && sv[4] == 0x9B);
let mut cross = Bytes::new();
let mut p2: Pending = Pending::None;
strip_into(&[0xC2], &mut p2, Strip::KeepPairs, &mut cross);
strip_into(&[0x1B, 0x29, 0x9B], &mut p2, Strip::KeepPairs, &mut cross);
assert!(matches!(p2, Pending::None));
let cv = &cross[..];
assert!(cv.len() == 3 && cv[0] == 0xC2 && cv[1] == 0x29 && cv[2] == 0x9B);
Ok(())
});
}

#[test]
fn control_strings_abort_on_can_sub_stray_esc_and_non_st_c1_controls() {
rt::testing::check(|| {
// OSC aborted by CSI keeps visible text after the CSI instead of swallowing it.
assert_eq!(sequence_end(b"\x1b]0;t\x1b[1mVIS\x07", 0), 5);
assert_strip(b"\x1b]0;t\x1b[1mVIS\x07", Strip::All, "VIS\x07");
assert_strip(b"\x1b]0;t\x1b[31mred\x1b[0m", Strip::All, "red");
// Multi-line carried Pending.Osc aborts on the next line's CSI rather than hiding the file.
let mut dst = Bytes::new();
let mut p: Pending = Pending::None;
strip_into(b"\x1b]0;t", &mut p, Strip::All, &mut dst);
assert!(matches!(p, Pending::Osc));
strip_into(b"\x1b[31mred\x1b[0m", &mut p, Strip::All, &mut dst);
assert!(matches!(p, Pending::None));
assert_eq!(&*rt::text::from_utf8_lossy(&dst), "red");
// Trailing stray ESC at line end clears Pending and is stripped cleanly without swallowing next line.
dst.clear();
strip_into(b"\x1b]0;t\x1b", &mut p, Strip::All, &mut dst);
assert!(matches!(p, Pending::None));
strip_into(b"ok", &mut p, Strip::All, &mut dst);
assert!(matches!(p, Pending::None) && rt::text::from_utf8_lossy(&dst) == "ok");
// CAN (0x18) and SUB (0x1A) abort both OSC and DCS/APC (UntilSt) strings.
assert_strip(b"a\x1b]0;t\x18b", Strip::All, "ab");
assert_strip(b"a\x1bPdcs\x1Ab", Strip::All, "ab");
assert_strip(b"a\x1b_apc\x18b", Strip::All, "ab");
// Non-ST C1 (0xC2 0x9B = CSI) inside OSC aborts the OSC and is stripped as CSI.
assert_strip(&[0x61, 0x1B, 0x5D, 0x30, 0xC2, 0x9B, 0x33, 0x31, 0x6D, 0x62], Strip::All, "ab");
Ok(())
});
}

#[test]
fn r7_csi_ignores_embedded_nul_byte() {
rt::testing::check(|| {
let s: &[u8] = &[0x41, 0x1B, 0x5B, 0x33, 0x00, 0x31, 0x6D, 0x42];
assert_strip(s, Strip::All, "AB");
assert_strip(s, Strip::KeepPairs, "AB");
Ok(())
});
}

#[test]
fn r8_csi_and_esc_intermediate_keep_executed_c0_ignore_del_and_abort_on_can_or_sub() {
rt::testing::check(|| {
let csi_del: &[u8] = &[0x41, 0x1B, 0x5B, 0x33, 0x7F, 0x31, 0x6D, 0x58];
assert_eq!(sequence_end(csi_del, 1), 7);
assert_strip(csi_del, Strip::All, "AX");
assert_strip(csi_del, Strip::KeepPairs, "AX");
let csi_bs: &[u8] = &[0x41, 0x1B, 0x5B, 0x33, 0x31, 0x08, 0x6D, 0x42];
assert_eq!(sequence_end(csi_bs, 1), 7);
assert_strip(csi_bs, Strip::All, "A\x08B");
let esc_cr: &[u8] = &[0x41, 0x1B, 0x28, 0x0D, 0x42, 0x58];
assert_eq!(sequence_end(esc_cr, 1), 5);
assert_strip(esc_cr, Strip::All, "A\rX");
assert_strip(esc_cr, Strip::KeepPairs, "A\rX");
assert_strip(b"a\x1b[1\tmb", Strip::All, "a\tb");
assert_strip(b"a\x1b[31\nmX", Strip::All, "a\nX");
// CAN (0x18) and SUB (0x1A) abort CSI and ESC-intermediate cleanly.
assert_strip(b"a\x1b[31\x18mb", Strip::All, "amb");
assert_strip(b"a\x1b[31\x1Amb", Strip::All, "amb");
assert_strip(b"a\x1b(\x18Bb", Strip::All, "aBb");
// KeepPairs retains link-closing delimiters on CAN/SUB-cancelled intermediate runs.
assert_strip(b"[x](u\x1b)\x18", Strip::KeepPairs, "[x](u)");
assert_strip(b"[x](u\x1b)\x1a", Strip::KeepPairs, "[x](u)");
assert_strip(b"[x](u\x1b\"\x18", Strip::KeepPairs, "[x](u\"");
assert_strip(b"[x](u\x1b)\x18", Strip::All, "[x](u");
assert_strip(b"[x](u\x1b \t)\x18", Strip::KeepPairs, "[x](u\t)");
assert_strip(b"[x](u\x1b)\n", Strip::KeepPairs, "[x](u)\n");
// A second ESC ends the interrupted CSI before that ESC so the next CSI still strips.
assert_strip(b"a\x1b[31\x1b[0mb", Strip::All, "ab");
// C0/DEL immediately after ESC precedes introducer dispatch (CSI/OSC/DCS) per VT500;
// executed C0 in ESC state is preserved, while control-string bodies stay stripped.
assert_strip(b"a\x1b\n[31mX", Strip::All, "a\nX");
assert_strip(b"a\x1b\n[31mX", Strip::KeepPairs, "a\nX");
assert_strip(b"a\x1b\x7f]0;t\x07X", Strip::All, "aX");
assert_strip(b"a\x1b]0;t\rb\x07X", Strip::All, "aX");
assert_strip(b"a\x1b\rPbody\x1b\\X", Strip::All, "a\rX");
assert_strip(b"a\x1b\n7X", Strip::KeepPairs, "a\nX");
assert_strip(b"a\x1b\n\x18X", Strip::All, "a\nX");
// Private helper clamps out-of-range upper bounds.
assert_eq!(find_link_closer(b"a", 0, 99), 1);
Ok(())
});
}

#[test]
fn find_control_and_strip_into_match_across_simd_staging_and_16_kib_tile_boundaries() {
rt::testing::check(|| {
// Length sweep across scalar/SWAR/u8x16/u8x32/tiny/line boundaries (0..=270).
let mut raw: [u8; 280] = [b'a'; 280];
let mut pos: u64 = 0;
while pos <= 260 {
raw[pos as usize] = 0xC2;
raw[(pos + 1) as usize] = 0xA9;
assert_eq!(find_control(&raw, 0, pos + 10), pos + 10);
raw[(pos + 1) as usize] = 0x9B;
assert_eq!(find_control(&raw, 0, pos + 1), pos + 1);
assert_eq!(find_control(&raw, 0, pos + 2), pos);
raw[pos as usize] = 0x1B;
assert_eq!(find_control(&raw, 0, pos + 1), pos);
raw[pos as usize] = b'a';
raw[(pos + 1) as usize] = b'a';
pos += 1;
}
// 0x19 (EM) inside OSC/DCS/APC is a payload byte (not an abort), even beside CAN/SUB/ESC.
assert_strip(b"a\x1b]0;hi\x19there\x07b", Strip::All, "ab");
assert_strip(b"a\x1bPdcs\x19payload\x1b\\b", Strip::All, "ab");
// 0xC2 0xC2 0x9B and 0xC2 0xC2 0x1B straddling a 32-byte boundary inside a staged buffer.
let mut s32 = Bytes::new();
s32.resize(30, b'x');
rt::push_bytes(&mut s32, b"\xc2\xc2\x9b31mZ");
s32.resize(120, b'y');
let mut out = Bytes::new();
let mut p: Pending = Pending::None;
strip_into(&s32, &mut p, Strip::All, &mut out);
let ov = &out[..];
assert!(matches!(p, Pending::None));
assert!(ov[29] == b'x' && ov[30] == 0xEF && ov[31] == 0xBF && ov[32] == 0xBD && ov[33] == b'Z');
// Expanding stray-0xC2 runs (output strictly larger than input).
let mut exp = Bytes::new();
let mut k: u64 = 0;
while k < 100 {
rt::push_bytes(&mut exp, b"\xc2\x1b7");
k += 1;
}
let mut exp_out = Bytes::new();
p = Pending::None;
strip_into(&exp, &mut p, Strip::KeepPairs, &mut exp_out);
assert!(matches!(p, Pending::None) && exp_out.len() == 500);
// 0xC2 0xC2 0x9B straddling the 16 KiB plain-tile boundary inside a >32 KiB buffer.
let mut big = Bytes::new();
big.resize(16382, b'a');
rt::push_bytes(&mut big, b"\xc2\xc2\x9b0m!");
big.resize(33000, b'b');
let mut big_out = Bytes::new();
p = Pending::None;
strip_into(&big, &mut p, Strip::All, &mut big_out);
let bv = &big_out[..];
assert!(matches!(p, Pending::None));
assert!(bv[16381] == b'a' && bv[16382] == 0xEF && bv[16383] == 0xBF && bv[16384] == 0xBD && bv[16385] == b'!');
// All-0xC2 >32 KiB buffer ending with 0x9B m: last 0xC2 before C1 becomes U+FFFD.
let mut all_c2 = Bytes::new();
all_c2.resize(32768, 0xC2);
rt::push_bytes(&mut all_c2, b"\x9bm");
let mut c2_out = Bytes::new();
p = Pending::None;
strip_into(&all_c2, &mut p, Strip::All, &mut c2_out);
let cv = &c2_out[..];
assert!(matches!(p, Pending::None) && cv.len() == 32769);
assert!(cv[32765] == 0xC2 && cv[32766] == 0xEF && cv[32767] == 0xBF && cv[32768] == 0xBD);
Ok(())
});
}

pub(crate) fn assert_strip_matches_general(b: &[u8], init_p: Pending, mode: Strip) {
let keep_pairs: bool = matches!(mode, Strip::KeepPairs);
let mut fast_out = Bytes::new();
let mut slow_out = Bytes::new();
let mut fp: Pending = init_p;
let mut sp: Pending = init_p;
strip_into(b, &mut fp, mode, &mut fast_out);
let start: u64 = if !matches!(sp, Pending::None) {
string_end(b, 0, &mut sp)
} else {
0
};
if start < b.len() as u64 {
strip_into_general(b, start, &mut sp, keep_pairs, &mut slow_out);
}
let same_p: bool = (matches!(fp, Pending::None) && matches!(sp, Pending::None)) || (matches!(fp, Pending::Osc) && matches!(sp, Pending::Osc)) || (matches!(fp, Pending::UntilSt) && matches!(sp, Pending::UntilSt));
assert!(same_p);
let fv = &fast_out[..];
let sv = &slow_out[..];
assert_eq!(fv.len() as u64, sv.len() as u64);
let mut i: u64 = 0;
while i < fv.len() as u64 {
assert_eq!(fv[i as usize], sv[i as usize]);
i += 1;
}
}

pub(crate) fn assert_strip_both_modes(b: &[u8]) {
assert_strip_matches_general(b, Pending::None, Strip::All);
assert_strip_matches_general(b, Pending::None, Strip::KeepPairs);
}

#[test]
fn strip_into_matches_strip_into_general_across_tiny_line_staged_and_large_paths() {
rt::testing::check(|| {
// Length sweep 0..=300 placing controls, stray 0xC2, non-C1 UTF-8 0xC2 0xA9, ESC pairs, and
// incomplete ESC-intermediate sequences across every offset (including tiny/line/staged cuts).
let mut raw: [u8; 304] = [b'x'; 304];
let mut n: u64 = 0;
while n <= 300 {
assert_strip_both_modes(&raw[..n as usize]);
let step: u64 = if n <= 72 || (n >= 248 && n <= 264) {
1
} else {
7
};
let mut at: u64 = 0;
while at < n {
raw[at as usize] = 0x1B;
if at + 3 < n {
raw[(at + 1) as usize] = b'[';
raw[(at + 2) as usize] = b'3';
raw[(at + 3) as usize] = b'm';
}
if at > 0 && (at & 1) == 1 {
raw[(at - 1) as usize] = 0xC2;
}
assert_strip_both_modes(&raw[..n as usize]);
raw[at as usize] = 0xC2;
if at + 1 < n {
raw[(at + 1) as usize] = if (at & 2) == 0 {
0x9B
} else {
0xA9
};
}
assert_strip_both_modes(&raw[..n as usize]);
if at > 0 {
raw[(at - 1) as usize] = b'x';
}
raw[at as usize] = b'x';
if at + 1 < n {
raw[(at + 1) as usize] = b'x';
}
if at + 2 < n {
raw[(at + 2) as usize] = b'x';
}
if at + 3 < n {
raw[(at + 3) as usize] = b'x';
}
at += step;
}
n += 1;
}
// Targeted staged-path (n > 256) edge cases:
// 1. ctrl == 0 lane-31 stray 0xC2 followed by ESC or C1 at chunk_end.
let mut c2_edge = Bytes::new();
rt::push_bytes(&mut c2_edge, b"\x1b[m");
rt::push_bytes(&mut c2_edge, b"\xc2\xa9");
let mut pad: u64 = 0;
while pad < 29 {
rt::push_byte(&mut c2_edge, b'a');
pad += 1;
}
rt::push_bytes(&mut c2_edge, b"\xc2\x1b[0m");
rt::push_bytes(&mut c2_edge, b"\xc2\xa9");
pad = 0;
while pad < 29 {
rt::push_byte(&mut c2_edge, b'b');
pad += 1;
}
rt::push_bytes(&mut c2_edge, b"\xc2\xc2\x9b31mZ");
c2_edge.resize(400, b'y');
assert_strip_both_modes(&c2_edge);
// 2. Dense SGR inner loop breaking at a non-ESC 0xC2 candidate (both 0xC2 0xA9 and 0xC2 0x9B).
let mut dense = Bytes::new();
rt::push_bytes(&mut dense, b"\x1b[1m");
let mut k: u64 = 0;
while k < 30 {
rt::push_bytes(&mut dense, b"\x1b[31mA\xc2\xa9B\x1b[0mC\xc2\x9b32mD\xc2\x1b)x\x1b7E");
k += 1;
}
assert!(dense.len() > 256);
assert_strip_both_modes(&dense);
// 3. Leading CSI followed by several KiB of retained text across the 1984-byte flush threshold.
let mut flush_b = Bytes::new();
rt::push_bytes(&mut flush_b, b"\x1b[0m");
flush_b.resize(1986, b'q');
rt::push_bytes(&mut flush_b, b"\xc2\x1b[33m");
flush_b.resize(4200, b'r');
assert_strip_both_modes(&flush_b);
// 4. Deterministic pseudo-random differential sweep across staged, flush, and >32 KiB sizes.
let alphabet: [u8; 16] = [b'a', b'b', b'0', b'm', b')', 0x1B, b'[', b']', b'P', b'\\', 0x07, 0x18, 0x19, 0xC2, 0x9B, 0xA9];
let sizes: [u64; 10] = [63, 64, 65, 255, 256, 257, 1984, 2048, 4096, 33000];
let mut rng: Rng = rt::rand::seeded(0x5EED_A11E);
let mut si: u64 = 0;
while si < 10 {
let sz: u64 = sizes[si as usize];
let mut rnd = Bytes::with_capacity(sz as usize);
let mut ri: u64 = 0;
while ri < sz {
let pick: u64 = rng.next() & 15;
rt::push_byte(&mut rnd, alphabet[pick as usize]);
ri += 1;
}
assert_strip_both_modes(&rnd);
si += 1;
}
// 5. Pending.Osc / Pending.UntilSt carry-through and KeepPairs OpenIntermediate in staged & large paths.
let mut stg_osc = Bytes::new();
rt::push_bytes(&mut stg_osc, b"\x1b[0mhello\x1b)keep)z\x1b]0;unterminated");
stg_osc.resize(400, b'o');
assert_strip_both_modes(&stg_osc);
let mut p_check: Pending = Pending::None;
let mut tmp_out = Bytes::new();
strip_into(&stg_osc, &mut p_check, Strip::KeepPairs, &mut tmp_out);
assert!(matches!(p_check, Pending::Osc));
let mut lrg_dcs = Bytes::new();
rt::push_bytes(&mut lrg_dcs, b"\x1b[0m");
lrg_dcs.resize(33000, b'p');
rt::push_bytes(&mut lrg_dcs, b"\x1bPunterminated_dcs_tail");
assert_strip_both_modes(&lrg_dcs);
let mut cont = Bytes::new();
cont.resize(40, b'd');
rt::push_bytes(&mut cont, b"\x19\xc2\xa9\x07still_in_dcs\x1b\\AFTER");
assert_strip_matches_general(&cont, Pending::UntilSt, Strip::All);
assert_strip_matches_general(&cont, Pending::Osc, Strip::All);
Ok(())
});
}

#[test]
fn sequence_end_matches_sequence_end_slow_and_handles_long_control_strings_across_simd_lanes() {
rt::testing::check(|| {
// Long OSC and DCS/SOS/PM/APC bodies with 0x19, 0xC2 0xA9, BEL, CAN, SUB, ESC \, and C1 ST
// placed across every offset 0..=80 (covering 16- and 32-byte SIMD boundaries).
let intros: [u8; 5] = [b']', b'P', b'X', b'^', b'_'];
let mut ii: u64 = 0;
while ii < 5 {
let mut len: u64 = 0;
while len <= 80 {
let mut s = Bytes::new();
rt::push_byte(&mut s, 0x1B);
rt::push_byte(&mut s, intros[ii as usize]);
let body_n: u64 = if len >= 2 {
len - 2
} else {
len
};
let mut j: u64 = 0;
while j < body_n {
rt::push_byte(&mut s, if (j % 17) == 0 {
0x19
} else {
b'z'
});
j += 1;
}
if len >= 2 {
rt::push_byte(&mut s, 0xC2);
rt::push_byte(&mut s, 0xA9);
}
rt::push_bytes(&mut s, b"\x1b\\END");
let sv = &s[..];
let e_st: u64 = sequence_end(sv, 0);
assert!(e_st == len + 4 && e_st == sequence_end_slow(sv, 0));
assert!(&sv[e_st as usize..sv.len()] == b"END");
assert_strip_both_modes(sv);
// C1 ST (0xC2 0x9C) terminator.
let mut c1 = Bytes::new();
rt::push_bytes(&mut c1, &sv[..(len + 2) as usize]);
rt::push_bytes(&mut c1, b"\xc2\x9cEND");
let c1v = &c1[..];
let e_c1: u64 = sequence_end(c1v, 0);
assert!(e_c1 == len + 4 && e_c1 == sequence_end_slow(c1v, 0));
assert!(&c1v[e_c1 as usize..c1v.len()] == b"END");
assert_strip_both_modes(c1v);
// BEL terminates only OSC (']'), not DCS/SOS/PM/APC.
let mut bel = Bytes::new();
rt::push_bytes(&mut bel, &sv[..(len + 2) as usize]);
rt::push_bytes(&mut bel, b"\x07MID\x1aEND");
let bv = &bel[..];
let is_osc: bool = intros[ii as usize] == b']';
let want_bel: u64 = if is_osc {
len + 3
} else {
len + 7
};
let e_bel: u64 = sequence_end(bv, 0);
assert!(e_bel == want_bel && e_bel == sequence_end_slow(bv, 0));
if is_osc {
assert!(&bv[e_bel as usize..bv.len()] == b"MID\x1aEND");
} else {
assert!(&bv[e_bel as usize..bv.len()] == b"END");
}
assert_strip_both_modes(bv);
len += 1;
}
ii += 1;
}
// Differential check on short/malformed CSI, C1, and ESC sequences.
let samples: [Str; 8] = [Str::lit("\x1b[31;1mhi"), Str::lit("\x1b[31\x08mhi"), Str::lit("\x1b[31\x18hi"), Str::lit("\x1b[31"), Str::lit("\x1b7x"), Str::lit("\x1b)0x"), Str::lit("\x1b"), Str::lit("plain")];
let mut k: u64 = 0;
while k < 8 {
let bv = samples[k as usize].as_bytes();
let want: u64 = if is_control(bv, 0) {
sequence_end_slow(bv, 0)
} else {
0
};
assert_eq!(sequence_end(bv, 0), want);
k += 1;
}
let c1s: &[u8] = &[0xC2, 0x9B, b'3', b'1', b'm', b'x'];
assert!(is_control(c1s, 0) && sequence_end(c1s, 0) == sequence_end_slow(c1s, 0));
let c1p: &[u8] = &[0xC2, 0xA9, b'x'];
assert!(!is_control(c1p, 0) && sequence_end(c1p, 0) == 0);
Ok(())
});
}

#[test]
fn find_control_c2_and_32_64_overlap_match_scalar_scan_across_carry_and_c1_edges() {
rt::testing::check(|| {
let mut checked: u64 = 0;
let mut len: u64 = 33;
while len <= 65 {
let mut buf = vec![0; len as usize];
let mut i: u64 = 0;
while i < len {
buf[i as usize] = b'a';
i += 1;
}
assert_eq!(find_control(&buf, 0, len), len);
buf[(len - 2) as usize] = 0xC2;
buf[(len - 1) as usize] = 0xA9;
assert_eq!(find_control(&buf, 0, len), len);
buf[(len - 1) as usize] = 0x9B;
assert_eq!(find_control(&buf, 0, len), len - 2);
buf[(len - 2) as usize] = b'a';
buf[(len - 1) as usize] = 0x1B;
assert_eq!(find_control(&buf, 0, len), len - 1);
checked += 1;
len += 1;
}
let mut blen: u64 = 64;
while blen <= 320 {
let mut buf = vec![0; blen as usize];
let mut i: u64 = 0;
while i < blen {
buf[i as usize] = if (i & 1) == 0 {
0xC2
} else {
0xA9
};
i += 1;
}
assert_eq!(find_control(&buf, 0, blen), blen);
let edges: [u64; 5] = [63, 127, 191, 255, blen - 2];
let mut ei: u64 = 0;
while ei < 5 {
let p: u64 = edges[ei as usize];
if p + 1 < blen {
let mut c = Bytes::with_capacity(blen as usize);
rt::push_bytes(&mut c, &buf);
c[p as usize] = 0xC2;
c[(p + 1) as usize] = 0x80;
assert_eq!(find_control(&c, 0, blen), p);
c[(p + 1) as usize] = 0x9F;
assert_eq!(find_control(&c, 0, blen), p);
c[(p + 1) as usize] = 0xA0;
assert_eq!(find_control(&c, 0, blen), blen);
c[(p + 1) as usize] = 0x1B;
assert_eq!(find_control(&c, 0, blen), p + 1);
}
ei += 1;
}
checked += 1;
blen += if blen < 132 {
1
} else {
31
};
}
assert!(checked > 0);
Ok(())
});
}

#[test]
fn staged_csi_simd_peel_inline_esc_intermediate_string_paths_and_1_byte_fast_path_match_oracle() {
rt::testing::check(|| {
let mut pl: u64 = 0;
while pl <= 64 {
let mut b = Bytes::with_capacity(420);
rt::push_bytes(&mut b, b"head\x1b[0m\x1b[");
let mut k: u64 = 0;
while k < pl {
rt::push_byte(&mut b, b'3');
k += 1;
}
rt::push_byte(&mut b, b'm');
let mut pad: u64 = 0;
while pad < 280 {
rt::push_byte(&mut b, b'x');
pad += 1;
}
assert_strip_both_modes(&b);
let mut b2 = Bytes::with_capacity(420);
rt::push_bytes(&mut b2, b"\x1b[0m\xc2\xa9\xc2\x1b[");
let mut k2: u64 = 0;
while k2 < pl {
rt::push_byte(&mut b2, b'2');
k2 += 1;
}
rt::push_byte(&mut b2, if (pl & 1) == 0 {
b'm'
} else {
0x18
});
rt::push_byte(&mut b2, 0x9B);
let mut p2: u64 = 0;
while p2 < 280 {
rt::push_byte(&mut b2, b'y');
p2 += 1;
}
assert_strip_both_modes(&b2);
pl += if pl <= 8 || (pl >= 34 && pl <= 40) {
1
} else {
8
};
}
let mut big = Bytes::with_capacity(2300);
rt::push_bytes(&mut big, b"\x1b[0m");
let mut f: u64 = 0;
while f < 1978 {
rt::push_byte(&mut big, b'q');
f += 1;
}
rt::push_bytes(&mut big, b"\x1b7\x1b8\x1b(B\x1b)\x1b[0m\x1b)\x18\x1b\x22\x1a\x1b'\x80\x1b(\x1b\x1b");
rt::push_bytes(&mut big, b"\x1b]8;;https://ex.io/abc\x07L\x1b]8;;\x1b\\\x1bP\x19\xc2\xa9\x07dcs\x1b\\\x1b_apc\xc2\x9c");
let mut t: u64 = 0;
while t < 96 {
rt::push_byte(&mut big, b'z');
t += 1;
}
assert_strip_both_modes(&big);
let mut bv: u64 = 0;
while bv < 256 {
let one: [u8; 1] = [bv as u8];
let mut dst = Bytes::new();
let mut p: Pending = Pending::None;
rt::push_byte(&mut dst, 0xC2);
strip_into(&one, &mut p, Strip::All, &mut dst);
let mut ref_dst = Bytes::new();
let mut ref_p: Pending = Pending::None;
rt::push_byte(&mut ref_dst, 0xC2);
strip_into_general(&one, 0, &mut ref_p, false, &mut ref_dst);
assert!(&dst == &ref_dst);
assert!(matches!(p, Pending::None) && matches!(ref_p, Pending::None));
assert_strip_matches_general(&one, Pending::Osc, Strip::All);
assert_strip_matches_general(&one, Pending::UntilSt, Strip::All);
bv += 1;
}
assert_eq!(sequence_end(b"\x1b0x", 0), 2);
assert_eq!(sequence_end(b"\x1b~x", 0), 2);
assert_eq!(sequence_end(b"\x1b\x7fx", 0), sequence_end_slow(b"\x1b\x7fx", 0));
Ok(())
});
}

/// Plain scalar reference for `find_control`, matching its clamping and UTF-8 C1 boundary rules.
pub(crate) fn ref_find_control(b: &[u8], from: u64, to: u64) -> u64 {
let end = if to > b.len() as u64 {
b.len() as u64
} else {
to
};
if from >= end {
return end;
}
for i in from..end {
let c = b[i as usize];
if c == 0x1B {
return i;
}
if c == 0xC2 && i + 1 < end && (b[(i + 1) as usize] & 0xE0) == 0x80 {
return i;
}
}
end
}

#[test]
fn find_control_matches_ref_find_control_across_simd_swar_and_c1_boundaries() {
rt::testing::check(|| {
let mut buf = vec![0; 300];
for i in 0u64..300 {
buf[i as usize] = if i % 2 == 0 {
b'a'
} else {
b'z'
};
}
// Empty, reversed, and past-end bounds.
let empty: &[u8] = b"";
assert_eq!(find_control(empty, 0, 0), ref_find_control(empty, 0, 0));
assert_eq!(find_control(empty, 0, 10), ref_find_control(empty, 0, 10));
assert_eq!(find_control(&buf, 50, 10), ref_find_control(&buf, 50, 10));
assert_eq!(find_control(&buf, 0, 999), ref_find_control(&buf, 0, 999));
// Sweep lengths across scalar, SWAR, 32-byte, 33..=64 overlap, and multi-chunk SIMD paths.
let lens: [u64; 14] = [1, 7, 8, 15, 16, 31, 32, 33, 63, 64, 65, 127, 128, 260];
let froms: [u64; 4] = [0, 1, 7, 31];
for &len in lens.iter() {
let slice = &(&buf)[..len as usize];
for &from in froms.iter() {
assert_eq!(find_control(slice, from, len), ref_find_control(slice, from, len));
}
for pos in 0..len {
let orig = (&buf)[pos as usize];
buf[pos as usize] = 0x1B;
assert_eq!(find_control(&buf, 0, len), ref_find_control(&buf, 0, len));
assert_eq!(find_control(&buf, pos, len), ref_find_control(&buf, pos, len));
buf[pos as usize] = 0xC2;
assert_eq!(find_control(&buf, 0, len), ref_find_control(&buf, 0, len));
if pos + 1 < len {
let orig_next = (&buf)[(pos + 1) as usize];
let trails: [u8; 4] = [0x80, 0x9F, 0xA0, 0xA9];
for &trail in trails.iter() {
buf[(pos + 1) as usize] = trail;
assert_eq!(find_control(&buf, 0, len), ref_find_control(&buf, 0, len));
// Cutoff right between 0xC2 and its trail byte must not report a C1 control.
assert_eq!(find_control(&buf, 0, pos + 1), ref_find_control(&buf, 0, pos + 1));
}
buf[(pos + 1) as usize] = orig_next;
}
buf[pos as usize] = orig;
}
}
// Latin-1 0xC2 0xA9 stream triggering find_control_c2 with a late C1 or ESC.
for i in 0u64..300 {
buf[i as usize] = if i % 2 == 0 {
0xC2
} else {
0xA9
};
}
assert_eq!(find_control(&buf, 0, 300), ref_find_control(&buf, 0, 300));
buf[257] = 0x9B;
assert_eq!(find_control(&buf, 0, 300), ref_find_control(&buf, 0, 300));
assert_eq!(find_control(&buf, 1, 257), ref_find_control(&buf, 1, 257));
buf[257] = 0xA9;
buf[259] = 0x1B;
assert_eq!(find_control(&buf, 0, 300), ref_find_control(&buf, 0, 300));
Ok(())
});
}
