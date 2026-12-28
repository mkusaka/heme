//! `pkg/fuzzy/fuzzy.blood`.
use crate::*;

/// How a `Matcher` compares text: `Smart` folds only when the needle holds no upper-case scalar
/// (the picker default), `Sensitive` never folds, `Insensitive` always folds via Unicode simple
/// case folding.
#[derive(Clone, Copy, Debug)]
pub enum CaseMode {
    Smart,
    Sensitive,
    Insensitive,
}

/// Resolved per-needle case-folding choice produced by [[fold_of]] after resolving
/// [[CaseMode.Smart]]: `Sensitive` compares bytes and scalars verbatim, while `Fold` applies
/// ASCII or Unicode simple case folding.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaseFold {
    Sensitive,
    Fold,
}
rt::shown_piece!(CaseFold);
impl std::fmt::Display for CaseFold {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CaseFold::Sensitive => f.write_str("CaseFold.Sensitive"),
            CaseFold::Fold => f.write_str("CaseFold.Fold"),
        }
    }
}

/// One accepted match: its score (exact optimal Gotoh DP within `MAX_DP_NEEDLE` and
/// `MAX_DP_HAYSTACK`; two-start linear greedy approximation past either cap), and the strictly
/// increasing byte positions inside the haystack covering every matched byte/scalar.
#[derive(Clone, Debug)]
pub struct Match {
    pub score: i64,
    pub positions: Vec<u64>,
}

/// One line `rank_lines` kept: the line's index in the input, and its total score.
#[derive(Clone, Copy, Debug)]
pub struct Ranked {
    pub index: u64,
    pub score: i64,
}

/// A half-open `[start, end)` byte span inside a line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ByteSpan {
    pub start: u64,
    pub end: u64,
}

/// Forward-scan prefilter bounds: earliest `pos[0]` (`first`) and exclusive end `hi` (`hi - 1 <= pos[n - 1]`).
#[derive(Clone, Copy, Debug)]
pub(crate) struct PreSpan {
    pub(crate) first: u64,
    pub(crate) hi: u64,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct SingleHit {
    pub(crate) score: i64,
    pub(crate) pos: u64,
}

/// Tight bounds the prefilter proved every valid subsequence embedding satisfies:
/// `first <= pos[0] <= lo` and `hi - 1 <= pos[n - 1] <= last`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Span {
    pub(crate) first: u64,
    pub(crate) lo: u64,
    pub(crate) hi: u64,
    pub(crate) last: u64,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Unit {
    pub(crate) code: u32,
    pub(crate) len: u64,
}

/// Whether an internal match pass computes only the score or also records matched byte positions.
#[derive(Clone, Copy, Debug)]
pub(crate) enum MatchTrace {
    ScoreOnly,
    Positions,
}

pub(crate) const SCORE_MATCH: i64 = 16;

pub(crate) const BONUS_FIRST: i64 = 16;

pub(crate) const BONUS_PATH: i64 = 10;

pub(crate) const BONUS_DELIM: i64 = 8;

pub(crate) const BONUS_CAMEL: i64 = 9;

pub(crate) const BONUS_CONSECUTIVE: i64 = 12;

pub(crate) const PENALTY_GAP_START: i64 = 3;

pub(crate) const PENALTY_GAP_EXT: i64 = 1;

pub(crate) const PENALTY_CASE: i64 = 1;

pub(crate) const ANCHOR_BONUS: i64 = 32;

/// High-bit tag for raw invalid UTF-8 bytes so they stay distinct from scalars and never fold.
pub(crate) const RAW_BYTE_TAG: u32 = 0x8000_0000;

/// The longest needle the dynamic program scores; longer ones take the greedy fallback.
pub(crate) const MAX_DP_NEEDLE: u64 = 256;

/// The widest tight candidate window `[first, last]` the dynamic program scores; wider ones take
/// the linear greedy fallback, so no input asks for a quadratic matrix or overflows `u16` parents.
pub(crate) const MAX_DP_HAYSTACK: u64 = 4096;

/// A cell no embedding reaches. Adding the largest bonus or subtracting a gap keeps it deeply
/// negative, which is what the `REACH_CUT` screen reads.
pub(crate) const UNREACHABLE: i64 = -1152921504606846976;

/// Half of `UNREACHABLE`: a score above it is a real embedding, not an arithmetic leftover.
pub(crate) const REACH_CUT: i64 = -576460752303423488;

/// Narrow DP sentinels: every reachable score within `MAX_DP_NEEDLE` x `MAX_DP_HAYSTACK` sits
/// well inside `[-100_000, +100_000]`, so `i32` rows keep scratch half the size in L1d.
pub(crate) const UNREACHABLE_DP: i32 = -1073741824;

pub(crate) const REACH_CUT_DP: i32 = -536870912;

pub(crate) const SCORE_MATCH_DP: i32 = SCORE_MATCH as i32;

pub(crate) const BONUS_CONSECUTIVE_DP: i32 = BONUS_CONSECUTIVE as i32;

pub(crate) const PENALTY_GAP_START_DP: i32 = PENALTY_GAP_START as i32;

pub(crate) const PENALTY_GAP_EXT_DP: i32 = PENALTY_GAP_EXT as i32;

pub(crate) const PENALTY_CASE_DP: i32 = PENALTY_CASE as i32;

pub(crate) const BONUS_FIRST_DP: i32 = BONUS_FIRST as i32;

pub(crate) const BONUS_PATH_U8: u8 = BONUS_PATH as u8;

pub(crate) const BONUS_CAMEL_U8: u8 = BONUS_CAMEL as u8;

pub(crate) const BONUS_DELIM_U8: u8 = BONUS_DELIM as u8;

pub(crate) const STEP_CONSEC_DP: i32 = SCORE_MATCH_DP + BONUS_CONSECUTIVE_DP;

pub(crate) const STEP_CONSEC_I16: i16 = STEP_CONSEC_DP as i16;

pub(crate) const PENALTY_GAP_START_I16: i16 = PENALTY_GAP_START as i16;

pub(crate) const PENALTY_GAP_EXT_I16: i16 = PENALTY_GAP_EXT as i16;

pub(crate) const PENALTY_CASE_I16: i16 = PENALTY_CASE as i16;

pub(crate) const LANE_STRIDE_I16: i16 = 16 * PENALTY_GAP_EXT_I16;

pub(crate) const STEP_GAP_DP: i32 = SCORE_MATCH_DP - PENALTY_GAP_START_DP + 2 * PENALTY_GAP_EXT_DP;

pub(crate) const BONUS_GAP_BIAS_U8: u8 = (SCORE_MATCH - PENALTY_GAP_START) as u8;

pub(crate) const SINGLE_INNER_CEIL_DP: i32 = SCORE_MATCH_DP + BONUS_PATH as i32;

pub(crate) const PAIR_FIRST_CEIL_DP: i32 = SCORE_MATCH_DP + BONUS_FIRST as i32 + STEP_CONSEC_DP;

pub(crate) const PAIR_INNER_CEIL_DP: i32 = SINGLE_INNER_CEIL_DP + STEP_CONSEC_DP;

pub(crate) const ONES: u64 = 0x0101_0101_0101_0101;

pub(crate) const HIGHS: u64 = 0x8080_8080_8080_8080;

pub(crate) const CASE_BITS: u64 = 0x2020_2020_2020_2020;

pub(crate) const SIMD_CUT: u64 = 256;

#[inline(always)]
pub(crate) fn is_upper(b: u8) -> bool {
    b.wrapping_sub(65) <= 25
}

#[inline(always)]
pub(crate) fn is_lower(b: u8) -> bool {
    b.wrapping_sub(97) <= 25
}

#[inline(always)]
pub(crate) fn to_lower(b: u8) -> u8 {
    if b.wrapping_sub(65) <= 25 {
        b.wrapping_add(32)
    } else {
        b
    }
}

/// A byte that separates words in a path or an identifier (`_`, `-`, `.`, `:`, `' '`, or `'\t'`;
/// excludes `'\n'`, `'\r'`, and other whitespace), so the byte after it starts a word.
#[inline(always)]
pub(crate) fn is_delim(c: u8) -> bool {
    c == b'_' || c == b'-' || c == b'.' || c == b':' || c == b' ' || c == b'\t'
}

#[inline(always)]
pub(crate) fn bytes_eq(a: u8, b: u8, fold: bool) -> bool {
    if fold {
        to_lower(a) == to_lower(b)
    } else {
        a == b
    }
}

/// Single-pass needle classification for ASCII fast paths:
/// bit 0 = has non-ASCII byte (returns `1` immediately),
/// bit 1 = has ASCII uppercase `'A'..'Z'`,
/// bit 2 = has ASCII `'s'`/`'S'`/`'k'`/`'K'` (the only ASCII targets of non-ASCII case folds).
#[inline]
pub(crate) fn scan_needle_flags(s: &[u8]) -> u8 {
    let mut flags: u8 = 0;
    for i in 0u64..s.len() as u64 {
        let b: u8 = s[i as usize];
        if b >= 128 {
            return 1;
        }
        if is_upper(b) {
            flags |= 2;
        }
        if is_ascii_sk_lower(b | 32) {
            flags |= 4;
        }
    }
    flags
}

/// Whether an ASCII-lowercased byte (`b | 32`) is `'s'` or `'k'`, the only targets of non-ASCII folds.
#[inline(always)]
pub(crate) fn is_ascii_sk_lower(lo: u8) -> bool {
    lo == b's' || lo == b'k'
}

/// Only two non-ASCII Unicode scalars fold to ASCII under CaseFolding.txt C+S:
/// `U+017F` (`ſ` -> `'s'`) and `U+212A` (`K` -> `'k'`).
#[inline]
pub fn has_ascii_sk(s: &[u8]) -> bool {
    let n: u64 = s.len() as u64;
    let mut i: u64 = 0;
    if n >= 32 {
        let bit5: U8x32 = U8x32::splat(32);
        let vs: U8x32 = U8x32::splat(115);
        let vk: U8x32 = U8x32::splat(107);
        while n.wrapping_sub(i) >= 32 {
            let lo: U8x32 = U8x32::load(s, i as usize) | bit5;
            if (lo.eq(vs) | lo.eq(vk)).any() {
                return true;
            }
            i = i.wrapping_add(32);
        }
    }
    while i < n {
        if is_ascii_sk_lower(s[i as usize] | 32) {
            return true;
        }
        i = i.wrapping_add(1);
    }
    false
}

/// Strictly decodes one valid UTF-8 scalar at `s[at..]`, or returns `(RAW_BYTE_TAG | b0, 1)` for
/// any ill-formed byte (overlong, surrogate, `> U+10FFFF`, truncated, or invalid lead byte).
#[cold]
pub(crate) fn decode_utf8_non_ascii(s: &[u8], at: u64, b0: u8) -> Unit {
    let dec: Decoded = match rt::bytes::decode_utf8_at(s, at) {
        Ok(v) => v,
        Err(_) => {
            return Unit {
                code: RAW_BYTE_TAG | b0 as u32,
                len: 1,
            };
        }
    };
    Unit {
        code: dec.c,
        len: dec.len,
    }
}

#[inline(always)]
pub(crate) fn decode_utf8_unit(s: &[u8], at: u64) -> Unit {
    let b0: u8 = s[at as usize];
    if b0 < 128 {
        Unit {
            code: b0 as u32,
            len: 1,
        }
    } else {
        decode_utf8_non_ascii(s, at, b0)
    }
}

/// True when `s` contains any ill-formed UTF-8 byte (tagged with `RAW_BYTE_TAG` by
/// `decode_utf8_unit`). Pure-ASCII slices exit immediately on the SIMD/SWAR path.
#[inline]
pub(crate) fn has_invalid_utf8(s: &[u8]) -> bool {
    if rt::bytes::is_ascii(s) {
        return false;
    }
    let mut i: u64 = 0;
    while i < s.len() as u64 {
        let u: Unit = decode_utf8_unit(s, i);
        if (u.code & RAW_BYTE_TAG) != 0 {
            return true;
        }
        i = i.wrapping_add(u.len);
    }
    false
}

/// Simple Unicode case fold for a decoded `Unit.code` (raw invalid bytes never fold).
#[inline(always)]
pub(crate) fn fold_unit(u: u32) -> u32 {
    if u < 128 {
        if u.wrapping_sub(65) <= 25 {
            u.wrapping_add(32)
        } else {
            u
        }
    } else if (u & RAW_BYTE_TAG) != 0 {
        u
    } else {
        rt::text::fold_char(rt::text::Char(u))
    }
}

/// UCD 18.0.0 `Lowercase` and `Uppercase` tables (5-bit base-64 delta-varint, derived from
/// official Unicode 18.0.0 `DerivedCoreProperties.txt`, retaining property-only scalars and
/// excluding `U+0295` removed after 16.0.0). Kept inlined so `pkg/fuzzy` keeps zero `pkg/`
/// dependencies (`std.text` exposes simple case mappings via `fold_char`/`lower_char`/`upper_char`
/// rather than the `Lowercase`/`Uppercase`/`L|N` properties); each 16-entry checkpoint array
/// records `(prev_cp, byte_off)` at range index `floor(k * range_count / 16)`. Verified for
/// decoded invariants, checkpoints, FNV-1a-64 hashes, `std.text.unicode_version() == "18.0.0"`,
/// and exhaustive `std.text.{lower,upper}_char` agreement in `pkg/fuzzy/fuzzy_tests.blood`.
pub(crate) const FZ_UCD_LOWERCASE: &str = "b3Pp10A040e1N1710101010101010101010101010101010101010101010101010101011101010101010101110101010101010101010101010101010101010101010102010122010203140203220201010201110203010212260202010101010101010111010101010101010112010301010101010101010101010101010101010101010101010101010101016202110401010101e22c171U4a30l10103023I0Rc11132101010101010101010101014102021t1p1101010101010101010101010101010101090101010101010101010101010101010101010101010101010101020101010101011101010101010101010101010101010101010101010101010101010101010101010101010101010101010101010101010i107i121dW2k113yN5ce2810v3/5b2010101010101010101010101010101010101010101010101010101010101010101010101010101010101010101010101010101010101010101010101010101010101010101010101010181010101010101010101010101010101010101010101010101010101010101010101010101010101010101010101010101885A78785A7878D2787878411603211832187A211z30D0GFk303130R04040218340b1F40lQPgW1p110311010104011173010101010101010101010101010101010101010101010101010101010101010101010101010101010101010101010101011701040Cf11050tiU010101010101010101010101010101010101010101010J010101010101010101010101012f401010101010121010101010101010101010101010101010101010101010101010101010101910102010101010401020121010101010101010101050501010101010101040102010101010101010L31012vPk11D6p2aWJ6C4jb1Png1h1i4d1X4A1E1611dE0221j11Dai1s1Z3LWz2VamLVX1OgkPPQ61HQPQ310161AQPQPQPQPQPQPQPQPQSRO15QO15QO15QO15QO1510uz191u1161011121L1010101210101010101010G6w1s1q1Z1uf2b1";

pub(crate) const FZ_UCD_LOWER_CHK_CP: [u32; 16] = [
    0, 332, 448, 546, 1021, 1212, 1302, 7722, 7810, 7904, 8501, 11446, 42590, 42830, 42942, 119996,
];

pub(crate) const FZ_UCD_LOWER_CHK_OFF: [u16; 16] = [
    0, 89, 177, 263, 356, 444, 532, 629, 717, 803, 893, 984, 1075, 1162, 1250, 1362,
];

pub(crate) const FZ_UCD_UPPERCASE: &str = "b2Pf3M16b101010101010101010101010101010101010101010101010101010102010101010101010201010101010101010101010101010101010101010101011101031101112231112311110101110201112101130702020201010101010101020101010101010101020201210101010101010101010101010101010101010101010101010101010107111201310101010b90103080601210111G18d10223010101010101010101010105020112s1q1010101010101010101010101010101010901010101010101010101010101010101010101010101010101010111010101010102010101010101010101010101010101010101010101010101010101010101010101010101010101010101010101010102f1jW2f11050sMv2te206k122aA01010101010101010101010101010101010101010101010101010101010101010101010101010101010101010101010101010101010101010101010101010101010101010101010101010901010101010101010101010101010101010101010101010101010101010101010101010101010101010101010101010109785A78785B010101087i23C3C3C4B3g8040322220346010101323A150QFJ0sPPqz1p1q10122010101310208210101010101010101010101010101010101010101010101010101010101010101010101010101010101010101010101010801040nkU010101010101010101010101010101010101010101010J010101010101010101010101010h4010101010101030101010101010101010101010101010101010101010101010101010101010A01011101010104010201030101010101010101010141410101010101010131011101010101010101140I0wR1tZKPfg1h1i4d1Y4A1E1611kx1s1Z4LWz2VamLVa2OhkPPQPQPQ01120212317QPQ1132716R113141036RPQPQPQPQPQPUOb1Ob1Ob1Ob1Ob10vX1070102030M010101030101010101010bm2b1oa2P6P6P";

pub(crate) const FZ_UCD_UPPER_CHK_CP: [u32; 16] = [
    0, 335, 445, 545, 1013, 1205, 1293, 7713, 7799, 7891, 8470, 11437, 42583, 42821, 42927, 119981,
];

pub(crate) const FZ_UCD_UPPER_CHK_OFF: [u16; 16] = [
    0, 87, 171, 257, 343, 429, 515, 609, 695, 779, 865, 956, 1042, 1127, 1213, 1317,
];

/// UCD 18.0.0 General Category `L | N` (`Lu|Ll|Lt|Lm|Lo|Nd|Nl|No`, excluding `Other_Lowercase` /
/// `Other_Uppercase` marks/symbols such as `U+0345`, `U+24B6..U+24E9`, and `_`), generated from
/// official Unicode 18.0.0 `extracted/DerivedGeneralCategory.txt` in the same 5-bit base-64
/// delta-varint format to match `fzf`'s `unicode.IsLetter || unicode.IsNumber` boundary check.
pub(crate) const FZ_UCD_ALNUM: &str = "q197P6Pp10711031121M1U1jE4BE47010b441123106012101J1s21k48f51f1116i121d2Q43n1k1L9411c310F17E20G01TTy2B0Ek191405L409030NO7A5N16Gj1W1v130I079491F47212L16103330G0D1124B252085412L16111111V3107922G8121L16111430I0F14990B7212L16111430U1124916B015321331101131323BM0LCI7121M1F30Q2112149861047121M191430U2114911H8121i120G052194I155H3N181026V9Hp111C699h1110141N1019119024109923a10VJC71d1R4t3k1KA65433031724CC0196f110502k11mA132610132i1132a1132610132E1y1132c2EJ3FGv2253lJ2G1P5k23A7HDIEHEC12Ft1d10403969M96y2742b1105f2AUh1h124Bl14P6Af1M9u1l1969D0Z2o1H739j1TDx1Qd1S93q12A5k122j131511305/5a2v8252f125271010101U2u11610321633254C5216t31255A5Gc3040291034601010131A2354401z1wMX1o2LwJTmd1e76331902f110502x170GM9616161616161616q20vE2P874244v2621z2135k11Z233AVq1Fa19U71Ea19h1EaA/n6a2muLd2n12m83RKo1GU2p2h182g32s240EG12131MD5At1Er1S9O530111f1AMPS7o1SA641O1i1N217496M303r11031242010O22A72C5252596161k11D212s3D96dZACM4q1ei8nB2j3g16C450191C141011111l3b1kBI/12v1i1Bu341g4J97P6PBy235252522d1B1P1I111E2Dc1W3Cm1Cy1H1u7S3q1GQ4d19T5f1AT2d14714k1Z4296d14d14h18t1CA1E16111A1E16113t1Cw99LA7O51j11Da25201l111302M2U2f188q1I115a14P6Pg1x14J2o1F3121SA8NU1Va171R64Gv1AL2Q5PN6q2i2x1s1Ds17j1C96f19MW6U1j161G5HLHh18LB3RHo1RKMCu1QT1120Dm1a1O799d1F940208c130Cp1E3BA104JBH1OJ1/1610131E197o1H9B7212L16111430I0C4U910201f110P010m1u1I35952Up1K11089g5o1j13e1p1K0B9g1k1D0796JSQLB46z5l1u3s2C72027111NF010E9g272g1G010S0Ah170L0Bn1J0Ii2H0v5a1F9681e1H0FS5Tq36111f1L09965111VE0796l14970o7IF01C1b1S9w20FKl1zSg3p35o6Cw9ji2a3Fpb1H5PWY35gIzv6TI9gw1yH7U196o2196TIp1G3C9161K5IqDm139g6w29O2Om1k250c2Ca2110E49Wg7e1b1/2s3DrSEs1Zq7316111i990T220E47lCei2k35C3879wc49go1JCJm3Oh4u21g2112021231B10161a21327161R131410361uA1O1O1U1O1U1O1U1O1U1O172r1ay1b4E6w1s1q1Z1s4m1A62940bATIl149wER49w6T2Af6U1211162491a7613111E1e628q1d27049xOW11213m2m11Ec631Q1110201913101060401010121110201010101011102316131310191G52141GeICdx29ga1/wj1a1+i41nu52qj7FnJcn2ZGcp1kW45jj8gYg1/bB";

pub(crate) const FZ_UCD_ALNUM_CHK_CP: [u32; 16] = [
    0, 2075, 2829, 3415, 4745, 7002, 8527, 42784, 55292, 66772, 68681, 70449, 72251, 92976, 120075,
    125260,
];

pub(crate) const FZ_UCD_ALNUM_CHK_OFF: [u16; 16] = [
    0, 113, 214, 313, 423, 540, 651, 783, 894, 1019, 1137, 1252, 1368, 1500, 1630, 1748,
];

#[inline]
pub(crate) fn fz_vdigit(b: u8) -> u64 {
    if b >= b'0' && b <= b'9' {
        (b as u64).wrapping_sub(48) << 1u64
    } else if b >= b'A' && b <= 86 {
        (b as u64).wrapping_sub(55) << 1u64
    } else if b >= b'a' && b <= b'z' {
        ((b as u64).wrapping_sub(97) << 1u64) | 1
    } else if b >= 87 && b <= b'Z' {
        ((b as u64).wrapping_sub(61) << 1u64) | 1
    } else if b == b'+' {
        61
    } else {
        63
    }
}

#[cold]
pub(crate) fn fz_ucd_contains(s: &str, chk_cp: [u32; 16], chk_off: [u16; 16], c: u32) -> bool {
    let mut slot: u64 = 0;
    for k in 1u64..16 {
        if c < chk_cp[k as usize] {
            break;
        }
        slot = k;
    }
    let mut at: u64 = chk_off[slot as usize] as u64;
    let mut prev: u64 = chk_cp[slot as usize] as u64;
    let target: u64 = c as u64;
    while at < s.len() as u64 {
        let mut gap: u64 = 0;
        let mut shg: u64 = 0;
        loop {
            let raw: u64 = fz_vdigit(s.as_bytes()[at as usize]);
            at = at.wrapping_add(1);
            gap = gap | (raw >> 1u64).wrapping_shl(shg as u32);
            if (raw & 1) == 0 {
                break;
            }
            shg = shg.wrapping_add(5);
        }
        let mut span: u64 = 0;
        let mut shs: u64 = 0;
        loop {
            let raw: u64 = fz_vdigit(s.as_bytes()[at as usize]);
            at = at.wrapping_add(1);
            span = span | (raw >> 1u64).wrapping_shl(shs as u32);
            if (raw & 1) == 0 {
                break;
            }
            shs = shs.wrapping_add(5);
        }
        let lo: u64 = prev.wrapping_add(gap);
        if target < lo {
            return false;
        }
        let hi: u64 = lo.wrapping_add(span);
        if target <= hi {
            return true;
        }
        prev = hi.wrapping_add(1);
    }
    false
}

/// Non-ASCII scalars that are targets of simple case folding (`CaseFolding.txt` C/S) while all
/// three outgoing mappings (`fold_char`, `lower_char`, `upper_char`) are identity:
/// U+00DF ß (<- U+1E9E ẞ), U+0390 ΐ, U+03B0 ΰ, U+FB06 ﬆ.
#[inline]
pub(crate) fn fz_is_inverse_only_fold_target(u: u32) -> bool {
    u == 0x00DF || u == 0x0390 || u == 0x03B0 || u == 0xFB06
}

/// Exact Latin-1 (`U+0080..U+00FF`) bitsets matching `FZ_UCD_{LOWERCASE,UPPERCASE,ALNUM}`.
pub(crate) const FZ_LATIN1_LOWER_LO: u64 = 0x0420040000000000;

pub(crate) const FZ_LATIN1_LOWER_HI: u64 = 0xff7fffff80000000;

pub(crate) const FZ_LATIN1_UPPER_HI: u64 = 0x000000007f7fffff;

pub(crate) const FZ_LATIN1_ALNUM_LO: u64 = 0x762c040000000000;

pub(crate) const FZ_LATIN1_ALNUM_HI: u64 = 0xff7fffffff7fffff;

#[inline(always)]
pub(crate) fn is_upper_unit(u: u32) -> bool {
    if u < 128 {
        u.wrapping_sub(65) <= 25
    } else if u < 256 {
        u >= 192 && (FZ_LATIN1_UPPER_HI.wrapping_shr(u.wrapping_sub(192) as u64 as u32) & 1) != 0
    } else if (u & RAW_BYTE_TAG) != 0 {
        false
    } else {
        fz_ucd_contains(
            FZ_UCD_UPPERCASE,
            FZ_UCD_UPPER_CHK_CP,
            FZ_UCD_UPPER_CHK_OFF,
            u,
        )
    }
}

#[inline(always)]
pub(crate) fn is_lower_unit(u: u32) -> bool {
    if u < 128 {
        u.wrapping_sub(97) <= 25
    } else if u < 192 {
        (FZ_LATIN1_LOWER_LO.wrapping_shr(u.wrapping_sub(128) as u64 as u32) & 1) != 0
    } else if u < 256 {
        (FZ_LATIN1_LOWER_HI.wrapping_shr(u.wrapping_sub(192) as u64 as u32) & 1) != 0
    } else if (u & RAW_BYTE_TAG) != 0 {
        false
    } else {
        fz_ucd_contains(
            FZ_UCD_LOWERCASE,
            FZ_UCD_LOWER_CHK_CP,
            FZ_UCD_LOWER_CHK_OFF,
            u,
        )
    }
}

/// True when decoded unit `u` is a Unicode Letter or Number (General Category `L | N`). Raw
/// invalid UTF-8 bytes and `_` return `false`, matching `fzf` 0.75.0 `charClassOf`.
#[inline(always)]
pub(crate) fn is_alnum_unit(u: u32) -> bool {
    if u < 128 {
        rt::text::is_ascii_alnum(u as u8)
    } else if u < 192 {
        (FZ_LATIN1_ALNUM_LO.wrapping_shr(u.wrapping_sub(128) as u64 as u32) & 1) != 0
    } else if u < 256 {
        (FZ_LATIN1_ALNUM_HI.wrapping_shr(u.wrapping_sub(192) as u64 as u32) & 1) != 0
    } else if (u & RAW_BYTE_TAG) != 0 {
        false
    } else {
        fz_ucd_contains(FZ_UCD_ALNUM, FZ_UCD_ALNUM_CHK_CP, FZ_UCD_ALNUM_CHK_OFF, u)
    }
}

/// True when `s` contains any valid non-ASCII scalar whose simple case-fold stays non-ASCII, or
/// any tagged malformed UTF-8 byte (such as `[0xff]`). Such a needle can never match a pure-ASCII
/// haystack.
pub fn requires_non_ascii(s: &[u8], fold: CaseFold) -> bool {
    if rt::bytes::is_ascii(s) {
        return false;
    }
    let folding: bool = matches!(fold, CaseFold::Fold);
    let mut i: u64 = 0;
    while i < s.len() as u64 {
        let u: Unit = decode_utf8_unit(s, i);
        if u.code >= 128 {
            if !folding {
                return true;
            }
            if fold_unit(u.code) >= 128 {
                return true;
            }
        }
        i += u.len;
    }
    false
}

/// Whether the valid scalar starting at `s[at]` has a distinct simple-case-folding partner (so
/// its raw UTF-8 bytes cannot serve as a literal byte prefilter when folding). Returns `false`
/// when `at >= s.len`, or for scalars like `U+0130` (`İ`) and `U+0131` (`ı`) whose simple
/// lower/upper mapping differs while their simple fold is itself with no other scalar folding in.
pub fn non_ascii_folds(s: &[u8], at: u64) -> bool {
    if at >= s.len() as u64 {
        return false;
    }
    let u: Unit = decode_utf8_unit(s, at);
    if u.code < 128 || (u.code & RAW_BYTE_TAG) != 0 {
        return false;
    }
    let c: u32 = rt::text::Char(u.code);
    let fc: u32 = rt::text::fold_char(c);
    if fc != u.code || fz_is_inverse_only_fold_target(u.code) {
        return true;
    }
    let lc: u32 = rt::text::lower_char(c);
    if lc != u.code && rt::text::fold_char(rt::text::Char(lc)) == u.code {
        return true;
    }
    let uc: u32 = rt::text::upper_char(c);
    uc != u.code && rt::text::fold_char(rt::text::Char(uc)) == u.code
}

/// Only `ſ` (0xC5 0xBF) and `K` (0xE2 0x84 0xAA) fold to ASCII; within DP caps, non-ASCII bytes
/// lacking those lead bytes share exact byte gap distances and `boundary_bonus_utf8`.
#[cold]
pub(crate) fn hay_has_sk_slow(hay: &[u8], n: u64) -> bool {
    hay.len() as u64 > MAX_DP_HAYSTACK
        || n > MAX_DP_NEEDLE
        || rt::bytes::find_byte2(hay, 0, hay.len() as u64, 0xC5, 0xE2) < hay.len() as u64
}

/// True when `(needle, hay, fold)` must use the UTF-8 scalar matcher instead of the ASCII byte path.
#[inline]
pub(crate) fn needs_unicode(needle: &[u8], hay: &[u8], fold: bool) -> bool {
    !rt::bytes::is_ascii(needle)
        || (fold
            && has_ascii_sk(needle)
            && !rt::bytes::is_ascii(hay)
            && hay_has_sk_slow(hay, needle.len() as u64))
}

/// Whether `s` holds an upper-case ASCII or Unicode scalar, which turns `CaseMode.Smart`
/// case-sensitive. Pure-ASCII inputs stay on the 8-byte SWAR fast path.
#[inline]
pub(crate) fn has_upper(s: &[u8]) -> bool {
    let n: u64 = s.len() as u64;
    let mut i: u64 = 0;
    let mut hi: u64 = 0;
    while i.wrapping_add(8) <= n {
        let w: u64 = load_u64_le(s, i);
        hi = hi | (w & HIGHS);
        let m: u64 = w & 0x7f7f_7f7f_7f7f_7f7f;
        let up: u64 = m.wrapping_add(0x3f3f_3f3f_3f3f_3f3f)
            & !m.wrapping_add(0x2525_2525_2525_2525)
            & !w
            & HIGHS;
        if up != 0 {
            return true;
        }
        i = i.wrapping_add(8);
    }
    while i < n {
        let b: u8 = s[i as usize];
        if is_upper(b) {
            return true;
        }
        if b >= 128 {
            hi = 1;
        }
        i = i.wrapping_add(1);
    }
    if hi == 0 {
        return false;
    }
    has_upper_unicode(s)
}

#[cold]
pub(crate) fn has_upper_unicode(s: &[u8]) -> bool {
    let mut p: u64 = 0;
    while p < s.len() as u64 {
        let u: Unit = decode_utf8_unit(s, p);
        if u.code >= 128 && is_upper_unit(u.code) {
            return true;
        }
        p = p.wrapping_add(u.len);
    }
    false
}

/// Previous-byte boundary bonus class (indexed by byte, never sliced):
/// `10` = path (`/`, `\\`), `8` = delimiter (`\t`, ` `, `-`, `.`, `:`, `_`),
/// `1` = ASCII lowercase (awards `BONUS_CAMEL` = 9 when followed by uppercase), `0` = none.
pub(crate) const PREV_BON: [u8; 256] = [
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    BONUS_DELIM_U8,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    BONUS_DELIM_U8,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    BONUS_DELIM_U8,
    BONUS_DELIM_U8,
    BONUS_PATH_U8,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    BONUS_DELIM_U8,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    BONUS_PATH_U8,
    0,
    0,
    BONUS_DELIM_U8,
    0,
    1,
    1,
    1,
    1,
    1,
    1,
    1,
    1,
    1,
    1,
    1,
    1,
    1,
    1,
    1,
    1,
    1,
    1,
    1,
    1,
    1,
    1,
    1,
    1,
    1,
    1,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
];

/// Boundary bonus for `cur` when preceded by `prev` (for `j > 0`).
#[inline(always)]
pub fn boundary_after_u8(prev: u8, cur: u8) -> u8 {
    let cls: u8 = PREV_BON[prev as u64 as usize];
    if cls != 1 {
        cls
    } else if is_upper(cur) {
        BONUS_CAMEL_U8
    } else {
        0
    }
}

/// Boundary bonus for `cur` when preceded by `prev` (for `j > 0`).
#[inline(always)]
pub(crate) fn boundary_after(prev: u8, cur: u8) -> i64 {
    boundary_after_u8(prev, cur) as i64
}

/// Boundary bonus for decoded scalar `cur` preceded by `prev` (delimiters are ASCII `is_delim` only).
#[inline]
pub(crate) fn boundary_after_unit(prev: u32, cur: u32) -> i64 {
    if prev == b'/' as u32 || prev == b'\\' as u32 {
        BONUS_PATH
    } else if prev < 128 && is_delim(prev as u8) {
        BONUS_DELIM
    } else if is_lower_unit(prev) && is_upper_unit(cur) {
        BONUS_CAMEL
    } else {
        0
    }
}

/// Whether a match at `j` (`j < hay.len`) starts a word, which is what earns its boundary bonus.
/// Pure-ASCII boundaries stay on the 1-byte fast path; a preceding UTF-8 lead/continuation byte
/// decodes the previous scalar so camelCase like `éB` earns `BONUS_CAMEL`.
#[inline(always)]
pub(crate) fn boundary_bonus(hay: &[u8], j: u64) -> i64 {
    if j == 0 {
        BONUS_FIRST
    } else {
        let p: u8 = hay[j.wrapping_sub(1) as usize];
        let c: u8 = hay[j as usize];
        if (p | c) < 128 {
            boundary_after(p, c)
        } else {
            boundary_bonus_utf8(hay, j)
        }
    }
}

/// Boundary bonus at byte offset `at` when Unicode camelCase may precede it.
#[cold]
pub(crate) fn boundary_bonus_utf8(hay: &[u8], at: u64) -> i64 {
    if at == 0 {
        return BONUS_FIRST;
    }
    let pb: u8 = hay[at.wrapping_sub(1) as usize];
    let cb: u8 = hay[at as usize];
    if pb < 128 && cb < 128 {
        return boundary_after(pb, cb);
    }
    if pb == b'/' || pb == b'\\' {
        return BONUS_PATH;
    }
    if pb < 128 && is_delim(pb) {
        return BONUS_DELIM;
    }
    let mut start: u64 = at.wrapping_sub(1);
    let mut back: u64 = 0;
    while start > 0 && back < 3 && (hay[start as usize] & 0xC0) == 0x80 {
        start = start.wrapping_sub(1);
        back = back.wrapping_add(1);
    }
    let pu: Unit = decode_utf8_unit(hay, start);
    let prev_code: u32 = if start.wrapping_add(pu.len) == at {
        pu.code
    } else {
        RAW_BYTE_TAG | pb as u32
    };
    let cu: Unit = decode_utf8_unit(hay, at);
    boundary_after_unit(prev_code, cu.code)
}

/// Base match score for a single matched scalar whose needle encoding has `nw` bytes (`1..=4`).
#[inline]
pub(crate) fn unit_base_score(nw: u64, fold: bool, raw_eq: bool) -> i64 {
    let base: i64 = SCORE_MATCH
        .wrapping_mul(nw as i64)
        .wrapping_add(BONUS_CONSECUTIVE.wrapping_mul(nw.wrapping_sub(1) as i64));
    if fold && !raw_eq {
        base.wrapping_sub(PENALTY_CASE)
    } else {
        base
    }
}

/// Heuristic byte rarity rank for SIMD skipping and prefilter probing (lower = rarer).
/// Under [[CaseFold.Fold]], ASCII letters normalize to lowercase and add 5 for matching both cases;
/// non-letters are unaffected.
#[inline(always)]
pub fn byte_skip_rank(b: u8, fold: CaseFold) -> u8 {
    let folded_alpha: bool = matches!(fold, CaseFold::Fold) && is_lower(b | 32);
    let key: u8 = if folded_alpha { b | 32 } else { b };
    let base: u8 = if key >= 128 {
        2
    } else if !folded_alpha && key >= b'A' && key <= b'Z' {
        4
    } else {
        match key {
            b'q' | b'z' | b'x' | b'j' => 6,
            b'k' | b'v' | b'w' | b'y' => 12,
            b'f' | b'b' | b'g' | b'h' => 18,
            b'm' | b'p' | b'd' | b'u' => 24,
            b'c' | b'l' => 30,
            b'n' | b'r' | b's' | b't' | b'o' | b'i' | b'a' | b'e' => 40,
            b'/' | b'_' | b'.' | b'-' | b' ' => 60,
            _ => {
                if key >= b'0' && key <= b'9' {
                    36
                } else {
                    8
                }
            }
        }
    };
    if folded_alpha {
        base.wrapping_add(5)
    } else {
        base
    }
}

/// Last occurrence of `sep` in `text[floor..hit]`, returning the byte right after it (or `floor`).
#[inline]
pub fn line_start_back(text: &[u8], floor: u64, hit: u64, sep: u8) -> u64 {
    let mut cur: u64 = hit;
    while cur >= floor.wrapping_add(64) {
        let base: u64 = cur.wrapping_sub(64);
        let m: u64 = rt::bytes::mask64(text, base, sep);
        if m != 0 {
            return base.wrapping_add(64u64.wrapping_sub(m.leading_zeros() as u64));
        }
        cur = base;
    }
    if cur >= 64 {
        let base: u64 = cur.wrapping_sub(64);
        let m: u64 = rt::bytes::mask64(text, base, sep);
        if m != 0 {
            let p: u64 = base.wrapping_add(64u64.wrapping_sub(m.leading_zeros() as u64));
            if p > floor {
                return p;
            }
        }
        return floor;
    }
    while cur > floor && text[cur.wrapping_sub(1) as usize] != sep {
        cur = cur.wrapping_sub(1);
    }
    cur
}

/// One matched record from [[Matcher.scan_ascii_records]]; `len_cr = (match_len << 1) | has_cr`.
#[derive(Clone, Copy, Debug)]
pub struct ScanHit {
    pub start: u64,
    pub len_cr: u64,
    pub score: i64,
}

/// Resolves `mode` for `needle` into a concrete [[CaseFold]] choice.
#[inline(always)]
pub fn fold_of(mode: CaseMode, needle: &[u8]) -> CaseFold {
    match mode {
        CaseMode::Insensitive => CaseFold::Fold,
        CaseMode::Sensitive => CaseFold::Sensitive,
        CaseMode::Smart => {
            if has_upper(needle) {
                CaseFold::Sensitive
            } else {
                CaseFold::Fold
            }
        }
    }
}

#[cold]
pub(crate) fn find_exact_far(hay: &[u8], from: u64, to: u64, c: u8) -> u64 {
    rt::bytes::find_byte(hay, from, to, c)
}

#[cold]
pub(crate) fn find_ci_alpha_far(hay: &[u8], from: u64, to: u64, lc: u8) -> u64 {
    rt::bytes::find_byte2(hay, from, to, lc, lc ^ 32)
}

/// First occurrence of `want` in `hay[from..to]` (exact, or ASCII-folded when `ci_alpha` and `want`
/// is `'a'..'z'`), or `to`. Inline SIMD/SWAR for short ranges, `@cold` stdlib SIMD for `>= SIMD_CUT`.
#[inline(always)]
pub(crate) fn find_byte_fast(hay: &[u8], from: u64, to: u64, want: u8, ci_alpha: bool) -> u64 {
    let lim: u64 = if to <= hay.len() as u64 {
        to
    } else {
        hay.len() as u64
    };
    if from >= lim {
        return lim;
    }
    let rem: u64 = lim.wrapping_sub(from);
    if rem >= SIMD_CUT {
        return if ci_alpha {
            find_ci_alpha_far(hay, from, lim, want)
        } else {
            find_exact_far(hay, from, lim, want)
        };
    }
    if rem >= 32 {
        let mut i: u64 = from;
        let stop: u64 = lim.wrapping_sub(32);
        while i < stop {
            let v = U8x32::load(hay, i as usize);
            let m: u32 = (if ci_alpha {
                (v | U8x32::splat(32u8)).eq(U8x32::splat(want))
            } else {
                v.eq(U8x32::splat(want))
            })
            .bitmask();
            if m != 0 {
                return i.wrapping_add(m.trailing_zeros() as u32 as u64);
            }
            i = i.wrapping_add(32);
        }
        let v = U8x32::load(hay, stop as usize);
        let m: u32 = (if ci_alpha {
            (v | U8x32::splat(32u8)).eq(U8x32::splat(want))
        } else {
            v.eq(U8x32::splat(want))
        })
        .bitmask();
        return if m != 0 {
            stop.wrapping_add(m.trailing_zeros() as u32 as u64)
        } else {
            lim
        };
    }
    if rem >= 16 {
        let v0 = U8x16::load(hay, from as usize);
        let m0: u32 = (if ci_alpha {
            (v0 | U8x16::splat(32u8)).eq(U8x16::splat(want))
        } else {
            v0.eq(U8x16::splat(want))
        })
        .bitmask();
        if m0 != 0 {
            return from.wrapping_add(m0.trailing_zeros() as u32 as u64);
        }
        let v1 = U8x16::load(hay, lim.wrapping_sub(16) as usize);
        let m1: u32 = (if ci_alpha {
            (v1 | U8x16::splat(32u8)).eq(U8x16::splat(want))
        } else {
            v1.eq(U8x16::splat(want))
        })
        .bitmask();
        return if m1 != 0 {
            lim.wrapping_sub(16)
                .wrapping_add(m1.trailing_zeros() as u32 as u64)
        } else {
            lim
        };
    }
    if rem >= 8 {
        let pat: u64 = (want as u64).wrapping_mul(ONES);
        let cm: u64 = if ci_alpha { CASE_BITS } else { 0 };
        let x0: u64 = (load_u64_le(hay, from) | cm) ^ pat;
        let h0: u64 = x0.wrapping_sub(ONES) & !x0 & HIGHS;
        if h0 != 0 {
            return from.wrapping_add((h0.trailing_zeros() as u64 >> 3u64));
        }
        let x1: u64 = (load_u64_le(hay, lim.wrapping_sub(8)) | cm) ^ pat;
        let h1: u64 = x1.wrapping_sub(ONES) & !x1 & HIGHS;
        return if h1 != 0 {
            lim.wrapping_sub(8)
                .wrapping_add((h1.trailing_zeros() as u64 >> 3u64))
        } else {
            lim
        };
    }
    let mut i: u64 = from;
    while i < lim {
        if (if ci_alpha {
            (hay[i as usize] | 32) == want
        } else {
            hay[i as usize] == want
        }) {
            return i;
        }
        i = i.wrapping_add(1);
    }
    lim
}

/// Whether either loaded 32-byte SIMD vector contains a non-ASCII byte (`>= 128`).
#[inline(always)]
pub(crate) fn vecs_have_non_ascii_32(v0: U8x32, v1: U8x32) -> bool {
    (v0 | v1).ge(U8x32::splat(128u8)).any()
}

/// Whether either loaded 16-byte SIMD vector contains a non-ASCII byte (`>= 128`).
#[inline(always)]
pub(crate) fn vecs_have_non_ascii_16(v0: U8x16, v1: U8x16) -> bool {
    (v0 | v1).ge(U8x16::splat(128u8)).any()
}

/// Whether any byte in the `valid` low bits of `(v0, v1)` is non-ASCII (`>= 128`).
#[inline(always)]
pub(crate) fn vecs_window_has_non_ascii_64(v0: U8x32, v1: U8x32, valid: u64) -> bool {
    if !vecs_have_non_ascii_32(v0, v1) {
        return false;
    }
    ((v0.ge(U8x32::splat(128u8)).bitmask() as u64
        | ((v1.ge(U8x32::splat(128u8)).bitmask() as u64) << 32u64))
        & valid)
        != 0
}

/// Overlapping `u8x32` bitmask forward subsequence scan for `32 <= hay.len <= 64` (pure AVX2/NEON,
/// zero 512-bit vectors). Returns `0` on miss, `std.u64.MAX` when `check_hay_ascii` or
/// `check_needle_ascii` sees a non-ASCII byte, or `(first << 8) | hi` on hit (`hi >= 1`).
#[inline(always)]
pub(crate) fn scan_32_64(
    needle: &[u8],
    hay: &[u8],
    fold: bool,
    check_hay_ascii: bool,
    check_needle_ascii: bool,
) -> u64 {
    let shift: u64 = (hay.len() as u64).wrapping_sub(32);
    let v0 = U8x32::load(hay, 0);
    let v1 = U8x32::load(hay, shift as usize);
    let v0l = v0 | U8x32::splat(32u8);
    let v1l = v1 | U8x32::splat(32u8);
    let mut chk_hay: bool = fold && check_hay_ascii;
    let n: u64 = needle.len() as u64;
    let mut rem: u64 = u64::MAX;
    let mut first: u64 = 0;
    let mut hi: u64 = 0;
    for k in 0u64..n {
        let raw: u8 = needle[k as usize];
        if check_needle_ascii && raw >= 128 {
            return u64::MAX;
        }
        let lo: u8 = raw | 32;
        if chk_hay && is_ascii_sk_lower(lo) {
            if vecs_have_non_ascii_32(v0, v1) {
                return u64::MAX;
            }
            chk_hay = false;
        }
        let hits: u64 = rem & mask32_pre(v0, v1, v0l, v1l, shift, raw, lo, fold && is_lower(lo));
        if hits == 0 {
            return 0;
        }
        hi = (hits.trailing_zeros() as u64).wrapping_add(1);
        if k == 0 {
            first = hi.wrapping_sub(1);
        }
        if hi >= 64 {
            return if k.wrapping_add(1) < n {
                0
            } else {
                (first << 8u64) | hi
            };
        }
        rem = u64::MAX.wrapping_shl(hi as u32);
    }
    (first << 8u64) | hi
}

/// Overlapping `u8x16` bitmask forward subsequence scan for `16 <= hay.len < 32`.
#[inline(always)]
pub(crate) fn scan_16_31(
    needle: &[u8],
    hay: &[u8],
    fold: bool,
    check_hay_ascii: bool,
    check_needle_ascii: bool,
) -> u64 {
    let shift: u64 = (hay.len() as u64).wrapping_sub(16);
    let v0 = U8x16::load(hay, 0);
    let v1 = U8x16::load(hay, shift as usize);
    let v0l = v0 | U8x16::splat(32u8);
    let v1l = v1 | U8x16::splat(32u8);
    let mut chk_hay: bool = fold && check_hay_ascii;
    let n: u64 = needle.len() as u64;
    let mut rem: u64 = u64::MAX;
    let mut first: u64 = 0;
    let mut hi: u64 = 0;
    for k in 0u64..n {
        let raw: u8 = needle[k as usize];
        if check_needle_ascii && raw >= 128 {
            return u64::MAX;
        }
        let lo: u8 = raw | 32;
        if chk_hay && is_ascii_sk_lower(lo) {
            if vecs_have_non_ascii_16(v0, v1) {
                return u64::MAX;
            }
            chk_hay = false;
        }
        let hits: u64 = rem & mask16_pre(v0, v1, v0l, v1l, shift, raw, lo, fold && is_lower(lo));
        if hits == 0 {
            return 0;
        }
        hi = (hits.trailing_zeros() as u64).wrapping_add(1);
        if k == 0 {
            first = hi.wrapping_sub(1);
        }
        rem = u64::MAX.wrapping_shl(hi as u32);
    }
    (first << 8u64) | hi
}

/// Forward scan of `needle[1..n]` starting at `first + 1` (after `needle[0]` matched at `first`).
/// Returns `hi` (`>= 2`) on hit, or `0` on miss (avoids 24-byte `Option<PreSpan>` sret).
#[inline]
pub(crate) fn forward_rest_fold_hi(needle: &[u8], hay: &[u8], first: u64) -> u64 {
    let n: u64 = needle.len() as u64;
    let h: u64 = hay.len() as u64;
    let base_lim: u64 = h.wrapping_sub(n).wrapping_add(1);
    let mut at: u64 = first.wrapping_add(1);
    let mut k: u64 = 1;
    while k < n {
        let lim: u64 = base_lim.wrapping_add(k);
        let raw: u8 = needle[k as usize];
        let lo: u8 = raw | 32;
        let p: u64 = if is_lower(lo) {
            if lim.wrapping_sub(at) >= 16 {
                find_byte_fast(hay, at, lim, lo, true)
            } else {
                let mut j: u64 = at;
                while j < lim && j < h && (hay[j as usize] | 32) != lo {
                    j = j.wrapping_add(1);
                }
                j
            }
        } else if lim.wrapping_sub(at) >= 16 {
            find_byte_fast(hay, at, lim, raw, false)
        } else {
            let mut j: u64 = at;
            while j < lim && j < h && hay[j as usize] != raw {
                j = j.wrapping_add(1);
            }
            j
        };
        if p >= lim {
            return 0;
        }
        at = p.wrapping_add(1);
        k = k.wrapping_add(1);
    }
    at
}

#[inline]
pub(crate) fn forward_rest_exact_hi(needle: &[u8], hay: &[u8], first: u64) -> u64 {
    let n: u64 = needle.len() as u64;
    let h: u64 = hay.len() as u64;
    let base_lim: u64 = h.wrapping_sub(n).wrapping_add(1);
    let mut at: u64 = first.wrapping_add(1);
    let mut k: u64 = 1;
    while k < n {
        let lim: u64 = base_lim.wrapping_add(k);
        let w: u8 = needle[k as usize];
        let p: u64 = if lim.wrapping_sub(at) >= 16 {
            find_byte_fast(hay, at, lim, w, false)
        } else {
            let mut j: u64 = at;
            while j < lim && j < h && hay[j as usize] != w {
                j = j.wrapping_add(1);
            }
            j
        };
        if p >= lim {
            return 0;
        }
        at = p.wrapping_add(1);
        k = k.wrapping_add(1);
    }
    at
}

pub(crate) fn forward_scan_slow(needle: &[u8], hay: &[u8], fold: bool) -> Option<PreSpan> {
    let n: u64 = needle.len() as u64;
    let h: u64 = hay.len() as u64;
    let lim0: u64 = h.wrapping_sub(n).wrapping_add(1);
    if fold {
        let raw0: u8 = needle[0];
        let lo0: u8 = raw0 | 32;
        let p0: u64 = find_byte_fast(
            hay,
            0,
            lim0,
            if is_lower(lo0) { lo0 } else { raw0 },
            is_lower(lo0),
        );
        if p0 >= lim0 {
            return None;
        }
        if n == 1 {
            return Some(PreSpan {
                first: p0,
                hi: p0.wrapping_add(1),
            });
        }
        let hi: u64 = forward_rest_fold_hi(needle, hay, p0);
        if hi == 0 {
            None
        } else {
            Some(PreSpan { first: p0, hi })
        }
    } else {
        let p0: u64 = find_byte_fast(hay, 0, lim0, needle[0], false);
        if p0 >= lim0 {
            return None;
        }
        if n == 1 {
            return Some(PreSpan {
                first: p0,
                hi: p0.wrapping_add(1),
            });
        }
        let hi: u64 = forward_rest_exact_hi(needle, hay, p0);
        if hi == 0 {
            None
        } else {
            Some(PreSpan { first: p0, hi })
        }
    }
}

/// Forward ASCII byte subsequence scan with known `fold`.
#[inline(always)]
pub(crate) fn forward_scan(needle: &[u8], hay: &[u8], fold: bool) -> Option<PreSpan> {
    let n: u64 = needle.len() as u64;
    let h: u64 = hay.len() as u64;
    if n > h {
        return None;
    }
    if h >= 32 && h <= 64 {
        let packed: u64 = if fold {
            scan_32_64(needle, hay, true, false, false)
        } else {
            scan_32_64(needle, hay, false, false, false)
        };
        if packed == 0 {
            return None;
        }
        return Some(PreSpan {
            first: packed >> 8u64,
            hi: packed & 0xFF,
        });
    }
    if h >= 16 && h < 32 {
        let packed: u64 = if fold {
            scan_16_31(needle, hay, true, false, false)
        } else {
            scan_16_31(needle, hay, false, false, false)
        };
        if packed == 0 {
            return None;
        }
        return Some(PreSpan {
            first: packed >> 8u64,
            hi: packed & 0xFF,
        });
    }
    forward_scan_slow(needle, hay, fold)
}

/// Zero-allocation streaming UTF-8 scalar subsequence check (returns earliest match byte offset).
#[cold]
pub(crate) fn forward_scan_unicode(needle: &[u8], hay: &[u8], fold: bool) -> Option<u64> {
    forward_scan_unicode_from(needle, hay, fold, 0)
}

#[inline]
pub(crate) fn advance_unicode_needle(
    needle: &[u8],
    fold: bool,
    np: &mut u64,
    nu: &mut Unit,
    want: &mut u32,
) -> bool {
    *np += nu.len;
    if *np >= needle.len() as u64 {
        return true;
    }
    *nu = decode_utf8_unit(needle, *np);
    *want = if fold { fold_unit(nu.code) } else { nu.code };
    false
}

pub(crate) fn forward_scan_unicode_from(
    needle: &[u8],
    hay: &[u8],
    fold: bool,
    start: u64,
) -> Option<u64> {
    if needle.is_empty() {
        return Some(start);
    }
    let h: u64 = hay.len() as u64;
    if start >= h {
        return None;
    }
    let mut np: u64 = 0;
    let mut nu: Unit = decode_utf8_unit(needle, 0);
    let mut want: u32 = if fold { fold_unit(nu.code) } else { nu.code };
    let mut first_at: u64 = start;
    let mut matched_first: bool = false;
    let mut hp: u64 = start;
    while hp < h {
        if want < 128 {
            let wb: u8 = want as u8;
            if !fold || (wb != b's' && wb != b'k') {
                let p: u64 = find_byte_fast(hay, hp, h, wb, fold && is_lower(wb));
                if p >= h {
                    return None;
                }
                if !matched_first {
                    first_at = p;
                    matched_first = true;
                }
                if advance_unicode_needle(needle, fold, &mut np, &mut nu, &mut want) {
                    return Some(first_at);
                }
                hp = p + 1;
                continue;
            }
            // Under Unicode case folding, U+017F ('ſ') folds to 's' and U+212A ('K') folds to 'k'.
            while hp < h {
                let b0: u8 = hay[hp as usize];
                let mut step: u64 = 1;
                let hit: bool = if b0 < 128 {
                    (b0 | 32) == wb
                } else {
                    let hu: Unit = decode_utf8_non_ascii(hay, hp, b0);
                    step = hu.len;
                    fold_unit(hu.code) == want
                };
                if hit {
                    if !matched_first {
                        first_at = hp;
                        matched_first = true;
                    }
                    if advance_unicode_needle(needle, true, &mut np, &mut nu, &mut want) {
                        return Some(first_at);
                    }
                    hp += step;
                    break;
                }
                hp += step;
            }
        } else {
            let p: u64 = rt::bytes::find_non_ascii(hay, hp, h);
            if p >= h {
                return None;
            }
            hp = p;
            let hu: Unit = decode_utf8_non_ascii(hay, hp, hay[hp as usize]);
            let hc: u32 = if fold { fold_unit(hu.code) } else { hu.code };
            if hc == want {
                if !matched_first {
                    first_at = hp;
                    matched_first = true;
                }
                if advance_unicode_needle(needle, fold, &mut np, &mut nu, &mut want) {
                    return Some(first_at);
                }
            }
            hp += hu.len;
        }
    }
    None
}

#[inline(always)]
pub(crate) fn is_subseq_ascii_needle(
    needle: &[u8],
    hay: &[u8],
    fold: bool,
    check_hay_ascii: bool,
) -> bool {
    let n: u64 = needle.len() as u64;
    let h: u64 = hay.len() as u64;
    if n > h {
        return false;
    }
    if fold {
        if h >= 32 && h <= 64 {
            let packed: u64 = scan_32_64(needle, hay, true, check_hay_ascii, false);
            if packed == u64::MAX {
                return matches!(forward_scan_unicode(needle, hay, true), Some(..));
            }
            return packed != 0;
        }
        if h >= 16 && h < 32 {
            let packed: u64 = scan_16_31(needle, hay, true, check_hay_ascii, false);
            if packed == u64::MAX {
                return matches!(forward_scan_unicode(needle, hay, true), Some(..));
            }
            return packed != 0;
        }
        if check_hay_ascii && !rt::bytes::is_ascii(hay) && hay_has_sk_slow(hay, n) {
            return matches!(forward_scan_unicode(needle, hay, true), Some(..));
        }
        matches!(forward_scan_slow(needle, hay, true), Some(..))
    } else {
        matches!(forward_scan(needle, hay, false), Some(..))
    }
}

/// Whether `needle` is a subsequence of `hay` (Unicode-aware when non-ASCII is involved) without
/// computing a score or running DP.
#[inline]
pub fn is_subseq(needle: &[u8], hay: &[u8], fold: CaseFold) -> bool {
    let folding: bool = matches!(fold, CaseFold::Fold);
    let n: u64 = needle.len() as u64;
    if n == 0 {
        return true;
    }
    let h: u64 = hay.len() as u64;
    if n <= h && h >= 16 && h <= 64 {
        let packed: u64 = if folding {
            if h >= 32 {
                scan_32_64(needle, hay, true, true, true)
            } else {
                scan_16_31(needle, hay, true, true, true)
            }
        } else if h >= 32 {
            scan_32_64(needle, hay, false, false, true)
        } else {
            scan_16_31(needle, hay, false, false, true)
        };
        if packed != u64::MAX {
            return packed != 0;
        }
    }
    if needs_unicode(needle, hay, folding) {
        matches!(forward_scan_unicode(needle, hay, folding), Some(..))
    } else {
        matches!(forward_scan(needle, hay, folding), Some(..))
    }
}

/// Backward scan after `forward_scan` returned `(first, hi)`.
#[inline]
pub(crate) fn backward_span(needle: &[u8], hay: &[u8], fold: bool, first: u64, hi: u64) -> Span {
    let n: u64 = needle.len() as u64;
    let h: u64 = hay.len() as u64;
    if h >= 32 && h <= 64 {
        let shift: u64 = h.wrapping_sub(32);
        let v0 = U8x32::load(hay, 0);
        let v1 = U8x32::load(hay, shift as usize);
        let mut rem: u64 = u64::MAX;
        let mut last: u64 = 0;
        let mut lo: u64 = first;
        let mut left: u64 = n;
        let v0l = v0 | U8x32::splat(32u8);
        let v1l = v1 | U8x32::splat(32u8);
        while left > 0 {
            left = left.wrapping_sub(1);
            let raw: u8 = needle[left as usize];
            let l: u8 = raw | 32;
            let pos: u64 = 63u64.wrapping_sub(
                (rem & mask32_pre(v0, v1, v0l, v1l, shift, raw, l, fold && is_lower(l)))
                    .leading_zeros() as u64,
            );
            if left.wrapping_add(1) == n {
                last = pos;
            }
            lo = pos;
            if pos == 0 {
                break;
            }
            rem = 1u64.wrapping_shl(pos as u32).wrapping_sub(1);
        }
        return Span {
            first,
            lo,
            hi,
            last,
        };
    }
    if h >= 16 && h < 32 {
        let shift: u64 = h.wrapping_sub(16);
        let v0 = U8x16::load(hay, 0);
        let v1 = U8x16::load(hay, shift as usize);
        let mut rem: u64 = u64::MAX;
        let mut last: u64 = 0;
        let mut lo: u64 = first;
        let mut left: u64 = n;
        let v0l = v0 | U8x16::splat(32u8);
        let v1l = v1 | U8x16::splat(32u8);
        while left > 0 {
            left = left.wrapping_sub(1);
            let raw: u8 = needle[left as usize];
            let l: u8 = raw | 32;
            let pos: u64 = 63u64.wrapping_sub(
                (rem & mask16_pre(v0, v1, v0l, v1l, shift, raw, l, fold && is_lower(l)))
                    .leading_zeros() as u64,
            );
            if left.wrapping_add(1) == n {
                last = pos;
            }
            lo = pos;
            if pos == 0 {
                break;
            }
            rem = 1u64.wrapping_shl(pos as u32).wrapping_sub(1);
        }
        return Span {
            first,
            lo,
            hi,
            last,
        };
    }
    let mut left: u64 = n;
    let mut back: u64 = h;
    let mut last: u64 = 0;
    while back >= first.wrapping_add(32) {
        let base: u64 = back.wrapping_sub(32);
        let v = U8x32::load(hay, base as usize);
        let vl = v | U8x32::splat(32u8);
        let mut rem: u32 = 0xFFFF_FFFF;
        while left > 0 && rem != 0 {
            let raw: u8 = needle[left.wrapping_sub(1) as usize];
            let l: u8 = raw | 32;
            let mk: u32 = (if fold && is_lower(l) {
                vl.eq(U8x32::splat(l)).bitmask()
            } else {
                v.eq(U8x32::splat(raw)).bitmask()
            }) & rem;
            if mk == 0 {
                break;
            }
            let pos: u64 = 31u64.wrapping_sub(mk.leading_zeros() as u32 as u64);
            back = base.wrapping_add(pos);
            if left == n {
                last = back;
            }
            left = left.wrapping_sub(1);
            if left == 0 {
                return Span {
                    first,
                    lo: back,
                    hi,
                    last,
                };
            }
            rem = if pos == 0 {
                0
            } else {
                1u32.wrapping_shl(pos as u32).wrapping_sub(1)
            };
        }
        back = base;
    }
    let mut raw: u8 = needle[left.wrapping_sub(1) as usize];
    let mut l: u8 = raw | 32;
    let mut alpha: bool = fold && is_lower(l);
    let mut want: u8 = if alpha { l } else { raw };
    while back > first {
        back = back.wrapping_sub(1);
        let b: u8 = hay[back as usize];
        if (if alpha { (b | 32) == want } else { b == want }) {
            if left == n {
                last = back;
            }
            left = left.wrapping_sub(1);
            if left == 0 {
                break;
            }
            raw = needle[left.wrapping_sub(1) as usize];
            l = raw | 32;
            alpha = fold && is_lower(l);
            want = if alpha { l } else { raw };
        }
    }
    Span {
        first,
        lo: back,
        hi,
        last,
    }
}

/// A warm scorer: its score rows, boundary table, backtrack matrix, and Unicode decode scratch
/// buffers are kept between calls, so scoring a hundred thousand lines allocates only the `Match`
/// a caller asks for.
#[derive(Clone, Debug)]
pub struct Matcher {
    pub mode: CaseMode,
    pub(crate) row_a: Vec<i32>,
    pub(crate) row_b: Vec<i32>,
    pub(crate) d16_a: Vec<i16>,
    pub(crate) d16_b: Vec<i16>,
    pub(crate) bonus: Vec<u8>,
    pub(crate) parents: Vec<u16>,
    pub(crate) found: Vec<u64>,
    pub(crate) u_nr: Vec<u32>,
    pub(crate) u_nf: Vec<u32>,
    pub(crate) u_nw: Vec<u8>,
    pub(crate) u_hr: Vec<u32>,
    pub(crate) u_hf: Vec<u32>,
    pub(crate) u_hoff: Vec<u64>,
    pub(crate) u_hend: Vec<u64>,
    pub(crate) q_lps: Vec<u64>,
    pub(crate) q_nf: Vec<u32>,
    pub(crate) q_starts: Vec<u64>,
    pub(crate) nc_tag: u8,
    pub(crate) nc_flags: u8,
    pub(crate) nc_probe: u8,
    pub(crate) nc_probe2: u8,
    pub(crate) nc_probe_b: u8,
    pub(crate) nc_probe_a: bool,
    pub(crate) nc_alpha: u32,
    pub(crate) nc_w0: u64,
    pub(crate) nc_w1: u64,
    pub(crate) nc_w2: u64,
    pub(crate) nc_w3: u64,
    pub(crate) nc_raw: [u8; 32],
    pub(crate) nc_lo: [u8; 32],
    pub(crate) nc_masks: [u64; 32],
    pub(crate) nc_masks_hi: [u64; 32],
}

impl Matcher {
    pub fn new(mode: CaseMode) -> Matcher {
        Matcher {
            mode,
            row_a: Vec::new(),
            row_b: Vec::new(),
            d16_a: Vec::new(),
            d16_b: Vec::new(),
            bonus: Vec::new(),
            parents: Vec::new(),
            found: Vec::new(),
            u_nr: Vec::new(),
            u_nf: Vec::new(),
            u_nw: Vec::new(),
            u_hr: Vec::new(),
            u_hf: Vec::new(),
            u_hoff: Vec::new(),
            u_hend: Vec::new(),
            q_lps: Vec::new(),
            q_nf: Vec::new(),
            q_starts: Vec::new(),
            nc_tag: 0,
            nc_flags: 0,
            nc_probe: 0,
            nc_probe2: 0,
            nc_probe_b: 0,
            nc_probe_a: false,
            nc_alpha: 0,
            nc_w0: 0,
            nc_w1: 0,
            nc_w2: 0,
            nc_w3: 0,
            nc_raw: [0u8; 32],
            nc_lo: [0u8; 32],
            nc_masks: [0u64; 32],
            nc_masks_hi: [0u64; 32],
        }
    }
}

impl Matcher {
    #[cold]
    pub(crate) fn grow_score(&mut self, w: u64) {
        let cur: u64 = self.row_a.len() as u64;
        let cap: u64 = if cur == 0 {
            if w < 64 { 64 } else { w }
        } else if cur * 2 >= w {
            cur * 2
        } else {
            w
        };
        let capped: u64 = if cap > MAX_DP_HAYSTACK {
            MAX_DP_HAYSTACK
        } else {
            cap
        };
        self.row_a = vec![0; capped as usize];
        self.row_b = vec![0; capped as usize];
        self.bonus = vec![0; capped as usize];
    }
}

impl Matcher {
    /// Grows the scratch to hold a `w`-unit window (score-only path skips `parents`).
    #[inline(always)]
    pub(crate) fn ensure_score(&mut self, w: u64) {
        if (self.row_a.len() as u64) < w {
            self.grow_score(w);
        }
    }
}

impl Matcher {
    #[cold]
    pub(crate) fn grow_d16(&mut self, w: u64) {
        let cur: u64 = self.d16_a.len() as u64;
        let cap: u64 = if cur == 0 {
            if w < 128 { 128 } else { w }
        } else if cur * 2 >= w {
            cur * 2
        } else {
            w
        };
        let capped: u64 = if cap > MAX_DP_HAYSTACK {
            MAX_DP_HAYSTACK
        } else {
            cap
        };
        self.d16_a = vec![0; capped as usize];
        self.d16_b = vec![0; capped as usize];
    }
}

impl Matcher {
    #[inline(always)]
    pub(crate) fn ensure_d16(&mut self, w: u64) {
        if (self.d16_a.len() as u64) < w {
            self.grow_d16(w);
        }
    }
}

impl Matcher {
    #[cold]
    pub(crate) fn grow_parents(&mut self, need: u64) {
        let cur: u64 = self.parents.len() as u64;
        let cap: u64 = if cur <= u64::MAX / 2 && cur * 2 >= need {
            cur * 2
        } else {
            need
        };
        let limit: u64 = MAX_DP_HAYSTACK * MAX_DP_NEEDLE;
        let capped: u64 = if cap > limit && need <= limit {
            limit
        } else {
            cap
        };
        self.parents = vec![0; capped as usize];
    }
}

impl Matcher {
    #[inline(always)]
    pub(crate) fn ensure_parents(&mut self, w: u64, n: u64) {
        self.ensure_score(w);
        let need: u64 = n * w;
        if (self.parents.len() as u64) < need {
            self.grow_parents(need);
        }
    }
}

/// Single-byte ASCII needle fast path: no scratch arrays and no backward scan.
/// Stops as soon as `best_s >= SCORE_MATCH + BONUS_PATH` (26), since every later position
/// `p >= 1` has `boundary_bonus <= BONUS_PATH` (10) and ties keep the earlier offset.
pub(crate) fn score_single(hay: &[u8], target: u8, fold: bool, first: u64) -> SingleHit {
    let h: u64 = hay.len() as u64;
    let mut best_s: i64 = SCORE_MATCH
        .wrapping_add(boundary_bonus(hay, first))
        .wrapping_sub(
            (if fold && hay[first as usize] != target {
                PENALTY_CASE
            } else {
                0
            }),
        );
    let mut best_p: u64 = first;
    if best_s >= SCORE_MATCH.wrapping_add(BONUS_PATH) {
        return SingleHit {
            score: best_s,
            pos: best_p,
        };
    }
    let lc: u8 = target | 32;
    let alpha: bool = fold && is_lower(lc);
    let mut j: u64 = first.wrapping_add(1);
    if h >= 32 {
        while j < h {
            let base: u64 = if j.wrapping_add(32) <= h {
                j
            } else {
                h.wrapping_sub(32)
            };
            let v = U8x32::load(hay, base as usize);
            let mut mk: u32 = (if alpha {
                (v | U8x32::splat(32u8)).eq(U8x32::splat(lc)).bitmask()
            } else {
                v.eq(U8x32::splat(target)).bitmask()
            }) & 0xFFFF_FFFFu32.wrapping_shl(j.wrapping_sub(base) as u32);
            while mk != 0 {
                let p: u64 = base.wrapping_add(mk.trailing_zeros() as u32 as u64);
                mk &= mk.wrapping_sub(1);
                let s: i64 = SCORE_MATCH
                    .wrapping_add(bon_inner_i32(hay, hay, 0, p) as i64)
                    .wrapping_sub(
                        (if alpha && hay[p as usize] != target {
                            PENALTY_CASE
                        } else {
                            0
                        }),
                    );
                if s > best_s {
                    best_s = s;
                    best_p = p;
                    if best_s >= SCORE_MATCH.wrapping_add(BONUS_PATH) {
                        return SingleHit {
                            score: best_s,
                            pos: best_p,
                        };
                    }
                }
            }
            j = base.wrapping_add(32);
        }
        return SingleHit {
            score: best_s,
            pos: best_p,
        };
    }
    while j < h {
        let p: u64 = find_byte_fast(hay, j, h, if alpha { lc } else { target }, alpha);
        if p >= h {
            break;
        }
        let s: i64 = SCORE_MATCH
            .wrapping_add(bon_inner_i32(hay, hay, 0, p) as i64)
            .wrapping_sub(
                (if alpha && hay[p as usize] != target {
                    PENALTY_CASE
                } else {
                    0
                }),
            );
        if s > best_s {
            best_s = s;
            best_p = p;
            if best_s >= SCORE_MATCH.wrapping_add(BONUS_PATH) {
                break;
            }
        }
        j = p.wrapping_add(1);
    }
    SingleHit {
        score: best_s,
        pos: best_p,
    }
}

#[inline(always)]
pub(crate) fn pack_pair_spec(r0: u8, r1: u8, a0: bool, a1: bool) -> u32 {
    r0 as u32
        | ((r1 as u32) << 8u32)
        | (if a0 { 0x10000 } else { 0 })
        | (if a1 { 0x20000 } else { 0 })
}

/// Single-byte ASCII needle scorer reusing a precomputed non-zero 64-bit match bitmask (`hay.len <= 64`).
/// Keeps all arguments in registers (5-arg SysV ABI) and exits once `best_s >= SINGLE_INNER_CEIL_DP`.
pub(crate) fn score_single_mask(hay: &[u8], target: u8, alpha: bool, mask: u64) -> i64 {
    let first: u64 = mask.trailing_zeros() as u64;
    let h: u64 = hay.len() as u64;
    if first >= h {
        return UNREACHABLE;
    }
    let mut best_s: i32 = SCORE_MATCH_DP
        .wrapping_add(boundary_bonus(hay, first) as i32)
        .wrapping_sub(
            (if alpha && hay[first as usize] != target {
                PENALTY_CASE_DP
            } else {
                0
            }),
        );
    if best_s >= SINGLE_INNER_CEIL_DP {
        return best_s as i64;
    }
    let mut rem: u64 = mask & mask.wrapping_sub(1);
    while rem != 0 {
        let p: u64 = rem.trailing_zeros() as u64;
        rem &= rem.wrapping_sub(1);
        if p >= h {
            break;
        }
        let cur_b: u8 = hay[p as usize];
        let s: i32 = SCORE_MATCH_DP
            .wrapping_add(bon_inner_i32(hay, hay, 0, p))
            .wrapping_sub(
                (if alpha && cur_b != target {
                    PENALTY_CASE_DP
                } else {
                    0
                }),
            );
        if s > best_s {
            best_s = s;
            if best_s >= SINGLE_INNER_CEIL_DP {
                break;
            }
        }
    }
    best_s as i64
}

/// Scores the first byte of a two-byte ASCII needle placed at `pos` inside `hay`.
#[inline(always)]
pub(crate) fn pair_s0(hay: &[u8], pos: u64, r0: u8, a0: bool) -> i32 {
    let b: u8 = hay[pos as usize];
    let bon: i32 = if pos == 0 {
        BONUS_FIRST_DP
    } else {
        let pb: u8 = hay[pos.wrapping_sub(1) as usize];
        if (pb | b) < 128 {
            boundary_after_u8(pb, b) as i32
        } else {
            boundary_bonus_utf8(hay, pos) as i32
        }
    };
    SCORE_MATCH_DP
        .wrapping_add(bon)
        .wrapping_sub((if a0 && b != r0 { PENALTY_CASE_DP } else { 0 }))
}

/// Two-byte ASCII needle scorer reusing precomputed 64-bit match bitmasks (`hay.len <= 64`).
/// Iterates set bits of `m1` directly while advancing `m0`, avoiding `m0 | m1` branch mispredicts,
/// keeping all 5 arguments in registers, and using `i32` arithmetic throughout (zero `movabs`).
pub(crate) fn score_pair_masks_packed(hay: &[u8], spec: u32, m0: u64, m1: u64) -> i64 {
    let h: u64 = hay.len() as u64;
    let r0: u8 = (spec & 0xFF) as u8;
    let r1: u8 = ((spec >> 8u32) & 0xFF) as u8;
    let a0: bool = (spec & 0x10000) != 0;
    let a1: bool = (spec & 0x20000) != 0;
    let first: u64 = m0.trailing_zeros() as u64;
    if first >= h || first >= 63 {
        return UNREACHABLE;
    }
    if first == 0 && (m1 & 2) != 0 && h >= 2 && (!a0 || hay[0] == r0) && (!a1 || hay[1] == r1) {
        return PAIR_FIRST_CEIL_DP as i64;
    }
    let ceiling: i32 = if first > 0 {
        PAIR_INNER_CEIL_DP
    } else {
        PAIR_FIRST_CEIL_DP
    };
    let mut r_m1: u64 = m1 & u64::MAX.wrapping_shl(first.wrapping_add(1) as u32);
    let mut r_m0: u64 = m0;
    let mut best_gap: i32 = UNREACHABLE_DP;
    let mut best: i32 = UNREACHABLE_DP;
    let mut cached_p0: u64 = 64;
    let mut cached_s0: i32 = UNREACHABLE_DP;
    while r_m1 != 0 {
        let j: u64 = r_m1.trailing_zeros() as u64;
        r_m1 &= r_m1.wrapping_sub(1);
        if j >= h {
            break;
        }
        if cached_p0.wrapping_add(1) < j {
            let sh: i32 =
                cached_s0.wrapping_add((cached_p0 as i32).wrapping_mul(PENALTY_GAP_EXT_DP));
            if sh > best_gap {
                best_gap = sh;
            }
            cached_p0 = 64;
        }
        let jm1: u64 = j.wrapping_sub(1);
        while r_m0 != 0 {
            let i: u64 = r_m0.trailing_zeros() as u64;
            if i >= jm1 {
                break;
            }
            r_m0 &= r_m0.wrapping_sub(1);
            let sh: i32 =
                pair_s0(hay, i, r0, a0).wrapping_add((i as i32).wrapping_mul(PENALTY_GAP_EXT_DP));
            if sh > best_gap {
                best_gap = sh;
            }
        }
        let mut cand: i32 = UNREACHABLE_DP;
        if r_m0 != 0 && r_m0.trailing_zeros() as u64 == jm1 {
            r_m0 &= r_m0.wrapping_sub(1);
            cached_s0 = pair_s0(hay, jm1, r0, a0);
            cached_p0 = jm1;
            cand = cached_s0.wrapping_add(BONUS_CONSECUTIVE_DP);
        }
        let b: u8 = hay[j as usize];
        if best_gap > REACH_CUT_DP {
            let g: i32 = best_gap
                .wrapping_sub((j as i32).wrapping_mul(PENALTY_GAP_EXT_DP))
                .wrapping_add(STEP_GAP_DP.wrapping_sub(SCORE_MATCH_DP))
                .wrapping_add(bon_inner_i32(hay, hay, 0, j));
            if g > cand {
                cand = g;
            }
        }
        let tot: i32 = cand
            .wrapping_add(SCORE_MATCH_DP)
            .wrapping_sub((if a1 && b != r1 { PENALTY_CASE_DP } else { 0 }));
        if tot > best {
            best = tot;
            if best >= ceiling {
                return best as i64;
            }
        }
    }
    if best == UNREACHABLE_DP {
        UNREACHABLE
    } else {
        best as i64
    }
}

/// Two-byte ASCII needle score-only fast path: SIMD bitmask enumeration of candidate byte
/// positions for `16 <= hay.len <= 64` (zero scratch writes, no backward scan).
pub(crate) fn score_pair(hay: &[u8], r0: u8, r1: u8, fold: bool, first: u64) -> i64 {
    let h: u64 = hay.len() as u64;
    let keep0: u64 = if first < 64 {
        u64::MAX.wrapping_shl(first as u32)
    } else {
        0
    };
    if h >= 32 && h <= 64 {
        let shift: u64 = h.wrapping_sub(32);
        let v0 = U8x32::load(hay, 0);
        let v1 = U8x32::load(hay, shift as usize);
        let (m0, a0) = mask32_byte(v0, v1, shift, r0, fold);
        let (m1, a1) = mask32_byte(v0, v1, shift, r1, fold);
        return score_pair_masks_packed(hay, pack_pair_spec(r0, r1, a0, a1), m0 & keep0, m1);
    }
    if h >= 16 && h < 32 {
        let shift: u64 = h.wrapping_sub(16);
        let v0 = U8x16::load(hay, 0);
        let v1 = U8x16::load(hay, shift as usize);
        let (m0, a0) = mask16_byte(v0, v1, shift, r0, fold);
        let (m1, a1) = mask16_byte(v0, v1, shift, r1, fold);
        return score_pair_masks_packed(hay, pack_pair_spec(r0, r1, a0, a1), m0 & keep0, m1);
    }
    let l0: u8 = r0 | 32;
    let l1: u8 = r1 | 32;
    let a0: bool = fold && is_lower(l0);
    let a1: bool = fold && is_lower(l1);
    let w0: u8 = if a0 { l0 } else { r0 };
    let w1: u8 = if a1 { l1 } else { r1 };
    if h > 64 && first.wrapping_add(1) < h {
        if first == 0 && (!a0 || hay[0] == r0) && hay[1] == r1 {
            return PAIR_FIRST_CEIL_DP as i64;
        }
        let ceiling: i32 = if first > 0 {
            PAIR_INNER_CEIL_DP
        } else {
            PAIR_FIRST_CEIL_DP
        };
        let mut best_gap: i32 = UNREACHABLE_DP;
        let mut best: i32 = UNREACHABLE_DP;
        let mut cached_p0: u64 = h.wrapping_add(2);
        let mut cached_s0: i32 = UNREACHABLE_DP;
        let mut off: u64 = first & !63;
        let mut keep: u64 = u64::MAX << (first & 63);
        while off < h {
            let base: u64 = if off.wrapping_add(64) <= h {
                off
            } else {
                h.wrapping_sub(64)
            };
            let skip: u64 = off.wrapping_sub(base);
            let step: u64 = base.wrapping_add(64).wrapping_sub(off);
            let w0_: &[_; 64] = rt::window(hay, base);
            let v0 = U8x32::load(w0_, 0);
            let v1 = U8x32::load(w0_, 32);
            let v0l = v0 | U8x32::splat(32u8);
            let v1l = v1 | U8x32::splat(32u8);
            let mut r_m0: u64 =
                mask32_pre(v0, v1, v0l, v1l, 32, w0, w0, a0).wrapping_shr(skip as u32) & keep;
            let m1: u64 =
                mask32_pre(v0, v1, v0l, v1l, 32, w1, w1, a1).wrapping_shr(skip as u32) & keep;
            keep = u64::MAX;
            let mut r_m1: u64 = if off <= first {
                let f1: u64 = first.wrapping_sub(off).wrapping_add(1);
                if f1 >= 64 {
                    0
                } else {
                    m1 & u64::MAX.wrapping_shl(f1 as u32)
                }
            } else {
                m1
            };
            while r_m1 != 0 {
                let j: u64 = off.wrapping_add(r_m1.trailing_zeros() as u64);
                r_m1 &= r_m1.wrapping_sub(1);
                if cached_p0.wrapping_add(1) < j {
                    let sh: i32 =
                        cached_s0.wrapping_add((cached_p0 as i32).wrapping_mul(PENALTY_GAP_EXT_DP));
                    if sh > best_gap {
                        best_gap = sh;
                    }
                    cached_p0 = h.wrapping_add(2);
                }
                let jm1: u64 = j.wrapping_sub(1);
                while r_m0 != 0 {
                    let ii: u64 = off.wrapping_add(r_m0.trailing_zeros() as u64);
                    if ii >= jm1 {
                        break;
                    }
                    r_m0 &= r_m0.wrapping_sub(1);
                    let sh: i32 = pair_s0(hay, ii, r0, a0)
                        .wrapping_add((ii as i32).wrapping_mul(PENALTY_GAP_EXT_DP));
                    if sh > best_gap {
                        best_gap = sh;
                    }
                }
                let mut cand: i32 = if cached_p0 == jm1 {
                    cached_s0.wrapping_add(BONUS_CONSECUTIVE_DP)
                } else if r_m0 != 0 && off.wrapping_add(r_m0.trailing_zeros() as u64) == jm1 {
                    r_m0 &= r_m0.wrapping_sub(1);
                    cached_s0 = pair_s0(hay, jm1, r0, a0);
                    cached_p0 = jm1;
                    cached_s0.wrapping_add(BONUS_CONSECUTIVE_DP)
                } else {
                    UNREACHABLE_DP
                };
                if best_gap > REACH_CUT_DP {
                    let g: i32 = best_gap
                        .wrapping_sub((j as i32).wrapping_mul(PENALTY_GAP_EXT_DP))
                        .wrapping_add(STEP_GAP_DP.wrapping_sub(SCORE_MATCH_DP))
                        .wrapping_add(bon_inner_i32(hay, hay, 0, j));
                    if g > cand {
                        cand = g;
                    }
                }
                let tot: i32 = cand.wrapping_add(SCORE_MATCH_DP).wrapping_sub(
                    (if a1 && hay[j as usize] != r1 {
                        PENALTY_CASE_DP
                    } else {
                        0
                    }),
                );
                if tot > best {
                    best = tot;
                    if best >= ceiling {
                        return best as i64;
                    }
                }
            }
            if r_m0 != 0 {
                if cached_p0 < h {
                    let sh: i32 =
                        cached_s0.wrapping_add((cached_p0 as i32).wrapping_mul(PENALTY_GAP_EXT_DP));
                    if sh > best_gap {
                        best_gap = sh;
                    }
                    cached_p0 = h.wrapping_add(2);
                }
                while r_m0 != 0 {
                    let ii: u64 = off.wrapping_add(r_m0.trailing_zeros() as u64);
                    r_m0 &= r_m0.wrapping_sub(1);
                    let s0: i32 = pair_s0(hay, ii, r0, a0);
                    if ii.wrapping_add(1) == off.wrapping_add(step) {
                        cached_p0 = ii;
                        cached_s0 = s0;
                    } else {
                        let sh: i32 = s0.wrapping_add((ii as i32).wrapping_mul(PENALTY_GAP_EXT_DP));
                        if sh > best_gap {
                            best_gap = sh;
                        }
                    }
                }
            }
            off = off.wrapping_add(step);
        }
        return if best == UNREACHABLE_DP {
            UNREACHABLE
        } else {
            best as i64
        };
    }
    let b_first: u8 = hay[first as usize];
    let cpen_first: i64 = if a0 && b_first != r0 { PENALTY_CASE } else { 0 };
    let mut prev_s0: i64 = SCORE_MATCH
        .wrapping_add(boundary_bonus(hay, first))
        .wrapping_sub(cpen_first);
    let mut best_gap: i64 = UNREACHABLE;
    let mut best: i64 = UNREACHABLE;
    let mut prev_b: u8 = b_first;
    let mut j: u64 = first.wrapping_add(1);
    while j < h {
        let b: u8 = hay[j as usize];
        let m1: bool = if a1 { (b | 32) == w1 } else { b == w1 };
        let m0: bool = if a0 { (b | 32) == w0 } else { b == w0 };
        let mut bon_cached: i64 = -1;
        if m1 {
            let mut cand: i64 = prev_s0.wrapping_add(BONUS_CONSECUTIVE);
            if best_gap > REACH_CUT {
                bon_cached = if (prev_b | b) < 128 {
                    boundary_after(prev_b, b)
                } else {
                    boundary_bonus_utf8(hay, j)
                };
                let g: i64 = best_gap
                    .wrapping_sub((j as i64).wrapping_mul(PENALTY_GAP_EXT))
                    .wrapping_add(2i64.wrapping_mul(PENALTY_GAP_EXT))
                    .wrapping_sub(PENALTY_GAP_START)
                    .wrapping_add(bon_cached);
                if g > cand {
                    cand = g;
                }
            }
            if cand > REACH_CUT {
                let cpen1: i64 = if a1 && b != r1 { PENALTY_CASE } else { 0 };
                let tot: i64 = cand.wrapping_add(SCORE_MATCH).wrapping_sub(cpen1);
                if tot > best {
                    best = tot;
                }
            }
        }
        let shifted: i64 =
            prev_s0.wrapping_add((j.wrapping_sub(1) as i64).wrapping_mul(PENALTY_GAP_EXT));
        if shifted > best_gap {
            best_gap = shifted;
        }
        if m0 {
            let bon: i64 = if bon_cached >= 0 {
                bon_cached
            } else if (prev_b | b) < 128 {
                boundary_after(prev_b, b)
            } else {
                boundary_bonus_utf8(hay, j)
            };
            let cpen0: i64 = if a0 && b != r0 { PENALTY_CASE } else { 0 };
            prev_s0 = SCORE_MATCH.wrapping_add(bon).wrapping_sub(cpen0);
        } else {
            prev_s0 = UNREACHABLE;
        }
        prev_b = b;
        j = j.wrapping_add(1);
    }
    best
}

#[inline(always)]
pub(crate) fn contiguous_score(needle: &[u8], hay: &[u8], base: u64, fold: bool) -> i64 {
    let n: u64 = needle.len() as u64;
    let mut total: i64 = SCORE_MATCH
        .wrapping_mul(n as i64)
        .wrapping_add(BONUS_CONSECUTIVE.wrapping_mul(n.wrapping_sub(1) as i64))
        .wrapping_add(boundary_bonus(hay, base));
    if fold {
        for c in 0..n {
            if hay[base.wrapping_add(c) as usize] != needle[c as usize] {
                total = total.wrapping_sub(PENALTY_CASE);
            }
        }
    }
    total
}

#[inline(always)]
pub(crate) fn init_row0_slices(
    r0: &mut [i32],
    bon: &mut [u8],
    needle0: u8,
    hay: &[u8],
    base: u64,
    w: u64,
    lo_rel: u64,
    fold: bool,
    bon_bias: u8,
) {
    let hw = &hay[base as usize..base.wrapping_add(w) as usize];
    let b0: i64 = boundary_bonus(hay, base);
    bon[0] = (b0 as u8).wrapping_add(bon_bias);
    let mut prev_b: u8 = hw[0];
    let l0: u8 = needle0 | 32;
    let alpha0: bool = fold && is_lower(l0);
    let n0: u8 = if alpha0 { l0 } else { needle0 };
    let h0_hit: bool = if alpha0 {
        (prev_b | 32) == n0
    } else {
        prev_b == n0
    };
    let p0: i32 = if alpha0 && prev_b != needle0 {
        PENALTY_CASE_DP
    } else {
        0
    };
    r0[0] = if h0_hit {
        SCORE_MATCH_DP.wrapping_add(b0 as i32).wrapping_sub(p0)
    } else {
        UNREACHABLE_DP
    };
    let lim: u64 = lo_rel.wrapping_add(1);
    if alpha0 {
        for c in 1u64..w {
            let cur_b: u8 = hw[c as usize];
            let bv: u8 = if (prev_b | cur_b) < 128 {
                boundary_after_u8(prev_b, cur_b)
            } else {
                boundary_bonus_utf8(hay, base.wrapping_add(c)) as u8
            };
            prev_b = cur_b;
            bon[c as usize] = bv.wrapping_add(bon_bias);
            let hit: bool = c < lim && (cur_b | 32) == n0;
            let pc: i32 = if cur_b != needle0 { PENALTY_CASE_DP } else { 0 };
            r0[c as usize] = if hit {
                SCORE_MATCH_DP.wrapping_add(bv as i32).wrapping_sub(pc)
            } else {
                UNREACHABLE_DP
            };
        }
    } else {
        for c in 1u64..w {
            let cur_b: u8 = hw[c as usize];
            let bv: u8 = if (prev_b | cur_b) < 128 {
                boundary_after_u8(prev_b, cur_b)
            } else {
                boundary_bonus_utf8(hay, base.wrapping_add(c)) as u8
            };
            prev_b = cur_b;
            bon[c as usize] = bv.wrapping_add(bon_bias);
            r0[c as usize] = if c < lim && cur_b == n0 {
                SCORE_MATCH_DP.wrapping_add(bv as i32)
            } else {
                UNREACHABLE_DP
            };
        }
    }
}

impl Matcher {
    /// Cold scoring path after `forward_scan` already succeeded (keeps `score_only` miss frame tiny).
    /// Uses the tight candidate window width `w` against `MAX_DP_HAYSTACK`, so long (e.g. 100 KB) lines
    /// whose match window fits in 4096 bytes still receive the exact optimal Smith-Waterman score.
    pub(crate) fn score_hit(
        &mut self,
        needle: &[u8],
        hay: &[u8],
        fold: bool,
        pre: PreSpan,
    ) -> Option<i64> {
        let n: u64 = needle.len() as u64;
        if n == 1 {
            return Some(score_single(hay, needle[0], fold, pre.first).score);
        }
        // A case-exact contiguous run at byte 0 or at a path boundary (`BONUS_PATH` = 10) cannot be
        // strictly beaten unless an embedding starts at byte 0 with exactly 1 skipped byte (`base0 == 1`).
        // Restricted to DP-cap inputs so lines hitting the greedy fallback stay identical to `match_indices`.
        if n <= MAX_DP_NEEDLE && (hay.len() as u64).wrapping_sub(pre.first) <= MAX_DP_HAYSTACK {
            let base0: u64 = pre.hi.wrapping_sub(n);
            if pre.first > 0 || base0 >= 2 || base0 == 0 {
                let bon0: i64 = boundary_bonus(hay, base0);
                if bon0 >= BONUS_PATH && region_eq(needle, hay, base0, false) {
                    return Some(
                        SCORE_MATCH
                            .wrapping_mul(n as i64)
                            .wrapping_add(BONUS_CONSECUTIVE.wrapping_mul(n.wrapping_sub(1) as i64))
                            .wrapping_add(bon0),
                    );
                }
            }
        }
        if n == 2 && (hay.len() as u64) <= MAX_DP_HAYSTACK {
            return Some(score_pair(hay, needle[0], needle[1], fold, pre.first));
        }
        let span: Span = backward_span(needle, hay, fold, pre.first, pre.hi);
        let base: u64 = span.first;
        let w: u64 = span.last.wrapping_sub(base).wrapping_add(1);
        if w == n {
            return Some(contiguous_score(needle, hay, base, fold));
        }
        if n > MAX_DP_NEEDLE || w > MAX_DP_HAYSTACK {
            return self.greedy(needle, hay, fold, span, MatchTrace::ScoreOnly);
        }
        // On wider windows, probe for a case-exact contiguous match at a path/start boundary before
        // running DP. When `base > 0 || at == 0 || pre.hi >= n + 2`, no embedding can strictly beat it.
        if n >= 4 && n <= 64 && w >= 64 {
            let lim: u64 = base.wrapping_add(w);
            let mut p: u64 = base;
            let mut tries: u64 = 0;
            while p.wrapping_add(n) <= lim && tries < 4 {
                let at: u64 = rt::bytes::find(hay, p, lim, needle);
                if at >= lim {
                    break;
                }
                if base > 0 || at == 0 || pre.hi >= n.wrapping_add(2) {
                    let bon: i64 = boundary_bonus(hay, at);
                    if bon >= BONUS_PATH {
                        return Some(
                            SCORE_MATCH
                                .wrapping_mul(n as i64)
                                .wrapping_add(
                                    BONUS_CONSECUTIVE.wrapping_mul(n.wrapping_sub(1) as i64),
                                )
                                .wrapping_add(bon),
                        );
                    }
                }
                p = at.wrapping_add(1);
                tries = tries.wrapping_add(1);
            }
        }
        self.dp_score(needle, hay, fold, span, base, w)
    }
}

/// Branchless single-row Gotoh DP step for `dp_score` (`step_bytes == 1`, zero parent tracking).
/// `prev`, `cur`, `bon`, and `hw` all share length `w`, and `1 <= i <= last_rel < w`.
#[inline(always)]
pub(crate) fn dp_score_row(
    prev: &[i32],
    cur: &mut [i32],
    bon: &[u8],
    hw: &[u8],
    i: u64,
    last_rel: u64,
    raw_nb: u8,
    nb: u8,
    nb_alpha: bool,
) {
    let mut prev_m2: i32 = prev[i.wrapping_sub(1) as usize];
    let hi_b: u8 = hw[i as usize];
    let mut run_v: i32 = UNREACHABLE_DP;
    if nb_alpha {
        let cpen_i: i32 = if hi_b != raw_nb { PENALTY_CASE_DP } else { 0 };
        cur[i as usize] = if (hi_b | 32) == nb {
            prev_m2
                .wrapping_add(BONUS_CONSECUTIVE_DP.wrapping_add(SCORE_MATCH_DP))
                .wrapping_sub(cpen_i)
        } else {
            UNREACHABLE_DP
        };
        let end_raw: u64 = last_rel.wrapping_add(1);
        let end: u64 = if end_raw <= hw.len() as u64
            && end_raw <= prev.len() as u64
            && end_raw <= cur.len() as u64
            && end_raw <= bon.len() as u64
        {
            end_raw
        } else {
            0
        };
        for c in i.wrapping_add(1)..end {
            let ext: i32 = run_v.wrapping_sub(PENALTY_GAP_EXT_DP);
            run_v = if prev_m2 >= ext { prev_m2 } else { ext };
            let prev_m1: i32 = prev[c.wrapping_sub(1) as usize];
            let hc: u8 = hw[c as usize];
            let diag: i32 = prev_m1.wrapping_add(BONUS_CONSECUTIVE_DP.wrapping_add(SCORE_MATCH_DP));
            let gap: i32 = run_v.wrapping_add(bon[c as usize] as i32);
            let best: i32 = if gap > diag { gap } else { diag };
            let cpen: i32 = if hc != raw_nb { PENALTY_CASE_DP } else { 0 };
            cur[c as usize] = if (hc | 32) == nb {
                best.wrapping_sub(cpen)
            } else {
                UNREACHABLE_DP
            };
            prev_m2 = prev_m1;
        }
    } else {
        cur[i as usize] = if hi_b == nb {
            prev_m2.wrapping_add(BONUS_CONSECUTIVE_DP.wrapping_add(SCORE_MATCH_DP))
        } else {
            UNREACHABLE_DP
        };
        let end_raw: u64 = last_rel.wrapping_add(1);
        let end: u64 = if end_raw <= hw.len() as u64
            && end_raw <= prev.len() as u64
            && end_raw <= cur.len() as u64
            && end_raw <= bon.len() as u64
        {
            end_raw
        } else {
            0
        };
        for c in i.wrapping_add(1)..end {
            let ext: i32 = run_v.wrapping_sub(PENALTY_GAP_EXT_DP);
            run_v = if prev_m2 >= ext { prev_m2 } else { ext };
            let prev_m1: i32 = prev[c.wrapping_sub(1) as usize];
            let hc: u8 = hw[c as usize];
            let diag: i32 = prev_m1.wrapping_add(BONUS_CONSECUTIVE_DP.wrapping_add(SCORE_MATCH_DP));
            let gap: i32 = run_v.wrapping_add(bon[c as usize] as i32);
            let best: i32 = if gap > diag { gap } else { diag };
            cur[c as usize] = if hc == nb { best } else { UNREACHABLE_DP };
            prev_m2 = prev_m1;
        }
    }
}

/// Packs `(pos, score)` into one `i32` (`score` in upper 16 signed bits, `pos` in lower 16 bits).
/// Requires `pos < 65536` and `score` in `i16`; guaranteed by `MAX_DP_HAYSTACK == 4096` and
/// `MAX_DP_NEEDLE == 256` (reachable scores stay inside `[-4099, 7172]`, pinned by unit test).
#[inline(always)]
pub(crate) fn pack_dp(pos: u64, score: i32) -> i32 {
    (((score as u32) << 16u32) | pos as u32) as i32
}

#[inline(always)]
pub(crate) fn unpack_pos(pk: i32) -> u64 {
    (pk as u32 & 0xFFFF) as u64
}

#[inline(always)]
pub(crate) fn unpack_score(pk: i32) -> i32 {
    pk >> 16i32
}

pub(crate) const UNREACH_I16: i16 = -24000;

pub(crate) const SHIFT_FILL_I16: i16 = UNREACH_I16 - 4000;

pub(crate) const REACH_CUT_I16: i16 = -8000;

#[inline(always)]
pub(crate) fn shl1_lane_i16x16(v: I16x16) -> I16x16 {
    let a: [i16; 16] = v.to_array();
    I16x16::from_array([
        SHIFT_FILL_I16,
        a[0],
        a[1],
        a[2],
        a[3],
        a[4],
        a[5],
        a[6],
        SHIFT_FILL_I16,
        a[8],
        a[9],
        a[10],
        a[11],
        a[12],
        a[13],
        a[14],
    ])
}

#[inline(always)]
pub(crate) fn shl2_lane_i16x16(v: I16x16) -> I16x16 {
    let a: [i16; 16] = v.to_array();
    I16x16::from_array([
        SHIFT_FILL_I16,
        SHIFT_FILL_I16,
        a[0],
        a[1],
        a[2],
        a[3],
        a[4],
        a[5],
        SHIFT_FILL_I16,
        SHIFT_FILL_I16,
        a[8],
        a[9],
        a[10],
        a[11],
        a[12],
        a[13],
    ])
}

#[inline(always)]
pub(crate) fn shl4_lane_i16x16(v: I16x16) -> I16x16 {
    let a: [i16; 16] = v.to_array();
    I16x16::from_array([
        SHIFT_FILL_I16,
        SHIFT_FILL_I16,
        SHIFT_FILL_I16,
        SHIFT_FILL_I16,
        a[0],
        a[1],
        a[2],
        a[3],
        SHIFT_FILL_I16,
        SHIFT_FILL_I16,
        SHIFT_FILL_I16,
        SHIFT_FILL_I16,
        a[8],
        a[9],
        a[10],
        a[11],
    ])
}

#[inline(always)]
pub(crate) fn splat7_hi_i16x16(v: I16x16) -> I16x16 {
    let a: [i16; 16] = v.to_array();
    let x: i16 = a[7];
    I16x16::from_array([
        SHIFT_FILL_I16,
        SHIFT_FILL_I16,
        SHIFT_FILL_I16,
        SHIFT_FILL_I16,
        SHIFT_FILL_I16,
        SHIFT_FILL_I16,
        SHIFT_FILL_I16,
        SHIFT_FILL_I16,
        x,
        x,
        x,
        x,
        x,
        x,
        x,
        x,
    ])
}

#[inline(always)]
pub(crate) fn splat15_i16x16(v: I16x16) -> I16x16 {
    let a: [i16; 16] = v.to_array();
    let x: i16 = a[15];
    I16x16::from_array([x, x, x, x, x, x, x, x, x, x, x, x, x, x, x, x])
}

/// Vectorized `u8x32` boundary bonus fill (with `bon_bias`), falling back to scalar per 32-byte
/// chunk only when a non-ASCII byte is present.
pub(crate) fn fill_bonus_simd(
    bon: &mut [u8],
    hay: &[u8],
    hw: &[u8],
    base: u64,
    w: u64,
    bon_bias: u8,
) {
    if w == 0 || w > hw.len() as u64 || w > bon.len() as u64 {
        return;
    }
    bon[0] = (boundary_bonus(hay, base) as u8).wrapping_add(bon_bias);
    let mut c: u64 = 1;
    let v_slash = U8x32::splat(b'/');
    let v_bslash = U8x32::splat(b'\\');
    let v_u = U8x32::splat(b'_');
    let v_d = U8x32::splat(b'-');
    let v_dot = U8x32::splat(b'.');
    let v_col = U8x32::splat(b':');
    let v_sp = U8x32::splat(b' ');
    let v_tab = U8x32::splat(b'\t');
    let v_a = U8x32::splat(97);
    let v_A = U8x32::splat(65);
    let v_25 = U8x32::splat(25);
    let v_b0 = U8x32::splat(bon_bias);
    let v_bp = U8x32::splat(bon_bias.wrapping_add(BONUS_PATH_U8));
    let v_bc = U8x32::splat(bon_bias.wrapping_add(BONUS_CAMEL_U8));
    let v_bd = U8x32::splat(bon_bias.wrapping_add(BONUS_DELIM_U8));
    let v_hi = U8x32::splat(128);
    if w >= 33 {
        let lim: u64 = w.wrapping_sub(32);
        let hs = &hw[..w as usize];
        while c <= lim {
            let p = U8x32::load(hs, c.wrapping_sub(1) as usize);
            let cur = U8x32::load(hs, c as usize);
            if !(p | cur).ge(v_hi).any() {
                let is_p = p.eq(v_slash) | p.eq(v_bslash);
                let is_del =
                    p.eq(v_u) | p.eq(v_d) | p.eq(v_dot) | p.eq(v_col) | p.eq(v_sp) | p.eq(v_tab);
                let is_cam = (p - v_a).le(v_25) & (cur - v_A).le(v_25);
                let out = is_p.select(v_bp, is_cam.select(v_bc, is_del.select(v_bd, v_b0)));
                out.store(bon, c as usize);
            } else {
                let mut prev_b: u8 = hs[c.wrapping_sub(1) as usize];
                for k in 0u64..32 {
                    let cur_b: u8 = hs[c.wrapping_add(k) as usize];
                    let bv: u8 = if (prev_b | cur_b) < 128 {
                        boundary_after_u8(prev_b, cur_b)
                    } else {
                        boundary_bonus_utf8(hay, base.wrapping_add(c).wrapping_add(k)) as u8
                    };
                    prev_b = cur_b;
                    bon[c.wrapping_add(k) as usize] = bv.wrapping_add(bon_bias);
                }
            }
            c = c.wrapping_add(32);
        }
    }
    let mut prev_b: u8 = hw[c.wrapping_sub(1) as usize];
    while c < w {
        let cur_b: u8 = hw[c as usize];
        let bv: u8 = if (prev_b | cur_b) < 128 {
            boundary_after_u8(prev_b, cur_b)
        } else {
            boundary_bonus_utf8(hay, base.wrapping_add(c)) as u8
        };
        prev_b = cur_b;
        bon[c as usize] = bv.wrapping_add(bon_bias);
        c = c.wrapping_add(1);
    }
}

/// Vectorized `i16x16` row-0 initialization (`bon` already carries bias `13`).
pub(crate) fn init_row0_i16(
    da: &mut [i16],
    bon: &[u8],
    hw: &[u8],
    w: u64,
    lo_end: u64,
    r0: u8,
    fold: bool,
) {
    if w == 0 || w > da.len() as u64 || w > bon.len() as u64 || w > hw.len() as u64 || lo_end > w {
        return;
    }
    let l0: u8 = r0 | 32;
    let a0: bool = fold && is_lower(l0);
    let w0: u8 = if a0 { l0 } else { r0 };
    let vunr = I16x16::splat(UNREACH_I16);
    let v3 = I16x16::splat(PENALTY_GAP_START_I16);
    let v1 = I16x16::splat(PENALTY_CASE_I16);
    let v0 = I16x16::splat(0);
    let v32 = U8x16::splat(32);
    let vw0 = U8x16::splat(w0);
    let vr0 = U8x16::splat(r0);
    let mut c: u64 = 0;
    if lo_end >= 16 {
        let lim: u64 = lo_end.wrapping_sub(16);
        while c <= lim {
            let hb = U8x16::load(hw, c as usize);
            let bv = I16x16::widen(U8x16::load(bon, c as usize)) + v3;
            let out = if a0 {
                let eq = (hb | v32).eq(vw0);
                let cp = (!hb.eq(vr0)).widen().select(v1, v0);
                eq.widen().select(bv - cp, vunr)
            } else {
                hb.eq(vw0).widen().select(bv, vunr)
            };
            out.store(da, c as usize);
            c = c.wrapping_add(16);
        }
    }
    while c < lo_end {
        let hc: u8 = hw[c as usize];
        let hit: bool = if a0 { (hc | 32) == w0 } else { hc == w0 };
        let cp: i16 = if a0 && hc != r0 { PENALTY_CASE_I16 } else { 0 };
        da[c as usize] = if hit {
            (bon[c as usize] as i16)
                .wrapping_add(PENALTY_GAP_START_I16)
                .wrapping_sub(cp)
        } else {
            UNREACH_I16
        };
        c = c.wrapping_add(1);
    }
    while c.wrapping_add(16) <= w {
        vunr.store(da, c as usize);
        c = c.wrapping_add(16);
    }
    while c < w {
        da[c as usize] = UNREACH_I16;
        c = c.wrapping_add(1);
    }
}

#[inline(always)]
pub(crate) fn dp_score_row_i16_scan(
    ps: &[i16],
    cur: &mut [i16],
    bs: &[u8],
    hs: &[u8],
    c0: u64,
    end_raw: u64,
    raw_nb: u8,
    nb: u8,
    nb_alpha: bool,
    ramp: I16x16,
    ramp1: I16x16,
    v28: I16x16,
    v16: I16x16,
    vunr: I16x16,
    v1: I16x16,
    v0: I16x16,
    v32: U8x16,
    vnb: U8x16,
    vraw: U8x16,
) {
    let mut v_run = vunr;
    let mut c: u64 = c0;
    if end_raw >= 16 {
        let lim: u64 = end_raw.wrapping_sub(16);
        while c <= lim {
            let p2 = I16x16::load(ps, c.wrapping_sub(2) as usize);
            let x0 = p2 + ramp;
            let x1 = x0.max(shl1_lane_i16x16(x0));
            let x2 = x1.max(shl2_lane_i16x16(x1));
            let x3 = x2.max(shl4_lane_i16x16(x2));
            let x4 = x3.max(splat7_hi_i16x16(x3));
            let local_rv = x4 - ramp;
            let rv = local_rv.max(v_run - ramp1);
            let local_end = splat15_i16x16(local_rv).max(vunr);
            v_run = (v_run - v16).max(local_end);
            let diag = I16x16::load(ps, c.wrapping_sub(1) as usize) + v28;
            let bv = I16x16::widen(U8x16::load(bs, c as usize));
            let hb = U8x16::load(hs, c as usize);
            let eq = if nb_alpha {
                (hb | v32).eq(vnb)
            } else {
                hb.eq(vnb)
            };
            let base_best = (rv + bv).max(diag);
            let best = if nb_alpha {
                base_best - (!hb.eq(vraw)).widen().select(v1, v0)
            } else {
                base_best
            };
            eq.widen().select(best, vunr).store(cur, c as usize);
            c = c.wrapping_add(16);
        }
    }
    let mut run_v: i16 = v_run.to_array()[0];
    while c < end_raw {
        let ext: i16 = run_v.wrapping_sub(PENALTY_GAP_EXT_I16);
        let p2s: i16 = ps[c.wrapping_sub(2) as usize];
        run_v = if p2s >= ext { p2s } else { ext };
        let hc: u8 = hs[c as usize];
        let diag: i16 = ps[c.wrapping_sub(1) as usize].wrapping_add(STEP_CONSEC_I16);
        let gap: i16 = run_v.wrapping_add(bs[c as usize] as i16);
        let base_best: i16 = if gap > diag { gap } else { diag };
        let matched: bool = if nb_alpha { (hc | 32) == nb } else { hc == nb };
        let best: i16 = if nb_alpha && hc != raw_nb {
            base_best.wrapping_sub(PENALTY_CASE_I16)
        } else {
            base_best
        };
        cur[c as usize] = if matched { best } else { UNREACH_I16 };
        c = c.wrapping_add(1);
    }
}

/// Vectorized `i16x16` Gotoh DP row (`16` columns per iteration, Hillis-Steele prefix max,
/// pure AVX2/NEON with zero 512-bit vectors and zero vector-to-GPR carry bounce).
/// `bon` carries bias `13` (`SCORE_MATCH - PENALTY_GAP_START`).
pub(crate) fn dp_score_row_i16(
    prev: &[i16],
    cur: &mut [i16],
    bon: &[u8],
    hw: &[u8],
    i: u64,
    last_rel: u64,
    raw_nb: u8,
    nb: u8,
    nb_alpha: bool,
) {
    let end_raw: u64 = last_rel.wrapping_add(1);
    if i == 0
        || end_raw <= i
        || end_raw > prev.len() as u64
        || end_raw > cur.len() as u64
        || end_raw > bon.len() as u64
        || end_raw > hw.len() as u64
    {
        return;
    }
    let ps = &prev[..end_raw as usize];
    let bs = &bon[..end_raw as usize];
    let hs = &hw[..end_raw as usize];
    let hi_b: u8 = hs[i as usize];
    let p_init: i16 = ps[i.wrapping_sub(1) as usize];
    if nb_alpha {
        let cp: i16 = if hi_b != raw_nb { PENALTY_CASE_I16 } else { 0 };
        cur[i as usize] = if (hi_b | 32) == nb {
            p_init.wrapping_add(STEP_CONSEC_I16).wrapping_sub(cp)
        } else {
            UNREACH_I16
        };
    } else {
        cur[i as usize] = if hi_b == nb {
            p_init.wrapping_add(STEP_CONSEC_I16)
        } else {
            UNREACH_I16
        };
    }
    let ge: i16 = PENALTY_GAP_EXT_I16;
    let ramp = I16x16::from_array([
        0,
        ge,
        2i16.wrapping_mul(ge),
        3i16.wrapping_mul(ge),
        4i16.wrapping_mul(ge),
        5i16.wrapping_mul(ge),
        6i16.wrapping_mul(ge),
        7i16.wrapping_mul(ge),
        8i16.wrapping_mul(ge),
        9i16.wrapping_mul(ge),
        10i16.wrapping_mul(ge),
        11i16.wrapping_mul(ge),
        12i16.wrapping_mul(ge),
        13i16.wrapping_mul(ge),
        14i16.wrapping_mul(ge),
        15i16.wrapping_mul(ge),
    ]);
    let ramp1 = I16x16::from_array([
        ge,
        2i16.wrapping_mul(ge),
        3i16.wrapping_mul(ge),
        4i16.wrapping_mul(ge),
        5i16.wrapping_mul(ge),
        6i16.wrapping_mul(ge),
        7i16.wrapping_mul(ge),
        8i16.wrapping_mul(ge),
        9i16.wrapping_mul(ge),
        10i16.wrapping_mul(ge),
        11i16.wrapping_mul(ge),
        12i16.wrapping_mul(ge),
        13i16.wrapping_mul(ge),
        14i16.wrapping_mul(ge),
        15i16.wrapping_mul(ge),
        LANE_STRIDE_I16,
    ]);
    let v28 = I16x16::splat(STEP_CONSEC_I16);
    let v16 = I16x16::splat(LANE_STRIDE_I16);
    let vunr = I16x16::splat(UNREACH_I16);
    let v1 = I16x16::splat(PENALTY_CASE_I16);
    let v0 = I16x16::splat(0);
    let v32 = U8x16::splat(32);
    let vnb = U8x16::splat(nb);
    let vraw = U8x16::splat(raw_nb);
    if nb_alpha {
        dp_score_row_i16_scan(
            ps,
            cur,
            bs,
            hs,
            i.wrapping_add(1),
            end_raw,
            raw_nb,
            nb,
            true,
            ramp,
            ramp1,
            v28,
            v16,
            vunr,
            v1,
            v0,
            v32,
            vnb,
            vraw,
        );
    } else {
        dp_score_row_i16_scan(
            ps,
            cur,
            bs,
            hs,
            i.wrapping_add(1),
            end_raw,
            raw_nb,
            nb,
            false,
            ramp,
            ramp1,
            v28,
            v16,
            vunr,
            v1,
            v0,
            v32,
            vnb,
            vraw,
        );
    }
}

#[inline(always)]
pub(crate) fn bon_inner_i32(hay: &[u8], hw: &[u8], base: u64, c: u64) -> i32 {
    let pb: u8 = hw[c.wrapping_sub(1) as usize];
    let cb: u8 = hw[c as usize];
    if (pb | cb) < 128 {
        boundary_after_u8(pb, cb) as i32
    } else {
        boundary_bonus_utf8(hay, base.wrapping_add(c)) as i32
    }
}

#[inline(always)]
pub(crate) fn sparse_row_mask(
    prev: &[i32],
    plen: u64,
    cur: &mut [i32],
    hay: &[u8],
    hw: &[u8],
    base: u64,
    raw_nb: u8,
    check_case: bool,
    mask_in: u64,
) -> u64 {
    let mut mask: u64 = mask_in;
    let mut pi: u64 = 0;
    let mut best_gap: i32 = UNREACHABLE_DP;
    let mut clen: u64 = 0;
    let hlen: u64 = hw.len() as u64;
    let plim: u64 = if plen <= prev.len() as u64 {
        plen
    } else {
        prev.len() as u64
    };
    let clim: u64 = cur.len() as u64;
    while mask != 0 {
        let c: u64 = mask.trailing_zeros() as u64;
        mask &= mask.wrapping_sub(1);
        if c == 0 {
            continue;
        }
        if c >= hlen || clen >= clim {
            break;
        }
        while pi < plim {
            let pk: i32 = prev[pi as usize];
            let pp: u64 = unpack_pos(pk);
            if pp.wrapping_add(1) >= c {
                break;
            }
            let sh: i32 =
                unpack_score(pk).wrapping_add((pp as i32).wrapping_mul(PENALTY_GAP_EXT_DP));
            if sh > best_gap {
                best_gap = sh;
            }
            pi = pi.wrapping_add(1);
        }
        let mut best: i32 = if pi < plim {
            let pk: i32 = prev[pi as usize];
            if unpack_pos(pk).wrapping_add(1) == c {
                unpack_score(pk).wrapping_add(STEP_CONSEC_DP)
            } else {
                UNREACHABLE_DP
            }
        } else {
            UNREACHABLE_DP
        };
        let cb: u8 = hw[c as usize];
        if best_gap > REACH_CUT_DP {
            let pb: u8 = hw[c.wrapping_sub(1) as usize];
            let bv: i32 = if (pb | cb) < 128 {
                boundary_after_u8(pb, cb) as i32
            } else {
                boundary_bonus_utf8(hay, base.wrapping_add(c)) as i32
            };
            let gap: i32 = best_gap
                .wrapping_sub((c as i32).wrapping_mul(PENALTY_GAP_EXT_DP))
                .wrapping_add(STEP_GAP_DP)
                .wrapping_add(bv);
            if gap > best {
                best = gap;
            }
        }
        let s: i32 = if check_case && cb != raw_nb {
            best.wrapping_sub(PENALTY_CASE_DP)
        } else {
            best
        };
        cur[clen as usize] = pack_dp(c, s);
        clen = clen.wrapping_add(1);
    }
    clen
}

/// Initializes packed sparse DP row 0 from bitmask `m0` using canonical `SCORE_MATCH_DP`/`PENALTY_CASE_DP`.
#[inline(always)]
pub(crate) fn dp_init_row0_mask(
    ra: &mut [i32],
    hay: &[u8],
    hw: &[u8],
    base: u64,
    r0: u8,
    a0: bool,
    m0_in: u64,
) -> u64 {
    let mut m0: u64 = m0_in;
    let mut plen: u64 = 0;
    while m0 != 0 {
        let c: u64 = m0.trailing_zeros() as u64;
        m0 &= m0.wrapping_sub(1);
        let bv: i32 = if c == 0 {
            boundary_bonus(hay, base) as i32
        } else {
            bon_inner_i32(hay, hw, base, c)
        };
        let cp: i32 = if a0 && hw[c as usize] != r0 {
            PENALTY_CASE_DP
        } else {
            0
        };
        ra[plen as usize] = pack_dp(c, SCORE_MATCH_DP.wrapping_add(bv).wrapping_sub(cp));
        plen = plen.wrapping_add(1);
    }
    plen
}

#[inline(always)]
pub(crate) fn mask32_pre(
    v0: U8x32,
    v1: U8x32,
    v0l: U8x32,
    v1l: U8x32,
    shift: u64,
    raw: u8,
    l: u8,
    alpha: bool,
) -> u64 {
    if alpha {
        v0l.eq(U8x32::splat(l)).bitmask() as u64
            | (v1l.eq(U8x32::splat(l)).bitmask() as u64).wrapping_shl(shift as u32)
    } else {
        v0.eq(U8x32::splat(raw)).bitmask() as u64
            | (v1.eq(U8x32::splat(raw)).bitmask() as u64).wrapping_shl(shift as u32)
    }
}

#[inline(always)]
pub(crate) fn mask16_pre(
    v0: U8x16,
    v1: U8x16,
    v0l: U8x16,
    v1l: U8x16,
    shift: u64,
    raw: u8,
    l: u8,
    alpha: bool,
) -> u64 {
    if alpha {
        v0l.eq(U8x16::splat(l)).bitmask() as u64
            | (v1l.eq(U8x16::splat(l)).bitmask() as u64).wrapping_shl(shift as u32)
    } else {
        v0.eq(U8x16::splat(raw)).bitmask() as u64
            | (v1.eq(U8x16::splat(raw)).bitmask() as u64).wrapping_shl(shift as u32)
    }
}

#[inline(always)]
pub(crate) fn hi_mask_64(rel: u64) -> u64 {
    if rel >= 63 {
        u64::MAX
    } else {
        1u64.wrapping_shl(rel.wrapping_add(1) as u32)
            .wrapping_sub(1)
    }
}

#[inline(always)]
pub(crate) fn sparse_range_mask(first_prev: u64, i: u64, n: u64, w: u64, min_end: u64) -> u64 {
    let mut start_c: u64 = first_prev.wrapping_add(1);
    let last_rel: u64 = w.wrapping_sub(n.wrapping_sub(i));
    if i.wrapping_add(1) == n && min_end > start_c {
        start_c = min_end;
    }
    if start_c > last_rel {
        return 0;
    }
    u64::MAX.wrapping_shl(start_c as u32) & hi_mask_64(last_rel)
}

#[inline(always)]
pub(crate) fn sparse_row_step(
    prev: &[i32],
    plen: u64,
    cur: &mut [i32],
    hay: &[u8],
    hw: &[u8],
    base: u64,
    raw_nb: u8,
    nb_alpha: bool,
    mi: u64,
) -> u64 {
    if nb_alpha {
        sparse_row_mask(prev, plen, cur, hay, hw, base, raw_nb, true, mi)
    } else {
        sparse_row_mask(prev, plen, cur, hay, hw, base, 0, false, mi)
    }
}

/// In-register SIMD sparse Gotoh DP for `16 <= w <= 64`, reusing `ra`/`rb` without zero-init.
pub(crate) fn dp_score_sparse_64(
    ra: &mut [i32],
    rb: &mut [i32],
    needle: &[u8],
    hay: &[u8],
    fold: bool,
    span: Span,
    base: u64,
    w: u64,
) -> Option<i64> {
    let hw = &hay[base as usize..base.wrapping_add(w) as usize];
    let n: u64 = needle.len() as u64;
    let hi_mask0: u64 = hi_mask_64(span.lo.wrapping_sub(base));
    let min_end: u64 = span.hi.wrapping_sub(1).wrapping_sub(base);
    let r0: u8 = needle[0];
    let l0: u8 = r0 | 32;
    let a0: bool = fold && is_lower(l0);
    let mut plen: u64 = 0;
    if w >= 32 {
        let shift: u64 = w.wrapping_sub(32);
        let v0 = U8x32::load(hw, 0);
        let v1 = U8x32::load(hw, shift as usize);
        let v0l = v0 | U8x32::splat(32u8);
        let v1l = v1 | U8x32::splat(32u8);
        plen = dp_init_row0_mask(
            ra,
            hay,
            hw,
            base,
            r0,
            a0,
            mask32_pre(v0, v1, v0l, v1l, shift, r0, l0, a0) & hi_mask0,
        );
        if plen == 0 {
            return None;
        }
        for i in 1u64..n {
            let first_prev: u64 = unpack_pos(if (i & 1) == 1 { ra[0] } else { rb[0] });
            let range_m: u64 = sparse_range_mask(first_prev, i, n, w, min_end);
            if range_m == 0 {
                return None;
            }
            let raw_nb: u8 = needle[i as usize];
            let lo_nb: u8 = raw_nb | 32;
            let nb_alpha: bool = fold && is_lower(lo_nb);
            let mi: u64 = mask32_pre(v0, v1, v0l, v1l, shift, raw_nb, lo_nb, nb_alpha) & range_m;
            if mi == 0 {
                return None;
            }
            plen = if (i & 1) == 1 {
                sparse_row_step(ra, plen, rb, hay, hw, base, raw_nb, nb_alpha, mi)
            } else {
                sparse_row_step(rb, plen, ra, hay, hw, base, raw_nb, nb_alpha, mi)
            };
        }
    } else {
        let shift: u64 = w.wrapping_sub(16);
        let v0 = U8x16::load(hw, 0);
        let v1 = U8x16::load(hw, shift as usize);
        let v0l = v0 | U8x16::splat(32u8);
        let v1l = v1 | U8x16::splat(32u8);
        plen = dp_init_row0_mask(
            ra,
            hay,
            hw,
            base,
            r0,
            a0,
            mask16_pre(v0, v1, v0l, v1l, shift, r0, l0, a0) & hi_mask0,
        );
        if plen == 0 {
            return None;
        }
        for i in 1u64..n {
            let first_prev: u64 = unpack_pos(if (i & 1) == 1 { ra[0] } else { rb[0] });
            let range_m: u64 = sparse_range_mask(first_prev, i, n, w, min_end);
            if range_m == 0 {
                return None;
            }
            let raw_nb: u8 = needle[i as usize];
            let lo_nb: u8 = raw_nb | 32;
            let nb_alpha: bool = fold && is_lower(lo_nb);
            let mi: u64 = mask16_pre(v0, v1, v0l, v1l, shift, raw_nb, lo_nb, nb_alpha) & range_m;
            if mi == 0 {
                return None;
            }
            plen = if (i & 1) == 1 {
                sparse_row_step(ra, plen, rb, hay, hw, base, raw_nb, nb_alpha, mi)
            } else {
                sparse_row_step(rb, plen, ra, hay, hw, base, raw_nb, nb_alpha, mi)
            };
        }
    }
    let mut top: i32 = UNREACHABLE_DP;
    if (n.wrapping_sub(1) & 1) == 0 {
        for k in 0u64..plen {
            let s: i32 = unpack_score(ra[k as usize]);
            if s > top {
                top = s;
            }
        }
    } else {
        for k in 0u64..plen {
            let s: i32 = unpack_score(rb[k as usize]);
            if s > top {
                top = s;
            }
        }
    }
    if top <= REACH_CUT_DP {
        None
    } else {
        Some(top as i64)
    }
}

pub(crate) fn sparse_to_dense(src: &[i32], slen: u64, dst: &mut [i32], w: u64) {
    let dlim: u64 = if w <= dst.len() as u64 {
        w
    } else {
        dst.len() as u64
    };
    for c in 0u64..dlim {
        dst[c as usize] = UNREACHABLE_DP;
    }
    let slim: u64 = if slen <= src.len() as u64 {
        slen
    } else {
        src.len() as u64
    };
    for k in 0u64..slim {
        let pk: i32 = src[k as usize];
        let pos: u64 = unpack_pos(pk);
        if pos < dlim {
            dst[pos as usize] = unpack_score(pk);
        }
    }
}

impl Matcher {
    /// Dedicated score-only Gotoh DP: uses in-register SIMD sparse two-pointer DP for `16 <= w <= 64`,
    /// branchless `i16x16` Hillis-Steele SIMD DP for `w > 64` (16 cells per iteration, zero 512-bit
    /// vectors), and dense `dp_score_row` for `w < 16`.
    pub(crate) fn dp_score(
        &mut self,
        needle: &[u8],
        hay: &[u8],
        fold: bool,
        span: Span,
        base: u64,
        w: u64,
    ) -> Option<i64> {
        self.ensure_score(w);
        if w >= 16 && w <= 64 {
            let ra = &mut self.row_a[..w as usize];
            let rb = &mut self.row_b[..w as usize];
            return dp_score_sparse_64(ra, rb, needle, hay, fold, span, base, w);
        }
        let hw = &hay[base as usize..base.wrapping_add(w) as usize];
        let n: u64 = needle.len() as u64;
        let min_end: u64 = span.hi.wrapping_sub(1).wrapping_sub(base);
        if w > 64 {
            self.ensure_d16(w);
            let da = &mut self.d16_a[..w as usize];
            let db = &mut self.d16_b[..w as usize];
            let bon = &mut self.bonus[..w as usize];
            fill_bonus_simd(bon, hay, hw, base, w, BONUS_GAP_BIAS_U8);
            init_row0_i16(
                da,
                bon,
                hw,
                w,
                span.lo.wrapping_sub(base).wrapping_add(1),
                needle[0],
                fold,
            );
            for i in 1u64..n {
                let last_rel: u64 = w.wrapping_sub(n.wrapping_sub(i));
                let raw_nb: u8 = needle[i as usize];
                let lo_nb: u8 = raw_nb | 32;
                let nb_alpha: bool = fold && is_lower(lo_nb);
                let nb: u8 = if nb_alpha { lo_nb } else { raw_nb };
                if (i & 1) == 1 {
                    dp_score_row_i16(da, db, bon, hw, i, last_rel, raw_nb, nb, nb_alpha);
                } else {
                    dp_score_row_i16(db, da, bon, hw, i, last_rel, raw_nb, nb, nb_alpha);
                }
            }
            let mut top16: i16 = UNREACH_I16;
            if (n.wrapping_sub(1) & 1) == 0 {
                for c in min_end..w {
                    let s: i16 = da[c as usize];
                    if s > top16 {
                        top16 = s;
                    }
                }
            } else {
                for c in min_end..w {
                    let s: i16 = db[c as usize];
                    if s > top16 {
                        top16 = s;
                    }
                }
            }
            return if top16 <= REACH_CUT_I16 {
                None
            } else {
                Some(top16 as i64)
            };
        }
        let ra = &mut self.row_a[..w as usize];
        let rb = &mut self.row_b[..w as usize];
        let bon = &mut self.bonus[..w as usize];
        init_row0_slices(
            ra,
            bon,
            needle[0],
            hay,
            base,
            w,
            span.lo.wrapping_sub(base),
            fold,
            BONUS_GAP_BIAS_U8,
        );
        for i in 1u64..n {
            let last_rel: u64 = w.wrapping_sub(n.wrapping_sub(i));
            let raw_nb: u8 = needle[i as usize];
            let lo_nb: u8 = raw_nb | 32;
            let nb_alpha: bool = fold && is_lower(lo_nb);
            let nb: u8 = if nb_alpha { lo_nb } else { raw_nb };
            if (i & 1) == 1 {
                dp_score_row(ra, rb, bon, hw, i, last_rel, raw_nb, nb, nb_alpha);
            } else {
                dp_score_row(rb, ra, bon, hw, i, last_rel, raw_nb, nb, nb_alpha);
            }
        }
        let mut top: i32 = UNREACHABLE_DP;
        if (n.wrapping_sub(1) & 1) == 0 {
            for c in min_end..w {
                let s: i32 = ra[c as usize];
                if s > top {
                    top = s;
                }
            }
        } else {
            for c in min_end..w {
                let s: i32 = rb[c as usize];
                if s > top {
                    top = s;
                }
            }
        }
        if top <= REACH_CUT_DP {
            None
        } else {
            Some(top as i64)
        }
    }
}

/// Advances the fused Gotoh running gap maximum across `step_bytes` haystack bytes (`1` for ASCII),
/// preserving `>=` tie-breaking in favor of the closer predecessor `k`.
#[inline(always)]
pub(crate) fn dp_step_run(
    run_v: i32,
    run_a: u64,
    pb: i32,
    k: u64,
    step_bytes: i32,
    trace: bool,
) -> (i32, u64) {
    let ext: i32 = if run_v > REACH_CUT_DP {
        run_v.wrapping_sub(step_bytes.wrapping_mul(PENALTY_GAP_EXT_DP))
    } else {
        UNREACHABLE_DP
    };
    let enter: i32 = if pb > REACH_CUT_DP {
        pb.wrapping_sub(step_bytes.wrapping_sub(1).wrapping_mul(PENALTY_GAP_EXT_DP))
    } else {
        UNREACHABLE_DP
    };
    if enter > REACH_CUT_DP && enter >= ext {
        (enter, if trace { k } else { run_a })
    } else if ext > REACH_CUT_DP {
        (ext, run_a)
    } else {
        (UNREACHABLE_DP, if trace { 0 } else { run_a })
    }
}

/// Picks the better transition into column `c`: consecutive diagonal from `diag_k` or gap from
/// `(run_v, run_a)` plus boundary `bonus` (strict `>` keeps consecutive on ties).
#[inline(always)]
pub(crate) fn dp_pick_pred(
    p_diag: i32,
    diag_k: u64,
    run_v: i32,
    run_a: u64,
    bonus: i32,
    trace: bool,
) -> (i32, u64) {
    let mut best: i32 = UNREACHABLE_DP;
    let mut from: u64 = 0;
    if p_diag > REACH_CUT_DP {
        best = p_diag.wrapping_add(BONUS_CONSECUTIVE_DP);
        if trace {
            from = diag_k;
        }
    }
    if run_v > REACH_CUT_DP {
        let gap: i32 = run_v.wrapping_sub(PENALTY_GAP_START_DP).wrapping_add(bonus);
        if gap > best {
            best = gap;
            if trace {
                from = run_a;
            }
        }
    }
    (best, from)
}

#[inline(always)]
pub(crate) fn dp_pos_row(
    prev: &[i32],
    cur: &mut [i32],
    bon: &[u8],
    par: &mut [u16],
    hw: &[u8],
    i: u64,
    last_rel: u64,
    row_off: u64,
    raw_nb: u8,
    nb: u8,
    nb_alpha: bool,
) {
    let hi_b: u8 = hw[i as usize];
    let hit_i: bool = if nb_alpha {
        (hi_b | 32) == nb
    } else {
        hi_b == nb
    };
    if hit_i {
        let p: i32 = prev[i.wrapping_sub(1) as usize];
        if p > REACH_CUT_DP {
            let cpen: i32 = if nb_alpha && hi_b != raw_nb {
                PENALTY_CASE_DP
            } else {
                0
            };
            cur[i as usize] = p
                .wrapping_add(BONUS_CONSECUTIVE_DP.wrapping_add(SCORE_MATCH_DP))
                .wrapping_sub(cpen);
            par[row_off.wrapping_add(i) as usize] = i.wrapping_sub(1) as u16;
        } else {
            cur[i as usize] = UNREACHABLE_DP;
        }
    } else {
        cur[i as usize] = UNREACHABLE_DP;
    }
    let mut run_v: i32 = UNREACHABLE_DP;
    let mut run_a: u64 = 0;
    for c in i.wrapping_add(1)..last_rel.wrapping_add(1) {
        let k: u64 = c.wrapping_sub(2);
        let (rv, ra) = dp_step_run(run_v, run_a, prev[k as usize], k, 1, true);
        run_v = rv;
        run_a = ra;
        let hc: u8 = hw[c as usize];
        let hit: bool = if nb_alpha { (hc | 32) == nb } else { hc == nb };
        if hit {
            let (best, from) = dp_pick_pred(
                prev[c.wrapping_sub(1) as usize],
                c.wrapping_sub(1),
                run_v,
                run_a,
                bon[c as usize] as i32,
                true,
            );
            if best > REACH_CUT_DP {
                let cpen: i32 = if nb_alpha && hc != raw_nb {
                    PENALTY_CASE_DP
                } else {
                    0
                };
                cur[c as usize] = best.wrapping_add(SCORE_MATCH_DP).wrapping_sub(cpen);
                par[row_off.wrapping_add(c) as usize] = from as u16;
            } else {
                cur[c as usize] = UNREACHABLE_DP;
            }
        } else {
            cur[c as usize] = UNREACHABLE_DP;
        }
    }
}

#[inline(always)]
pub(crate) fn sparse_pos_eval_col(
    prev: &[i32],
    plen: u64,
    pi: &mut u64,
    best_gap: &mut i32,
    best_gap_pos: &mut u64,
    hay: &[u8],
    hw: &[u8],
    base: u64,
    c: u64,
    raw_nb: u8,
    nb_alpha: bool,
) -> (i32, u64) {
    let plim: u64 = if plen <= prev.len() as u64 {
        plen
    } else {
        prev.len() as u64
    };
    while *pi < plim {
        let pk: i32 = prev[*pi as usize];
        let pp: u64 = unpack_pos(pk);
        if pp.wrapping_add(1) >= c {
            break;
        }
        let sh: i32 = unpack_score(pk).wrapping_add((pp as i32).wrapping_mul(PENALTY_GAP_EXT_DP));
        if sh >= *best_gap {
            *best_gap = sh;
            *best_gap_pos = pp;
        }
        *pi = (*pi).wrapping_add(1);
    }
    let mut best: i32 = if *pi < plim {
        let pk: i32 = prev[*pi as usize];
        if unpack_pos(pk).wrapping_add(1) == c {
            unpack_score(pk).wrapping_add(STEP_CONSEC_DP)
        } else {
            UNREACHABLE_DP
        }
    } else {
        UNREACHABLE_DP
    };
    let mut from: u64 = c.wrapping_sub(1);
    if *best_gap > REACH_CUT_DP {
        let gap: i32 = (*best_gap)
            .wrapping_sub((c as i32).wrapping_mul(PENALTY_GAP_EXT_DP))
            .wrapping_add(STEP_GAP_DP)
            .wrapping_add(bon_inner_i32(hay, hw, base, c));
        if gap > best {
            best = gap;
            from = *best_gap_pos;
        }
    }
    let sc: i32 = if nb_alpha && hw[c as usize] != raw_nb {
        best.wrapping_sub(PENALTY_CASE_DP)
    } else {
        best
    };
    (sc, from)
}

#[inline(always)]
pub(crate) fn sparse_pos_row_mask(
    prev: &[i32],
    plen: u64,
    cur: &mut [i32],
    par: &mut [u16],
    row_off: u64,
    hay: &[u8],
    hw: &[u8],
    base: u64,
    raw_nb: u8,
    nb_alpha: bool,
    mask_in: u64,
) -> u64 {
    let mut mask: u64 = mask_in;
    let mut pi: u64 = 0;
    let mut best_gap: i32 = UNREACHABLE_DP;
    let mut best_gap_pos: u64 = 0;
    let mut clen: u64 = 0;
    let hlen: u64 = hw.len() as u64;
    while mask != 0 {
        let c: u64 = mask.trailing_zeros() as u64;
        mask &= mask.wrapping_sub(1);
        if c >= hlen {
            break;
        }
        let (s, from) = sparse_pos_eval_col(
            prev,
            plen,
            &mut pi,
            &mut best_gap,
            &mut best_gap_pos,
            hay,
            hw,
            base,
            c,
            raw_nb,
            nb_alpha,
        );
        cur[clen as usize] = pack_dp(c, s);
        par[row_off.wrapping_add(c) as usize] = from as u16;
        clen = clen.wrapping_add(1);
    }
    clen
}

pub(crate) fn sparse_init_row0_scan(
    ra: &mut [i32],
    hay: &[u8],
    hw: &[u8],
    base: u64,
    lo_end: u64,
    r0: u8,
    fold: bool,
) -> u64 {
    let l0: u8 = r0 | 32;
    let a0: bool = fold && is_lower(l0);
    let w0: u8 = if a0 { l0 } else { r0 };
    let elim: u64 = if lo_end <= hw.len() as u64 {
        lo_end
    } else {
        hw.len() as u64
    };
    let mut plen: u64 = 0;
    let mut off: u64 = 0;
    while off < elim {
        let rem: u64 = elim.wrapping_sub(off);
        if rem >= 32 || elim >= 32 {
            let lb: u64 = if rem >= 32 {
                off
            } else {
                elim.wrapping_sub(32)
            };
            let v = U8x32::load(hw, lb as usize);
            let mut mk: u32 = (if a0 {
                (v | U8x32::splat(32u8)).eq(U8x32::splat(w0)).bitmask()
            } else {
                v.eq(U8x32::splat(w0)).bitmask()
            }) & 0xFFFF_FFFFu32.wrapping_shl(off.wrapping_sub(lb) as u32);
            while mk != 0 {
                let c: u64 = lb.wrapping_add(mk.trailing_zeros() as u32 as u64);
                mk &= mk.wrapping_sub(1);
                let bv: i32 = if c == 0 {
                    boundary_bonus(hay, base) as i32
                } else {
                    bon_inner_i32(hay, hw, base, c)
                };
                ra[plen as usize] = pack_dp(
                    c,
                    SCORE_MATCH_DP.wrapping_add(bv).wrapping_sub(
                        (if a0 && hw[c as usize] != r0 {
                            PENALTY_CASE_DP
                        } else {
                            0
                        }),
                    ),
                );
                plen = plen.wrapping_add(1);
            }
            off = lb.wrapping_add(32);
        } else {
            if (if a0 {
                (hw[off as usize] | 32) == w0
            } else {
                hw[off as usize] == w0
            }) {
                let bv: i32 = if off == 0 {
                    boundary_bonus(hay, base) as i32
                } else {
                    bon_inner_i32(hay, hw, base, off)
                };
                ra[plen as usize] = pack_dp(
                    off,
                    SCORE_MATCH_DP.wrapping_add(bv).wrapping_sub(
                        (if a0 && hw[off as usize] != r0 {
                            PENALTY_CASE_DP
                        } else {
                            0
                        }),
                    ),
                );
                plen = plen.wrapping_add(1);
            }
            off = off.wrapping_add(1);
        }
    }
    plen
}

pub(crate) fn sparse_pos_row_scan(
    prev: &[i32],
    plen: u64,
    cur: &mut [i32],
    par: &mut [u16],
    row_off: u64,
    hay: &[u8],
    hw: &[u8],
    base: u64,
    start_c: u64,
    end_c: u64,
    raw_nb: u8,
    nb: u8,
    nb_alpha: bool,
) -> u64 {
    let mut pi: u64 = 0;
    let mut bg: i32 = UNREACHABLE_DP;
    let mut bgp: u64 = 0;
    let mut clen: u64 = 0;
    let elim: u64 = if end_c <= hw.len() as u64 {
        end_c
    } else {
        hw.len() as u64
    };
    let plim: u64 = if plen <= prev.len() as u64 {
        plen
    } else {
        prev.len() as u64
    };
    let clim: u64 = cur.len() as u64;
    let mut off: u64 = start_c;
    while off < elim {
        let rem: u64 = elim.wrapping_sub(off);
        if rem >= 32 || elim >= 32 {
            let lb: u64 = if rem >= 32 {
                off
            } else {
                elim.wrapping_sub(32)
            };
            let v = U8x32::load(hw, lb as usize);
            let mut mask: u32 = (if nb_alpha {
                (v | U8x32::splat(32u8)).eq(U8x32::splat(nb)).bitmask()
            } else {
                v.eq(U8x32::splat(nb)).bitmask()
            }) & 0xFFFF_FFFFu32.wrapping_shl(off.wrapping_sub(lb) as u32);
            while mask != 0 && clen < clim {
                let c: u64 = lb.wrapping_add(mask.trailing_zeros() as u32 as u64);
                mask &= mask.wrapping_sub(1);
                if c == 0 {
                    continue;
                }
                if c >= elim {
                    break;
                }
                let (s, from) = sparse_pos_eval_col(
                    prev, plim, &mut pi, &mut bg, &mut bgp, hay, hw, base, c, raw_nb, nb_alpha,
                );
                cur[clen as usize] = pack_dp(c, s);
                par[row_off.wrapping_add(c) as usize] = from as u16;
                clen = clen.wrapping_add(1);
            }
            off = lb.wrapping_add(32);
        } else {
            if off > 0
                && clen < clim
                && (if nb_alpha {
                    (hw[off as usize] | 32) == nb
                } else {
                    hw[off as usize] == nb
                })
            {
                let (s, from) = sparse_pos_eval_col(
                    prev, plim, &mut pi, &mut bg, &mut bgp, hay, hw, base, off, raw_nb, nb_alpha,
                );
                cur[clen as usize] = pack_dp(off, s);
                par[row_off.wrapping_add(off) as usize] = from as u16;
                clen = clen.wrapping_add(1);
            }
            off = off.wrapping_add(1);
        }
    }
    clen
}

impl Matcher {
    pub(crate) fn dp_positions(
        &mut self,
        needle: &[u8],
        hay: &[u8],
        fold: bool,
        span: Span,
    ) -> Option<i64> {
        let n: u64 = needle.len() as u64;
        let base: u64 = span.first;
        let w: u64 = span.last.wrapping_sub(base).wrapping_add(1);
        if w == n {
            self.found.clear();
            for c in 0..n {
                self.found.push(base.wrapping_add(c));
            }
            return Some(contiguous_score(needle, hay, base, fold));
        }
        self.ensure_parents(w, n);
        let ra = &mut self.row_a[..w as usize];
        let rb = &mut self.row_b[..w as usize];
        let bon = &mut self.bonus[..w as usize];
        let par = &mut self.parents[..n.wrapping_mul(w) as usize];
        let hw = &hay[base as usize..base.wrapping_add(w) as usize];
        let min_end: u64 = span.hi.wrapping_sub(1).wrapping_sub(base);
        let mut end: u64 = min_end;
        let mut top: i32 = UNREACHABLE_DP;
        if w >= 16 {
            let lo_rel: u64 = span.lo.wrapping_sub(base);
            let mut plen: u64 = 0;
            let mut prev_in_a: bool = true;
            let mut switched: bool = false;
            let mut start_dense: u64 = 1;
            if w <= 64 {
                let hi_mask0: u64 = hi_mask_64(lo_rel);
                let r0: u8 = needle[0];
                let l0: u8 = r0 | 32;
                let a0: bool = fold && is_lower(l0);
                if w >= 32 {
                    let shift: u64 = w.wrapping_sub(32);
                    let v0 = U8x32::load(hw, 0);
                    let v1 = U8x32::load(hw, shift as usize);
                    let v0l = v0 | U8x32::splat(32u8);
                    let v1l = v1 | U8x32::splat(32u8);
                    plen = dp_init_row0_mask(
                        ra,
                        hay,
                        hw,
                        base,
                        r0,
                        a0,
                        mask32_pre(v0, v1, v0l, v1l, shift, r0, l0, a0) & hi_mask0,
                    );
                    if plen == 0 {
                        return None;
                    }
                    for i in 1u64..n {
                        let first_prev: u64 = unpack_pos(if prev_in_a { ra[0] } else { rb[0] });
                        let range_m: u64 = sparse_range_mask(first_prev, i, n, w, min_end);
                        if range_m == 0 {
                            return None;
                        }
                        let raw_nb: u8 = needle[i as usize];
                        let lo_nb: u8 = raw_nb | 32;
                        let nb_alpha: bool = fold && is_lower(lo_nb);
                        let mi: u64 =
                            mask32_pre(v0, v1, v0l, v1l, shift, raw_nb, lo_nb, nb_alpha) & range_m;
                        if mi == 0 {
                            return None;
                        }
                        if prev_in_a {
                            plen = sparse_pos_row_mask(
                                ra,
                                plen,
                                rb,
                                par,
                                i.wrapping_mul(w),
                                hay,
                                hw,
                                base,
                                raw_nb,
                                nb_alpha,
                                mi,
                            );
                            prev_in_a = false;
                        } else {
                            plen = sparse_pos_row_mask(
                                rb,
                                plen,
                                ra,
                                par,
                                i.wrapping_mul(w),
                                hay,
                                hw,
                                base,
                                raw_nb,
                                nb_alpha,
                                mi,
                            );
                            prev_in_a = true;
                        }
                    }
                } else {
                    let shift: u64 = w.wrapping_sub(16);
                    let v0 = U8x16::load(hw, 0);
                    let v1 = U8x16::load(hw, shift as usize);
                    let v0l = v0 | U8x16::splat(32u8);
                    let v1l = v1 | U8x16::splat(32u8);
                    plen = dp_init_row0_mask(
                        ra,
                        hay,
                        hw,
                        base,
                        r0,
                        a0,
                        mask16_pre(v0, v1, v0l, v1l, shift, r0, l0, a0) & hi_mask0,
                    );
                    if plen == 0 {
                        return None;
                    }
                    for i in 1u64..n {
                        let first_prev: u64 = unpack_pos(if prev_in_a { ra[0] } else { rb[0] });
                        let range_m: u64 = sparse_range_mask(first_prev, i, n, w, min_end);
                        if range_m == 0 {
                            return None;
                        }
                        let raw_nb: u8 = needle[i as usize];
                        let lo_nb: u8 = raw_nb | 32;
                        let nb_alpha: bool = fold && is_lower(lo_nb);
                        let mi: u64 =
                            mask16_pre(v0, v1, v0l, v1l, shift, raw_nb, lo_nb, nb_alpha) & range_m;
                        if mi == 0 {
                            return None;
                        }
                        if prev_in_a {
                            plen = sparse_pos_row_mask(
                                ra,
                                plen,
                                rb,
                                par,
                                i.wrapping_mul(w),
                                hay,
                                hw,
                                base,
                                raw_nb,
                                nb_alpha,
                                mi,
                            );
                            prev_in_a = false;
                        } else {
                            plen = sparse_pos_row_mask(
                                rb,
                                plen,
                                ra,
                                par,
                                i.wrapping_mul(w),
                                hay,
                                hw,
                                base,
                                raw_nb,
                                nb_alpha,
                                mi,
                            );
                            prev_in_a = true;
                        }
                    }
                }
            } else {
                plen = sparse_init_row0_scan(
                    ra,
                    hay,
                    hw,
                    base,
                    lo_rel.wrapping_add(1),
                    needle[0],
                    fold,
                );
                if plen == 0 {
                    return None;
                }
                let mut i: u64 = 1;
                while i < n {
                    if plen.wrapping_mul(4) > w {
                        if prev_in_a {
                            sparse_to_dense(ra, plen, rb, w);
                            prev_in_a = false;
                        } else {
                            sparse_to_dense(rb, plen, ra, w);
                            prev_in_a = true;
                        }
                        fill_bonus_simd(bon, hay, hw, base, w, 0);
                        start_dense = i;
                        switched = true;
                        break;
                    }
                    let first_prev: u64 = unpack_pos(if prev_in_a { ra[0] } else { rb[0] });
                    let mut start_c: u64 = first_prev.wrapping_add(1);
                    let end_c: u64 = w.wrapping_sub(n.wrapping_sub(i)).wrapping_add(1);
                    if i.wrapping_add(1) == n && min_end > start_c {
                        start_c = min_end;
                    }
                    if start_c >= end_c {
                        return None;
                    }
                    let raw_nb: u8 = needle[i as usize];
                    let lo_nb: u8 = raw_nb | 32;
                    let nb_alpha: bool = fold && is_lower(lo_nb);
                    let nb: u8 = if nb_alpha { lo_nb } else { raw_nb };
                    if prev_in_a {
                        plen = sparse_pos_row_scan(
                            ra,
                            plen,
                            rb,
                            par,
                            i.wrapping_mul(w),
                            hay,
                            hw,
                            base,
                            start_c,
                            end_c,
                            raw_nb,
                            nb,
                            nb_alpha,
                        );
                        prev_in_a = false;
                    } else {
                        plen = sparse_pos_row_scan(
                            rb,
                            plen,
                            ra,
                            par,
                            i.wrapping_mul(w),
                            hay,
                            hw,
                            base,
                            start_c,
                            end_c,
                            raw_nb,
                            nb,
                            nb_alpha,
                        );
                        prev_in_a = true;
                    }
                    if plen == 0 {
                        return None;
                    }
                    i = i.wrapping_add(1);
                }
            }
            if !switched {
                if prev_in_a {
                    for k in 0u64..plen {
                        let pk: i32 = ra[k as usize];
                        let s: i32 = unpack_score(pk);
                        if s > top {
                            top = s;
                            end = unpack_pos(pk);
                        }
                    }
                } else {
                    for k in 0u64..plen {
                        let pk: i32 = rb[k as usize];
                        let s: i32 = unpack_score(pk);
                        if s > top {
                            top = s;
                            end = unpack_pos(pk);
                        }
                    }
                }
            } else {
                for i in start_dense..n {
                    let last_rel: u64 = w.wrapping_sub(n.wrapping_sub(i));
                    let raw_nb: u8 = needle[i as usize];
                    let lo_nb: u8 = raw_nb | 32;
                    let nb_alpha: bool = fold && is_lower(lo_nb);
                    let nb: u8 = if nb_alpha { lo_nb } else { raw_nb };
                    if prev_in_a {
                        dp_pos_row(
                            ra,
                            rb,
                            bon,
                            par,
                            hw,
                            i,
                            last_rel,
                            i.wrapping_mul(w),
                            raw_nb,
                            nb,
                            nb_alpha,
                        );
                        prev_in_a = false;
                    } else {
                        dp_pos_row(
                            rb,
                            ra,
                            bon,
                            par,
                            hw,
                            i,
                            last_rel,
                            i.wrapping_mul(w),
                            raw_nb,
                            nb,
                            nb_alpha,
                        );
                        prev_in_a = true;
                    }
                }
                if prev_in_a {
                    for c in min_end..w {
                        let s: i32 = ra[c as usize];
                        if s > top {
                            top = s;
                            end = c;
                        }
                    }
                } else {
                    for c in min_end..w {
                        let s: i32 = rb[c as usize];
                        if s > top {
                            top = s;
                            end = c;
                        }
                    }
                }
            }
        } else {
            init_row0_slices(
                ra,
                bon,
                needle[0],
                hay,
                base,
                w,
                span.lo.wrapping_sub(base),
                fold,
                0,
            );
            for i in 1u64..n {
                let last_rel: u64 = w.wrapping_sub(n.wrapping_sub(i));
                let raw_nb: u8 = needle[i as usize];
                let lo_nb: u8 = raw_nb | 32;
                let nb_alpha: bool = fold && is_lower(lo_nb);
                let nb: u8 = if nb_alpha { lo_nb } else { raw_nb };
                if (i & 1) == 1 {
                    dp_pos_row(
                        ra,
                        rb,
                        bon,
                        par,
                        hw,
                        i,
                        last_rel,
                        i.wrapping_mul(w),
                        raw_nb,
                        nb,
                        nb_alpha,
                    );
                } else {
                    dp_pos_row(
                        rb,
                        ra,
                        bon,
                        par,
                        hw,
                        i,
                        last_rel,
                        i.wrapping_mul(w),
                        raw_nb,
                        nb,
                        nb_alpha,
                    );
                }
            }
            if (n.wrapping_sub(1) & 1) == 0 {
                for c in min_end..w {
                    let s: i32 = ra[c as usize];
                    if s > top {
                        top = s;
                        end = c;
                    }
                }
            } else {
                for c in min_end..w {
                    let s: i32 = rb[c as usize];
                    if s > top {
                        top = s;
                        end = c;
                    }
                }
            }
        }
        if top <= REACH_CUT_DP {
            return None;
        }
        self.found.clear();
        self.found.push(base.wrapping_add(end));
        let mut here: u64 = end;
        let mut i: u64 = n.wrapping_sub(1);
        while i > 0 {
            let p: u64 = par[i.wrapping_mul(w).wrapping_add(here) as usize] as u64;
            self.found.push(base.wrapping_add(p));
            here = p;
            i = i.wrapping_sub(1);
        }
        self.found.reverse();
        Some(top as i64)
    }
}

impl Matcher {
    #[cold]
    pub(crate) fn greedy_from(
        &mut self,
        needle: &[u8],
        hay: &[u8],
        fold: bool,
        start: u64,
        mode: MatchTrace,
    ) -> Option<i64> {
        let want: bool = matches!(mode, MatchTrace::Positions);
        let n: u64 = needle.len() as u64;
        if want {
            self.found.clear();
        }
        let mut score: i64 = 0;
        let mut taken: u64 = 0;
        let mut prev: u64 = 0;
        for j in start..hay.len() as u64 {
            if taken >= n {
                break;
            } else if bytes_eq(needle[taken as usize], hay[j as usize], fold) {
                let cpen: i64 = if fold && hay[j as usize] != needle[taken as usize] {
                    PENALTY_CASE
                } else {
                    0
                };
                score = score.wrapping_add(SCORE_MATCH).wrapping_sub(cpen);
                if taken == 0 {
                    score = score.wrapping_add(boundary_bonus(hay, j));
                } else {
                    let gap: u64 = j.wrapping_sub(prev).wrapping_sub(1);
                    if gap == 0 {
                        score = score.wrapping_add(BONUS_CONSECUTIVE);
                    } else {
                        score = score.wrapping_add(boundary_bonus(hay, j)).wrapping_sub(
                            PENALTY_GAP_START.wrapping_add(
                                PENALTY_GAP_EXT.wrapping_mul(gap.wrapping_sub(1) as i64),
                            ),
                        );
                    }
                }
                prev = j;
                taken = taken.wrapping_add(1);
                if want {
                    self.found.push(j);
                }
            }
        }
        if taken < n { None } else { Some(score) }
    }
}

impl Matcher {
    /// Linear fallback past the matrix caps: evaluates both earliest start (`span.first`) and latest
    /// start (`span.lo`) and picks the higher score (earliest on tie), so an early contiguous hit on
    /// a 100 KB line is never buried by a scattered tail match.
    #[cold]
    pub(crate) fn greedy(
        &mut self,
        needle: &[u8],
        hay: &[u8],
        fold: bool,
        span: Span,
        mode: MatchTrace,
    ) -> Option<i64> {
        let sf: i64 = self.greedy_from(needle, hay, fold, span.first, MatchTrace::ScoreOnly)?;
        if span.lo > span.first {
            if let Some(sl) = self.greedy_from(needle, hay, fold, span.lo, MatchTrace::ScoreOnly)
                && sl > sf
            {
                return if matches!(mode, MatchTrace::Positions) {
                    self.greedy_from(needle, hay, fold, span.lo, MatchTrace::Positions)
                } else {
                    Some(sl)
                };
            }
        }
        if matches!(mode, MatchTrace::Positions) {
            self.greedy_from(needle, hay, fold, span.first, MatchTrace::Positions)
        } else {
            Some(sf)
        }
    }
}

pub(crate) fn push_byte_range(out: &mut Vec<u64>, from: u64, to: u64) {
    for b in from..to {
        out.push(b);
    }
}

/// Returns the start byte (in `[min_pos, pos)`) of the UTF-8 or raw-byte unit ending at `pos`,
/// matching forward `decode_utf8_unit` without allocating.
#[inline]
pub(crate) fn decode_utf8_prev(s: &[u8], min_pos: u64, pos: u64) -> u64 {
    let avail: u64 = pos.wrapping_sub(min_pos);
    let max_d: u64 = if avail > 4 { 4 } else { avail };
    let mut d: u64 = max_d;
    while d >= 2 {
        let st: u64 = pos.wrapping_sub(d);
        if decode_utf8_unit(s, st).len == d {
            return st;
        }
        d = d.wrapping_sub(1);
    }
    pos.wrapping_sub(1)
}

impl Matcher {
    /// Streams a single greedy Unicode-scalar match directly from `needle` against
    /// `hay[start_byte..hay_end)` without populating the matcher's DP or needle scratch vectors.
    #[cold]
    pub(crate) fn unicode_greedy_from(
        &mut self,
        needle: &[u8],
        hay: &[u8],
        hay_end: u64,
        fold: bool,
        start_byte: u64,
        mode: MatchTrace,
    ) -> Option<i64> {
        let want: bool = matches!(mode, MatchTrace::Positions);
        if want {
            self.found.clear();
        }
        if needle.is_empty() {
            return Some(0);
        }
        let mut score: i64 = 0;
        let mut first_match: bool = true;
        let mut prev_end: u64 = 0;
        let mut prev_u: u32 = 0;
        let mut has_prev: bool = false;
        let mut np: u64 = 0;
        let mut nu: Unit = decode_utf8_unit(needle, 0);
        let mut nf: u32 = if fold { fold_unit(nu.code) } else { nu.code };
        let mut hp: u64 = start_byte;
        while hp < hay_end {
            let hu: Unit = decode_utf8_unit(hay, hp);
            let hc: u32 = if fold { fold_unit(hu.code) } else { hu.code };
            if hc == nf {
                score += unit_base_score(nu.len, fold, hu.code == nu.code);
                let end: u64 = hp + hu.len;
                if first_match {
                    score += if has_prev {
                        boundary_after_unit(prev_u, hu.code)
                    } else {
                        boundary_bonus_utf8(hay, hp)
                    };
                    first_match = false;
                } else {
                    let gap: u64 = hp - prev_end;
                    if gap == 0 {
                        score += BONUS_CONSECUTIVE;
                    } else {
                        let bon: i64 = if has_prev {
                            boundary_after_unit(prev_u, hu.code)
                        } else {
                            boundary_bonus_utf8(hay, hp)
                        };
                        score += bon - (PENALTY_GAP_START + PENALTY_GAP_EXT * (gap - 1) as i64);
                    }
                }
                prev_end = end;
                if want {
                    push_byte_range(&mut self.found, hp, end);
                }
                np += nu.len;
                if np >= needle.len() as u64 {
                    return Some(score);
                }
                nu = decode_utf8_unit(needle, np);
                nf = if fold { fold_unit(nu.code) } else { nu.code };
            }
            prev_u = hu.code;
            has_prev = true;
            hp += hu.len;
        }
        None
    }
}

impl Matcher {
    /// Two-start streaming greedy Unicode fallback used whenever `needle` exceeds `MAX_DP_NEEDLE`
    /// or the tight haystack window exceeds `MAX_DP_HAYSTACK`. Keeps all decode scratch bounded.
    #[cold]
    pub(crate) fn score_unicode_greedy(
        &mut self,
        needle: &[u8],
        hay: &[u8],
        fold: bool,
        first_byte: u64,
        last_end: u64,
        mode: MatchTrace,
    ) -> Option<i64> {
        let trace: bool = matches!(mode, MatchTrace::Positions);
        let mut npos: u64 = needle.len() as u64;
        let mut nst: u64 = decode_utf8_prev(needle, 0, npos);
        let mut nlu: Unit = decode_utf8_unit(needle, nst);
        let mut want: u32 = if fold { fold_unit(nlu.code) } else { nlu.code };
        let mut bpos: u64 = last_end;
        let mut lo_byte: u64 = first_byte;
        while bpos > first_byte {
            let st: u64 = decode_utf8_prev(hay, first_byte, bpos);
            let hu: Unit = decode_utf8_unit(hay, st);
            let hc: u32 = if fold { fold_unit(hu.code) } else { hu.code };
            if hc == want {
                npos = nst;
                if npos == 0 {
                    lo_byte = st;
                    break;
                }
                nst = decode_utf8_prev(needle, 0, npos);
                nlu = decode_utf8_unit(needle, nst);
                want = if fold { fold_unit(nlu.code) } else { nlu.code };
            }
            bpos = st;
        }
        let sf: i64 = self.unicode_greedy_from(
            needle,
            hay,
            last_end,
            fold,
            first_byte,
            MatchTrace::ScoreOnly,
        )?;
        if lo_byte > first_byte {
            if let Some(sl) = self.unicode_greedy_from(
                needle,
                hay,
                last_end,
                fold,
                lo_byte,
                MatchTrace::ScoreOnly,
            ) && sl > sf
            {
                return if trace {
                    self.unicode_greedy_from(
                        needle,
                        hay,
                        last_end,
                        fold,
                        lo_byte,
                        MatchTrace::Positions,
                    )
                } else {
                    Some(sl)
                };
            }
        }
        if trace {
            self.unicode_greedy_from(
                needle,
                hay,
                last_end,
                fold,
                first_byte,
                MatchTrace::Positions,
            )
        } else {
            Some(sf)
        }
    }
}

impl Matcher {
    /// Full UTF-8 scalar Smith-Waterman DP (with exact byte-width gap penalties) and simple Unicode
    /// case folding. Only entered when `needle` holds a non-ASCII byte or when folding `s`/`k` against
    /// a non-ASCII haystack (`ſ`/`K`). Needle and haystack scratch buffers never exceed `MAX_DP_NEEDLE`
    /// and `MAX_DP_HAYSTACK`.
    #[cold]
    pub(crate) fn score_unicode(
        &mut self,
        needle: &[u8],
        hay: &[u8],
        fold: bool,
        mode: MatchTrace,
    ) -> Option<i64> {
        let first_byte: u64 = forward_scan_unicode(needle, hay, fold)?;
        self.score_unicode_from(needle, hay, fold, mode, first_byte)
    }
}

impl Matcher {
    pub(crate) fn score_unicode_from(
        &mut self,
        needle: &[u8],
        hay: &[u8],
        fold: bool,
        mode: MatchTrace,
        first_byte: u64,
    ) -> Option<i64> {
        let trace: bool = matches!(mode, MatchTrace::Positions);
        self.u_nr.clear();
        self.u_nf.clear();
        self.u_nw.clear();
        let mut np: u64 = 0;
        let mut nn: u64 = 0;
        while np < needle.len() as u64 && nn < MAX_DP_NEEDLE {
            let nu: Unit = decode_utf8_unit(needle, np);
            self.u_nr.push(nu.code);
            self.u_nf
                .push(if fold { fold_unit(nu.code) } else { nu.code });
            self.u_nw.push(nu.len as u8);
            np += nu.len;
            nn += 1;
        }
        if np < needle.len() as u64 {
            let lst: u64 = decode_utf8_prev(needle, 0, needle.len() as u64);
            let lu: Unit = decode_utf8_unit(needle, lst);
            let nf_last: u32 = if fold { fold_unit(lu.code) } else { lu.code };
            let mut hp: u64 = first_byte;
            let mut last_end: u64 = first_byte;
            while hp < hay.len() as u64 {
                let hu: Unit = decode_utf8_unit(hay, hp);
                let hc: u32 = if fold { fold_unit(hu.code) } else { hu.code };
                if hc == nf_last {
                    last_end = hp + hu.len;
                }
                hp += hu.len;
            }
            return self.score_unicode_greedy(needle, hay, fold, first_byte, last_end, mode);
        }
        if nn == 1 {
            let nr0: u32 = self.u_nr[0];
            let nf0: u32 = self.u_nf[0];
            let nw0: u64 = self.u_nw[0] as u64;
            let mut best_s: i64 = UNREACHABLE;
            let mut best_from: u64 = 0;
            let mut best_to: u64 = 0;
            let mut hp: u64 = first_byte;
            let mut prev_u: u32 = 0;
            let mut has_prev: bool = false;
            while hp < hay.len() as u64 {
                let hu: Unit = decode_utf8_unit(hay, hp);
                let hc: u32 = if fold { fold_unit(hu.code) } else { hu.code };
                if hc == nf0 {
                    let bon: i64 = if has_prev {
                        boundary_after_unit(prev_u, hu.code)
                    } else {
                        boundary_bonus_utf8(hay, hp)
                    };
                    let sc: i64 = unit_base_score(nw0, fold, hu.code == nr0) + bon;
                    if sc > best_s {
                        best_s = sc;
                        best_from = hp;
                        best_to = hp + hu.len;
                    }
                }
                prev_u = hu.code;
                has_prev = true;
                hp += hu.len;
            }
            if best_s <= REACH_CUT {
                return None;
            }
            if trace {
                self.found.clear();
                push_byte_range(&mut self.found, best_from, best_to);
            }
            return Some(best_s);
        }
        // Pass 1 (streaming, zero scratch growth): verify subsequence membership and locate the
        // tight window `[first_byte, last_end)` plus its earliest-end unit count `hi_s`.
        let mut hp: u64 = first_byte;
        let mut fk: u64 = 0;
        let mut hi_s: u64 = 0;
        let mut seen_u: u64 = 0;
        let mut last_end: u64 = first_byte;
        let mut w: u64 = 0;
        let nf_last: u32 = self.u_nf[(nn - 1) as usize];
        while hp < hay.len() as u64 {
            let hu: Unit = decode_utf8_unit(hay, hp);
            let hc: u32 = if fold { fold_unit(hu.code) } else { hu.code };
            seen_u += 1;
            if fk < nn && hc == self.u_nf[fk as usize] {
                fk += 1;
                if fk == nn {
                    hi_s = seen_u;
                }
            }
            if hc == nf_last {
                last_end = hp + hu.len;
                w = seen_u;
            }
            hp += hu.len;
        }
        if fk < nn {
            return None;
        }
        if w > MAX_DP_HAYSTACK {
            return self.score_unicode_greedy(needle, hay, fold, first_byte, last_end, mode);
        }
        // Populate scratch strictly over the bounded DP window (`w <= MAX_DP_HAYSTACK`).
        self.u_hr.clear();
        self.u_hf.clear();
        self.u_hoff.clear();
        self.u_hend.clear();
        let mut pp: u64 = first_byte;
        while pp < last_end {
            let hu: Unit = decode_utf8_unit(hay, pp);
            let hc: u32 = if fold { fold_unit(hu.code) } else { hu.code };
            self.u_hr.push(hu.code);
            self.u_hf.push(hc);
            self.u_hoff.push(pp);
            self.u_hend.push(pp + hu.len);
            pp += hu.len;
        }
        let mut left: u64 = nn;
        let mut back: u64 = w;
        while back > 0 {
            back -= 1;
            if self.u_hf[back as usize] == self.u_nf[(left - 1) as usize] {
                left -= 1;
                if left == 0 {
                    break;
                }
            }
        }
        let lo_s: u64 = back;
        if trace {
            self.ensure_parents(w, nn);
        } else {
            self.ensure_score(w);
        }
        let ra_s = &mut self.row_a[..w as usize];
        let rb_s = &mut self.row_b[..w as usize];
        let bon_s = &mut self.bonus[..w as usize];
        let par_len: u64 = if trace { nn * w } else { 0 };
        let par_s = &mut self.parents[..par_len as usize];
        let u_hr = &self.u_hr[..];
        let u_hf = &self.u_hf[..];
        let u_hoff = &self.u_hoff[..];
        let b0: i32 = boundary_bonus_utf8(hay, u_hoff[0]) as i32;
        bon_s[0] = b0 as u8;
        let nr0: u32 = self.u_nr[0];
        let nf0: u32 = self.u_nf[0];
        let nw0: u64 = self.u_nw[0] as u64;
        ra_s[0] = if u_hf[0] == nf0 {
            unit_base_score(nw0, fold, u_hr[0] == nr0) as i32 + b0
        } else {
            UNREACHABLE_DP
        };
        let wlim: u64 = if w <= u_hr.len() as u64
            && w <= u_hf.len() as u64
            && w <= bon_s.len() as u64
            && w <= ra_s.len() as u64
            && w <= rb_s.len() as u64
            && w <= u_hoff.len() as u64
        {
            w
        } else {
            0
        };
        for c in 1u64..wlim {
            let bon: i32 = boundary_after_unit(u_hr[(c - 1) as usize], u_hr[c as usize]) as i32;
            bon_s[c as usize] = bon as u8;
            let hit: bool = c <= lo_s && u_hf[c as usize] == nf0;
            ra_s[c as usize] = if hit {
                unit_base_score(nw0, fold, u_hr[c as usize] == nr0) as i32 + bon
            } else {
                UNREACHABLE_DP
            };
        }
        for i in 1u64..nn {
            let use_ab: bool = (i & 1) == 1;
            let last_rel: u64 = w - (nn - i);
            let nri: u32 = self.u_nr[i as usize];
            let nfi: u32 = self.u_nf[i as usize];
            let nwi: u64 = self.u_nw[i as usize] as u64;
            let row_off: u64 = if trace { i * w } else { 0 };
            let val_i: i32 = if u_hf[i as usize] == nfi {
                let p: i32 = if use_ab {
                    ra_s[(i - 1) as usize]
                } else {
                    rb_s[(i - 1) as usize]
                };
                if p > REACH_CUT_DP {
                    if trace {
                        par_s[(row_off + i) as usize] = (i - 1) as u16;
                    }
                    p + BONUS_CONSECUTIVE_DP
                        + unit_base_score(nwi, fold, u_hr[i as usize] == nri) as i32
                } else {
                    UNREACHABLE_DP
                }
            } else {
                UNREACHABLE_DP
            };
            if use_ab {
                rb_s[i as usize] = val_i;
            } else {
                ra_s[i as usize] = val_i;
            }
            let mut run_v: i32 = UNREACHABLE_DP;
            let mut run_a: u64 = 0;
            let cend: u64 = if last_rel + 1 <= wlim {
                last_rel + 1
            } else {
                0
            };
            // The row before and this one, picked once for the row.
            let (prev, cur) = if use_ab {
                (&ra_s[..wlim as usize], &mut rb_s[..wlim as usize])
            } else {
                (&rb_s[..wlim as usize], &mut ra_s[..wlim as usize])
            };
            for c in (i + 1)..cend.min(wlim) {
                let k: u64 = c - 2;
                let step_bytes: i32 = (u_hoff[c as usize] - u_hoff[(c - 1) as usize]) as i32;
                let pk: i32 = prev[k as usize];
                let (rv, ra) = dp_step_run(run_v, run_a, pk, k, step_bytes, trace);
                run_v = rv;
                run_a = ra;
                let val_c: i32 = if u_hf[c as usize] == nfi {
                    let pd: i32 = prev[(c - 1) as usize];
                    let (best, from) =
                        dp_pick_pred(pd, c - 1, run_v, run_a, bon_s[c as usize] as i32, trace);
                    if best > REACH_CUT_DP {
                        if trace {
                            par_s[(row_off + c) as usize] = from as u16;
                        }
                        best + unit_base_score(nwi, fold, u_hr[c as usize] == nri) as i32
                    } else {
                        UNREACHABLE_DP
                    }
                } else {
                    UNREACHABLE_DP
                };
                cur[c as usize] = val_c;
            }
        }
        let min_end_u: u64 = hi_s - 1;
        let mut end_s: u64 = min_end_u;
        let mut top_i32: i32 = UNREACHABLE_DP;
        if ((nn - 1) & 1) == 0 {
            for c in min_end_u..wlim {
                let s: i32 = ra_s[c as usize];
                if s > top_i32 {
                    top_i32 = s;
                    if trace {
                        end_s = c;
                    }
                }
            }
        } else {
            for c in min_end_u..wlim {
                let s: i32 = rb_s[c as usize];
                if s > top_i32 {
                    top_i32 = s;
                    if trace {
                        end_s = c;
                    }
                }
            }
        }
        if top_i32 <= REACH_CUT_DP {
            return None;
        }
        let top: i64 = top_i32 as i64;
        if trace {
            self.found.clear();
            let mut here: u64 = end_s;
            let mut i: u64 = nn - 1;
            loop {
                let mut b: u64 = self.u_hend[here as usize];
                let off: u64 = self.u_hoff[here as usize];
                while b > off {
                    b -= 1;
                    self.found.push(b);
                }
                if i == 0 {
                    break;
                }
                here = self.parents[(i * w + here) as usize] as u64;
                i -= 1;
            }
            self.found.reverse();
        }
        Some(top)
    }
}

#[inline(always)]
pub(crate) fn mask32_byte(v0: U8x32, v1: U8x32, shift: u64, raw: u8, fold: bool) -> (u64, bool) {
    let lo: u8 = raw | 32;
    let alpha: bool = fold && is_lower(lo);
    let m: u64 = if alpha {
        (v0 | U8x32::splat(32u8)).eq(U8x32::splat(lo)).bitmask() as u64
            | ((v1 | U8x32::splat(32u8)).eq(U8x32::splat(lo)).bitmask() as u64)
                .wrapping_shl(shift as u32)
    } else {
        v0.eq(U8x32::splat(raw)).bitmask() as u64
            | (v1.eq(U8x32::splat(raw)).bitmask() as u64).wrapping_shl(shift as u32)
    };
    (m, alpha)
}

#[inline(always)]
pub(crate) fn mask16_byte(v0: U8x16, v1: U8x16, shift: u64, raw: u8, fold: bool) -> (u64, bool) {
    let lo: u8 = raw | 32;
    let alpha: bool = fold && is_lower(lo);
    let m: u64 = if alpha {
        (v0 | U8x16::splat(32u8)).eq(U8x16::splat(lo)).bitmask() as u64
            | ((v1 | U8x16::splat(32u8)).eq(U8x16::splat(lo)).bitmask() as u64)
                .wrapping_shl(shift as u32)
    } else {
        v0.eq(U8x16::splat(raw)).bitmask() as u64
            | (v1.eq(U8x16::splat(raw)).bitmask() as u64).wrapping_shl(shift as u32)
    };
    (m, alpha)
}

pub(crate) const MASK_CACHE_MAX: u64 = 32;

#[inline(always)]
pub(crate) fn needle_bytes_match(m: &Matcher, needle: &[u8], n: u64) -> bool {
    if n < 8 {
        if n >= 4 {
            return load_u32_le(needle, 0) as u64 == (m.nc_w0 & 0xFFFF_FFFF)
                && load_u32_le(needle, n.wrapping_sub(4)) as u64 == (m.nc_w0 >> 32u64);
        }
        return needle[0] == m.nc_raw[0]
            && needle[1] == m.nc_raw[1]
            && (n == 2 || needle[2] == m.nc_raw[2]);
    }
    if n <= 16 {
        return load_u64_le(needle, 0) == m.nc_w0
            && load_u64_le(needle, n.wrapping_sub(8)) == m.nc_w1;
    }
    load_u64_le(needle, 0) == m.nc_w0
        && load_u64_le(needle, 8) == m.nc_w1
        && load_u64_le(needle, n.wrapping_sub(16)) == m.nc_w2
        && load_u64_le(needle, n.wrapping_sub(8)) == m.nc_w3
}

#[inline(always)]
pub(crate) fn needle_cache_hit(m: &Matcher, needle: &[u8], fold: bool) -> bool {
    let n: u64 = needle.len() as u64;
    m.nc_tag == (n as u8 | (if fold { 128 } else { 0 })) && needle_bytes_match(m, needle, n)
}

#[cold]
pub(crate) fn fill_needle_cache_free(m: &mut Matcher, needle: &[u8], fold: bool) {
    m.fill_needle_cache(needle, fold);
}

impl Matcher {
    #[cold]
    pub(crate) fn fill_needle_cache(&mut self, needle: &[u8], fold: bool) {
        let n: u64 = needle.len() as u64;
        let mut flags: u8 = 0;
        let mut alpha: u32 = 0;
        let mut p1: u64 = 0;
        let mut r1: u8 = 255;
        let mut p2: u64 = 0;
        let mut r2: u8 = 255;
        for k in 0u64..n {
            let raw: u8 = needle[k as usize];
            self.nc_raw[k as usize] = raw;
            if raw >= 128 {
                flags |= 1;
                self.nc_lo[k as usize] = raw;
            } else {
                if is_upper(raw) {
                    flags |= 2;
                }
                let lo: u8 = raw | 32;
                let is_a: bool = fold && is_lower(lo);
                if is_a {
                    alpha |= 1u32.wrapping_shl(k as u32);
                }
                let want: u8 = if is_a { lo } else { raw };
                self.nc_lo[k as usize] = want;
                let is_sk: bool = is_a && is_ascii_sk_lower(lo);
                if is_sk {
                    flags |= 4;
                }
                let rk: u8 = if is_sk {
                    200u8.wrapping_add(byte_skip_rank(lo, CaseFold::Fold))
                } else {
                    byte_skip_rank(
                        want,
                        if is_a {
                            CaseFold::Fold
                        } else {
                            CaseFold::Sensitive
                        },
                    )
                };
                if rk < r1 {
                    if p1 == 0 && r1 == 255 {
                    } else if want != self.nc_lo[p1 as usize] {
                        r2 = r1;
                        p2 = p1;
                    }
                    r1 = rk;
                    p1 = k;
                } else if want != self.nc_lo[p1 as usize] && rk < r2 {
                    r2 = rk;
                    p2 = k;
                }
            }
        }
        if (flags & 1) != 0 {
            if (flags & 2) == 0 && has_upper_unicode(needle) {
                flags |= 2;
            }
            if requires_non_ascii(
                needle,
                if fold {
                    CaseFold::Fold
                } else {
                    CaseFold::Sensitive
                },
            ) {
                flags |= 8;
            }
        }
        if n > 16 {
            self.nc_w0 = load_u64_le(needle, 0);
            self.nc_w1 = load_u64_le(needle, 8);
            self.nc_w2 = load_u64_le(needle, n.wrapping_sub(16));
            self.nc_w3 = load_u64_le(needle, n.wrapping_sub(8));
        } else if n >= 8 {
            self.nc_w0 = load_u64_le(needle, 0);
            self.nc_w1 = load_u64_le(needle, n.wrapping_sub(8));
        } else if n >= 4 {
            self.nc_w0 = load_u32_le(needle, 0) as u64
                | ((load_u32_le(needle, n.wrapping_sub(4)) as u64) << 32u64);
        }
        self.nc_tag = n as u8 | (if fold { 128 } else { 0 });
        self.nc_flags = flags;
        self.nc_alpha = alpha;
        self.nc_probe = p1 as u8;
        self.nc_probe2 = if r2 < 255 { p2 as u8 } else { p1 as u8 };
        self.nc_probe_b = self.nc_lo[p1 as usize];
        self.nc_probe_a = (alpha & 1u32.wrapping_shl(p1 as u32)) != 0;
    }
}

impl Matcher {
    /// Sparse Gotoh DP over `m.nc_masks[0..n]` (`2 <= n <= MASK_CACHE_MAX`, `hay.len <= 64`).
    /// When `trace` is true, writes matched byte offsets into `m.nc_masks[0..n]`.
    pub(crate) fn dp_masks_64(
        &mut self,
        needle: &[u8],
        hay: &[u8],
        fold: bool,
        first: u64,
        hi: u64,
        trace: bool,
    ) -> Option<i64> {
        let n: u64 = needle.len() as u64;
        if n == 0 || n > MASK_CACHE_MAX || hi > hay.len() as u64 {
            return None;
        }
        let base0: u64 = hi.wrapping_sub(n);
        if first > 0 || base0 >= 2 || base0 == 0 {
            let bon0: i64 = boundary_bonus(hay, base0);
            if bon0 >= BONUS_PATH && region_eq(needle, hay, base0, false) {
                if trace {
                    for c in 0u64..n {
                        self.nc_masks[c as usize] = base0.wrapping_add(c);
                    }
                }
                return Some(
                    SCORE_MATCH
                        .wrapping_mul(n as i64)
                        .wrapping_add(BONUS_CONSECUTIVE.wrapping_mul(n.wrapping_sub(1) as i64))
                        .wrapping_add(bon0),
                );
            }
        }
        let mut rem: u64 = u64::MAX;
        let mut left: u64 = n;
        let mut last: u64 = 0;
        while left > 0 {
            left = left.wrapping_sub(1);
            let mk: u64 = self.nc_masks[left as usize] & rem;
            let pos: u64 = 63u64.wrapping_sub(mk.leading_zeros() as u64);
            self.nc_masks[left as usize] = mk;
            if left.wrapping_add(1) == n {
                last = pos;
            }
            if pos == 0 {
                break;
            }
            rem = 1u64.wrapping_shl(pos as u32).wrapping_sub(1);
        }
        let w: u64 = last.wrapping_sub(first).wrapping_add(1);
        if w == n {
            if trace {
                for c in 0u64..n {
                    self.nc_masks[c as usize] = first.wrapping_add(c);
                }
            }
            return Some(contiguous_score(needle, hay, first, fold));
        }
        if trace {
            self.ensure_parents(w, n);
        } else {
            self.ensure_score(w);
        }
        let ra = &mut self.row_a[..w as usize];
        let rb = &mut self.row_b[..w as usize];
        let hw = &hay[first as usize..first.wrapping_add(w) as usize];
        let ab: u32 = self.nc_alpha;
        let mut plen: u64 = dp_init_row0_mask(
            ra,
            hay,
            hw,
            first,
            needle[0],
            (ab & 1) != 0,
            self.nc_masks[0].wrapping_shr(first as u32),
        );
        if plen == 0 {
            return None;
        }
        if trace {
            let par = &mut self.parents[..n.wrapping_mul(w) as usize];
            for i in 1u64..n {
                let raw_nb: u8 = needle[i as usize];
                let nb_a: bool = (ab & 1u32.wrapping_shl(i as u32)) != 0;
                let mi: u64 = self.nc_masks[i as usize].wrapping_shr(first as u32);
                plen = if (i & 1) == 1 {
                    sparse_pos_row_mask(
                        ra,
                        plen,
                        rb,
                        par,
                        i.wrapping_mul(w),
                        hay,
                        hw,
                        first,
                        raw_nb,
                        nb_a,
                        mi,
                    )
                } else {
                    sparse_pos_row_mask(
                        rb,
                        plen,
                        ra,
                        par,
                        i.wrapping_mul(w),
                        hay,
                        hw,
                        first,
                        raw_nb,
                        nb_a,
                        mi,
                    )
                };
                if plen == 0 {
                    return None;
                }
            }
            let fin = if (n.wrapping_sub(1) & 1) == 0 { ra } else { rb };
            let mut top: i32 = UNREACHABLE_DP;
            let mut end_c: u64 = 0;
            for k in 0u64..plen {
                let pk: i32 = fin[k as usize];
                let s: i32 = unpack_score(pk);
                if s > top {
                    top = s;
                    end_c = unpack_pos(pk);
                }
            }
            if top <= REACH_CUT_DP {
                return None;
            }
            let mut here: u64 = end_c;
            let mut i: u64 = n.wrapping_sub(1);
            loop {
                self.nc_masks[i as usize] = first.wrapping_add(here);
                if i == 0 {
                    break;
                }
                here = par[i.wrapping_mul(w).wrapping_add(here) as usize] as u64;
                i = i.wrapping_sub(1);
            }
            return Some(top as i64);
        }
        for i in 1u64..n {
            let raw_nb: u8 = needle[i as usize];
            let nb_a: bool = (ab & 1u32.wrapping_shl(i as u32)) != 0;
            let mi: u64 = self.nc_masks[i as usize].wrapping_shr(first as u32);
            plen = if (i & 1) == 1 {
                if nb_a {
                    sparse_row_mask(ra, plen, rb, hay, hw, first, raw_nb, true, mi)
                } else {
                    sparse_row_mask(ra, plen, rb, hay, hw, first, 0, false, mi)
                }
            } else if nb_a {
                sparse_row_mask(rb, plen, ra, hay, hw, first, raw_nb, true, mi)
            } else {
                sparse_row_mask(rb, plen, ra, hay, hw, first, 0, false, mi)
            };
            if plen == 0 {
                return None;
            }
        }
        let fin = if (n.wrapping_sub(1) & 1) == 0 { ra } else { rb };
        let mut top: i32 = UNREACHABLE_DP;
        for k in 0u64..plen {
            let s: i32 = unpack_score(fin[k as usize]);
            if s > top {
                top = s;
            }
        }
        if top <= REACH_CUT_DP {
            None
        } else {
            Some(top as i64)
        }
    }
}

#[inline(always)]
pub(crate) fn scan_cached_32_64(
    m: &mut Matcher,
    v0: U8x32,
    v1: U8x32,
    v0l: U8x32,
    v1l: U8x32,
    shift: u64,
    valid: u64,
    n: u64,
    probe: u64,
    pm: u64,
    p_b: u8,
    p_a: bool,
    has_sk: bool,
) -> u64 {
    if pm == 0 {
        return if has_sk
            && p_a
            && is_ascii_sk_lower(p_b)
            && vecs_window_has_non_ascii_64(v0, v1, valid)
        {
            u64::MAX
        } else {
            0
        };
    }
    if has_sk && vecs_window_has_non_ascii_64(v0, v1, valid) {
        return u64::MAX;
    }
    let ab: u32 = m.nc_alpha;
    let mut rem: u64 = valid;
    let mut first: u64 = 0;
    let mut hi: u64 = 0;
    for k in 0u64..n {
        let mk: u64 = if k == probe {
            pm
        } else {
            let kb: u8 = m.nc_lo[k as usize];
            mask32_pre(
                v0,
                v1,
                v0l,
                v1l,
                shift,
                kb,
                kb,
                (ab & 1u32.wrapping_shl(k as u32)) != 0,
            )
        };
        let hits: u64 = rem & mk;
        if hits == 0 {
            return 0;
        }
        m.nc_masks[k as usize] = hits;
        hi = (hits.trailing_zeros() as u64).wrapping_add(1);
        if k == 0 {
            first = hi.wrapping_sub(1);
        }
        if hi >= 64 {
            return if k.wrapping_add(1) < n {
                0
            } else {
                (first << 8u64) | hi
            };
        }
        rem = valid & u64::MAX.wrapping_shl(hi as u32);
    }
    (first << 8u64) | hi
}

#[inline(always)]
pub(crate) fn scan_cached_hay_64(m: &mut Matcher, hay: &[u8], n: u64, check_sk: bool) -> u64 {
    let h: u64 = hay.len() as u64;
    let p_b: u8 = m.nc_probe_b;
    let p_a: bool = m.nc_probe_a;
    if h >= 32 {
        let sh: u64 = h.wrapping_sub(32);
        let v0 = U8x32::load(hay, 0);
        let v1 = U8x32::load(hay, sh as usize);
        let (m0, m1): (u32, u32) = if p_a {
            (
                (v0 | U8x32::splat(32u8)).eq(U8x32::splat(p_b)).bitmask(),
                (v1 | U8x32::splat(32u8)).eq(U8x32::splat(p_b)).bitmask(),
            )
        } else {
            (
                v0.eq(U8x32::splat(p_b)).bitmask(),
                v1.eq(U8x32::splat(p_b)).bitmask(),
            )
        };
        if (m0 | m1) == 0 {
            return if check_sk && p_a && is_ascii_sk_lower(p_b) && vecs_have_non_ascii_32(v0, v1) {
                u64::MAX
            } else {
                0
            };
        }
        let pm: u64 = m0 as u64 | (m1 as u64).wrapping_shl(sh as u32);
        return {
            let v0l = v0 | U8x32::splat(32u8);
            let v1l = v1 | U8x32::splat(32u8);
            let probe = m.nc_probe as u64;
            scan_cached_32_64(
                m,
                v0,
                v1,
                v0l,
                v1l,
                sh,
                u64::MAX,
                n,
                probe,
                pm,
                p_b,
                p_a,
                check_sk,
            )
        };
    }
    let sh: u64 = h.wrapping_sub(16);
    let v0 = U8x16::load(hay, 0);
    let v1 = U8x16::load(hay, sh as usize);
    let (m0, m1): (u32, u32) = if p_a {
        (
            (v0 | U8x16::splat(32u8)).eq(U8x16::splat(p_b)).bitmask(),
            (v1 | U8x16::splat(32u8)).eq(U8x16::splat(p_b)).bitmask(),
        )
    } else {
        (
            v0.eq(U8x16::splat(p_b)).bitmask(),
            v1.eq(U8x16::splat(p_b)).bitmask(),
        )
    };
    if (m0 | m1) == 0 {
        return if check_sk && p_a && is_ascii_sk_lower(p_b) && vecs_have_non_ascii_16(v0, v1) {
            u64::MAX
        } else {
            0
        };
    }
    if check_sk && vecs_have_non_ascii_16(v0, v1) {
        return u64::MAX;
    }
    let v0l = v0 | U8x16::splat(32u8);
    let v1l = v1 | U8x16::splat(32u8);
    let pm: u64 = m0 as u64 | (m1 as u64).wrapping_shl(sh as u32);
    let probe: u64 = m.nc_probe as u64;
    let ab: u32 = m.nc_alpha;
    let mut rem: u64 = u64::MAX;
    let mut first: u64 = 0;
    let mut hi: u64 = 0;
    for k in 0u64..n {
        let mk: u64 = if k == probe {
            pm
        } else {
            let kb: u8 = m.nc_lo[k as usize];
            mask16_pre(
                v0,
                v1,
                v0l,
                v1l,
                sh,
                kb,
                kb,
                (ab & 1u32.wrapping_shl(k as u32)) != 0,
            )
        };
        let hits: u64 = rem & mk;
        if hits == 0 {
            return 0;
        }
        m.nc_masks[k as usize] = hits;
        hi = (hits.trailing_zeros() as u64).wrapping_add(1);
        if k == 0 {
            first = hi.wrapping_sub(1);
        }
        rem = u64::MAX.wrapping_shl(hi as u32);
    }
    (first << 8u64) | hi
}

/// 128-bit mask forward scan for `65 <= hay.len <= 128`, `2 <= n <= MASK_CACHE_MAX`, starting at `from0`.
#[inline(always)]
pub(crate) fn scan_cached_hay_128_from(
    m: &mut Matcher,
    hay: &[u8],
    n: u64,
    from0: u64,
    has_sk: bool,
) -> u64 {
    let h: u64 = hay.len() as u64;
    let rsh: u64 = 128u64.wrapping_sub(h);
    let w1_: &[_; 64] = rt::window(hay, 0);
    let v0 = U8x32::load(w1_, 0);
    let v1 = U8x32::load(w1_, 32);
    let v2 = U8x32::load(hay, h.wrapping_sub(64) as usize);
    let v3 = U8x32::load(hay, h.wrapping_sub(32) as usize);
    let probe: u64 = m.nc_probe as u64;
    let pb: u8 = m.nc_probe_b;
    let pa: bool = m.nc_probe_a;
    let v0l = v0 | U8x32::splat(32u8);
    let v1l = v1 | U8x32::splat(32u8);
    let v2l = v2 | U8x32::splat(32u8);
    let v3l = v3 | U8x32::splat(32u8);
    let pml: u64 = mask32_pre(v0, v1, v0l, v1l, 32, pb, pb, pa);
    let pmh: u64 = mask32_pre(v2, v3, v2l, v3l, 32, pb, pb, pa).wrapping_shr(rsh as u32);
    if (pml | pmh) == 0 {
        return if has_sk && pa && is_ascii_sk_lower(pb) && vecs_have_non_ascii_32(v0 | v1, v2 | v3)
        {
            u64::MAX
        } else {
            0
        };
    }
    if has_sk && vecs_have_non_ascii_32(v0 | v1, v2 | v3) {
        return u64::MAX;
    }
    let ab: u32 = m.nc_alpha;
    let mut first: u64 = 0;
    let mut hi: u64 = 0;
    let mut reml: u64 = if from0 < 64 {
        u64::MAX.wrapping_shl(from0 as u32)
    } else {
        0
    };
    let mut remh: u64 = if from0 < 64 {
        u64::MAX
    } else {
        u64::MAX.wrapping_shl(from0.wrapping_sub(64) as u32)
    };
    let nlim: u64 = if n <= MASK_CACHE_MAX { n } else { 0 };
    for k in 0u64..nlim {
        let mut mkl: u64 = pml;
        let mut mkh: u64 = pmh;
        if k != probe {
            let kb: u8 = m.nc_lo[k as usize];
            let ka: bool = (ab & 1u32.wrapping_shl(k as u32)) != 0;
            mkl = mask32_pre(v0, v1, v0l, v1l, 32, kb, kb, ka);
            mkh = mask32_pre(v2, v3, v2l, v3l, 32, kb, kb, ka).wrapping_shr(rsh as u32);
        }
        let hl: u64 = reml & mkl;
        let hh: u64 = remh & mkh;
        if (hl | hh) == 0 {
            return 0;
        }
        m.nc_masks[k as usize] = hl;
        m.nc_masks_hi[k as usize] = hh;
        hi = if hl != 0 {
            (hl.trailing_zeros() as u64).wrapping_add(1)
        } else {
            64u64
                .wrapping_add(hh.trailing_zeros() as u64)
                .wrapping_add(1)
        };
        if k == 0 {
            first = hi.wrapping_sub(1);
        }
        if hi < 64 {
            reml = u64::MAX.wrapping_shl(hi as u32);
        } else if hi < 128 {
            reml = 0;
            remh = u64::MAX.wrapping_shl(hi.wrapping_sub(64) as u32);
        } else {
            return if k.wrapping_add(1) < nlim {
                0
            } else {
                (first << 8u64) | hi
            };
        }
    }
    (first << 8u64) | hi
}

impl Matcher {
    /// Sparse Gotoh DP over 128-bit `(nc_masks, nc_masks_hi)` for `2 <= n <= MASK_CACHE_MAX`, `65 <= hay.len <= 128`.
    /// When `trace` is true, writes matched byte offsets into `m.nc_masks[0..n]`.
    pub(crate) fn dp_masks_128(
        &mut self,
        needle: &[u8],
        hay: &[u8],
        fold: bool,
        first: u64,
        hi: u64,
        trace: bool,
    ) -> Option<i64> {
        let n: u64 = needle.len() as u64;
        if n == 0 || n > MASK_CACHE_MAX || hi > hay.len() as u64 {
            return None;
        }
        let base0: u64 = hi.wrapping_sub(n);
        if first > 0 || base0 >= 2 || base0 == 0 {
            let bon0: i64 = boundary_bonus(hay, base0);
            if bon0 >= BONUS_PATH && region_eq(needle, hay, base0, false) {
                if trace {
                    for c in 0u64..n {
                        self.nc_masks[c as usize] = base0.wrapping_add(c);
                    }
                }
                return Some(
                    SCORE_MATCH
                        .wrapping_mul(n as i64)
                        .wrapping_add(BONUS_CONSECUTIVE.wrapping_mul(n.wrapping_sub(1) as i64))
                        .wrapping_add(bon0),
                );
            }
        }
        let mut reml: u64 = u64::MAX;
        let mut remh: u64 = u64::MAX;
        let mut left: u64 = n;
        let mut last: u64 = 0;
        while left > 0 {
            left = left.wrapping_sub(1);
            let ml: u64 = self.nc_masks[left as usize] & reml;
            let mh: u64 = self.nc_masks_hi[left as usize] & remh;
            self.nc_masks[left as usize] = ml;
            self.nc_masks_hi[left as usize] = mh;
            let pos: u64 = if mh != 0 {
                127u64.wrapping_sub(mh.leading_zeros() as u64)
            } else {
                63u64.wrapping_sub(ml.leading_zeros() as u64)
            };
            if left.wrapping_add(1) == n {
                last = pos;
            }
            if pos == 0 {
                break;
            }
            if pos >= 64 {
                remh = if pos == 64 {
                    0
                } else {
                    1u64.wrapping_shl(pos.wrapping_sub(64) as u32)
                        .wrapping_sub(1)
                };
            } else {
                remh = 0;
                reml = 1u64.wrapping_shl(pos as u32).wrapping_sub(1);
            }
        }
        let w: u64 = last.wrapping_sub(first).wrapping_add(1);
        if w == n {
            if trace {
                for c in 0u64..n {
                    self.nc_masks[c as usize] = first.wrapping_add(c);
                }
            }
            return Some(contiguous_score(needle, hay, first, fold));
        }
        if trace {
            self.ensure_parents(w, n);
        } else {
            self.ensure_score(w);
        }
        let ra = &mut self.row_a[..w as usize];
        let rb = &mut self.row_b[..w as usize];
        let hw = &hay[first as usize..first.wrapping_add(w) as usize];
        let ab: u32 = self.nc_alpha;
        let r0: u8 = needle[0];
        let a0: bool = (ab & 1) != 0;
        let m0l: u64 = if first == 0 {
            self.nc_masks[0]
        } else if first < 64 {
            self.nc_masks[0].wrapping_shr(first as u32)
                | self.nc_masks_hi[0].wrapping_shl(64u64.wrapping_sub(first) as u32)
        } else {
            self.nc_masks_hi[0].wrapping_shr(first.wrapping_sub(64) as u32)
        };
        let mut plen: u64 = dp_init_row0_mask(ra, hay, hw, first, r0, a0, m0l);
        if w > 64 {
            let mut mk: u64 = self.nc_masks_hi[0].wrapping_shr(first as u32);
            while mk != 0 && plen < w {
                let c: u64 = 64u64.wrapping_add(mk.trailing_zeros() as u64);
                mk &= mk.wrapping_sub(1);
                ra[plen as usize] = pack_dp(
                    c,
                    SCORE_MATCH_DP
                        .wrapping_add(bon_inner_i32(hay, hw, first, c))
                        .wrapping_sub(
                            (if a0 && hw[c as usize] != r0 {
                                PENALTY_CASE_DP
                            } else {
                                0
                            }),
                        ),
                );
                plen = plen.wrapping_add(1);
            }
        }
        if plen == 0 {
            return None;
        }
        let par = &mut self.parents[..(if trace { n.wrapping_mul(w) } else { 0 }) as usize];
        if w <= 64 {
            for i in 1u64..n {
                let raw_nb: u8 = needle[i as usize];
                let nb_a: bool = (ab & 1u32.wrapping_shl(i as u32)) != 0;
                let ml: u64 = self.nc_masks[i as usize];
                let mh: u64 = self.nc_masks_hi[i as usize];
                let mi: u64 = if first == 0 {
                    ml
                } else if first < 64 {
                    ml.wrapping_shr(first as u32)
                        | mh.wrapping_shl(64u64.wrapping_sub(first) as u32)
                } else {
                    mh.wrapping_shr(first.wrapping_sub(64) as u32)
                };
                let odd: bool = (i & 1) == 1;
                plen = if trace {
                    if odd {
                        sparse_pos_row_mask(
                            ra,
                            plen,
                            rb,
                            par,
                            i.wrapping_mul(w),
                            hay,
                            hw,
                            first,
                            raw_nb,
                            nb_a,
                            mi,
                        )
                    } else {
                        sparse_pos_row_mask(
                            rb,
                            plen,
                            ra,
                            par,
                            i.wrapping_mul(w),
                            hay,
                            hw,
                            first,
                            raw_nb,
                            nb_a,
                            mi,
                        )
                    }
                } else if odd {
                    if nb_a {
                        sparse_row_mask(ra, plen, rb, hay, hw, first, raw_nb, true, mi)
                    } else {
                        sparse_row_mask(ra, plen, rb, hay, hw, first, 0, false, mi)
                    }
                } else if nb_a {
                    sparse_row_mask(rb, plen, ra, hay, hw, first, raw_nb, true, mi)
                } else {
                    sparse_row_mask(rb, plen, ra, hay, hw, first, 0, false, mi)
                };
                if plen == 0 {
                    return None;
                }
            }
        } else {
            for i in 1u64..n {
                let raw_nb: u8 = needle[i as usize];
                let nb_a: bool = (ab & 1u32.wrapping_shl(i as u32)) != 0;
                let ml: u64 = self.nc_masks[i as usize];
                let mh: u64 = self.nc_masks_hi[i as usize];
                // The row before and this one. Rust has to see in one step that they are two buffers.
                let (prev, mut cur) = if (i & 1) == 1 {
                    (&*ra, &mut *rb)
                } else {
                    (&*rb, &mut *ra)
                };
                let mut pi: u64 = 0;
                let mut bg: i32 = UNREACHABLE_DP;
                let mut bgp: u64 = 0;
                let mut clen: u64 = 0;
                let roff: u64 = i.wrapping_mul(w);
                let plim: u64 = if plen <= prev.len() as u64 {
                    plen
                } else {
                    prev.len() as u64
                };
                for half in 0u64..2 {
                    let mut mk: u64 = if half == 0 { ml } else { mh };
                    let hb: u64 = half.wrapping_mul(64);
                    while mk != 0 && clen < cur.len() as u64 {
                        let c: u64 = hb
                            .wrapping_add(mk.trailing_zeros() as u64)
                            .wrapping_sub(first);
                        mk &= mk.wrapping_sub(1);
                        if c == 0 {
                            continue;
                        }
                        if c >= hw.len() as u64 {
                            break;
                        }
                        let (s, fr) = sparse_pos_eval_col(
                            prev, plim, &mut pi, &mut bg, &mut bgp, hay, hw, first, c, raw_nb, nb_a,
                        );
                        cur[clen as usize] = pack_dp(c, s);
                        if trace {
                            par[roff.wrapping_add(c) as usize] = fr as u16;
                        }
                        clen = clen.wrapping_add(1);
                    }
                }
                plen = clen;
                if plen == 0 {
                    return None;
                }
            }
        }
        let fin = if (n.wrapping_sub(1) & 1) == 0 { ra } else { rb };
        let mut top: i32 = UNREACHABLE_DP;
        let mut end_c: u64 = 0;
        for k in 0u64..plen {
            let pk: i32 = fin[k as usize];
            let s: i32 = unpack_score(pk);
            if s > top {
                top = s;
                end_c = unpack_pos(pk);
            }
        }
        if top <= REACH_CUT_DP {
            return None;
        }
        if trace {
            let mut here: u64 = end_c;
            let mut i: u64 = n.wrapping_sub(1);
            loop {
                self.nc_masks[i as usize] = first.wrapping_add(here);
                if i == 0 {
                    break;
                }
                here = par[i.wrapping_mul(w).wrapping_add(here) as usize] as u64;
                i = i.wrapping_sub(1);
            }
        }
        Some(top as i64)
    }
}

/// Cold handler when folded ASCII `s`/`k` sees a non-ASCII byte lacking `ſ`/`K`.
#[cold]
pub(crate) fn score_sk_fallback(
    m: &mut Matcher,
    needle: &[u8],
    hay: &[u8],
    goal: MatchGoal,
) -> Option<i64> {
    if hay_has_sk_slow(hay, needle.len() as u64) {
        return score_unicode_goal(m, needle, hay, true, goal);
    }
    if matches!(goal, MatchGoal::Exists) {
        if is_subseq_ascii_needle(needle, hay, true, false) {
            Some(0)
        } else {
            None
        }
    } else {
        score_ascii_needle(m, needle, hay, true, false)
    }
}

impl Matcher {
    #[cold]
    pub(crate) fn scan_unicode_records(
        &mut self,
        needle: &[u8],
        text: &[u8],
        pos0: u64,
        stop: u64,
        sep: u8,
        fold: bool,
        goal: MatchGoal,
        max_hits: u64,
        out: &mut Vec<ScanHit>,
    ) -> u64 {
        if max_hits > 0 && out.len() as u64 >= max_hits {
            return pos0;
        }
        let is_nl: bool = sep == b'\n';
        let mut pos: u64 = pos0;
        while pos < stop {
            let at: u64 = rt::bytes::find_byte(text, pos, stop, sep);
            let has_cr: bool = is_nl && at > pos && at < stop && text[(at - 1) as usize] == b'\r';
            let end: u64 = at - (if has_cr { 1 } else { 0 });
            let next: u64 = if at < stop { at + 1 } else { stop };
            if end > pos
                && let Some(score) =
                    score_unicode_goal(self, needle, &text[pos as usize..end as usize], fold, goal)
            {
                out.push(ScanHit {
                    start: pos,
                    len_cr: ((end - pos) << 1u64) | (if has_cr { 1 } else { 0 }),
                    score,
                });
                if max_hits > 0 && out.len() as u64 >= max_hits {
                    return next;
                }
            }
            pos = next;
        }
        stop
    }
}

impl Matcher {
    /// Fused single-term ASCII record scanner over `text[pos0..stop]` (where `stop = min(stop0, text.len)`)
    /// separated by `sep`; falls back to Unicode scanning when `needle` contains non-ASCII bytes.
    /// When `sep == '\n'`, strips a single trailing `'\r'` only if its matching `'\n'` lies before `stop`.
    /// Returns `pos0` unchanged when `pos0 >= stop`, `stop` with no hits when `needle.len == 0`, or the
    /// next unread byte offset once `max_hits > 0 && out.len() >= max_hits` (otherwise `stop`).
    ///
    /// `skip_byte` and `skip_flags` encode caller-supplied prefilter hints:
    /// - bit 0 (`1`): `has_skip` — jump to `skip_byte` (must occur in every matching record).
    /// - bit 1 (`2`): `skip_alpha` — match `skip_byte` or `skip_byte ^ 32` (requires an ASCII letter
    ///   for exact ASCII case folding; ignored unless bit 0 is set).
    /// - bit 2 (`4`): `skip_first` — the hit byte is the first matching position of `needle[0]` in the
    ///   record (used on the long/tail path).
    /// - bit 3 (`8`): `ascii_fast` — caller guarantees `text[pos0..stop]` is pure ASCII (skips Unicode
    ///   `s`/`k` folding checks on the scalar `MatchGoal.Exists` path and clears `chk_sk` in the `n <= 2`
    ///   64-byte SIMD multi-record drain for both `Exists` and `Score`; other SIMD short-record paths still check conservatively).
    /// Prefilter skipping is disabled whenever `skip_byte == sep` or `skip_alpha && (skip_byte ^ 32) == sep`
    /// so the skip scan can never land on `sep` and merge adjacent records.
    pub fn scan_ascii_records(
        &mut self,
        needle: &[u8],
        text: &[u8],
        pos0: u64,
        stop0: u64,
        sep: u8,
        fold: CaseFold,
        goal: MatchGoal,
        skip_byte: u8,
        skip_flags: u8,
        max_hits: u64,
        out: &mut Vec<ScanHit>,
    ) -> u64 {
        let folding: bool = matches!(fold, CaseFold::Fold);
        let tlen: u64 = text.len() as u64;
        let stop: u64 = if stop0 > tlen { tlen } else { stop0 };
        if pos0 >= stop || (max_hits > 0 && out.len() as u64 >= max_hits) {
            return pos0;
        }
        let n: u64 = needle.len() as u64;
        if n == 0 {
            return stop;
        }
        let skip_alpha: bool = (skip_flags & 2) != 0;
        let has_skip: bool =
            (skip_flags & 1) != 0 && !(skip_byte == sep || (skip_alpha && (skip_byte ^ 32) == sep));
        let skip_first: bool = (skip_flags & 4) != 0;
        let ascii_fast: bool = (skip_flags & 8) != 0;
        let need_score: bool = matches!(goal, MatchGoal::Score);
        let use_cached: bool = n >= 3 && n <= MASK_CACHE_MAX;
        if use_cached && !needle_cache_hit(self, needle, folding) {
            self.fill_needle_cache(needle, folding);
        }
        let nflags: u8 = if use_cached {
            self.nc_flags
        } else {
            scan_needle_flags(needle)
        };
        if (nflags & 1) != 0 {
            return self
                .scan_unicode_records(needle, text, pos0, stop, sep, folding, goal, max_hits, out);
        }
        let has_sk: bool = folding && (nflags & 4) != 0;
        let probe: u64 = if use_cached {
            if has_skip && self.nc_probe_b == skip_byte {
                self.nc_probe2 as u64
            } else {
                self.nc_probe as u64
            }
        } else {
            0
        };
        let p_b: u8 = if use_cached {
            self.nc_lo[probe as usize]
        } else {
            0
        };
        let p_a: bool = use_cached && (self.nc_alpha & 1u32.wrapping_shl(probe as u32)) != 0;
        let r0: u8 = needle[0];
        let a0: bool = folding && is_lower(r0 | 32);
        let w0: u8 = if a0 { r0 | 32 } else { r0 };
        let r1: u8 = if n >= 2 { needle[1] } else { 0 };
        let a1: bool = n >= 2 && folding && is_lower(r1 | 32);
        let w1: u8 = if a1 { r1 | 32 } else { r1 };
        let pspec: u32 = if n == 2 {
            pack_pair_spec(r0, r1, a0, a1)
        } else {
            0
        };
        let mut pos: u64 = pos0;
        let is_nl: bool = sep == b'\n';
        while pos < stop {
            let mut start: u64 = pos;
            let mut from: u64 = start;
            let mut first_hint: bool = false;
            if has_skip {
                let hit: u64 = if skip_alpha {
                    rt::bytes::find_byte2(text, start, stop, skip_byte, skip_byte ^ 32)
                } else {
                    rt::bytes::find_byte(text, start, stop, skip_byte)
                };
                if hit >= stop {
                    return stop;
                }
                start = line_start_back(text, start, hit, sep);
                from = hit.wrapping_add(1);
                first_hint = skip_first;
            }
            let mut sep_from: u64 = from;
            if start.wrapping_add(64) <= tlen {
                let w2_: &[_; 64] = rt::window(text, start);
                let v0 = U8x32::load(w2_, 0);
                let v1 = U8x32::load(w2_, 32);
                let sep_m: u64 = v0.eq(U8x32::splat(sep)).bitmask() as u64
                    | ((v1.eq(U8x32::splat(sep)).bitmask() as u64) << 32u64);
                if sep_m != 0 {
                    if n <= 2 && !has_skip {
                        let mut sm: u64 = sep_m
                            & (if stop < start.wrapping_add(64) {
                                1u64.wrapping_shl(stop.wrapping_sub(start) as u32)
                                    .wrapping_sub(1)
                            } else {
                                u64::MAX
                            });
                        if sm != 0 {
                            let v0l = v0 | U8x32::splat(32u8);
                            let v1l = v1 | U8x32::splat(32u8);
                            let chk_sk: bool = has_sk && !ascii_fast;
                            let m0_all: u64 = mask32_pre(v0, v1, v0l, v1l, 32, w0, w0, a0);
                            if m0_all == 0 && !chk_sk {
                                pos = start
                                    .wrapping_add(64u64.wrapping_sub(sm.leading_zeros() as u64));
                                continue;
                            }
                            let m1_all: u64 = if n == 2 && m0_all != 0 {
                                mask32_pre(v0, v1, v0l, v1l, 32, w1, w1, a1)
                            } else {
                                0
                            };
                            let mut off: u64 = 0;
                            while sm != 0 {
                                let sr: u64 = sm.trailing_zeros() as u64;
                                sm &= sm.wrapping_sub(1);
                                let rs: u64 = start.wrapping_add(off);
                                let at: u64 = start.wrapping_add(sr);
                                pos = at.wrapping_add(1);
                                let cr: bool =
                                    is_nl && sr > off && text[at.wrapping_sub(1) as usize] == b'\r';
                                let width: u64 =
                                    sr.wrapping_sub(off).wrapping_sub((if cr { 1 } else { 0 }));
                                if n <= width {
                                    let valid: u64 = 1u64
                                        .wrapping_shl(width as u32)
                                        .wrapping_sub(1)
                                        .wrapping_shl(off as u32);
                                    let line = &text[rs as usize..rs.wrapping_add(width) as usize];
                                    let sc: Option<i64> = if chk_sk
                                        && vecs_window_has_non_ascii_64(v0, v1, valid)
                                    {
                                        score_sk_fallback(self, needle, line, goal)
                                    } else {
                                        let m0: u64 = (m0_all & valid).wrapping_shr(off as u32);
                                        if m0 == 0 {
                                            None
                                        } else if n == 1 {
                                            Some(if need_score {
                                                score_single_mask(line, r0, a0, m0)
                                            } else {
                                                0
                                            })
                                        } else {
                                            let m1: u64 = (m1_all & valid).wrapping_shr(off as u32);
                                            if (m1
                                                & u64::MAX.wrapping_shl(
                                                    (m0.trailing_zeros() as u64).wrapping_add(1)
                                                        as u32,
                                                ))
                                                == 0
                                            {
                                                None
                                            } else {
                                                Some(if need_score {
                                                    score_pair_masks_packed(line, pspec, m0, m1)
                                                } else {
                                                    0
                                                })
                                            }
                                        }
                                    };
                                    if let Some(score) = sc {
                                        out.push(ScanHit {
                                            start: rs,
                                            len_cr: (width << 1u64) | (if cr { 1 } else { 0 }),
                                            score,
                                        });
                                        if max_hits > 0 && out.len() as u64 >= max_hits {
                                            return pos;
                                        }
                                    }
                                }
                                off = sr.wrapping_add(1);
                            }
                            continue;
                        }
                    }
                    let at0: u64 = start.wrapping_add(sep_m.trailing_zeros() as u64);
                    let at: u64 = if at0 < stop { at0 } else { stop };
                    pos = if at < stop { at.wrapping_add(1) } else { stop };
                    let has_cr: bool = is_nl
                        && at > start
                        && at < stop
                        && text[at.wrapping_sub(1) as usize] == b'\r';
                    let width: u64 = at
                        .wrapping_sub(start)
                        .wrapping_sub((if has_cr { 1 } else { 0 }));
                    if n <= width {
                        let valid: u64 = 1u64.wrapping_shl(width as u32).wrapping_sub(1);
                        let v0l = v0 | U8x32::splat(32u8);
                        let v1l = v1 | U8x32::splat(32u8);
                        let line = &text[start as usize..start.wrapping_add(width) as usize];
                        let sc: Option<i64> = if n <= 2 {
                            if has_sk && vecs_window_has_non_ascii_64(v0, v1, valid) {
                                score_sk_fallback(self, needle, line, goal)
                            } else {
                                let m0: u64 = mask32_pre(v0, v1, v0l, v1l, 32, w0, w0, a0) & valid;
                                if m0 == 0 {
                                    None
                                } else if n == 1 {
                                    Some(if need_score {
                                        score_single_mask(line, r0, a0, m0)
                                    } else {
                                        0
                                    })
                                } else {
                                    let m1: u64 =
                                        mask32_pre(v0, v1, v0l, v1l, 32, w1, w1, a1) & valid;
                                    if (m1
                                        & u64::MAX.wrapping_shl(
                                            (m0.trailing_zeros() as u64).wrapping_add(1) as u32,
                                        ))
                                        == 0
                                    {
                                        None
                                    } else {
                                        Some(if need_score {
                                            score_pair_masks_packed(line, pspec, m0, m1)
                                        } else {
                                            0
                                        })
                                    }
                                }
                            }
                        } else if use_cached {
                            let pm_all: u64 = mask32_pre(v0, v1, v0l, v1l, 32, p_b, p_b, p_a);
                            let pm: u64 = pm_all & valid;
                            let pk: u64 = scan_cached_32_64(
                                self, v0, v1, v0l, v1l, 32, valid, n, probe, pm, p_b, p_a, has_sk,
                            );
                            if pk == 0 {
                                if pm == 0
                                    && !has_skip
                                    && (!has_sk
                                        || !(p_a
                                            && is_ascii_sk_lower(p_b)
                                            && vecs_have_non_ascii_32(v0, v1)))
                                {
                                    let pm_hi: u64 = pm_all & !valid;
                                    let lim_m: u64 = if stop < start.wrapping_add(64) {
                                        1u64.wrapping_shl(stop.wrapping_sub(start) as u32)
                                            .wrapping_sub(1)
                                    } else {
                                        u64::MAX
                                    };
                                    let skip_m: u64 = (sep_m & sep_m.wrapping_sub(1))
                                        & lim_m
                                        & (pm_hi & 0u64.wrapping_sub(pm_hi)).wrapping_sub(1);
                                    if skip_m != 0 {
                                        pos = start.wrapping_add(
                                            64u64.wrapping_sub(skip_m.leading_zeros() as u64),
                                        );
                                    }
                                }
                                None
                            } else if pk == u64::MAX {
                                score_sk_fallback(self, needle, line, goal)
                            } else if !need_score {
                                Some(0)
                            } else {
                                self.dp_masks_64(
                                    needle,
                                    line,
                                    folding,
                                    pk >> 8u64,
                                    pk & 0xFF,
                                    false,
                                )
                            }
                        } else {
                            self.score_ascii_window(
                                needle,
                                text,
                                start,
                                start.wrapping_add(width),
                                fold,
                                goal,
                            )
                        };
                        if let Some(score) = sc {
                            out.push(ScanHit {
                                start,
                                len_cr: (width << 1u64) | (if has_cr { 1 } else { 0 }),
                                score,
                            });
                            if max_hits > 0 && out.len() as u64 >= max_hits {
                                return pos;
                            }
                        }
                    }
                    continue;
                }
                if start.wrapping_add(64) <= stop && start.wrapping_add(64) > sep_from {
                    sep_from = start.wrapping_add(64);
                }
            }
            let at: u64 = if sep_from >= stop {
                stop
            } else {
                rt::bytes::find_byte(text, sep_from, stop, sep)
            };
            let has_cr: bool =
                is_nl && at > start && at < stop && text[at.wrapping_sub(1) as usize] == b'\r';
            let end: u64 = at.wrapping_sub((if has_cr { 1 } else { 0 }));
            pos = if at < stop { at.wrapping_add(1) } else { stop };
            if end.wrapping_sub(start) < n {
                continue;
            }
            let line = &text[start as usize..end as usize];
            let sc: Option<i64> = if !need_score {
                if is_subseq_ascii_needle(needle, line, folding, has_sk && !ascii_fast) {
                    Some(0)
                } else {
                    None
                }
            } else if first_hint {
                self.score_ascii_from(needle, line, fold, from.wrapping_sub(1).wrapping_sub(start))
            } else {
                score_with_fold(self, needle, line, folding)
            };
            if let Some(score) = sc {
                out.push(ScanHit {
                    start,
                    len_cr: (end.wrapping_sub(start) << 1u64) | (if has_cr { 1 } else { 0 }),
                    score,
                });
                if max_hits > 0 && out.len() as u64 >= max_hits {
                    return pos;
                }
            }
        }
        stop
    }
}

pub(crate) const SHORT_FALLBACK: i64 = UNREACHABLE + 1;

/// Fast 1- or 2-byte folded/exact scorer for `16 <= hay.len <= 64` (5 register args: `flags` bit 0 =
/// `fold`, bit 1 = `check_hay_ascii`, bit 2 = `check_needle_ascii`).
pub(crate) fn score_short12_flags(needle: &[u8], hay: &[u8], flags: u8) -> i64 {
    let fold: bool = (flags & 1) != 0;
    let chk_h: bool = (flags & 2) != 0;
    let chk_n: bool = (flags & 4) != 0;
    let h: u64 = hay.len() as u64;
    if needle.len() == 1 {
        let r0: u8 = needle[0];
        if chk_n && r0 >= 128 {
            return SHORT_FALLBACK;
        }
        let sk0: bool = chk_h && is_ascii_sk_lower(r0 | 32);
        if h >= 32 {
            let sh: u64 = h.wrapping_sub(32);
            let v0 = U8x32::load(hay, 0);
            let v1 = U8x32::load(hay, sh as usize);
            if sk0 && vecs_have_non_ascii_32(v0, v1) {
                return SHORT_FALLBACK;
            }
            let (m0, a0) = mask32_byte(v0, v1, sh, r0, fold);
            return if m0 == 0 {
                UNREACHABLE
            } else {
                score_single_mask(hay, r0, a0, m0)
            };
        }
        let sh: u64 = h.wrapping_sub(16);
        let v0 = U8x16::load(hay, 0);
        let v1 = U8x16::load(hay, sh as usize);
        if sk0 && vecs_have_non_ascii_16(v0, v1) {
            return SHORT_FALLBACK;
        }
        let (m0, a0) = mask16_byte(v0, v1, sh, r0, fold);
        return if m0 == 0 {
            UNREACHABLE
        } else {
            score_single_mask(hay, r0, a0, m0)
        };
    }
    let r0: u8 = needle[0];
    let r1: u8 = needle[1];
    if chk_n && (r0 | r1) >= 128 {
        return SHORT_FALLBACK;
    }
    let sk0: bool = chk_h && is_ascii_sk_lower(r0 | 32);
    let sk1: bool = chk_h && !sk0 && is_ascii_sk_lower(r1 | 32);
    if h >= 32 {
        let sh: u64 = h.wrapping_sub(32);
        let v0 = U8x32::load(hay, 0);
        let v1 = U8x32::load(hay, sh as usize);
        if sk0 && vecs_have_non_ascii_32(v0, v1) {
            return SHORT_FALLBACK;
        }
        let (m0, a0) = mask32_byte(v0, v1, sh, r0, fold);
        if m0 == 0 {
            return UNREACHABLE;
        }
        let first: u64 = m0.trailing_zeros() as u64;
        if first >= 63 {
            return UNREACHABLE;
        }
        if sk1 && vecs_have_non_ascii_32(v0, v1) {
            return SHORT_FALLBACK;
        }
        let (m1, a1) = mask32_byte(v0, v1, sh, r1, fold);
        if (m1 & u64::MAX.wrapping_shl(first.wrapping_add(1) as u32)) == 0 {
            return UNREACHABLE;
        }
        return score_pair_masks_packed(hay, pack_pair_spec(r0, r1, a0, a1), m0, m1);
    }
    let sh: u64 = h.wrapping_sub(16);
    let v0 = U8x16::load(hay, 0);
    let v1 = U8x16::load(hay, sh as usize);
    if sk0 && vecs_have_non_ascii_16(v0, v1) {
        return SHORT_FALLBACK;
    }
    let (m0, a0) = mask16_byte(v0, v1, sh, r0, fold);
    if m0 == 0 {
        return UNREACHABLE;
    }
    let first: u64 = m0.trailing_zeros() as u64;
    if sk1 && vecs_have_non_ascii_16(v0, v1) {
        return SHORT_FALLBACK;
    }
    let (m1, a1) = mask16_byte(v0, v1, sh, r1, fold);
    if (m1 & u64::MAX.wrapping_shl(first.wrapping_add(1) as u32)) == 0 {
        return UNREACHABLE;
    }
    score_pair_masks_packed(hay, pack_pair_spec(r0, r1, a0, a1), m0, m1)
}

/// Borrow-free 16-byte match bitmask over two overlapping `u64` words separated by `sh` bytes.
#[inline(always)]
pub(crate) fn swar_mask16(
    w0: u64,
    w1: u64,
    w0l: u64,
    w1l: u64,
    sh: u64,
    want: u8,
    ci: bool,
) -> u64 {
    let p: u64 = (want as u64).wrapping_mul(ONES);
    let a: u64 = (if ci { w0l } else { w0 }) ^ p;
    let b: u64 = (if ci { w1l } else { w1 }) ^ p;
    ((!((a | HIGHS).wrapping_sub(ONES) | a) & HIGHS).wrapping_mul(0x0002_0408_1020_4081) >> 56u64)
        | ((!((b | HIGHS).wrapping_sub(ONES) | b) & HIGHS).wrapping_mul(0x0002_0408_1020_4081)
            >> 56u64)
            .wrapping_shl(sh as u32)
}

impl Matcher {
    /// Fast ASCII-needle scorer for `1 <= needle.len <= hay.len < 16` (overlapping `u64` SWAR for `8..=15`,
    /// single-pass scan for `1..=7`, with inline `s`/`k` high-bit check).
    pub(crate) fn score_short_lt16(
        &mut self,
        needle: &[u8],
        hay: &[u8],
        fold: bool,
        check_sk: bool,
    ) -> Option<i64> {
        let n: u64 = needle.len() as u64;
        let h: u64 = hay.len() as u64;
        if h >= 8 {
            let sh: u64 = h.wrapping_sub(8);
            let w0: u64 = load_u64_le(hay, 0);
            let w1: u64 = load_u64_le(hay, sh);
            if check_sk && ((w0 | w1) & HIGHS) != 0 {
                return score_sk_fallback(self, needle, hay, MatchGoal::Score);
            }
            let w0l: u64 = w0 | CASE_BITS;
            let w1l: u64 = w1 | CASE_BITS;
            if n <= 2 {
                let r0: u8 = needle[0];
                let l0: u8 = r0 | 32;
                let a0: bool = fold && is_lower(l0);
                let m0: u64 = swar_mask16(w0, w1, w0l, w1l, sh, if a0 { l0 } else { r0 }, a0);
                if m0 == 0 {
                    return None;
                }
                if n == 1 {
                    return Some(score_single_mask(hay, r0, a0, m0));
                }
                let r1: u8 = needle[1];
                let l1: u8 = r1 | 32;
                let a1: bool = fold && is_lower(l1);
                let m1: u64 = swar_mask16(w0, w1, w0l, w1l, sh, if a1 { l1 } else { r1 }, a1);
                if (m1 & u64::MAX.wrapping_shl((m0.trailing_zeros() as u64).wrapping_add(1) as u32))
                    == 0
                {
                    return None;
                }
                return Some(score_pair_masks_packed(
                    hay,
                    pack_pair_spec(r0, r1, a0, a1),
                    m0,
                    m1,
                ));
            }
            let probe: u64 = self.nc_probe as u64;
            let pm: u64 = swar_mask16(w0, w1, w0l, w1l, sh, self.nc_probe_b, self.nc_probe_a);
            if pm == 0 {
                return None;
            }
            let ab: u32 = self.nc_alpha;
            let mut rem: u64 = u64::MAX;
            let mut first: u64 = 0;
            let mut hi: u64 = 0;
            for k in 0u64..n {
                let mk: u64 = if k == probe {
                    pm
                } else {
                    swar_mask16(
                        w0,
                        w1,
                        w0l,
                        w1l,
                        sh,
                        self.nc_lo[k as usize],
                        (ab & 1u32.wrapping_shl(k as u32)) != 0,
                    )
                };
                let hits: u64 = rem & mk;
                if hits == 0 {
                    return None;
                }
                self.nc_masks[k as usize] = hits;
                hi = (hits.trailing_zeros() as u64).wrapping_add(1);
                if k == 0 {
                    first = hi.wrapping_sub(1);
                }
                rem = u64::MAX.wrapping_shl(hi as u32);
            }
            return self.dp_masks_64(needle, hay, fold, first, hi, false);
        }
        let mut seen_hi: u8 = 0;
        let mut k: u64 = 0;
        let mut first: u64 = 0;
        let mut hi: u64 = 0;
        let mut raw: u8 = needle[0];
        let mut lo: u8 = raw | 32;
        let mut alpha: bool = fold && is_lower(lo);
        let mut want: u8 = if alpha { lo } else { raw };
        for j in 0u64..h {
            let b: u8 = hay[j as usize];
            seen_hi |= b;
            if k < n && (if alpha { (b | 32) == want } else { b == want }) {
                if k == 0 {
                    first = j;
                }
                k = k.wrapping_add(1);
                hi = j.wrapping_add(1);
                if k < n {
                    raw = needle[k as usize];
                    lo = raw | 32;
                    alpha = fold && is_lower(lo);
                    want = if alpha { lo } else { raw };
                } else if !check_sk {
                    break;
                }
            }
        }
        if check_sk && seen_hi >= 128 {
            return score_sk_fallback(self, needle, hay, MatchGoal::Score);
        }
        if k < n {
            None
        } else {
            self.score_hit(needle, hay, fold, PreSpan { first, hi })
        }
    }
}

#[inline(always)]
pub(crate) fn score_cached_ascii(
    m: &mut Matcher,
    needle: &[u8],
    hay: &[u8],
    fold: bool,
    check_sk: bool,
) -> Option<i64> {
    let n: u64 = needle.len() as u64;
    let h: u64 = hay.len() as u64;
    if h.wrapping_sub(16) <= 48 {
        let pk: u64 = scan_cached_hay_64(m, hay, n, check_sk);
        return if pk == 0 {
            None
        } else if pk != u64::MAX {
            m.dp_masks_64(needle, hay, fold, pk >> 8u64, pk & 0xFF, false)
        } else {
            score_sk_fallback(m, needle, hay, MatchGoal::Score)
        };
    }
    if h.wrapping_sub(65) <= 63 {
        let pk: u64 = scan_cached_hay_128_from(m, hay, n, 0, check_sk);
        return if pk == 0 {
            None
        } else if pk != u64::MAX {
            m.dp_masks_128(needle, hay, fold, pk >> 8u64, pk & 0xFF, false)
        } else {
            score_sk_fallback(m, needle, hay, MatchGoal::Score)
        };
    }
    if h < 16 {
        return m.score_short_lt16(needle, hay, fold, check_sk);
    }
    let p: u64 = m.nc_probe as u64;
    let pb: u8 = m.nc_probe_b;
    let pa: bool = m.nc_probe_a;
    let plim: u64 = h.wrapping_sub(n.wrapping_sub(p)).wrapping_add(1);
    let ok_p: bool = !check_sk || !(pa && is_ascii_sk_lower(pb));
    let p_pos: u64 = if ok_p {
        find_byte_fast(hay, p, plim, pb, pa)
    } else {
        p
    };
    if p_pos >= plim {
        return None;
    }
    if check_sk && !rt::bytes::is_ascii(hay) && hay_has_sk_slow(hay, n) {
        return score_unicode_only(m, needle, hay, true);
    }
    let pre: PreSpan = if p == 0 && ok_p {
        let hi: u64 = if fold {
            forward_rest_fold_hi(needle, hay, p_pos)
        } else {
            forward_rest_exact_hi(needle, hay, p_pos)
        };
        if hi == 0 {
            return None;
        }
        PreSpan { first: p_pos, hi }
    } else {
        forward_scan_slow(needle, hay, fold)?
    };
    m.score_hit(needle, hay, fold, pre)
}

/// Fast ASCII-needle scorer when the caller already proved `needle` is pure ASCII and knows
/// `fold` and `check_hay_ascii` (`fold && has_ascii_sk(needle)`). For `16 <= hay.len <= 64`,
/// validates ASCII on the already-loaded SIMD vectors during the forward scan instead of
/// rescanning `hay`.
#[inline(always)]
pub(crate) fn score_ascii_needle(
    m: &mut Matcher,
    needle: &[u8],
    hay: &[u8],
    fold: bool,
    check_hay_ascii: bool,
) -> Option<i64> {
    let n: u64 = needle.len() as u64;
    if n == 0 {
        return Some(0);
    }
    let h: u64 = hay.len() as u64;
    if n > h {
        return None;
    }
    let chk_h: bool = fold && check_hay_ascii;
    if n >= 3 && n <= MASK_CACHE_MAX {
        if !needle_cache_hit(m, needle, fold) {
            m.fill_needle_cache(needle, fold);
        }
        return score_cached_ascii(m, needle, hay, fold, chk_h);
    }
    if h < 16 {
        return m.score_short_lt16(needle, hay, fold, chk_h);
    }
    if h <= 64 {
        if n <= 2 {
            let s: i64 = score_short12_flags(
                needle,
                hay,
                (if fold { 1 } else { 0 }) | (if chk_h { 2 } else { 0 }),
            );
            return if s == UNREACHABLE {
                None
            } else if s != SHORT_FALLBACK {
                Some(s)
            } else {
                score_sk_fallback(m, needle, hay, MatchGoal::Score)
            };
        }
        let packed: u64 = if h >= 32 {
            scan_32_64(needle, hay, fold, chk_h, false)
        } else {
            scan_16_31(needle, hay, fold, chk_h, false)
        };
        if packed == 0 {
            return None;
        }
        if packed == u64::MAX {
            return score_sk_fallback(m, needle, hay, MatchGoal::Score);
        }
        return m.score_hit(
            needle,
            hay,
            fold,
            PreSpan {
                first: packed >> 8u64,
                hi: packed & 0xFF,
            },
        );
    }
    if chk_h && !rt::bytes::is_ascii(hay) && hay_has_sk_slow(hay, n) {
        return score_unicode_only(m, needle, hay, true);
    }
    let pre: PreSpan = forward_scan_slow(needle, hay, fold)?;
    m.score_hit(needle, hay, fold, pre)
}

#[cold]
pub(crate) fn score_unicode_only(
    m: &mut Matcher,
    needle: &[u8],
    hay: &[u8],
    fold: bool,
) -> Option<i64> {
    m.score_unicode(needle, hay, fold, MatchTrace::ScoreOnly)
}

pub(crate) fn score_with_fold_slow(
    m: &mut Matcher,
    needle: &[u8],
    hay: &[u8],
    fold: bool,
) -> Option<i64> {
    let n: u64 = needle.len() as u64;
    let h: u64 = hay.len() as u64;
    if n >= 2 && n <= MASK_CACHE_MAX {
        if !needle_cache_hit(m, needle, fold) {
            m.fill_needle_cache(needle, fold);
        }
        if (m.nc_flags & 1) == 0 {
            if n > h {
                return None;
            }
            let check_sk: bool = (m.nc_flags & 4) != 0;
            if n == 2 && h < 16 {
                return m.score_short_lt16(needle, hay, fold, check_sk);
            }
            if n >= 3 {
                return score_cached_ascii(m, needle, hay, fold, check_sk);
            }
        } else if (m.nc_flags & 8) != 0 && rt::bytes::is_ascii(hay) {
            return None;
        }
    }
    if n == 1 && h >= 1 && h < 16 {
        let r0: u8 = needle[0];
        if r0 < 128 {
            return m.score_short_lt16(needle, hay, fold, fold && is_ascii_sk_lower(r0 | 32));
        }
    }
    if needs_unicode(needle, hay, fold) {
        return m.score_unicode(needle, hay, fold, MatchTrace::ScoreOnly);
    }
    if n > h {
        return None;
    }
    let pre: PreSpan = forward_scan_slow(needle, hay, fold)?;
    m.score_hit(needle, hay, fold, pre)
}

/// Internal score helper when caller has already computed `fold`.
#[inline]
pub(crate) fn score_with_fold(
    m: &mut Matcher,
    needle: &[u8],
    hay: &[u8],
    fold: bool,
) -> Option<i64> {
    let n: u64 = needle.len() as u64;
    if n == 0 {
        return Some(0);
    }
    let h: u64 = hay.len() as u64;
    if h.wrapping_sub(16) <= 48 {
        if n <= 2 {
            let fl: u8 = if fold { 7 } else { 4 };
            let s: i64 = score_short12_flags(needle, hay, fl);
            if s == UNREACHABLE {
                return None;
            }
            if s != SHORT_FALLBACK {
                return Some(s);
            }
        } else if n <= MASK_CACHE_MAX {
            if !needle_cache_hit(m, needle, fold) {
                m.fill_needle_cache(needle, fold);
            }
            if (m.nc_flags & 1) == 0 {
                if n > h {
                    return None;
                }
                let pk: u64 = {
                    let check_sk = (m.nc_flags & 4) != 0;
                    scan_cached_hay_64(m, hay, n, check_sk)
                };
                if pk == 0 {
                    return None;
                }
                if pk != u64::MAX {
                    return m.dp_masks_64(needle, hay, fold, pk >> 8u64, pk & 0xFF, false);
                }
                return score_sk_fallback(m, needle, hay, MatchGoal::Score);
            } else if (m.nc_flags & 8) != 0 && is_ascii_16_64(hay) {
                return None;
            }
        } else if n <= h {
            let packed: u64 = if h >= 32 {
                scan_32_64(needle, hay, fold, true, true)
            } else {
                scan_16_31(needle, hay, fold, true, true)
            };
            if packed == 0 {
                return None;
            }
            if packed != u64::MAX {
                return m.score_hit(
                    needle,
                    hay,
                    fold,
                    PreSpan {
                        first: packed >> 8u64,
                        hi: packed & 0xFF,
                    },
                );
            }
        }
    }
    score_with_fold_slow(m, needle, hay, fold)
}

impl Matcher {
    /// Scores `needle` in `hay` using a precomputed [[CaseFold]] (skipping repeated `has_upper` scans).
    #[inline]
    pub fn score_only_folded(&mut self, needle: &[u8], hay: &[u8], fold: CaseFold) -> Option<i64> {
        score_with_fold(self, needle, hay, matches!(fold, CaseFold::Fold))
    }
}

/// Unsorted filters need only a witness, ranked filters need the optimum.
#[derive(Clone, Copy, Debug)]
pub enum MatchGoal {
    Exists,
    Score,
}

#[cold]
pub(crate) fn score_unicode_goal(
    m: &mut Matcher,
    needle: &[u8],
    hay: &[u8],
    fold: bool,
    goal: MatchGoal,
) -> Option<i64> {
    if matches!(goal, MatchGoal::Exists) {
        return if matches!(forward_scan_unicode(needle, hay, fold), Some(..)) {
            Some(0)
        } else {
            None
        };
    }
    score_unicode_only(m, needle, hay, fold)
}

impl Matcher {
    /// A short candidate fits in one `2 × u8x32` register pair. Each mask names all
    /// occurrences of the next byte; clearing through the lowest surviving
    /// bit advances the ordered subsequence without scanning the line again.
    /// Falls back to Unicode whenever the needle is non-ASCII or `fold`
    /// encounters `'s'`/`'k'` with a non-ASCII byte inside `text[start..end]`,
    /// matching `score_only_folded` (or returning `.Some(0)` via streaming scan for `MatchGoal.Exists`).
    #[inline]
    pub fn score_ascii_window(
        &mut self,
        needle: &[u8],
        text: &[u8],
        start: u64,
        end: u64,
        fold: CaseFold,
        goal: MatchGoal,
    ) -> Option<i64> {
        assert!(
            start <= end
                && end <= text.len() as u64
                && start.wrapping_add(64) <= text.len() as u64
                && end.wrapping_sub(start) < 64
        );
        let folding: bool = matches!(fold, CaseFold::Fold);
        let n: u64 = needle.len() as u64;
        let width: u64 = end.wrapping_sub(start);
        if n == 0 {
            return Some(0);
        }
        if n > width {
            if width > 0 && folding && !rt::bytes::is_ascii(needle) {
                return score_unicode_goal(
                    self,
                    needle,
                    &text[start as usize..end as usize],
                    true,
                    goal,
                );
            }
            return None;
        }
        let w3_: &[_; 64] = rt::window(text, start);
        let v0 = U8x32::load(w3_, 0);
        let v1 = U8x32::load(w3_, 32);
        let valid: u64 = 1u64.wrapping_shl(width as u32).wrapping_sub(1);
        if n >= 3 && n <= MASK_CACHE_MAX {
            if !needle_cache_hit(self, needle, folding) {
                self.fill_needle_cache(needle, folding);
            }
            if (self.nc_flags & 1) != 0 {
                return score_unicode_goal(
                    self,
                    needle,
                    &text[start as usize..end as usize],
                    folding,
                    goal,
                );
            }
            let v0l = v0 | U8x32::splat(32u8);
            let v1l = v1 | U8x32::splat(32u8);
            let pb: u8 = self.nc_probe_b;
            let pa: bool = self.nc_probe_a;
            let pm: u64 = mask32_pre(v0, v1, v0l, v1l, 32, pb, pb, pa) & valid;
            let pk: u64 = {
                let probe = self.nc_probe as u64;
                let has_sk = folding && (self.nc_flags & 4) != 0;
                scan_cached_32_64(
                    self, v0, v1, v0l, v1l, 32, valid, n, probe, pm, pb, pa, has_sk,
                )
            };
            if pk == 0 {
                return None;
            }
            if pk == u64::MAX {
                return score_sk_fallback(self, needle, &text[start as usize..end as usize], goal);
            }
            if matches!(goal, MatchGoal::Exists) {
                return Some(0);
            }
            return self.dp_masks_64(
                needle,
                &text[start as usize..end as usize],
                folding,
                pk >> 8u64,
                pk & 0xFF,
                false,
            );
        }
        let mut chk_hay: bool = folding;
        let r0: u8 = needle[0];
        if r0 >= 128 {
            return score_unicode_goal(
                self,
                needle,
                &text[start as usize..end as usize],
                folding,
                goal,
            );
        }
        if chk_hay && is_ascii_sk_lower(r0 | 32) {
            if vecs_window_has_non_ascii_64(v0, v1, valid) {
                return score_unicode_goal(
                    self,
                    needle,
                    &text[start as usize..end as usize],
                    true,
                    goal,
                );
            }
            chk_hay = false;
        }
        let (m0_raw, a0) = mask32_byte(v0, v1, 32, r0, folding);
        let m0: u64 = m0_raw & valid;
        if m0 == 0 {
            return None;
        }
        let first: u64 = m0.trailing_zeros() as u64;
        if n == 1 {
            return if matches!(goal, MatchGoal::Exists) {
                Some(0)
            } else {
                Some(score_single_mask(
                    &text[start as usize..end as usize],
                    r0,
                    a0,
                    m0,
                ))
            };
        }
        if n == 2 {
            let r1: u8 = needle[1];
            if r1 >= 128 {
                return score_unicode_goal(
                    self,
                    needle,
                    &text[start as usize..end as usize],
                    folding,
                    goal,
                );
            }
            if chk_hay && is_ascii_sk_lower(r1 | 32) && vecs_window_has_non_ascii_64(v0, v1, valid)
            {
                return score_unicode_goal(
                    self,
                    needle,
                    &text[start as usize..end as usize],
                    true,
                    goal,
                );
            }
            let (m1_raw, a1) = mask32_byte(v0, v1, 32, r1, folding);
            let m1: u64 = m1_raw & valid;
            if (m1 & u64::MAX.wrapping_shl(first.wrapping_add(1) as u32)) == 0 {
                return None;
            }
            return if matches!(goal, MatchGoal::Exists) {
                Some(0)
            } else {
                Some(score_pair_masks_packed(
                    &text[start as usize..end as usize],
                    pack_pair_spec(r0, r1, a0, a1),
                    m0,
                    m1,
                ))
            };
        }
        let mut remaining: u64 = valid & u64::MAX.wrapping_shl(first.wrapping_add(1) as u32);
        let mut hi: u64 = first.wrapping_add(1);
        if folding {
            let v0l = v0 | U8x32::splat(32u8);
            let v1l = v1 | U8x32::splat(32u8);
            for i in 1u64..n {
                let b: u8 = needle[i as usize];
                if b >= 128 {
                    return score_unicode_goal(
                        self,
                        needle,
                        &text[start as usize..end as usize],
                        true,
                        goal,
                    );
                }
                let lower: u8 = b | 32;
                if chk_hay && is_ascii_sk_lower(lower) {
                    if vecs_window_has_non_ascii_64(v0, v1, valid) {
                        return score_unicode_goal(
                            self,
                            needle,
                            &text[start as usize..end as usize],
                            true,
                            goal,
                        );
                    }
                    chk_hay = false;
                }
                let mask: u64 = mask32_pre(v0, v1, v0l, v1l, 32, b, lower, is_lower(lower));
                let hits: u64 = remaining & mask;
                if hits == 0 {
                    return None;
                }
                hi = (hits.trailing_zeros() as u64).wrapping_add(1);
                remaining &= u64::MAX.wrapping_shl(hi as u32);
            }
        } else {
            for i in 1u64..n {
                let b: u8 = needle[i as usize];
                if b >= 128 {
                    return score_unicode_goal(
                        self,
                        needle,
                        &text[start as usize..end as usize],
                        false,
                        goal,
                    );
                }
                let mask: u64 = v0.eq(U8x32::splat(b)).bitmask() as u64
                    | ((v1.eq(U8x32::splat(b)).bitmask() as u64) << 32u64);
                let hits: u64 = remaining & mask;
                if hits == 0 {
                    return None;
                }
                hi = (hits.trailing_zeros() as u64).wrapping_add(1);
                remaining &= u64::MAX.wrapping_shl(hi as u32);
            }
        }
        if matches!(goal, MatchGoal::Exists) {
            return Some(0);
        }
        self.score_hit(
            needle,
            &text[start as usize..end as usize],
            folding,
            PreSpan { first, hi },
        )
    }
}

impl Matcher {
    /// Fast path searching starting at `first` when the caller located `needle[0]` at `hay[first]`
    /// (e.g. from a whole-buffer rare-byte SIMD skip). Returns `.Some(0)` for an empty needle even
    /// when `first > hay.len`. Otherwise verifies `hay[first]` matches `needle[0]` (returning `None`
    /// when `first >= hay.len`) and falls back to `score_unicode` whenever Unicode folding applies.
    #[inline]
    pub fn score_ascii_from(
        &mut self,
        needle: &[u8],
        hay: &[u8],
        fold: CaseFold,
        first: u64,
    ) -> Option<i64> {
        let folding: bool = matches!(fold, CaseFold::Fold);
        let n: u64 = needle.len() as u64;
        if n == 0 {
            return Some(0);
        }
        let h: u64 = hay.len() as u64;
        if first >= h {
            return None;
        }
        if n >= 3 && n <= MASK_CACHE_MAX && h >= 65 && h <= 128 && h.wrapping_sub(first) >= n {
            if !needle_cache_hit(self, needle, folding) {
                self.fill_needle_cache(needle, folding);
            }
            if (self.nc_flags & 1) == 0 {
                let b0: u8 = hay[first as usize];
                if (if (self.nc_alpha & 1) != 0 {
                    (b0 | 32) == self.nc_lo[0]
                } else {
                    b0 == self.nc_lo[0]
                }) {
                    let pk: u64 = {
                        let has_sk = (self.nc_flags & 4) != 0;
                        scan_cached_hay_128_from(self, hay, n, first, has_sk)
                    };
                    if pk == 0 {
                        return None;
                    }
                    if pk != u64::MAX {
                        if (pk >> 8u64) != first {
                            return None;
                        }
                        return self.dp_masks_128(needle, hay, folding, first, pk & 0xFF, false);
                    }
                } else if (self.nc_flags & 4) == 0 {
                    return None;
                }
            }
        }
        if needs_unicode(needle, hay, folding) {
            if first > 0 && (hay[first as usize] & 0xC0) == 0x80 {
                let max_back: u64 = if first < 3 { first } else { 3 };
                for back in 1u64..max_back.wrapping_add(1) {
                    let start: u64 = first.wrapping_sub(back);
                    if (hay[start as usize] & 0xC0) != 0x80 {
                        let pu: Unit = decode_utf8_unit(hay, start);
                        if (pu.code & RAW_BYTE_TAG) == 0 && start.wrapping_add(pu.len) > first {
                            return None;
                        }
                        break;
                    }
                }
            }
            let nu0: Unit = decode_utf8_unit(needle, 0);
            let hu0: Unit = decode_utf8_unit(hay, first);
            let nc0: u32 = if folding {
                fold_unit(nu0.code)
            } else {
                nu0.code
            };
            let hc0: u32 = if folding {
                fold_unit(hu0.code)
            } else {
                hu0.code
            };
            if nc0 != hc0 {
                return None;
            }
            let fb: u64 = forward_scan_unicode_from(needle, hay, folding, first)?;
            if fb != first {
                return None;
            }
            return self.score_unicode_from(needle, hay, folding, MatchTrace::ScoreOnly, first);
        }
        if n > hay.len() as u64 {
            return None;
        }
        let r0: u8 = needle[0];
        let l0: u8 = r0 | 32;
        let b0: u8 = hay[first as usize];
        let ok0: bool = if folding && is_lower(l0) {
            (b0 | 32) == l0
        } else {
            b0 == r0
        };
        if !ok0 {
            return None;
        }
        if n == 1 {
            return Some(score_single(hay, r0, folding, first).score);
        }
        if (hay.len() as u64).wrapping_sub(first) < n {
            return None;
        }
        let hi: u64 = if folding {
            forward_rest_fold_hi(needle, hay, first)
        } else {
            forward_rest_exact_hi(needle, hay, first)
        };
        if hi == 0 {
            return None;
        }
        self.score_hit(needle, hay, folding, PreSpan { first, hi })
    }
}

#[inline(always)]
pub(crate) fn is_ascii_16_64(hay: &[u8]) -> bool {
    let h: u64 = hay.len() as u64;
    if h >= 32 {
        !vecs_have_non_ascii_32(
            U8x32::load(hay, 0),
            U8x32::load(hay, h.wrapping_sub(32) as usize),
        )
    } else {
        !vecs_have_non_ascii_16(
            U8x16::load(hay, 0),
            U8x16::load(hay, h.wrapping_sub(16) as usize),
        )
    }
}

pub(crate) fn score_smart(m: &mut Matcher, needle: &[u8], hay: &[u8]) -> Option<i64> {
    let n: u64 = needle.len() as u64;
    let h: u64 = hay.len() as u64;
    if n >= 3 && n <= MASK_CACHE_MAX {
        let hit: bool = (m.nc_tag & 0x7F) == n as u8 && needle_bytes_match(m, needle, n);
        let fold: bool = if hit {
            (m.nc_flags & 2) == 0
        } else {
            !has_upper(needle)
        };
        if !hit || m.nc_tag != (n as u8 | (if fold { 128 } else { 0 })) {
            m.fill_needle_cache(needle, fold);
        }
        if (m.nc_flags & 1) == 0 {
            return if n > h {
                None
            } else {
                {
                    let check_sk = (m.nc_flags & 4) != 0;
                    score_cached_ascii(m, needle, hay, fold, check_sk)
                }
            };
        }
        if (m.nc_flags & 8) != 0
            && (if h.wrapping_sub(16) <= 48 {
                is_ascii_16_64(hay)
            } else {
                rt::bytes::is_ascii(hay)
            })
        {
            return None;
        }
        return m.score_unicode(needle, hay, fold, MatchTrace::ScoreOnly);
    }
    let fold: bool = if n == 1 {
        let b0: u8 = needle[0];
        if b0 < 128 {
            !is_upper(b0)
        } else {
            !has_upper_unicode(needle)
        }
    } else if n == 2 && (needle[0] | needle[1]) < 128 {
        !(is_upper(needle[0]) || is_upper(needle[1]))
    } else {
        !has_upper(needle)
    };
    score_with_fold(m, needle, hay, fold)
}

impl Matcher {
    /// Score of matching `needle` inside `hay`, or `None` when it is not a subsequence. Exact
    /// optimal Gotoh DP within `MAX_DP_NEEDLE` (256) and tight-window `MAX_DP_HAYSTACK` (4096)
    /// bytes or decoded Unicode units; two-start linear greedy approximation past either cap.
    #[inline]
    pub fn score_only(&mut self, needle: &[u8], hay: &[u8]) -> Option<i64> {
        let n: u64 = needle.len() as u64;
        if n == 0 {
            return Some(0);
        }
        // Each UTF-8 scalar in `needle` is at most 4 bytes and consumes at least 1 byte in `hay`
        // (1-to-1 simple case folding in `fold_unit`), so `ceil(needle.len / 4) > hay.len` cannot match.
        if hay.is_empty() || (n.wrapping_sub(1) >> 2u64) >= hay.len() as u64 {
            return None;
        }
        match self.mode {
            CaseMode::Smart => score_smart(self, needle, hay),
            CaseMode::Insensitive => score_with_fold(self, needle, hay, true),
            CaseMode::Sensitive => {
                if n > hay.len() as u64 {
                    None
                } else {
                    score_with_fold(self, needle, hay, false)
                }
            }
        }
    }
}

impl Matcher {
    /// Score and matched haystack byte offsets using a precomputed [[CaseFold]], appending the
    /// strictly increasing byte offsets to `out` without clearing `out` or cloning `Matcher.found`
    /// (leaving `out` untouched on `None`). Exact within DP caps, two-start greedy past them.
    /// Cross-width folds (e.g. `k` vs `K`) emit all bytes of each matched haystack scalar.
    pub fn match_indices_folded_into(
        &mut self,
        needle: &[u8],
        hay: &[u8],
        fold: CaseFold,
        out: &mut Vec<u64>,
    ) -> Option<i64> {
        let folding: bool = matches!(fold, CaseFold::Fold);
        let n: u64 = needle.len() as u64;
        if n == 0 {
            self.found.clear();
            return Some(0);
        }
        let h: u64 = hay.len() as u64;
        let mut cached_ascii: bool = false;
        if n >= 2 && n <= MASK_CACHE_MAX {
            if !needle_cache_hit(self, needle, folding) {
                self.fill_needle_cache(needle, folding);
            }
            if (self.nc_flags & 1) == 0 {
                if n > h {
                    return None;
                }
                let chk_sk: bool = (self.nc_flags & 4) != 0;
                if h >= 16 && h <= 128 {
                    let pk: u64 = if h <= 64 {
                        scan_cached_hay_64(self, hay, n, chk_sk)
                    } else {
                        scan_cached_hay_128_from(self, hay, n, 0, chk_sk)
                    };
                    if pk == 0 {
                        return None;
                    }
                    if pk != u64::MAX {
                        let sc: i64 = (if h <= 64 {
                            self.dp_masks_64(needle, hay, folding, pk >> 8u64, pk & 0xFF, true)
                        } else {
                            self.dp_masks_128(needle, hay, folding, pk >> 8u64, pk & 0xFF, true)
                        })?;
                        buf_reserve(out, n);
                        for p in 0u64..n {
                            out.push(self.nc_masks[p as usize]);
                        }
                        return Some(sc);
                    }
                } else if n >= 3 && h > 128 {
                    let p: u64 = self.nc_probe as u64;
                    let pb: u8 = self.nc_probe_b;
                    let pa: bool = self.nc_probe_a;
                    let plim: u64 = h.wrapping_sub(n.wrapping_sub(p)).wrapping_add(1);
                    if (!chk_sk || !(pa && is_ascii_sk_lower(pb)))
                        && find_byte_fast(hay, p, plim, pb, pa) >= plim
                    {
                        return None;
                    }
                    if !chk_sk {
                        cached_ascii = true;
                    }
                }
            } else if (self.nc_flags & 8) != 0 && rt::bytes::is_ascii(hay) {
                return None;
            }
        }
        if n <= h && h >= 16 && h <= 64 {
            let packed: u64 = if folding {
                if h >= 32 {
                    scan_32_64(needle, hay, true, true, true)
                } else {
                    scan_16_31(needle, hay, true, true, true)
                }
            } else if h >= 32 {
                scan_32_64(needle, hay, false, false, true)
            } else {
                scan_16_31(needle, hay, false, false, true)
            };
            if packed == 0 {
                return None;
            }
            if packed != u64::MAX {
                let first: u64 = packed >> 8u64;
                let hi: u64 = packed & 0xFF;
                if n == 1 {
                    let r0: u8 = needle[0];
                    let hit: SingleHit = score_single(hay, r0, folding, first);
                    self.found.clear();
                    self.found.push(hit.pos);
                    out.push(hit.pos);
                    return Some(hit.score);
                }
                let span: Span = backward_span(needle, hay, folding, first, hi);
                let w: u64 = span.last.wrapping_sub(span.first).wrapping_add(1);
                let sc: i64 = if w == n || (n <= MAX_DP_NEEDLE && w <= MAX_DP_HAYSTACK) {
                    self.dp_positions(needle, hay, folding, span)?
                } else {
                    self.greedy(needle, hay, folding, span, MatchTrace::Positions)?
                };
                let flen: u64 = self.found.len() as u64;
                buf_reserve(out, flen);
                for p in 0u64..flen {
                    out.push(self.found[p as usize]);
                }
                return Some(sc);
            }
        }
        let score: i64 = if !cached_ascii && needs_unicode(needle, hay, folding) {
            self.score_unicode(needle, hay, folding, MatchTrace::Positions)?
        } else {
            if n > h {
                return None;
            }
            let pre: PreSpan = forward_scan_slow(needle, hay, folding)?;
            if n == 1 {
                let hit: SingleHit = score_single(hay, needle[0], folding, pre.first);
                self.found.clear();
                self.found.push(hit.pos);
                hit.score
            } else {
                let span: Span = backward_span(needle, hay, folding, pre.first, pre.hi);
                let w: u64 = span.last.wrapping_sub(span.first).wrapping_add(1);
                if w == n || (n <= MAX_DP_NEEDLE && w <= MAX_DP_HAYSTACK) {
                    self.dp_positions(needle, hay, folding, span)?
                } else {
                    self.greedy(needle, hay, folding, span, MatchTrace::Positions)?
                }
            }
        };
        let flen: u64 = self.found.len() as u64;
        buf_reserve(out, flen);
        for p in 0u64..flen {
            out.push(self.found[p as usize]);
        }
        Some(score)
    }
}

impl Matcher {
    /// Score and strictly increasing matched haystack byte offsets (equal to `score_only`'s score;
    /// exact within DP caps, two-start greedy past them). Cross-width Unicode folds (`k`/`K`, `s`/`ſ`)
    /// emit every byte of the matched haystack scalar, so `positions.len()` may differ from `needle.len`.
    pub fn match_indices(&mut self, needle: &[u8], hay: &[u8]) -> Option<Match> {
        if needle.is_empty() {
            self.found.clear();
            return Some(Match {
                score: 0,
                positions: Vec::new(),
            });
        }
        let mut positions: Vec<u64> = Vec::new();
        let score: i64 = {
            let fold = fold_of(self.mode, needle);
            self.match_indices_folded_into(needle, hay, fold, &mut positions)
        }?;
        Some(Match { score, positions })
    }
}
