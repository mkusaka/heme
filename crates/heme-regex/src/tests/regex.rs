//! Tests for the `regex` engine: the splitter (`pattern`/`end`), whole-string `Matcher`s and the
//! unanchored `find` family. Patterns pin `ascii()` unless a case needs a wide row, so every test
//! reads the same on any machine.
use super::*;
use crate::*;

/// `text` compiled as a splitter over ASCII, or `None` when it is refused.
pub fn pat(text: &str) -> Option<Compiled> {
    match (|| Ok(Some(pattern(text, &ascii())?)))() {
        Ok(v) => v,
        Err(Refused { .. }) => None,
    }
}

/// `text` compiled as a whole-string matcher over ASCII, or `None` when it is refused.
pub fn mat(text: &str) -> Option<Matcher> {
    match (|| {
        Ok(Some(Matcher::compile_with_unicode(
            text,
            &ascii(),
            CompileOptions::default(),
        )?))
    })() {
        Ok(v) => v,
        Err(Refused { .. }) => None,
    }
}

/// Whether `p` compiles as a matcher.
pub fn compiles(p: &str) -> bool {
    match mat(p) {
        Some(_) => true,
        None => false,
    }
}

/// Whether `p` matches all of `s`; `false` when `p` is refused.
pub fn whole(p: &str, s: &str) -> bool {
    match mat(p) {
        Some(m) => m.matches(s),
        None => false,
    }
}

/// Whether `p` matches anywhere in `s`.
pub fn matches_any(p: &str, s: &str) -> bool {
    match mat(p) {
        Some(m) => is_match(&m, s),
        None => false,
    }
}

/// The states of `p`'s DFA, or 0 when it is refused.
pub fn states(p: &str) -> usize {
    match mat(p) {
        Some(m) => m.accepts.len(),
        None => 0,
    }
}

/// The bytes of `s`, held so a `[u8]` view of them stays valid.
pub fn bytes_of(s: &str) -> Vec<u8> {
    let mut b = Vec::with_capacity(s.len() + 1);
    b.extend_from_slice(s.as_bytes());
    b
}

/// The raw bytes `xs`, held so a `[u8]` view of them stays valid.
pub fn raw_bytes(xs: &[u8]) -> Vec<u8> {
    let mut b = Vec::with_capacity(xs.len() + 1);
    for i in 0..xs.len() {
        b.push(xs[i]);
    }
    b
}

/// The bytes of `s` as a `buf`, for a pinned UCD file.
pub fn text_buf(s: &str) -> Vec<u8> {
    let mut b = vec![0; s.len()];
    b[0..0 + s.len()].copy_from_slice(&s.as_bytes()[0..0 + s.len()]);
    b
}

/// ASCII plus rows for `é` (`Ll`), `東` and `京` (`Lo`), and the simple fold `ſ` to `s`.
pub fn wide() -> Unicode {
    Unicode {
        general: text_buf(
            "0041..005A ; Lu\n0061..007A ; Ll\n00E9 ; Ll\n0030..0039 ; Nd\n4EAC ; Lo\n6771 ; Lo\n",
        ),
        properties: text_buf("0009..000D ; White_Space\n0020 ; White_Space\n"),
        folding: text_buf("0053; C; 0073;\n017F; C; 0073;\n004B; C; 006B;\n212A; C; 006B;\n"),
    }
}

/// Whether `p` matches all of `s` against the wide rows.
pub fn whole_wide(p: &str, s: &str) -> bool {
    let got: Option<Matcher> = match (|| {
        Ok(Some(Matcher::compile_with_unicode(
            p,
            &wide(),
            CompileOptions::default(),
        )?))
    })() {
        Ok(v) => v,
        Err(Refused { .. }) => None,
    };
    match &got {
        Some(m) => m.matches(s),
        None => false,
    }
}

/// The pieces `c` splits `s` into, joined by `|`.
pub fn pieces(c: &Compiled, s: &str) -> String {
    let data = bytes_of(s);
    let b = &data[..];
    let sc = scanner(c);
    let mut out = String::new();
    {
        let mut at = 0;
        loop {
            if at >= b.len() {
                break out;
            }
            let hi = end(&sc, b, at);
            if at > 0 {
                out.push_str("|");
            }
            out.push_str(
                &(match to_str(&b[at..hi]) {
                    Ok(v) => v,
                    Err(Malformed { .. }) => "?".to_string(),
                }),
            );
            at = hi;
            continue;
        }
    }
}

/// The pieces `p` splits `s` into, or `REFUSED`.
pub fn split(p: &str, s: &str) -> String {
    match pat(p) {
        Some(c) => pieces(&c, s),
        None => "REFUSED".to_string(),
    }
}

/// `find`'s span for `p` in `s` as `lo-hi`, `none` or `REFUSED`.
pub fn found(p: &str, s: &str) -> String {
    match mat(p) {
        Some(m) => span_of(find(&m, s)),
        None => "REFUSED".to_string(),
    }
}

/// A span as `lo-hi`.
pub fn span_of(sp: Option<Span>) -> String {
    match sp {
        Some(x) => format!("{}-{}", x.lo, x.hi),
        None => "none".to_string(),
    }
}

/// `find_all`'s spans joined by `,`.
pub fn found_all(p: &str, s: &str) -> String {
    match mat(p) {
        Some(m) => {
            let spans = find_all(&m, s);
            let mut out = String::new();
            for i in 0..spans.len() {
                let sp = spans[i];
                if i > 0 {
                    out.push_str(",");
                }
                out.push_str(&format!("{}-{}", sp.lo, sp.hi));
            }
            out
        }
        None => "REFUSED".to_string(),
    }
}

/// `end_open` on the first `n` bytes of `s`: `at:N`, `pending` or `REFUSED`.
pub fn open_prefix(p: &str, s: &str, n: usize) -> String {
    match pat(p) {
        Some(c) => {
            let data = bytes_of(s);
            let all = &data[..];
            let b = &all[..n];
            match end_open(&scanner(&c), b, 0) {
                Cut::At { end: hi } => format!("at:{hi}"),
                Cut::Pending => "pending".to_string(),
            }
        }
        None => "REFUSED".to_string(),
    }
}

/// The `end_open` verdict at 0 for the raw bytes `xs`, so a test can drive a UTF-8 prefix no
/// pattern's own text could hold (a stray continuation, an overlong lead, a surrogate's first
/// bytes) straight into the scanner.
pub fn open_bytes(p: &str, xs: &[u8]) -> String {
    match pat(p) {
        Some(c) => {
            let data = raw_bytes(xs);
            match end_open(&scanner(&c), &data[..], 0) {
                Cut::At { end: hi } => format!("at:{hi}"),
                Cut::Pending => "pending".to_string(),
            }
        }
        None => "REFUSED".to_string(),
    }
}

#[test]
fn literals_match_exactly_and_split_as_whole_pieces() {
    assert!(whole("abc", "abc"));
    assert!(!whole("abc", "ab"));
    assert!(!whole("abc", "abcd"));
    assert!(!whole("abc", "xabc"));
    assert!(whole("", ""));
    assert!(!whole("", "a"));
    assert_eq!(split("abc|[\\s\\S]", "abcxabc"), "abc|x|abc");
    assert_eq!(split("abc|[\\s\\S]", "ab"), "a|b");
}

#[test]
fn anchors_pin_the_start_with_and_the_end_with() {
    assert!(whole("^abc", "abc"));
    assert!(!whole("^abc", "xabc"));
    assert!(whole("abc$", "abc"));
    assert!(!whole("abc$", "abcx"));
    assert!(whole("^abc$", "abc"));
    assert!(!whole("^b", "ab"));
    assert_eq!(found("^abc", "xabc"), "none");
    assert_eq!(found("abc$", "xxabc"), "2-5");
    assert_eq!(matches_any("^abc", "xabc"), false);
    assert!(matches_any("abc$", "xxabc"));
    assert_eq!(found("b", "ab"), "1-2");
}

#[test]
fn classes_read_ranges_complements_and_the_digit_word_and_space_escapes() {
    assert!(whole("[a-z]+", "abc"));
    assert!(!whole("[a-z]+", "abC"));
    assert!(whole("[^0-9]+", "abc!"));
    assert!(!whole("[^0-9]+", "ab1"));
    assert!(whole("\\d+", "0123"));
    assert!(!whole("\\d+", "12a"));
    assert!(whole("\\w+", "a_1"));
    assert!(!whole("\\w+", "a-b"));
    assert!(whole("\\s+", " \t\n"));
    assert!(!whole("\\s+", " a"));
    assert!(whole("[abc]+", "cab"));
    assert!(!whole("[abc]+", "cad"));
}

#[test]
fn quantifiers_are_greedy_over_one_atom_or_a_group() {
    assert!(whole("ab*c", "ac"));
    assert!(whole("ab*c", "abbbc"));
    assert!(!whole("ab*c", "abd"));
    assert!(whole("ab+c", "abc"));
    assert!(!whole("ab+c", "ac"));
    assert!(whole("ab?c", "ac") && whole("ab?c", "abc"));
    assert!(whole("a{2,3}", "aa") && whole("a{2,3}", "aaa"));
    assert!(!whole("a{2,3}", "a"));
    assert!(whole("a{2,}", "aaaa"));
    assert!(whole("(ab)+", "abab"));
    assert!(!whole("(ab)+", "aba"));
}

#[test]
fn alternation_prefers_the_first_branch_at_a_position() {
    assert!(whole("cat|dog", "dog"));
    assert!(whole("cat|dog", "cat"));
    assert!(!whole("cat|dog", "cow"));
    assert_eq!(split("cat|dog|[\\s\\S]", "catxdog"), "cat|x|dog");
    assert!(whole("(a|b){3}", "aba"));
    assert!(!whole("(a|b){3}", "ab"));
    assert_eq!(found("a|ab", "ab"), "0-2");
}

#[test]
fn find_returns_the_leftmost_longest_span_and_find_all_walks_them_in_order() {
    assert_eq!(found("b+", "abbbc"), "1-4");
    assert_eq!(found("a+", "baaaab"), "1-5");
    assert_eq!(found("z", "abc"), "none");
    assert!(matches_any("b+", "abc") && !matches_any("z", "abc"));
    assert_eq!(found_all("[0-9]+", "a12b345c"), "1-3,4-7");
    assert_eq!(found_all("a", "aaa"), "0-1,1-2,2-3");
    assert_eq!(found_all("a*", "ba"), "0-0,1-2");
    assert_eq!(found_all("", "abc"), "0-0,1-1,2-2,3-3");
}

#[test]
fn end_of_input_and_a_lookahead_read_the_real_next_scalar() {
    assert_eq!(found("abc$", "abcx"), "none");
    assert_eq!(found("abc$", "abc"), "0-3");
    assert_eq!(found("$", "abc"), "3-3");
    assert_eq!(found("^$", "abc"), "none");
    assert_eq!(found("^$", ""), "0-0");
    assert_eq!(found("a(?!b)", "ab"), "none");
    assert_eq!(found("a(?!b)", "ac"), "0-1");
    assert_eq!(found("(?!a)", "ba"), "0-0");
    assert_eq!(found("(?!a).", "ba"), "0-1");
    assert_eq!(found_all("$", "abc"), "3-3");
    assert_eq!(found_all("a$", "aa"), "1-2");
    assert_eq!(found_all("a$", "aaa"), "2-3");
    assert_eq!(found_all("(?!a).", "bab"), "0-1,2-3");
    assert_eq!(found("(?!x)", "xxa"), "2-2");
    assert_eq!(found_all("$|x", "xa"), "0-1,2-2");
    assert_eq!(found_all("$", ""), "0-0");
    assert_eq!(matches_any("abc$", "abcx"), false);
    assert!(matches_any("abc$", "xabc"));
}

#[test]
fn pins_every_alternative_to_the_first_byte_instead_of_vanishing() {
    assert_eq!(found("^foo|^bar", "foo"), "0-3");
    assert_eq!(found("^foo|^bar", "bar"), "0-3");
    assert_eq!(found("^foo|^bar", "xxxfoo"), "none");
    assert_eq!(found_all("^a", "aaa"), "0-1");
    assert_eq!(found("(^foo)bar", "foobar"), "0-6");
    assert_eq!(found("(^foo)bar", "xxxfoobar"), "none");
    assert_eq!(found("^(a|b)c", "ac"), "0-2");
    assert!(compiles("^foo|^bar") && compiles("(^foo)bar"));
    assert!(compiles("^foo|bar"));
    assert!(compiles("(^foo)|bar"));
    assert!(compiles("(a|^b)"));
    assert!(found("^foo|bar", "foo") == "0-3" && found("^foo|bar", "xfoo") == "none");
    assert_eq!(found("^foo|bar", "xbar"), "1-4");
}

#[test]
fn a_case_insensitive_class_folds_before_it_complements() {
    assert!(!whole("(?i:[^a])", "a"));
    assert!(!whole("(?i:[^a])", "A"));
    assert!(whole("(?i:[^a])", "b"));
    assert!(whole("(?i:[^a])", "B"));
    assert!(!whole("(?i:[^ab])", "B"));
    assert!(whole("(?i:[^ab])", "c"));
    assert_eq!(found("(?i:[^a])+", "aAab"), "3-4");
}

#[test]
fn i_turns_folding_off_inside_a_folded_group() {
    assert!(!whole("(?-i:a)", "A"));
    assert!(whole("(?-i:a)", "a"));
    assert!(whole("(?i:a(?-i:b))", "Ab"));
    assert!(!whole("(?i:a(?-i:b))", "AB"));
    assert!(whole("(?i:a(?-i:b))", "ab"));
    assert!(!whole("(?i:a(?-i:b))", "aB"));
    assert!(whole("(?i:a)b", "Ab"));
    assert!(!whole("(?i)(?-i)a", "A"));
    assert!(whole("(?i)(?-i)a", "a"));
}

#[test]
fn a_nest_of_bounded_repeats_is_refused_instead_of_exhausting_the_build() {
    let mut nest = "a".to_string();
    for _i in 0..11 {
        nest = format!("({nest}{{64}})");
    }
    assert!(!compiles(&nest));
    assert_eq!(split(&format!("{nest}|[\\s\\S]"), "a"), "REFUSED");
    assert!(compiles("(a{64}){2}"));
    assert!(!compiles("((a{64}){64}){64}"));
}

#[test]
fn find_all_stops_as_soon_as_no_live_start_can_beat_the_match() {
    let mut many = String::new();
    for _i in 0..50000 {
        many.push_str("a");
    }
    match mat("a") {
        Some(m) => {
            let spans = find_all(&m, &many);
            assert_eq!(spans.len(), 50000);
            let last = spans[spans.len() - 1];
            assert!(last.lo == 49999 && last.hi == 50000);
        }
        None => {
            unreachable!();
        }
    }
}

#[test]
fn an_irrational_backtracking_pattern_is_small_in_the_dfa_and_linear_in_the_input() {
    let a25 = "aaaaaaaaaaaaaaaaaaaaaaaaa".to_string();
    assert!(whole("(a?){25}a{25}", &a25));
    assert!(!whole("(a?){25}a{25}", "aaaaaaaaaaaaaaaaaaaaaaaa"));
    // Captured variable single-set sequences (`required >= 8`, `max >= 16`) lower directly to
    // `CountedRun` (0 DFA states); shorter ones remain small in the DFA.
    assert_eq!(states("(a?){25}a{25}"), 0);
    assert!(
        (if let Some(m) = mat("(a?){25}a{25}")
            && matches!(
                m.prog.run,
                Some(CountedRun {
                    min: 25,
                    max: 50,
                    single: 97,
                    ..
                })
            )
        {
            true
        } else {
            false
        })
    );
    assert!(states("(a?){7}a{7}") > 0 && states("(a?){7}a{7}") < 64);
    let mut long = String::new();
    for _i in 0..2000 {
        long.push_str("b");
    }
    for _i in 0..25 {
        long.push_str("a");
    }
    assert!(matches_any("(a?){25}a{25}", &long));
    let mut once = "aaaaaaaaaaaaaaaaaaaaaaaaa".to_string();
    once.push_str("b");
    assert_eq!(
        split("(a?){25}a{25}|[\\s\\S]", &once),
        "aaaaaaaaaaaaaaaaaaaaaaaaa|b"
    );
}

#[test]
fn wide_scalars_are_one_symbol_and_the_pinned_rows_answer_p_and_simple_folds() {
    assert!(whole_wide("é", "é"));
    assert!(whole_wide("東京", "東京"));
    assert!(!whole_wide("東京", "東"));
    assert!(whole_wide(".", "東"));
    assert!(!whole_wide(".", "\n"));
    assert!(whole_wide("\\p{L}+", "héllo"));
    assert!(!whole_wide("\\p{L}+", "h3llo"));
    assert!(whole_wide("\\p{Lo}+", "東京"));
    assert!(whole_wide("(?i:s)", "ſ"));
    assert!(!whole("(?i:s)", "ſ"));
}

#[test]
fn the_parser_names_what_it_refuses_instead_of_guessing() {
    assert!(compiles("^abc$"));
    assert!(!compiles("("));
    assert!(!compiles(")"));
    assert!(!compiles("[a"));
    assert!(!compiles("*a"));
    assert!(!compiles("a{3,2}"));
    assert!(compiles("a{70}"));
    // The unroll budget is 4,096 copies: a four-digit bound compiles, a wider span is refused.
    assert!(compiles("a{1025}"));
    assert!(compiles("a{1,4096}"));
    assert!(!compiles("a{4097}"));
    assert!(!compiles("a{1,4098}"));
    assert!(compiles("a*?"));
    assert!(!compiles("(?!ab)"));
    assert!(!compiles("(?<=a)b"));
    assert!(compiles("\\A"));
    assert!(compiles("\\z"));
    assert!(!compiles("[\\b]"));
    assert_eq!(split("\\ba", "a"), "REFUSED");
    assert!(!compiles("\\1"));
    assert!(compiles("a^b") && !matches_any("a^b", "ab"));
    assert!(!compiles("[z-a]"));
    assert_eq!(split("(", "abc"), "REFUSED");
    assert_eq!(split("ab", "abc"), "REFUSED");
    assert_eq!(split("^a", "a"), "REFUSED");
}

#[test]
fn is_match_bytes_scans_raw_lines_like_find_scans_a_str() {
    match mat("fn [a-z_]+\\(|[0-9]{4,}") {
        Some(m) => {
            assert!(m.fast);
            let hit = bytes_of("  fn main(x) {");
            assert!(is_match_bytes(&m, &hit[..]));
            let miss = bytes_of("fn main");
            assert!(!is_match_bytes(&m, &miss[..]));
            let date = bytes_of("in 1984 ok");
            assert!(is_match_bytes(&m, &date[..]));
            let empty = bytes_of("");
            assert!(!is_match_bytes(&m, &empty[..]));
        }
        None => {
            unreachable!();
        }
    }
}

#[test]
fn is_match_bytes_anchors_to_the_bytes_it_is_given_and_refuses_broken_utf_8() {
    match mat("^[a-z_]+:") {
        Some(m) => {
            let start = bytes_of("hello:");
            assert!(is_match_bytes(&m, &start[..]));
            let late = bytes_of(" hello:");
            assert!(!is_match_bytes(&m, &late[..]));
        }
        None => {
            unreachable!();
        }
    }
    match mat(".") {
        Some(m) => {
            let wide = bytes_of("é");
            assert!(is_match_bytes(&m, &wide[..]));
            let broken = raw_bytes(&vec![240]);
            assert!(!is_match_bytes(&m, &broken[..]));
            let empty = bytes_of("");
            assert!(!is_match_bytes(&m, &empty[..]));
        }
        None => {
            unreachable!();
        }
    }
    match mat("$") {
        Some(m) => {
            let empty = bytes_of("");
            assert!(is_match_bytes(&m, &empty[..]));
            let text = bytes_of("abc");
            assert!(is_match_bytes(&m, &text[..]));
        }
        None => {
            unreachable!();
        }
    }
}

/// The skip a pattern's unanchored table stores, as `byte:N`, `range:lo-span`, `none` or `REFUSED`.
pub fn skip_of(p: &str) -> String {
    match mat(p) {
        Some(m) => match m.skip {
            SkipKind::Byte { b } => format!("byte:{b}"),
            SkipKind::Byte2 { a, b } => format!("byte2:{a},{b}"),
            SkipKind::Byte3 { a, b, c } => format!("byte3:{a},{b},{c}"),
            SkipKind::Fold2 { a, b } => format!("fold2:{a},{b}"),
            SkipKind::Fold3 { a, b, c } => format!("fold3:{a},{b},{c}"),
            SkipKind::Range { lo, span } => format!("range:{lo}-{span}"),
            SkipKind::None => "none".to_string(),
        },
        None => "REFUSED".to_string(),
    }
}

/// Whether `p` matches the raw bytes `xs`.
pub fn hits_bytes(p: &str, xs: &[u8]) -> bool {
    match mat(p) {
        Some(m) => {
            let data = raw_bytes(xs);
            is_match_bytes(&m, &data[..])
        }
        None => false,
    }
}

// A byte pattern may begin with one byte or a small range of them; every other byte steps back
// to the start state, so a search may jump over it without stepping the DFA.
#[test]
fn a_search_notes_the_bytes_that_can_begin_a_match_and_skips_the_rest() {
    assert_eq!(skip_of("[0-9]{4,}"), "range:48-9");
    assert_eq!(skip_of("[A-Z]{4,}"), "range:65-25");
    assert_eq!(skip_of("\\d{4}-\\d{2}-\\d{2}"), "range:48-9");
    assert_eq!(skip_of("fn [a-z_]+\\("), "byte:102");
    assert_eq!(skip_of("struct|enum"), "byte2:101,115");
    assert_eq!(skip_of("error|warn|fatal"), "byte3:101,102,119");
    assert_eq!(skip_of("(?i)foo|bar|baz"), "fold2:98,102");
    assert_eq!(skip_of("(?i)error|warn|fatal"), "fold3:101,102,119");
    assert_eq!(skip_of("[a-zA-Z0-9_]"), "none");
    assert_eq!(skip_of("fn [a-z_]+\\(|[0-9]{4,}"), "none");
    assert_eq!(skip_of("é"), "none");
    assert_eq!(skip_of("a*"), "none");
    assert_eq!(skip_of("."), "none");
}

#[test]
fn a_skip_finds_the_same_answer_the_str_search_does() {
    let mut pats: Vec<String> = Vec::new();
    pats.push("[0-9]{4,}".to_string());
    pats.push("[A-Z]{4,}".to_string());
    pats.push("[a-z]{3,}".to_string());
    pats.push("struct|enum".to_string());
    pats.push("fn [a-z_]+\\(".to_string());
    pats.push("\\d{4}-\\d{2}-\\d{2}".to_string());
    pats.push("[a-zA-Z0-9_]+".to_string());
    pats.push(".".to_string());
    let mut lines: Vec<String> = Vec::new();
    lines.push("fn main(x) {".to_string());
    lines.push("in 1984 ok".to_string());
    lines.push("2026-12-06".to_string());
    lines.push("ABCDE and abcde".to_string());
    lines.push("ééé 12".to_string());
    lines.push("_x9".to_string());
    lines.push("emum strum AbCD 198".to_string());
    for i in 0..pats.len() {
        match mat(&pats[i]) {
            Some(m) => {
                for j in 0..lines.len() {
                    let data = bytes_of(&lines[j]);
                    assert_eq!(is_match_bytes(&m, &data[..]), is_match(&m, &lines[j]));
                }
            }
            None => {
                unreachable!();
            }
        }
    }
    let mut short = vec![48; 3];
    short.push(240);
    assert!(!hits_bytes("[0-9]{4,}", &short));
    assert!(!hits_bytes("[0-9]{4,}", &vec![128]));
    let mut odd = vec![65; 3];
    odd.push(192);
    odd.push(175);
    assert!(!hits_bytes("[A-Z]{4,}", &odd));
    let mut middle: Vec<u8> = Vec::new();
    middle.push(97);
    middle.push(98);
    middle.push(240);
    middle.push(49);
    middle.push(50);
    middle.push(51);
    middle.push(52);
    assert!(hits_bytes("[0-9]{4,}", &middle));
    assert!(hits_bytes("[0-9]{4,}", &text_buf("é1984")));
    assert!(hits_bytes("[A-Z]{4,}", &text_buf("éABCD")));
    assert!(hits_bytes("[0-9]{4,}", &text_buf("abcdefghijklmnop 1984")));
    assert!(!hits_bytes(
        "[0-9]{4,}",
        &text_buf("abcdefghijklmnop qrstuvwxyz")
    ));
    assert!(hits_bytes(
        "fn [a-z_]+\\(",
        &text_buf("aaaaaaaaaaaafn main(")
    ));
    assert!(!hits_bytes(
        "fn [a-z_]+\\(",
        &text_buf("aaaaaaaaaaaaaaaaaaaaa")
    ));
    let mut lead: Vec<u8> = Vec::new();
    lead.push(240);
    lead.push(102);
    lead.push(110);
    lead.push(32);
    assert!(!hits_bytes("fn [a-z_]+\\(", &lead));
}

#[test]
fn end_stops_at_ill_formed_utf_8_instead_of_trapping_or_reading_an_overlong_form() {
    match pat("a/|[\\s\\S]") {
        Some(c) => {
            let sc = scanner(&c);
            let lead = vec![240];
            let mut half: Vec<u8> = Vec::new();
            half.push(240);
            half.push(159);
            let stray = vec![128];
            let mut overlong: Vec<u8> = Vec::new();
            overlong.push(97);
            overlong.push(192);
            overlong.push(175);
            let lead_b = raw_bytes(&lead);
            let half_b = raw_bytes(&half);
            let stray_b = raw_bytes(&stray);
            let overlong_b = raw_bytes(&overlong);
            assert_eq!(end(&sc, &lead_b[..], 0), 1);
            assert_eq!(end(&sc, &half_b[..], 0), 2);
            assert_eq!(end(&sc, &stray_b[..], 0), 1);
            assert_eq!(end(&sc, &overlong_b[..], 0), 1);
            assert_eq!(end(&sc, &overlong_b[..], 1), 3);
        }
        None => {
            unreachable!();
        }
    }
}

#[test]
fn end_open_waits_for_the_bytes_that_decide_a_piece() {
    assert_eq!(open_prefix("ab|[\\s\\S]", "ab", 1), "pending");
    assert_eq!(open_prefix("ab|[\\s\\S]", "abx", 3), "at:2");
    assert_eq!(open_prefix("a+|[\\s\\S]", "aab", 3), "at:2");
    assert_eq!(open_prefix("\\s+|\\p{L}+|[\\s\\S]", "Hi there!", 3), "at:2");
    assert_eq!(open_prefix("é|[\\s\\S]", "é", 1), "pending");
    assert_eq!(open_prefix("é|[\\s\\S]", "éx", 3), "at:2");
}

// An incomplete scalar that is already ill-formed can never gain a byte that repairs it, so
// `end_open` answers `At` now instead of holding the piece open forever. The genuine partial
// prefixes — a bare lead, a lead plus one good continuation — still wait.
#[test]
fn end_open_ends_a_doomed_utf_8_prefix_instead_of_waiting_for_an_impossible_byte() {
    let p = "a|[\\s\\S]".to_string();
    // Stray continuation, overlong lead, lead past U+10FFFF: no later byte rescues any of them.
    assert_eq!(open_bytes(&p, &vec![128]), "at:1");
    assert_eq!(open_bytes(&p, &vec![192]), "at:1");
    assert_eq!(open_bytes(&p, &vec![193]), "at:1");
    assert_eq!(open_bytes(&p, &vec![245]), "at:1");
    // `E0 80`/`E0 9F` and `F0 80` are overlong, `ED A0` is a surrogate, `F4 90` is past U+10FFFF,
    // `E2 a` breaks the continuation chain, and `F0 9F a` breaks byte three.
    let mut e0: Vec<u8> = Vec::new();
    e0.push(224);
    e0.push(128);
    assert_eq!(open_bytes(&p, &e0), "at:2");
    let mut e0_9f: Vec<u8> = Vec::new();
    e0_9f.push(224);
    e0_9f.push(159);
    assert_eq!(open_bytes(&p, &e0_9f), "at:2");
    let mut ed: Vec<u8> = Vec::new();
    ed.push(237);
    ed.push(160);
    assert_eq!(open_bytes(&p, &ed), "at:2");
    let mut f0_80: Vec<u8> = Vec::new();
    f0_80.push(240);
    f0_80.push(128);
    assert_eq!(open_bytes(&p, &f0_80), "at:2");
    let mut f4_90: Vec<u8> = Vec::new();
    f4_90.push(244);
    f4_90.push(144);
    assert_eq!(open_bytes(&p, &f4_90), "at:2");
    let mut e2a: Vec<u8> = Vec::new();
    e2a.push(226);
    e2a.push(97);
    assert_eq!(open_bytes(&p, &e2a), "at:2");
    let mut f0a: Vec<u8> = Vec::new();
    f0a.push(240);
    f0a.push(159);
    f0a.push(97);
    assert_eq!(open_bytes(&p, &f0a), "at:3");
    // Viable partial prefixes — including the valid boundary of every special row — still wait.
    assert_eq!(open_bytes(&p, &vec![195]), "pending");
    assert_eq!(open_bytes(&p, &vec![244]), "pending");
    let mut e0_a0: Vec<u8> = Vec::new();
    e0_a0.push(224);
    e0_a0.push(160);
    assert_eq!(open_bytes(&p, &e0_a0), "pending");
    let mut ed_9f: Vec<u8> = Vec::new();
    ed_9f.push(237);
    ed_9f.push(159);
    assert_eq!(open_bytes(&p, &ed_9f), "pending");
    let mut f0_90: Vec<u8> = Vec::new();
    f0_90.push(240);
    f0_90.push(144);
    assert_eq!(open_bytes(&p, &f0_90), "pending");
    let mut f4_8f: Vec<u8> = Vec::new();
    f4_8f.push(244);
    f4_8f.push(143);
    assert_eq!(open_bytes(&p, &f4_8f), "pending");
    let mut f0: Vec<u8> = Vec::new();
    f0.push(240);
    f0.push(159);
    f0.push(152);
    assert_eq!(open_bytes(&p, &f0), "pending");
}

// A decoded table whose first entry stops immediately reports a piece ending at 0 on both
// multi-byte and single-byte inputs, even before trailing partial or invalid UTF-8 bytes.
#[test]
fn end_open_reports_an_end_at_0_from_a_table_whose_first_row_stops_there() {
    let runs = vec![Run { lo: 0, hi: 0 }; 2];
    let edges = vec![Edge { raw: 0 }; 512];
    let Some(sc) = Scanner::from_tables(&[0; 128], 128, edges, Vec::new(), vec![0], runs) else {
        unreachable!();
        return;
    };
    for sample in &[bytes_of("aa"), bytes_of("a")] {
        match end_open(&sc, &sample[..], 0) {
            Cut::At { end: hi } => {
                assert_eq!(hi, 0);
            }
            Cut::Pending => {
                unreachable!();
            }
        }
    }
    let mut tail_partial: Vec<u8> = Vec::new();
    tail_partial.push(97);
    tail_partial.push(195);
    match end_open(&sc, &tail_partial[..2], 0) {
        Cut::At { end: hi } => {
            assert_eq!(hi, 0);
        }
        Cut::Pending => {
            unreachable!();
        }
    }
    let mut tail_bad: Vec<u8> = Vec::new();
    tail_bad.push(97);
    tail_bad.push(128);
    assert_eq!(end(&sc, &tail_bad[..2], 0), 0);
    match end_open(&sc, &tail_bad[..2], 0) {
        Cut::At { end: hi } => {
            assert_eq!(hi, 0);
        }
        Cut::Pending => {
            unreachable!();
        }
    }
}

// A start past the buffer names no position in it: no read past the end, no trap, and the
// piece it reports ends exactly at `d.len`.
#[test]
fn end_and_end_open_stop_at_the_buffer_for_a_start_past_it() {
    match pat("\\s+|[\\s\\S]") {
        Some(c) => {
            let sc = scanner(&c);
            let data = bytes_of("abc");
            let b = &data[..];
            assert_eq!(end(&sc, b, 3), 3);
            assert_eq!(end(&sc, b, 4), 3);
            assert_eq!(end(&sc, b, 100), 3);
            match end_open(&sc, b, 7) {
                Cut::At { end: hi } => {
                    assert_eq!(hi, 3);
                }
                Cut::Pending => {
                    unreachable!();
                }
            }
        }
        None => {
            unreachable!();
        }
    }
}

// `reader` reads `columns[columns.len() - 1]` and every class before indexing, so its check has to
// refuse a hostile table first rather than trap on one.
#[test]
fn reader_tables_valid_refuses_a_table_or_class_map_that_disagrees() {
    let mut cols: Vec<u8> = Vec::new();
    cols.push(0);
    cols.push(1);
    let edges = vec![0; 4];
    let t = Table {
        states: 2,
        stride: 2,
        columns: cols.clone(),
        edges: edges.clone(),
    };
    let alphabet = Alphabet {
        ascii: [0; 128],
        pages: Vec::new(),
        cells: vec![1],
        raw_ill: false,
    };
    assert!(reader_tables_valid(&t, &alphabet));
    // Minimizing can merge every class into one column, so a one-column table is still a table.
    let one_col = vec![0];
    let one_table = Table {
        states: 2,
        stride: 1,
        columns: one_col,
        edges: vec![1; 2],
    };
    let one_alphabet = Alphabet {
        ascii: [0; 128],
        pages: Vec::new(),
        cells: vec![0],
        raw_ill: false,
    };
    assert!(reader_tables_valid(&one_table, &one_alphabet));
    // A class map that names a column the table does not have.
    let wide_cell = Alphabet {
        ascii: [0; 128],
        pages: Vec::new(),
        cells: vec![2],
        raw_ill: false,
    };
    assert!(!reader_tables_valid(&t, &wide_cell));
    // An ASCII class out of range.
    let mut bad_ascii = Alphabet {
        ascii: [0; 128],
        pages: Vec::new(),
        cells: vec![0],
        raw_ill: false,
    };
    bad_ascii.ascii[65] = 7;
    assert!(!reader_tables_valid(&t, &bad_ascii));
    // The EOF column has to fit inside one 256-entry edge row.
    let mut bad_cols: Vec<u8> = Vec::new();
    bad_cols.push(0);
    bad_cols.push(130);
    let t_eof = Table {
        states: 2,
        stride: 2,
        columns: bad_cols,
        edges: edges.clone(),
    };
    assert!(!reader_tables_valid(&t_eof, &alphabet));
    // One short edge row.
    let short = vec![0; 3];
    let t_short = Table {
        states: 2,
        stride: 2,
        columns: cols,
        edges: short,
    };
    assert!(!reader_tables_valid(&t_short, &alphabet));
    // Minimizing may leave more column names than one edge row is wide: three names, one column.
    let mut merged_cols: Vec<u8> = Vec::new();
    merged_cols.push(0);
    merged_cols.push(0);
    merged_cols.push(0);
    let merged = Table {
        states: 2,
        stride: 1,
        columns: merged_cols,
        edges: vec![1; 2],
    };
    let merged_alphabet = Alphabet {
        ascii: [0; 128],
        pages: Vec::new(),
        cells: vec![0],
        raw_ill: false,
    };
    assert!(reader_tables_valid(&merged, &merged_alphabet));
    // `states * stride` overflows `u64` for a hostile stride: refuse it without trapping.
    let huge = Table {
        states: 2,
        stride: usize::MAX,
        columns: vec![0],
        edges: vec![1; 2],
    };
    assert!(!reader_tables_valid(&huge, &merged_alphabet));
}

// One dead branch has a sibling: the witness must contain only symbols from its own path.
#[test]
fn independent_path_witnesses_and_bounded_versus_stalled_replay() {
    let mut cols = Vec::new();
    cols.push(0);
    cols.push(1);
    cols.push(2);
    let mut edges = vec![1; 12];
    edges[3] = 4;
    edges[4] = 6;
    edges[9] = 0;
    let t = Table {
        states: 4,
        stride: 3,
        columns: cols.clone(),
        edges,
    };
    let mut alpha = vec![97];
    alpha.push(98);
    assert_eq!(
        uncovered(&t, &alpha),
        "uncovered class path: 1 0; input: ba"
    );
    let mut ok = vec![1; 6];
    ok[3] = 2;
    ok[4] = 2;
    let looped = Table {
        states: 2,
        stride: 3,
        columns: cols.clone(),
        edges: ok,
    };
    assert_eq!(work_check(&looped, &alpha), "");
    let mut bad = vec![0; 6];
    bad[3] = 2;
    bad[4] = 2;
    let stalled = Table {
        states: 2,
        stride: 3,
        columns: cols.clone(),
        edges: bad,
    };
    assert!(work_check(&stalled, &alpha).len() > 0);
}

// Preserve branch and child order, including the trailing empty alternative.
#[test]
fn closing_a_frame_preserves_series_and_choice_order_and_empty_branches() {
    let mut p = pat_parser("", false);
    let mut f = pat_frame(
        0,
        Flags {
            icase: false,
            unicode: true,
            dotall: false,
            multiline: false,
            crlf: false,
            extended: false,
            swap_greed: false,
        },
        FrameKind::Plain,
    );
    let mut first = f.alts.pop().unwrap();
    first.push(17);
    first.push(29);
    f.alts.push(first);
    f.alts.push(vec![31]);
    f.alts.push(Vec::new());
    let root = pat_frame_part(&mut p, &mut f).unwrap();
    assert!(root == 2 && p.parts.len() == 3);
    let seq = match &p.parts[0] {
        Part::Series { kids } => kids.len() == 2 && kids[0] == 17 && kids[1] == 29,
        _ => false,
    };
    let choice = match &p.parts[root] {
        Part::Choice { kids } => kids.len() == 3 && kids[0] == 0 && kids[1] == 31 && kids[2] == 1,
        _ => false,
    };
    assert!(seq && choice && matches!(p.parts[1], Part::Nothing));
}

/// A splitter for `text` over `u`, using the compact ASCII class map (`fast`) or the full
/// two-stage page map. Only a test needs both spellings of one pattern at once.
pub fn alpha_scanner(text: &str, u: &Unicode, fast: bool) -> Option<Scanner> {
    let got: Option<Parsed> = match (|| Ok(Some(parse(text, u)?)))() {
        Ok(v) => v,
        Err(Refused { .. }) => None,
    };
    let parsed = match &got {
        Some(x) => x.clone(),
        None => {
            return None;
        }
    };
    let words = pat_sig_words(parsed.sets.len());
    let mut sig = vec![0; words];
    let split = pat_partition(&parsed.sets, &mut sig, words);
    let pieces = pat_compact(&split, &mut sig, words);
    let count = sig.len() / words;
    let masks = pat_masks(&sig, words, parsed.sets.len());
    let all: usize = if count + 1 >= 64 {
        usize::MAX
    } else {
        (1 << (count + 1)) - 1
    };
    let mut n = nfa();
    let done = accept(&mut n);
    let start = pat_lower(
        &mut n,
        &parsed.parts,
        parsed.root,
        &masks,
        1 << count,
        all,
        pat_strict_not(&parsed),
        done,
    );
    let compact = pat_alphabet(&pieces);
    let alphabet = if fast {
        compact
    } else {
        pat_alphabet_pages(&pieces, &compact.ascii)
    };
    let reps = pat_representatives(&pieces, count);
    match compile(&n, start, &reps) {
        Build::Ready { table } => Some(reader(&table, &alphabet)),
        Build::Refused { .. } => None,
    }
}

/// Every piece end over `b`, joined by `|`.
pub fn alpha_splits(sc: &Scanner, b: &[u8]) -> String {
    let mut out = String::new();
    let mut at: usize = 0;
    loop {
        if at >= b.len() {
            break;
        }
        let hi = end(sc, b, at);
        if at > 0 {
            out.push_str("|");
        }
        regex_decimal(&mut out, hi);
        if hi <= at {
            out.push_str("!");
            break;
        }
        at = hi;
    }
    out
}

/// Assert the compact and page maps split every text and broken scalar identically.
pub fn alpha_same(p: &str) -> bool {
    let fast: Option<Scanner> = alpha_scanner(p, &ascii(), true);
    let full: Option<Scanner> = alpha_scanner(p, &ascii(), false);
    match &fast {
        Some(fs) => match &full {
            Some(gs) => {
                let mut texts: Vec<String> = Vec::new();
                texts.push("a".to_string());
                texts.push("é".to_string());
                texts.push("東京".to_string());
                texts.push("fn main(x)".to_string());
                texts.push("1984-12-06".to_string());
                texts.push("hello:".to_string());
                texts.push("aAab".to_string());
                for j in 0..texts.len() {
                    let data = bytes_of(&texts[j]);
                    if alpha_splits(fs, &data[..]) != alpha_splits(gs, &data[..]) {
                        return false;
                    }
                }
                let lead = raw_bytes(&vec![240]);
                let stray = raw_bytes(&vec![128]);
                let mut overlong = Vec::with_capacity(4);
                overlong.push(192);
                overlong.push(175);
                let mut truncated = Vec::with_capacity(4);
                truncated.push(233);
                truncated.push(97);
                if alpha_splits(fs, &lead[..]) != alpha_splits(gs, &lead[..]) {
                    return false;
                }
                if alpha_splits(fs, &stray[..]) != alpha_splits(gs, &stray[..]) {
                    return false;
                }
                if alpha_splits(fs, &overlong[..]) != alpha_splits(gs, &overlong[..]) {
                    return false;
                }
                if alpha_splits(fs, &truncated[..]) != alpha_splits(gs, &truncated[..]) {
                    return false;
                }
                true
            }
            None => false,
        },
        None => false,
    }
}

#[test]
fn the_compact_ascii_alphabet_splits_utf_8_exactly_like_the_full_page_map() {
    let mut pats: Vec<String> = Vec::new();
    pats.push(".|[\\s\\S]".to_string());
    pats.push("[^a]|[\\s\\S]".to_string());
    pats.push("(?i:[^a])|[\\s\\S]".to_string());
    pats.push("fn [a-z_]+\\(|[\\s\\S]".to_string());
    pats.push("struct|enum|[\\s\\S]".to_string());
    pats.push("[0-9]{4,}|[\\s\\S]".to_string());
    for i in 0..pats.len() {
        assert!(alpha_same(&pats[i]));
    }
}

#[test]
fn an_exploding_ordered_subset_construction_refuses_instead_of_interning_it_all() {
    assert!(compiles("(a|b)*a"));
    assert!(!compiles("(a|b)*a(a|b){20}"));
    assert_eq!(split("(a|b)*a(a|b){20}|[\\s\\S]", "a"), "REFUSED");
    assert_eq!(found(".", "é"), "0-2");
    assert_eq!(found("[^a]", "é"), "0-2");
    assert_eq!(found("(?i:[^a])", "é"), "0-2");
    assert_eq!(found_all(".", "é東"), "0-2,2-5");
    assert_eq!(found("fn [a-z_]+\\(", "fn main(x)"), "0-8");
    assert_eq!(found("^[a-z_]+:", "hello:"), "0-6");
}

#[test]
fn a_broken_lead_byte_is_never_decoded_as_a_wide_scalar() {
    let got: Option<Compiled> = match (|| Ok(Some(pattern("é+|[\\s\\S]", &wide())?)))() {
        Ok(v) => v,
        Err(Refused { .. }) => None,
    };
    match &got {
        Some(comp) => {
            let sc = scanner(comp);
            let mut stray = Vec::with_capacity(4);
            stray.push(163);
            stray.push(169);
            stray.push(98);
            let mut spur = Vec::with_capacity(6);
            spur.push(248);
            spur.push(144);
            spur.push(128);
            spur.push(128);
            spur.push(98);
            let mut good = Vec::with_capacity(3);
            good.push(195);
            good.push(169);
            assert_eq!(wide_class(&sc, &stray[..], 0, 2), WIDE_NONE);
            assert_eq!(wide_class(&sc, &spur[..], 0, 4), WIDE_NONE);
            assert!(wide_class(&sc, &good[..], 0, 2) != WIDE_NONE);
            assert_eq!(end(&sc, &stray[..], 0), 3);
        }
        None => {
            unreachable!();
        }
    }
}

#[test]
fn a_repeat_at_the_node_cap_refuses_instead_of_writing_past_the_nfa() {
    assert!(!compiles("(((a{64}){64}){4})*"));
    assert!(!compiles("((((a{64}){64}){4})*|[\\s\\S])"));
}

#[test]
fn an_oversized_or_surrogate_x_is_refused_not_trapped() {
    assert!(!compiles("\\x{10000000000000000}"));
    assert!(!compiles("\\x{110000}"));
    assert!(!compiles("\\x{D800}"));
    assert!(!compiles("\\x{DFFF}"));
    assert!(compiles("\\x{E000}"));
    assert!(compiles("\\x{1F600}"));
    assert!(!compiles("a{}"));
    assert!(!compiles("a{,}"));
    assert!(compiles("a{0}"));
    assert!(compiles("a{0,}"));
}

/// `p`'s matcher over the wide rows, or `None` when it is refused.
pub fn mat_wide(p: &str) -> Option<Matcher> {
    match (|| {
        Ok(Some(Matcher::compile_with_unicode(
            p,
            &wide(),
            CompileOptions::default(),
        )?))
    })() {
        Ok(v) => v,
        Err(Refused { .. }) => None,
    }
}

/// Whether `p`, compiled over the wide rows, matches the raw bytes of `s`.
pub fn hits_wide(p: &str, s: &str) -> bool {
    match mat_wide(p) {
        Some(m) => {
            let data = bytes_of(s);
            is_match_bytes(&m, &data[..])
        }
        None => false,
    }
}

/// Whether `p`, compiled over the wide rows, matches anywhere in `s`.
pub fn search_wide(p: &str, s: &str) -> bool {
    match mat_wide(p) {
        Some(m) => is_match(&m, s),
        None => false,
    }
}

/// Whether `p`'s flat byte scan answers exactly what the decoded line's search answers, on
/// every line: the one law a fast path may never break.
pub fn byte_parity(p: &str, lines: &[String]) -> bool {
    match mat(p) {
        Some(m) => {
            for i in 0..lines.len() {
                let data = bytes_of(&lines[i]);
                if is_match_bytes(&m, &data[..]) != is_match(&m, &lines[i]) {
                    return false;
                }
            }
            true
        }
        None => false,
    }
}

#[test]
fn a_pattern_holding_a_wide_scalar_never_takes_the_flat_byte_scan() {
    let mut pats: Vec<String> = Vec::new();
    pats.push("é".to_string());
    pats.push("[^é]".to_string());
    pats.push("é|東".to_string());
    pats.push("é+".to_string());
    let mut lines: Vec<String> = Vec::new();
    lines.push("é".to_string());
    lines.push("xéy".to_string());
    lines.push("e".to_string());
    lines.push("ab".to_string());
    lines.push("東京".to_string());
    lines.push("東 and é".to_string());
    lines.push(String::new());
    for i in 0..pats.len() {
        match mat(&pats[i]) {
            Some(m) => {
                assert!(!m.fast);
            }
            None => {
                unreachable!();
            }
        }
        assert!(byte_parity(&pats[i], &lines));
    }
    assert!(hits_bytes("é", &text_buf("xéy")));
    assert!(!hits_bytes("é", &text_buf("e")));
    assert!(hits_bytes("é", &text_buf("é")));
    assert!(!hits_bytes("[^é]", &text_buf("é")));
    assert!(hits_bytes("[^é]", &text_buf("ab")));
    assert!(!hits_bytes("é|東", &text_buf("x")));
    assert!(hits_bytes("é|東", &text_buf("東")));
}

#[test]
fn a_wide_class_map_answers_p_through_the_byte_scan_too() {
    let mut pats: Vec<String> = Vec::new();
    pats.push("\\p{L}+".to_string());
    pats.push("\\p{Lo}+".to_string());
    let mut lines: Vec<String> = Vec::new();
    lines.push("héllo".to_string());
    lines.push("h3llo".to_string());
    lines.push("東京".to_string());
    lines.push("東1".to_string());
    for i in 0..pats.len() {
        match mat_wide(&pats[i]) {
            Some(m) => {
                assert!(!m.fast);
                for j in 0..lines.len() {
                    let data = bytes_of(&lines[j]);
                    assert_eq!(is_match_bytes(&m, &data[..]), is_match(&m, &lines[j]));
                }
            }
            None => {
                unreachable!();
            }
        }
    }
    assert!(hits_wide("\\p{L}+", "héllo"));
    assert!(hits_wide("\\p{L}+", "h3llo"));
    assert!(!hits_wide("\\p{L}+", "123"));
    assert!(search_wide("\\p{L}+", "héllo"));
}

#[test]
fn the_wide_column_reaches_the_scanner_s_own_row_not_an_ascii_slot() {
    assert_eq!(split(".|[\\s\\S]", "é"), "é");
    assert_eq!(split("é|[\\s\\S]", "éxé"), "é|x|é");
    assert_eq!(split("[\\s\\S]", "é東京"), "é|東|京");
    assert_eq!(split("é+|[\\s\\S]", "ééx"), "éé|x");
    assert_eq!(split("[^x]|[\\s\\S]", "é金"), "é|金");
    assert_eq!(split_wide("\\p{L}+|[\\s\\S]", "hé!"), "hé|!");
}

/// `p` split over `s` against the wide rows, joined by `|`.
pub fn split_wide(p: &str, s: &str) -> String {
    let got: Option<Compiled> = match (|| Ok(Some(pattern(p, &wide())?)))() {
        Ok(v) => v,
        Err(Refused { .. }) => None,
    };
    match &got {
        Some(c) => pieces(c, s),
        None => "REFUSED".to_string(),
    }
}

#[test]
fn a_flat_scan_matches_valid_prefixes_before_invalid_utf_8_without_consuming_broken_bytes() {
    let mut early: Vec<u8> = Vec::new();
    early.push(97);
    early.push(128);
    assert!(hits_bytes("a*", &early));
    assert!(!hits_bytes("a+$", &early));
    assert!(!hits_bytes("^a*$", &early));
    assert!(matches!(
        find_bytes(
            &Matcher::compile_with_unicode("a*$", &ascii(), CompileOptions::default()).unwrap(),
            &early[..]
        ),
        Some(Span { lo: 2, hi: 2 })
    ));
    let mut pure: Vec<u8> = Vec::new();
    pure.push(97);
    pure.push(98);
    pure.push(128);
    assert!(hits_bytes("a.*", &pure));
    assert!(hits_bytes("a[\\s\\S]*", &pure));
    assert!(!hits_bytes("a.*$", &pure));
    let m_dot = Matcher::compile_with_unicode("a.*", &ascii(), CompileOptions::default()).unwrap();
    let sp: Option<Span> = find_bytes(&m_dot, &pure[..]);
    assert!(matches!(sp, Some(Span { lo: 0, hi: 2 })));
    let mut tail: Vec<u8> = Vec::new();
    tail.push(97);
    tail.push(240);
    tail.push(159);
    assert!(hits_bytes("a*", &tail));
    assert!(hits_bytes("a*", &text_buf("aaa")));
    assert!(hits_bytes("a.*", &text_buf("abc")));
    let mut good: Vec<u8> = Vec::new();
    good.push(97);
    good.push(195);
    good.push(169);
    assert!(hits_bytes("a*", &good));
}

#[test]
fn prefilter_extracts_fixed_gap_pairs_rare_single_bytes_with_masks_and_stays_none_when_optional() {
    // ISO date -> fixed-gap pair `('-', '-', gap = 3)` with digit adjacent masks.
    let dm = Matcher::compile_with_unicode(
        "[0-9]{4}-[0-9]{2}-[0-9]{2}",
        &ascii(),
        CompileOptions::default(),
    )
    .unwrap();
    match dm.prefilter {
        Prefilter::Pair {
            first,
            b2,
            fold2,
            gap,
            min_after2,
            prev2,
            next2,
        } => {
            assert!(first.b == b'-' && !first.fold && b2 == 45 && !fold2);
            assert!(gap == 3 && first.min_before == 4 && min_after2 == 2);
            assert!(first.prev.allows(48) && first.prev.allows(57) && !first.prev.allows(45));
            assert!(prev2.allows(53) && next2.allows(49) && !next2.allows(97));
        }
        _ => {
            unreachable!();
        }
    }
    // Repeated fixed-width group `([0-9]{2}-){2}` -> fixed-gap pair `('-', '-', gap = 3)`.
    let rm = Matcher::compile_with_unicode("([0-9]{2}-){2}", &ascii(), CompileOptions::default())
        .unwrap();
    assert!(matches!(rm.prefilter, Prefilter::Pair { .. }));
    // Variable prefix before fixed-gap pair still keeps relative fixed gap.
    let vm = Matcher::compile_with_unicode(
        ".*[0-9]{4}-[0-9]{2}-[0-9]{2}",
        &ascii(),
        CompileOptions::default(),
    )
    .unwrap();
    match vm.prefilter {
        Prefilter::Pair { first, b2, gap, .. } => {
            assert!(first.b == b'-' && b2 == 45 && gap == 3);
        }
        _ => {
            unreachable!();
        }
    }
    // Email pattern -> rarest byte `'@'` with trailing `'.'` at gap >= 2 and `\w` guards.
    let em = Matcher::compile_with_unicode("\\w+@\\w+\\.\\w+", &ascii(), CompileOptions::default())
        .unwrap();
    match em.prefilter {
        Prefilter::Byte {
            anchor,
            has_after,
            after_b,
            after_fold,
            after_gap,
        } => {
            assert!(
                anchor.b == b'@' && !anchor.fold && anchor.min_before == 1 && anchor.min_after == 3
            );
            assert!(anchor.prev.allows(97) && !anchor.prev.allows(32));
            assert!(has_after && after_b == 46 && !after_fold && after_gap == 2);
        }
        _ => {
            unreachable!();
        }
    }
    // Hex UUID prefix -> single byte `'-'` guarded by `[a-f0-9]` on both sides.
    let um = Matcher::compile_with_unicode(
        "[a-f0-9]{8}-[a-f0-9]{4}",
        &ascii(),
        CompileOptions::default(),
    )
    .unwrap();
    match um.prefilter {
        Prefilter::Byte {
            anchor, has_after, ..
        } => {
            assert!(
                anchor.b == b'-' && !has_after && anchor.min_before == 8 && anchor.min_after == 4
            );
            assert!(anchor.prev.allows(102) && !anchor.prev.allows(62));
            assert!(anchor.next.allows(48) && !anchor.next.allows(62));
        }
        _ => {
            unreachable!();
        }
    }
    // Inline `(?i)` marks folded letters cleanly and leaves punctuation unfolded.
    let fm =
        Matcher::compile_with_unicode("(?i)[0-9]+foo[0-9]+", &ascii(), CompileOptions::default())
            .unwrap();
    match fm.prefilter {
        Prefilter::Pair {
            first, b2, fold2, ..
        } => {
            assert!(first.fold && fold2 && (first.b == b'f' || b2 == 102));
        }
        _ => {
            unreachable!();
        }
    }
    // Optional byte before anchor widens `prev` mask to include both possibilities.
    let om =
        Matcher::compile_with_unicode("[0-9]{4}x?-[0-9]{2}", &ascii(), CompileOptions::default())
            .unwrap();
    match om.prefilter {
        Prefilter::Byte { anchor, .. } => {
            assert_eq!(anchor.b, b'-');
            assert!(anchor.prev.allows(57) && anchor.prev.allows(120) && !anchor.prev.allows(121));
        }
        _ => {
            unreachable!();
        }
    }
    // Pure class, nullable, and top-level alternations stay `Prefilter.None`.
    assert!(matches!(
        Matcher::compile_with_unicode("[0-9]{4,}", &ascii(), CompileOptions::default())
            .unwrap()
            .prefilter,
        Prefilter::None
    ));
    assert!(matches!(
        Matcher::compile_with_unicode("a*", &ascii(), CompileOptions::default())
            .unwrap()
            .prefilter,
        Prefilter::None
    ));
    assert!(matches!(
        Matcher::compile_with_unicode("foo|bar", &ascii(), CompileOptions::default())
            .unwrap()
            .prefilter,
        Prefilter::None
    ));
    assert!(matches!(
        Matcher::compile_with_unicode("a{0}", &ascii(), CompileOptions::default())
            .unwrap()
            .prefilter,
        Prefilter::None
    ));
}

#[test]
fn case_insensitive_single_scalar_escapes_fold_while_class_escapes_stay_unfolded() {
    // \x6A == 'j', \x4A == 'J'
    assert!(whole("\\x6A", "j") && !whole("\\x6A", "J"));
    assert!(whole("(?i)\\x6A", "j") && whole("(?i)\\x6A", "J") && !whole("(?i)\\x6A", "k"));
    assert!(whole("(?i)\\x4A", "j") && whole("(?i)\\x4A", "J"));
    assert!(whole("(?i)\\x{006A}", "j") && whole("(?i)\\x{006A}", "J"));
    assert!(whole("(?i)\\x6A(?-i)\\x6A", "Jj") && !whole("(?i)\\x6A(?-i)\\x6A", "JJ"));
    // Ranges inside [...] still treat escaped endpoints as single scalars before folding.
    assert!(
        whole("(?i)[\\x61-\\x63]", "A")
            && whole("(?i)[\\x61-\\x63]", "b")
            && !whole("(?i)[\\x61-\\x63]", "d")
    );
    // Class escapes stay exact under (?i).
    assert!(whole("(?i)\\d", "5") && !whole("(?i)\\d", "a"));
    assert!(whole("(?i)\\s", " ") && !whole("(?i)\\s", "a"));
    assert!(whole("(?i)\\w", "Z") && whole("(?i)\\w", "z") && !whole("(?i)\\w", "-"));
    // Prefilter reflects folded \x6A cleanly.
    let m =
        Matcher::compile_with_unicode("(?i)[0-9]+\\x6A[0-9]+", &ascii(), CompileOptions::default())
            .unwrap();
    assert!(is_match(&m, "1j2") && is_match(&m, "1J2") && !is_match(&m, "1k2"));
}

#[test]
fn transitive_simple_case_folding_closes_s_long_s_and_k_k() {
    assert!(whole_wide("(?i)s", "S") && whole_wide("(?i)s", "ſ"));
    assert!(whole_wide("(?i)S", "s") && whole_wide("(?i)S", "ſ"));
    assert!(whole_wide("(?i)ſ", "s") && whole_wide("(?i)ſ", "S"));
    assert!(whole_wide("(?i)[S]", "ſ") && whole_wide("(?i)[ſ]", "S"));
    assert!(whole_wide("(?i)k", "K") && whole_wide("(?i)k", "K"));
    assert!(whole_wide("(?i)K", "k") && whole_wide("(?i)K", "K"));
    assert!(whole_wide("(?i)K", "k") && whole_wide("(?i)K", "K"));
}

#[test]
fn refused_spans_stay_within_pattern_text_bounds_on_truncated_inputs() {
    let cases: [String; 9] = [
        "(?<".to_string(),
        "(?P".to_string(),
        "\\x".to_string(),
        "\\x1".to_string(),
        "\\x{".to_string(),
        "\\x{110000".to_string(),
        "\\".to_string(),
        "a{".to_string(),
        "a{1,".to_string(),
    ];
    for i in 0..9 {
        let pat = &cases[i];
        let ok = match (|| {
            let _ = parse(pat, &ascii())?;
            Ok(false)
        })() {
            Ok(v) => v,
            Err(Refused { from, to, .. }) => from <= to && to <= pat.len(),
        };
        assert!(ok);
    }
}

/// `text` compiled against builtin UCD 16.0.0, or `None` when refused.
pub fn mat_uni(text: &str) -> Option<Matcher> {
    match (|| Ok(Some(Matcher::compile(text, CompileOptions::default())?)))() {
        Ok(v) => v,
        Err(Refused { .. }) => None,
    }
}

/// Whether `p` (under builtin Unicode) matches all of `s`.
pub fn whole_uni(p: &str, s: &str) -> bool {
    match mat_uni(p) {
        Some(m) => m.matches(s),
        None => false,
    }
}

#[test]
fn posix_bracket_classes_ascii_by_default_rg_unicode_properties_on_request_jq() {
    // ripgrep's dialect keeps [[:alpha:]] ASCII-only, which is what the default parser gives.
    assert!(!whole_uni("[[:alpha:]]+", "é"));
    assert!(!whole_uni("[[:digit:]]+", "٣"));
    // The Oniguruma reading jq's regex builtins use names the Unicode property instead.
    let m = Matcher::compile(
        "[[:alpha:]]+",
        CompileOptions {
            ucp: true,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(m.matches("é") && m.matches("Éñ日本") && m.matches("abc"));
    assert!(
        !Matcher::compile(
            "^[[:alpha:]]+$",
            CompileOptions {
                ucp: true,
                ..CompileOptions::default()
            }
        )
        .unwrap()
        .matches("ab1")
    );
    assert!(
        Matcher::compile(
            "^[[:digit:]]+$",
            CompileOptions {
                ucp: true,
                ..CompileOptions::default()
            }
        )
        .unwrap()
        .matches("٣")
    );
    assert!(
        Matcher::compile(
            "^[[:upper:]]$",
            CompileOptions {
                ucp: true,
                ..CompileOptions::default()
            }
        )
        .unwrap()
        .matches("É")
    );
    assert!(
        Matcher::compile(
            "^[[:lower:]]$",
            CompileOptions {
                ucp: true,
                ..CompileOptions::default()
            }
        )
        .unwrap()
        .matches("é")
    );
    assert!(
        Matcher::compile(
            "^[[:space:]]$",
            CompileOptions {
                ucp: true,
                ..CompileOptions::default()
            }
        )
        .unwrap()
        .matches(" ")
    );
    // A negated class is the complement, and ASCII-only classes stay ASCII.
    assert!(
        Matcher::compile(
            "^[[:^alpha:]]+$",
            CompileOptions {
                ucp: true,
                ..CompileOptions::default()
            }
        )
        .unwrap()
        .matches("12")
    );
    assert!(
        !Matcher::compile(
            "^[[:^alpha:]]+$",
            CompileOptions {
                ucp: true,
                ..CompileOptions::default()
            }
        )
        .unwrap()
        .matches("é")
    );
    assert!(
        !Matcher::compile(
            "^[[:ascii:]]$",
            CompileOptions {
                ucp: true,
                ..CompileOptions::default()
            }
        )
        .unwrap()
        .matches("é")
    );
    // The searching path (not just whole-input) sees the class too.
    let search = Matcher::compile(
        "[[:alpha:]]",
        CompileOptions {
            ucp: true,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(is_match(&search, "1é"));
    // An escaped POSIX name still refuses, so a typo fails the same way in both readings.
    let bad = match (|| {
        let _ = Matcher::compile(
            "[[:nope:]]",
            CompileOptions {
                ucp: true,
                ..CompileOptions::default()
            },
        )?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Refused { .. }) => true,
    };
    assert!(bad);
}

#[test]
fn builtin_ucd_16_0_0_supports_unicode_w_d_s_general_categories_and_case_folding() {
    // \\w: Latin accents, Cyrillic, Greek, Japanese, Arabic digits, fullwidth _, combining mark, ZWJ
    assert!(whole_uni("\\w+", "café"));
    assert!(whole_uni("\\w+", "naïve"));
    assert!(whole_uni("\\w+", "Привет"));
    assert!(whole_uni("\\w+", "Σωκράτης"));
    assert!(whole_uni("\\w+", "日本語"));
    assert!(whole_uni("\\w+", "٠١٢٣"));
    assert!(whole_uni("\\w", "＿"));
    assert!(whole_uni("\\w+", "é"));
    assert!(whole_uni("\\w", "‍"));
    assert!(whole_uni("\\w", "Ⓐ"));
    // Superscript 2 (No) and em-dash (Pd) are NOT Perl \\w (matches ripgrep).
    assert!(!whole_uni("\\w", "²"));
    assert!(!whole_uni("\\w", "—"));
    assert!(whole_uni("\\w+@\\w+\\.\\w+", "café@résumé.fr"));
    assert!(whole_uni("\\w+@\\w+\\.\\w+", "иван@пример.рф"));
    assert!(whole_uni("\\w+@\\w+\\.\\w+", "太郎@日本.jp"));
    // \\d (Nd) and \\s (White_Space)
    assert!(whole_uni("\\d+", "0123٠١٢٣"));
    assert!(!whole_uni("\\d", "²"));
    assert!(!whole_uni("\\d", "Ⅱ"));
    assert!(whole_uni("\\s", " ") && whole_uni("\\s", "\t") && whole_uni("\\s", "\x0b"));
    assert!(whole_uni("\\s", "\u{85}") && whole_uni("\\s", " ") && whole_uni("\\s", "　"));
    assert!(!whole_uni("\\s", "a"));
    // Simple CaseFolding.txt C+S transitive closure
    assert!(whole_uni("(?i)café", "CAFÉ"));
    assert!(whole_uni("(?i)привет", "ПРИВЕТ"));
    assert!(whole_uni("(?i)σ", "Σ") && whole_uni("(?i)σ", "ς") && whole_uni("(?i)Σ", "ς"));
    assert!(whole_uni("(?i)s", "ſ") && whole_uni("(?i)ſ", "S"));
    assert!(whole_uni("(?i)k", "K") && whole_uni("(?i)K", "K"));
    assert!(!whole_uni("(?i)ss", "ß"));
    // General categories work; unknown scripts are refused cleanly.
    assert!(whole_uni("\\p{Lu}", "É") && !whole_uni("\\p{Lu}", "é"));
    assert!(whole_uni("\\p{L}+", "日本語café"));
    assert!(whole_uni("\\p{Nd}", "٠") && !whole_uni("\\p{Nd}", "Ⅱ"));
    assert!(whole_uni("\\p{P}", "—") && !whole_uni("\\p{P}", "a"));
    assert!(whole_uni("\\p{Sc}", "€") && !whole_uni("\\p{Sc}", "a"));
    assert!(whole_uni("\\p{Greek}+", "ΑβΓδ") && !whole_uni("\\p{Greek}", "a"));
    assert!(whole_uni("\\p{Emoji}", "😀") && !whole_uni("\\p{Emoji}", "a"));
    assert!(whole_uni("\\p{Letter}", "é") && !whole_uni("\\p{Letter}", "7"));
    assert!(mat_uni("\\p{NotAProperty}").is_none());
    // Checkpointed zero-alloc is_word_scalar agrees across BMP and supplementary planes.
    assert!(is_word_scalar(95) && is_word_scalar(0x00E9) && is_word_scalar(0x0410));
    assert!(is_word_scalar(0x4E2D) && is_word_scalar(0xFF3F) && is_word_scalar(0x1D400));
    assert!(is_word_scalar(0xE0100) && !is_word_scalar(0x00B2) && !is_word_scalar(0x2014));
    assert!(!is_word_scalar(0x1F600) && !is_word_scalar(0x0020));
}

#[test]
fn inline_u_and_u_flags_scope_ascii_vs_unicode_classes_and_folding() {
    assert!(!whole_uni("(?-u)\\w", "é") && whole_uni("(?-u)\\w", "a"));
    assert!(!whole_uni("(?-u)\\d", "٠") && whole_uni("(?-u)\\d", "7"));
    assert!(
        !whole_uni("(?-u)\\s", " ") && whole_uni("(?-u)\\s", "\t") && whole_uni("(?-u)\\s", "\x0b")
    );
    assert!(whole_uni("(?-u)\\W", "é") && whole_uni("(?-u)\\D", "٠") && whole_uni("(?-u)\\S", " "));
    // Re-enabling (?u) and scoped (?-u:...) groups restore outer flags cleanly.
    assert!(whole_uni("(?-u)\\w(?u)\\w", "aé") && !whole_uni("(?-u)\\w(?u)\\w", "éa"));
    assert!(whole_uni("(?-u:\\w)\\w", "aé") && !whole_uni("(?-u:\\w)\\w", "éa"));
    assert!(whole_uni("(?-u:\\w(?u:\\w)\\w)", "aéb") && !whole_uni("(?-u:\\w(?u:\\w)\\w)", "aéé"));
    // Combined flags & preserving untouched flags across adjacent groups.
    assert!(whole_uni("(?i-u)s", "S") && !whole_uni("(?i-u)s", "ſ"));
    assert!(whole_uni("(?i-u)k", "K") && !whole_uni("(?i-u)k", "K"));
    assert!(!whole_uni("(?i-u)é", "É") && whole_uni("(?iu)é", "É"));
    assert!(whole_uni("(?i)(?-u)s", "S") && !whole_uni("(?i)(?-u)s", "ſ"));
    assert!(!whole_uni("(?i)(?-u:s)", "ſ") && whole_uni("(?i)(?-u:s)s", "Sſ"));
    assert!(!whole_uni("(?u-i)É", "é") && !whole_uni("(?-iu)S", "s") && !whole_uni("(?-ui)S", "s"));
    // Pure ASCII under (?-u) automatically keeps the flat byte DFA (`fast == true`).
    let m_asc = Matcher::compile("(?-u)\\w+@\\w+\\.\\w+", CompileOptions::default()).unwrap();
    assert!(m_asc.fast);
    assert!(is_match(&m_asc, "a@b.c") && !is_match(&m_asc, "café@résumé.fr"));
    // Malformed flag syntax and \\p{...} under (?-u) are refused cleanly.
    assert!(mat_uni("(?-)a").is_none());
    assert!(mat_uni("(?-:a)").is_none());
    assert!(mat_uni("(?--u)a").is_none());
    assert!(mat_uni("(?-u)\\p{Lu}").is_none());
    assert!(mat_uni("(?-u:\\P{L})").is_none());
    assert!(whole_uni("(?m)a", "a"));
    assert!(matches!(
        find(
            &Matcher::compile("(?m)^a", CompileOptions::default()).unwrap(),
            "b\na"
        ),
        Some(Span { lo: 2, hi: 3 })
    ));
    assert!(matches!(
        find(
            &Matcher::compile("(?m)a$", CompileOptions::default()).unwrap(),
            "a\nb"
        ),
        Some(Span { lo: 0, hi: 1 })
    ));
}

#[test]
fn pattern_unicode_compiles_o200k_and_cl100k_splitters_with_exact_tables() {
    let o200k = "[^\\r\\n\\p{L}\\p{N}]?[\\p{Lu}\\p{Lt}\\p{Lm}\\p{Lo}\\p{M}]*[\\p{Ll}\\p{Lm}\\p{Lo}\\p{M}]+(?i:'s|'t|'re|'ve|'m|'ll|'d)?|[^\\r\\n\\p{L}\\p{N}]?[\\p{Lu}\\p{Lt}\\p{Lm}\\p{Lo}\\p{M}]+[\\p{Ll}\\p{Lm}\\p{Lo}\\p{M}]*(?i:'s|'t|'re|'ve|'m|'ll|'d)?|\\p{N}{1,3}| ?[^\\s\\p{L}\\p{N}]+[\\r\\n/]*|\\s*[\\r\\n]+|\\s+(?!\\S)|\\s+".to_string();
    let cl100k = "'(?i:[sdmt]|ll|ve|re)|[^\\r\\n\\p{L}\\p{N}]?+\\p{L}++|\\p{N}{1,3}+| ?[^\\s\\p{L}\\p{N}]++[\\r\\n]*+|\\s++$|\\s*[\\r\\n]|\\s+(?!\\S)|\\s".to_string();
    let oc = pattern_unicode(&o200k).unwrap();
    let cc = pattern_unicode(&cl100k).unwrap();
    assert_eq!(
        pieces(&oc, "It's it'ſ 1234 東京  \n"),
        "It's| it'ſ| |123|4| 東京|  \n"
    );
    assert_eq!(
        pieces(&cc, "It's it'ſ 1234 東京  \n"),
        "It|'s| it|'ſ| |123|4| 東京|  \n"
    );
    let os = scanner(&oc);
    let cs = scanner(&cc);
    assert!(os.runs.len() == 20 && os.edges.len() == 20 * 256 && os.eof == 128 + 19);
    assert!(cs.runs.len() == 17 && cs.edges.len() == 17 * 256 && cs.eof == 128 + 11);
    // Refuses `^` and empty-matching patterns identically to `pattern`.
    let bad_anchor = match (|| {
        let _ = pattern_unicode("^a|.")?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Refused { .. }) => true,
    };
    let bad_empty = match (|| {
        let _ = pattern_unicode("a*")?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Refused { .. }) => true,
    };
    assert!(bad_anchor && bad_empty);
}

#[test]
fn cached_decode_gc_matches_general_ranges_for_categories_cn_and_unknown_names() {
    let tbl = decode_gc();
    let names: [String; 15] = [
        "L".to_string(),
        "Lu".to_string(),
        "Ll".to_string(),
        "Lt".to_string(),
        "Lm".to_string(),
        "Lo".to_string(),
        "M".to_string(),
        "N".to_string(),
        "Nd".to_string(),
        "P".to_string(),
        "S".to_string(),
        "Z".to_string(),
        "C".to_string(),
        "Cn".to_string(),
        "Latin".to_string(),
    ];
    {
        let ts = &tbl[..];
        for k in 0..15 {
            let name = &names[k];
            let mask = gc_mask(name);
            let want = general_ranges(name);
            let got = general_ranges_from(ts, mask);
            assert_eq!(got.len(), want.len());
            for i in 0..want.len() {
                assert!(got[i].lo == want[i].lo && got[i].hi == want[i].hi);
            }
        }
    }
    assert_eq!(gc_mask("Latin"), 0);
}

#[test]
fn unicode_flat_dfa_accelerates_caf_w_with_exact_skip_leftmost_longest_and_utf_8_checks() {
    let mc = Matcher::compile("caf\\w+", CompileOptions::default()).unwrap();
    assert!(!mc.fast && mc.fwd.trans.len() > 0 && mc.un.trans.len() > 0);
    assert!(matches!(mc.skip, SkipKind::Byte { b: 99 }));
    let mi = Matcher::compile("(?i)caf\\w+", CompileOptions::default()).unwrap();
    assert!(matches!(mi.skip, SkipKind::Byte2 { a: 67, b: 99 }));
    // `(?i)saf` folds ASCII `s` with non-ASCII `ſ` (U+017F), so skip must stay `None`.
    let ms = Matcher::compile("(?i)saf\\w+", CompileOptions::default()).unwrap();
    assert!(matches!(ms.skip, SkipKind::None));
    let sf_bytes = text_buf("xxxxxxxxxxxxxxxxſafé");
    assert!(is_match_bytes(&ms, &sf_bytes[..]));
    let me = Matcher::compile("é\\w+", CompileOptions::default()).unwrap();
    assert!(!me.fast && me.un.trans.len() > 0 && matches!(me.skip, SkipKind::None));
    let samples: [String; 8] = [
        "served café latte résumé naïve über München".to_string(),
        "checked caf-bar non-word dash caf! end".to_string(),
        "service latency client café 東京 caf42".to_string(),
        "café".to_string(),
        "caf".to_string(),
        "prefix 東京 café tail".to_string(),
        "CAFÉ and Café and café".to_string(),
        String::new(),
    ];
    for i in 0..8 {
        let s = &samples[i];
        let b = text_buf(s);
        let slow: Option<Span> = search_slow(&mc, s, 0);
        let fast: Option<Span> = find(&mc, s);
        match (slow, fast) {
            (None, None) => {
                assert!(!is_match(&mc, s) && !is_match_bytes(&mc, &b[..]));
            }
            (Some(a), Some(c)) => {
                assert!(
                    a.lo == c.lo && a.hi == c.hi && is_match(&mc, s) && is_match_bytes(&mc, &b[..])
                );
            }
            _ => {
                unreachable!();
            }
        }
    }
    let all = find_all(&mc, "service café and caf-no and caf99!");
    assert!(
        all.len() == 2 && all[0].lo == 8 && all[0].hi == 13 && all[1].lo == 29 && all[1].hi == 34
    );
    // Valid spans before/after broken UTF-8 match (past 16B/32B SWAR windows); broken mid-match fails.
    let mut bad_pre = text_buf("xxxxxxxxxxxxxxxx");
    bad_pre.push(0xff);
    let caf_b = text_buf("café");
    for k in 0..caf_b.len() {
        bad_pre.push(caf_b[k]);
    }
    assert!(is_match_bytes(&mc, &bad_pre[..]));
    assert!(matches!(
        find_bytes(&mc, &bad_pre[..]),
        Some(Span { lo: 17, hi: 22 })
    ));
    let mut bad_mid = text_buf("caf");
    bad_mid.push(0xc3);
    bad_mid.push(0x28);
    assert!(!is_match_bytes(&mc, &bad_mid[..]));
    assert!(find_bytes(&mc, &bad_mid[..]).is_none());
    let mut bad_post = text_buf("café latte résumé xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx");
    bad_post.push(0xe0);
    bad_post.push(0x80);
    bad_post.push(0x80);
    assert!(is_match_bytes(&mc, &bad_post[..]));
    assert!(matches!(
        find_bytes(&mc, &bad_post[..]),
        Some(Span { lo: 0, hi: 5 })
    ));
}

#[test]
fn flat_search_fast_matches_search_slow_on_overlapping_leftmost_longest_lookahead_and_budget_fallback()
 {
    let pats: [String; 6] = [
        "abcd|bc".to_string(),
        "a(?!b)".to_string(),
        "b|$".to_string(),
        "a*".to_string(),
        "^$".to_string(),
        "a+b|c".to_string(),
    ];
    let mut long_ac = String::new();
    for _i in 0..100 {
        long_ac.push_str("a");
    }
    long_ac.push_str("c");
    let inputs: [String; 7] = [
        "abcd".to_string(),
        "abce".to_string(),
        "aba".to_string(),
        "x".to_string(),
        "bbb".to_string(),
        String::new(),
        long_ac,
    ];
    for pi in 0..6 {
        let m = Matcher::compile(&pats[pi], CompileOptions::default()).unwrap();
        for ii in 0..7 {
            let s = &inputs[ii];
            let a: Option<Span> = search_slow(&m, s, 0);
            let b: Option<Span> = find(&m, s);
            match (a, b) {
                (None, None) => {
                    assert!(!is_match(&m, s));
                }
                (Some(x), Some(y)) => {
                    assert!(x.lo == y.lo && x.hi == y.hi && is_match(&m, s));
                }
                _ => {
                    unreachable!();
                }
            }
        }
    }
}

pub(crate) fn span_eq(a: Option<Span>, b: Option<Span>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(x), Some(y)) => x.lo == y.lo && x.hi == y.hi,
        _ => false,
    }
}

pub(crate) fn push_str_bytes(dst: &mut Vec<u8>, s: &str) {
    for i in 0..s.len() {
        dst.push(s.as_bytes()[i]);
    }
}

#[test]
fn search_fast_preserves_exact_p_q_and_p_q_prefix_spans_against_search_slow_oracle() {
    let ma = Matcher::compile("a*b", CompileOptions::default()).unwrap();
    assert!(matches!(find(&ma, "aaab"), Some(Span { lo: 0, hi: 4 })));
    assert!(matches!(find(&ma, "xxxaaab"), Some(Span { lo: 3, hi: 7 })));
    assert!(matches!(find(&ma, "b"), Some(Span { lo: 0, hi: 1 })));
    // Unanchored DFA state 1 must NOT loop back to itself on prefix 'a'.
    let row = 1 << ma.un.shift as u32;
    let cls_a = ma.alphabet.ascii[97] as usize;
    assert!((ma.un.trans[row as usize + cls_a] & STATE_MASK) != row);
    let mq = Matcher::compile("a?b", CompileOptions::default()).unwrap();
    assert!(matches!(find(&mq, "ab"), Some(Span { lo: 0, hi: 2 })));
    assert!(matches!(find(&mq, "aab"), Some(Span { lo: 1, hi: 3 })));
    assert!(matches!(find(&mq, "b"), Some(Span { lo: 0, hi: 1 })));
    let mnum = Matcher::compile("[0-9]*\\.[0-9]+", CompileOptions::default()).unwrap();
    assert!(matches!(find(&mnum, "123.45"), Some(Span { lo: 0, hi: 6 })));
    assert!(matches!(find(&mnum, "x.5"), Some(Span { lo: 1, hi: 3 })));
    let pats: [String; 14] = [
        "a*b".to_string(),
        "a?b".to_string(),
        "(ab)*c".to_string(),
        "(ab)?c".to_string(),
        "[0-9]*foo".to_string(),
        "[0-9]*\\.[0-9]+".to_string(),
        "\\s*fn".to_string(),
        "(a|b)*c".to_string(),
        "a*b|c".to_string(),
        "a*$".to_string(),
        "x*y?z*w".to_string(),
        "caf\\w+".to_string(),
        "(?i)caf\\w+".to_string(),
        "é*\\w+".to_string(),
    ];
    let mut long_a = String::new();
    for _i in 0..80 {
        long_a.push_str("a");
    }
    long_a.push_str("b");
    let mut long_pad = "zzzzzzzzzzzzzzzzzzzz".to_string();
    for _i in 0..25 {
        long_pad.push_str("a");
    }
    long_pad.push_str("c");
    let inputs: [String; 12] = [
        String::new(),
        "b".to_string(),
        "ab".to_string(),
        "aab".to_string(),
        "aaab".to_string(),
        "xxxaaab".to_string(),
        "xababc".to_string(),
        "abababac".to_string(),
        "123.45  007foo   fn café CAFÉ ééword".to_string(),
        "xxxyzzzw".to_string(),
        long_a,
        long_pad,
    ];
    for pi in 0..14 {
        let m = Matcher::compile(&pats[pi], CompileOptions::default()).unwrap();
        for ii in 0..12 {
            let s = &inputs[ii];
            let slow: Option<Span> = search_slow(&m, s, 0);
            let fast: Option<Span> = find(&m, s);
            assert!(span_eq(slow, fast));
            let b = text_buf(s);
            assert_eq!(is_match(&m, s), slow.is_some());
            assert_eq!(is_match_bytes(&m, &b[..]), slow.is_some());
            assert!(span_eq(find_bytes(&m, &b[..]), slow));
        }
    }
}

#[test]
fn bytes_search_matches_valid_utf_8_spans_across_invalid_bytes_without_matching_broken_bytes() {
    let mfoo = Matcher::compile("foo[0-9]+", CompileOptions::default()).unwrap();
    let mut d1: Vec<u8> = Vec::new();
    d1.push(0xff);
    push_str_bytes(&mut d1, " foo123");
    assert!(is_match_bytes(&mfoo, &d1[..]));
    assert!(matches!(
        find_bytes(&mfoo, &d1[..]),
        Some(Span { lo: 2, hi: 8 })
    ));
    // Latin-1 author name (Müller) followed by valid match.
    let mut latin: Vec<u8> = Vec::new();
    push_str_bytes(&mut latin, "/* M");
    latin.push(0xfc);
    push_str_bytes(&mut latin, "ller */ foo42 ");
    latin.push(0xfe);
    push_str_bytes(&mut latin, " foo99");
    let spans = find_all_bytes(&mfoo, &latin[..]);
    assert_eq!(spans.len(), 2);
    assert!(spans[0].lo == 13 && spans[0].hi == 18);
    assert!(spans[1].lo == 21 && spans[1].hi == 26);
    // Invalid UTF-8 sequences must NEVER match any class or bridge across a match.
    let class_pats: [String; 8] = [
        ".".to_string(),
        "\\w".to_string(),
        "\\W".to_string(),
        "\\s".to_string(),
        "\\S".to_string(),
        "\\d".to_string(),
        "\\D".to_string(),
        "[^a]".to_string(),
    ];
    let mut bad_sur: Vec<u8> = Vec::new();
    bad_sur.push(0xed);
    bad_sur.push(0xa0);
    bad_sur.push(0x80);
    let mut bad_ov2: Vec<u8> = Vec::new();
    bad_ov2.push(0xc0);
    bad_ov2.push(0xaf);
    let mut bad_ov3: Vec<u8> = Vec::new();
    bad_ov3.push(0xe0);
    bad_ov3.push(0x80);
    bad_ov3.push(0xaf);
    let mut bad_hi: Vec<u8> = Vec::new();
    bad_hi.push(0xf4);
    bad_hi.push(0x90);
    bad_hi.push(0x80);
    bad_hi.push(0x80);
    let mut bad_tr: Vec<u8> = Vec::new();
    bad_tr.push(0xf0);
    bad_tr.push(0x9f);
    bad_tr.push(0x98);
    let bad_ff = vec![0xff];
    let bad_cont = vec![0x80];
    for pi in 0..8 {
        let m = Matcher::compile(&class_pats[pi], CompileOptions::default()).unwrap();
        assert!(!is_match_bytes(&m, &bad_ff[..]) && find_bytes(&m, &bad_ff[..]).is_none());
        assert!(!is_match_bytes(&m, &bad_cont[..]) && find_bytes(&m, &bad_cont[..]).is_none());
        assert!(!is_match_bytes(&m, &bad_sur[..]) && find_bytes(&m, &bad_sur[..]).is_none());
        assert!(!is_match_bytes(&m, &bad_ov2[..]) && find_bytes(&m, &bad_ov2[..]).is_none());
        assert!(!is_match_bytes(&m, &bad_ov3[..]) && find_bytes(&m, &bad_ov3[..]).is_none());
        assert!(!is_match_bytes(&m, &bad_hi[..]) && find_bytes(&m, &bad_hi[..]).is_none());
        assert!(!is_match_bytes(&m, &bad_tr[..]) && find_bytes(&m, &bad_tr[..]).is_none());
    }
    let mut bridge: Vec<u8> = Vec::new();
    bridge.push(97);
    bridge.push(0xff);
    bridge.push(98);
    let bridge_pats: [String; 4] = [
        "a.b".to_string(),
        "a[^x]b".to_string(),
        "a\\Sb".to_string(),
        "a\\Wb".to_string(),
    ];
    for pi in 0..4 {
        let mb = Matcher::compile(&bridge_pats[pi], CompileOptions::default()).unwrap();
        assert!(!is_match_bytes(&mb, &bridge[..]) && find_bytes(&mb, &bridge[..]).is_none());
    }
    // Anchors stay pinned to byte 0 and d.len across invalid UTF-8 bytes.
    let mut pre_bad = vec![0xff];
    push_str_bytes(&mut pre_bad, "foo");
    let mut post_bad = text_buf("foo");
    post_bad.push(0xff);
    let m_hat = Matcher::compile("^foo", CompileOptions::default()).unwrap();
    assert!(!is_match_bytes(&m_hat, &pre_bad[..]) && find_bytes(&m_hat, &pre_bad[..]).is_none());
    assert!(
        is_match_bytes(&m_hat, &post_bad[..])
            && matches!(
                find_bytes(&m_hat, &post_bad[..]),
                Some(Span { lo: 0, hi: 3 })
            )
    );
    let m_dol = Matcher::compile("foo$", CompileOptions::default()).unwrap();
    assert!(
        is_match_bytes(&m_dol, &pre_bad[..])
            && matches!(
                find_bytes(&m_dol, &pre_bad[..]),
                Some(Span { lo: 1, hi: 4 })
            )
    );
    assert!(!is_match_bytes(&m_dol, &post_bad[..]) && find_bytes(&m_dol, &post_bad[..]).is_none());
    let m_eof = Matcher::compile("$", CompileOptions::default()).unwrap();
    assert!(
        is_match_bytes(&m_eof, &bad_ff[..])
            && matches!(find_bytes(&m_eof, &bad_ff[..]), Some(Span { lo: 1, hi: 1 }))
    );
    let m_emp = Matcher::compile("^$", CompileOptions::default()).unwrap();
    assert!(!is_match_bytes(&m_emp, &bad_ff[..]) && find_bytes(&m_emp, &bad_ff[..]).is_none());
    let m_star = Matcher::compile("a*", CompileOptions::default()).unwrap();
    assert!(
        is_match_bytes(&m_star, &bad_ff[..])
            && matches!(
                find_bytes(&m_star, &bad_ff[..]),
                Some(Span { lo: 0, hi: 0 })
            )
    );
    let m_neg = Matcher::compile("(?!a)", CompileOptions::default()).unwrap();
    let mut nb = vec![0xff];
    nb.push(98);
    assert!(
        is_match_bytes(&m_neg, &nb[..])
            && matches!(find_bytes(&m_neg, &nb[..]), Some(Span { lo: 1, hi: 1 }))
    );
}

#[test]
fn parser_deduplicates_sets_and_lifts_the_60_atom_cliff_with_multi_word_signatures() {
    let mut rep = String::new();
    for _i in 0..100 {
        rep.push_str("a");
    }
    let pr = parse_unicode(&rep).unwrap();
    assert_eq!(pr.sets.len(), 1);
    let mr = Matcher::compile(&rep, CompileOptions::default()).unwrap();
    assert!(matches!(find(&mr, &rep), Some(Span { lo: 0, hi: 100 })));
    // 120+ char regex with repeated literals and classes compiles cleanly.
    let long_pat = "service=[a-z0-9_-]+ status=[0-9]{3} latency=[0-9]+\\.[0-9]+ms trace=[0-9a-f]{8}-[0-9a-f]{4} host=[a-z0-9.-]+ region=[a-z]{2}-[a-z]+-[0-9]".to_string();
    assert!(long_pat.len() > 120);
    let ml = Matcher::compile(&long_pat, CompileOptions::default()).unwrap();
    let line = "ok service=api-v2 status=500 latency=12.34ms trace=deadbeef-0123 host=edge.local region=us-east-1 end".to_string();
    assert!(matches!(find(&ml, &line), Some(Span { lo: 3, hi: 97 })));
    // 12 combined -e style alternations (> 100 total atoms before dedup).
    let alt12 = "alpha_one|beta_two|gamma_three|delta_four|epsilon_five|zeta_six|eta_seven|theta_eight|iota_nine|kappa_ten|lambda_eleven|mu_twelve".to_string();
    let ma12 = Matcher::compile(&alt12, CompileOptions::default()).unwrap();
    assert!(matches!(
        find(&ma12, "hit lambda_eleven ok"),
        Some(Span { lo: 4, hi: 17 })
    ));
    assert!(matches!(
        find(&ma12, "hit alpha_one ok"),
        Some(Span { lo: 4, hi: 13 })
    ));
    assert!(matches!(
        find(&ma12, "hit mu_twelve ok"),
        Some(Span { lo: 4, hi: 13 })
    ));
    assert!(find(&ma12, "none here").is_none());
    // 75 DISTINCT non-empty subsets of [a-g] (only 8 equivalence classes, exercises words == 2!).
    let letters: [String; 7] = [
        "a".to_string(),
        "b".to_string(),
        "c".to_string(),
        "d".to_string(),
        "e".to_string(),
        "f".to_string(),
        "g".to_string(),
    ];
    let mut multi = String::new();
    for mask in 1..76 {
        if mask > 1 {
            multi.push_str("|");
        }
        multi.push_str("[");
        for bit in 0..7 {
            if ((mask >> bit) & 1) != 0 {
                multi.push_str(&letters[bit]);
            }
        }
        multi.push_str("]z");
    }
    let pm = parse_unicode(&multi).unwrap();
    assert_eq!(pm.sets.len(), 76);
    let mm = Matcher::compile(&multi, CompileOptions::default()).unwrap();
    assert!(matches!(find(&mm, "xxgz"), Some(Span { lo: 2, hi: 4 })));
    assert!(matches!(find(&mm, "xxaz"), Some(Span { lo: 2, hi: 4 })));
    assert!(find(&mm, "xxhz").is_none());
    // More than 63 disjoint equivalence classes refuses cleanly via early compaction.
    let mut too_many = String::new();
    for c in 192..270 {
        too_many.push_str(&from_scalar(c as u32));
    }
    let refused_many = match (|| {
        let _ = Matcher::compile(&too_many, CompileOptions::default())?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Refused { .. }) => true,
    };
    assert!(refused_many);
}

#[test]
fn word_boundaries_b_and_b_match_ascii_unicode_16_0_inline_u_and_invalid_utf_8() {
    let mfoo = Matcher::compile("\\bfoo\\b", CompileOptions::default()).unwrap();
    assert!(mfoo.matches("foo"));
    assert!(!mfoo.matches("foobar"));
    assert!(matches!(
        find(&mfoo, "foobar barfoo foo!"),
        Some(Span { lo: 14, hi: 17 })
    ));
    assert!(find(&mfoo, "foo_bar").is_none());
    // Unicode 16.0 word boundary vs inline (?-u) ASCII word boundary.
    let mcaf_u = Matcher::compile("\\bcaf\\b", CompileOptions::default()).unwrap();
    assert!(find(&mcaf_u, "café").is_none());
    assert!(matches!(
        find(&mcaf_u, "caf-bar"),
        Some(Span { lo: 0, hi: 3 })
    ));
    let mcafe = Matcher::compile("\\bcafé\\b", CompileOptions::default()).unwrap();
    assert!(matches!(
        find(&mcafe, "xx café! yy"),
        Some(Span { lo: 3, hi: 8 })
    ));
    let mcaf_a = Matcher::compile("(?-u)\\bcaf\\b", CompileOptions::default()).unwrap();
    assert!(matches!(find(&mcaf_a, "café"), Some(Span { lo: 0, hi: 3 })));
    // Bare \b and \B find_all spans.
    let mb = Matcher::compile("\\b", CompileOptions::default()).unwrap();
    assert!(find(&mb, "").is_none());
    let b_spans = find_all(&mb, "foo bar");
    assert_eq!(b_spans.len(), 4);
    assert!(b_spans[0].lo == 0 && b_spans[1].lo == 3 && b_spans[2].lo == 4 && b_spans[3].lo == 7);
    let mB = Matcher::compile("\\B", CompileOptions::default()).unwrap();
    assert!(matches!(find(&mB, ""), Some(Span { lo: 0, hi: 0 })));
    let B_spans = find_all(&mB, "foo");
    assert!(B_spans.len() == 2 && B_spans[0].lo == 1 && B_spans[1].lo == 2);
    // Contradiction \b\B never matches; mixed Unicode + ASCII \b refuses.
    let mbad = Matcher::compile("\\b\\B", CompileOptions::default()).unwrap();
    assert!(find(&mbad, "foo bar").is_none() && find(&mbad, "").is_none());
    let mix_ref = match (|| {
        let _ = Matcher::compile("\\b(?-u:\\b)", CompileOptions::default())?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Refused { .. }) => true,
    };
    assert!(mix_ref);
    // Invalid UTF-8 bytes act as non-word (not EOF) for \b / \B.
    let mut wrapped = vec![0xff];
    push_str_bytes(&mut wrapped, "foo");
    wrapped.push(0xff);
    assert!(is_match_bytes(&mfoo, &wrapped[..]));
    assert!(matches!(
        find_bytes(&mfoo, &wrapped[..]),
        Some(Span { lo: 1, hi: 4 })
    ));
    let mf_end = Matcher::compile("foo\\b$", CompileOptions::default()).unwrap();
    assert!(!is_match_bytes(&mf_end, &wrapped[..]) && find_bytes(&mf_end, &wrapped[..]).is_none());
    let msp_b = Matcher::compile(" \\b", CompileOptions::default()).unwrap();
    let mut sp_bad = text_buf(" ");
    sp_bad.push(0xff);
    assert!(!is_match_bytes(&msp_b, &sp_bad[..]) && find_bytes(&msp_b, &sp_bad[..]).is_none());
    // Differential parity: search_fast vs search_slow across \b / \B patterns.
    let wpats: [String; 8] = [
        "\\bfoo\\b".to_string(),
        "\\Bbar".to_string(),
        "foo\\b".to_string(),
        "^\\bfoo".to_string(),
        "^\\B ".to_string(),
        "\\b\\w+\\b".to_string(),
        "\\b(cat|dog)\\b".to_string(),
        "\\w++\\b".to_string(),
    ];
    let winputs: [String; 6] = [
        String::new(),
        "foo".to_string(),
        "foobar".to_string(),
        " foo bar café ".to_string(),
        "catdog dog cat".to_string(),
        "x_foo foo_x".to_string(),
    ];
    for pi in 0..8 {
        let m = Matcher::compile(&wpats[pi], CompileOptions::default()).unwrap();
        for ii in 0..6 {
            let s = &winputs[ii];
            let slow: Option<Span> = search_slow(&m, s, 0);
            let fast: Option<Span> = find(&m, s);
            assert!(span_eq(slow, fast));
            let b = text_buf(s);
            assert_eq!(is_match(&m, s), slow.is_some());
            assert_eq!(is_match_bytes(&m, &b[..]), slow.is_some());
            assert!(span_eq(find_bytes(&m, &b[..]), slow));
        }
    }
}

pub(crate) fn spans_eq(a: &[Span], b: &[Span]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    for i in 0..a.len() {
        if a[i].lo != b[i].lo || a[i].hi != b[i].hi {
            return false;
        }
    }
    true
}

pub(crate) fn find_all_slow_str(m: &Matcher, s: &str) -> Vec<Span> {
    let mut out: Vec<Span> = Vec::new();
    {
        let mut at = 0;
        let mut last_end = None;
        loop {
            if at > s.len() {
                break out;
            }
            match search_slow(m, s, at) {
                Some(sp) => {
                    if sp.lo == sp.hi && last_end == Some(sp.hi) {
                        let step: usize = if sp.lo < s.len() {
                            sp.lo + scalar_len(s.as_bytes()[sp.lo])
                        } else {
                            s.len() + 1
                        };
                        at = step;
                        continue;
                    } else {
                        out.push(sp);
                        let next: usize = if sp.hi > sp.lo {
                            sp.hi
                        } else if sp.lo < s.len() {
                            sp.lo + scalar_len(s.as_bytes()[sp.lo])
                        } else {
                            s.len() + 1
                        };
                        (at, last_end) = (next, Some(sp.hi));
                        continue;
                    }
                }
                None => {
                    break out;
                }
            }
        }
    }
}

pub(crate) fn find_all_slow_bytes(m: &Matcher, d: &[u8]) -> Vec<Span> {
    let mut out: Vec<Span> = Vec::new();
    {
        let mut at = 0;
        let mut last_end = None;
        loop {
            if at > d.len() {
                break out;
            }
            match bytes_search_slow(m, d, at) {
                Some(sp) => {
                    if sp.lo == sp.hi && last_end == Some(sp.hi) {
                        at = pike_step_empty_mode(d, sp.lo, m.prog.byte_mode);
                        continue;
                    } else {
                        out.push(sp);
                        (at, last_end) = (pike_advance_mode(d, sp, m.prog.byte_mode), Some(sp.hi));
                        continue;
                    }
                }
                None => {
                    break out;
                }
            }
        }
    }
}

pub(crate) fn str_oracle_ok(m: &Matcher, s: &str) -> bool {
    let slow_one: Option<Span> = search_slow(m, s, 0);
    let slow_all = find_all_slow_str(m, s);
    let b = text_buf(s);
    span_eq(find(m, s), slow_one)
        && span_eq(find_bytes(m, &b[..]), slow_one)
        && spans_eq(&find_all(m, s), &slow_all)
        && spans_eq(&find_all_bytes(m, &b[..]), &slow_all)
        && is_match(m, s) == slow_one.is_some()
        && is_match_bytes(m, &b[..]) == slow_one.is_some()
}

#[test]
fn lead_prefilter_extracts_exact_folded_pair_and_unicode_s_k_fold_twins_soundly() {
    let m_code = Matcher::compile("\"code\":50[0-9]", CompileOptions::default()).unwrap();
    assert!(
        matches!(m_code.lead, LeadSkip::Exact { full: false, .. })
            && m_code.prog.lead_lit == "\"code\":50"
    );
    let m_caf = Matcher::compile("caf\\w+", CompileOptions::default()).unwrap();
    assert!(
        matches!(m_caf.lead, LeadSkip::Exact { full: false, .. }) && m_caf.prog.lead_lit == "caf"
    );
    let m_rep = Matcher::compile("a{3,}b", CompileOptions::default()).unwrap();
    assert!(
        matches!(m_rep.lead, LeadSkip::Exact { full: false, .. }) && m_rep.prog.lead_lit == "aaa"
    );
    let m_rep_eq = Matcher::compile("a{3}b", CompileOptions::default()).unwrap();
    assert!(
        matches!(m_rep_eq.lead, LeadSkip::Exact { full: true, .. })
            && m_rep_eq.prog.lead_lit == "aaab"
    );
    let m_mix_ex = Matcher::compile("foo(?i)bar", CompileOptions::default()).unwrap();
    assert!(
        matches!(m_mix_ex.lead, LeadSkip::Exact { full: false, .. })
            && m_mix_ex.prog.lead_lit == "foo"
    );
    let m_fatal = Matcher::compile("(?i)fatal_error", CompileOptions::default()).unwrap();
    assert!(
        matches!(
            m_fatal.lead,
            LeadSkip::Fold {
                full: true,
                o1: 5,
                c1: 95,
                m1: 0,
                o2: 0,
                c2: 102,
                m2: 32,
                ..
            }
        ) && m_fatal.prog.lead_lit == "fatal_error"
    );
    let m_wb_fatal =
        Matcher::compile("(?i)\\b(?:fatal_error)\\b", CompileOptions::default()).unwrap();
    assert!(
        matches!(m_wb_fatal.lead, LeadSkip::Fold { full: false, .. })
            && m_wb_fatal.prog.lead_lit == "fatal_error"
    );
    let m_one = Matcher::compile("(?i)f", CompileOptions::default()).unwrap();
    assert!(matches!(m_one.lead, LeadSkip::Fold { full: true, .. }) && m_one.prog.lead_lit == "f");
    let m_st_u = Matcher::compile("(?i)status", CompileOptions::default()).unwrap();
    assert!(matches!(
        m_st_u.lead,
        LeadSkip::Byte3 {
            a: 83,
            b: 115,
            c: 0xc5
        }
    ));
    let m_kv_u = Matcher::compile("(?i)kelvin", CompileOptions::default()).unwrap();
    assert!(matches!(
        m_kv_u.lead,
        LeadSkip::Byte3 {
            a: 75,
            b: 107,
            c: 0xe2
        }
    ));
    let m_st_a = Matcher::compile("(?-u)(?i)status", CompileOptions::default()).unwrap();
    assert!(
        matches!(m_st_a.lead, LeadSkip::Fold { full: true, .. })
            && m_st_a.prog.lead_lit == "status"
    );
    let m_kv_a = Matcher::compile("(?-u)(?i)kelvin", CompileOptions::default()).unwrap();
    assert!(
        matches!(m_kv_a.lead, LeadSkip::Fold { full: true, .. })
            && m_kv_a.prog.lead_lit == "kelvin"
    );
    let m_err_st = Matcher::compile("(?i)error_status", CompileOptions::default()).unwrap();
    assert!(
        matches!(m_err_st.lead, LeadSkip::Fold { full: false, .. })
            && m_err_st.prog.lead_lit == "error_"
    );
    assert!(matches!(
        Matcher::compile("a*foo", CompileOptions::default())
            .unwrap()
            .lead,
        LeadSkip::None
    ));
    assert!(matches!(
        Matcher::compile("a?foo", CompileOptions::default())
            .unwrap()
            .lead,
        LeadSkip::None
    ));
    assert!(matches!(
        Matcher::compile("foo|bar", CompileOptions::default())
            .unwrap()
            .lead,
        LeadSkip::None
    ));
    assert!(matches!(
        Matcher::compile("[0-9]{4}", CompileOptions::default())
            .unwrap()
            .lead,
        LeadSkip::None
    ));
    assert!(matches!(
        Matcher::compile("", CompileOptions::default())
            .unwrap()
            .lead,
        LeadSkip::None
    ));
    assert!(matches!(
        Matcher::compile("^\"code\":50[0-9]", CompileOptions::default())
            .unwrap()
            .lead,
        LeadSkip::None
    ));
    assert!(matches!(
        Matcher::compile("a{0}foo", CompileOptions::default())
            .unwrap()
            .lead,
        LeadSkip::None
    ));
}

#[test]
fn differential_lead_prefilter_matches_search_slow_across_exact_icase_twins_overlaps_and_b() {
    let pats: [String; 14] = [
        "\"code\":50[0-9]".to_string(),
        "(?i)fatal_error".to_string(),
        "(?i)status".to_string(),
        "(?i)kelvin".to_string(),
        "(?-u)(?i)status".to_string(),
        "(?i)error_status".to_string(),
        "(?i)f".to_string(),
        "(?i)f(?-i)BAR".to_string(),
        "aaaaab".to_string(),
        "(?i)aaaaab".to_string(),
        "(?i)ababa".to_string(),
        "\\bfoo\\b".to_string(),
        "(?i)\\b(?:fatal_error)\\b".to_string(),
        "\\Bfoo".to_string(),
    ];
    let mut pad60 = String::new();
    for _i in 0..6 {
        pad60.push_str("{\"k_1\":200}");
    }
    let mut pad130 = String::new();
    for _i in 0..10 {
        pad130.push_str("latency_ms=12 ");
    }
    let mut run_a = String::new();
    for _i in 0..40 {
        run_a.push_str("aA");
    }
    run_a.push_str("baaaaab");
    let inputs: [String; 12] = [
        String::new(),
        "\"code\":50".to_string(),
        "\"a\":\"b\",\"code\":50x,\"code\":50\"code\":503,\"code\":509".to_string(),
        format!("{pad60}\"code\":500{pad130}\"code\":507\"code\":50"),
        "fatal_erro FATAL_ERROR Fatal_Error fAtAl_ErRoR xfatal_error fatal_error_y".to_string(),
        format!("{pad130}req_id=1 false foo FATAL_ERROR {pad60}Fatal_Error"),
        "Łódź ſtatus STATUS ſtatUſ status — Kelvin KELVIN kelvin KELVIN".to_string(),
        format!("{pad60}Łódź ERROR_ſtatuſ {pad130}—Kelvin error_status"),
        format!("fbar Fbar fBAR FBAR {pad60}fBAR {pad60}FBAR"),
        format!("aaaaaxaaaaab aAaAaAb xbABaBaBAba abABaBa {pad60}aAaAaAaAb"),
        run_a,
        format!("foo foobar barfoo caféfoo fooé xfoo foo {pad60}foo xfoo"),
    ];
    for pi in 0..14 {
        let m = Matcher::compile(&pats[pi], CompileOptions::default()).unwrap();
        for ii in 0..12 {
            assert!(str_oracle_ok(&m, &inputs[ii]));
        }
    }
    // Exercise 64-byte SIMD Fold loop & tail boundary at every offset 50..78.
    let mf = Matcher::compile("(?i)fatal_error", CompileOptions::default()).unwrap();
    let mc = Matcher::compile("\"code\":50[0-9]", CompileOptions::default()).unwrap();
    let mut prefix = String::new();
    for off in 0..78 {
        if off >= 50 {
            assert!(str_oracle_ok(&mf, &format!("{prefix}FaTaL_eRrOr_tail")));
            assert!(str_oracle_ok(&mf, &format!("{prefix}FaTaL_eRrOr")));
            assert!(str_oracle_ok(&mc, &format!("{prefix}\"code\":504")));
        }
        prefix.push_str(
            &(if off % 7 == 0 {
                "_".to_string()
            } else if off % 5 == 0 {
                "f".to_string()
            } else {
                "\"".to_string()
            }),
        );
    }
    // Embedded NUL byte inside exact leading literal.
    let mnul = Matcher::compile("a\\x00b[0-9]", CompileOptions::default()).unwrap();
    let mut nul_in = text_buf(&format!("{pad60}a"));
    nul_in.push(0);
    push_str_bytes(&mut nul_in, "b7x");
    assert!(span_eq(
        find_bytes(&mnul, &nul_in[..]),
        bytes_search_slow(&mnul, &nul_in[..], 0)
    ));
    assert!(spans_eq(
        &find_all_bytes(&mnul, &nul_in[..]),
        &find_all_slow_bytes(&mnul, &nul_in[..])
    ));
    assert!(matches!(
        find_bytes(&mnul, &nul_in[..]),
        Some(Span { lo: 66, hi: 70 })
    ));
}

#[test]
fn differential_lead_prefilter_skips_invalid_utf_8_segments_identically_to_bytes_search_slow() {
    let pats: [String; 8] = [
        "\"code\":50[0-9]".to_string(),
        "(?i)fatal_error".to_string(),
        "(?i)status".to_string(),
        "(?i)kelvin".to_string(),
        "aaaaab".to_string(),
        "(?i)\\b(?:fatal_error)\\b".to_string(),
        "\\bfoo\\b".to_string(),
        "\\Bfoo".to_string(),
    ];
    let mut pad = String::new();
    for _i in 0..8 {
        pad.push_str("latency_ms ");
    }
    // Build raw buffers with 0xFF, stray 0x80, lone twin lead bytes 0xC5/0xE2, and truncated K/é.
    let mut d1 = vec![0xff];
    push_str_bytes(&mut d1, "\"code\":");
    d1.push(0xff);
    push_str_bytes(&mut d1, "503 ");
    push_str_bytes(&mut d1, &pad);
    d1.push(0x80);
    push_str_bytes(&mut d1, "\"code\":504");
    d1.push(0xff);
    push_str_bytes(&mut d1, " fatal_");
    d1.push(0xc3);
    push_str_bytes(&mut d1, "error ");
    d1.push(0xff);
    push_str_bytes(&mut d1, "FATAL_ERROR");
    d1.push(0xff);
    let mut d2 = vec![0xc5];
    push_str_bytes(&mut d2, "tatus ");
    d2.push(0xc5);
    d2.push(0xc5);
    push_str_bytes(&mut d2, "ſtatus");
    d2.push(0xff);
    d2.push(0xe2);
    push_str_bytes(&mut d2, "elvin ");
    d2.push(0xe2);
    d2.push(0x84);
    push_str_bytes(&mut d2, "Kelvin");
    d2.push(0x80);
    push_str_bytes(&mut d2, &pad);
    push_str_bytes(&mut d2, "STATUS ");
    d2.push(0xc0);
    d2.push(0xaf);
    push_str_bytes(&mut d2, "kelvin");
    let mut d3 = text_buf("aaaa");
    d3.push(0xff);
    push_str_bytes(&mut d3, "aaaaab café");
    d3.push(0xff);
    push_str_bytes(&mut d3, "foo café");
    d3.push(0x80);
    push_str_bytes(&mut d3, "foo ");
    d3.push(0xc3);
    push_str_bytes(&mut d3, "foo xfoo");
    d3.push(0xff);
    push_str_bytes(&mut d3, "x");
    d3.push(0xff);
    push_str_bytes(&mut d3, "fatal_error");
    for pi in 0..8 {
        let m = Matcher::compile(&pats[pi], CompileOptions::default()).unwrap();
        assert!(span_eq(
            find_bytes(&m, &d1[..]),
            bytes_search_slow(&m, &d1[..], 0)
        ));
        assert!(spans_eq(
            &find_all_bytes(&m, &d1[..]),
            &find_all_slow_bytes(&m, &d1[..])
        ));
        assert!(span_eq(
            find_bytes(&m, &d2[..]),
            bytes_search_slow(&m, &d2[..], 0)
        ));
        assert!(spans_eq(
            &find_all_bytes(&m, &d2[..]),
            &find_all_slow_bytes(&m, &d2[..])
        ));
        assert!(span_eq(
            find_bytes(&m, &d3[..]),
            bytes_search_slow(&m, &d3[..], 0)
        ));
        assert!(spans_eq(
            &find_all_bytes(&m, &d3[..]),
            &find_all_slow_bytes(&m, &d3[..])
        ));
    }
}

pub(crate) fn lits_eq(got: &[String], want: &[String]) -> bool {
    if got.len() != want.len() {
        return false;
    }
    for i in 0..want.len() {
        if got[i] != want[i] {
            return false;
        }
    }
    true
}

/// Reference oracle matching `apps/bgrep`'s `regex_spans_line` + `regex_longest_word_end`:
/// non-overlapping leftmost-longest spans of `base` neither preceded nor followed by a word scalar.
pub(crate) fn ref_word_at(d: &[u8], pos: usize, uni: bool) -> bool {
    if pos >= d.len() {
        return false;
    }
    let b = d[pos];
    if b < 128 {
        return (b >= b'0' && b <= b'9')
            || (b >= b'A' && b <= b'Z')
            || (b >= b'a' && b <= b'z')
            || b == b'_';
    }
    if !uni {
        return false;
    }
    let w = match_utf8(d, pos);
    if w == 0 {
        return false;
    }
    let c1 = (d[pos + 1] & 63) as u32;
    let sc: u32 = if w == 2 {
        (((b & 31) as u32) << 6) | c1
    } else if w == 3 {
        (((b & 15) as u32) << 12) | (c1 << 6) | (d[pos + 2] & 63) as u32
    } else {
        (((b & 7) as u32) << 18)
            | (c1 << 12)
            | (((d[pos + 2] & 63) as u32) << 6)
            | (d[pos + 3] & 63) as u32
    };
    is_word_scalar(sc)
}

pub(crate) fn ref_word_left_ok(d: &[u8], pos: usize, uni: bool) -> bool {
    if pos == 0 {
        return true;
    }
    let mut p = pos - 1;
    let mut back: usize = 0;
    while p > 0 && back < 3 && (d[p] & 192) == 128 {
        p -= 1;
        back += 1;
    }
    let w = match_utf8(d, p);
    !(w == pos - p && ref_word_at(d, p, uni))
}

pub(crate) fn ref_word_spans(base: &Matcher, d: &[u8], uni: bool) -> Vec<Span> {
    let mut out: Vec<Span> = Vec::new();
    let mut at: usize = 0;
    let mut last_end: Option<usize> = None;
    while at <= d.len() {
        if base.anchored && at > 0 {
            break;
        }
        match find_bytes(base, &d[at..]) {
            None => {
                break;
            }
            Some(sp) => {
                let start = at + sp.lo;
                let end = at + sp.hi;
                let mut best = usize::MAX;
                if ref_word_left_ok(d, start, uni) {
                    if !ref_word_at(d, end, uni) {
                        best = end;
                    } else {
                        let mut st: usize = 1;
                        let mut pos = start;
                        while pos < end {
                            let w = match_utf8(d, pos);
                            if w == 0 {
                                break;
                            }
                            let cls: usize = if d[pos] < 128 {
                                base.alphabet.ascii[d[pos] as usize] as usize
                            } else {
                                match_wide_step(base, d, pos).cls
                            };
                            if (base.accepts[st] & (1 << cls)) != 0 && !ref_word_at(d, pos, uni) {
                                best = pos;
                            }
                            st = base.next[st * base.stride + cls] as usize;
                            if st == 0 {
                                break;
                            }
                            pos += w;
                        }
                    }
                }
                if best != usize::MAX {
                    if best == start && last_end == Some(best) {
                        if best < d.len() {
                            at = pike_step_empty(d, best);
                        } else {
                            break;
                        }
                    } else {
                        out.push(Span {
                            lo: start,
                            hi: best,
                        });
                        last_end = Some(best);
                        if best > start {
                            at = best;
                        } else if best < d.len() {
                            at = pike_step_empty(d, best);
                        } else {
                            break;
                        }
                    }
                } else if start < d.len() {
                    let w = match_utf8(d, start);
                    at = start + (if w == 0 { 1 } else { w });
                } else {
                    break;
                }
            }
        }
    }
    out
}

#[test]
fn analyze_has_upper_literal_covers_literals_classes_hex_escapes_p_lu_p_lt_and_i_scopes() {
    assert!(analyze("A").unwrap().has_upper_literal);
    assert!(analyze("fooBar").unwrap().has_upper_literal);
    assert!(analyze("É").unwrap().has_upper_literal);
    assert!(analyze("Ω").unwrap().has_upper_literal);
    assert!(analyze("K").unwrap().has_upper_literal);
    assert!(analyze("ǅ").unwrap().has_upper_literal);
    assert!(analyze("[a-zA-Z]").unwrap().has_upper_literal);
    assert!(analyze("[éÉ]").unwrap().has_upper_literal);
    assert!(analyze("[^A]").unwrap().has_upper_literal);
    assert!(analyze("\\x41").unwrap().has_upper_literal);
    assert!(analyze("\\x4a").unwrap().has_upper_literal);
    assert!(analyze("\\x4A").unwrap().has_upper_literal);
    assert!(analyze("\\x{00C9}").unwrap().has_upper_literal);
    assert!(analyze("\\p{Lu}").unwrap().has_upper_literal);
    assert!(analyze("[\\p{Lu}]").unwrap().has_upper_literal);
    assert!(analyze("\\p{Lt}").unwrap().has_upper_literal);
    assert!(analyze("[\\p{Lt}]").unwrap().has_upper_literal);
    assert!(analyze("\\P{Lu}").unwrap().has_upper_literal);
    assert!(analyze("(?i:foo)Bar").unwrap().has_upper_literal);
    assert!(analyze("(?i:a(?-i:B))").unwrap().has_upper_literal);
    assert!(analyze("\\\\p\\{Lu\\}").unwrap().has_upper_literal);
    assert!(!analyze("").unwrap().has_upper_literal);
    assert!(!analyze("abc").unwrap().has_upper_literal);
    assert!(!analyze("é").unwrap().has_upper_literal);
    assert!(!analyze("ſ").unwrap().has_upper_literal);
    assert!(!analyze("(?i)a").unwrap().has_upper_literal);
    assert!(!analyze("(?i)FOO").unwrap().has_upper_literal);
    assert!(!analyze("(?i:FOO)bar").unwrap().has_upper_literal);
    assert!(!analyze("(?i)[\\p{Lu}]").unwrap().has_upper_literal);
    assert!(!analyze("\\d").unwrap().has_upper_literal);
    assert!(!analyze("\\D").unwrap().has_upper_literal);
    assert!(!analyze("\\w").unwrap().has_upper_literal);
    assert!(!analyze("\\W").unwrap().has_upper_literal);
    assert!(!analyze("\\s").unwrap().has_upper_literal);
    assert!(!analyze("\\S").unwrap().has_upper_literal);
    assert!(!analyze("\\x66").unwrap().has_upper_literal);
    assert!(!analyze("\\x6A").unwrap().has_upper_literal);
    assert!(!analyze("\\x{00E9}").unwrap().has_upper_literal);
    assert!(!analyze("[^a]").unwrap().has_upper_literal);
    assert!(!analyze("[ -~]").unwrap().has_upper_literal);
    assert!(!analyze("\\p{L}").unwrap().has_upper_literal);
    assert!(!analyze("\\p{Nd}").unwrap().has_upper_literal);
    // Unsupported binary property still refuses; POSIX [:upper:] now parses and flags smart-case.
    assert!(analyze("\\p{Uppercase}").unwrap().has_upper_literal);
    assert!(analyze("\\p{Upper}").unwrap().has_upper_literal);
    assert!(!analyze("(?i)\\p{Uppercase}").unwrap().has_upper_literal);
    assert!(analyze("[[:upper:]]").unwrap().has_upper_literal);
}

#[test]
fn analyze_allows_ascii_fast_can_match_newline_dotall_s_and_anchored_start() {
    assert!(analyze("foo[0-9]+").unwrap().allows_ascii_fast);
    assert!(analyze("\\w+@\\w+\\.\\w+").unwrap().allows_ascii_fast);
    assert!(analyze("\\d+\\s+\\bfoo\\b").unwrap().allows_ascii_fast);
    assert!(analyze("(?i)status").unwrap().allows_ascii_fast);
    assert!(analyze("\\x7f").unwrap().allows_ascii_fast);
    assert!(analyze("\\\\p\\{Lu\\}").unwrap().allows_ascii_fast);
    assert!(!analyze("café").unwrap().allows_ascii_fast);
    assert!(!analyze("(?i)ſ").unwrap().allows_ascii_fast);
    assert!(!analyze("(?i)K").unwrap().allows_ascii_fast);
    assert!(!analyze("\\x80").unwrap().allows_ascii_fast);
    assert!(!analyze("\\x{00ff}").unwrap().allows_ascii_fast);
    assert!(!analyze("\\p{Lu}").unwrap().allows_ascii_fast);
    assert!(!analyze("[\\p{Lu}]").unwrap().allows_ascii_fast);
    assert!(!analyze("\\P{Nd}").unwrap().allows_ascii_fast);
    assert!(!analyze("abc").unwrap().can_match_newline);
    assert!(!analyze(".").unwrap().can_match_newline);
    assert!(analyze("(?s).").unwrap().can_match_newline);
    assert!(analyze("(?s:.)").unwrap().can_match_newline);
    assert!(!analyze("(?s)(?-s).").unwrap().can_match_newline);
    assert!(!analyze("(?s:(?-s:.))").unwrap().can_match_newline);
    assert!(analyze("\\s").unwrap().can_match_newline);
    assert!(!analyze("\\S").unwrap().can_match_newline);
    assert!(analyze("[^a]").unwrap().can_match_newline);
    assert!(!analyze("[^\\n]+").unwrap().can_match_newline);
    assert!(analyze("\\n").unwrap().can_match_newline);
    assert!(analyze("a\nb").unwrap().can_match_newline);
    assert!(analyze("\\x0a").unwrap().can_match_newline);
    assert!(analyze("\\x{a}").unwrap().can_match_newline);
    assert!(analyze("[\\x09-\\x0b]").unwrap().can_match_newline);
    assert!(!analyze("a\\\\nb").unwrap().can_match_newline);
    assert!(!analyze("(?!\\n)a").unwrap().can_match_newline);
    assert!(!analyze("\\n{0}a").unwrap().can_match_newline);
    assert!(analyze("\\D").unwrap().can_match_newline);
    assert!(!analyze("\\d").unwrap().can_match_newline);
    assert!(analyze("\\p{Cc}").unwrap().can_match_newline);
    let mdot = Matcher::compile("(?s)a.b", CompileOptions::default()).unwrap();
    assert!(mdot.matches("a\nb") && mdot.matches("axb"));
    let mndot = Matcher::compile("(?s)a(?-s:.)b", CompileOptions::default()).unwrap();
    assert!(!mndot.matches("a\nb") && mndot.matches("axb"));
    let p_anc = parse_unicode("^fn ").unwrap();
    assert!(p_anc.info().anchored_start);
    assert!(lits_eq(
        &p_anc.info().lead_literals,
        &vec!["fn ".to_string()]
    ));
    let m_anc = Matcher::from_parsed(&p_anc, CompileOptions::default()).unwrap();
    assert!(matches!(
        find(&m_anc, "fn main"),
        Some(Span { lo: 0, hi: 3 })
    ));
    assert!(find(&m_anc, "x fn main").is_none());
    assert!(!analyze("fn ").unwrap().anchored_start);
    assert!(analyze("^foo|^bar").unwrap().anchored_start);
    let p_mix = parse_unicode("^foo|bar").unwrap();
    assert!(
        !p_mix.anchored && p_mix.mixed_anchor && p_mix.has_choice && !p_mix.info().anchored_start
    );
    let m_mix = Matcher::from_parsed(&p_mix, CompileOptions::default()).unwrap();
    assert!(!m_mix.has_flat_dfa());
    assert!(matches!(find(&m_mix, "foo"), Some(Span { lo: 0, hi: 3 })));
    assert!(find(&m_mix, "xfoo").is_none());
    assert!(matches!(find(&m_mix, "xbar"), Some(Span { lo: 1, hi: 4 })));
}

#[test]
fn analyze_lead_literals_extracts_exact_ast_prefixes_across_groups_repeats_and_64_branch_cap() {
    assert!(lits_eq(
        &analyze("(foo|bar)[0-9]+").unwrap().lead_literals,
        &vec!["foo".to_string(), "bar".to_string()]
    ));
    assert_eq!(analyze("(foo|bar)?").unwrap().lead_literals.len(), 0);
    assert!(lits_eq(
        &analyze("(?:a|b|c)").unwrap().lead_literals,
        &vec!["a".to_string(), "b".to_string(), "c".to_string()]
    ));
    assert!(lits_eq(
        &analyze("((a|b)|c)x").unwrap().lead_literals,
        &vec!["ax".to_string(), "bx".to_string(), "cx".to_string()]
    ));
    assert!(lits_eq(
        &analyze("pre_(foo|bar)_suf").unwrap().lead_literals,
        &vec!["pre_foo_suf".to_string(), "pre_bar_suf".to_string()]
    ));
    assert!(lits_eq(
        &analyze("https?://").unwrap().lead_literals,
        &vec!["http".to_string()]
    ));
    assert!(lits_eq(
        &analyze("a+b").unwrap().lead_literals,
        &vec!["a".to_string()]
    ));
    assert!(lits_eq(
        &analyze("a{3}b").unwrap().lead_literals,
        &vec!["aaab".to_string()]
    ));
    assert!(lits_eq(
        &analyze("a{3,}b").unwrap().lead_literals,
        &vec!["aaa".to_string()]
    ));
    assert!(lits_eq(
        &analyze("a{0}foo").unwrap().lead_literals,
        &vec!["foo".to_string()]
    ));
    assert!(lits_eq(
        &analyze("foo\\.bar").unwrap().lead_literals,
        &vec!["foo.bar".to_string()]
    ));
    assert!(lits_eq(
        &analyze("\\x66oo").unwrap().lead_literals,
        &vec!["foo".to_string()]
    ));
    assert!(lits_eq(
        &analyze("^foo|^bar").unwrap().lead_literals,
        &vec!["foo".to_string(), "bar".to_string()]
    ));
    assert!(lits_eq(
        &analyze("\\bfoo\\b").unwrap().lead_literals,
        &vec!["foo".to_string()]
    ));
    assert!(lits_eq(
        &analyze("(foo|)bar").unwrap().lead_literals,
        &vec!["foobar".to_string(), "bar".to_string()]
    ));
    assert!(lits_eq(
        &analyze("foo(?i)bar").unwrap().lead_literals,
        &vec!["foo".to_string()]
    ));
    assert!(lits_eq(
        &analyze("café").unwrap().lead_literals,
        &vec!["café".to_string()]
    ));
    assert!(lits_eq(
        &analyze("a[\\[]b|c").unwrap().lead_literals,
        &vec!["a[b".to_string(), "c".to_string()]
    ));
    assert_eq!(analyze("(?i)foo").unwrap().lead_literals.len(), 0);
    assert_eq!(analyze("(?i)(foo|bar)").unwrap().lead_literals.len(), 0);
    assert_eq!(analyze("(?i:foo)|bar").unwrap().lead_literals.len(), 0);
    assert_eq!(analyze("(?i)s").unwrap().lead_literals.len(), 0);
    assert_eq!(analyze("(?i)k").unwrap().lead_literals.len(), 0);
    assert_eq!(analyze("a*b").unwrap().lead_literals.len(), 0);
    assert_eq!(analyze("foo|").unwrap().lead_literals.len(), 0);
    assert_eq!(analyze("").unwrap().lead_literals.len(), 0);
    assert_eq!(analyze("[0-9]+foo").unwrap().lead_literals.len(), 0);
    assert_eq!(analyze("^").unwrap().lead_literals.len(), 0);
    // 64 branches succeed; 65 branches bail cleanly to empty.
    let mut b64 = "x0".to_string();
    for i in 1..64 {
        b64.push_str(&format!("|x{i}"));
    }
    assert_eq!(analyze(&b64).unwrap().lead_literals.len(), 64);
    b64.push_str("|x64");
    assert_eq!(analyze(&b64).unwrap().lead_literals.len(), 0);
    assert_eq!(analyze("(a|b){6}").unwrap().lead_literals.len(), 64);
    assert_eq!(analyze("(a|b){7}").unwrap().lead_literals.len(), 64);
}

#[test]
fn analyze_required_literal_sets_extracts_exact_ascii_alt_runs_from_ast() {
    let g1 = parse_runtime("svc-(0[0-9]|1[0-5]).*ms=[89][0-9]{2}")
        .unwrap()
        .required_literal_sets();
    assert!(
        g1.len() == 1
            && lits_eq(
                &g1[0].clone(),
                &vec!["ms=8".to_string(), "ms=9".to_string()]
            )
    );
    let g2 = parse_runtime("svc-(0[0-9]|1[0-5]).*ms=[8-9][0-9]{2}")
        .unwrap()
        .required_literal_sets();
    assert!(
        g2.len() == 1
            && lits_eq(
                &g2[0].clone(),
                &vec!["ms=8".to_string(), "ms=9".to_string()]
            )
    );
    let g3 = parse_runtime("svc-(0[0-9]|1[0-5]).*ms=(?:8|9)[0-9]{2}")
        .unwrap()
        .required_literal_sets();
    assert!(
        g3.len() == 1
            && lits_eq(
                &g3[0].clone(),
                &vec!["ms=8".to_string(), "ms=9".to_string()]
            )
    );
    let g4 = parse_runtime("svc-[01][0-9].*ms=[89][0-9]{2}")
        .unwrap()
        .required_literal_sets();
    assert_eq!(g4.len(), 2);
    assert!(
        lits_eq(
            &g4[0].clone(),
            &vec!["svc-0".to_string(), "svc-1".to_string()]
        ) && lits_eq(
            &g4[1].clone(),
            &vec!["ms=8".to_string(), "ms=9".to_string()]
        )
    );
    let g5 = parse_runtime("ms=[89]+x").unwrap().required_literal_sets();
    assert!(
        g5.len() == 1
            && lits_eq(
                &g5[0].clone(),
                &vec!["ms=8".to_string(), "ms=9".to_string()]
            )
    );
    let g6 = parse_runtime("ms=[89]{2}x")
        .unwrap()
        .required_literal_sets();
    assert!(
        g6.len() == 1
            && lits_eq(
                &g6[0].clone(),
                &vec![
                    "ms=88x".to_string(),
                    "ms=89x".to_string(),
                    "ms=98x".to_string(),
                    "ms=99x".to_string()
                ]
            )
    );
    let g7 = parse_runtime("a(bc|de)+").unwrap().required_literal_sets();
    assert!(g7.len() == 1 && lits_eq(&g7[0].clone(), &vec!["abc".to_string(), "ade".to_string()]));
    let g8 = parse_runtime("ab[--a]").unwrap().required_literal_sets();
    assert!(g8.len() == 1 && lits_eq(&g8[0].clone(), &vec!["ab-".to_string(), "aba".to_string()]));
    let g9 = parse_runtime("(?x) svc- (0[0-9]|1[0-5]) .* ms=[89][0-9]{2}")
        .unwrap()
        .required_literal_sets();
    assert!(
        g9.len() == 1
            && lits_eq(
                &g9[0].clone(),
                &vec!["ms=8".to_string(), "ms=9".to_string()]
            )
    );
    let g10 = parse_runtime("((?:foo|bar).*)+")
        .unwrap()
        .required_literal_sets();
    assert!(
        g10.len() == 1 && lits_eq(&g10[0].clone(), &vec!["foo".to_string(), "bar".to_string()])
    );
    assert_eq!(
        parse_runtime("((?:foo|bar).*)*")
            .unwrap()
            .required_literal_sets()
            .len(),
        0
    );
    assert_eq!(
        parse_runtime("ms=[89]?")
            .unwrap()
            .required_literal_sets()
            .len(),
        0
    );
    assert_eq!(
        parse_runtime("ms=[89]*")
            .unwrap()
            .required_literal_sets()
            .len(),
        0
    );
    assert_eq!(
        parse_runtime("ms=[89]{0,2}")
            .unwrap()
            .required_literal_sets()
            .len(),
        0
    );
    assert!(parse_runtime("ms=[89]{,2}").is_err());
    assert_eq!(
        parse_runtime("ms=[0-9]")
            .unwrap()
            .required_literal_sets()
            .len(),
        0
    );
    assert_eq!(
        parse_runtime("svc-.*ms=[89]|other")
            .unwrap()
            .required_literal_sets()
            .len(),
        0
    );
    assert_eq!(
        parse_runtime("(?:foo|)")
            .unwrap()
            .required_literal_sets()
            .len(),
        0
    );
    assert_eq!(
        parse_runtime("foo(?![89])")
            .unwrap()
            .required_literal_sets()
            .len(),
        0
    );
    assert_eq!(
        parse_runtime("ab(?![89])cd")
            .unwrap()
            .required_literal_sets()
            .len(),
        0
    );
    assert_eq!(
        parse_runtime("ab(?![0-9])[89]")
            .unwrap()
            .required_literal_sets()
            .len(),
        0
    );
    assert_eq!(
        parse_runtime("ms=[\\n8]")
            .unwrap()
            .required_literal_sets()
            .len(),
        0
    );
    assert_eq!(
        parse_runtime("(?i:ms)=[89]")
            .unwrap()
            .required_literal_sets()
            .len(),
        0
    );
    assert_eq!(
        parse_runtime("(?i:ok)=[89]")
            .unwrap()
            .required_literal_sets()
            .len(),
        0
    );
    let g_fold = parse_runtime("(?-u:(?i:ab))=[89]")
        .unwrap()
        .required_literal_sets();
    assert!(g_fold.len() == 1 && g_fold[0].len() == 8);
    let g_x38 = parse_runtime_bytes("ms=[\\x38\\x39]")
        .unwrap()
        .required_literal_sets();
    assert!(
        g_x38.len() == 1
            && lits_eq(
                &g_x38[0].clone(),
                &vec!["ms=8".to_string(), "ms=9".to_string()]
            )
    );
    assert_eq!(
        parse_runtime_bytes("ms=[\\x80\\x81]")
            .unwrap()
            .required_literal_sets()
            .len(),
        0
    );
    assert_eq!(
        parse_runtime("ab(?:foo|bar){2}{0}z")
            .unwrap()
            .required_literal_sets()
            .len(),
        0
    );
    assert_eq!(
        parse_runtime("ab(?:foo|bar){ 0,1}z")
            .unwrap()
            .required_literal_sets()
            .len(),
        0
    );
    let g_dig = parse_runtime("ab[[:digit:]](?:foo|bar)")
        .unwrap()
        .required_literal_sets();
    assert!(
        g_dig.len() == 1
            && lits_eq(
                &g_dig[0].clone(),
                &vec!["foo".to_string(), "bar".to_string()]
            )
    );
    let g_msg = parse_runtime("\"msg\":\"[^\"]*(?:failed|timeout|error)[^\"]*\"")
        .unwrap()
        .required_literal_sets();
    assert!(
        g_msg.len() == 1
            && lits_eq(
                &g_msg[0].clone(),
                &vec![
                    "failed".to_string(),
                    "timeout".to_string(),
                    "error".to_string()
                ]
            )
    );
    // Standalone repeated choices carry their body's exact ASCII arm set through repeats.
    let g_r1 = parse_runtime("(?:foo|bar)+")
        .unwrap()
        .required_literal_sets();
    assert!(
        g_r1.len() == 1
            && lits_eq(
                &g_r1[0].clone(),
                &vec!["foo".to_string(), "bar".to_string()]
            )
    );
    let g_r2 = parse_runtime("((?:foo|bar)){2,5}")
        .unwrap()
        .required_literal_sets();
    assert!(
        g_r2.len() == 1
            && lits_eq(
                &g_r2[0].clone(),
                &vec!["foo".to_string(), "bar".to_string()]
            )
    );
    let g_r3 = parse_runtime("(?:err|warn|fail){2}")
        .unwrap()
        .required_literal_sets();
    assert!(
        g_r3.len() == 1
            && lits_eq(
                &g_r3[0].clone(),
                &vec!["err".to_string(), "warn".to_string(), "fail".to_string()]
            )
    );
    let g_r3b = parse_runtime("(?:err|warn|fail){2,3}")
        .unwrap()
        .required_literal_sets();
    assert!(
        g_r3b.len() == 1
            && lits_eq(
                &g_r3b[0].clone(),
                &vec!["err".to_string(), "warn".to_string(), "fail".to_string()]
            )
    );
    let g_r4 = parse_runtime("((?:err|warn|fail){2})+")
        .unwrap()
        .required_literal_sets();
    assert!(
        g_r4.len() == 1
            && lits_eq(
                &g_r4[0].clone(),
                &vec!["err".to_string(), "warn".to_string(), "fail".to_string()]
            )
    );
    assert_eq!(
        parse_runtime("(?:foo|bar)*")
            .unwrap()
            .required_literal_sets()
            .len(),
        0
    );
    assert_eq!(
        parse_runtime("(?:foo|bar){0,2}")
            .unwrap()
            .required_literal_sets()
            .len(),
        0
    );
    assert_eq!(
        parse_runtime("(?:foo|bar){0}")
            .unwrap()
            .required_literal_sets()
            .len(),
        0
    );
    assert_eq!(
        parse_runtime("(?:a|b)+")
            .unwrap()
            .required_literal_sets()
            .len(),
        0
    );
    assert_eq!(
        parse_runtime("(?:a|b|c){2}")
            .unwrap()
            .required_literal_sets()
            .len(),
        0
    );
    // Unwrapped Part.Repeat roots expand inner exact repeats matching anchored Part.Series roots.
    let g_r5 = parse_runtime("((?:ab|cd){2})+")
        .unwrap()
        .required_literal_sets();
    let g_r5a = parse_runtime("^((?:ab|cd){2})+")
        .unwrap()
        .required_literal_sets();
    assert!(
        g_r5.len() == 1
            && lits_eq(
                &g_r5[0].clone(),
                &vec![
                    "abab".to_string(),
                    "abcd".to_string(),
                    "cdab".to_string(),
                    "cdcd".to_string()
                ]
            )
    );
    assert!(g_r5a.len() == 1 && lits_eq(&g_r5a[0].clone(), &g_r5[0].clone()));
    let g_r6 = parse_runtime("([ab]{3})+").unwrap().required_literal_sets();
    let g_r6a = parse_runtime("^([ab]{3})+")
        .unwrap()
        .required_literal_sets();
    assert!(
        g_r6.len() == 1
            && lits_eq(
                &g_r6[0].clone(),
                &vec![
                    "aaa".to_string(),
                    "aab".to_string(),
                    "aba".to_string(),
                    "abb".to_string(),
                    "baa".to_string(),
                    "bab".to_string(),
                    "bba".to_string(),
                    "bbb".to_string()
                ]
            )
    );
    assert!(g_r6a.len() == 1 && lits_eq(&g_r6a[0].clone(), &g_r6[0].clone()));
    let g_r7 = parse_runtime("((?:foo|bar){2}){2}")
        .unwrap()
        .required_literal_sets();
    let g_r7a = parse_runtime("^((?:foo|bar){2}){2}")
        .unwrap()
        .required_literal_sets();
    assert!(
        g_r7.len() == 1
            && lits_eq(
                &g_r7[0].clone(),
                &vec![
                    "foofoo".to_string(),
                    "foobar".to_string(),
                    "barfoo".to_string(),
                    "barbar".to_string()
                ]
            )
    );
    assert!(g_r7a.len() == 1 && lits_eq(&g_r7a[0].clone(), &g_r7[0].clone()));
    let g_r8 = parse_runtime("((?:foo|bar){2})+")
        .unwrap()
        .required_literal_sets();
    assert!(
        g_r8.len() == 1
            && lits_eq(
                &g_r8[0].clone(),
                &vec![
                    "foofoo".to_string(),
                    "foobar".to_string(),
                    "barfoo".to_string(),
                    "barbar".to_string()
                ]
            )
    );
    assert_eq!(
        parse_runtime("((?:a|b){2})+")
            .unwrap()
            .required_literal_sets()
            .len(),
        0
    );
    assert_eq!(
        parse_runtime("((?:ab|cd){2})*")
            .unwrap()
            .required_literal_sets()
            .len(),
        0
    );
    assert_eq!(
        parse_runtime("((?:foo){3})+")
            .unwrap()
            .required_literal_sets()
            .len(),
        0
    );
    // Capped exact `{m}` repeats in `Part.Series` still name their body's arm set and match `{m,m+1}`.
    let g_c1 = parse_runtime("svc-.*(?:err|warn|fail){2}")
        .unwrap()
        .required_literal_sets();
    assert!(
        g_c1.len() == 1
            && lits_eq(
                &g_c1[0].clone(),
                &vec!["err".to_string(), "warn".to_string(), "fail".to_string()]
            )
    );
    let g_c1b = parse_runtime("svc-.*(?:err|warn|fail){2,3}")
        .unwrap()
        .required_literal_sets();
    assert!(
        g_c1b.len() == 1
            && lits_eq(
                &g_c1b[0].clone(),
                &vec!["err".to_string(), "warn".to_string(), "fail".to_string()]
            )
    );
    let g_c2 = parse_runtime("svc-.*(?:foo|bar){4}")
        .unwrap()
        .required_literal_sets();
    assert!(
        g_c2.len() == 1
            && lits_eq(
                &g_c2[0].clone(),
                &vec!["foo".to_string(), "bar".to_string()]
            )
    );
    let g_c2b = parse_runtime("svc-.*(?:foo|bar){4,5}")
        .unwrap()
        .required_literal_sets();
    assert!(
        g_c2b.len() == 1
            && lits_eq(
                &g_c2b[0].clone(),
                &vec!["foo".to_string(), "bar".to_string()]
            )
    );
    let g_c3 = parse_runtime("svc-.*(?:foo|bar){9}")
        .unwrap()
        .required_literal_sets();
    assert!(
        g_c3.len() == 1
            && lits_eq(
                &g_c3[0].clone(),
                &vec!["foo".to_string(), "bar".to_string()]
            )
    );
    let g_c3b = parse_runtime("svc-.*(?:foo|bar){9,10}")
        .unwrap()
        .required_literal_sets();
    assert!(
        g_c3b.len() == 1
            && lits_eq(
                &g_c3b[0].clone(),
                &vec!["foo".to_string(), "bar".to_string()]
            )
    );
    let g_c4 = parse_runtime("ab(?:err|warn|fail){2}")
        .unwrap()
        .required_literal_sets();
    assert!(
        g_c4.len() == 1
            && lits_eq(
                &g_c4[0].clone(),
                &vec![
                    "aberr".to_string(),
                    "abwarn".to_string(),
                    "abfail".to_string()
                ]
            )
    );
    let g_c4b = parse_runtime("ab(?:err|warn|fail){2,3}")
        .unwrap()
        .required_literal_sets();
    assert!(
        g_c4b.len() == 1
            && lits_eq(
                &g_c4b[0].clone(),
                &vec![
                    "aberr".to_string(),
                    "abwarn".to_string(),
                    "abfail".to_string()
                ]
            )
    );
    let g_c5 = parse_runtime("ab(?:err|warn|fail){2}z")
        .unwrap()
        .required_literal_sets();
    assert!(
        g_c5.len() == 1
            && lits_eq(
                &g_c5[0].clone(),
                &vec![
                    "aberr".to_string(),
                    "abwarn".to_string(),
                    "abfail".to_string()
                ]
            )
    );
    let g_c6 = parse_runtime("(?:foo|bar|baz)(?:err|warn|fail){2}")
        .unwrap()
        .required_literal_sets();
    assert_eq!(g_c6.len(), 2);
    assert!(
        lits_eq(
            &g_c6[0].clone(),
            &vec!["foo".to_string(), "bar".to_string(), "baz".to_string()]
        ) && lits_eq(
            &g_c6[1].clone(),
            &vec!["err".to_string(), "warn".to_string(), "fail".to_string()]
        )
    );
    let long_a = repeat_str("a", 35);
    let long_b = repeat_str("b", 35);
    let g_lim = parse_runtime(&format!("ab(?:{long_a}|{long_b}){{2}}"))
        .unwrap()
        .required_literal_sets();
    assert!(
        g_lim.len() == 1
            && lits_eq(
                &g_lim[0].clone(),
                &vec![format!("ab{long_a}"), format!("ab{long_b}")]
            )
    );
}

#[test]
fn word_option_unicode_ascii_u_case_folding_and_differential_parity_with_bgrep_w() {
    // Unicode boundaries: café / éfoo / fooé
    let mcaf = Matcher::compile(
        "caf",
        CompileOptions {
            word: true,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(find(&mcaf, "café").is_none());
    assert!(matches!(
        find(&mcaf, "caf-bar"),
        Some(Span { lo: 0, hi: 3 })
    ));
    let mfoo = Matcher::compile(
        "foo",
        CompileOptions {
            word: true,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(find(&mfoo, "éfoo").is_none());
    assert!(find(&mfoo, "fooé").is_none());
    assert!(matches!(find(&mfoo, "—foo—"), Some(Span { lo: 3, hi: 6 })));
    let mcafe = Matcher::compile(
        "café",
        CompileOptions {
            word: true,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(matches!(
        find(&mcafe, "xx café! yy"),
        Some(Span { lo: 3, hi: 8 })
    ));
    assert!(find(&mcafe, "caféx").is_none());
    // Case-folded Unicode word matching (long-s & accented).
    let mst = Matcher::compile(
        "(?i)status",
        CompileOptions {
            word: true,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(matches!(find(&mst, "STATUS!"), Some(Span { lo: 0, hi: 6 })));
    assert!(matches!(find(&mst, "ſtatus!"), Some(Span { lo: 0, hi: 7 })));
    assert!(find(&mst, "STATUSx").is_none());
    assert!(
        find(
            &Matcher::compile(
                "(?i)caf",
                CompileOptions {
                    word: true,
                    ..CompileOptions::default()
                }
            )
            .unwrap(),
            "CAFÉ"
        )
        .is_none()
    );
    assert!(matches!(
        find(
            &Matcher::compile(
                "(?i)caf",
                CompileOptions {
                    word: true,
                    ..CompileOptions::default()
                }
            )
            .unwrap(),
            "CAF!"
        ),
        Some(Span { lo: 0, hi: 3 })
    ));
    // ASCII boundaries via inline (?-u) and Matcher.compile_with_unicode(..., ascii(), word: true).
    let mfoo_a = Matcher::compile(
        "(?-u)foo",
        CompileOptions {
            word: true,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(matches!(find(&mfoo_a, "éfoo"), Some(Span { lo: 2, hi: 5 })));
    assert!(matches!(find(&mfoo_a, "fooé"), Some(Span { lo: 0, hi: 3 })));
    let mcaf_a = Matcher::compile_with_unicode(
        "caf",
        &ascii(),
        CompileOptions {
            word: true,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(mcaf_a.fast);
    assert!(matches!(find(&mcaf_a, "café"), Some(Span { lo: 0, hi: 3 })));
    // Inner \b compatibility and mixed Unicode/ASCII refusal.
    assert!(matches!(
        find(
            &Matcher::compile(
                "\\bfoo\\b",
                CompileOptions {
                    word: true,
                    ..CompileOptions::default()
                }
            )
            .unwrap(),
            "foo!"
        ),
        Some(Span { lo: 0, hi: 3 })
    ));
    assert!(matches!(
        find(
            &Matcher::compile(
                "(?-u)\\bcaf\\b",
                CompileOptions {
                    word: true,
                    ..CompileOptions::default()
                }
            )
            .unwrap(),
            "café"
        ),
        Some(Span { lo: 0, hi: 3 })
    ));
    assert!(match (|| {
        let _ = Matcher::compile(
            "(?-u:\\bcaf\\b)",
            CompileOptions {
                word: true,
                ..CompileOptions::default()
            },
        )?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Refused { .. }) => true,
    });
    // Differential parity against ref_word_spans (bgrep's regex_longest_word_end algorithm).
    let pats: [String; 13] = [
        "foo".to_string(),
        "foo|foo-".to_string(),
        "foo-|foo".to_string(),
        "foo|foo-?".to_string(),
        "[a-z]+-?".to_string(),
        "a+|a+-".to_string(),
        "foo([^)]+bar)?".to_string(),
        "a|a-|a-b|a-b-".to_string(),
        "^foo-?".to_string(),
        "-?".to_string(),
        "a*".to_string(),
        ".".to_string(),
        "b?".to_string(),
    ];
    let inputs: [String; 12] = [
        String::new(),
        "foo".to_string(),
        "foo-bar".to_string(),
        "foo-".to_string(),
        "foo- bar".to_string(),
        "xfoo-bar".to_string(),
        "abc-def".to_string(),
        "a-b-c".to_string(),
        "-bar".to_string(),
        "a ".to_string(),
        "-a-".to_string(),
        "éx —x café éfoo fooé".to_string(),
    ];
    for pi in 0..13 {
        let base = Matcher::compile(&pats[pi], CompileOptions::default()).unwrap();
        let mw = Matcher::compile(
            &pats[pi],
            CompileOptions {
                word: true,
                ..CompileOptions::default()
            },
        )
        .unwrap();
        for ii in 0..12 {
            let b = text_buf(&inputs[ii]);
            let want = ref_word_spans(&base, &b[..], true);
            let got = find_all_bytes(&mw, &b[..]);
            assert!(spans_eq(&got, &want));
            assert_eq!(is_match_bytes(&mw, &b[..]), (want.len() > 0));
            assert_eq!(is_match(&mw, &inputs[ii]), (want.len() > 0));
        }
    }
    // Lead-skip past word-preceded hit, anchored alternation, and 20-scalar slow-fallback parity.
    assert!(matches!(
        find(&mst, "aSTATUS! STATUS!"),
        Some(Span { lo: 9, hi: 15 })
    ));
    assert!(matches!(
        find(
            &Matcher::compile(
                "^foo|^bar",
                CompileOptions {
                    word: true,
                    ..CompileOptions::default()
                }
            )
            .unwrap(),
            "bar!"
        ),
        Some(Span { lo: 0, hi: 3 })
    ));
    assert!(
        find(
            &Matcher::compile(
                "^foo|^bar",
                CompileOptions {
                    word: true,
                    ..CompileOptions::default()
                }
            )
            .unwrap(),
            "barx"
        )
        .is_none()
    );
    assert!(
        find(
            &Matcher::compile(
                "^foo|^bar",
                CompileOptions {
                    word: true,
                    ..CompileOptions::default()
                }
            )
            .unwrap(),
            " bar"
        )
        .is_none()
    );
    assert!(matches!(
        find(
            &Matcher::compile(
                "a|ab",
                CompileOptions {
                    word: true,
                    ..CompileOptions::default()
                }
            )
            .unwrap(),
            "ab "
        ),
        Some(Span { lo: 0, hi: 2 })
    ));
    assert!(
        find(
            &Matcher::compile(
                "a|ab",
                CompileOptions {
                    word: true,
                    ..CompileOptions::default()
                }
            )
            .unwrap(),
            "abc"
        )
        .is_none()
    );
    assert!(matches!(
        find(
            &Matcher::compile(
                "",
                CompileOptions {
                    word: true,
                    ..CompileOptions::default()
                }
            )
            .unwrap(),
            ""
        ),
        Some(Span { lo: 0, hi: 0 })
    ));
    assert!(
        find(
            &Matcher::compile(
                "",
                CompileOptions {
                    word: true,
                    ..CompileOptions::default()
                }
            )
            .unwrap(),
            "a"
        )
        .is_none()
    );
    let dashes = "————————————————————x".to_string();
    let md = Matcher::compile(
        ".",
        CompileOptions {
            word: true,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    let bd = text_buf(&dashes);
    assert!(spans_eq(
        &find_all_bytes(&md, &bd[..]),
        &ref_word_spans(
            &Matcher::compile(".", CompileOptions::default()).unwrap(),
            &bd[..],
            true
        )
    ));
    // ASCII Matcher.compile_with_unicode(..., word: true) differential parity on Unicode text.
    let mwa = Matcher::compile_with_unicode(
        "foo|foo-?",
        &ascii(),
        CompileOptions {
            word: true,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    let bu = text_buf("éfoo fooé foo-bar foo- é");
    assert!(spans_eq(
        &find_all_bytes(&mwa, &bu[..]),
        &ref_word_spans(
            &Matcher::compile_with_unicode("foo|foo-?", &ascii(), CompileOptions::default())
                .unwrap(),
            &bu[..],
            false
        )
    ));
    // Whole-word `-w` (`word: true`) requires valid UTF-8 non-word scalars or BOF/EOF on both sides
    // (matching `rg 16.0.0 -w`), while explicit `\b` still treats invalid UTF-8 as non-word.
    let mut bad = vec![0xff];
    push_str_bytes(&mut bad, "foo");
    bad.push(0xff);
    assert!(find_bytes(&mfoo, &bad[..]).is_none());
    assert!(matches!(
        find_bytes(
            &Matcher::compile("\\bfoo\\b", CompileOptions::default()).unwrap(),
            &bad[..]
        ),
        Some(Span { lo: 1, hi: 4 })
    ));
    assert!(
        find_bytes(
            &Matcher::compile(
                "foo$",
                CompileOptions {
                    word: true,
                    ..CompileOptions::default()
                }
            )
            .unwrap(),
            &bad[..]
        )
        .is_none()
    );
    let mut a_bad = text_buf("a");
    a_bad.push(0xff);
    push_str_bytes(&mut a_bad, "foo");
    assert!(find_bytes(&mfoo, &a_bad[..]).is_none());
    let mut a_sp_bad = text_buf("a");
    a_sp_bad.push(0xff);
    push_str_bytes(&mut a_sp_bad, " foo");
    assert!(matches!(
        find_bytes(&mfoo, &a_sp_bad[..]),
        Some(Span { lo: 3, hi: 6 })
    ));
}

pub(crate) fn parse_fails(text: &str) -> bool {
    match (|| {
        let _ = parse_unicode(text)?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Refused { .. }) => true,
    }
}

#[test]
fn lane1_capture_groups_numbered_named_p_n_n_non_capturing_limits_and_duplicates() {
    let p0 = parse_unicode("(?:foo)bar").unwrap();
    assert!(p0.captures == 0 && p0.capture_names.len() == 0 && !p0.has_choice);
    let p1 = parse_unicode("(?<a>(?<b>x)(c))(?P<tail>y)").unwrap();
    assert!(p1.captures == 4 && p1.capture_names.len() == 4);
    assert!(p1.capture_names[0] == "a" && p1.capture_names[1] == "b");
    assert!(p1.capture_names[2] == "" && p1.capture_names[3] == "tail");
    // Verify Part.Capture nodes carry open-paren 1-based indices and names.
    let mut seen: usize = 0;
    for i in 0..p1.parts.len() {
        if let Part::Capture { idx, name, .. } = &p1.parts[i] {
            seen += 1;
            if *idx == 1 {
                assert_eq!(name, "a");
            } else if *idx == 2 {
                assert_eq!(name, "b");
            } else if *idx == 3 {
                assert_eq!(name, "");
            } else if *idx == 4 {
                assert_eq!(name, "tail");
            } else {
                unreachable!();
            }
        }
    }
    assert_eq!(seen, 4);
    // Transparent DFA lowering preserves matching, prefilters, lead literals, and smart-case.
    let m = Matcher::from_parsed(&p1, CompileOptions::default()).unwrap();
    assert!(m.matches("xcy") && !m.matches("xy"));
    assert!(matches!(find(&m, "zzxcyqq"), Some(Span { lo: 2, hi: 5 })));
    assert!(lits_eq(
        &analyze("(?P<FOO>bar|baz)_1").unwrap().lead_literals,
        &vec!["bar_1".to_string(), "baz_1".to_string()]
    ));
    assert!(!analyze("(?P<FOO>bar)").unwrap().has_upper_literal);
    assert!(analyze("(?P<foo>Bar)").unwrap().has_upper_literal);
    assert!(whole_uni("(?<_id_1>ab)(?:cd)(?P<X9>ef)", "abcdef"));
    assert!(parse_unicode("()").unwrap().captures == 1 && whole_uni("()", ""));
    // Duplicate & malformed names, lookbehind, and backreferences are refused cleanly.
    assert!(parse_fails("(?<x>a)(?<x>b)"));
    assert!(parse_fails("(?P<x>a)(?<x>b)"));
    assert!(parse_fails("(?<a>(?<a>x))"));
    assert!(parse_fails("(?<>a)"));
    assert!(parse_fails("(?P<>a)"));
    assert!(parse_fails("(?<1a>a)"));
    assert!(parse_fails("(?<a-b>a)"));
    assert!(parse_fails("(?<foo"));
    assert!(parse_fails("(?P=foo)"));
    assert!(parse_fails("(?<=a)b"));
    assert!(parse_fails("(?<!a)b"));
    assert!(parse_fails("(?=a)b"));
    // Exact 64-capture cap (non-capturing groups do not consume capture slots).
    let mut g64 = String::new();
    for _i in 0..64 {
        g64.push_str("(a)");
    }
    let mut g64_nc = g64.clone();
    g64_nc.push_str("(?:b)");
    assert_eq!(parse_unicode(&g64).unwrap().captures, 64);
    assert_eq!(parse_unicode(&g64_nc).unwrap().captures, 64);
    g64.push_str("(a)");
    assert!(parse_fails(&g64));
}

#[test]
fn lane1_lazy_quantifiers_and_u_swap_greed_ast_flags_and_refusal_in_flat_dfa() {
    let pats: [String; 6] = [
        "a*?".to_string(),
        "a+?".to_string(),
        "a??".to_string(),
        "a{1,3}?".to_string(),
        "a{2,}?".to_string(),
        "a{3}?".to_string(),
    ];
    for i in 0..6 {
        let p = parse_unicode(&pats[i]).unwrap();
        assert!(p.has_lazy);
        assert!(matches!(p.parts[p.root], Part::Repeat { lazy: true, .. }));
        let ml = Matcher::compile(&pats[i], CompileOptions::default()).unwrap();
        assert!(!ml.has_flat_dfa());
    }
    // (?U) flips default greediness; '?' flips it back; possessive stays non-lazy.
    let pu = parse_unicode("(?U)a*").unwrap();
    assert!(pu.has_lazy && matches!(pu.parts[pu.root], Part::Repeat { lazy: true, .. }));
    let pu_flip = parse_unicode("(?U)a*?").unwrap();
    assert!(
        !pu_flip.has_lazy
            && matches!(
                pu_flip.parts[pu_flip.root],
                Part::Repeat { lazy: false, .. }
            )
    );
    assert!(whole_uni("(?U)a*?", "aaa"));
    let pu_pos = parse_unicode("(?U)a++").unwrap();
    assert!(
        !pu_pos.has_lazy
            && matches!(
                pu_pos.parts[pu_pos.root],
                Part::Repeat {
                    possessive: true,
                    lazy: false,
                    ..
                }
            )
    );
    assert!(whole_uni("(?U)(?-U)a+", "aaa"));
    let pu_scope = parse_unicode("(?U:a*)b*").unwrap();
    assert!(pu_scope.has_lazy);
    match &pu_scope.parts[pu_scope.root] {
        Part::Series { kids } => {
            assert_eq!(kids.len(), 2);
            assert!(matches!(
                pu_scope.parts[kids[0]],
                Part::Repeat { lazy: true, .. }
            ));
            assert!(matches!(
                pu_scope.parts[kids[1]],
                Part::Repeat { lazy: false, .. }
            ));
        }
        _ => {
            unreachable!();
        }
    }
    assert!(!parse_unicode("(?U)abc").unwrap().has_lazy);
    assert!(parse_fails("a*??") && parse_fails("a*+?") && parse_fails("a*?+"));
    // Ordered Mealy splitter honors lazy fork priority on total patterns.
    let c_min = pattern_unicode("a+?|[\\s\\S]").unwrap();
    assert_eq!(pieces(&c_min, "aaa"), "a|a|a");
    let c_bnd = pattern_unicode("a{1,3}?|[\\s\\S]").unwrap();
    assert_eq!(pieces(&c_bnd, "aaa"), "a|a|a");
    let c_ug = pattern_unicode("(?U)a+|[\\s\\S]").unwrap();
    assert_eq!(pieces(&c_ug, "aaa"), "a|a|a");
}

#[test]
fn lane1_inline_m_x_free_spacing_combined_flags_and_comments() {
    let pm = parse_unicode("(?m)^foo$").unwrap();
    assert!(pm.has_multiline && !pm.anchored && !pm.mixed_anchor);
    match &pm.parts[pm.root] {
        Part::Series { kids } => {
            assert_eq!(kids.len(), 5);
            assert!(matches!(pm.parts[kids[0]], Part::LineStart { .. }));
            assert!(matches!(pm.parts[kids[4]], Part::LineEnd { .. }));
        }
        _ => {
            unreachable!();
        }
    }
    let mm = Matcher::compile("(?m)^foo$", CompileOptions::default()).unwrap();
    assert!(!mm.has_flat_dfa());
    assert!(matches!(
        find(&mm, "bar\nfoo\nbaz"),
        Some(Span { lo: 4, hi: 7 })
    ));
    assert_eq!(split("(?m)^a|.", "a"), "REFUSED");
    // Mid-pattern (?m)^, non-multiline ^, and \A all compile cleanly (non-front routed to PikeVM).
    assert!(parse_unicode("(?m)a\n^b").unwrap().has_multiline);
    assert!(
        !is_match(
            &Matcher::compile("a^b", CompileOptions::default()).unwrap(),
            "ab"
        ) && !is_match(
            &Matcher::compile("a\\Ab", CompileOptions::default()).unwrap(),
            "ab"
        )
    );
    // \A and \z stay text anchors even inside (?m); (?-m:...) restores text anchors.
    let p_az = parse_unicode("(?m)\\Afoo\\z").unwrap();
    assert!(!p_az.has_multiline && p_az.anchored);
    assert!(
        Matcher::from_parsed(&p_az, CompileOptions::default())
            .unwrap()
            .matches("foo")
    );
    let p_unm = parse_unicode("(?m)(?-m:^foo$)").unwrap();
    assert!(!p_unm.has_multiline && p_unm.anchored);
    assert!(
        Matcher::from_parsed(&p_unm, CompileOptions::default())
            .unwrap()
            .matches("foo")
    );
    // (?x) free-spacing skips ASCII whitespace & #...\n / #...EOF outside [...].
    let mx = Matcher::compile("(?x)\n  foo   # first word\n  \\    # literal space\n  \\#    # literal hash\n  bar { 2 , 3 } # EOF comment", CompileOptions::default()).unwrap();
    assert!(mx.matches("foo #barrr") && !mx.matches("foo#barrr") && !mx.matches("foo #bar"));
    assert!(whole_uni("(?x) a + b ?", "aaab"));
    assert!(parse_unicode("(?x) a * ?").unwrap().has_lazy);
    // Whitespace and # stay literal inside [...].
    let mxc = Matcher::compile("(?x)[a b#c]+", CompileOptions::default()).unwrap();
    assert!(mxc.matches("a b#c") && !mxc.matches("d"));
    // Scoped (?x:...) and (?-x) restore literal whitespace.
    assert!(whole_uni("(?x: a b ) c", "ab c") && !whole_uni("(?x: a b ) c", "abc"));
    assert!(whole_uni("(?x)foo(?-x) bar", "foo bar") && !whole_uni("(?x)foo(?-x) bar", "foobar"));
    // Combined flag strings.
    let p_all = parse_unicode("(?imsxU) ^ a . * $ # all flags").unwrap();
    assert!(p_all.has_multiline && p_all.has_lazy && p_all.info().can_match_newline);
    assert!(whole_uni("(?isx) a . b ", "A\nB"));
    assert!(whole_uni("(?i)(?-i)a", "a") && !whole_uni("(?i)(?-i)a", "A"));
    assert!(parse_fails("(?q)a") && parse_fails("(?i-q)a"));
}

pub(crate) fn posix_want(name: &str, b: usize) -> bool {
    let is_d = b >= 48 && b <= 57;
    let is_u = b >= 65 && b <= 90;
    let is_l = b >= 97 && b <= 122;
    let is_a = is_u || is_l;
    let is_g = b >= 33 && b <= 126;
    if name == "alnum" {
        is_a || is_d
    } else if name == "alpha" {
        is_a
    } else if name == "ascii" {
        b < 128
    } else if name == "blank" {
        b == 9 || b == 32
    } else if name == "cntrl" {
        b < 32 || b == 127
    } else if name == "digit" {
        is_d
    } else if name == "graph" {
        is_g
    } else if name == "lower" {
        is_l
    } else if name == "print" {
        b >= 32 && b <= 126
    } else if name == "punct" {
        is_g && !is_a && !is_d
    } else if name == "space" {
        (b >= 9 && b <= 13) || b == 32
    } else if name == "upper" {
        is_u
    } else if name == "word" {
        is_a || is_d || b == 95
    } else if name == "xdigit" {
        is_d || (b >= 65 && b <= 70) || (b >= 97 && b <= 102)
    } else {
        false
    }
}

#[test]
fn lane1_all_14_ascii_posix_bracket_classes_negation_smart_case_and_leading() {
    let names: [String; 14] = [
        "alnum".to_string(),
        "alpha".to_string(),
        "ascii".to_string(),
        "blank".to_string(),
        "cntrl".to_string(),
        "digit".to_string(),
        "graph".to_string(),
        "lower".to_string(),
        "print".to_string(),
        "punct".to_string(),
        "space".to_string(),
        "upper".to_string(),
        "word".to_string(),
        "xdigit".to_string(),
    ];
    for ni in 0..14 {
        let nm = &names[ni];
        let pos = Matcher::compile(&format!("[[:{nm}:]]"), CompileOptions::default()).unwrap();
        let neg_u = Matcher::compile(&format!("[[:^{nm}:]]"), CompileOptions::default()).unwrap();
        for b in 0..128 {
            let s = from_scalar(b as u32);
            let w = posix_want(nm, b);
            assert_eq!(pos.matches(&s), w);
            assert_eq!(neg_u.matches(&s), !w);
        }
        assert!(!pos.matches("é") && neg_u.matches("é"));
        if nm != "ascii" {
            let neg_a =
                Matcher::compile(&format!("(?-u)[[:^{nm}:]]"), CompileOptions::default()).unwrap();
            assert!(!neg_a.matches("é"));
            assert_eq!(neg_a.matches("a"), !posix_want(nm, 97));
            assert_eq!(neg_a.matches("5"), !posix_want(nm, 53));
        }
    }
    assert!(!whole_uni("(?-u)[[:^ascii:]]", "a") && !whole_uni("(?-u)[[:^ascii:]]", "é"));
    assert!(whole_uni("(?-u)[[:^ascii:]a]", "a") && !whole_uni("(?-u)[[:^ascii:]a]", "é"));
    assert!(whole_uni("(?i)[[:upper:]]", "a") && whole_uni("(?i)[[:lower:]]", "A"));
    assert!(analyze("[[:upper:]]").unwrap().has_upper_literal);
    assert!(analyze("[[:^upper:]]").unwrap().has_upper_literal);
    assert!(!analyze("(?i)[[:upper:]]").unwrap().has_upper_literal);
    assert!(!analyze("[[:lower:]]").unwrap().has_upper_literal);
    assert!(!analyze("[[:alpha:]]").unwrap().has_upper_literal);
    assert!(analyze("[[:space:]]").unwrap().can_match_newline);
    assert!(analyze("[[:space:]]").unwrap().literal_newline_at.is_none());
    assert!(!analyze("[[:^space:]]").unwrap().can_match_newline);
    assert!(analyze("[[:digit:]]").unwrap().allows_ascii_fast);
    // Unknown POSIX names and unclosed nested classes refuse; escaped \[ and leading ] work like Rust regex.
    assert!(parse_fails("[[:foo:]]") && parse_fails("[[::]]") && parse_fails("[[:^:]]"));
    assert!(parse_fails("[a-[:digit:]]"));
    assert!(parse_fails("[[:]") && parse_fails("[[:a]"));
    assert!(whole_uni("[[:a]]", ":") && whole_uni("[[:a]]", "a") && !whole_uni("[[:a]]", "["));
    assert!(whole_uni("[\\[:]", "[") && whole_uni("[\\[:]", ":"));
    assert!(whole_uni("[]a]", "]") && whole_uni("[]a]", "a") && !whole_uni("[]a]", "b"));
    assert!(!whole_uni("[^]a]", "]") && !whole_uni("[^]a]", "a") && whole_uni("[^]a]", "b"));
    assert!(whole_uni("[]]", "]") && !whole_uni("[]]", "a"));
    assert!(!whole_uni("[^]]", "]") && whole_uni("[^]]", "a"));
    assert!(whole_uni("[]-a]", "]") && whole_uni("[]-a]", "^") && whole_uni("[]-a]", "a"));
    assert!(whole_uni("[]-]", "]") && whole_uni("[]-]", "-") && !whole_uni("[]-]", "a"));
    assert!(
        whole_uni("[[:digit:][:lower:]_]+", "a0_z9") && !whole_uni("[[:digit:][:lower:]_]+", "A")
    );
    assert!(parse_fails("[]") && parse_fails("[^]"));
    assert!(analyze("[]\\p{Lu}]").unwrap().has_upper_literal);
    assert!(analyze("[^]\\p{Lu}]").unwrap().has_upper_literal);
}

#[test]
fn lane1_unicode_hex_escapes_a_a_z_and_surrogate_range_checks() {
    assert!(whole_uni("\\a", &from_scalar(7)));
    assert!(whole_uni("\\u0041", "A") && whole_uni("\\u00e9", "é") && whole_uni("\\u6771", "東"));
    assert!(
        whole_uni("\\u{41}", "A") && whole_uni("\\u{000041}", "A") && whole_uni("\\u{1F600}", "😀")
    );
    assert!(whole_uni("\\U00000041", "A") && whole_uni("\\U0001F600", "😀"));
    assert_eq!(
        parse_unicode("\\uD7FF\\uE000\\U0010FFFF").unwrap().text_len,
        22
    );
    assert!(whole_uni("[\\u0041-\\u005A]", "M") && !whole_uni("[\\u0041-\\u005A]", "m"));
    assert!(whole_uni("(?i)\\u0061", "A") && whole_uni("(?i)\\u{73}", "ſ"));
    assert!(
        analyze("\\u0041").unwrap().has_upper_literal
            && !analyze("\\u0061").unwrap().has_upper_literal
    );
    assert!(
        analyze("\\u007f").unwrap().allows_ascii_fast
            && !analyze("\\u0080").unwrap().allows_ascii_fast
    );
    assert!(!analyze("\\U0001F600").unwrap().allows_ascii_fast);
    // Surrogates, > U+10FFFF, and truncated/non-hex forms are refused.
    assert!(parse_fails("\\uD800") && parse_fails("\\uDFFF"));
    assert!(parse_fails("\\u{D800}") && parse_fails("\\u{DFFF}"));
    assert!(parse_fails("\\U0000D800") && parse_fails("\\U0000DFFF"));
    assert!(parse_fails("\\u{110000}") && parse_fails("\\u{10000000000000000}"));
    assert!(parse_fails("\\U00110000") && parse_fails("\\UFFFFFFFF"));
    assert!(
        parse_fails("\\u12")
            && parse_fails("\\u123g")
            && parse_fails("\\u{}")
            && parse_fails("\\u{41")
    );
    assert!(parse_fails("\\U1234567") && parse_fails("\\U1234567g"));
    // \A / \z anchor whole input and are refused inside [...].
    let maz = Matcher::compile("\\Afoo\\z", CompileOptions::default()).unwrap();
    assert!(matches!(find(&maz, "foo"), Some(Span { lo: 0, hi: 3 })));
    assert!(find(&maz, "xfoo").is_none() && find(&maz, "foox").is_none());
    assert!(parse_fails("[\\A]") && parse_fails("[\\z]"));
}

#[test]
fn lane1_m_n_up_to_4096_with_pat_node_cost_16384_and_mixed_anchors() {
    let mut s200 = String::new();
    for _i in 0..200 {
        s200.push_str("a");
    }
    let m200 = Matcher::compile("a{200}", CompileOptions::default()).unwrap();
    assert!(m200.matches(&s200) && !m200.matches("aaa"));
    let m_hex = Matcher::compile("[0-9a-f]{36,255}", CompileOptions::default()).unwrap();
    assert!(m_hex.matches("0123456789abcdef0123456789abcdef0123") && !m_hex.matches("0123"));
    assert_eq!(parse_unicode("a{1024}").unwrap().text_len, 7);
    assert_eq!(parse_unicode("a{0,1024}").unwrap().text_len, 9);
    assert_eq!(parse_unicode("a{500,1524}").unwrap().text_len, 11);
    assert_eq!(parse_unicode("a{1024,}").unwrap().text_len, 8);
    assert_eq!(parse_unicode("a{4096}").unwrap().text_len, 7);
    assert_eq!(parse_unicode("a{1,4096}").unwrap().text_len, 9);
    assert!(parse_fails("a{4097}") && parse_fails("a{0,4097}") && parse_fails("a{4097,}"));
    assert!(parse_fails("a{1,4098}"));
    // Exponential nested repeats fail in O(AST) via pat_node_cost > 16384.
    assert!(parse_fails("(a{130}){130}") && parse_fails("(a{200}){200}"));
    assert!(parse_fails("((a{100}){100}){2}") && parse_fails("(((?:){100}){100}){100}"));
    assert!(parse_fails("((a{64}){64}){64}"));
    // Mixed anchors parse with exact metadata.
    let pm1 = parse_unicode("^foo|bar").unwrap();
    let pm2 = parse_unicode("foo|^bar").unwrap();
    let pm3 = parse_unicode("(^foo|bar)baz").unwrap();
    assert!(pm1.mixed_anchor && !pm1.anchored && pm1.has_choice);
    assert!(pm2.mixed_anchor && !pm2.anchored && pm2.has_choice);
    assert!(pm3.mixed_anchor && !pm3.anchored && pm3.has_choice);
    assert!(parse_unicode("\\Afoo|bar").unwrap().mixed_anchor);
    assert!(parse_unicode("\\Afoo|\\Abar").unwrap().anchored);
    assert!(!parse_unicode("\\Afoo|\\Abar").unwrap().mixed_anchor);
}

#[test]
fn lane1_patterninfo_literal_newline_at_matches_raw_escaped_newlines_outside() {
    assert!(matches!(
        analyze("a\nb").unwrap().literal_newline_at,
        Some(1)
    ));
    assert!(matches!(
        analyze("a\\nb").unwrap().literal_newline_at,
        Some(1)
    ));
    assert!(matches!(
        analyze("a\\x0ab").unwrap().literal_newline_at,
        Some(1)
    ));
    assert!(matches!(
        analyze("a\\x{0a}b").unwrap().literal_newline_at,
        Some(1)
    ));
    assert!(matches!(
        analyze("a\\u000ab").unwrap().literal_newline_at,
        Some(1)
    ));
    assert!(matches!(
        analyze("a\\u{a}b").unwrap().literal_newline_at,
        Some(1)
    ));
    assert!(matches!(
        analyze("a\\U0000000ab").unwrap().literal_newline_at,
        Some(1)
    ));
    assert!(matches!(
        analyze("[\\n]").unwrap().literal_newline_at,
        Some(1)
    ));
    assert!(matches!(
        analyze("[a\nb]").unwrap().literal_newline_at,
        Some(2)
    ));
    assert!(analyze("[^\\n]+").unwrap().literal_newline_at.is_none());
    assert!(analyze("[^a\nb]").unwrap().literal_newline_at.is_none());
    assert!(analyze("[^]\\n]").unwrap().literal_newline_at.is_none());
    assert!(matches!(
        analyze("a\nb\nc").unwrap().literal_newline_at,
        Some(1)
    ));
    assert!(matches!(
        analyze("[^\\n]\\n").unwrap().literal_newline_at,
        Some(5)
    ));
    assert!(analyze("a\\\\nb").unwrap().literal_newline_at.is_none());
    assert!(analyze("\\s+").unwrap().literal_newline_at.is_none());
    assert!(analyze("(?s).").unwrap().literal_newline_at.is_none());
    assert!(
        analyze("(?x)a\nb # comment\nc")
            .unwrap()
            .literal_newline_at
            .is_none()
    );
    assert!(matches!(
        analyze("(?x)a\\nb").unwrap().literal_newline_at,
        Some(5)
    ));
    assert!(matches!(
        analyze("(?x)[a\nb]").unwrap().literal_newline_at,
        Some(6)
    ));
}

// `analyze_options(.., true)` used to parse `"(?i)$pattern"`, so every offset it reported counted
// four bytes the caller never wrote and a maximum-length pattern overflowed the byte budget by
// those same four. The fold is the parser's starting flag now, so the offsets and a refusal's
// span index `pattern` itself.
#[test]
fn analyze_options_folds_in_place_so_offsets_and_refusals_index_the_caller_s_pattern() {
    assert!(matches!(
        analyze_options("a\n", true).unwrap().literal_newline_at,
        Some(1)
    ));
    assert!(matches!(
        analyze_options("a\\n", true).unwrap().literal_newline_at,
        Some(1)
    ));
    assert!(matches!(
        analyze_options("a\\r", true).unwrap().literal_cr_at,
        Some(1)
    ));
    assert!(matches!(
        analyze_options("a\\x00", true).unwrap().literal_nul_at,
        Some(1)
    ));
    // The fold still runs from the first atom, only when asked for, and inline (?-i) overrides it.
    assert!(analyze("A").unwrap().has_upper_literal);
    assert!(analyze_options("A", false).unwrap().has_upper_literal);
    assert!(!analyze_options("A", true).unwrap().has_upper_literal);
    assert!(analyze_options("(?-i:A)b", true).unwrap().has_upper_literal);
    assert!(analyze_options("(?-i)A", true).unwrap().has_upper_literal);
    assert!(!analyze_options("(?-i:a)B", true).unwrap().has_upper_literal);
    let bracket = "[".to_string();
    let bad = match (|| {
        let _ = analyze_options(&bracket, true)?;
        Ok(Refused {
            from: 9,
            to: 9,
            why: String::new(),
        })
    })() {
        Ok(v) => v,
        Err(e) => e,
    };
    assert!(bad.from == 0 && bad.to == 1);
    assert_eq!(&bracket[bad.from..bad.to], "[");
}

#[test]
fn lanea_patterninfo_literal_cr_at_matches_raw_escaped_range_cr_outside_and_x() {
    assert!(matches!(analyze("a\\rb").unwrap().literal_cr_at, Some(1)));
    assert!(matches!(analyze("a\\x0db").unwrap().literal_cr_at, Some(1)));
    assert!(matches!(
        analyze("a\\x{d}b").unwrap().literal_cr_at,
        Some(1)
    ));
    assert!(matches!(
        analyze("a\\u000db").unwrap().literal_cr_at,
        Some(1)
    ));
    assert!(matches!(
        analyze("a\\U0000000db").unwrap().literal_cr_at,
        Some(1)
    ));
    assert!(matches!(analyze("[\\r]").unwrap().literal_cr_at, Some(1)));
    assert!(matches!(
        analyze("[\\x0b-\\x0f]").unwrap().literal_cr_at,
        Some(5)
    ));
    assert!(matches!(
        analyze("[\\r\\n]").unwrap().literal_cr_at,
        Some(1)
    ));
    assert!(analyze("\\n").unwrap().literal_cr_at.is_none());
    assert!(analyze("[^\\r]+").unwrap().literal_cr_at.is_none());
    assert!(analyze("[^a\\rb]").unwrap().literal_cr_at.is_none());
    assert!(analyze("\\s").unwrap().literal_cr_at.is_none());
    assert!(analyze("(?x)a\rb").unwrap().literal_cr_at.is_none());
    assert!(analyze("a\\\\rb").unwrap().literal_cr_at.is_none());
    assert!(matches!(
        analyze("[a-z]+Z\\r").unwrap().literal_cr_at,
        Some(7)
    ));
}

#[test]
fn lanea_patterninfo_literal_alts_is_a_choice_of_plain_literal_runs_only() {
    assert!(lits_eq(
        &analyze("foo|bar").unwrap().literal_alts,
        &vec!["foo".to_string(), "bar".to_string()]
    ));
    assert!(lits_eq(
        &analyze("abc").unwrap().literal_alts,
        &vec!["abc".to_string()]
    ));
    assert!(lits_eq(
        &analyze("(?:ab)").unwrap().literal_alts,
        &vec!["ab".to_string()]
    ));
    assert!(lits_eq(
        &analyze("(foo|bar)").unwrap().literal_alts,
        &vec!["foo".to_string(), "bar".to_string()]
    ));
    assert!(lits_eq(
        &analyze("a|b|c").unwrap().literal_alts,
        &vec!["a".to_string(), "b".to_string(), "c".to_string()]
    ));
    assert!(lits_eq(
        &analyze("\\x66oo|bar").unwrap().literal_alts,
        &vec!["foo".to_string(), "bar".to_string()]
    ));
    assert!(lits_eq(
        &analyze("café|naïve").unwrap().literal_alts,
        &vec!["café".to_string(), "naïve".to_string()]
    ));
    assert!(lits_eq(
        &analyze("[a]bc|de").unwrap().literal_alts,
        &vec!["abc".to_string(), "de".to_string()]
    ));
    assert_eq!(analyze("a|").unwrap().literal_alts.len(), 0);
    assert_eq!(analyze("").unwrap().literal_alts.len(), 0);
    assert_eq!(analyze("(?i)a|b").unwrap().literal_alts.len(), 0);
    assert_eq!(analyze("a+b").unwrap().literal_alts.len(), 0);
    assert_eq!(analyze("a.b").unwrap().literal_alts.len(), 0);
    assert_eq!(analyze("\\p{Greek}|a").unwrap().literal_alts.len(), 0);
    assert_eq!(analyze("^foo|bar").unwrap().literal_alts.len(), 0);
}

#[test]
fn lanea_patterninfo_required_non_ascii_atom_is_one_mandatory_atom_holding_no_ascii_scalar() {
    assert!(analyze("\\p{Greek}").unwrap().required_non_ascii_atom);
    assert!(analyze("\\p{Greek}+").unwrap().required_non_ascii_atom);
    assert!(analyze("\\p{Han}{2,3}").unwrap().required_non_ascii_atom);
    assert!(!analyze("\\p{Greek}*").unwrap().required_non_ascii_atom);
    assert!(!analyze("\\p{Greek}?").unwrap().required_non_ascii_atom);
    assert!(!analyze("\\p{Latin}+").unwrap().required_non_ascii_atom);
    assert!(!analyze("\\p{^Greek}+").unwrap().required_non_ascii_atom);
    assert!(!analyze("a\\p{Greek}+").unwrap().required_non_ascii_atom);
    assert!(!analyze("[\\p{Greek}a]+").unwrap().required_non_ascii_atom);
    assert!(!analyze("\\s").unwrap().required_non_ascii_atom);
    assert!(!analyze("").unwrap().required_non_ascii_atom);
    // `\n` is ASCII: an atom holding it must never earn the ASCII skip, at any repeat count.
    assert!(!analyze("\\n").unwrap().required_non_ascii_atom);
    assert!(!analyze("\\n{2}").unwrap().required_non_ascii_atom);
    assert!(!analyze("[\\n\\p{Greek}]+").unwrap().required_non_ascii_atom);
    // Folding rewrites the class at parse time, so the fact must not survive `(?i)`.
    assert!(analyze("\\p{Han}{2}").unwrap().required_non_ascii_atom);
    assert!(
        !analyze_options("ſ{2}", true)
            .unwrap()
            .required_non_ascii_atom
    );
    assert!(
        !analyze_options("K{2}", true)
            .unwrap()
            .required_non_ascii_atom
    );
    assert!(
        analyze_options("\\p{Greek}{2}", false)
            .unwrap()
            .required_non_ascii_atom
    );
    assert!(
        analyze_options("\\p{Greek}{2}", true)
            .unwrap()
            .required_non_ascii_atom
    );
}

#[test]
fn lanea_pcre_literal_breaks_read_quoting_comments_nested_classes_and_ranges() {
    assert!(pcre_literal_nl_at("[[a-z]--[x]]").is_none());
    // PCRE2 has no nested classes: `[^a[b]` closes at the first `]`, so `\n` at byte 6 is literal.
    assert!(matches!(pcre_literal_nl_at("[^a[b]\n]"), Some(6)));
    assert!(pcre_literal_nl_at("[^a[b\n]").is_none());
    assert!(pcre_literal_nl_at("(?x) foo # comment\n bar").is_none());
    assert!(matches!(pcre_literal_nl_at("a\\nb"), Some(1)));
    assert!(matches!(pcre_literal_nl_at("[\\x0a-\\x0e]"), Some(1)));
    assert!(pcre_literal_nl_at("\\Q\\n\\E").is_none());
    assert!(pcre_literal_nl_at("(?#\\n)a").is_none());
    assert!(pcre_literal_nl_at("\\p{Cc}").is_none());
    assert!(matches!(pcre_literal_cr_at("a\\rb"), Some(1)));
    assert!(matches!(pcre_literal_cr_at("[\\x0b-\\x0f]"), Some(5)));
    assert!(pcre_literal_cr_at("[^\\r]+").is_none());
    assert!(pcre_literal_cr_at("(?x)a\rb").is_none());
    assert!(pcre_literal_cr_at("\\Q\\r\\E").is_none());
    assert!(pcre_literal_cr_at("(?#\\r)a").is_none());
    assert!(pcre_literal_cr_at("\\s\\W").is_none());
    // `\Q...\E` quotes metacharacters *inside* a class too, and a nested class inherits the
    // negation of the class around it.
    assert!(matches!(pcre_literal_cr_at("[\\Q[^\\E\\r]"), Some(7)));
    assert!(pcre_literal_cr_at("[\\Q\\r\\E]").is_none());
    assert!(pcre_literal_cr_at("[^\\Q]\\E\\n]").is_none());
    assert!(pcre_literal_cr_at("[^a[b\\r]c]").is_none());
    assert!(matches!(pcre_literal_cr_at("[a[b\\r]c]"), Some(4)));
    assert!(matches!(pcre_literal_nl_at("[\\Q[^\\E\\n]"), Some(7)));
}

#[test]
fn perf_parity_skipkind_byte2_byte3_fold2_fold3_innerskip_bounded_line_bound_fwd64_match_slow_oracle()
 {
    let pats: [String; 14] = [
        "foo|bar|baz".to_string(),
        "error|warn|fatal".to_string(),
        "(?i)foo|bar|baz".to_string(),
        "(?i)error|warn|fatal".to_string(),
        "\\b(?:foo|bar|baz)\\b".to_string(),
        "alpha|beta|gamma|delta|omega".to_string(),
        "[0-9]{4}-[0-9]{2}-[0-9]{2}".to_string(),
        "[A-Z]{4}[0-9]{3}".to_string(),
        "[a-z0-9._]+@[a-z0-9.]+\\.[a-z]{2,4}".to_string(),
        "(?s)[a-z]+@[a-z]+".to_string(),
        "(?i)service".to_string(),
        "(?i)kelvin".to_string(),
        "(?i:foo)BAR".to_string(),
        "[a-z_][a-z0-9_]{12,}".to_string(),
    ];
    let mut pad = String::new();
    for _i in 0..20 {
        pad.push_str("zzzz 0123456789 _=- ");
    }
    let mut s_long = pad.clone();
    s_long.push_str("\nline two 2026-12-08 alice.smith@example.org ſervice Kelvin ");
    s_long.push_str(&pad.clone());
    s_long.push_str("FOOBAR foobar xfoo foo WARN error FATAL omega ABCD987 gateway_router_id_42\n");
    let mut s_nonl = pad.clone();
    s_nonl.push_str("bob_42@sub.io");
    let hays: [String; 6] = [
        String::new(),
        "x".to_string(),
        "fooBAR FOOBAR foobar foo bar baz ſervice Kelvin".to_string(),
        "2026-12-08 billing-worker 12-34-5678".to_string(),
        s_long,
        s_nonl,
    ];
    for pi in 0..14 {
        let m = Matcher::compile(&pats[pi], CompileOptions::default()).unwrap();
        for hi in 0..6 {
            let h = &hays[hi];
            let slow: Option<Span> = bytes_search_slow(&m, h.as_bytes(), 0);
            let fast: Option<Span> = find_bytes(&m, h.as_bytes());
            let same_opt = match (slow, fast) {
                (None, None) => true,
                (Some(a), Some(b)) => a.lo == b.lo && a.hi == b.hi,
                _ => false,
            };
            assert!(same_opt);
            assert_eq!(is_match(&m, h), slow.is_some());
            assert_eq!(is_match_bytes(&m, h.as_bytes()), slow.is_some());
            assert_eq!(
                m.matches(h),
                (match slow {
                    Some(sp) => sp.lo == 0 && sp.hi == h.len(),
                    None => false,
                })
            );
        }
    }
    // Verify invalid UTF-8 around inner/skip/fwd64 boundaries matches bytes_search_slow.
    let mut raw = Vec::new();
    for _i in 0..80 {
        raw.push(120);
    }
    raw.push(0xff);
    raw.extend_from_slice("2026-12-08".as_bytes());
    raw.push(0x80);
    raw.extend_from_slice("alpha_beta_gamma_123 foo ".as_bytes());
    raw.push(0xc0);
    raw.extend_from_slice("a@b.co".as_bytes());
    let d = &raw[..];
    for pi in 0..14 {
        let m = Matcher::compile(&pats[pi], CompileOptions::default()).unwrap();
        let slow: Option<Span> = bytes_search_slow(&m, d, 0);
        let fast: Option<Span> = find_bytes(&m, d);
        let same_opt = match (slow, fast) {
            (None, None) => true,
            (Some(a), Some(b)) => a.lo == b.lo && a.hi == b.hi,
            _ => false,
        };
        assert!(same_opt);
        assert_eq!(is_match_bytes(&m, d), slow.is_some());
    }
}

#[test]
fn regression_inner_start_floor_aligns_utf_8_find_at_guards_from_len_and_refused_spans_keep_utf_8_boundaries()
 {
    // 1. Bounded InnerSkip must not land on a UTF-8 continuation byte and corrupt \b/\B/word: true.
    let m_wb = Matcher::compile("\\ba?q", CompileOptions::default()).unwrap();
    let m_nwb = Matcher::compile("\\Ba?q", CompileOptions::default()).unwrap();
    let m_cw = Matcher::compile(
        "a?q",
        CompileOptions {
            word: true,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    let m_pair_wb = Matcher::compile("\\b[a-z]{0,3}q0z", CompileOptions::default()).unwrap();
    let m_pair_nwb = Matcher::compile("\\B[a-z]{0,3}q0z", CompileOptions::default()).unwrap();
    let word_hays: [String; 5] = [
        "αq".to_string(),
        "éq".to_string(),
        "ſq".to_string(),
        "Kq".to_string(),
        "中q".to_string(),
    ];
    for i in 0..5 {
        let h = &word_hays[i];
        assert!(!is_match(&m_wb, h) && find(&m_wb, h).is_none());
        assert!(is_match(&m_nwb, h) && find(&m_nwb, h).is_some());
        assert!(!is_match(&m_cw, h) && find(&m_cw, h).is_none());
        let mut w1 = pike_work_for(&m_wb.prog);
        let mut w2 = pike_work_for(&m_nwb.prog);
        let mut w3 = pike_work_for(&m_cw.prog);
        assert!(
            pike_find_first_bytes(&m_wb.prog, &m_wb.alphabet, &mut w1, h.as_bytes(), 0).is_none()
        );
        assert!(
            pike_find_first_bytes(&m_nwb.prog, &m_nwb.alphabet, &mut w2, h.as_bytes(), 0).is_some()
        );
        assert!(
            pike_find_first_bytes(&m_cw.prog, &m_cw.alphabet, &mut w3, h.as_bytes(), 0).is_none()
        );
    }
    // 4-byte non-word emoji before 'q' is a real word boundary.
    assert!(is_match(&m_wb, "😀q") && matches!(find(&m_wb, "😀q"), Some(Span { lo: 4, hi: 5 })));
    assert!(!is_match(&m_nwb, "😀q") && find(&m_nwb, "😀q").is_none());
    assert!(!is_match(&m_pair_wb, "é中q0z") && is_match(&m_pair_nwb, "é中q0z"));
    // 2. find_at / search_slow / bytes_search_slow / bytes_search_fwd64 return None when from > len.
    let m_over = Matcher::compile("[a-z_][a-z0-9_]{12,}|", CompileOptions::default()).unwrap();
    assert!(!m_over.has_flat_dfa());
    assert!(find_at(&m_over, "abc", 4).is_none());
    assert!(find_at(&m_over, "abc", 100).is_none());
    assert!(search_slow(&m_over, "abc", 10).is_none());
    assert!(bytes_search_slow(&m_over, "abc".as_bytes(), 10).is_none());
    assert!(bytes_search_fwd64(&m_over, "abc".as_bytes(), 10).is_none());
    let m_over_wb = Matcher::compile("a[ab]{10}\\b|\\b", CompileOptions::default()).unwrap();
    assert!(find_at(&m_over_wb, "abc", 10).is_none());
    assert!(bytes_search_slow(&m_over_wb, "abc".as_bytes(), 10).is_none());
    // 3. Refused { from, to } always lies on valid UTF-8 scalar boundaries.
    let bad_pats: [String; 4] = [
        "(?-ſ".to_string(),
        "\\x{É".to_string(),
        "\\é".to_string(),
        "\\xaK".to_string(),
    ];
    for i in 0..4 {
        let p = &bad_pats[i];
        let mut got_ref = false;
        match (|| {
            let _ = parse_unicode(p)?;
            Ok(())
        })() {
            Ok(v) => v,
            Err(Refused { from, to, .. }) => {
                got_ref = true;
                assert!(from <= to && to <= p.len());
                assert!(from == p.len() || (p.as_bytes()[from] & 192) != 128);
                assert!(to == p.len() || (p.as_bytes()[to] & 192) != 128);
                let _slice = &p[from..to];
            }
        }
        assert!(got_ref);
    }
    let mut big = String::new();
    for _i in 0..4095 {
        big.push_str("a");
    }
    big.push_str("é");
    let mut got_4k = false;
    match (|| {
        let _ = parse_unicode(&big)?;
        Ok(())
    })() {
        Ok(v) => v,
        Err(Refused { from, to, .. }) => {
            got_4k = true;
            assert!(from == 4095 && to == 4097);
            assert_eq!(&big[from..to], "é");
        }
    }
    assert!(got_4k);
}

#[test]
fn pattern_length_refusals_name_the_active_byte_limit() {
    let text = repeat_str("a", 1_048_577);
    let bounded = match (|| {
        let _ = parse_unicode(&text)?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Refused { from, to, why }) => {
            from == 4096 && to == text.len() && why == "a pattern may be at most 4096 bytes"
        }
    };
    assert!(bounded);
    let runtime = match (|| {
        let _ = parse_runtime(&text)?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Refused { from, to, why }) => {
            from == 1_048_576 && to == text.len() && why == "a pattern may be at most 1048576 bytes"
        }
    };
    assert!(runtime);
}

#[test]
fn find_all_suppresses_empty_matches_adjacent_to_previous_non_empty_match() {
    assert_eq!(found_all("a*", "aba"), "0-1,2-3");
    assert_eq!(found_all("a*", "ba"), "0-0,1-2");
    assert_eq!(found_all("a*", "abba"), "0-1,2-2,3-4");
    assert_eq!(found_all("a*", "aa"), "0-2");
    assert_eq!(found_all("a*", "b"), "0-0,1-1");
    assert_eq!(found_all("a*", "bb"), "0-0,1-1,2-2");
    assert_eq!(found_all("a*", ""), "0-0");
    assert_eq!(found_all("b*", "aba"), "0-0,1-2,3-3");
    assert_eq!(found_all("a?b?", "aba"), "0-2,2-3");
    assert_eq!(found_all("$|a", "xa"), "1-2");
    assert_eq!(found_all("$|x", "xa"), "0-1,2-2");
    assert_eq!(found_all("a|$", "a"), "0-1");
    assert_eq!(found_all("a|\\b", "ab"), "0-1,2-2");
    assert_eq!(found_all("a*?", "ab"), "0-0,1-1,2-2");
    assert_eq!(found_all("", "abc"), "0-0,1-1,2-2,3-3");
    // Multi-byte UTF-8 scalar stepping after suppressed empty match.
    let ma = Matcher::compile("a*", CompileOptions::default()).unwrap();
    let aea = find_all(&ma, "aéa");
    assert!(aea.len() == 2 && aea[0].lo == 0 && aea[0].hi == 1 && aea[1].lo == 3 && aea[1].hi == 4);
    // Ill-formed UTF-8 byte between two 'a's steps 1 byte after suppressing [1,1].
    let mut bad = vec![97];
    bad.push(0xff);
    bad.push(97);
    let bs = find_all_bytes(&ma, &bad[..]);
    assert!(bs.len() == 2 && bs[0].lo == 0 && bs[0].hi == 1 && bs[1].lo == 2 && bs[1].hi == 3);
}

#[test]
fn pike_captures_all_bytes_pike_find_all_bytes_captures_span_and_template_needs_captures() {
    // 1. Leftmost-first vs flat-DFA leftmost-longest on (a*|b) and (a|ab).
    let m_ab_star = Matcher::compile("(a*|b)", CompileOptions::default()).unwrap();
    let caps_aba = pike_captures_all_bytes(&m_ab_star, "aba".as_bytes());
    let spans_aba = pike_find_all_bytes(&m_ab_star, "aba".as_bytes());
    assert!(caps_aba.len() == 2 && spans_aba.len() == 2);
    assert!(
        spans_aba[0].lo == 0
            && spans_aba[0].hi == 1
            && spans_aba[1].lo == 2
            && spans_aba[1].hi == 3
    );
    assert!(matches!(caps_aba[0].get(1), Some(Span { lo: 0, hi: 1 })));
    assert!(matches!(caps_aba[1].get(1), Some(Span { lo: 2, hi: 3 })));
    let m_alt = Matcher::compile("(a|ab)", CompileOptions::default()).unwrap();
    let caps_ab = pike_captures_all_bytes(&m_alt, "abab".as_bytes());
    let spans_ab = pike_find_all_bytes(&m_alt, "abab".as_bytes());
    assert!(caps_ab.len() == 2 && spans_ab.len() == 2);
    assert!(
        spans_ab[0].lo == 0 && spans_ab[0].hi == 1 && spans_ab[1].lo == 2 && spans_ab[1].hi == 3
    );
    assert!(matches!(caps_ab[0].get(1), Some(Span { lo: 0, hi: 1 })));
    assert!(matches!(caps_ab[1].get(1), Some(Span { lo: 2, hi: 3 })));
    // 2. Non-UTF-8 raw byte lines preserve numbered and named capture groups.
    let mut bad = Vec::new();
    bad.push(b'a');
    bad.push(0xff);
    bad.push(b'b');
    let m_named = Matcher::compile("(?P<ch>a|b)", CompileOptions::default()).unwrap();
    let bad_caps = pike_captures_all_bytes(&m_named, &bad[..]);
    assert_eq!(bad_caps.len(), 2);
    let mut exp0 = Vec::new();
    expand_template_into("[$1:${ch}]", &bad[..], &bad_caps[0], &mut exp0);
    let mut exp1 = Vec::new();
    expand_template_into("[$1:${ch}]", &bad[..], &bad_caps[1], &mut exp1);
    assert_eq!(to_str(&exp0).unwrap(), "[a:a]");
    assert_eq!(to_str(&exp1).unwrap(), "[b:b]");
    // 3. Captures.span expands $0, ${0}, $00, ${00}, leaves ${}, ${a-b}, ${$0} matching rg 15.2.0.
    let sp0 = Captures::span(3, 6);
    let hay = "xx foo yy".as_bytes();
    assert_eq!(
        to_str(&expand_template(
            "$0|${0}|$00|${00}|$0a|$1|${1}|$name|$$|${}|${a-b}|${$0}|${unclosed|$",
            hay,
            &sp0
        ))
        .unwrap(),
        "foo|foo|foo|foo|||||$|${}|${a-b}|${foo}|${unclosed|$"
    );
    // 4. template_needs_captures distinguishes group 0 / literal forms from >= 1 or named refs.
    assert!(!template_needs_captures(""));
    assert!(!template_needs_captures("plain"));
    assert!(!template_needs_captures(
        "$$ $0 ${0} $00 ${00} ${000} ${} ${a-b} ${unclosed $"
    ));
    assert!(template_needs_captures("$1"));
    assert!(template_needs_captures("$10"));
    assert!(template_needs_captures("${1}"));
    assert!(template_needs_captures("${01}"));
    assert!(template_needs_captures("$0a"));
    assert!(template_needs_captures("$name"));
    assert!(template_needs_captures("${name}"));
    // 5. \A and \z compile; \Z, \y, and \Y are refused.
    let m_az = Matcher::compile("\\Afoo\\z", CompileOptions::default()).unwrap();
    assert!(m_az.matches("foo") && !is_match(&m_az, "foo\nbar"));
    assert!(match (|| {
        let _ = parse_unicode("foo\\Z")?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Refused { .. }) => true,
    });
    assert!(match (|| {
        let _ = parse_unicode("\\yfoo")?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Refused { .. }) => true,
    });
    assert!(match (|| {
        let _ = parse_unicode("\\Yfoo")?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Refused { .. }) => true,
    });
}

#[test]
fn case_insensitive_negated_posix_and_unicode_property_classes_fold_before_negation() {
    assert!(!whole_uni("(?i)[[:^lower:]]", "a") && !whole_uni("(?i)[[:^lower:]]", "A"));
    assert!(!whole_uni("(?i)[[:^lower:]]", "ſ") && !whole_uni("(?i)[[:^lower:]]", "K"));
    assert!(whole_uni("(?i)[[:^lower:]]", "1"));
    assert!(!whole_uni("(?i-u)[[:^lower:]]", "a") && !whole_uni("(?i-u)[[:^lower:]]", "A"));
    assert!(whole_uni("(?i-u)[[:^lower:]]", "1") && !whole_uni("(?i-u)[[:^lower:]]", "é"));
    assert!(!whole_uni("(?i)[[:^upper:]]", "a") && !whole_uni("(?i)[[:^upper:]]", "A"));
    assert!(whole_uni("(?i)[[:^upper:]]", "1"));
    assert!(whole_uni("(?i)\\p{Lu}", "a") && whole_uni("(?i)[\\p{Lu}]", "a"));
    assert!(
        !whole_uni("(?i)\\P{Lu}", "a")
            && !whole_uni("(?i)\\P{Lu}", "A")
            && whole_uni("(?i)\\P{Lu}", "1")
    );
    assert!(
        !whole_uni("(?i)[\\P{Lu}]", "a")
            && !whole_uni("(?i)[\\P{Lu}]", "A")
            && whole_uni("(?i)[\\P{Lu}]", "1")
    );
    assert!(!whole_uni("(?i)[\\p{^Uppercase}]", "a") && !whole_uni("(?i)[\\p{^Lowercase}]", "A"));
    assert!(!whole_uni("(?i)\\p{sc!=Greek}", "μ") && !whole_uni("(?i)[\\p{sc!=Greek}]", "μ"));
    assert!(!whole_uni("(?i)[\\p{sc!=Greek}]", "µ") && whole_uni("(?i)[\\p{sc!=Greek}]", "a"));
    assert!(
        whole_uni("(?i)[[:^alpha:]a]", "a")
            && whole_uni("(?i)[[:^alpha:]a]", "A")
            && !whole_uni("(?i)[[:^alpha:]a]", "b")
    );
}

#[test]
fn hostile_empty_character_classes_compile_consistently_across_matcher_and_pike() {
    let empty_pats: &[String] = &[
        "[^\\s\\S]".to_string(),
        "[^\\d\\D]".to_string(),
        "[^\\w\\W]".to_string(),
        "\\P{Any}".to_string(),
        "[\\P{Any}]".to_string(),
    ];
    for i in 0..empty_pats.len() {
        let m = Matcher::compile(&empty_pats[i], CompileOptions::default()).unwrap();
        let p = pike_unicode(&empty_pats[i]).unwrap();
        let mut w = p.work();
        assert!(!m.matches("") && !m.matches("a") && !m.matches("é"));
        assert!(!is_match(&m, "abc 123 café\n"));
        assert!(find(&m, "abc").is_none());
        assert_eq!(find_all(&m, "abc").len(), 0);
        assert_eq!(pike_find_all_bytes(&m, "abc".as_bytes()).len(), 0);
        assert!(find_first_bytes(&p, &mut w, "abc".as_bytes(), 0).is_none());
    }
    // Empty class under (?-u)[[:^ascii:]] compiles cleanly like Rust regex (matches nothing; complement matches all).
    let m_na = Matcher::compile("(?-u)[[:^ascii:]]", CompileOptions::default()).unwrap();
    assert!(!m_na.matches("a") && !m_na.matches("é") && !is_match(&m_na, "abc"));
    let m_cna = Matcher::compile("(?-u)[^[:^ascii:]]", CompileOptions::default()).unwrap();
    assert!(m_cna.matches("a") && m_cna.matches("é"));
    // Empty class under * matches empty; negative lookahead of empty class always succeeds.
    let m_star = Matcher::compile("[^\\s\\S]*", CompileOptions::default()).unwrap();
    assert!(m_star.matches("") && !m_star.matches("a"));
    let m_neg = Matcher::compile("(?![^\\s\\S])a", CompileOptions::default()).unwrap();
    assert!(m_neg.matches("a") && !m_neg.matches("b"));
    let m_alt = Matcher::compile("[^\\s\\S]|foo", CompileOptions::default()).unwrap();
    assert!(m_alt.matches("foo") && !m_alt.matches("bar"));
    // Unclosed [] / [^] and inverted ranges remain refused.
    assert!(match (|| {
        let _ = parse_unicode("[]")?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Refused { .. }) => true,
    });
    assert!(match (|| {
        let _ = parse_unicode("[^]")?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Refused { .. }) => true,
    });
    assert!(match (|| {
        let _ = parse_unicode("[z-a]")?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Refused { .. }) => true,
    });
    assert!(match (|| {
        let _ = parse_unicode("[a-\\d]")?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Refused { .. }) => true,
    });
}

#[test]
fn hostile_nesting_budget_caps_redos_patterns_and_epsilon_loops_stay_bounded() {
    // Exact PAT_DEPTH = 32 boundary: 31 nested groups pass, 32 refuse with valid UTF-8 span.
    let mut open31 = String::new();
    let mut close31 = String::new();
    for _i in 0..31 {
        open31.push_str("(?:");
        close31.push_str(")");
    }
    let ok31 = format!("{open31}a{close31}");
    let bad32 = format!("(?:{ok31})");
    let m31 = Matcher::compile(&ok31, CompileOptions::default()).unwrap();
    assert!(m31.matches("a") && !m31.matches("b"));
    let ref32 = match (|| {
        let _ = parse_unicode(&bad32)?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Refused { from, to, .. }) => from <= to && to <= bad32.len(),
    };
    assert!(ref32);
    // Exponentially nested repeats refused by pat_node_cost before NFA lowering.
    let mut nested_rep = "a".to_string();
    for _i in 0..16 {
        nested_rep = format!("(?:{nested_rep}){{2}}");
    }
    assert!(match (|| {
        let _ = parse_unicode(&nested_rep)?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Refused { .. }) => true,
    });
    // 4096B pattern limit: 4096 accepted, 4097 refused with clamped UTF-8 boundary.
    let mut p4096 = String::with_capacity(4096);
    for _i in 0..4096 {
        p4096.push_str("a");
    }
    let _ = parse_unicode(&p4096).unwrap();
    let p4097 = format!("{p4096}é");
    let ref_len = match (|| {
        let _ = parse_unicode(&p4097)?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Refused { from, to, .. }) => from == 4096 && to == p4097.len(),
    };
    assert!(ref_len);
    // Epsilon loops terminate linearly in both DFA and PikeVM.
    for ep in &[
        "()*".to_string(),
        "((?:)*)*".to_string(),
        "(?m)(^|$)*".to_string(),
        "a{0,0}".to_string(),
    ] {
        let m = Matcher::compile(ep, CompileOptions::default()).unwrap();
        let p = pike_unicode(ep).unwrap();
        let mut w = p.work();
        assert!(find(&m, "ab").is_some());
        assert!(pike_find_all_bytes(&m, "ab".as_bytes()).len() > 0);
        assert!(find_first_bytes(&p, &mut w, "ab".as_bytes(), 0).is_some());
    }
    // Classic ReDoS patterns run linearly on a 4000-byte non-matching haystack.
    let mut evil_hay = String::with_capacity(4001);
    for _i in 0..4000 {
        evil_hay.push_str("a");
    }
    evil_hay.push_str("c");
    for pat in &[
        "(a+)+b".to_string(),
        "(a|aa)+b".to_string(),
        "([a-zA-Z]+)*b".to_string(),
        "(a*)*b".to_string(),
        "(?:a|a?)+b".to_string(),
    ] {
        let m = Matcher::compile(pat, CompileOptions::default()).unwrap();
        let p = pike_unicode(pat).unwrap();
        let mut w = p.work();
        assert!(!is_match(&m, &evil_hay));
        assert!(find(&m, &evil_hay).is_none());
        assert!(find_first_bytes(&p, &mut w, evil_hay.as_bytes(), 0).is_none());
    }
}

#[test]
fn hostile_fuzz_seeded_invalid_utf_8_byte_streams_match_identically_across_matcher_and_pike() {
    let pats: &[String] = &[
        "\\w+".to_string(),
        "\\S+".to_string(),
        ".+".to_string(),
        "[^a]+".to_string(),
        "(?i)foo".to_string(),
        "\\b\\w+\\b".to_string(),
        "(?-u)[a-z]+".to_string(),
        "café|[0-9]+".to_string(),
    ];
    let mut ms: Vec<Matcher> = Vec::new();
    let mut ps: Vec<Pike> = Vec::new();
    for pi in 0..pats.len() {
        ms.push(Matcher::compile(&pats[pi], CompileOptions::default()).unwrap());
        ps.push(pike_unicode(&pats[pi]).unwrap());
    }
    let mut rng = Rng::seeded(0x9e37_79b9_7f4a_7c15);
    for _case in 0..40 {
        let target = rng.below(64) + 1;
        let mut b = Vec::with_capacity(target + 8);
        while b.len() < target {
            let r = rng.below(16);
            if r == 0 {
                b.push(0x00);
            } else if r == 1 {
                b.push(0x80);
            } else if r == 2 {
                b.push(0xff);
            } else if r == 3 {
                b.push(0xfe);
            } else if r == 4 {
                b.push(0xc0);
                b.push(0xaf);
            } else if r == 5 {
                b.push(0xed);
                b.push(0xa0);
                b.push(0x80);
            } else if r == 6 {
                b.push(0xf4);
                b.push(0x90);
                b.push(0x80);
                b.push(0x80);
            } else if r == 7 {
                b.push(0xe2);
                b.push(0x82);
            } else if r == 8 {
                b.extend_from_slice("café".as_bytes());
            } else if r == 9 {
                b.extend_from_slice("FoO".as_bytes());
            } else if r == 10 {
                b.extend_from_slice("😀".as_bytes());
            } else if r == 11 {
                b.push(b'\n');
            } else if r == 12 {
                b.push(b' ');
            } else if r == 13 {
                b.push(b'a');
            } else if r == 14 {
                b.push(b'z');
            } else {
                b.push(b'7');
            }
        }
        {
            let d = &b[..];
            for pi in 0..pats.len() {
                let mut w = ps[pi].work();
                let ma = find_all_bytes(&ms[pi], d);
                let pa = pike_find_all_bytes(&ms[pi], d);
                assert_eq!(ma.len(), pa.len());
                let pf: Option<Span> = find_first_bytes(&ps[pi], &mut w, d, 0);
                if ma.len() == 0 {
                    assert!(pf.is_none());
                } else {
                    let s0 = ma[0];
                    assert!(
                        (if let Some(Span { lo, hi }) = pf
                            && lo == s0.lo
                            && hi == s0.hi
                        {
                            true
                        } else {
                            false
                        })
                    );
                }
                for k in 0..ma.len() {
                    let sm = ma[k];
                    let sp = pa[k];
                    assert!(sm.lo == sp.lo && sm.hi == sp.hi);
                    assert!(std::str::from_utf8(&d[sm.lo..sm.hi]).is_ok());
                }
                assert_eq!(is_match_bytes(&ms[pi], d), (ma.len() > 0));
            }
        }
    }
}

#[test]
fn p1_7_n_quantifier_with_empty_lower_bound_is_refused_like_rust_regex() {
    for bad in &[
        "a{,2}".to_string(),
        "a{,0}".to_string(),
        "a{,3}".to_string(),
        "a{,}".to_string(),
        "a{}".to_string(),
        "(?x)a{ , 2 }".to_string(),
        "a{,2".to_string(),
        "a{,".to_string(),
        "a{2,1}".to_string(),
    ] {
        assert!(parse_fails(bad));
        let ok = match (|| {
            let _ = parse_unicode(bad)?;
            Ok(false)
        })() {
            Ok(v) => v,
            Err(Refused { from, to, .. }) => from <= to && to <= bad.len(),
        };
        assert!(ok);
    }
    assert!(whole_uni("a{0,2}", "") && whole_uni("a{0,2}", "aa") && !whole_uni("a{0,2}", "aaa"));
    assert!(whole_uni("a{2,}", "aa") && whole_uni("a{2,}", "aaaa") && !whole_uni("a{2,}", "a"));
    assert!(whole_uni("a{2}", "aa") && !whole_uni("a{2}", "a"));
}

#[test]
fn nested_character_class_set_operations_and_nested_match_rust_regex_syntax() {
    // Intersection &&, difference --, symmetric difference ~~.
    let m_cons = Matcher::compile("[a-z&&[^aeiou]]+", CompileOptions::default()).unwrap();
    assert!(matches!(
        find(&m_cons, "alpha"),
        Some(Span { lo: 1, hi: 4 })
    ));
    assert!(find(&m_cons, "aeiou").is_none());
    assert!(whole_uni("[a-z&&[^aeiou]]+", "lph"));
    let m_diff = Matcher::compile("[a-z--[aeiou]]", CompileOptions::default()).unwrap();
    assert!(
        m_diff.matches("b") && m_diff.matches("z") && !m_diff.matches("a") && !m_diff.matches("e")
    );
    let m_sym = Matcher::compile("[a-z~~[m-z]]", CompileOptions::default()).unwrap();
    assert!(m_sym.matches("a") && m_sym.matches("l") && !m_sym.matches("m") && !m_sym.matches("z"));
    assert!(
        whole_uni("[a-d~~[c-f]]", "a")
            && whole_uni("[a-d~~[c-f]]", "f")
            && !whole_uni("[a-d~~[c-f]]", "c")
    );
    // Equal precedence, left-associative chaining: (a-f -- c-e) && d-z == {f}.
    let m_chain1 = Matcher::compile("[a-f--c-e&&d-z]", CompileOptions::default()).unwrap();
    assert!(
        m_chain1.matches("f")
            && !m_chain1.matches("a")
            && !m_chain1.matches("d")
            && !m_chain1.matches("e")
    );
    // (a-d ~~ c-f) && b-e == {a,b,e,f} && {b,c,d,e} == {b,e}.
    let m_chain2 = Matcher::compile("[a-d~~c-f&&b-e]", CompileOptions::default()).unwrap();
    assert!(
        m_chain2.matches("b")
            && m_chain2.matches("e")
            && !m_chain2.matches("a")
            && !m_chain2.matches("c")
    );
    // Nested [...], outer negation [^...], case folding (?i), POSIX & escapes.
    assert!(whole_uni("[[a-z]&&[^aeiou]]+", "rhythm") && !whole_uni("[[a-z]&&[^aeiou]]+", "area"));
    assert!(whole_uni("[a-z&&[a-z&&[^aeiou]]]", "b") && !whole_uni("[a-z&&[a-z&&[^aeiou]]]", "a"));
    assert!(
        whole_uni("[^a-z&&[^aeiou]]", "a")
            && whole_uni("[^a-z&&[^aeiou]]", "1")
            && !whole_uni("[^a-z&&[^aeiou]]", "b")
    );
    assert!(
        whole_uni("(?i)[a-z&&[^aeiou]]", "B")
            && !whole_uni("(?i)[a-z&&[^aeiou]]", "A")
            && !whole_uni("(?i)[a-z&&[^aeiou]]", "E")
    );
    assert!(whole_uni("(?i)[a-z--[aeiou]]", "F") && !whole_uni("(?i)[a-z--[aeiou]]", "A"));
    assert!(
        whole_uni("(?i)[a-z&&[^s]]", "A")
            && !whole_uni("(?i)[a-z&&[^s]]", "S")
            && !whole_uni("(?i)[a-z&&[^s]]", "ſ")
    );
    assert!(
        whole_uni("[[:alpha:]&&[^aeiou]]", "b")
            && !whole_uni("[[:alpha:]&&[^aeiou]]", "a")
            && !whole_uni("[[:alpha:]&&[^aeiou]]", "1")
    );
    assert!(whole_uni("[\\w&&\\d]", "5") && !whole_uni("[\\w&&\\d]", "a"));
    assert!(
        whole_uni("[\\w--\\d]", "a")
            && whole_uni("[\\w--\\d]", "_")
            && !whole_uni("[\\w--\\d]", "5")
    );
    assert!(whole_uni("[\\w~~\\d]", "a") && !whole_uni("[\\w~~\\d]", "5"));
    assert!(whole_uni("[--a]", "-") && whole_uni("[--a]", "a") && !whole_uni("[--a]", "0"));
    assert!(whole_uni("[---]", "-") && whole_uni("[a---]", "a") && !whole_uni("[a---]", "-"));
    assert!(whole_uni("[]--a]", "]") && !whole_uni("[]--a]", "a"));
    // Empty set results compile cleanly and match nothing; negated empty matches all.
    assert!(!is_match(
        &Matcher::compile("[a-z--[a-z]]", CompileOptions::default()).unwrap(),
        "abc"
    ));
    assert!(!is_match(
        &Matcher::compile("[a-z&&[^a-z]]", CompileOptions::default()).unwrap(),
        "abc"
    ));
    assert!(whole_uni("[^a-z--[a-z]]", "a") && whole_uni("[^a-z--[a-z]]", "é"));
    // Subtracted newline does not trigger literal_newline_at or can_match_newline.
    let info_ws = analyze("[\\s--[\\n]]").unwrap();
    assert!(!info_ws.can_match_newline && info_ws.literal_newline_at.is_none());
    assert!(whole_uni("[\\s--[\\n]]", " ") && !whole_uni("[\\s--[\\n]]", "\n"));
    // Unclosed nested classes, invalid class-endpoint ranges, and excess nesting refuse cleanly.
    assert!(
        parse_fails("[[]") && parse_fails("[[]]") && parse_fails("[[a]") && parse_fails("[a-[b]]")
    );
    let mut deep_open = String::new();
    let mut deep_close = String::new();
    for _i in 0..33 {
        deep_open.push_str("[");
        deep_close.push_str("]");
    }
    assert!(parse_fails(&format!("{deep_open}a{deep_close}")));
}

#[test]
fn non_leading_repeated_and_quantified_anchors_compile_and_match_identically_across_matcher_and_pike()
 {
    // Explicit behavioral checks matching ripgrep / Rust regex.
    let m_hat2 = Matcher::compile("^^alpha", CompileOptions::default()).unwrap();
    assert!(m_hat2.matches("alpha") && !m_hat2.matches("xalpha"));
    assert!(matches!(
        find(&m_hat2, "alpha"),
        Some(Span { lo: 0, hi: 5 })
    ));
    assert!(find(&m_hat2, "xalpha").is_none());
    let m_ahat = Matcher::compile("a^", CompileOptions::default()).unwrap();
    assert!(!m_ahat.matches("a") && !is_match(&m_ahat, "aaa"));
    let m_qfoo = Matcher::compile("^?foo", CompileOptions::default()).unwrap();
    assert!(matches!(find(&m_qfoo, "foo"), Some(Span { lo: 0, hi: 3 })));
    assert!(matches!(find(&m_qfoo, "xfoo"), Some(Span { lo: 1, hi: 4 })));
    let m_pfoo = Matcher::compile("^+foo", CompileOptions::default()).unwrap();
    assert!(matches!(find(&m_pfoo, "foo"), Some(Span { lo: 0, hi: 3 })));
    assert!(find(&m_pfoo, "xfoo").is_none());
    let m_aq = Matcher::compile("a?^foo", CompileOptions::default()).unwrap();
    assert!(matches!(find(&m_aq, "foo"), Some(Span { lo: 0, hi: 3 })));
    assert!(find(&m_aq, "afoo").is_none() && find(&m_aq, "xfoo").is_none());
    let pat_dd = "$$".to_string();
    assert_eq!(pat_dd.len(), 2);
    let m_dd = Matcher::compile(&pat_dd, CompileOptions::default()).unwrap();
    assert!(m_dd.matches("") && !m_dd.matches("a"));
    assert!(matches!(find(&m_dd, "abc"), Some(Span { lo: 3, hi: 3 })));
    let m_dq = Matcher::compile("$?", CompileOptions::default()).unwrap();
    assert!(matches!(find(&m_dq, "abc"), Some(Span { lo: 0, hi: 0 })));
    assert_eq!(find_all(&m_dq, "ab").len(), 3);
    // Differential parity between Matcher (DFA/Pike routing) and standalone Pike across anchor forms.
    let anchor_pats: &[String] = &[
        "^^alpha".to_string(),
        "a^".to_string(),
        "a^b".to_string(),
        "a\\Ab".to_string(),
        "^?foo".to_string(),
        "^+foo".to_string(),
        "^*foo".to_string(),
        "^{0}foo".to_string(),
        "^{1,3}foo".to_string(),
        "^{0,3}foo".to_string(),
        "a?^foo".to_string(),
        "(^a)+".to_string(),
        "(^a)*".to_string(),
        "(^|a)foo".to_string(),
        "^(?:^?foo)$".to_string(),
        "^(?:^+foo)$".to_string(),
        "$$".to_string(),
        "$?".to_string(),
        "$+".to_string(),
        "$*".to_string(),
        "foo$$".to_string(),
        "foo$?".to_string(),
        "foo$+".to_string(),
        "foo$a".to_string(),
        "(?m)^^alpha".to_string(),
        "(?m)^?foo".to_string(),
    ];
    let hays: &[String] = &[
        String::new(),
        "a".to_string(),
        "aa".to_string(),
        "ab".to_string(),
        "alpha".to_string(),
        "xalpha".to_string(),
        "foo".to_string(),
        "xfoo".to_string(),
        "afoo".to_string(),
        "foobar".to_string(),
        "fooa".to_string(),
        "x\nalpha".to_string(),
    ];
    for pi in 0..anchor_pats.len() {
        let pat = &anchor_pats[pi];
        let m = Matcher::compile(pat, CompileOptions::default()).unwrap();
        let p = pike_unicode(pat).unwrap();
        let mut w = p.work();
        for hi in 0..hays.len() {
            let h = &hays[hi];
            let mf: Option<Span> = find(&m, h);
            let pf: Option<Span> = find_first_bytes(&p, &mut w, h.as_bytes(), 0);
            assert_eq!(is_match(&m, h), pf.is_some());
            match (mf, pf) {
                (Some(a), Some(b)) => {
                    assert!(a.lo == b.lo && a.hi == b.hi);
                }
                (None, None) => {}
                _ => {
                    unreachable!();
                }
            }
            let ma = find_all(&m, h);
            let pa = find_all_first_bytes(&p, &mut w, h.as_bytes());
            assert_eq!(ma.len(), pa.len());
            for k in 0..ma.len() {
                assert!(ma[k].lo == pa[k].lo && ma[k].hi == pa[k].hi);
            }
        }
    }
    // Whole-word Matcher.compile(..., word: true) parity on repeated/quantified anchors too.
    assert!(matches!(
        find(
            &Matcher::compile(
                "^^alpha",
                CompileOptions {
                    word: true,
                    ..CompileOptions::default()
                }
            )
            .unwrap(),
            "alpha!"
        ),
        Some(Span { lo: 0, hi: 5 })
    ));
    assert!(
        find(
            &Matcher::compile(
                "^^alpha",
                CompileOptions {
                    word: true,
                    ..CompileOptions::default()
                }
            )
            .unwrap(),
            "alphaX"
        )
        .is_none()
    );
    assert!(matches!(
        find(
            &Matcher::compile(
                "^?foo",
                CompileOptions {
                    word: true,
                    ..CompileOptions::default()
                }
            )
            .unwrap(),
            " foo "
        ),
        Some(Span { lo: 1, hi: 4 })
    ));
    assert!(
        find(
            &Matcher::compile(
                "^+foo",
                CompileOptions {
                    word: true,
                    ..CompileOptions::default()
                }
            )
            .unwrap(),
            " foo "
        )
        .is_none()
    );
    assert!(
        find(
            &Matcher::compile(
                "a^",
                CompileOptions {
                    word: true,
                    ..CompileOptions::default()
                }
            )
            .unwrap(),
            "a"
        )
        .is_none()
    );
}

#[test]
fn v0_1_1_fix_3_4_5_runtime_u_raw_bytes_w_invalid_utf_8_boundaries_1024_bounds_chained_quantifiers()
{
    // Fix 3: (?-u) raw byte escapes \x80..\xff and byte classes in runtime mode.
    let m_ff = Matcher::from_parsed(
        &parse_runtime("(?-u:\\xff)").unwrap(),
        CompileOptions {
            budget: BudgetMode::Runtime,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    let mut h_ff = text_buf("a");
    h_ff.push(0xff);
    push_str_bytes(&mut h_ff, "b");
    assert!(is_match_bytes(&m_ff, &h_ff[..]));
    assert!(matches!(
        find_bytes(&m_ff, &h_ff[..]),
        Some(Span { lo: 1, hi: 2 })
    ));
    let m_rng = Matcher::from_parsed(
        &parse_runtime("(?-u:[\\x7f-\\x80]+)").unwrap(),
        CompileOptions {
            budget: BudgetMode::Runtime,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    let mut h_rng = vec![0x7f];
    h_rng.push(0x80);
    assert!(matches!(
        find_bytes(&m_rng, &h_rng[..]),
        Some(Span { lo: 0, hi: 2 })
    ));
    let m_neg = Matcher::from_parsed(
        &parse_runtime("(?-u)[^ab\\n]").unwrap(),
        CompileOptions {
            budget: BudgetMode::Runtime,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(matches!(
        find_bytes(&m_neg, &h_ff[..]),
        Some(Span { lo: 1, hi: 2 })
    ));
    let m_dot = Matcher::from_parsed(
        &parse_runtime("(?-u)a.b").unwrap(),
        CompileOptions {
            budget: BudgetMode::Runtime,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(matches!(
        find_bytes(&m_dot, &h_ff[..]),
        Some(Span { lo: 0, hi: 3 })
    ));
    let m_nw = Matcher::from_parsed(
        &parse_runtime("(?-u)\\W").unwrap(),
        CompileOptions {
            budget: BudgetMode::Runtime,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(matches!(
        find_bytes(&m_nw, &h_ff[..]),
        Some(Span { lo: 1, hi: 2 })
    ));
    let m_na = Matcher::from_parsed(
        &parse_runtime("(?-u)[[:^ascii:]]").unwrap(),
        CompileOptions {
            budget: BudgetMode::Runtime,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    let h_e = text_buf("é");
    assert_eq!(find_all_bytes(&m_na, &h_e[..]).len(), 2);
    // Non-ASCII Unicode scalars in (?-u)[...] are refused, while pure-ASCII (?-u)\w+ keeps flat DFA!
    let ref_e = parse_runtime("(?-u)[é]").is_err();
    let ref_xb = parse_runtime("(?-u)[\\x{ff}]").is_err();
    assert!(ref_e && ref_xb);
    let m_fast_asc = Matcher::from_parsed(
        &parse_runtime("(?-u)\\w+").unwrap(),
        CompileOptions {
            budget: BudgetMode::Runtime,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(m_fast_asc.fast && !m_fast_asc.uses_pike());
    // Mixed Unicode + raw bytes in one pattern.
    let m_mix = Matcher::from_parsed(
        &parse_runtime("é(?-u:\\xff)ন").unwrap(),
        CompileOptions {
            budget: BudgetMode::Runtime,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    let mut h_mix = text_buf("é");
    h_mix.push(0xff);
    push_str_bytes(&mut h_mix, "ন");
    assert!(
        (if let Some(Span { lo: 0, hi }) = find_bytes(&m_mix, &h_mix[..])
            && hi == h_mix.len()
        {
            true
        } else {
            false
        })
    );
    // Fix 4: stray continuation byte 0x80 after ASCII 'a' also blocks `-w` match on 'b'.
    let mw_b = Matcher::compile(
        "b",
        CompileOptions {
            word: true,
            budget: BudgetMode::Runtime,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    let mw_b_lazy = Matcher::compile(
        "b+?",
        CompileOptions {
            word: true,
            budget: BudgetMode::Runtime,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    let mut h_cont = text_buf("a");
    h_cont.push(0x80);
    push_str_bytes(&mut h_cont, "b c");
    assert!(find_bytes(&mw_b, &h_cont[..]).is_none());
    assert!(find_bytes(&mw_b_lazy, &h_cont[..]).is_none());
    let mut h_rbad = text_buf("a b");
    h_rbad.push(0xff);
    push_str_bytes(&mut h_rbad, "c");
    assert!(find_bytes(&mw_b, &h_rbad[..]).is_none());
    assert!(find_bytes(&mw_b_lazy, &h_rbad[..]).is_none());
    // Fix 5: bounds > 1024 and chained quantifiers in runtime mode.
    let m_1025 = Matcher::from_parsed(
        &parse_runtime("x{1025}").unwrap(),
        CompileOptions {
            budget: BudgetMode::Runtime,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    let mut xs_1025 = String::new();
    for _i in 0..1025 {
        xs_1025.push_str("x");
    }
    assert!(!is_match(&m_1025, &xs_1025[..1024]));
    assert!(matches!(
        find(&m_1025, &xs_1025),
        Some(Span { lo: 0, hi: 1025 })
    ));
    let m_w1500 = Matcher::from_parsed(
        &parse_runtime("\\w{1500}").unwrap(),
        CompileOptions {
            budget: BudgetMode::Runtime,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    let mut ws_1500 = String::new();
    for _i in 0..1500 {
        ws_1500.push_str("a");
    }
    assert!(is_match(&m_w1500, &ws_1500) && !is_match(&m_w1500, &ws_1500[..1499]));
    let m_c23 = Matcher::from_parsed(
        &parse_runtime("x{2}{3}").unwrap(),
        CompileOptions {
            budget: BudgetMode::Runtime,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(matches!(
        find(&m_c23, "xxxxxx"),
        Some(Span { lo: 0, hi: 6 })
    ));
    assert!(!is_match(&m_c23, "xxxxx"));
    let m_pp = Matcher::from_parsed(
        &parse_runtime("a++a").unwrap(),
        CompileOptions {
            budget: BudgetMode::Runtime,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(is_match(&m_pp, "aa"));
    let m_1m = Matcher::from_parsed(
        &parse_runtime("x{1000}{1000}").unwrap(),
        CompileOptions {
            budget: BudgetMode::Runtime,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(!is_match(&m_1m, "x"));
}

#[test]
fn aho_find_at_folds_the_scanned_byte_under_aho_build_fold() {
    let m = Matcher::compile_with_unicode("alpha", &ascii(), CompileOptions::default()).unwrap();
    let folded: Vec<String> = vec!["alpha".to_string(), "alphabet".to_string()];
    let folded_ac: Option<AhoCorasick> = aho_build_fold(&folded, true);
    assert!(matches!(folded_ac, Some(_)));
    if let Some(ac) = &folded_ac {
        // Uppercase input still reaches the folded trie, and the first arm wins at the same start
        // (`alpha` over `alphabet`, 2..7 rather than 2..10).
        let upper = "XXALPHABET".as_bytes().to_vec();
        assert!(matches!(
            ac.find_at(&m, &upper[..], 0),
            Some(Span { lo: 2, hi: 7 })
        ));
        assert!(matches!(
            ac.find_at(&m, &upper[..], 2),
            Some(Span { lo: 2, hi: 7 })
        ));
        assert!(ac.find_at(&m, &upper[..], 3).is_none());
    }
    // Without fold the same needles see only lowercase bytes, so uppercase stays a miss.
    let plain: Vec<String> = vec!["alpha".to_string(), "alphabet".to_string()];
    let direct: Option<AhoCorasick> = aho_build(&plain);
    assert!(matches!(direct, Some(_)));
    if let Some(ac) = &direct {
        let upper = "XXALPHABET".as_bytes().to_vec();
        let lower = "xxalphabet".as_bytes().to_vec();
        assert!(ac.find_at(&m, &upper[..], 0).is_none());
        assert!(matches!(
            ac.find_at(&m, &lower[..], 0),
            Some(Span { lo: 2, hi: 7 })
        ));
    }
}

#[test]
fn regex_refused_derives_std_eq_and_std_show_for_interpolation_and_std_text_show() {
    let err = match (|| {
        let _ = parse_unicode("[z-a]")?;
        Ok(Refused {
            from: 0,
            to: 0,
            why: String::new(),
        })
    })() {
        Ok(v) => v,
        Err(e) => e,
    };
    let shown = format!("{:?}", err);
    let interp = format!("{err:?}");
    assert_eq!(shown, interp);
    assert!(shown.contains("Refused") && shown.contains("in order"));
    assert_eq!(
        err,
        Refused {
            from: err.from,
            to: err.to,
            why: err.why.clone()
        }
    );
}

#[test]
fn a_marked_scanner_run_cannot_skip_a_different_save_bit_or_transition() {
    let mut runs = vec![Run { lo: 0, hi: 0 }; 2];
    runs[1] = Run {
        lo: 0x6161616161616161,
        hi: 0x6363636363636363,
    };
    let mut edges = vec![Edge { raw: 0 }; 512];
    edges[256 + 'a' as usize] = Edge { raw: 258 };
    edges[256 + 'b' as usize] = Edge { raw: 259 };
    edges[256 + 'c' as usize] = Edge { raw: 258 };
    assert!(
        Scanner::from_tables(
            &[0; 128],
            128,
            edges.clone(),
            Vec::new(),
            vec![0],
            runs.clone()
        )
        .is_none()
    );
    edges[256 + 'b' as usize] = Edge { raw: 0 };
    assert!(
        Scanner::from_tables(
            &[0; 128],
            128,
            edges.clone(),
            Vec::new(),
            vec![0],
            runs.clone()
        )
        .is_none()
    );
    edges[256 + 'b' as usize] = Edge { raw: 256 };
    assert!(Scanner::from_tables(&[0; 128], 128, edges, Vec::new(), vec![0], runs).is_some());
}

#[test]
fn malformed_pinned_unicode_rows_refuse_compilation_instead_of_changing_the_pattern() {
    let mut bad = wide();
    bad.general = text_buf("oops");
    assert!(match (|| {
        let _ = Matcher::compile_with_unicode("\\p{Greek}", &bad, CompileOptions::default())?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Refused { .. }) => true,
    });
    let mut props = wide();
    props.properties = text_buf("0020 ? White_Space");
    assert!(match (|| {
        let _ = Matcher::compile_with_unicode("\\p{Greek}", &props, CompileOptions::default())?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Refused { .. }) => true,
    });
    let mut folds = wide();
    folds.folding = text_buf("0041 ? C; 0061;");
    assert!(match (|| {
        let _ = Matcher::compile_with_unicode("(?i)a", &folds, CompileOptions::default())?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Refused { .. }) => true,
    });
}

/// Dense string reference used by the differential tests of the byte search paths.
pub(crate) fn search_slow(m: &Matcher, s: &str, from: usize) -> Option<Span> {
    if from > s.len() {
        return None;
    }
    let states = m.accepts.len();
    let mut live = vec![usize::MAX; states];
    let mut next = vec![usize::MAX; states];
    let mut hit: Option<Span> = None;
    let mut best = usize::MAX;
    let mut prev_w = m.word_start != 1 && match_prev_word_str(m, s, from);
    let mut at = from;
    while at < s.len() {
        let b = s.as_bytes()[at];
        let width = scalar_len(b);
        if (b & 192) != 128 {
            let class = match_class(m, s, at, b);
            let init: usize = if prev_w { m.word_start } else { 1 };
            let fresh = at == from || !m.anchored;
            if fresh && (m.accepts[init] & (1 << class)) != 0 {
                hit = better(hit, Span { lo: at, hi: at });
                if at < best {
                    best = at;
                }
            }
            for i in 0..states {
                next[i] = usize::MAX;
            }
            for st in 1..states {
                let lo = live[st];
                if lo != usize::MAX {
                    seed(&mut next, m.next[st * m.stride + class] as usize, lo);
                }
            }
            if fresh {
                seed(&mut next, m.next[init * m.stride + class] as usize, at);
            }
            let stop = at + width;
            let ahead = next_bit(m, s, stop);
            let mut low = usize::MAX;
            for st in 1..states {
                let lo = next[st];
                if lo != usize::MAX {
                    if lo < low {
                        low = lo;
                    }
                    if (m.accepts[st] & ahead) != 0 {
                        hit = better(hit, Span { lo, hi: stop });
                        if lo < best {
                            best = lo;
                        }
                    }
                }
            }
            for i in 0..states {
                live[i] = next[i];
            }
            prev_w = m.word_start != 1 && ((m.word_mask >> class) & 1) != 0;
            if low > best {
                break;
            }
        }
        at += width;
    }
    if !m.anchored || (from == 0 && s.len() == 0) {
        let init_eof: usize = if prev_w { m.word_start } else { 1 };
        let bit = next_bit(m, s, s.len());
        if (m.accepts[init_eof] & bit) != 0 {
            hit = better(
                hit,
                Span {
                    lo: s.len(),
                    hi: s.len(),
                },
            );
        }
    }
    hit
}

/// Whether the scalar immediately before byte `pos` in valid UTF-8 `s` is in `m.word_mask`.
pub(crate) fn match_prev_word_str(m: &Matcher, s: &str, pos: usize) -> bool {
    if pos == 0 || m.word_mask == 0 {
        return false;
    }
    let mut p = pos - 1;
    while p > 0 && (s.as_bytes()[p] & 192) == 128 {
        p -= 1;
    }
    ((m.word_mask >> match_class(m, s, p, s.as_bytes()[p])) & 1) != 0
}

/// The bit naming the symbol at byte `at`: its class, or end of input when nothing is left. This is
/// the difference `$` and `(?!X)` turn on, so a scan never confuses the two.
pub(crate) fn next_bit(m: &Matcher, s: &str, at: usize) -> usize {
    if at >= s.len() {
        1 << m.stride
    } else {
        1 << match_class(m, s, at, s.as_bytes()[at])
    }
}

/// Record `lo` as a start that reaches state `to`, keeping the earliest start already there.
pub(crate) fn seed(next: &mut Vec<usize>, to: usize, lo: usize) {
    if to != 0 && to < next.len() && (next[to] == usize::MAX || lo < next[to]) {
        next[to] = lo;
    }
}

/// The class of the scalar at byte `at`, whose first byte is `b`.
#[inline]
pub(crate) fn match_class(m: &Matcher, s: &str, at: usize, b: u8) -> usize {
    if b < 128 {
        m.alphabet.ascii[b as usize] as usize
    } else {
        let c = scalar_at(s, at) as usize;
        if m.alphabet.pages.len() == 0 {
            m.alphabet.cells[0] as usize
        } else {
            m.alphabet.cells[(m.alphabet.pages[c >> 8] as usize) << 8 | (c & 255)] as usize
        }
    }
}

#[test]
fn scanner_from_tables_rejects_eof_below_128_and_above_255() {
    let runs = vec![Run { lo: 0, hi: 0 }; 2];
    let edges = vec![Edge { raw: 0 }; 512];
    assert!(
        Scanner::from_tables(
            &[0; 128],
            0,
            edges.clone(),
            Vec::new(),
            vec![0],
            runs.clone()
        )
        .is_none()
    );
    assert!(
        Scanner::from_tables(
            &[0; 128],
            65,
            edges.clone(),
            Vec::new(),
            vec![0],
            runs.clone()
        )
        .is_none()
    );
    assert!(
        Scanner::from_tables(
            &[0; 128],
            127,
            edges.clone(),
            Vec::new(),
            vec![0],
            runs.clone()
        )
        .is_none()
    );
    assert!(
        Scanner::from_tables(
            &[0; 128],
            256,
            edges.clone(),
            Vec::new(),
            vec![0],
            runs.clone()
        )
        .is_none()
    );
    assert!(
        Scanner::from_tables(
            &[0; 128],
            usize::MAX,
            edges.clone(),
            Vec::new(),
            vec![0],
            runs.clone()
        )
        .is_none()
    );
    assert!(
        Scanner::from_tables(
            &[0; 128],
            128,
            edges.clone(),
            Vec::new(),
            vec![0],
            runs.clone()
        )
        .is_some()
    );
    assert!(Scanner::from_tables(&[0; 128], 255, edges, Vec::new(), vec![0], runs).is_some());
}

pub(crate) fn folds_malformed(raw: &str) -> bool {
    let data = raw.as_bytes();
    match (|| {
        let _ = folds(data)?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Malformed { .. }) => true,
    }
}

pub(crate) fn folds_malformed_at(raw: &str) -> Option<usize> {
    let data = raw.as_bytes();
    match (|| {
        let _ = folds(data)?;
        Ok(None)
    })() {
        Ok(v) => v,
        Err(Malformed { at }) => Some(at),
    }
}

#[test]
fn regex_ucd_folds_rejects_malformed_c_s_rows_and_unknown_status_while_skipping_f_t() {
    let valid = "0041; C; 0061; # A\n00DF; F; 0073 0073;\n0049; T; 0131;\n017F; S; 0073\n0042; C; 0062 # comment\n0061; C; 0061;\n0043; C; 0063;  \n0044; C; 0064; # ok\r\n".as_bytes();
    let rows = folds(valid).unwrap();
    assert_eq!(rows.len(), 5);
    assert!(rows[0].plain == 0x0041 && rows[0].folded == 0x0061);
    assert!(rows[1].plain == 0x017F && rows[1].folded == 0x0073);
    assert!(rows[2].plain == 0x0042 && rows[2].folded == 0x0062);
    assert!(rows[3].plain == 0x0043 && rows[3].folded == 0x0063);
    assert!(rows[4].plain == 0x0044 && rows[4].folded == 0x0064);
    let only_ft = "00DF; F; 0073 0073;\n0049; T;\n".as_bytes();
    assert_eq!(folds(only_ft).unwrap().len(), 0);
    assert!(folds_malformed("0041; C;\n"));
    assert!(folds_malformed("0041; C;   \n"));
    assert!(folds_malformed("0041; C; ;\n"));
    assert!(folds_malformed("0041; C; # missing\n"));
    assert_eq!(folds_malformed_at("0041; C; 0061 junk\n"), Some(14));
    assert_eq!(folds_malformed_at("0041; C; 0061; junk\n"), Some(15));
    assert_eq!(folds_malformed_at("0041; C; 0061;;\n"), Some(14));
    assert!(folds_malformed("0041; S; 0061 0062;\n"));
    assert!(folds_malformed("0041; C; 00G1;\n"));
    assert!(folds_malformed("0041; X; 0061;\n"));
    assert!(folds_malformed("0041; c; 0061;\n"));
}

#[test]
fn scanner_empty_satisfies_scanner_tables_valid_and_stops_without_trapping() {
    let sc = Scanner::empty();
    assert!(scanner_tables_valid(&sc));
    assert!(sc.eof == 128 && sc.edges.len() == 512 && sc.runs.len() == 2);
    assert!(sc.pages.len() == 0 && sc.cells.len() == 1);
    assert!(
        Scanner::from_tables(
            &sc.first,
            sc.eof,
            sc.edges.clone(),
            sc.pages.clone(),
            sc.cells.clone(),
            sc.runs.clone()
        )
        .is_some()
    );
    let empty_b = "".as_bytes();
    let ascii_b = "abc".as_bytes();
    let wide_b = "éa".as_bytes();
    let partial: [u8; 1] = [0xc3];
    let bad: [u8; 2] = [0x80, 0x61];
    assert_eq!(end(&sc, empty_b, 0), 0);
    assert_eq!(end(&sc, ascii_b, 0), 0);
    assert_eq!(end(&sc, ascii_b, 2), 2);
    assert_eq!(end(&sc, ascii_b, 99), 3);
    assert_eq!(end(&sc, wide_b, 0), 0);
    assert_eq!(end(&sc, &bad, 0), 2);
    assert!(matches!(end_open(&sc, empty_b, 0), Cut::Pending));
    assert!(matches!(end_open(&sc, ascii_b, 0), Cut::At { end: 0 }));
    assert!(matches!(end_open(&sc, ascii_b, 99), Cut::At { end: 3 }));
    assert!(matches!(end_open(&sc, wide_b, 0), Cut::At { end: 0 }));
    assert!(matches!(end_open(&sc, &partial, 0), Cut::Pending));
    assert!(matches!(end_open(&sc, &bad, 0), Cut::At { end: 2 }));
}

#[test]
fn parsed_clear_lazy_allows_flat_dfa_routing_while_keeping_lazy_prog_spans() {
    let orig = parse_unicode("a+?").unwrap();
    let mut p = orig.clone();
    assert!(orig.has_lazy && p.has_lazy);
    p.clear_lazy();
    assert!(!p.has_lazy && orig.has_lazy);
    let m_lazy = Matcher::from_parsed(&orig, CompileOptions::default()).unwrap();
    let m_dfa = Matcher::from_parsed(&p, CompileOptions::default()).unwrap();
    assert!(m_lazy.uses_pike() && !m_dfa.uses_pike());
    assert!(is_match(&m_dfa, "aaa") && !is_match(&m_dfa, "bbb"));
    let hay = "aaa".as_bytes();
    let spans = pike_find_all_bytes_raw(&m_dfa, hay);
    assert_eq!(spans.len(), 3);
    assert!(spans[0].lo == 0 && spans[0].hi == 1);
    assert!(spans[1].lo == 1 && spans[1].hi == 2);
    assert!(spans[2].lo == 2 && spans[2].hi == 3);
    let mut greedy = parse_unicode("a+").unwrap();
    assert!(!greedy.has_lazy);
    greedy.clear_lazy();
    assert!(!greedy.has_lazy);
}
