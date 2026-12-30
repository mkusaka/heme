//! `pkg/regex/pcre_prefilter_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_aho::*;
#[allow(unused_imports)]
use crate::tests_aho_word_list::*;
#[allow(unused_imports)]
use crate::tests_bitstate::*;
#[allow(unused_imports)]
use crate::tests_compile_options::*;
#[allow(unused_imports)]
use crate::tests_fast_lit::*;
#[allow(unused_imports)]
use crate::tests_l2_regex_fast::*;
#[allow(unused_imports)]
use crate::tests_parse_bounds::*;
#[allow(unused_imports)]
use crate::tests_pcre_parse::*;
#[allow(unused_imports)]
use crate::tests_pike_perf::*;
#[allow(unused_imports)]
use crate::tests_posix_dialect::*;
#[allow(unused_imports)]
use crate::tests_re2_vectors::*;
#[allow(unused_imports)]
use crate::tests_regex_literal::*;
#[allow(unused_imports)]
use crate::tests_regex_offset_sink::*;
#[allow(unused_imports)]
use crate::tests_regex_pcre::*;
#[allow(unused_imports)]
use crate::tests_regex_pike::*;
#[allow(unused_imports)]
use crate::tests_regex_prefilter::*;
#[allow(unused_imports)]
use crate::tests_regex_run::*;
#[allow(unused_imports)]
use crate::tests_regex_teddy::*;
#[allow(unused_imports)]
use crate::tests_regex::*;
#[allow(unused_imports)]
use crate::tests_ucd_scripts::*;
#[allow(unused_imports)]
use crate::tests_unicode16_props::*;
#[allow(unused_imports)]
use crate::tests_v014_parity::*;
#[allow(unused_imports)]
use crate::tests_v015_regex_parity::*;
#[allow(unused_imports)]
use crate::tests_v016_bytes::*;
#[allow(unused_imports)]
use crate::tests_v016_pcre_regex::*;
#[allow(unused_imports)]
use crate::tests_v017_issue250::*;
#[allow(unused_imports)]
use crate::tests_v018_regex_fix::*;
#[allow(unused_imports)]
use crate::tests_word_boundary::*;

#[test]
fn pcre_inner_literal_gating_fixed_bounded_wide_unbounded_lit2_and_from_0() {
rt::testing::check(|| {
let fixed = compile_pcre("(?<![\\w-])[A-Za-z0-9]{20}XTAG[A-Za-z0-9]{5}")?;
let (f_on, f_min, f_max) = pcre_inner_gate(&fixed.plan);
assert!(f_on && f_min == 20 && f_max == 20);
let hay = "   0123456789abcdefghijXTAGvwxyz -0123456789abcdefghijXTAGvwxyz 0123456789abcdefghijXTAGvwxyz";
assert!(pcre_span_eq(fixed.find(hay.as_bytes()), 3, 32));
assert!(pcre_span_eq(fixed.find_at(hay.as_bytes(), 4), 64, 93));
assert!(matches!(fixed.find_at(hay.as_bytes(), 65), None));
let bounded = compile_pcre("(?<![A-Za-z0-9_.-])[A-Za-z0-9_.-]{0,30}?label(?:ed)?_item=\\$2a\\$[a-z0-9]{10}")?;
assert!(!bounded.is_linear);
assert!(pcre_span_eq(bounded.find(b"noise... user_labeled_item=$2a$0123456789 end"), 9, 41));
assert!(!bounded.is_match(b"noise... user_labeled_item=$2b$0123456789"));
assert!(!bounded.is_match(b"noise... user_other=$2a$0123456789"));
// Multi-byte Arabic-Indic digit (U+0665, 2 UTF-8 bytes) before `Z~` must not overshoot max_before.
let wide = compile_pcre("(?<!#)\\d{3}Z~[a-z]{2}")?;
assert!(!wide.plan.anchor.use_lit);
assert!(pcre_span_eq(wide.find("xxxxxxxxxxxxxxxx\u{0665}\u{0665}\u{0665}Z~ok".as_bytes()), 16, 26));
// 64-byte literal run split inside a repeat preserves exact `min_before`/`max_before`.
let split = compile_pcre(&rt::text(&[&"(?<!#)[0-9]", &pcre_repeat_str("a", 62), &"a{3}ZZQQ"]))?;
assert!(pcre_span_eq(split.find(rt::text(&[&"...7", &pcre_repeat_str("a", 65), &"ZZQQ"]).as_bytes()), 3, 73));
let unb = compile_pcre("(?<!#)([a-z]+)[0-9]*__MARK__([0-9]+)")?;
assert!(!unb.plan.anchor.use_lit);
let caps = unb.captures_at(b"aa__MARK__1 bb99__MARK__22", 5);
assert!(matches!(caps, Some(_)));
if let Some(cs) = &caps {
assert!(pcre_span_eq(cs[0], 12, 26));
assert!(pcre_span_eq(cs[1], 12, 14));
assert!(pcre_span_eq(cs[2], 24, 26));
}
// Lazy slot init avoids growing `sc.caps` on a gate-rejected miss, then populates on a hit.
let mut sc_lazy = pcre_scratch_new();
assert!(matches!(unb.find_at_scratch(b"no marker here", 0, &mut sc_lazy), None));
assert_eq!(sc_lazy.caps.len() as u64, 0);
assert!(pcre_span_eq(unb.find_at_scratch(b"aa__MARK__1", 0, &mut sc_lazy), 0, 11));
let lin = compile_pcre_with("(?<![0-9])[a-z]{2}ZZQQ[0-9]{2}", PcreOptions { need_captures: false, case_insensitive: false, multi_line: false, dot_all: false, crlf: false, script_extensions: true })?;
assert!(lin.is_linear);
assert!(pcre_span_eq(lin.find(b"9abZZQQ12 cdZZQQ34"), 10, 18));
assert!(!lin.is_match(b"9abZZQQ12"));
// Short `start_scan` literal equal to `Lit1` does not double-scan via `buf_pf`.
let short_lit = compile_pcre("ab[0-9]+")?;
let (sl_on, _, _) = pcre_inner_gate(&short_lit.plan);
assert!(!sl_on);
let short_lit2 = compile_pcre("(?i:co[a-z]+)=[0-9]{8}")?;
let (sl2_on, _, _) = pcre_inner_gate(&short_lit2.plan);
assert!(!sl2_on);
let reset = compile_pcre("foo\\Kbar")?;
assert!(pcre_span_eq(reset.find(b"xxfoobar"), 5, 8));
let reset_in = compile_pcre("[a-z]{2}foo\\Kbar")?;
assert!(pcre_span_eq(reset_in.find(b"11zzfoobar"), 7, 10));
// Scoped `(?-u)` raw byte before an inner literal matches inside a UTF-8 scalar.
let raw = compile_pcre("(?<!#)(?-u:\\xa9)ZZQQ")?;
assert!(!raw.unicode);
assert!(pcre_span_eq(raw.find("xxxx\u{00e9}ZZQQ".as_bytes()), 5, 10));
// Top-level `AltLits` crosses the 4096-byte window boundary and clamps to `limit - work`.
let ab = compile_pcre("alpha_one=[0-9]|beta_two=[0-9]")?;
assert!(matches!(ab.plan.buf_pf, PcreBufPf::AltLits { .. }));
let cross = rt::text(&[&pcre_repeat_str(".", 4094), &"alpha_one=7"]);
assert!(pcre_span_eq(ab.find(cross.as_bytes()), 4094, 4105));
let pad = pcre_repeat_str(".", 8192);
let mut ist0 = pcre_inner_state_new();
let mut w0: u64 = 99;
let mut af0: u64 = 0;
assert!(matches!(pcre_inner_advance(&ab, pad.as_bytes(), 0, 0, 0, 0, &mut ist0, &mut w0, 100, &mut af0), ScanStep::OverBudget));
assert_eq!(w0, 100);
Ok(())
});
}

#[test]
fn pcre_inner_gate_windowed_disarm_for_dense_req2_lit1_lit2_from_behind_and_altlits() {
rt::testing::check(|| {
let cap: u64 = PCRE_GATE_MIN_WORK + PCRE_GATE_WIN * 64 + 4096;
// Dense one-shot `req2` stops near `PCRE_GATE_MIN_WORK` and leaves sparse `req1` armed.
let e64 = pcre_repeat_str("e", 64);
let eblk = rt::text(&[&pcre_repeat_str("e", 62), &"x"]);
let m_r2 = compile_pcre(&rt::text(&[&"(?<!#)[a-z]{0,50}ZZQQ[0-9]", &e64]))?;
let m_r2_bt = compile_pcre(&rt::text(&[&"(?<!#)([a-z]{0,50})ZZQQ[0-9]", &e64]))?;
assert!(m_r2.is_linear && !m_r2_bt.is_linear);
let h_r2 = rt::text(&[&"ZZQQx", &pcre_repeat_str(&eblk, 60000), &"ZZQQ0", &e64]);
let (r2_on, r2_min, r2_max) = pcre_inner_gate(&m_r2.plan);
assert!(r2_on);
let mut ist_r2 = pcre_inner_state_new();
let mut w_r2: u64 = 0;
let mut af: u64 = 0;
assert!(matches!(pcre_inner_advance(&m_r2, h_r2.as_bytes(), 0, 0, r2_min, r2_max, &mut ist_r2, &mut w_r2, 500_000_000, &mut af), ScanStep::Hit(0)));
assert!(w_r2 >= PCRE_GATE_MIN_WORK && w_r2 <= cap && ist_r2.req_hit == 0);
assert!(pcre_span_eq(m_r2.try_find(h_r2.as_bytes())?, 3_779_955, 3_780_074));
assert!(pcre_span_eq(m_r2_bt.try_find(h_r2.as_bytes())?, 3_779_955, 3_780_074));
// Dense `Lit1` (unbounded prefix) disarms in one window past `PCRE_GATE_MIN_WORK`.
let z64 = pcre_repeat_str("z", 64);
let zblk = rt::text(&[&pcre_repeat_str("z", 62), &"x"]);
let m_l1 = compile_pcre(&rt::text(&[&"(?<!#)[a-z]{0,50}[0-9].*", &z64]))?;
let (l1_on, l1_min, l1_max) = pcre_inner_gate(&m_l1.plan);
assert!(l1_on && l1_min == 1 && l1_max == u64::MAX);
let h_l1 = rt::text(&[&pcre_repeat_str(&zblk, 60000), &"0", &z64]);
let mut ist_l1 = pcre_inner_state_new();
let mut w_l1: u64 = 0;
assert!(matches!(pcre_inner_advance(&m_l1, h_l1.as_bytes(), 0, 0, l1_min, l1_max, &mut ist_l1, &mut w_l1, 500_000_000, &mut af), ScanStep::Hit(0)));
assert!(w_l1 >= PCRE_GATE_MIN_WORK && w_l1 <= cap && ist_l1.req_hit == h_l1.len() as u64 && ist_l1.gate_base == 1);
assert!(pcre_span_eq(m_l1.try_find(h_l1.as_bytes())?, 3_779_950, 3_780_065));
// Both-dense `Lit2` (`z*64` + `z*63`) bounds each probe independently and still matches.
let z127 = pcre_repeat_str("z", 127);
let m_l2 = compile_pcre(&rt::text(&[&"[0-9]*", &z127]))?;
let (l2_on, l2_min, l2_max) = pcre_inner_gate(&m_l2.plan);
assert!(l2_on && matches!(m_l2.plan.buf_pf, PcreBufPf::Lit2 { .. }));
let h_l2 = rt::text(&[&z64, &"x", &pcre_repeat_str(&rt::text(&[&pcre_repeat_str("z", 61), &"x"]), 45000), &z127]);
let mut ist_l2 = pcre_inner_state_new();
let mut w_l2: u64 = 0;
assert!(matches!(pcre_inner_advance(&m_l2, h_l2.as_bytes(), 0, 0, l2_min, l2_max, &mut ist_l2, &mut w_l2, 500_000_000, &mut af), ScanStep::Hit(0)));
assert!(w_l2 <= cap && ist_l2.req_hit == 0);
assert!(matches!(pcre_inner_advance(&m_l2, h_l2.as_bytes(), 1, 0, l2_min, l2_max, &mut ist_l2, &mut w_l2, 500_000_000, &mut af), ScanStep::Hit(_)));
assert!(w_l2 <= cap * 2 && ist_l2.req_hit == h_l2.len() as u64);
assert!(pcre_span_eq(m_l2.try_find(h_l2.as_bytes())?, 2_790_065, 2_790_192));
// Dense `from_behind` probe is also windowed and clamped to `limit - work`.
let m_fb = compile_pcre(&rt::text(&[&"(?<=", &z64, &"[0-9])[a-z]"]))?;
let (fb_on, fb_min, fb_max) = pcre_inner_gate(&m_fb.plan);
assert!(fb_on && matches!(&m_fb.plan.buf_pf, PcreBufPf::Lit1 { req, .. } if req.from_behind));
let h_fb = rt::text(&[&pcre_repeat_str(&zblk, 1000), &z64, &"0a"]);
let mut ist_fb = pcre_inner_state_new();
let mut w_fb: u64 = 0;
assert!(matches!(pcre_inner_advance(&m_fb, h_fb.as_bytes(), 65, 0, fb_min, fb_max, &mut ist_fb, &mut w_fb, 500_000_000, &mut af), ScanStep::Hit(65)));
assert!(w_fb >= PCRE_GATE_MIN_WORK && w_fb <= cap && ist_fb.req_hit == h_fb.len() as u64);
let mut ist_fb2 = pcre_inner_state_new();
let mut w_fb2: u64 = 99;
assert!(matches!(pcre_inner_advance(&m_fb, h_fb.as_bytes(), 65, 0, fb_min, fb_max, &mut ist_fb2, &mut w_fb2, 100, &mut af), ScanStep::OverBudget));
assert_eq!(w_fb2, 100);
assert!(pcre_span_eq(m_fb.try_find(h_fb.as_bytes())?, 63_065, 63_066));
// Probe-dense 8-arm 64-byte `AltLits` (rotated and unrotated) disarms instead of OverBudget.
let e54 = pcre_repeat_str("e", 54);
let mut apat: Str = Str::new();
let mut rblk: Str = Str::new();
let mut a0: Str = Str::new();
let mut a7: Str = Str::new();
for i in 0u64..8 {
let arm = rt::text(&[&pcre_repeat_str("e", i), &"t", &pcre_repeat_str("e", 7 - i), &"zq", &e54]);
if i > 0 {
apat.push_str("|");
}
apat.push_str(&arm);
apat.push_str("[0-9]");
rblk.push_str(&arm);
rblk.push_str("x");
if i == 0 {
a0.push_str(&arm);
} else if i == 7 {
a7.push_str(&arm);
}
}
rblk.push_str(&pcre_repeat_str("zq", 1788));
let ma = compile_pcre(&apat)?;
assert!(matches!(ma.plan.buf_pf, PcreBufPf::AltLits { .. }));
assert!(pcre_span_eq(ma.try_find(rt::text(&[&pcre_repeat_str(&rblk, 36), &a0, &"0"]).as_bytes())?, 147_456, 147_521));
let zq4k = pcre_repeat_str("zq", 2048);
assert!(pcre_span_eq(ma.try_find(rt::text(&[&zq4k, &a7, &"0"]).as_bytes())?, 4096, 4161));
assert!(pcre_span_eq(ma.try_find(rt::text(&[&pcre_repeat_str(&zq4k, 245), &a0, &"0"]).as_bytes())?, 1_003_520, 1_003_585));
// `pcre_count` reuses `PcreInnerState` across matches (backtracking and linear).
let mc = compile_pcre("(?=[a-z]*ZZQQ)")?;
assert!(!mc.is_linear);
let mut scc = mc.scratch();
assert_eq!(pcre_count(&mc, rt::text(&[&pcre_repeat_str("a", 500), &"ZZQQ"]).as_bytes(), false, &mut scc), 501);
assert!(!scc.budget_hit && scc.total_insns < 200_000);
let mc_lin = compile_pcre_with("(?<!#)[a-z]{2}ZZQQ", PcreOptions { need_captures: false, case_insensitive: false, multi_line: false, dot_all: false, crlf: false, script_extensions: true })?;
assert!(mc_lin.is_linear);
assert_eq!(mc_lin.count_all(b"abZZQQ #cdZZQQ efZZQQ", false), 2);
let mc_r2 = compile_pcre(&rt::text(&[&"(?<!#)([a-z])ZZQQ[0-9]", &e64]))?;
let mut scr2 = mc_r2.scratch();
let hc = rt::text(&[&"aZZQQ0", &e64, &" bZZQQ0", &e64]);
assert_eq!(pcre_count(&mc_r2, hc.as_bytes(), false, &mut scr2), 2);
assert!(!scr2.budget_hit);
Ok(())
});
}

#[test]
fn pcre_posbehind_with_from_0_and_prev_forbid_edge_cases() {
rt::testing::check(|| {
let pb = compile_pcre("(?<=prefix_)val")?;
assert!(pcre_span_eq(pb.find_at(b"prefix_val", 7), 7, 10));
let pb_var = compile_pcre("(?<=prefix_[0-9])[a-z]+")?;
assert!(pcre_span_eq(pb_var.find_at(b"prefix_5val", 8), 8, 11));
assert!(!pb_var.is_match(b"other_5val"));
let nf = compile_pcre("(?<![A-Za-z0-9_.-])ok")?;
assert!(nf.plan.prev_forbid.allows(b'a') && !nf.plan.prev_forbid.allows(b' '));
assert!(pcre_span_eq(nf.find(b"ok"), 0, 2));
assert!(pcre_span_eq(nf.find(b"aok ok"), 4, 6));
assert!(pcre_span_eq(nf.find("\u{00e9}ok".as_bytes()), 2, 4));
let neg = compile_pcre("(?<![^a])x")?;
assert!(pcre_span_eq(neg.find(b"x"), 0, 1));
assert!(pcre_span_eq(neg.find(b"bx ax"), 4, 5));
assert!(!neg.is_match("\u{00e9}x".as_bytes()));
let emp = compile_pcre("(?<!a)b?")?;
assert!(pcre_span_eq(emp.find_at(b"a", 0), 0, 0));
assert!(matches!(emp.find_at(b"a", 1), None));
assert!(pcre_span_eq(emp.find_at(b"ab", 1), 2, 2));
assert!(pcre_span_eq(emp.find_at(b"x", 1), 1, 1));
Ok(())
});
}

#[test]
fn pcre_series_altlits_dedup_and_4096_byte_boundary_crossing() {
rt::testing::check(|| {
let m = compile_pcre("(?i:(?:alpha_one|beta_two))=[a-z]{8}")?;
assert!(matches!(m.plan.buf_pf, PcreBufPf::AltLits { .. }));
assert!(pcre_span_eq(m.find(b"xx BETA_TWO=abcdefgh yy"), 3, 20));
assert!(!m.is_match(b"xx gamma_three=abcdefgh yy"));
let cross = rt::text(&[&pcre_repeat_str(".", 4094), &"alpha_one=abcdefgh"]);
assert!(pcre_span_eq(m.find(cross.as_bytes()), 4094, 4112));
let m2 = compile_pcre("(?i:(?:foo_key|new_foo_key))([a-z0-9]{8})")?;
assert!(pcre_span_eq(m2.find(b"..NEW_FOO_KEY12345678"), 2, 21));
let dup = compile_pcre("(?i:(?:[0-9]foo_bar|[a-z]foo_bar))=[0-9]{2}")?;
assert!(matches!(dup.plan.buf_pf, PcreBufPf::Lit1 { .. }));
if let PcreBufPf::Lit1 { req, .. } = &dup.plan.buf_pf {
assert!((!req.pre_ne || (req.pre.allows(b'9') && req.pre.allows(b'a') && req.pre.allows(b'A'))));
}
assert!(pcre_span_eq(dup.find(b"..9FOO_BAR=42"), 2, 13));
assert!(pcre_span_eq(dup.find(b"..aFOO_BAR=42"), 2, 13));
assert_eq!(dup.find_buf_candidate_fast(b"..aFOO_BAR=42", 0, false), 3);
let dup_opt = compile_pcre("(?:[0-9]foo_bar|foo_bar)=[0-9]{2}")?;
assert!(matches!(&dup_opt.plan.buf_pf, PcreBufPf::Lit1 { req, .. } if req.bytes.len() == 7 && !req.pre_ne));
assert!(pcre_span_eq(dup_opt.find(b"foo_bar=42"), 0, 10));
assert_eq!(dup_opt.find_buf_candidate_fast(b"foo_bar=42", 0, false), 0);
// Nested alternation arm containing a 1-byte punctuation literal still expands the longer arms.
let nested = compile_pcre("(?i:(?:northwind|southstar)=|(?:northwind|southstar)[a-z]{0,4}\\()[0-9]{4}")?;
assert!(matches!(nested.plan.buf_pf, PcreBufPf::AltLits { .. }));
if let PcreBufPf::AltLits { lits, .. } = &nested.plan.buf_pf {
assert_eq!(lits.len() as u64, 2);
}
assert!(pcre_span_eq(nested.find(b"..SOUTHSTARab(1234"), 2, 18));
assert!(!nested.is_match(b"..other(1234"));
// Short shared prefix upgrades to longer `AltLits`; shared 4+ byte literal collapses to `Lit1`.
let sp = compile_pcre("(?i:(?:corundum|co_item_tag))=[0-9]{8}")?;
assert!(matches!(sp.plan.buf_pf, PcreBufPf::AltLits { .. }));
assert!(pcre_span_eq(sp.find(b"..co_item_tag=12345678"), 2, 22));
let shared = compile_pcre("(?i:pinewood=[0-9]+|pinewood[a-z]{0,4}\\(key=[0-9]+)")?;
assert!(matches!(shared.plan.buf_pf, PcreBufPf::Lit1 { .. }));
assert!(pcre_span_eq(shared.find(b"..PINEWOODx(key=77"), 2, 18));
Ok(())
});
}

#[test]
fn pcre_unicode_s_k_fold_twins_via_first_fold_twin_monotonicity_and_budget() {
rt::testing::check(|| {
let sb = compile_pcre("(?i:sendword)=[0-9]+")?;
assert!(matches!(&sb.plan.buf_pf, PcreBufPf::Lit1 { req, .. } if matches!(req.twins, AcFoldTwins::LongS)));
assert!(pcre_span_eq(sb.find(b"sendword=1"), 0, 10));
assert!(pcre_span_eq(sb.find(b"SENDWORD=1"), 0, 10));
assert!(pcre_span_eq(sb.find("xxx\u{017f}endword=1".as_bytes()), 3, 14));
let ml = "a\n\u{017f}endword=1";
assert!(pcre_span_eq(sb.find(ml.as_bytes()), 2, 13));
assert_eq!(sb.find_buf_candidate_fast(ml.as_bytes(), 0, false), 2);
// Twin past `AC_TWIN_CHUNK_MIN` (256 B), straddling `cap`, and `AltLits` crossing 4096 B.
let w300 = rt::text(&[&pcre_repeat_str(".", 300), &"\u{017f}endword=9"]);
assert!(pcre_span_eq(sb.find(w300.as_bytes()), 300, 311));
assert_eq!(pcre_first_twin(b"x\xe2\x84\xaa", 0, 2, AcFoldTwins::Kelvin), 1);
assert_eq!(pcre_first_twin(b"x\xe2\x84\xaa", 0, 1, AcFoldTwins::Kelvin), 1);
assert_eq!(pcre_first_twin(b"x\xe2\x84\xaa", 2, 4, AcFoldTwins::Kelvin), 4);
assert_eq!(pcre_first_twin(b"x\xc5\xbf", 0, 2, AcFoldTwins::LongS), 1);
assert_eq!(pcre_first_twin(b"\xe2\x84", 0, 2, AcFoldTwins::Both), 2);
let alt_tw = compile_pcre("(?i:(?:sendword|northkey))=[0-9]+")?;
let c4k = rt::text(&[&pcre_repeat_str(".", 4094), &"north\u{212a}ey=7"]);
assert!(pcre_span_eq(alt_tw.find(c4k.as_bytes()), 4094, 4106));
let ky = compile_pcre("(?i:key)=[0-9]+")?;
assert!(matches!(&ky.plan.buf_pf, PcreBufPf::Lit1 { req, .. } if matches!(req.twins, AcFoldTwins::Kelvin)));
assert!(pcre_span_eq(ky.find("zz\u{212a}ey=1".as_bytes()), 2, 9));
// Non-twin 0xE2 0x80 0x94 and 0xC5 0x81 must not miss later matches or trap.
let raw: &[u8] = b"\xe2\x80\x94\xc5\x81 key=7";
assert!(pcre_span_eq(ky.find(raw), 6, 11));
assert!(!sb.is_match(raw));
let mid = compile_pcre("(?i:basan)")?;
assert!(pcre_span_eq(mid.find("xxba\u{017f}an".as_bytes()), 2, 8));
let tail = compile_pcre("(?i:bass)")?;
assert!(pcre_span_eq(tail.find("xxba\u{017f}\u{017f}".as_bytes()), 2, 8));
// `req2` with a fold twin starting before `req1`'s `scan_from` uses fresh twin cursors.
let r2_tw = compile_pcre("(?<!#)(?i:send)[0-9]{2}(?i:szzqq)")?;
assert!(matches!(r2_tw.plan.buf_pf, PcreBufPf::Lit2 { .. }));
assert!(pcre_span_eq(r2_tw.find("\u{017f}end12szzqq".as_bytes()), 0, 12));
// Twin-dense haystack holds the twin watermark instead of rescanning and hitting OverBudget.
let s64 = pcre_repeat_str("s", 64);
let ms64 = compile_pcre(&rt::text(&[&"(?i:", &s64, &")"]))?;
let blk = rt::text(&[&pcre_repeat_str("s", 63), &"x\u{017f}x"]);
let dense = rt::text(&[&pcre_repeat_str(&blk, 600), &s64]);
assert!(pcre_span_eq(ms64.try_find(dense.as_bytes())?, 40_200, 40_264));
// Budgeted twin-bearing `AltLits` caps twin-arm starts at `best` and stops at `limit - work`.
let kpat = "(?:(?i:k{16}k{16}k{16}k{10})[0-9]|(?i:k{16}k{16}k{16}k{11})[0-9]|(?i:k{16}k{16}k{16}k{12})[0-9]|(?i:k{16}k{16}k{16}k{13})[0-9]|(?i:k{16}k{16}k{16}k{14})[0-9]|(?i:k{16}k{16}k{16}k{15})[0-9]|(?i:k{16}k{16}k{16}k{16})[0-9]|KK[0-9])";
let mk = compile_pcre(kpat)?;
assert!(matches!(mk.plan.buf_pf, PcreBufPf::AltLits { .. }));
let khay = pcre_repeat_str(&rt::text(&[&pcre_repeat_str("KKk", 18), &"KKx"]), 8);
let mut istk = pcre_inner_state_new();
let mut wk: u64 = 0;
let mut afk: u64 = 7;
assert!(matches!(pcre_inner_advance(&mk, khay.as_bytes(), 1, 0, 0, 0, &mut istk, &mut wk, 100_000, &mut afk), ScanStep::Hit(3)));
assert!(wk > 200 && wk < 2000);
let mut istk2 = pcre_inner_state_new();
let mut wk2: u64 = 0;
let mut afk2: u64 = 7;
assert!(matches!(pcre_inner_advance(&mk, khay.as_bytes(), 1, 0, 0, 0, &mut istk2, &mut wk2, 100, &mut afk2), ScanStep::OverBudget));
// `pcre_count` reuses monotonic twin cursors across matches.
let ck = compile_pcre("(?=(?i:k{16}k{16}k{16}k{16}))")?;
let mut sck = ck.scratch();
assert_eq!(pcre_count(&ck, pcre_repeat_str("k", 2000).as_bytes(), false, &mut sck), 1937);
assert!(!sck.budget_hit && sck.total_insns < 200_000);
assert_eq!(ck.count_all(rt::text(&[&pcre_repeat_str("k", 64), &"\u{212a}", &pcre_repeat_str("k", 63), &"\u{212a}"]).as_bytes(), false), 66);
let ca = compile_pcre("(?i:k{16}k{16}k{16}k{16})|(?i:sk{16}k{16}k{16}k{15})|(?i:s{16}s{16}s{16}s{16})|aa")?;
let mut sca = ca.scratch();
assert_eq!(pcre_count(&ca, pcre_repeat_str("aax", 1000).as_bytes(), false, &mut sca), 1000);
assert!(!sca.budget_hit && sca.total_insns < 60_000);
Ok(())
});
}
