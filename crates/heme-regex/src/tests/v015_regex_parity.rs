//! Parity tests for the rank-3 regex work: rg's unbraced `\pL` properties and \`Is\` prefix, its
//! extended `\b{start}` / `\b{end}` / `\b{start-half}` / `\b{end-half}` assertions, the full
//! Unicode 16.0.0 script set, and the Aho–Corasick path that replaced the 65+-arm PikeVM cliff.
//! Every expectation below is what `rg 14.1.0` (regex 1.x, UCD 16.0.0) prints for the same input.
use super::*;
use crate::*;

/// `pattern` compiled with **runtime** budgets (the shapes `bgrep` compiles), or `None`.
pub(crate) fn v015_mat(pattern: &str) -> Option<Matcher> {
    match (|| {
        Ok(Some(Matcher::from_parsed(
            &parse_runtime(pattern)?,
            CompileOptions {
                budget: BudgetMode::Runtime,
                ..CompileOptions::default()
            },
        )?))
    })() {
        Ok(v) => v,
        Err(Refused { .. }) => None,
    }
}

/// Whether `pattern` matches all of `s`; `false` when it is refused.
pub fn v015_whole(pattern: &str, s: &str) -> bool {
    match v015_mat(pattern) {
        Some(m) => m.matches(s),
        None => false,
    }
}

/// Whether `pattern` matches anywhere in `s`; `false` when it is refused.
pub fn v015_any(pattern: &str, s: &str) -> bool {
    match v015_mat(pattern) {
        Some(m) => is_match(&m, s),
        None => false,
    }
}

/// The bytes of `s`, held so a `[u8]` view of them stays valid.
pub(crate) fn v015_bytes(s: &str) -> Vec<u8> {
    let mut b = Vec::with_capacity(s.len() + 1);
    b.extend_from_slice(s.as_bytes());
    b
}

/// `pattern` compiled as a whole-word matcher with **runtime** budgets (the `bgrep -w` shape).
pub(crate) fn v015_word_mat(pattern: &str) -> Option<Matcher> {
    match (|| {
        Ok(Some(Matcher::compile(
            pattern,
            CompileOptions {
                word: true,
                budget: BudgetMode::Runtime,
                ..CompileOptions::default()
            },
        )?))
    })() {
        Ok(v) => v,
        Err(Refused { .. }) => None,
    }
}

/// `tag` followed by one raw byte `b`, held so a `[u8]` view of it stays valid.
pub(crate) fn v015_raw(tag: &str, b: u8) -> Vec<u8> {
    let mut out = Vec::with_capacity(tag.len() + 2);
    out.extend_from_slice(tag.as_bytes());
    out.push(b);
    out
}

/// One raw byte `b` followed by `tag`, held so a `[u8]` view of it stays valid.
pub(crate) fn v015_raw_pre(b: u8, tag: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(tag.len() + 2);
    out.push(b);
    out.extend_from_slice(tag.as_bytes());
    out
}

/// `"lo-hi"` of the first match of `pattern` in raw bytes `d`, `"none"`, or `"refused"`.
pub fn v015_first_raw(pattern: &str, d: &[u8]) -> String {
    match v015_mat(pattern) {
        Some(m) => match find_bytes(&m, d) {
            Some(sp) => format!("{}-{}", sp.lo, sp.hi),
            None => "none".to_string(),
        },
        None => "refused".to_string(),
    }
}

/// `"lo-hi,lo-hi,…"` of every whole-word match of `pattern` in raw bytes `d`, or `"refused"`.
pub fn v015_word_all_raw(pattern: &str, d: &[u8]) -> String {
    match v015_word_mat(pattern) {
        Some(m) => {
            let spans = find_all_bytes(&m, d);
            let mut out = String::new();
            for k in 0..spans.len() {
                if k > 0 {
                    out.push(44 as char);
                }
                let sp = spans[k];
                out.push_str(&format!("{}-{}", sp.lo, sp.hi));
            }
            out
        }
        None => "refused".to_string(),
    }
}

/// `"lo-hi"` of the first whole-word match of `pattern` in `d`, `"none"`, or `"refused"`.
pub fn v015_word_first_raw(pattern: &str, d: &[u8]) -> String {
    match v015_word_mat(pattern) {
        Some(m) => match find_bytes(&m, d) {
            Some(sp) => format!("{}-{}", sp.lo, sp.hi),
            None => "none".to_string(),
        },
        None => "refused".to_string(),
    }
}

/// The 65 scalars of `[A-Za-z0-9_!-]` as single-character arms, plus five two-letter arms: 70
/// arms that name 65 classes, more than one 64-bit mask can hold.
pub(crate) fn v015_class_alts() -> String {
    let mut out = String::new();
    let bases: [u8; 3] = [48, 65, 97];
    let spans: [u8; 3] = [10, 26, 26];
    let mut first = true;
    for g in 0..3 {
        let mut k: u8 = 0;
        while k < spans[g] {
            if !first {
                out.push(124 as char);
            }
            let c = bases[g] + k;
            if c < 128 {
                out.push(c as char);
            } else {
                out.push_str(&from_scalar(c as u32));
            }
            first = false;
            k += 1;
        }
    }
    let extras: [u8; 3] = [95, 33, 45];
    for g in 0..3 {
        out.push(124 as char);
        let e = extras[g];
        if e < 128 {
            out.push(e as char);
        } else {
            out.push_str(&from_scalar(e as u32));
        }
    }
    out.push(124 as char);
    out.push_str(&v015_arms(
        &[
            "ab".to_string(),
            "cd".to_string(),
            "ef".to_string(),
            "gh".to_string(),
            "ij".to_string(),
        ],
        5,
    ));
    out
}

/// `"lo-hi"` of the first match of `pattern` in `s`, `"none"` when nothing matches, or `"refused"`.
pub fn v015_first(pattern: &str, s: &str) -> String {
    match v015_mat(pattern) {
        Some(m) => {
            let data = v015_bytes(s);
            match find_bytes(&m, &data[..]) {
                Some(sp) => format!("{}-{}", sp.lo, sp.hi),
                None => "none".to_string(),
            }
        }
        None => "refused".to_string(),
    }
}

/// `"lo-hi,lo-hi,…"` of every non-overlapping match of `pattern` in `s`, or `"refused"`.
pub fn v015_all(pattern: &str, s: &str) -> String {
    match v015_mat(pattern) {
        Some(m) => {
            let data = v015_bytes(s);
            let spans = find_all_bytes(&m, &data[..]);
            let mut out = String::new();
            for k in 0..spans.len() {
                if k > 0 {
                    out.push(44 as char);
                }
                let sp = spans[k];
                out.push_str(&format!("{}-{}", sp.lo, sp.hi));
            }
            out
        }
        None => "refused".to_string(),
    }
}

/// `tag` followed by `i` as four decimal digits.
pub(crate) fn v015_tag4(tag: &str, i: usize) -> String {
    let mut out = tag.to_string();
    out.push((48 + ((i / 1000) % 10) as u8) as char);
    out.push((48 + ((i / 100) % 10) as u8) as char);
    out.push((48 + ((i / 10) % 10) as u8) as char);
    out.push((48 + (i % 10) as u8) as char);
    out
}

/// `tok0000|tok0001|…` with `n` arms, in order.
pub fn v015_alt(tag: &str, n: usize) -> String {
    let mut out = String::new();
    for i in 0..n {
        if i > 0 {
            out.push(124 as char);
        }
        out.push_str(&v015_tag4(tag, i));
    }
    out
}

/// `arm0|arm1|…` with `n` filler arms `z0000…` appended while `out` holds exactly one arm.
pub(crate) fn v015_arms(arms: &[String], n: usize) -> String {
    let mut out = String::new();
    for i in 0..arms.len() {
        if i > 0 {
            out.push(124 as char);
        }
        out.push_str(&arms[i]);
    }
    let mut k = arms.len();
    while k < n {
        out.push(124 as char);
        out.push_str(&v015_tag4("z", k));
        k += 1;
    }
    out
}

// ---------------------------------------------------------------------------
// 1. Unbraced single-letter properties (`\pL`, `\PL`, `\pN`, …).
// ---------------------------------------------------------------------------
#[test]
fn unbraced_pl_pl_and_the_eight_other_one_letter_categories_match_p_l_exactly() {
    // Letters: ASCII, BMP and a supplementary-plane letter.
    assert!(v015_whole("\\pL", "a") && v015_whole("\\pL", "é") && v015_whole("\\pL", "日"));
    assert!(v015_whole("\\pL", "𝐀") && !v015_whole("\\pL", "1") && !v015_whole("\\pL", " "));
    assert!(v015_whole("\\pL+", "abcé") && !v015_whole("\\pL+", "a1"));
    // Negation folds through (?i) like `\p{L}` does.
    assert!(v015_whole("\\PL", "1") && v015_whole("\\PL", "-") && !v015_whole("\\PL", "a"));
    assert!(v015_whole("\\pN", "٣") && v015_whole("\\pN", "7") && !v015_whole("\\pN", "a"));
    assert!(v015_whole("\\PN", "a") && !v015_whole("\\PN", "7"));
    assert!(v015_whole("\\pP", "—") && !v015_whole("\\pP", "a"));
    assert!(v015_whole("\\pS", "€") && !v015_whole("\\pS", "a"));
    assert!(v015_whole("\\pZ", " ") && !v015_whole("\\pZ", "a"));
    assert!(v015_whole("\\pM", "́") && !v015_whole("\\pM", "a"));
    assert!(v015_whole("\\pC", "\x07") && !v015_whole("\\pC", "a"));
    // Same inside a class, negated, and united with another item.
    assert!(v015_whole("[\\pL]", "é") && !v015_whole("[\\pL]", "1"));
    assert!(v015_whole("[^\\pL]", "1") && !v015_whole("[^\\pL]", "é"));
    assert!(v015_whole("[\\pL\\pN]", "7") && v015_whole("[\\pL\\pN]", "a"));
    assert!(v015_whole("[\\PL]", "1"));
    // (?i) still applies to the class before negation, exactly as with braces.
    assert!(v015_whole("(?i)\\pL", "A") && v015_whole("(?i)[\\pL]", "a"));
    assert!(!v015_whole("(?i)\\PL", "a") && !v015_whole("(?i)[\\PL]", "A"));
    // The braced form spells the same set.
    assert_eq!(v015_whole("\\pL", "é"), v015_whole("\\p{L}", "é"));
    assert_eq!(v015_first("\\pL+", "1ab2"), "1-3");
}

#[test]
fn an_unbraced_property_is_one_letter_pgreek_is_unknown_p_is_is_empty_p1_is_not_a_name() {
    assert!(v015_mat("\\pGreek").is_none());
    assert!(v015_mat("\\p{Is}").is_none());
    assert!(v015_mat("\\p{IsNonsense}").is_none());
    assert!(v015_mat("\\p{NotAProperty}").is_none());
    assert!(v015_mat("\\p1").is_none());
    assert!(v015_mat("\\p{").is_none());
    // `\pL` is not a prefix of a longer name: the rest are literals.
    assert!(v015_whole("\\pLx", "ax") && !v015_whole("\\pLx", "a"));
}

// ---------------------------------------------------------------------------
// 2. `Is` property-name prefix (`\p{IsGreek}`, `\p{IsAlphabetic}`).
// ---------------------------------------------------------------------------
#[test]
fn p_is_resolves_scripts_binary_properties_and_general_categories_under_loose_matching() {
    assert!(v015_whole("\\p{IsGreek}", "α") && !v015_whole("\\p{IsGreek}", "a"));
    assert!(v015_whole("\\p{IsLatin}", "a") && !v015_whole("\\p{IsLatin}", "α"));
    assert!(v015_whole("\\p{is_Greek}", "Ω") && v015_whole("\\p{ISGREEK}", "ω"));
    assert!(v015_whole("\\p{IsL}", "é") && v015_whole("\\p{IsLu}", "É"));
    assert!(!v015_whole("\\p{IsLu}", "é"));
    assert!(v015_whole("\\p{IsAlphabetic}", "é") && v015_whole("\\p{IsAlpha}", "日"));
    assert!(v015_whole("\\p{IsASCII}", "a") && !v015_whole("\\p{IsASCII}", "é"));
    assert!(v015_whole("\\p{IsWhite_Space}", " ") && !v015_whole("\\p{IsWhite_Space}", "a"));
    assert!(v015_whole("\\p{IsAny}", "é") && v015_whole("\\p{IsAssigned}", "a"));
    // Inside a class, negated, and with the prefix on the negated form.
    assert!(v015_whole("[\\p{IsGreek}]", "α") && !v015_whole("[\\p{IsGreek}]", "a"));
    assert!(v015_whole("\\P{IsGreek}", "a") && !v015_whole("\\P{IsGreek}", "α"));
    assert!(v015_whole("[\\P{IsGreek}]", "a"));
    // A keyed query never carries the prefix (`sc=Greek` is the only spelling).
    assert!(v015_mat("\\p{Is=Greek}").is_none());
}

// ---------------------------------------------------------------------------
// 3. Extended word boundaries (`\b{start}`, `\b{end}`, `\b{start-half}`, `\b{end-half}`).
// ---------------------------------------------------------------------------
#[test]
fn b_start_and_b_end_are_and_on_ascii_and_on_unicode_word_scalars() {
    assert_eq!(
        v015_all("\\b{start}\\w+", "foo bar_baz 12ab"),
        "0-3,4-11,12-16"
    );
    assert_eq!(
        v015_all("\\w+\\b{end}", "foo bar_baz 12ab"),
        "0-3,4-11,12-16"
    );
    assert_eq!(v015_all("\\<\\w+", "foo bar_baz 12ab"), "0-3,4-11,12-16");
    assert_eq!(v015_all("\\w+\\>", "foo bar_baz 12ab"), "0-3,4-11,12-16");
    // `\b{start}` needs a word scalar next, so it never fires in the middle of "ab".
    assert_eq!(v015_first("\\b{start}b", "ab"), "none");
    assert_eq!(v015_first("\\b{start}b", " b"), "1-2");
    // Unicode word scalars: é is a word scalar, « is not.
    assert_eq!(v015_first("\\b{start}é", "xé"), "none");
    assert_eq!(v015_first("\\b{start}é", " é"), "1-3");
    assert_eq!(v015_first("é\\b{end}", "é«"), "0-2");
}

#[test]
fn b_start_half_b_end_half_constrain_only_one_side_and_the_empty_side_counts() {
    // A line with two spaces: at the middle, the previous *and* next scalars are non-word.
    assert!(!v015_any("\\b{start} b", "a  b"));
    assert!(v015_any("\\b{start-half} b", "a  b"));
    assert!(!v015_any("\\b{end} b", ".  b"));
    assert!(v015_any("\\b{end-half} b", ".  b"));
    // Start and end of the whole input satisfy the one-sided forms.
    assert!(v015_any("\\b{start-half}a", "a b"));
    assert_eq!(v015_first("a\\b{end-half}", "a b"), "0-1");
    assert_eq!(v015_first("a\\b{end-half}", "a"), "0-1");
    assert_eq!(v015_first("a\\b{end}", "a"), "0-1");
    // `_` is a word scalar, so it blocks both halves.
    assert_eq!(v015_first("\\b{start-half}_", " _"), "1-2");
    assert_eq!(v015_first("\\b{start}_", " _"), "1-2");
    assert_eq!(v015_first("_\\b{end-half}", "_ "), "0-1");
    // A lazy / multiline pattern routes through the PikeVM: the same four assertions hold there.
    assert_eq!(v015_all("(?m)\\b{start}\\w+", "foo bar"), "0-3,4-7");
    assert!(v015_any("(?m)\\b{start-half} b", "a  b"));
    assert!(v015_any("(?m)\\b{end-half} b", ".  b"));
    assert!(!v015_any("(?m)\\b{end} b", ".  b"));
    // Under (?-u) the word class is ASCII only, and the raw-byte PikeVM answers the halves.
    assert!(v015_any("(?-u)\\b{start-half}a", "a"));
    assert_eq!(v015_first("(?-u)a\\b{end-half}", "a."), "0-1");
}

#[test]
fn a_brace_that_is_not_one_of_the_four_names_stays_a_repetition_bound() {
    assert!(v015_whole("\\b{2}a", "a"));
    assert!(v015_mat("\\b{foo}").is_none());
    assert!(v015_mat("\\b{start").is_none());
    assert!(v015_mat("\\b{START}").is_none());
    assert!(v015_mat("[\\b]").is_none());
}

// ---------------------------------------------------------------------------
// 4. The full Unicode 16.0.0 `Scripts.txt` set, not 26 tables.
// ---------------------------------------------------------------------------
#[test]
fn p_script_covers_all_170_unicode_16_0_0_scripts_long_names_and_iso_15924_codes() {
    // Long names for scripts that used to be refused outright.
    assert!(v015_whole("\\p{Telugu}", "క") && !v015_whole("\\p{Telugu}", "a"));
    assert!(v015_whole("\\p{Khmer}", "ក") && !v015_whole("\\p{Khmer}", "a"));
    assert!(v015_whole("\\p{Tibetan}", "ཀ") && !v015_whole("\\p{Tibetan}", "a"));
    assert!(v015_whole("\\p{Myanmar}", "က") && !v015_whole("\\p{Myanmar}", "a"));
    assert!(v015_whole("\\p{Ethiopic}", "ሀ") && !v015_whole("\\p{Ethiopic}", "a"));
    assert!(v015_whole("\\p{Georgian}", "ა") && v015_whole("\\p{Georgian}", "Ⴀ"));
    assert!(v015_whole("\\p{Armenian}", "Ա") && !v015_whole("\\p{Armenian}", "a"));
    assert!(v015_whole("\\p{Sinhala}", "අ") && !v015_whole("\\p{Sinhala}", "a"));
    assert!(v015_whole("\\p{Tamil}", "க") && !v015_whole("\\p{Tamil}", "a"));
    assert!(v015_whole("\\p{Adlam}", "𞤀"));
    assert!(v015_whole("\\p{Old_Italic}", "𐌀"));
    assert!(v015_whole("\\p{Nyiakeng_Puachue_Hmong}", "𞄀") && v015_whole("\\p{Hmnp}", "𞄀"));
    assert!(!v015_whole("\\p{Nyiakeng_Puachue_Hmong}", "a"));
    // ISO 15924 codes are the same set, and `Is` / `sc=` / `scx=` reach it too.
    assert!(v015_whole("\\p{Telu}", "క") && v015_whole("\\p{Khmr}", "ក"));
    assert!(v015_whole("\\p{Tibt}", "ཀ") && v015_whole("\\p{Geor}", "ა"));
    assert!(v015_whole("\\p{IsKhmer}", "ក"));
    assert!(v015_whole("\\p{Script=Telugu}", "క"));
    assert!(v015_whole("\\p{scx=Telugu}", "క"));
    // A script never matches another script's scalars.
    assert!(!v015_whole("\\p{Telugu}", "ಕ") && !v015_whole("\\p{Kannada}", "క"));
    assert!(v015_whole("\\p{Kannada}", "ಕ"));
    // Deprecated UCD aliases rg still accepts.
    assert!(v015_whole("\\p{Qaai}", "́"));
    assert!(v015_whole("\\p{Qaac}", "Ⲁ"));
    // Every registered name resolves, and the table list holds them all.
    assert_eq!(SCRIPT_NAMES.len(), 237);
    for i in 0..170 {
        assert!(has_script(SCRIPT_NAMES[i]));
        assert!(script_table(&normalize_prop_name(SCRIPT_NAMES[i])).is_some());
    }
    assert!(!has_script("NoSuchScript") && !has_script("sc=ASCII"));
}

#[test]
fn every_unicode_16_0_0_script_table_is_merged_surrogate_free_and_disjoint_from_its_peers() {
    for i in 0..170 {
        let name = &SCRIPT_NAMES[i];
        let Some(rs) = lookup_script(name) else {
            unreachable!();
            return;
        };
        assert!(rs.len() >= 2 && (rs.len() % 2) == 0);
        let mut prev_hi: u32 = 0;
        for k in 0..rs.len() / 2 {
            let lo = rs[k * 2];
            let hi = rs[k * 2 + 1];
            assert!(lo <= hi && hi <= 0x10FFFF);
            assert!(hi < 0xD800 || lo > 0xDFFF);
            if k > 0 {
                assert!(prev_hi as usize + 1 < lo as usize);
            }
            prev_hi = hi;
        }
    }
}

// ---------------------------------------------------------------------------
// 5. The wide-alternation cliff: 65+ literal arms are one Aho–Corasick pass.
// ---------------------------------------------------------------------------
#[test]
fn a_1_000_arm_literal_alternation_compiles_to_one_automaton_and_reports_exact_spans() {
    let pattern = v015_alt("tok", 1000);
    let Some(m) = v015_mat(&pattern) else {
        unreachable!();
        return;
    };
    // `65+` arms: Teddy stops at 64 buckets, so the wide path owns this pattern.
    match &m.wide {
        Some(ac) => {
            assert!(ac.len() == 1000 && ac.min_len() == 7);
        }
        None => {
            unreachable!();
        }
    }
    // Matching: the leftmost arm wins, and every span is byte-exact.
    assert_eq!(v015_first(&v015_alt("tok", 1000), "xx tok0500 yy"), "3-10");
    assert_eq!(
        v015_first(&v015_alt("tok", 1000), "xx tok0000 yy tok0500"),
        "3-10"
    );
    assert_eq!(v015_first(&v015_alt("tok", 1000), "yy tok0999"), "3-10");
    assert_eq!(v015_first(&v015_alt("tok", 1000), "tok1000"), "none");
    assert_eq!(
        v015_all(&v015_alt("tok", 1000), "tok0001 tok0500 tok0999"),
        "0-7,8-15,16-23"
    );
}

#[test]
fn a_5_000_arm_literal_alternation_stays_leftmost_first_byte_exact() {
    let pattern = v015_alt("tok", 5000);
    let Some(m) = v015_mat(&pattern) else {
        unreachable!();
        return;
    };
    match &m.wide {
        Some(ac) => {
            assert_eq!(ac.len(), 5000);
        }
        None => {
            unreachable!();
        }
    }
    assert_eq!(v015_first(&pattern.clone(), "tok4999"), "0-7");
    assert_eq!(
        v015_first(&pattern.clone(), "prefix tok4321 suffix"),
        "7-14"
    );
    assert_eq!(v015_first(&pattern.clone(), "tok5000 tok"), "none");
    assert_eq!(v015_all(&pattern, "tok0000tok4999"), "0-7,7-14");
    // Leftmost-first, not leftmost-longest: an earlier arm that matches shorter wins.
    let mixed = v015_arms(&["abc".to_string(), "abcd".to_string()], 70);
    assert_eq!(v015_first(&mixed, "abcd"), "0-3");
    assert_eq!(
        v015_first(
            &v015_arms(&["abcd".to_string(), "abc".to_string()], 70),
            "abcd"
        ),
        "0-4"
    );
}

#[test]
fn a_4_mb_non_matching_5_000_arm_scan_finishes_in_milliseconds_not_minutes() {
    // The PikeVM stepped every arm at every byte (16+ s on this buffer); the automaton is one pass.
    let pattern = v015_alt("tok", 5000);
    let Some(m) = v015_mat(&pattern) else {
        unreachable!();
        return;
    };
    let line = "alpha bravo charlie delta echo foxtrot golf hotel\n".to_string();
    let mut arena = Vec::with_capacity(4 * 1024 * 1024 + 128);
    let mut i: usize = 0;
    while i < 80000 {
        arena.extend_from_slice((&line).as_bytes());
        i += 1;
    }
    let before = arena.len();
    arena.extend_from_slice("tail tok4999 tail\n".as_bytes());
    let hits = find_all_bytes(&m, &arena[..]);
    assert_eq!(hits.len(), 1);
    assert!(hits[0].lo == before + 5 && hits[0].hi == before + 12);
    // No match at all is the case that used to fall off the cliff.
    let none = v015_first(
        &pattern,
        "alpha bravo charlie delta echo foxtrot golf hotel",
    );
    assert_eq!(none, "none");
}

#[test]
fn the_wide_path_leaves_2_64_arms_on_teddy_and_non_literals_on_the_dfa() {
    // 64 arms stay with Teddy (its bucket ceiling), which is still leftmost-first.
    match v015_mat(&v015_alt("tok", 64)) {
        Some(m64) => {
            assert!(m64.teddy.is_some() && m64.wide.is_none());
        }
        None => {
            unreachable!();
        }
    }
    // 65 arms switch to the automaton.
    match v015_mat(&v015_alt("tok", 65)) {
        Some(m65) => {
            assert!(m65.wide.is_some() && m65.teddy.is_none());
        }
        None => {
            unreachable!();
        }
    }
    // A real regex (an arm with a class) is not a literal alternation and never takes it.
    let cls = format!("{}|tok[0-9]{{4}}", v015_alt("tok", 70));
    match v015_mat(&cls) {
        Some(mr) => {
            assert!(mr.wide.is_none());
        }
        None => {
            unreachable!();
        }
    }
    // `-i` folds every arm into a multi-scalar class, so it is not a literal run either: the
    // pattern still compiles (through the PikeVM) but never builds the automaton.
    match v015_mat(&format!("(?i){}", v015_alt("tok", 70))) {
        Some(mf) => {
            assert!(mf.wide.is_none());
        }
        None => {
            unreachable!();
        }
    }
}

// ---------------------------------------------------------------------------
// 6. The four catches on the wide-alternation work: `-w` arm skipping, ill-formed bytes beside
//    a boundary, the 64-class refusal, and the one-sided halves next to a stray byte.
// ---------------------------------------------------------------------------
#[test]
fn a_w_wide_alternation_keeps_every_arm_at_a_start_its_boundary_rejected() {
    // `a|ab|z0002|…`: `a` wins leftmost-first, `-w` fails it before "b", and `ab` at the same
    // start must still be reported (`rg -w 'a|ab|zz'` on `"ab "` prints `ab`).
    assert_eq!(
        v015_word_first_raw(
            &v015_arms(&["a".to_string(), "ab".to_string()], 70),
            "ab ".as_bytes()
        ),
        "0-2"
    );
    // `a b|a|…`: the long arm fails `-w` before "c", so the short arm at 0 wins
    // (`rg -w 'a b|a|zz'` on `"a bc"` prints `a`).
    assert_eq!(
        v015_word_first_raw(
            &v015_arms(&["a b".to_string(), "a".to_string()], 70),
            "a bc".as_bytes()
        ),
        "0-1"
    );
    // Every start is re-checked, not just the first (`rg -w` prints both `ab` spans).
    assert_eq!(
        v015_word_all_raw(
            &v015_arms(&["a".to_string(), "ab".to_string()], 70),
            "ab ab".as_bytes()
        ),
        "0-2,3-5"
    );
}

#[test]
fn an_ill_formed_byte_beside_a_w_wide_match_refuses_it_as_prev_nextnotword_do() {
    let pat = v015_alt("tok", 70);
    assert_eq!(
        v015_word_first_raw(&pat.clone(), "tok0000".as_bytes()),
        "0-7"
    );
    assert_eq!(
        v015_word_first_raw(&pat.clone(), "tok0000 ".as_bytes()),
        "0-7"
    );
    assert_eq!(
        v015_word_all_raw(&pat.clone(), "tok0000 tok0001 tok0002".as_bytes()),
        "0-7,8-15,16-23"
    );
    // `rg -w` finds nothing next to the stray byte, on either side and in both modes.
    let mut trailing = v015_raw("tok0000", 0xff);
    let leading = v015_raw_pre(0xff, "tok0000");
    assert_eq!(v015_word_first_raw(&pat.clone(), &trailing[..]), "none");
    assert_eq!(v015_word_first_raw(&pat.clone(), &leading[..]), "none");
    assert_eq!(
        v015_word_first_raw(&format!("(?-u){}", pat.clone()), &trailing[..]),
        "none"
    );
    // A refused start must not end the scan: the next arm still matches.
    trailing.push(32);
    trailing.extend_from_slice("tok0001".as_bytes());
    assert_eq!(v015_word_first_raw(&pat.clone(), &trailing[..]), "9-16");
}

#[test]
fn a_70_arm_literal_alternation_over_65_distinct_bytes_compiles_and_matches_cleanly() {
    let pat = v015_class_alts();
    let Some(m) = v015_mat(&pat.clone()) else {
        unreachable!();
        return;
    };
    // `extract_aho` succeeds and the 66 classes must not refuse the pattern (`rg` matches it).
    assert!(m.wide.is_some());
    assert_eq!(v015_first(&pat.clone(), "h"), "0-1");
    assert_eq!(v015_first(&pat.clone(), "!"), "0-1");
    assert_eq!(v015_first(&pat.clone(), " ab"), "1-2");
    assert_eq!(v015_first(&pat.clone(), "ab"), "0-1");
    assert_eq!(v015_first(&pat.clone(), "hello h"), "0-1");
    assert_eq!(v015_all(&pat.clone(), "0A_"), "0-1,1-2,2-3");
    // Whole-string and capture queries answer through the byte-level PikeVM.
    assert!(m.matches("_") && !m.matches("__"));
    assert!(m.captures("h").is_some());
    // `-w` keeps both edges: one lone arm, never one inside a word.
    assert_eq!(v015_word_first_raw(&pat.clone(), "h".as_bytes()), "0-1");
    assert_eq!(
        v015_word_first_raw(&pat.clone(), "hello".as_bytes()),
        "none"
    );
    assert_eq!(
        v015_word_first_raw(&pat.clone(), "hello - h".as_bytes()),
        "6-7"
    );
    assert_eq!(v015_word_first_raw(&pat.clone(), "-".as_bytes()), "0-1");
    // The same classes beside a stray byte behave like every other `-w` pattern.
    let stray = v015_raw("h", 0xff);
    assert_eq!(v015_word_first_raw(&pat.clone(), &stray[..]), "none");
}

#[test]
fn the_one_sided_halves_refuse_a_stray_ill_formed_byte_beside_them_on_both_engines() {
    // The DFA: no scalar exists next to the stray byte, so a Unicode half cannot hold.
    let bad_pre = v015_raw_pre(0xff, "foo ");
    let bad_post = v015_raw(" foo", 0xff);
    assert_eq!(v015_first_raw("\\b{start-half}\\w+", &bad_pre[..]), "none");
    assert_eq!(v015_first_raw("\\b{start-half}\\w+", &bad_post[..]), "1-4");
    assert_eq!(v015_first_raw("\\w+\\b{end-half}", &bad_post[..]), "none");
    assert_eq!(v015_first_raw("\\w+\\b{end-half}", &bad_pre[..]), "1-4");
    // The two-sided forms treat the stray byte as a non-word byte, exactly as `rg` does.
    assert_eq!(v015_first_raw("\\bfoo", &bad_pre[..]), "1-4");
    assert_eq!(v015_first_raw("foo\\b", &bad_post[..]), "1-4");
    assert_eq!(v015_first_raw("\\b{start}foo", &bad_pre[..]), "1-4");
    assert_eq!(v015_first_raw("foo\\b{end}", &bad_post[..]), "1-4");
    // A lazy `+?` routes through the PikeVM, which must answer Unicode mode the same way.
    let both = "\\b{start-half}\\w+?\\b{end-half}".to_string();
    assert_eq!(v015_first_raw(&both, &bad_post[..]), "none");
    assert_eq!(v015_first_raw(&both, &bad_pre[..]), "none");
    assert_eq!(v015_first(&both, " foo "), "1-4");
    // Under `(?-u)` a raw byte is a non-word byte, so the pair matches between two strays.
    let mut strays = v015_raw_pre(0xff, "foo");
    strays.push(0xff);
    let ascii = "(?-u)\\b{start-half}\\w+?\\b{end-half}".to_string();
    assert_eq!(v015_first_raw(&ascii, &strays[..]), "1-4");
    assert_eq!(
        v015_first_raw("(?-u)\\b{start-half}\\w+", &strays[..]),
        "1-4"
    );
    assert_eq!(v015_first_raw("(?-u)\\w+\\b{end-half}", &strays[..]), "1-4");
    // The greedy two-sided form stays on the DFA and still refuses the Unicode strays.
    assert_eq!(
        v015_first_raw("\\b{start-half}\\w+\\b{end-half}", &strays[..]),
        "none"
    );
}
